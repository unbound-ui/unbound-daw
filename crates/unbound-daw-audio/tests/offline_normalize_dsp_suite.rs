#[allow(dead_code)]
#[path = "../src/offline_normalize_dsp/mod.rs"]
mod offline_normalize_dsp;

use offline_normalize_dsp::{
    DEFAULT_ATTACK_MS, DEFAULT_CEILING_DBTP, DEFAULT_MAX_GAIN_BOOST_DB, DEFAULT_MAX_GAIN_CUT_DB,
    DEFAULT_RELEASE_MS, DEFAULT_SAMPLE_RATE_HZ, DEFAULT_SILENCE_GATE_LUFS, DEFAULT_TARGET_LUFS,
    DENORMAL_FLOOR_F32, FadeCurve, MAX_ATTACK_MS, MAX_CEILING_DBTP, MAX_CHANNELS,
    MAX_GAIN_BOOST_DB, MAX_GAIN_CUT_DB, MAX_RELEASE_MS, MAX_SAMPLE_RATE_HZ, MAX_SILENCE_GATE_LUFS,
    MAX_TARGET_LUFS, MIN_ATTACK_MS, MIN_CEILING_DBTP, MIN_DB_FLOOR, MIN_GAIN_BOOST_DB,
    MIN_GAIN_CUT_DB, MIN_LINEAR_DB_FLOOR, MIN_RELEASE_MS, MIN_SAMPLE_RATE_HZ,
    MIN_SILENCE_GATE_LUFS, MIN_TARGET_LUFS, OfflineLufsMeter, OfflineNormalizeConfig,
    OfflineNormalizeError, OfflineNormalizeProcessor, compute_fade_gain,
    compute_normalize_gain_plan, db_to_linear, evaluate_fade_curve, linear_to_db,
    sanitize_buffer_in_place, sanitize_sample, sanitize_sample_value,
};

fn build_multi_tone_interleaved(
    frames: usize,
    channels: usize,
    sample_rate_hz: f32,
    amp: f32,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        let t = i as f32 / sample_rate_hz;
        let low = (core::f32::consts::TAU * 220.0 * t).sin() * 0.55;
        let mid = (core::f32::consts::TAU * 1_970.0 * t + 0.3).sin() * 0.35;
        let high = (core::f32::consts::TAU * 9_300.0 * t + 1.1).sin() * 0.25;
        for ch in 0..channels {
            let weight = 0.65 + 0.35 * ((ch % 4) as f32 / 3.0);
            let sign = if ch % 2 == 1 { -1.0 } else { 1.0 };
            out.push((low + mid + high) * amp * weight * sign);
        }
    }
    out
}

fn process_interleaved_fixed_chunks(
    channels: usize,
    config: OfflineNormalizeConfig,
    measured_lufs: f32,
    input: &[f32],
    chunk_frames: usize,
) -> Result<(Vec<f32>, OfflineNormalizeProcessor), OfflineNormalizeError> {
    let total_frames = (input.len() / channels) as u64;
    let mut processor =
        OfflineNormalizeProcessor::new(channels, config, measured_lufs, total_frames)?;
    let mut out = input.to_vec();
    let chunk_samples = chunk_frames * channels;
    let mut offset = 0;
    while offset < out.len() {
        let end = (offset + chunk_samples).min(out.len());
        processor.process_interleaved(&mut out[offset..end])?;
        offset = end;
    }
    Ok((out, processor))
}

fn process_interleaved_variable_chunks(
    channels: usize,
    config: OfflineNormalizeConfig,
    measured_lufs: f32,
    input: &[f32],
    pattern: &[usize],
) -> Result<(Vec<f32>, OfflineNormalizeProcessor), OfflineNormalizeError> {
    let total_frames = (input.len() / channels) as u64;
    let mut processor =
        OfflineNormalizeProcessor::new(channels, config, measured_lufs, total_frames)?;
    let mut out = input.to_vec();
    let mut offset = 0;
    let mut pat_idx = 0;
    while offset < out.len() {
        let step_frames = pattern[pat_idx % pattern.len()];
        pat_idx += 1;
        let end = (offset + step_frames * channels).min(out.len());
        processor.process_interleaved(&mut out[offset..end])?;
        offset = end;
    }
    Ok((out, processor))
}

