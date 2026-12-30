use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::hybrid_spatial_reverb_dsp::{
    CONVOLVER_BLOCK_FRAMES, CONVOLVER_FFT_SIZE, Complex64, DEFAULT_CROSSFADE_FRAMES,
    EarlyReflectionSpec, FDN_CHANNELS, FdnTailSpec, Fft256Plan, HALF_SPECTRUM_BINS, HadamardFdn16,
    HybridReverbError, HybridSpatialReverbEngine, UniformIrPartitionSet, UpolsConvolver,
    convolve_direct_reference, fwht16_in_place,
};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

fn build_synthetic_ir(frames: usize, seed: u64, decay_rate: f64) -> (Vec<f32>, Vec<f32>) {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for n in 0..frames {
        let env = (-decay_rate * (n as f64) / (frames.max(1) as f64)).exp();
        let sl = if n == 0 {
            0.75
        } else {
            rng.next_f64_bipolar() * 0.2 * env
        };
        let sr = if n == 0 {
            0.70
        } else {
            rng.next_f64_bipolar() * 0.2 * env
        };
        l.push(sl as f32);
        r.push(sr as f32);
    }
    (l, r)
}

fn build_stereo_signal(frames: usize, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for _ in 0..frames {
        l.push((rng.next_f64_bipolar() * 0.45) as f32);
        r.push((rng.next_f64_bipolar() * 0.45) as f32);
    }
    (l, r)
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hybrid_spatial_reverb_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    let universal_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_only_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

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
        for token in universal_forbidden {
            assert!(
                !content.contains(token),
                "forbidden token '{token}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for token in prod_only_forbidden {
                assert!(
                    !content.contains(token),
                    "forbidden prod token '{token}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 8);
    for required in [
        "mod.rs",
        "error.rs",
        "fft256.rs",
        "upols_convolver.rs",
        "damping_filter.rs",
        "hadamard_fdn16.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(
            checked_files.contains(required),
            "missing required module file {required}"
        );
    }
}

#[test]
fn assert_no_alloc_1024_blocks_with_param_updates_and_ir_hot_swap() {
    assert_eq!(CONVOLVER_BLOCK_FRAMES, BLOCK_FRAMES);
    assert_eq!(CONVOLVER_FFT_SIZE, 256);

    let (ir_a_l, ir_a_r) = build_synthetic_ir(640, 0xA001, 4.0);
    let (ir_b_l, ir_b_r) = build_synthetic_ir(512, 0xB002, 3.2);
    let set_a = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_a_l, &ir_a_r)
        .ok()
        .unwrap();
    let set_b = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_b_l, &ir_b_r)
        .ok()
        .unwrap();

    let mut engine = HybridSpatialReverbEngine::new(48_000, 16, 0x1234_5678)
        .ok()
        .unwrap();
    engine.stage_partition_set(&set_a, 0).ok().unwrap();

    let mut in_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut in_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    for i in 0..CONVOLVER_BLOCK_FRAMES {
        let phase = TAU * 440.0 * (i as f64) / 48_000.0;
        in_l[i] = (phase.sin() * 0.25) as f32;
        in_r[i] = (phase.cos() * 0.25) as f32;
    }
    let mut out_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut out_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];

    let early_a = EarlyReflectionSpec::default();
    let early_b = EarlyReflectionSpec {
        pre_delay_ms: 24.0,
        early_level_db: -2.0,
        ..EarlyReflectionSpec::default()
    };
    let tail_a = FdnTailSpec::default();
    let tail_b = FdnTailSpec {
        rt60_low_s: 2.8,
        rt60_mid_s: 2.1,
        rt60_high_s: 0.85,
        dry_wet_pct: 55.0,
        ..FdnTailSpec::default()
    };

    let telemetry = assert_no_alloc(|| {
        for block in 0..1024_usize {
            if block % 64 == 16 {
                let use_b = (block / 64) % 2 == 1;
                if use_b {
                    engine.update_tail_params(&early_b, &tail_b);
                    let _ = engine.stage_partition_set(&set_b, DEFAULT_CROSSFADE_FRAMES);
                } else {
                    engine.update_tail_params(&early_a, &tail_a);
                    let _ = engine.stage_partition_set(&set_a, DEFAULT_CROSSFADE_FRAMES);
                }
            }
            engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
        engine.telemetry_snapshot()
    });

    assert!(telemetry.early_rms_db.is_finite());
    assert!(telemetry.late_rms_db.is_finite());
    assert!(telemetry.wet_peak_l_db.is_finite());
    assert!(telemetry.wet_peak_r_db.is_finite());
    assert!(telemetry.active_partitions >= 4);
}

