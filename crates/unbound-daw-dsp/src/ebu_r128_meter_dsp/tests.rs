use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::KWeightingFilter;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::{
    ABSOLUTE_GATE_LUFS, BS1770_OFFSET_DB, EbuR128MeterConfig, EbuR128MeterDsp, EbuR128MeterError,
    INTEGRATED_RELATIVE_GATE_LU, LoudnessHistoryRing, LoudnessHistorySample, LoudnessThresholds,
    OversamplingFactor, SILENCE_FLOOR_DBFS, SILENCE_FLOOR_DBTP, SILENCE_FLOOR_LUFS,
    SUPPORTED_STANDARD_SAMPLE_RATES_HZ, StereoKWeightingFilter, energy_to_lufs, lufs_to_energy,
};

fn generate_stereo_sine(
    sample_rate_hz: f64,
    freq_hz: f64,
    amp_l: f64,
    amp_r: f64,
    phase_l: f64,
    phase_r: f64,
    frames: usize,
) -> (Vec<f64>, Vec<f64>) {
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    for n in 0..frames {
        let t = (n as f64) / sample_rate_hz;
        let w = 2.0 * PI * freq_hz * t;
        left[n] = amp_l * (w + phase_l).sin();
        right[n] = amp_r * (w + phase_r).sin();
    }
    (left, right)
}

fn generate_stereo_pink_noise(frames: usize, seed: u64, gain: f64) -> (Vec<f64>, Vec<f64>) {
    let mut rng_l = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut rng_r = DeterministicRng::derive(RenderSeed::new(seed), 0x5A5A_A5A5);
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];

    let mut b_l = [0.0_f64; 7];
    let mut b_r = [0.0_f64; 7];

    for n in 0..frames {
        let wl = rng_l.next_f64_bipolar();
        b_l[0] = 0.99886 * b_l[0] + wl * 0.0555179;
        b_l[1] = 0.99332 * b_l[1] + wl * 0.0750759;
        b_l[2] = 0.96900 * b_l[2] + wl * 0.1538520;
        b_l[3] = 0.86650 * b_l[3] + wl * 0.3104856;
        b_l[4] = 0.55000 * b_l[4] + wl * 0.5329522;
        b_l[5] = -0.7616 * b_l[5] - wl * 0.0168980;
        let pink_l = (b_l[0] + b_l[1] + b_l[2] + b_l[3] + b_l[4] + b_l[5] + b_l[6] + wl * 0.5362)
            * 0.11
            * gain;
        b_l[6] = wl * 0.115926;
        left[n] = pink_l.clamp(-0.99, 0.99);

        let wr = rng_r.next_f64_bipolar();
        b_r[0] = 0.99886 * b_r[0] + wr * 0.0555179;
        b_r[1] = 0.99332 * b_r[1] + wr * 0.0750759;
        b_r[2] = 0.96900 * b_r[2] + wr * 0.1538520;
        b_r[3] = 0.86650 * b_r[3] + wr * 0.3104856;
        b_r[4] = 0.55000 * b_r[4] + wr * 0.5329522;
        b_r[5] = -0.7616 * b_r[5] - wr * 0.0168980;
        let pink_r = (b_r[0] + b_r[1] + b_r[2] + b_r[3] + b_r[4] + b_r[5] + b_r[6] + wr * 0.5362)
            * 0.11
            * gain;
        b_r[6] = wr * 0.115926;
        right[n] = pink_r.clamp(-0.99, 0.99);
    }
    (left, right)
}

fn generate_step_signal(sample_rate_hz: f64, total_secs: usize) -> (Vec<f64>, Vec<f64>) {
    let sr = sample_rate_hz as usize;
    let frames = sr * total_secs;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    for n in 0..frames {
        let sec = n / sr;
        let amp = match sec % 4 {
            0 => 0.05,
            1 => 0.20,
            2 => 0.10,
            _ => 0.0001,
        };
        let t = (n as f64) / sample_rate_hz;
        let s = amp * (2.0 * PI * 1_000.0 * t).sin();
        left[n] = s;
        right[n] = s;
    }
    (left, right)
}