fn assert_clean_bounded_buffer(samples: &[f32], ceiling_linear: f32) {
    for sample in samples {
        assert!(sample.is_finite());
        assert!(!sample.is_subnormal());
        if *sample == 0.0 {
            assert_eq!(sample.to_bits(), 0.0_f32.to_bits());
        } else {
            assert!(sample.abs() >= DENORMAL_FLOOR_F32);
        }
        assert!(sample.abs() <= ceiling_linear + 1.0e-7);
    }
}

fn assert_bit_exact(lhs: &[f32], rhs: &[f32]) {
    assert_eq!(lhs.len(), rhs.len());
    for i in 0..lhs.len() {
        assert_eq!(lhs[i].to_bits(), rhs[i].to_bits());
    }
}

#[test]
fn lufs_gain_clamping_covers_nominal_boost_cut_and_exact_target() {
    let config = OfflineNormalizeConfig {
        target_lufs: -14.0,
        max_gain_boost_db: 10.0,
        max_gain_cut_db: 16.0,
        silence_gate_lufs: -65.0,
        ..OfflineNormalizeConfig::default()
    };

    let exact = compute_normalize_gain_plan(-14.0, &config);
    assert!(!exact.clamped_high);
    assert!(!exact.clamped_low);
    assert!(!exact.silence_bypassed);
    assert!(!exact.input_non_finite);
    assert_eq!(exact.raw_delta_db.to_bits(), 0.0_f32.to_bits());
    assert_eq!(exact.applied_gain_db.to_bits(), 0.0_f32.to_bits());
    assert!((exact.applied_gain_linear - 1.0).abs() < 1.0e-6);

    let boost_exact = compute_normalize_gain_plan(-24.0, &config);
    assert!(!boost_exact.clamped_high);
    assert!(!boost_exact.clamped_low);
    assert!((boost_exact.applied_gain_db - 10.0).abs() < 1.0e-6);

    let boost_clamped = compute_normalize_gain_plan(-50.0, &config);
    assert!(boost_clamped.clamped_high);
    assert!(!boost_clamped.clamped_low);
    assert!(!boost_clamped.silence_bypassed);
    assert!((boost_clamped.raw_delta_db - 36.0).abs() < 1.0e-6);
    assert_eq!(boost_clamped.applied_gain_db, 10.0);
    assert!((boost_clamped.applied_gain_linear - db_to_linear(10.0)).abs() < 1.0e-6);

    let cut_exact = compute_normalize_gain_plan(2.0, &config);
    assert!(!cut_exact.clamped_high);
    assert!(!cut_exact.clamped_low);
    assert!((cut_exact.applied_gain_db + 16.0).abs() < 1.0e-6);

    let cut_clamped = compute_normalize_gain_plan(12.0, &config);
    assert!(!cut_clamped.clamped_high);
    assert!(cut_clamped.clamped_low);
    assert!(!cut_clamped.silence_bypassed);
    assert!((cut_clamped.raw_delta_db + 26.0).abs() < 1.0e-6);
    assert_eq!(cut_clamped.applied_gain_db, -16.0);
    assert!((cut_clamped.applied_gain_linear - db_to_linear(-16.0)).abs() < 1.0e-6);
}

