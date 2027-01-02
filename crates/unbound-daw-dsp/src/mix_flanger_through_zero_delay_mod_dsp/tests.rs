use super::*;

#[test]
fn config_default_is_valid() {
    let cfg = ThroughZeroFlangerConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn config_validation_rejects_invalid_params() {
    let base = ThroughZeroFlangerConfig::default();

    let bad_sr = ThroughZeroFlangerConfig {
        sample_rate_hz: 1_000.0,
        ..base
    };
    assert_eq!(bad_sr.validate(), Err(FlangerError::InvalidSampleRate));

    let bad_base = ThroughZeroFlangerConfig {
        base_delay_ms: 0.05,
        ..base
    };
    assert_eq!(bad_base.validate(), Err(FlangerError::InvalidBaseDelay));

    let bad_depth = ThroughZeroFlangerConfig {
        depth_ms: 3.0,
        base_delay_ms: 2.0,
        ..base
    };
    assert_eq!(
        bad_depth.validate(),
        Err(FlangerError::DepthExceedsBaseDelay)
    );

    let bad_rate = ThroughZeroFlangerConfig {
        rate_hz: 25.0,
        ..base
    };
    assert_eq!(bad_rate.validate(), Err(FlangerError::InvalidRate));

    let bad_fb = ThroughZeroFlangerConfig {
        feedback: 0.99,
        ..base
    };
    assert_eq!(bad_fb.validate(), Err(FlangerError::InvalidFeedback));

    let bad_mix = ThroughZeroFlangerConfig { mix: 1.5, ..base };
    assert_eq!(bad_mix.validate(), Err(FlangerError::InvalidMix));

    let bad_phase = ThroughZeroFlangerConfig {
        stereo_phase_deg: 200.0,
        ..base
    };
    assert_eq!(bad_phase.validate(), Err(FlangerError::InvalidStereoPhase));

    let bad_manual = ThroughZeroFlangerConfig {
        manual_offset: -1.2,
        ..base
    };
    assert_eq!(
        bad_manual.validate(),
        Err(FlangerError::InvalidManualOffset)
    );

    let bad_trim = ThroughZeroFlangerConfig {
        output_trim: 2.5,
        ..base
    };
    assert_eq!(bad_trim.validate(), Err(FlangerError::InvalidOutputTrim));

    let too_long = ThroughZeroFlangerConfig {
        sample_rate_hz: 192_000.0,
        base_delay_ms: 10.0,
        depth_ms: 10.0,
        ..base
    };
    assert_eq!(too_long.validate(), Err(FlangerError::BufferTooShort));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let variants = [
        FlangerError::InvalidSampleRate,
        FlangerError::InvalidBaseDelay,
        FlangerError::InvalidDepth,
        FlangerError::DepthExceedsBaseDelay,
        FlangerError::InvalidRate,
        FlangerError::InvalidFeedback,
        FlangerError::InvalidMix,
        FlangerError::InvalidStereoPhase,
        FlangerError::InvalidManualOffset,
        FlangerError::InvalidOutputTrim,
        FlangerError::BufferTooShort,
        FlangerError::NonFiniteInput,
        FlangerError::ChannelLengthMismatch,
    ];
    for err in variants {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
}

#[test]
fn sin_and_tanh_approximations_are_accurate() {
    assert!(abs_f32((sin_f64(0.0) as f32) - 0.0) < 1e-6);
    assert!(abs_f32((sin_f64(HALF_PI_F64) as f32) - 1.0) < 1e-6);
    assert!(abs_f32((sin_f64(-HALF_PI_F64) as f32) + 1.0) < 1e-6);
    assert!(abs_f32(sin_f64(PI) as f32) < 1e-6);
    assert!(abs_f32(tanh_soft_f32(0.0)) < 1e-6);
    assert!(tanh_soft_f32(3.0) > 0.99);
    assert!(tanh_soft_f32(-3.0) < -0.99);
}

#[test]
fn delay_line_reads_exact_integer_and_fractional_samples() {
    let mut dl = DelayLine::new();
    let mut i = 0;
    while i < 32 {
        dl.push(i as f32);
        i += 1;
    }
    let exact = dl.read_cubic(4.0);
    assert!(abs_f32(exact - 27.0) < 1e-4);
    let mid_lin = dl.read_linear(4.5);
    assert!(abs_f32(mid_lin - 26.5) < 1e-4);
    let mid_cub = dl.read_cubic(4.5);
    assert!(abs_f32(mid_cub - 26.5) < 1e-3);
}

#[test]
fn exact_zero_crossing_subtractive_cancels_to_zero() {
    let cfg = ThroughZeroFlangerConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        depth_ms: 0.0,
        rate_hz: 0.5,
        feedback: 0.0,
        mix: 0.5,
        stereo_phase_deg: 0.0,
        manual_offset: 0.0,
        output_trim: 1.0,
        waveform: LfoWaveform::Sine,
        polarity: PolarityMode::Subtractive,
    };
    let mut flanger = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 512 {
        let sample = sin_f64((i as f64) * 0.07) as f32;
        let out = match flanger.process_sample(sample, sample) {
            Ok(pair) => pair,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f32(out.0) < 1e-6);
        assert!(abs_f32(out.1) < 1e-6);
        i += 1;
    }
}

#[test]
fn exact_zero_crossing_additive_matches_delayed_signal() {
    let cfg = ThroughZeroFlangerConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        depth_ms: 0.0,
        rate_hz: 0.5,
        feedback: 0.0,
        mix: 0.5,
        stereo_phase_deg: 0.0,
        manual_offset: 0.0,
        output_trim: 1.0,
        waveform: LfoWaveform::Sine,
        polarity: PolarityMode::Additive,
    };
    let mut flanger = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut max_out = 0.0_f32;
    let mut i = 0;
    while i < 512 {
        let x = if i == 10 { 1.0 } else { 0.0 };
        let out = match flanger.process_mono(x) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        if abs_f32(out) > max_out {
            max_out = abs_f32(out);
        }
        i += 1;
    }
    assert!(abs_f32(max_out - 1.0) < 1e-3);
}