fn reference_bs1770_integrated_lufs(sample_rate_hz: f64, left: &[f64], right: &[f64]) -> f64 {
    let hop = (sample_rate_hz * 0.1).round() as usize;
    let mut kw = StereoKWeightingFilter::new(sample_rate_hz);
    let mut hop_energies = Vec::new();
    let mut sum_l = 0.0;
    let mut sum_r = 0.0;
    let mut count = 0_usize;
    for (&l, &r) in left.iter().zip(right.iter()) {
        let (kl, kr) = kw.process_stereo(l, r);
        sum_l += kl * kl;
        sum_r += kr * kr;
        count += 1;
        if count == hop {
            hop_energies.push((sum_l + sum_r) / (hop as f64));
            sum_l = 0.0;
            sum_r = 0.0;
            count = 0;
        }
    }
    let abs_energy = lufs_to_energy(ABSOLUTE_GATE_LUFS);
    let mut blocks = Vec::new();
    for i in 3..hop_energies.len() {
        let z = (hop_energies[i - 3] + hop_energies[i - 2] + hop_energies[i - 1] + hop_energies[i])
            * 0.25;
        if z > abs_energy {
            blocks.push(z);
        }
    }
    if blocks.is_empty() {
        return SILENCE_FLOOR_LUFS;
    }
    let mean_abs = blocks.iter().sum::<f64>() / (blocks.len() as f64);
    let rel_lufs = BS1770_OFFSET_DB + 10.0 * mean_abs.log10() + INTEGRATED_RELATIVE_GATE_LU;
    let rel_energy = lufs_to_energy(rel_lufs);
    let gated: Vec<f64> = blocks.into_iter().filter(|&z| z > rel_energy).collect();
    if gated.is_empty() {
        return SILENCE_FLOOR_LUFS;
    }
    let mean_rel = gated.iter().sum::<f64>() / (gated.len() as f64);
    energy_to_lufs(mean_rel)
}

#[test]
fn rt_process_block_zero_allocations_under_assert_no_alloc() {
    let sample_rate_hz = 48_000.0;
    let config = EbuR128MeterConfig {
        sample_rate_hz,
        oversampling: OversamplingFactor::X4,
        history_capacity: 16,
        max_exact_gate_blocks: 128,
        thresholds: LoudnessThresholds::default(),
    };
    let mut meter = EbuR128MeterDsp::new(config).ok().unwrap();
    let (left, right) =
        generate_stereo_sine(sample_rate_hz, 1_000.0, 0.1, 0.1, 0.0, 0.0, 48_000 * 4);
    let left_f32: Vec<f32> = left.iter().take(BLOCK_FRAMES).map(|&v| v as f32).collect();
    let right_f32: Vec<f32> = right.iter().take(BLOCK_FRAMES).map(|&v| v as f32).collect();
    let mut interleaved = vec![0.0_f64; BLOCK_FRAMES * 2];
    for i in 0..BLOCK_FRAMES {
        interleaved[i * 2] = left[i];
        interleaved[i * 2 + 1] = right[i];
    }
    let mut history_scratch = [LoudnessHistorySample::default(); 16];

    let mut overflow_meter = EbuR128MeterDsp::new(EbuR128MeterConfig {
        sample_rate_hz,
        oversampling: OversamplingFactor::X8,
        history_capacity: 8,
        max_exact_gate_blocks: 6,
        thresholds: LoudnessThresholds::default(),
    })
    .ok()
    .unwrap();

    assert_no_alloc(|| {
        for chunk_idx in 0..(left.len() / BLOCK_FRAMES) {
            let start = chunk_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            let res = meter.process_block(&left[start..end], &right[start..end]);
            assert!(res.is_ok());
            let res_ov = overflow_meter.process_block(&left[start..end], &right[start..end]);
            assert!(res_ov.is_ok());
        }
        let res_f32 = meter.process_block_f32(&left_f32, &right_f32);
        assert!(res_f32.is_ok());
        let res_interleaved = meter.process_interleaved(&interleaved);
        assert!(res_interleaved.is_ok());
        let _snap = meter.snapshot();
        let copied = meter
            .history()
            .copy_chronological_into(&mut history_scratch);
        assert!(copied > 0);
        meter.clear_exceed_latches();
        meter.reset();
        overflow_meter.reset();
    });
}

