use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::acoustic_ir_synthesizer::{
    AcousticRoomSpec, IrSculptParams, TrueStereoIrBuffer, synthesize_room_ir,
};
use unbound_daw_core::convolution_reverb_studio::{IrChannelTopology, ReverbSendModParams};

use crate::partitioned_ir_reverb_dsp::{
    Complex64, HEAD_BLOCK_SIZE, PartitionPlan, PartitionedIrReverbEngine, PartitionedReverbError,
    PreparedIrPartitionSet, Radix2FftPlan, STAGE_BLOCK_SIZES, convolve_direct_reference,
};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

fn neutral_wet_mod_params() -> ReverbSendModParams {
    ReverbSendModParams {
        mod_rate_hz: 0.0,
        mod_depth_cents: 0.0,
        shimmer_mix_pct: 0.0,
        shimmer_semitones: 12,
        ducking_threshold_db: -24.0,
        ducking_depth_db: 0.0,
        ducking_release_ms: 150.0,
        dry_wet_pct: 100.0,
    }
}

fn make_random_true_stereo_ir(sample_rate: u32, frames: usize, seed: u64) -> TrueStereoIrBuffer {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut ll = Vec::with_capacity(frames);
    let mut lr = Vec::with_capacity(frames);
    let mut rl = Vec::with_capacity(frames);
    let mut rr = Vec::with_capacity(frames);

    for n in 0..frames {
        let decay = (-4.5 * (n as f64) / (frames.max(1) as f64)).exp();
        ll.push((rng.next_f64_bipolar() * 0.25 * decay) as f32);
        lr.push((rng.next_f64_bipolar() * 0.15 * decay) as f32);
        rl.push((rng.next_f64_bipolar() * 0.15 * decay) as f32);
        rr.push((rng.next_f64_bipolar() * 0.25 * decay) as f32);
    }

    TrueStereoIrBuffer {
        sample_rate,
        frame_count: frames,
        ll,
        lr,
        rl,
        rr,
    }
}

fn make_random_stereo_signal(frames: usize, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for _ in 0..frames {
        l.push((rng.next_f64_bipolar() * 0.5) as f32);
        r.push((rng.next_f64_bipolar() * 0.5) as f32);
    }
    (l, r)
}

#[test]
fn fft_roundtrip_accuracy_all_stage_sizes() {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0xFA17_2026));
    for block_size in STAGE_BLOCK_SIZES {
        let fft_size = block_size * 2;
        let plan = Radix2FftPlan::new(fft_size).ok().unwrap();
        let mut input = vec![0.0_f64; fft_size];
        for s in &mut input {
            *s = rng.next_f64_bipolar();
        }
        let mut scratch = vec![Complex64::ZERO; fft_size];
        let mut half = vec![Complex64::ZERO; plan.half_bins()];
        let mut reconstructed = vec![0.0_f64; fft_size];

        plan.forward_real_to_half(&input, &mut scratch, &mut half);
        plan.inverse_half_to_real(&half, &mut scratch, &mut reconstructed);

        let mut max_err = 0.0_f64;
        for (a, b) in input.iter().zip(reconstructed.iter()) {
            max_err = max_err.max((a - b).abs());
        }
        assert!(
            max_err < 1e-12,
            "fft_size={fft_size} roundtrip max_err={max_err}"
        );
    }

    assert_eq!(
        Radix2FftPlan::new(0).err(),
        Some(PartitionedReverbError::InvalidFftSize(0))
    );
    assert_eq!(
        Radix2FftPlan::new(300).err(),
        Some(PartitionedReverbError::InvalidFftSize(300))
    );
}