#[test]
fn upols_convolver_matches_direct_convolution_zero_latency() {
    let plan = Fft256Plan::new();
    let mut time_in = [0.0_f64; CONVOLVER_FFT_SIZE];
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0xFF72_0256));
    for s in &mut time_in {
        *s = rng.next_f64_bipolar();
    }
    let mut scratch = [Complex64::ZERO; CONVOLVER_FFT_SIZE];
    let mut half = [Complex64::ZERO; HALF_SPECTRUM_BINS];
    let mut roundtrip = [0.0_f64; CONVOLVER_FFT_SIZE];
    plan.forward_real_to_half(&time_in, &mut scratch, &mut half);
    plan.inverse_half_to_real(&half, &mut scratch, &mut roundtrip);
    let max_fft_err = time_in
        .iter()
        .zip(roundtrip.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(max_fft_err <= 1e-12, "fft roundtrip err {max_fft_err}");

    let (ir_l, ir_r) = build_synthetic_ir(600, 0xCAFE_1234, 3.5);
    let set = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_l, &ir_r)
        .ok()
        .unwrap();
    let mut conv = UpolsConvolver::new(8).ok().unwrap();
    conv.stage_partition_set(&set, 0).ok().unwrap();

    let mut imp_in_l = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
    let mut imp_in_r = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
    imp_in_l[0] = 1.0;
    imp_in_r[0] = 1.0;
    let mut imp_out_l = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
    let mut imp_out_r = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
    conv.process_block_128(&imp_in_l, &imp_in_r, &mut imp_out_l, &mut imp_out_r);
    assert!(
        (imp_out_l[0] - f64::from(ir_l[0])).abs() <= 1e-6,
        "zero-latency check failed: out_l[0]={} vs ir_l[0]={}",
        imp_out_l[0],
        ir_l[0]
    );
    assert!(
        (imp_out_r[0] - f64::from(ir_r[0])).abs() <= 1e-6,
        "zero-latency check failed: out_r[0]={} vs ir_r[0]={}",
        imp_out_r[0],
        ir_r[0]
    );

    conv.reset();
    let total_frames = CONVOLVER_BLOCK_FRAMES * 12;
    let (sig_l, sig_r) = build_stereo_signal(total_frames, 0x9988_7766);
    let ref_l = convolve_direct_reference(&sig_l, &ir_l);
    let ref_r = convolve_direct_reference(&sig_r, &ir_r);

    let mut max_abs_diff = 0.0_f64;
    for blk in 0..12_usize {
        let start = blk * CONVOLVER_BLOCK_FRAMES;
        let mut blk_in_l = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
        let mut blk_in_r = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            blk_in_l[i] = f64::from(sig_l[start + i]);
            blk_in_r[i] = f64::from(sig_r[start + i]);
        }
        let mut blk_out_l = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
        let mut blk_out_r = [0.0_f64; CONVOLVER_BLOCK_FRAMES];
        conv.process_block_128(&blk_in_l, &blk_in_r, &mut blk_out_l, &mut blk_out_r);
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            max_abs_diff = max_abs_diff.max((blk_out_l[i] - ref_l[start + i]).abs());
            max_abs_diff = max_abs_diff.max((blk_out_r[i] - ref_r[start + i]).abs());
        }
    }
    assert!(
        max_abs_diff <= 1e-6,
        "UPOLS vs direct convolution max_abs_diff={max_abs_diff}"
    );
}

#[test]
fn rt_block_vs_offline_consistency_within_1e_6() {
    let (ir_l, ir_r) = build_synthetic_ir(512, 0x5544_3322, 3.0);
    let set = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_l, &ir_r)
        .ok()
        .unwrap();

    let total_frames = CONVOLVER_BLOCK_FRAMES * 16;
    let (sig_l, sig_r) = build_stereo_signal(total_frames, 0x1122_3344);

    let early = EarlyReflectionSpec {
        pre_delay_ms: 8.5,
        early_level_db: -1.5,
        ..EarlyReflectionSpec::default()
    };
    let tail = FdnTailSpec {
        rt60_low_s: 2.5,
        rt60_mid_s: 1.7,
        rt60_high_s: 0.9,
        dry_wet_pct: 50.0,
        ..FdnTailSpec::default()
    };

    let mut rt_engine = HybridSpatialReverbEngine::new(48_000, 8, 0x7777)
        .ok()
        .unwrap();
    rt_engine.stage_partition_set(&set, 0).ok().unwrap();
    rt_engine.update_tail_params(&early, &tail);
    rt_engine.snap_params_to_targets();

    let mut rt_out_l = vec![0.0_f32; total_frames];
    let mut rt_out_r = vec![0.0_f32; total_frames];
    for blk in 0..16_usize {
        let start = blk * CONVOLVER_BLOCK_FRAMES;
        let end = start + CONVOLVER_BLOCK_FRAMES;
        rt_engine.process_block(
            &sig_l[start..end],
            &sig_r[start..end],
            &mut rt_out_l[start..end],
            &mut rt_out_r[start..end],
        );
    }

    let mut off_engine = HybridSpatialReverbEngine::new(48_000, 8, 0x7777)
        .ok()
        .unwrap();
    off_engine.stage_partition_set(&set, 0).ok().unwrap();
    off_engine.update_tail_params(&early, &tail);
    off_engine.snap_params_to_targets();

    let (off_out_l, off_out_r) = off_engine.process_offline(&sig_l, &sig_r).ok().unwrap();

    let mut max_diff = 0.0_f64;
    for i in 0..total_frames {
        max_diff = max_diff.max((f64::from(rt_out_l[i]) - f64::from(off_out_l[i])).abs());
        max_diff = max_diff.max((f64::from(rt_out_r[i]) - f64::from(off_out_r[i])).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline max_abs_diff={max_diff} exceeds 1e-6"
    );
}