#[test]
fn k_weighting_matches_telemetry_baseline_across_standard_sample_rates() {
    for sr in SUPPORTED_STANDARD_SAMPLE_RATES_HZ {
        let sr_f64 = f64::from(sr);
        let sample_rate = SampleRate::new(sr).ok().unwrap();
        let mut baseline_l = KWeightingFilter::new(sample_rate);
        let mut baseline_r = KWeightingFilter::new(sample_rate);
        let mut ours = StereoKWeightingFilter::new(sr_f64);

        let frames = 4_096;
        let mut max_err = 0.0_f64;
        for n in 0..frames {
            let t = (n as f64) / sr_f64;
            let xl = 0.35 * (2.0 * PI * 120.0 * t).sin() + 0.25 * (2.0 * PI * 3_500.0 * t).sin();
            let xr = 0.20 * (2.0 * PI * 60.0 * t).cos() + 0.30 * (2.0 * PI * 8_000.0 * t).sin();
            let bl = baseline_l.process(xl);
            let br = baseline_r.process(xr);
            let (ol, or) = ours.process_stereo(xl, xr);
            max_err = max_err.max((bl - ol).abs()).max((br - or).abs());
        }
        assert!(
            max_err < 1e-12,
            "K-weighting mismatch at {sr} Hz: max_err={max_err}"
        );
    }
}

#[test]
fn itu_bs1770_4_1khz_minus20_dbfs_stereo_sine_accuracy() {
    let amp = 10.0_f64.powf(-20.0 / 20.0);
    for sr in SUPPORTED_STANDARD_SAMPLE_RATES_HZ {
        let sr_f64 = f64::from(sr);
        let frames = (sr as usize) * 4;
        let (left, right) = generate_stereo_sine(sr_f64, 1_000.0, amp, amp, 0.0, 0.0, frames);
        let config = EbuR128MeterConfig::for_sample_rate(sr_f64);
        let snap = EbuR128MeterDsp::measure_offline(config, &left, &right)
            .ok()
            .unwrap();

        assert!(
            (snap.momentary_lufs - (-20.0)).abs() < 0.12,
            "sr={sr} momentary={}",
            snap.momentary_lufs
        );
        assert!(
            (snap.short_term_lufs - (-20.0)).abs() < 0.12,
            "sr={sr} short_term={}",
            snap.short_term_lufs
        );
        assert!(
            (snap.integrated_lufs - (-20.0)).abs() < 0.12,
            "sr={sr} integrated={}",
            snap.integrated_lufs
        );
        assert!(
            snap.lra_lu < 0.05,
            "sr={sr} constant tone LRA should be near 0, got {}",
            snap.lra_lu
        );
        assert!(
            (snap.sample_peak_dbfs - (-20.0)).abs() < 0.05,
            "sr={sr} sample_peak={}",
            snap.sample_peak_dbfs
        );
        assert!(
            (snap.phase_correlation - 1.0).abs() < 1e-6,
            "sr={sr} corr={}",
            snap.phase_correlation
        );
    }
}

#[test]
fn dual_gating_absolute_and_relative_thresholds() {
    let sr = 48_000.0;
    let config = EbuR128MeterConfig::for_sample_rate(sr);

    let quiet_amp = 10.0_f64.powf(-75.0 / 20.0);
    let (ql, qr) = generate_stereo_sine(sr, 1_000.0, quiet_amp, quiet_amp, 0.0, 0.0, 48_000 * 2);
    let snap_quiet = EbuR128MeterDsp::measure_offline(config, &ql, &qr)
        .ok()
        .unwrap();
    assert_eq!(snap_quiet.valid_integrated_blocks, 0);
    assert_eq!(snap_quiet.integrated_lufs, SILENCE_FLOOR_LUFS);

    let loud_amp = 10.0_f64.powf(-14.0 / 20.0);
    let mid_amp = 10.0_f64.powf(-30.0 / 20.0);
    let (mut l_loud, mut r_loud) =
        generate_stereo_sine(sr, 1_000.0, loud_amp, loud_amp, 0.0, 0.0, 48_000 * 2);
    let (l_mid, r_mid) = generate_stereo_sine(sr, 1_000.0, mid_amp, mid_amp, 0.0, 0.0, 48_000 * 2);
    l_loud.extend_from_slice(&l_mid);
    r_loud.extend_from_slice(&r_mid);

    let snap_gated = EbuR128MeterDsp::measure_offline(config, &l_loud, &r_loud)
        .ok()
        .unwrap();
    let ref_gated = reference_bs1770_integrated_lufs(sr, &l_loud, &r_loud);
    assert!(
        (snap_gated.integrated_lufs - ref_gated).abs() <= 1e-6,
        "gated integrated should match BS.1770-4 reference: got {}, ref {}",
        snap_gated.integrated_lufs,
        ref_gated
    );
    assert!(
        snap_gated.valid_integrated_blocks <= 20,
        "relative gate should reject -30 LUFS tail blocks; got {} valid blocks",
        snap_gated.valid_integrated_blocks
    );
    assert!(
        (snap_gated.integrated_lufs - (-14.0)).abs() < 0.5,
        "relative gate should reject -30 LUFS tail; got {}",
        snap_gated.integrated_lufs
    );
}