#[test]
fn zero_crossings_and_wet_lead_lag_are_detected() {
    let cfg = ThroughZeroFlangerConfig {
        sample_rate_hz: 8_000.0,
        base_delay_ms: 2.0,
        depth_ms: 1.5,
        rate_hz: 5.0,
        feedback: 0.2,
        mix: 0.5,
        stereo_phase_deg: 90.0,
        manual_offset: 0.0,
        output_trim: 1.0,
        waveform: LfoWaveform::Sine,
        polarity: PolarityMode::Subtractive,
    };
    let mut flanger = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut saw_leading = false;
    let mut saw_lagging = false;
    let mut i = 0;
    while i < 3_200 {
        let x = sin_f64((i as f64) * 0.11) as f32 * 0.5;
        assert!(flanger.process_sample(x, x).is_ok());
        let tel = flanger.telemetry_left();
        if tel.is_wet_leading {
            saw_leading = true;
        }
        if tel.relative_offset_samples > 1.0 {
            saw_lagging = true;
        }
        i += 1;
    }
    assert!(saw_leading);
    assert!(saw_lagging);
    assert!(flanger.zero_crossing_count_left() >= 3);
    assert!(flanger.zero_crossing_count_right() >= 3);
}

#[test]
fn high_feedback_remains_bounded_and_finite() {
    let cfg = ThroughZeroFlangerConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 3.0,
        depth_ms: 2.5,
        rate_hz: 2.0,
        feedback: 0.95,
        mix: 0.6,
        stereo_phase_deg: 120.0,
        manual_offset: 0.0,
        output_trim: 1.0,
        waveform: LfoWaveform::Triangle,
        polarity: PolarityMode::Additive,
    };
    let mut flanger = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 8_000 {
        let x = if i < 200 { 1.0 } else { 0.0 };
        let (l, r) = match flanger.process_sample(x, -x) {
            Ok(pair) => pair,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(abs_f32(l) < 4.0);
        assert!(abs_f32(r) < 4.0);
        i += 1;
    }
}

#[test]
fn non_finite_input_and_length_mismatch_return_errors() {
    let mut flanger = match ThroughZeroFlanger::new(ThroughZeroFlangerConfig::default()) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        flanger.process_sample(f32::NAN, 0.0),
        Err(FlangerError::NonFiniteInput)
    );
    assert_eq!(
        flanger.process_sample(0.0, f32::INFINITY),
        Err(FlangerError::NonFiniteInput)
    );
    let mut l = [0.1, 0.2, 0.3];
    let mut r = [0.1, 0.2];
    assert_eq!(
        flanger.process_block_stereo(&mut l, &mut r),
        Err(FlangerError::ChannelLengthMismatch)
    );
}

#[test]
fn block_processing_matches_sample_processing() {
    let cfg = ThroughZeroFlangerConfig::default();
    let mut f1 = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut f2 = match ThroughZeroFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];
    let mut i = 0;
    while i < 64 {
        let s = sin_f64((i as f64) * 0.2) as f32 * 0.4;
        left[i] = s;
        right[i] = -s;
        i += 1;
    }
    assert!(f1.process_block_stereo(&mut left, &mut right).is_ok());
    let mut j = 0;
    while j < 64 {
        let s = sin_f64((j as f64) * 0.2) as f32 * 0.4;
        let (el, er) = match f2.process_sample(s, -s) {
            Ok(pair) => pair,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(abs_f32(left[j] - el) < 1e-6);
        assert!(abs_f32(right[j] - er) < 1e-6);
        j += 1;
    }
}

#[test]
fn reset_clears_state_and_counters() {
    let mut flanger = match ThroughZeroFlanger::new(ThroughZeroFlangerConfig {
        sample_rate_hz: 8_000.0,
        rate_hz: 10.0,
        ..ThroughZeroFlangerConfig::default()
    }) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 1_000 {
        assert!(flanger.process_sample(0.5, 0.5).is_ok());
        i += 1;
    }
    assert!(flanger.zero_crossing_count_left() > 0);
    flanger.reset();
    assert_eq!(flanger.zero_crossing_count_left(), 0);
    assert_eq!(flanger.zero_crossing_count_right(), 0);
    assert!(flanger.current_lfo_phase().abs() < 1e-12);
}