#[test]
fn silence_gate_boundary_and_silent_buffer_bypass() {
    let config = OfflineNormalizeConfig {
        target_lufs: -12.0,
        max_gain_boost_db: 24.0,
        max_gain_cut_db: 24.0,
        silence_gate_lufs: -60.0,
        ..OfflineNormalizeConfig::default()
    };

    let below = compute_normalize_gain_plan(-60.5, &config);
    assert!(below.silence_bypassed);
    assert!(!below.input_non_finite);
    assert_eq!(below.applied_gain_db.to_bits(), 0.0_f32.to_bits());
    assert_eq!(below.applied_gain_linear, 1.0);

    let at_gate = compute_normalize_gain_plan(-60.0, &config);
    assert!(at_gate.silence_bypassed);
    assert!(!at_gate.input_non_finite);
    assert_eq!(at_gate.applied_gain_linear, 1.0);

    let above = compute_normalize_gain_plan(-59.9, &config);
    assert!(!above.silence_bypassed);
    assert!(above.clamped_high);
    assert_eq!(above.applied_gain_db, 24.0);

    let meter_res = OfflineLufsMeter::new(DEFAULT_SAMPLE_RATE_HZ, 2);
    assert!(meter_res.is_ok());
    let mut meter = match meter_res {
        Ok(m) => m,
        Err(_) => return,
    };
    let silent = vec![0.0_f32; 512];
    assert!(meter.push_interleaved(&silent).is_ok());
    assert_eq!(meter.frames_measured(), 256);
    assert_eq!(meter.sanitized_samples(), 0);
    let measured = meter.measured_lufs();
    assert_eq!(measured, MIN_DB_FLOOR);

    let plan = compute_normalize_gain_plan(measured, &config);
    assert!(plan.silence_bypassed);
    assert_eq!(plan.applied_gain_linear, 1.0);

    let res = process_interleaved_fixed_chunks(2, config, measured, &silent, 64);
    assert!(res.is_ok());
    let (out, proc_state) = match res {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_clean_bounded_buffer(&out, proc_state.ceiling_linear());
    for sample in &out {
        assert_eq!(sample.to_bits(), 0.0_f32.to_bits());
    }
    assert_eq!(proc_state.stats().limited_frames, 0);
    assert_eq!(proc_state.stats().input_peak_linear, 0.0);
    assert_eq!(proc_state.stats().output_peak_linear, 0.0);
}

#[test]
fn lufs_meter_weighting_chunking_invariance_and_reset() {
    let channels = 6;
    let frames = 2048;
    let mut surround = vec![0.0_f32; frames * channels];
    for i in 0..frames {
        let t = i as f32 / DEFAULT_SAMPLE_RATE_HZ;
        let tone = (core::f32::consts::TAU * 1_000.0 * t).sin() * 0.2;
        surround[i * channels] = tone;
        surround[i * channels + 1] = tone;
    }

    let mut lfe_only = vec![0.0_f32; frames * channels];
    for i in 0..frames {
        let t = i as f32 / DEFAULT_SAMPLE_RATE_HZ;
        lfe_only[i * channels + 3] = (core::f32::consts::TAU * 80.0 * t).sin() * 0.8;
    }

    let mut rear_only = vec![0.0_f32; frames * channels];
    for i in 0..frames {
        let t = i as f32 / DEFAULT_SAMPLE_RATE_HZ;
        let tone = (core::f32::consts::TAU * 1_000.0 * t).sin() * 0.2;
        rear_only[i * channels + 4] = tone;
        rear_only[i * channels + 5] = tone;
    }

    let m_front = OfflineLufsMeter::new(DEFAULT_SAMPLE_RATE_HZ, channels);
    let m_lfe = OfflineLufsMeter::new(DEFAULT_SAMPLE_RATE_HZ, channels);
    let m_rear = OfflineLufsMeter::new(DEFAULT_SAMPLE_RATE_HZ, channels);
    assert!(m_front.is_ok() && m_lfe.is_ok() && m_rear.is_ok());
    let (mut front, mut lfe, mut rear) = match (m_front, m_lfe, m_rear) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => return,
    };

    assert!(front.push_interleaved(&surround).is_ok());
    assert!(lfe.push_interleaved(&lfe_only).is_ok());
    assert!(rear.push_interleaved(&rear_only).is_ok());

    assert_eq!(lfe.measured_lufs(), MIN_DB_FLOOR);
    assert!(rear.measured_lufs() > front.measured_lufs() + 1.0);
    assert!(rear.measured_lufs() < front.measured_lufs() + 2.0);

    let full_lufs = front.measured_lufs();
    front.reset();
    assert_eq!(front.frames_measured(), 0);
    assert_eq!(front.sanitized_samples(), 0);
    assert_eq!(front.measured_lufs(), MIN_DB_FLOOR);

    let mut offset = 0;
    let step = 73 * channels;
    while offset < surround.len() {
        let end = (offset + step).min(surround.len());
        assert!(front.push_interleaved(&surround[offset..end]).is_ok());
        offset = end;
    }
    assert_eq!(front.measured_lufs().to_bits(), full_lufs.to_bits());
}