#[test]
fn ebu_tech_3342_lra_measures_dynamic_range() {
    let sr = 48_000.0;
    let config = EbuR128MeterConfig::for_sample_rate(sr);
    let loud_amp = 10.0_f64.powf(-14.0 / 20.0);
    let soft_amp = 10.0_f64.powf(-24.0 / 20.0);

    let mut left = Vec::with_capacity(48_000 * 16);
    let mut right = Vec::with_capacity(48_000 * 16);
    for seg in 0..4 {
        let amp = if seg % 2 == 0 { loud_amp } else { soft_amp };
        let (sl, sr_buf) = generate_stereo_sine(sr, 1_000.0, amp, amp, 0.0, 0.0, 48_000 * 4);
        left.extend_from_slice(&sl);
        right.extend_from_slice(&sr_buf);
    }

    let snap = EbuR128MeterDsp::measure_offline(config, &left, &right)
        .ok()
        .unwrap();
    assert!(snap.valid_lra_blocks > 100);
    assert!(
        snap.lra_lu >= 8.0 && snap.lra_lu <= 11.0,
        "expected ~10 LU LRA for -14/-24 dBFS alternation, got {}",
        snap.lra_lu
    );
}

#[test]
fn true_peak_4x_and_8x_detect_inter_sample_peak_overshoot() {
    let sr = 48_000.0;
    let frames = 4_096;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    for n in 0..frames {
        let s = (PI * 0.5 * (n as f64) + PI * 0.25).sin();
        left[n] = s;
        right[n] = s;
    }

    for oversampling in [OversamplingFactor::X4, OversamplingFactor::X8] {
        let config = EbuR128MeterConfig {
            sample_rate_hz: sr,
            oversampling,
            ..EbuR128MeterConfig::default()
        };
        let snap = EbuR128MeterDsp::measure_offline(config, &left, &right)
            .ok()
            .unwrap();
        assert!(
            (snap.sample_peak_dbfs - (-3.0103)).abs() < 0.02,
            "sample peak should be -3.01 dBFS, got {}",
            snap.sample_peak_dbfs
        );
        assert!(
            snap.true_peak_dbtp > -0.15 && snap.true_peak_dbtp < 0.25,
            "oversampling={oversampling:?} should detect ~0 dBTP overshoot, got {}",
            snap.true_peak_dbtp
        );
        assert!(snap.true_peak_dbtp > snap.sample_peak_dbfs + 2.8);
    }
}

#[test]
fn rt_128_frame_chunking_matches_offline_within_1e_6() {
    let sr = 48_000.0;
    let config = EbuR128MeterConfig::for_sample_rate(sr);

    let signals = [
        (
            "sine",
            generate_stereo_sine(sr, 1_000.0, 0.12, 0.12, 0.0, 0.0, 48_000 * 4),
        ),
        (
            "pink_noise",
            generate_stereo_pink_noise(48_000 * 4, 0xCAFE_BABE_1234_5678, 0.7),
        ),
        ("step", generate_step_signal(sr, 4)),
    ];

    for (label, (left, right)) in signals {
        let offline = EbuR128MeterDsp::measure_offline(config, &left, &right)
            .ok()
            .unwrap();
        let ref_integrated = reference_bs1770_integrated_lufs(sr, &left, &right);

        let mut rt_meter = EbuR128MeterDsp::new(config).ok().unwrap();
        let mut offset = 0;
        while offset < left.len() {
            let end = (offset + BLOCK_FRAMES).min(left.len());
            rt_meter
                .process_block(&left[offset..end], &right[offset..end])
                .ok()
                .unwrap();
            offset = end;
        }
        let rt = rt_meter.snapshot();

        assert!(
            (rt.momentary_lufs - offline.momentary_lufs).abs() <= 1e-6,
            "{label} momentary mismatch"
        );
        assert!(
            (rt.short_term_lufs - offline.short_term_lufs).abs() <= 1e-6,
            "{label} short_term mismatch"
        );
        assert!(
            (rt.integrated_lufs - offline.integrated_lufs).abs() <= 1e-6,
            "{label} integrated mismatch"
        );
        assert!(
            (rt.integrated_lufs - ref_integrated).abs() <= 1e-6,
            "{label} integrated vs reference mismatch: rt={} ref={}",
            rt.integrated_lufs,
            ref_integrated
        );
        assert!(
            (rt.lra_lu - offline.lra_lu).abs() <= 1e-6,
            "{label} lra mismatch"
        );
        assert!(
            (rt.true_peak_dbtp - offline.true_peak_dbtp).abs() <= 1e-6,
            "{label} true_peak mismatch"
        );
        assert!(
            (rt.sample_peak_dbfs - offline.sample_peak_dbfs).abs() <= 1e-6,
            "{label} sample_peak mismatch"
        );
        assert!(
            (rt.plr_lu - offline.plr_lu).abs() <= 1e-6,
            "{label} plr mismatch"
        );
        assert!(
            (rt.phase_correlation - offline.phase_correlation).abs() <= 1e-6,
            "{label} phase_correlation mismatch"
        );
    }
}