#[test]
fn partition_plan_boundaries_and_validation() {
    assert_eq!(HEAD_BLOCK_SIZE, BLOCK_FRAMES);

    let p_short = PartitionPlan::from_ir_frames(64);
    assert_eq!(p_short.stage_partition_counts, [1, 0, 0, 0]);

    let p_512 = PartitionPlan::from_ir_frames(512);
    assert_eq!(p_512.stage_partition_counts, [4, 0, 0, 0]);

    let p_2048 = PartitionPlan::from_ir_frames(2_048);
    assert_eq!(p_2048.stage_partition_counts, [4, 3, 0, 0]);

    let p_8192 = PartitionPlan::from_ir_frames(8_192);
    assert_eq!(p_8192.stage_partition_counts, [4, 3, 3, 0]);

    let p_480k = PartitionPlan::from_ir_frames(480_000);
    assert_eq!(p_480k.stage_partition_counts, [4, 3, 3, 58]);

    assert_eq!(
        PartitionedIrReverbEngine::new(0, 2.0).err(),
        Some(PartitionedReverbError::InvalidSampleRate(0))
    );
    assert!(PartitionedIrReverbEngine::new(48_000, f32::NAN).is_err());
    assert!(PartitionedIrReverbEngine::new(48_000, 0.0).is_err());

    let bad_ir = TrueStereoIrBuffer {
        sample_rate: 48_000,
        frame_count: 4,
        ll: vec![0.0, f32::NAN, 0.0, 0.0],
        lr: vec![0.0; 4],
        rl: vec![0.0; 4],
        rr: vec![0.0; 4],
    };
    assert_eq!(
        PreparedIrPartitionSet::build_from_ir(&bad_ir, IrChannelTopology::TrueStereo4Ch).err(),
        Some(PartitionedReverbError::NonFiniteIrSample {
            channel: "ll",
            index: 1
        })
    );
}

