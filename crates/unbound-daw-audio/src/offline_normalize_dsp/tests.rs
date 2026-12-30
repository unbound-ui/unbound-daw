use super::{
    FadeCurve, MAX_CHANNELS, MIN_DB_FLOOR, OfflineLufsMeter, OfflineNormalizeConfig,
    OfflineNormalizeError, OfflineNormalizeProcessor, compute_fade_gain,
    compute_normalize_gain_plan, db_to_linear, evaluate_fade_curve, linear_to_db,
    sanitize_buffer_in_place, sanitize_sample,
};

fn build_sine_interleaved(
    frames: usize,
    channels: usize,
    freq_hz: f32,
    sample_rate_hz: f32,
    amp: f32,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        let t = i as f32 / sample_rate_hz;
        let base = (core::f32::consts::TAU * freq_hz * t).sin() * amp;
        for ch in 0..channels {
            let phase_shift = if ch % 2 == 1 { -0.95 } else { 1.0 };
            out.push(base * phase_shift);
        }
    }
    out
}

fn process_in_chunks(
    channels: usize,
    config: OfflineNormalizeConfig,
    measured_lufs: f32,
    input: &[f32],
    chunk_frames: usize,
) -> Result<(Vec<f32>, OfflineNormalizeProcessor), OfflineNormalizeError> {
    let total_frames = (input.len() / channels) as u64;
    let mut proc_state =
        OfflineNormalizeProcessor::new(channels, config, measured_lufs, total_frames)?;
    let mut out = input.to_vec();
    let chunk_samples = chunk_frames * channels;
    let mut offset = 0;
    while offset < out.len() {
        let end = (offset + chunk_samples).min(out.len());
        proc_state.process_interleaved(&mut out[offset..end])?;
        offset = end;
    }
    Ok((out, proc_state))
}

#[test]
fn sanitize_nan_inf_subnormal_and_neg_zero() {
    let nan = sanitize_sample(f32::NAN);
    assert_eq!(nan.value.to_bits(), 0.0_f32.to_bits());
    assert!(nan.was_sanitized);

    let pos_inf = sanitize_sample(f32::INFINITY);
    assert_eq!(pos_inf.value.to_bits(), 0.0_f32.to_bits());
    assert!(pos_inf.was_sanitized);

    let neg_inf = sanitize_sample(f32::NEG_INFINITY);
    assert_eq!(neg_inf.value.to_bits(), 0.0_f32.to_bits());
    assert!(neg_inf.was_sanitized);

    let subnormal = sanitize_sample(f32::from_bits(1));
    assert_eq!(subnormal.value.to_bits(), 0.0_f32.to_bits());
    assert!(subnormal.was_sanitized);

    let neg_zero = sanitize_sample(-0.0_f32);
    assert_eq!(neg_zero.value.to_bits(), 0.0_f32.to_bits());
    assert!(!neg_zero.was_sanitized);

    let mut buf = [
        f32::NAN,
        0.5,
        f32::INFINITY,
        f32::from_bits(7),
        f32::NEG_INFINITY,
        -0.25,
        -0.0_f32,
    ];
    let count = sanitize_buffer_in_place(&mut buf);
    assert_eq!(count, 4);
    assert_eq!(buf[0], 0.0);
    assert_eq!(buf[1], 0.5);
    assert_eq!(buf[2], 0.0);
    assert_eq!(buf[3], 0.0);
    assert_eq!(buf[4], 0.0);
    assert_eq!(buf[5], -0.25);
    assert_eq!(buf[6].to_bits(), 0.0_f32.to_bits());
}