#[test]
fn chunking_invariance_interleaved_variable_planar_and_reset() {
    let config = OfflineNormalizeConfig {
        sample_rate_hz: 48_000.0,
        target_lufs: -10.0,
        true_peak_ceiling_dbtp: -1.5,
        max_gain_boost_db: 15.0,
        max_gain_cut_db: 24.0,
        limiter_attack_ms: 0.3,
        limiter_release_ms: 35.0,
        fade_in_samples: 47,
        fade_out_samples: 83,
        fade_curve: FadeCurve::SCurve,
        ..OfflineNormalizeConfig::default()
    };

    for channels in [1_usize, 2, 6, MAX_CHANNELS] {
        let frames = 384;
        let mut input = build_multi_tone_interleaved(frames, channels, 48_000.0, 0.75);
        input[0] = f32::NAN;
        input[channels] = f32::INFINITY;
        input[channels * 2] = f32::from_bits(5);
        let last_idx = input.len() - 1;
        input[last_idx] = f32::NEG_INFINITY;

        let full = process_interleaved_fixed_chunks(channels, config, -22.0, &input, frames);
        assert!(full.is_ok());
        let (full_out, full_proc) = match full {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_clean_bounded_buffer(&full_out, full_proc.ceiling_linear());

        for chunk_frames in [1, 3, 7, 16, 31, 63, 127, 257] {
            let chunked =
                process_interleaved_fixed_chunks(channels, config, -22.0, &input, chunk_frames);
            assert!(chunked.is_ok());
            let (chunk_out, chunk_proc) = match chunked {
                Ok(v) => v,
                Err(_) => return,
            };
            assert_bit_exact(&full_out, &chunk_out);
            assert_eq!(full_proc.stats(), chunk_proc.stats());
        }

        let irregular = process_interleaved_variable_chunks(
            channels,
            config,
            -22.0,
            &input,
            &[0, 1, 5, 0, 17, 2, 41, 11],
        );
        assert!(irregular.is_ok());
        let (irr_out, irr_proc) = match irregular {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_bit_exact(&full_out, &irr_out);
        assert_eq!(full_proc.stats(), irr_proc.stats());
    }

    let stereo_frames = 300;
    let stereo_input = build_multi_tone_interleaved(stereo_frames, 2, 48_000.0, 0.6);
    let mut p_res = OfflineNormalizeProcessor::new(2, config, -18.0, stereo_frames as u64);
    assert!(p_res.is_ok());
    let mut p = match &mut p_res {
        Ok(v) => *v,
        Err(_) => return,
    };

    let mut pass1 = stereo_input.clone();
    assert!(p.process_interleaved(&mut pass1).is_ok());
    let stats1 = p.stats();
    p.reset();
    assert_eq!(p.frame_index(), 0);
    assert_eq!(p.stats().frames_processed, 0);

    let mut pass2 = stereo_input.clone();
    assert!(p.process_interleaved(&mut pass2).is_ok());
    assert_bit_exact(&pass1, &pass2);
    assert_eq!(stats1, p.stats());

    let mut left = Vec::with_capacity(stereo_frames);
    let mut right = Vec::with_capacity(stereo_frames);
    for i in 0..stereo_frames {
        left.push(stereo_input[i * 2]);
        right.push(stereo_input[i * 2 + 1]);
    }
    p.reset();
    let split = 71;
    let (l0, l1) = left.split_at_mut(split);
    let (r0, r1) = right.split_at_mut(split);
    let mut s0: [&mut [f32]; 2] = [l0, r0];
    let mut s1: [&mut [f32]; 2] = [l1, r1];
    assert!(p.process_planar(&mut s0).is_ok());
    assert!(p.process_planar(&mut s1).is_ok());
    for i in 0..stereo_frames {
        assert_eq!(left[i].to_bits(), pass1[i * 2].to_bits());
        assert_eq!(right[i].to_bits(), pass1[i * 2 + 1].to_bits());
    }
    assert_eq!(p.stats(), stats1);
}

#[test]
fn true_peak_linked_limiting_preserves_channel_ratio_and_recovers() {
    let channels = 4;
    let frames = 1024;
    let mut input = vec![0.0_f32; frames * channels];
    for i in 0..frames {
        let base = if (100..116).contains(&i) { 1.6 } else { 0.1 };
        input[i * channels] = base;
        input[i * channels + 1] = 0.05;
        input[i * channels + 2] = -0.025;
        input[i * channels + 3] = 0.01;
    }

    let config = OfflineNormalizeConfig {
        sample_rate_hz: 48_000.0,
        target_lufs: -14.0,
        true_peak_ceiling_dbtp: -3.0,
        max_gain_boost_db: 0.0,
        max_gain_cut_db: 0.0,
        limiter_attack_ms: 0.2,
        limiter_release_ms: 20.0,
        ..OfflineNormalizeConfig::default()
    };

    let res = process_interleaved_fixed_chunks(channels, config, -14.0, &input, 64);
    assert!(res.is_ok());
    let (out, proc_state) = match res {
        Ok(v) => v,
        Err(_) => return,
    };
    let ceiling = proc_state.ceiling_linear();
    assert_clean_bounded_buffer(&out, ceiling);
    assert!(proc_state.stats().limited_frames > 0);
    assert!(proc_state.stats().peak_gain_reduction_db > 1.0);
    assert!(proc_state.stats().input_true_peak_linear >= proc_state.stats().input_peak_linear);
    assert!(proc_state.stats().output_peak_linear <= ceiling + 1.0e-7);

    let spike_frame = 105;
    let quiet1 = out[spike_frame * channels + 1];
    let quiet2 = out[spike_frame * channels + 2];
    let quiet3 = out[spike_frame * channels + 3];
    assert!(quiet1 < 0.05);
    assert!((quiet2 / quiet1 + 0.5).abs() < 1.0e-5);
    assert!((quiet3 / quiet1 - 0.2).abs() < 1.0e-5);

    let early_release = out[130 * channels + 1];
    let late_release = out[900 * channels + 1];
    assert!(late_release > early_release);
    assert!(late_release <= 0.05 + 1.0e-6);

    for ceiling_db in [
        MIN_CEILING_DBTP,
        -6.0,
        DEFAULT_CEILING_DBTP,
        MAX_CEILING_DBTP,
    ] {
        let cfg = OfflineNormalizeConfig {
            true_peak_ceiling_dbtp: ceiling_db,
            target_lufs: -6.0,
            max_gain_boost_db: 12.0,
            ..OfflineNormalizeConfig::default()
        };
        let hot = build_multi_tone_interleaved(512, 2, 48_000.0, 1.4);
        let run = process_interleaved_fixed_chunks(2, cfg, -14.0, &hot, 96);
        assert!(run.is_ok());
        let (hot_out, hot_proc) = match run {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_clean_bounded_buffer(&hot_out, hot_proc.ceiling_linear());
        assert!(hot_proc.stats().output_peak_linear <= hot_proc.ceiling_linear() + 1.0e-7);
    }
}

#[test]
fn extreme_input_sanitization_covers_samples_config_math_and_pipeline() {
    let dirty_values = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(1),
        f32::from_bits(0x8000_0001),
        DENORMAL_FLOOR_F32 * 0.5,
        -DENORMAL_FLOOR_F32 * 0.5,
    ];
    for sample in dirty_values {
        let out = sanitize_sample(sample);
        assert!(out.was_sanitized);
        assert_eq!(out.value.to_bits(), 0.0_f32.to_bits());
        assert_eq!(sanitize_sample_value(sample).to_bits(), 0.0_f32.to_bits());
    }

    let neg_zero = sanitize_sample(-0.0_f32);
    assert!(!neg_zero.was_sanitized);
    assert_eq!(neg_zero.value.to_bits(), 0.0_f32.to_bits());

    let edge_ok = sanitize_sample(DENORMAL_FLOOR_F32);
    assert!(!edge_ok.was_sanitized);
    assert_eq!(edge_ok.value, DENORMAL_FLOOR_F32);

    let mut mix = [
        f32::NAN,
        -0.0_f32,
        DENORMAL_FLOOR_F32 * 0.25,
        0.5,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(9),
        -DENORMAL_FLOOR_F32,
    ];
    let sanitized_count = sanitize_buffer_in_place(&mut mix);
    assert_eq!(sanitized_count, 5);
    assert_eq!(mix[0].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[1].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[2].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[3], 0.5);
    assert_eq!(mix[4].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[5].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[6].to_bits(), 0.0_f32.to_bits());
    assert_eq!(mix[7], -DENORMAL_FLOOR_F32);

    let nan_cfg = OfflineNormalizeConfig {
        sample_rate_hz: f32::NAN,
        target_lufs: f32::NAN,
        true_peak_ceiling_dbtp: f32::INFINITY,
        max_gain_boost_db: f32::NEG_INFINITY,
        max_gain_cut_db: f32::NAN,
        silence_gate_lufs: f32::INFINITY,
        limiter_attack_ms: f32::NAN,
        limiter_release_ms: f32::NEG_INFINITY,
        fade_in_samples: 0,
        fade_out_samples: 0,
        fade_curve: FadeCurve::Linear,
    }
    .sanitized();
    assert_eq!(nan_cfg.sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(nan_cfg.target_lufs, DEFAULT_TARGET_LUFS);
    assert_eq!(nan_cfg.true_peak_ceiling_dbtp, DEFAULT_CEILING_DBTP);
    assert_eq!(nan_cfg.max_gain_boost_db, DEFAULT_MAX_GAIN_BOOST_DB);
    assert_eq!(nan_cfg.max_gain_cut_db, DEFAULT_MAX_GAIN_CUT_DB);
    assert_eq!(nan_cfg.silence_gate_lufs, DEFAULT_SILENCE_GATE_LUFS);
    assert_eq!(nan_cfg.limiter_attack_ms, DEFAULT_ATTACK_MS);
    assert_eq!(nan_cfg.limiter_release_ms, DEFAULT_RELEASE_MS);

    let over_cfg = OfflineNormalizeConfig {
        sample_rate_hz: 1_000_000.0,
        target_lufs: 10.0,
        true_peak_ceiling_dbtp: 6.0,
        max_gain_boost_db: 99.0,
        max_gain_cut_db: 200.0,
        silence_gate_lufs: 0.0,
        limiter_attack_ms: 99.0,
        limiter_release_ms: 5_000.0,
        fade_in_samples: 0,
        fade_out_samples: 0,
        fade_curve: FadeCurve::SCurve,
    }
    .sanitized();
    assert_eq!(over_cfg.sample_rate_hz, MAX_SAMPLE_RATE_HZ);
    assert_eq!(over_cfg.target_lufs, MAX_TARGET_LUFS);
    assert_eq!(over_cfg.true_peak_ceiling_dbtp, MAX_CEILING_DBTP);
    assert_eq!(over_cfg.max_gain_boost_db, MAX_GAIN_BOOST_DB);
    assert_eq!(over_cfg.max_gain_cut_db, MAX_GAIN_CUT_DB);
    assert_eq!(over_cfg.silence_gate_lufs, MAX_SILENCE_GATE_LUFS);
    assert_eq!(over_cfg.limiter_attack_ms, MAX_ATTACK_MS);
    assert_eq!(over_cfg.limiter_release_ms, MAX_RELEASE_MS);

    let under_cfg = OfflineNormalizeConfig {
        sample_rate_hz: 1.0,
        target_lufs: -200.0,
        true_peak_ceiling_dbtp: -200.0,
        max_gain_boost_db: -10.0,
        max_gain_cut_db: -10.0,
        silence_gate_lufs: -200.0,
        limiter_attack_ms: 0.0,
        limiter_release_ms: 0.0,
        fade_in_samples: 0,
        fade_out_samples: 0,
        fade_curve: FadeCurve::EqualPower,
    }
    .sanitized();
    assert_eq!(under_cfg.sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    assert_eq!(under_cfg.target_lufs, MIN_TARGET_LUFS);
    assert_eq!(under_cfg.true_peak_ceiling_dbtp, MIN_CEILING_DBTP);
    assert_eq!(under_cfg.max_gain_boost_db, MIN_GAIN_BOOST_DB);
    assert_eq!(under_cfg.max_gain_cut_db, MIN_GAIN_CUT_DB);
    assert_eq!(under_cfg.silence_gate_lufs, MIN_SILENCE_GATE_LUFS);
    assert_eq!(under_cfg.limiter_attack_ms, MIN_ATTACK_MS);
    assert_eq!(under_cfg.limiter_release_ms, MIN_RELEASE_MS);

    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(db_to_linear(f32::INFINITY), 0.0);
    assert_eq!(db_to_linear(f32::NEG_INFINITY), 0.0);
    assert!(db_to_linear(200.0).is_finite());
    assert!(db_to_linear(-200.0).is_finite());
    assert_eq!(linear_to_db(MIN_LINEAR_DB_FLOOR * 0.5), MIN_DB_FLOOR);
    assert_eq!(linear_to_db(f32::NAN), MIN_DB_FLOOR);
    assert_eq!(linear_to_db(f32::INFINITY), MIN_DB_FLOOR);
    assert_eq!(linear_to_db(f32::NEG_INFINITY), MIN_DB_FLOOR);
    assert!(linear_to_db(f32::MAX).is_finite());

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let plan = compute_normalize_gain_plan(bad, &OfflineNormalizeConfig::default());
        assert!(plan.silence_bypassed);
        assert!(plan.input_non_finite);
        assert_eq!(plan.applied_gain_linear, 1.0);
        assert_eq!(evaluate_fade_curve(bad, FadeCurve::SCurve), 0.0);
    }

    assert_eq!(compute_fade_gain(0, 0, 10, 10, FadeCurve::Linear), 0.0);
    assert_eq!(compute_fade_gain(50, 100, 0, 0, FadeCurve::SCurve), 1.0);

    let channels = 2;
    let mut extreme_buf = vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(1),
        f32::from_bits(0x8000_0001),
        -0.0_f32,
        f32::MAX,
        f32::MIN,
        1.0e20,
        -1.0e20,
        0.25,
        -0.25,
    ];
    let meter_res = OfflineLufsMeter::new(48_000.0, channels);
    assert!(meter_res.is_ok());
    let mut meter = match meter_res {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(meter.push_interleaved(&extreme_buf).is_ok());
    assert_eq!(meter.sanitized_samples(), 5);
    assert!(meter.measured_lufs().is_finite());

    let cfg = OfflineNormalizeConfig {
        target_lufs: -12.0,
        true_peak_ceiling_dbtp: -1.0,
        max_gain_boost_db: 18.0,
        max_gain_cut_db: 36.0,
        ..OfflineNormalizeConfig::default()
    };
    let proc_res = OfflineNormalizeProcessor::new(channels, cfg, -20.0, 6);
    assert!(proc_res.is_ok());
    let mut processor = match proc_res {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(processor.process_interleaved(&mut extreme_buf).is_ok());
    assert_clean_bounded_buffer(&extreme_buf, processor.ceiling_linear());
    assert!(processor.stats().sanitized_samples >= 5);
    assert_eq!(processor.stats().frames_processed, 6);
}

#[test]
fn validation_guards_cover_channels_sample_rates_and_buffer_shapes() {
    let default_cfg = OfflineNormalizeConfig::default();
    assert!(matches!(
        OfflineLufsMeter::new(48_000.0, 0),
        Err(OfflineNormalizeError::InvalidChannelCount(0))
    ));
    assert!(matches!(
        OfflineLufsMeter::new(48_000.0, MAX_CHANNELS + 1),
        Err(OfflineNormalizeError::InvalidChannelCount(c)) if c == MAX_CHANNELS + 1
    ));
    for bad_sr in [f32::NAN, f32::INFINITY, -48_000.0, 0.0, 7_999.0, 384_001.0] {
        assert!(matches!(
            OfflineLufsMeter::new(bad_sr, 2),
            Err(OfflineNormalizeError::InvalidSampleRate(_))
        ));
        let bad_cfg = OfflineNormalizeConfig {
            sample_rate_hz: bad_sr,
            ..default_cfg
        };
        assert!(matches!(
            OfflineNormalizeProcessor::new(2, bad_cfg, -14.0, 0),
            Err(OfflineNormalizeError::InvalidSampleRate(_))
        ));
    }

    let meter_res = OfflineLufsMeter::new(48_000.0, 2);
    assert!(meter_res.is_ok());
    let mut meter = match meter_res {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(matches!(
        meter.push_interleaved(&[0.1, 0.2, 0.3]),
        Err(OfflineNormalizeError::BufferAlignmentMismatch {
            samples: 3,
            channels: 2
        })
    ));

    let proc_res = OfflineNormalizeProcessor::new(2, default_cfg, -14.0, 0);
    assert!(proc_res.is_ok());
    let mut processor = match proc_res {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut single_ch = [0.0_f32; 4];
    let mut bad_count: [&mut [f32]; 1] = [&mut single_ch];
    assert!(matches!(
        processor.process_planar(&mut bad_count),
        Err(OfflineNormalizeError::PlanarChannelCountMismatch {
            expected: 2,
            actual: 1
        })
    ));
    let mut ch_a = [0.0_f32; 4];
    let mut ch_b = [0.0_f32; 2];
    let mut bad_len: [&mut [f32]; 2] = [&mut ch_a, &mut ch_b];
    assert!(matches!(
        processor.process_planar(&mut bad_len),
        Err(OfflineNormalizeError::PlanarLengthMismatch {
            expected: 4,
            actual: 2
        })
    ));

    let mut empty: [f32; 0] = [];
    assert!(processor.process_interleaved(&mut empty).is_ok());
    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    let mut empty_planar: [&mut [f32]; 2] = [&mut empty_l, &mut empty_r];
    assert!(processor.process_planar(&mut empty_planar).is_ok());
    assert_eq!(processor.frame_index(), 0);
    assert_eq!(processor.stats().frames_processed, 0);
}