#[test]
fn fwht16_orthogonality_and_frequency_dependent_rt60_decay() {
    let mut cols = [[0.0_f64; FDN_CHANNELS]; FDN_CHANNELS];
    for j in 0..FDN_CHANNELS {
        let mut basis = [0.0_f64; FDN_CHANNELS];
        basis[j] = 1.0;
        fwht16_in_place(&mut basis);
        cols[j] = basis;
    }

    let mut max_ortho_err = 0.0_f64;
    for i in 0..FDN_CHANNELS {
        for j in 0..FDN_CHANNELS {
            let mut dot = 0.0_f64;
            for k in 0..FDN_CHANNELS {
                dot += cols[i][k] * cols[j][k];
            }
            let expected = if i == j { 1.0 } else { 0.0 };
            max_ortho_err = max_ortho_err.max((dot - expected).abs());
        }
    }
    assert!(
        max_ortho_err <= 1e-12,
        "FWHT16 orthogonality error {max_ortho_err} exceeds 1e-12"
    );

    let fs = 48_000_u32;
    let burst_frames = 2_400_usize;
    let total_frames = 48_000_usize;

    let measure_tail_retention = |freq_hz: f64| -> (f64, f64) {
        let mut fdn = HadamardFdn16::new(fs, 0x2026_0016);
        fdn.update_damping(3.2, 1.6, 0.30, 300.0, 3000.0);
        let mut early_energy = 0.0_f64;
        let mut late_energy = 0.0_f64;
        let mut max_abs = 0.0_f64;
        for n in 0..total_frames {
            let x = if n < burst_frames {
                (TAU * freq_hz * (n as f64) / f64::from(fs)).sin() * 0.5
            } else {
                0.0
            };
            let (l, r) = fdn.process_sample(x, x, 0.8, 0.3, 4.0, 1.0);
            assert!(l.is_finite() && r.is_finite());
            max_abs = max_abs.max(l.abs()).max(r.abs());
            let e = l * l + r * r;
            if (4_800..12_000).contains(&n) {
                early_energy += e;
            } else if (28_000..44_000).contains(&n) {
                late_energy += e;
            }
        }
        assert!(max_abs < 10.0, "FDN diverged: peak {max_abs}");
        (late_energy / early_energy.max(1e-12), max_abs)
    };

    let (low_retention, _) = measure_tail_retention(110.0);
    let (high_retention, _) = measure_tail_retention(9_000.0);
    assert!(
        high_retention < low_retention * 0.25,
        "expected high frequency decay faster than low: high_ret={high_retention}, low_ret={low_retention}"
    );
}