#[test]
fn numerical_immunity_nan_inf_denormal_and_silence() {
    let sr = 48_000.0;
    let mut meter = EbuR128MeterDsp::new_for_sample_rate(sr).ok().unwrap();

    let silence = vec![0.0_f64; 48_000];
    let snap_silent = meter.process_block(&silence, &silence).ok().unwrap();
    assert_eq!(snap_silent.momentary_lufs, SILENCE_FLOOR_LUFS);
    assert_eq!(snap_silent.short_term_lufs, SILENCE_FLOOR_LUFS);
    assert_eq!(snap_silent.integrated_lufs, SILENCE_FLOOR_LUFS);
    assert_eq!(snap_silent.true_peak_dbtp, SILENCE_FLOOR_DBTP);
    assert_eq!(snap_silent.sample_peak_dbfs, SILENCE_FLOOR_DBFS);
    assert_eq!(snap_silent.phase_correlation, 0.0);

    let mut hostile_l = vec![0.0_f64; BLOCK_FRAMES * 4];
    let mut hostile_r = vec![0.0_f64; BLOCK_FRAMES * 4];
    hostile_l[0] = f64::NAN;
    hostile_r[0] = f64::INFINITY;
    hostile_l[1] = f64::NEG_INFINITY;
    hostile_r[1] = f64::NAN;
    for i in 2..hostile_l.len() {
        hostile_l[i] = 1e-310;
        hostile_r[i] = -1e-308;
    }

    let snap_hostile = meter.process_block(&hostile_l, &hostile_r).ok().unwrap();
    assert!(snap_hostile.momentary_lufs.is_finite());
    assert!(snap_hostile.short_term_lufs.is_finite());
    assert!(snap_hostile.integrated_lufs.is_finite());
    assert!(snap_hostile.lra_lu.is_finite());
    assert!(snap_hostile.true_peak_dbtp.is_finite());
    assert!(snap_hostile.sample_peak_dbfs.is_finite());
    assert!(snap_hostile.plr_lu.is_finite());
    assert!(snap_hostile.phase_correlation.is_finite());

    let amp = 0.1;
    let (sl, sr_buf) = generate_stereo_sine(sr, 1_000.0, amp, amp, 0.0, 0.0, 48_000 * 2);
    let snap_recovered = meter.process_block(&sl, &sr_buf).ok().unwrap();
    assert!((snap_recovered.momentary_lufs - (-20.0)).abs() < 0.15);
    assert!(snap_recovered.integrated_lufs.is_finite());
}