#[test]
fn true_stereo_4ch_matches_offline_direct_within_1e6() {
    let sr = 48_000_u32;
    let ir_frames = 10_500_usize;
    let signal_frames = 12_288_usize;

    let ir = make_random_true_stereo_ir(sr, ir_frames, 0xC047_1001);
    let (in_l, in_r) = make_random_stereo_signal(signal_frames, 0xC047_2002);

    let (ref_l, ref_r) =
        convolve_direct_reference(&ir, IrChannelTopology::TrueStereo4Ch, &in_l, &in_r)
            .ok()
            .unwrap();

    let prepared = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();
    assert_eq!(prepared.plan.stage_partition_counts, [4, 3, 3, 1]);

    let mut engine = PartitionedIrReverbEngine::new(sr, 1.0).ok().unwrap();
    engine.set_mod_params(&neutral_wet_mod_params());
    engine.try_stage_next_ir(prepared, 0.0).ok().unwrap();

    let mut out_l = vec![0.0_f32; signal_frames];
    let mut out_r = vec![0.0_f32; signal_frames];
    let mut offset = 0_usize;
    while offset < signal_frames {
        let end = (offset + BLOCK_FRAMES).min(signal_frames);
        engine.process_block(
            &in_l[offset..end],
            &in_r[offset..end],
            &mut out_l[offset..end],
            &mut out_r[offset..end],
        );
        offset = end;
    }

    let mut max_diff = 0.0_f32;
    for i in 0..signal_frames {
        max_diff = max_diff
            .max((out_l[i] - ref_l[i]).abs())
            .max((out_r[i] - ref_r[i]).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "TrueStereo4Ch max_abs_diff={max_diff} exceeded 1e-6"
    );
}

#[test]
fn mono_and_stereo_topologies_match_offline_direct_within_1e6() {
    let sr = 48_000_u32;
    let ir_frames = 3_000_usize;
    let signal_frames = 4_096_usize;
    let ir = make_random_true_stereo_ir(sr, ir_frames, 0xC047_3003);
    let (in_l, in_r) = make_random_stereo_signal(signal_frames, 0xC047_4004);

    for topology in [IrChannelTopology::Mono, IrChannelTopology::Stereo] {
        let (ref_l, ref_r) = convolve_direct_reference(&ir, topology, &in_l, &in_r)
            .ok()
            .unwrap();
        let prepared = PreparedIrPartitionSet::build_from_ir(&ir, topology)
            .ok()
            .unwrap();
        let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
        engine.set_mod_params(&neutral_wet_mod_params());
        engine.stage_next_ir(prepared, 0.0);

        let mut out_l = vec![0.0_f32; signal_frames];
        let mut out_r = vec![0.0_f32; signal_frames];
        for chunk_start in (0..signal_frames).step_by(BLOCK_FRAMES) {
            let chunk_end = (chunk_start + BLOCK_FRAMES).min(signal_frames);
            engine.process_block(
                &in_l[chunk_start..chunk_end],
                &in_r[chunk_start..chunk_end],
                &mut out_l[chunk_start..chunk_end],
                &mut out_r[chunk_start..chunk_end],
            );
        }

        let mut max_diff = 0.0_f32;
        for i in 0..signal_frames {
            max_diff = max_diff
                .max((out_l[i] - ref_l[i]).abs())
                .max((out_r[i] - ref_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "topology={topology:?} max_abs_diff={max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn arbitrary_block_sizes_match_offline_direct_within_1e6() {
    let sr = 48_000_u32;
    let ir_frames = 2_400_usize;
    let signal_frames = 3_072_usize;
    let ir = make_random_true_stereo_ir(sr, ir_frames, 0xC047_5005);
    let (in_l, in_r) = make_random_stereo_signal(signal_frames, 0xC047_6006);
    let (ref_l, ref_r) =
        convolve_direct_reference(&ir, IrChannelTopology::TrueStereo4Ch, &in_l, &in_r)
            .ok()
            .unwrap();

    for block_size in [17_usize, 32, 64, 128, 256, 512] {
        let prepared = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
            .ok()
            .unwrap();
        let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
        engine.set_mod_params(&neutral_wet_mod_params());
        engine.stage_next_ir(prepared, 0.0);

        let mut out_l = vec![0.0_f32; signal_frames];
        let mut out_r = vec![0.0_f32; signal_frames];
        let mut offset = 0_usize;
        while offset < signal_frames {
            let end = (offset + block_size).min(signal_frames);
            engine.process_block(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            );
            offset = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..signal_frames {
            max_diff = max_diff
                .max((out_l[i] - ref_l[i]).abs())
                .max((out_r[i] - ref_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} max_abs_diff={max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn zero_latency_impulse_onset_at_sample_zero() {
    let sr = 48_000_u32;
    let mut ir = TrueStereoIrBuffer {
        sample_rate: sr,
        frame_count: 256,
        ll: vec![0.0; 256],
        lr: vec![0.0; 256],
        rl: vec![0.0; 256],
        rr: vec![0.0; 256],
    };
    ir.ll[0] = 0.75;
    ir.lr[0] = 0.25;
    ir.rl[0] = -0.15;
    ir.rr[0] = 0.60;

    let prepared = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();
    let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
    engine.set_mod_params(&neutral_wet_mod_params());
    engine.stage_next_ir(prepared, 25.0);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    in_l[0] = 1.0;
    in_r[0] = 0.5;
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!((out_l[0] - (0.75 + 0.5 * -0.15)).abs() < 1e-6);
    assert!((out_r[0] - (0.25 + 0.5 * 0.60)).abs() < 1e-6);
}

#[test]
fn rt_hot_path_zero_alloc_1000_blocks_and_ir_hot_swap() {
    let sr = 48_000_u32;
    let ir_a = make_random_true_stereo_ir(sr, 2_500, 0xA110_0001);
    let ir_b = make_random_true_stereo_ir(sr, 3_200, 0xA110_0002);
    let set_a = PreparedIrPartitionSet::build_from_ir(&ir_a, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();
    let set_b = PreparedIrPartitionSet::build_from_ir(&ir_b, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();

    let mut engine = PartitionedIrReverbEngine::new(sr, 1.0).ok().unwrap();
    engine.set_mod_params(&ReverbSendModParams {
        mod_rate_hz: 1.2,
        mod_depth_cents: 8.0,
        shimmer_mix_pct: 15.0,
        shimmer_semitones: 12,
        ducking_threshold_db: -20.0,
        ducking_depth_db: 6.0,
        ducking_release_ms: 120.0,
        dry_wet_pct: 65.0,
    });
    engine.stage_next_ir(set_a, 0.0);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let ph = TAU * 220.0 * (i as f64) / f64::from(sr);
        in_l[i] = (ph.sin() * 0.35) as f32;
        in_r[i] = (ph.cos() * 0.35) as f32;
    }
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let mut pending_b = Some(set_b);

    assert_no_alloc(|| {
        for block_idx in 0..1_000_usize {
            if block_idx == 250
                && let Some(next_ir) = pending_b.take()
            {
                engine.stage_next_ir(next_ir, 20.0);
            }
            engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
                assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
            }
        }
    });

    let snap = engine.telemetry_snapshot();
    assert_eq!(snap.active_ir_frames, 3_200);
    assert_eq!(snap.active_crossfade_norm, 0.0);
    assert!(snap.wet_peak_l_db.is_finite() && snap.wet_peak_r_db.is_finite());
    assert!(snap.cpu_load_pct > 0.0 && snap.cpu_load_pct <= 100.0);
}

#[test]
fn clickless_equal_power_crossfade_smoothness() {
    let sr = 48_000_u32;
    let mut ir_a = TrueStereoIrBuffer {
        sample_rate: sr,
        frame_count: 512,
        ll: vec![0.0; 512],
        lr: vec![0.0; 512],
        rl: vec![0.0; 512],
        rr: vec![0.0; 512],
    };
    let mut ir_b = ir_a.clone();
    ir_a.ll[0] = 0.5;
    ir_a.rr[0] = 0.5;
    ir_b.ll[0] = 0.8;
    ir_b.rr[0] = 0.8;

    let set_a = PreparedIrPartitionSet::build_from_ir(&ir_a, IrChannelTopology::Stereo)
        .ok()
        .unwrap();
    let set_b = PreparedIrPartitionSet::build_from_ir(&ir_b, IrChannelTopology::Stereo)
        .ok()
        .unwrap();

    let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
    engine.set_mod_params(&neutral_wet_mod_params());
    engine.stage_next_ir(set_a, 0.0);

    let total_blocks = 24_usize;
    let total_frames = total_blocks * BLOCK_FRAMES;
    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let s = (TAU * 440.0 * (i as f64) / f64::from(sr)).sin() * 0.4;
        in_l[i] = s as f32;
        in_r[i] = s as f32;
    }
    let mut out_l = vec![0.0_f32; total_frames];
    let mut out_r = vec![0.0_f32; total_frames];
    let mut saw_active_crossfade = false;

    for b in 0..total_blocks {
        if b == 4 {
            engine.stage_next_ir(set_b.clone(), 20.0);
        }
        let start = b * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        engine.process_block(
            &in_l[start..end],
            &in_r[start..end],
            &mut out_l[start..end],
            &mut out_r[start..end],
        );
        let snap = engine.telemetry_snapshot();
        if snap.active_crossfade_norm > 0.0 && snap.active_crossfade_norm < 1.0 {
            saw_active_crossfade = true;
        }
    }

    assert!(saw_active_crossfade);
    assert_eq!(engine.telemetry_snapshot().active_crossfade_norm, 0.0);

    let swap_start = 4 * BLOCK_FRAMES;
    let swap_end = 16 * BLOCK_FRAMES;
    let mut max_step = 0.0_f32;
    for i in swap_start..swap_end {
        max_step = max_step.max((out_l[i] - out_l[i - 1]).abs());
    }
    assert!(
        max_step < 0.05,
        "crossfade click detected: max_step={max_step}"
    );
}

#[test]
fn modulation_shimmer_ducking_and_dry_wet_behavior() {
    let sr = 48_000_u32;
    let ir = make_random_true_stereo_ir(sr, 1_024, 0xD0CC_0001);
    let set = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();

    let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
    engine.stage_next_ir(set, 0.0);

    let (in_l, in_r) = make_random_stereo_signal(BLOCK_FRAMES * 8, 0xD0CC_0002);
    let mut out_l = vec![0.0_f32; in_l.len()];
    let mut out_r = vec![0.0_f32; in_r.len()];

    engine.set_mod_params(&ReverbSendModParams {
        dry_wet_pct: 0.0,
        ..neutral_wet_mod_params()
    });
    engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    for i in 0..in_l.len() {
        assert!((out_l[i] - in_l[i]).abs() < 1e-6);
        assert!((out_r[i] - in_r[i]).abs() < 1e-6);
    }

    engine.reset();
    engine.set_mod_params(&ReverbSendModParams {
        mod_rate_hz: 1.5,
        mod_depth_cents: 12.0,
        shimmer_mix_pct: 30.0,
        shimmer_semitones: 12,
        ducking_threshold_db: -30.0,
        ducking_depth_db: 12.0,
        ducking_release_ms: 80.0,
        dry_wet_pct: 100.0,
    });
    let loud_l = vec![0.8_f32; BLOCK_FRAMES * 12];
    let loud_r = vec![0.8_f32; BLOCK_FRAMES * 12];
    let mut ducked_l = vec![0.0_f32; loud_l.len()];
    let mut ducked_r = vec![0.0_f32; loud_r.len()];
    engine.process_block(&loud_l, &loud_r, &mut ducked_l, &mut ducked_r);

    let snap = engine.telemetry_snapshot();
    assert!(snap.ducking_gain_reduction_db > 6.0);
    for i in 0..ducked_l.len() {
        assert!(ducked_l[i].is_finite() && !ducked_l[i].is_subnormal());
        assert!(ducked_r[i].is_finite() && !ducked_r[i].is_subnormal());
    }
}

#[test]
fn nan_inf_and_denormal_immunity() {
    let sr = 48_000_u32;
    let ir = make_random_true_stereo_ir(sr, 600, 0xBAD0_0001);
    let set = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();
    let mut engine = PartitionedIrReverbEngine::new(sr, 0.5).ok().unwrap();
    engine.set_mod_params(&ReverbSendModParams {
        mod_rate_hz: 2.0,
        mod_depth_cents: 10.0,
        shimmer_mix_pct: 25.0,
        shimmer_semitones: 7,
        ducking_threshold_db: -24.0,
        ducking_depth_db: 12.0,
        ducking_release_ms: 50.0,
        dry_wet_pct: 80.0,
    });
    engine.stage_next_ir(set, 0.0);

    let mut bad_l = [0.0_f32; BLOCK_FRAMES];
    let mut bad_r = [0.0_f32; BLOCK_FRAMES];
    bad_l[0] = f32::NAN;
    bad_l[1] = f32::INFINITY;
    bad_l[2] = f32::NEG_INFINITY;
    bad_l[3] = 1e-40_f32;
    bad_r[0] = f32::NEG_INFINITY;
    bad_r[1] = f32::NAN;
    bad_r[2] = 1e-42_f32;
    bad_r[3] = f32::INFINITY;

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    engine.process_block(&bad_l, &bad_r, &mut out_l, &mut out_r);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
    }

    let clean = [0.25_f32; BLOCK_FRAMES];
    engine.process_block(&clean, &clean, &mut out_l, &mut out_r);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
    }
}

#[test]
fn integration_with_core_acoustic_ir_synthesizer() {
    let room = AcousticRoomSpec::default();
    let sculpt = IrSculptParams::default();
    let ir = synthesize_room_ir(&room, &sculpt, 48_000, 0.5)
        .ok()
        .unwrap();
    let prepared = PreparedIrPartitionSet::build_from_ir(&ir, IrChannelTopology::TrueStereo4Ch)
        .ok()
        .unwrap();

    let mut engine = PartitionedIrReverbEngine::new(48_000, 1.0).ok().unwrap();
    engine.set_mod_params(&neutral_wet_mod_params());
    engine.try_stage_next_ir(prepared, 0.0).ok().unwrap();

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    in_l[0] = 1.0;
    in_r[0] = 1.0;
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    let mut energy = 0.0_f64;
    for b in 0..16_usize {
        if b == 1 {
            in_l[0] = 0.0;
            in_r[0] = 0.0;
        }
        engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        for i in 0..BLOCK_FRAMES {
            energy += f64::from(out_l[i]) * f64::from(out_l[i])
                + f64::from(out_r[i]) * f64::from(out_r[i]);
        }
    }
    assert!(energy > 1e-4);
    assert_eq!(engine.telemetry_snapshot().active_ir_frames, ir.frame_count);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/partitioned_ir_reverb_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 7);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("error.rs"));
    assert!(checked_files.contains("fft.rs"));
    assert!(checked_files.contains("partition.rs"));
    assert!(checked_files.contains("post_fx.rs"));
    assert!(checked_files.contains("engine.rs"));
    assert!(checked_files.contains("tests.rs"));
}