#[test]
fn lufs_target_gain_clamping_and_silence_gate() {
    let config = OfflineNormalizeConfig {
        target_lufs: -14.0,
        max_gain_boost_db: 12.0,
        max_gain_cut_db: 18.0,
        silence_gate_lufs: -60.0,
        ..OfflineNormalizeConfig::default()
    };

    let boost_clamped = compute_normalize_gain_plan(-40.0, &config);
    assert!(boost_clamped.clamped_high);
    assert!(!boost_clamped.clamped_low);
    assert!(!boost_clamped.silence_bypassed);
    assert_eq!(boost_clamped.applied_gain_db, 12.0);
    assert!((boost_clamped.applied_gain_linear - db_to_linear(12.0)).abs() < 1.0e-6);

    let cut_clamped = compute_normalize_gain_plan(10.0, &config);
    assert!(!cut_clamped.clamped_high);
    assert!(cut_clamped.clamped_low);
    assert_eq!(cut_clamped.applied_gain_db, -18.0);

    let nominal = compute_normalize_gain_plan(-20.0, &config);
    assert!(!nominal.clamped_high);
    assert!(!nominal.clamped_low);
    assert!(!nominal.silence_bypassed);
    assert!((nominal.applied_gain_db - 6.0).abs() < 1.0e-6);

    let silent = compute_normalize_gain_plan(-65.0, &config);
    assert!(silent.silence_bypassed);
    assert!(!silent.input_non_finite);
    assert_eq!(silent.applied_gain_db, 0.0);
    assert_eq!(silent.applied_gain_linear, 1.0);

    let non_finite = compute_normalize_gain_plan(f32::NAN, &config);
    assert!(non_finite.silence_bypassed);
    assert!(non_finite.input_non_finite);
    assert_eq!(non_finite.applied_gain_linear, 1.0);
}

#[test]
fn db_linear_round_trip() {
    let values = [-36.0_f32, -18.0, -6.0, -1.0, 0.0, 6.0, 12.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-4);
    }
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), MIN_DB_FLOOR);
    assert_eq!(linear_to_db(f32::NEG_INFINITY), MIN_DB_FLOOR);
}

#[test]
fn deterministic_fade_in_and_fade_out() {
    for curve in [FadeCurve::Linear, FadeCurve::EqualPower, FadeCurve::SCurve] {
        assert_eq!(evaluate_fade_curve(-0.5, curve), 0.0);
        assert_eq!(evaluate_fade_curve(0.0, curve), 0.0);
        assert_eq!(evaluate_fade_curve(1.0, curve), 1.0);
        assert_eq!(evaluate_fade_curve(1.5, curve), 1.0);
        assert_eq!(evaluate_fade_curve(f32::NAN, curve), 0.0);

        let g_start = compute_fade_gain(0, 100, 20, 20, curve);
        let g_mid_in = compute_fade_gain(10, 100, 20, 20, curve);
        let g_body = compute_fade_gain(50, 100, 20, 20, curve);
        let g_mid_out = compute_fade_gain(90, 100, 20, 20, curve);
        let g_end = compute_fade_gain(99, 100, 20, 20, curve);
        assert_eq!(g_start, 0.0);
        assert!(g_mid_in > 0.0 && g_mid_in < 1.0);
        assert_eq!(g_body, 1.0);
        assert!(g_mid_out > 0.0 && g_mid_out < 1.0);
        assert!(g_end > 0.0 && g_end < g_mid_out);
        assert!((g_mid_in - g_mid_out).abs() < 1.0e-6);
    }
}