#[test]
fn phase_correlation_exceed_latches_and_history_ring_work() {
    let sr = 48_000.0;
    let config = EbuR128MeterConfig {
        sample_rate_hz: sr,
        history_capacity: 5,
        thresholds: LoudnessThresholds {
            target_lufs: -18.0,
            max_momentary_lufs: -16.0,
            max_short_term_lufs: -16.0,
            max_true_peak_dbtp: -6.0,
            max_sample_peak_dbfs: -6.0,
        },
        ..EbuR128MeterConfig::default()
    };

    let (l_anti, r_anti) = generate_stereo_sine(sr, 1_000.0, 0.2, 0.2, 0.0, PI, 48_000);
    let snap_anti = EbuR128MeterDsp::measure_offline(config, &l_anti, &r_anti)
        .ok()
        .unwrap();
    assert!((snap_anti.phase_correlation - (-1.0)).abs() < 1e-6);

    let (l_quad, r_quad) = generate_stereo_sine(sr, 1_000.0, 0.2, 0.2, 0.0, PI * 0.5, 48_000);
    let snap_quad = EbuR128MeterDsp::measure_offline(config, &l_quad, &r_quad)
        .ok()
        .unwrap();
    assert!(snap_quad.phase_correlation.abs() < 0.02);

    let (l_hot, r_hot) = generate_stereo_sine(sr, 1_000.0, 0.8, 0.8, 0.0, 0.0, 48_000 * 4);
    let mut meter = EbuR128MeterDsp::new(config).ok().unwrap();
    let snap_hot = meter.process_block(&l_hot, &r_hot).ok().unwrap();
    assert!(snap_hot.exceed_flags.any_exceeded());
    assert!(snap_hot.exceed_flags.true_peak_exceeded);
    assert!(snap_hot.exceed_flags.sample_peak_exceeded);
    assert!(snap_hot.exceed_flags.momentary_exceeded);
    assert!(snap_hot.exceed_flags.short_term_exceeded);
    assert!(snap_hot.exceed_flags.integrated_exceeded);

    meter.clear_exceed_latches();
    assert!(!meter.snapshot().exceed_flags.any_exceeded());

    assert_eq!(meter.history().len(), 5);
    let mut dst = [LoudnessHistorySample::default(); 5];
    let copied = meter.history().copy_chronological_into(&mut dst);
    assert_eq!(copied, 5);
    for i in 1..5 {
        assert!(dst[i].timestamp_secs > dst[i - 1].timestamp_secs);
    }

    let mut ring = LoudnessHistoryRing::new(3).ok().unwrap();
    for i in 1..=5 {
        ring.push(LoudnessHistorySample {
            timestamp_secs: i as f64,
            ..LoudnessHistorySample::default()
        });
    }
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.get_chronological(0).unwrap().timestamp_secs, 3.0);
    assert_eq!(ring.get_chronological(2).unwrap().timestamp_secs, 5.0);
    assert_eq!(ring.latest().unwrap().timestamp_secs, 5.0);
}

#[test]
fn config_and_input_validation_errors() {
    assert!(matches!(
        EbuR128MeterDsp::new_for_sample_rate(0.0),
        Err(EbuR128MeterError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        EbuR128MeterDsp::new_for_sample_rate(f64::NAN),
        Err(EbuR128MeterError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        EbuR128MeterDsp::new(EbuR128MeterConfig {
            history_capacity: 0,
            ..EbuR128MeterConfig::default()
        }),
        Err(EbuR128MeterError::InvalidHistoryCapacity)
    ));
    assert!(matches!(
        EbuR128MeterDsp::new(EbuR128MeterConfig {
            max_exact_gate_blocks: 0,
            ..EbuR128MeterConfig::default()
        }),
        Err(EbuR128MeterError::InvalidGateCapacity)
    ));
    let mut meter = EbuR128MeterDsp::new_for_sample_rate(48_000.0).ok().unwrap();
    assert!(matches!(
        meter.set_thresholds(LoudnessThresholds {
            target_lufs: f64::NAN,
            ..LoudnessThresholds::default()
        }),
        Err(EbuR128MeterError::InvalidThreshold { .. })
    ));
    assert!(matches!(
        meter.process_block(&[0.0; 4], &[0.0; 3]),
        Err(EbuR128MeterError::MismatchedChannelLength { .. })
    ));
    assert!(matches!(
        meter.process_interleaved(&[0.0; 3]),
        Err(EbuR128MeterError::OddInterleavedLength { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ebu_r128_meter_dsp");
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
    let prod_forbidden = [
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
        for forbidden in universal_forbidden {
            assert!(
                !content.contains(forbidden),
                "forbidden token '{forbidden}' found in {name}"
            );
        }
        if name != "tests.rs" {
            for forbidden in prod_forbidden {
                assert!(
                    !content.contains(forbidden),
                    "forbidden prod token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert_eq!(checked_files.len(), 8);
    for expected in [
        "mod.rs",
        "config.rs",
        "error.rs",
        "k_weighting.rs",
        "true_peak.rs",
        "gating.rs",
        "engine.rs",
        "tests.rs",
    ] {
        assert!(
            checked_files.contains(expected),
            "missing expected file {expected}"
        );
    }
}