#[test]
fn ir_hot_swap_crossfade_click_free() {
    let mut ir_a_l = vec![0.0_f32; 256];
    let mut ir_a_r = vec![0.0_f32; 256];
    let mut ir_b_l = vec![0.0_f32; 256];
    let mut ir_b_r = vec![0.0_f32; 256];
    ir_a_l[0] = 0.6;
    ir_a_r[0] = 0.6;
    ir_b_l[0] = 0.55;
    ir_b_r[0] = 0.55;
    ir_b_l[24] = 0.15;
    ir_b_r[32] = 0.15;

    let set_a = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_a_l, &ir_a_r)
        .ok()
        .unwrap();
    let set_b = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_b_l, &ir_b_r)
        .ok()
        .unwrap();

    let mut engine = HybridSpatialReverbEngine::new(48_000, 8, 0xABCD)
        .ok()
        .unwrap();
    let early = EarlyReflectionSpec {
        pre_delay_ms: 0.0,
        early_level_db: 0.0,
        ..EarlyReflectionSpec::default()
    };
    let tail = FdnTailSpec {
        late_level_db: -120.0,
        dry_wet_pct: 100.0,
        ..FdnTailSpec::default()
    };
    engine.update_tail_params(&early, &tail);
    engine.snap_params_to_targets();
    engine.stage_partition_set(&set_a, 0).ok().unwrap();

    let mut phase = 0.0_f64;
    let phase_inc = TAU * 220.0 / 48_000.0;
    let mut in_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut in_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut out_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut out_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];

    let mut fill_sine = |l: &mut [f32; CONVOLVER_BLOCK_FRAMES],
                         r: &mut [f32; CONVOLVER_BLOCK_FRAMES]| {
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            let s = (phase.sin() * 0.4) as f32;
            l[i] = s;
            r[i] = s;
            phase += phase_inc;
        }
    };

    for _ in 0..4 {
        fill_sine(&mut in_l, &mut in_r);
        engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    }

    engine.stage_partition_set(&set_b, 256).ok().unwrap();
    assert_eq!(engine.telemetry_snapshot().crossfade_progress, 0.0);

    let mut prev_l = out_l[CONVOLVER_BLOCK_FRAMES - 1];
    let mut prev_r = out_r[CONVOLVER_BLOCK_FRAMES - 1];
    let mut max_step_delta = 0.0_f32;
    let mut progress_history = Vec::new();

    for _ in 0..4 {
        fill_sine(&mut in_l, &mut in_r);
        engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            max_step_delta = max_step_delta.max((out_l[i] - prev_l).abs());
            max_step_delta = max_step_delta.max((out_r[i] - prev_r).abs());
            prev_l = out_l[i];
            prev_r = out_r[i];
        }
        progress_history.push(engine.telemetry_snapshot().crossfade_progress);
    }

    assert!(
        progress_history[0] > 0.0 && progress_history[0] < 1.0,
        "expected mid-crossfade progress after 128/256 frames, got {:?}",
        progress_history
    );
    assert!(
        (progress_history[1] - 1.0).abs() <= 1e-6,
        "expected completed crossfade after 256 frames, got {:?}",
        progress_history
    );
    assert!(
        max_step_delta < 0.08,
        "detected click during IR crossfade: max_step_delta={max_step_delta}"
    );
}

#[test]
fn nan_inf_recovery_and_10s_silence_denormal_immunity() {
    let (ir_l, ir_r) = build_synthetic_ir(256, 0xDEAD_BEEF, 4.0);
    let set = UniformIrPartitionSet::from_time_domain_ir(48_000, &ir_l, &ir_r)
        .ok()
        .unwrap();

    let mut engine = HybridSpatialReverbEngine::new(48_000, 8, 0x4242)
        .ok()
        .unwrap();
    engine.stage_partition_set(&set, 0).ok().unwrap();

    let mut bad_in_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut bad_in_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    bad_in_l[0] = f32::NAN;
    bad_in_l[1] = f32::INFINITY;
    bad_in_l[2] = f32::NEG_INFINITY;
    bad_in_r[0] = f32::NEG_INFINITY;
    bad_in_r[1] = f32::NAN;
    bad_in_r[2] = f32::INFINITY;

    let mut out_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut out_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    engine.process_block(&bad_in_l, &bad_in_r, &mut out_l, &mut out_r);
    for i in 0..CONVOLVER_BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
    }

    let clean_in = [0.1_f32; CONVOLVER_BLOCK_FRAMES];
    engine.process_block(&clean_in, &clean_in, &mut out_l, &mut out_r);
    for i in 0..CONVOLVER_BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
    }

    engine.reset();
    let mut impulse_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let mut impulse_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    impulse_l[0] = 1.0;
    impulse_r[0] = 1.0;
    engine.process_block(&impulse_l, &impulse_r, &mut out_l, &mut out_r);

    let zeros = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
    let ten_seconds_blocks = (48_000 * 10) / CONVOLVER_BLOCK_FRAMES;
    for _ in 0..ten_seconds_blocks {
        engine.process_block(&zeros, &zeros, &mut out_l, &mut out_r);
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
            assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
        }
    }

    assert!(
        engine.all_internal_states_denormal_free(),
        "denormal or non-finite state remained after 10 seconds of silence"
    );

    assert_eq!(
        HybridSpatialReverbEngine::new(0, 4, 1).err(),
        Some(HybridReverbError::InvalidSampleRate(0))
    );
    assert_eq!(
        HybridSpatialReverbEngine::new(48_000, 0, 1).err(),
        Some(HybridReverbError::InvalidMaxPartitions(0))
    );
}