#[test]
fn chunk_invariance_bit_exact_interleaved() {
    let channels = 2;
    let frames = 512;
    let mut input = build_sine_interleaved(frames, channels, 440.0, 48_000.0, 0.8);
    input[3] = f32::NAN;
    input[17] = f32::INFINITY;
    input[41] = f32::from_bits(3);

    let config = OfflineNormalizeConfig {
        sample_rate_hz: 48_000.0,
        target_lufs: -9.0,
        true_peak_ceiling_dbtp: -1.0,
        max_gain_boost_db: 18.0,
        max_gain_cut_db: 24.0,
        limiter_attack_ms: 0.4,
        limiter_release_ms: 40.0,
        fade_in_samples: 64,
        fade_out_samples: 96,
        fade_curve: FadeCurve::SCurve,
        ..OfflineNormalizeConfig::default()
    };

    let full = process_in_chunks(channels, config, -20.0, &input, frames);
    assert!(full.is_ok());
    let (full_out, full_proc) = match full {
        Ok(v) => v,
        Err(_) => return,
    };

    for chunk_size in [1, 7, 16, 63, 128, 257] {
        let chunked = process_in_chunks(channels, config, -20.0, &input, chunk_size);
        assert!(chunked.is_ok());
        let (chunk_out, chunk_proc) = match chunked {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_eq!(full_out.len(), chunk_out.len());
        for i in 0..full_out.len() {
            assert_eq!(full_out[i].to_bits(), chunk_out[i].to_bits());
        }
        assert_eq!(full_proc.stats(), chunk_proc.stats());
    }
}

#[test]
fn true_peak_ceiling_strictly_enforced_with_linked_channels() {
    let channels = 2;
    let frames = 1024;
    let input = build_sine_interleaved(frames, channels, 12_000.0, 48_000.0, 1.5);
    let config = OfflineNormalizeConfig {
        sample_rate_hz: 48_000.0,
        target_lufs: -6.0,
        true_peak_ceiling_dbtp: -1.0,
        max_gain_boost_db: 12.0,
        ..OfflineNormalizeConfig::default()
    };
    let res = process_in_chunks(channels, config, -14.0, &input, 128);
    assert!(res.is_ok());
    let (out, proc_state) = match res {
        Ok(v) => v,
        Err(_) => return,
    };
    let ceiling = proc_state.ceiling_linear();
    for sample in &out {
        assert!(sample.is_finite());
        assert!(sample.abs() <= ceiling + 1.0e-7);
    }
    assert!(proc_state.stats().limited_frames > 0);
    assert!(proc_state.stats().peak_gain_reduction_db > 0.0);
    assert!(proc_state.stats().output_peak_linear <= ceiling + 1.0e-7);
}

#[test]
fn lufs_meter_and_planar_match_interleaved() {
    let channels = 2;
    let frames = 2048;
    let input = build_sine_interleaved(frames, channels, 1_000.0, 48_000.0, 0.25);

    let meter_res = OfflineLufsMeter::new(48_000.0, channels);
    assert!(meter_res.is_ok());
    let mut meter = match meter_res {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(meter.push_interleaved(&input).is_ok());
    let measured = meter.measured_lufs();
    assert!(measured.is_finite());
    assert!(measured > -25.0 && measured < -5.0);

    let config = OfflineNormalizeConfig {
        fade_in_samples: 32,
        fade_out_samples: 32,
        fade_curve: FadeCurve::EqualPower,
        ..OfflineNormalizeConfig::default()
    };
    let interleaved = process_in_chunks(channels, config, measured, &input, 256);
    assert!(interleaved.is_ok());
    let (inter_out, inter_proc) = match interleaved {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        left.push(input[i * 2]);
        right.push(input[i * 2 + 1]);
    }
    let proc_res = OfflineNormalizeProcessor::new(channels, config, measured, frames as u64);
    assert!(proc_res.is_ok());
    let mut planar_proc = match proc_res {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut slices: [&mut [f32]; 2] = [&mut left, &mut right];
    assert!(planar_proc.process_planar(&mut slices).is_ok());
    for i in 0..frames {
        assert_eq!(left[i].to_bits(), inter_out[i * 2].to_bits());
        assert_eq!(right[i].to_bits(), inter_out[i * 2 + 1].to_bits());
    }
    assert_eq!(planar_proc.stats(), inter_proc.stats());
}

#[test]
fn error_validation_guards() {
    assert!(matches!(
        OfflineNormalizeProcessor::new(0, OfflineNormalizeConfig::default(), -14.0, 0),
        Err(OfflineNormalizeError::InvalidChannelCount(0))
    ));
    assert!(matches!(
        OfflineNormalizeProcessor::new(
            MAX_CHANNELS + 1,
            OfflineNormalizeConfig::default(),
            -14.0,
            0
        ),
        Err(OfflineNormalizeError::InvalidChannelCount(_))
    ));
    let bad_sr = OfflineNormalizeConfig {
        sample_rate_hz: 1_000.0,
        ..OfflineNormalizeConfig::default()
    };
    assert!(matches!(
        OfflineNormalizeProcessor::new(2, bad_sr, -14.0, 0),
        Err(OfflineNormalizeError::InvalidSampleRate(1_000))
    ));
    let proc_res = OfflineNormalizeProcessor::new(2, OfflineNormalizeConfig::default(), -14.0, 0);
    assert!(proc_res.is_ok());
    let mut p = match proc_res {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut odd = [0.1_f32, 0.2, 0.3];
    assert!(matches!(
        p.process_interleaved(&mut odd),
        Err(OfflineNormalizeError::BufferAlignmentMismatch {
            samples: 3,
            channels: 2
        })
    ));
    let mut a = [0.1_f32; 4];
    let mut b = [0.1_f32; 3];
    let mut bad_planar: [&mut [f32]; 2] = [&mut a, &mut b];
    assert!(matches!(
        p.process_planar(&mut bad_planar),
        Err(OfflineNormalizeError::PlanarLengthMismatch {
            expected: 4,
            actual: 3
        })
    ));
}
