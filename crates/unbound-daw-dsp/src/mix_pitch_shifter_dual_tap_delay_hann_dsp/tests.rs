use super::*;

#[test]
fn hann_staggered_weights_sum_to_unity() {
    let steps = 100;
    let mut i = 0;
    while i < steps {
        let phase = (i as f64) / (steps as f64);
        let (a, b) = staggered_phases(phase);
        let diff = (b - a).abs();
        assert!((diff - 0.5).abs() < 1.0e-12);
        let sum = hann_window(a) + hann_window(b);
        assert!((sum - 1.0).abs() < 1.0e-6);
        i += 1;
    }
}

#[test]
fn cents_to_ratio_matches_reference_intervals() {
    assert!((cents_to_ratio(0.0) - 1.0).abs() < 1.0e-9);
    assert!((cents_to_ratio(1_200.0) - 2.0).abs() < 1.0e-9);
    assert!((cents_to_ratio(-1_200.0) - 0.5).abs() < 1.0e-9);
    assert!((cents_to_ratio(2_400.0) - 4.0).abs() < 1.0e-9);
    assert!((cents_to_ratio(-2_400.0) - 0.25).abs() < 1.0e-9);
    let fifth = cents_to_ratio(700.0);
    assert!((fifth - 1.498_307_076_876_681_5).abs() < 1.0e-6);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = PitchShifterConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 1_000.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidSampleRate));
    assert!(
        PitchShifterError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = PitchShifterConfig::default();
    cfg.pitch_cents = 3_000.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidPitchCents));
    assert!(
        PitchShifterError::InvalidPitchCents
            .message()
            .contains("音分")
    );

    cfg = PitchShifterConfig::default();
    cfg.window_ms = 2.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidWindowMs));
    assert!(
        PitchShifterError::InvalidWindowMs
            .message()
            .contains("窗口")
    );

    cfg = PitchShifterConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidMix));

    cfg = PitchShifterConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidFeedback));

    cfg = PitchShifterConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidSmoothingMs));

    cfg = PitchShifterConfig::default();
    cfg.safety_margin_samples = 0.5;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidSafetyMargin));

    cfg = PitchShifterConfig::default();
    cfg.stereo_phase_offset = 1.2;
    assert_eq!(
        cfg.validate(),
        Err(PitchShifterError::InvalidStereoPhaseOffset)
    );

    cfg = PitchShifterConfig::default();
    cfg.sample_rate = 384_000.0;
    cfg.window_ms = 80.0;
    cfg.safety_margin_samples = 4_500.0;
    assert_eq!(
        cfg.validate(),
        Err(PitchShifterError::WindowExceedsCapacity)
    );
}

#[test]
fn ratio_smoothing_converges_monotonically() -> Result<(), PitchShifterError> {
    let cfg = PitchShifterConfig {
        sample_rate: 48_000.0,
        pitch_cents: 0.0,
        smoothing_ms: 10.0,
        window_ms: 30.0,
        mix: 1.0,
        ..PitchShifterConfig::default()
    };
    let mut shifter = DualTapPitchShifter::new(cfg)?;
    shifter.set_pitch_cents(1_200.0)?;
    let mut prev_cents = shifter.current_cents();
    let mut n = 0;
    while n < 4_800 {
        let _ = shifter.process_sample(0.0);
        let cur = shifter.current_cents();
        assert!(cur >= prev_cents - 1.0e-12);
        prev_cents = cur;
        n += 1;
    }
    assert!((shifter.current_cents() - 1_200.0).abs() < 0.1);
    assert!((shifter.current_ratio() - 2.0).abs() < 1.0e-3);
    Ok(())
}

#[test]
fn delay_clamping_and_bounds_hold_across_extreme_shifts() -> Result<(), PitchShifterError> {
    let cfg = PitchShifterConfig {
        sample_rate: 48_000.0,
        pitch_cents: 2_400.0,
        window_ms: 25.0,
        smoothing_ms: 0.0,
        mix: 1.0,
        feedback: 0.4,
        safety_margin_samples: 6.0,
        ..PitchShifterConfig::default()
    };
    let mut shifter = DualTapPitchShifter::new(cfg)?;
    let min_allowed = 6.0;
    let max_allowed = 6.0 + shifter.window_samples();
    let mut i = 0;
    while i < 12_000 {
        let x = ((i as f32) * 0.05).sin() * 0.5;
        let y = shifter.process_sample(x);
        assert!(y.is_finite());
        let (da, db) = shifter.tap_delays();
        assert!(da >= min_allowed && da <= max_allowed);
        assert!(db >= min_allowed && db <= max_allowed);
        i += 1;
    }
    assert!(shifter.set_pitch_cents(-2_400.0).is_ok());
    let mut j = 0;
    while j < 12_000 {
        let x = ((j as f32) * 0.03).cos() * 0.5;
        let y = shifter.process_sample(x);
        assert!(y.is_finite());
        j += 1;
    }
    let tel = shifter.telemetry();
    assert_eq!(tel.processed_samples, 24_000);
    assert_eq!(tel.non_finite_output_count, 0);
    Ok(())
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() -> Result<(), PitchShifterError> {
    let cfg = PitchShifterConfig::default();
    let mut shifter = DualTapPitchShifter::new(cfg)?;
    let inputs = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25, -0.25];
    let mut out = [0.0f32; 5];
    shifter.process_block(&inputs, &mut out)?;
    let mut i = 0;
    while i < out.len() {
        assert!(out[i].is_finite());
        i += 1;
    }
    let tel = shifter.telemetry();
    assert_eq!(tel.non_finite_input_count, 3);
    assert_eq!(tel.non_finite_output_count, 0);
    let mut short_out = [0.0f32; 3];
    assert_eq!(
        shifter.process_block(&inputs, &mut short_out),
        Err(PitchShifterError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn pitch_up_one_octave_increases_zero_crossing_rate() -> Result<(), PitchShifterError> {
    let sr = 48_000.0;
    let freq = 440.0;
    let cfg = PitchShifterConfig {
        sample_rate: sr,
        pitch_cents: 1_200.0,
        window_ms: 40.0,
        smoothing_ms: 0.0,
        mix: 1.0,
        feedback: 0.0,
        interpolation: InterpolationMode::CubicHermite,
        ..PitchShifterConfig::default()
    };
    let mut shifter = DualTapPitchShifter::new(cfg)?;
    let total = 24_000;
    let warmup = 4_800;
    let mut in_crossings = 0usize;
    let mut out_crossings = 0usize;
    let mut prev_in = 0.0f32;
    let mut prev_out = 0.0f32;
    let mut n = 0;
    while n < total {
        let angle = core::f64::consts::TAU * freq * (n as f64) / sr;
        let x = angle.sin() as f32;
        let y = shifter.process_sample(x);
        if n >= warmup {
            if prev_in <= 0.0 && x > 0.0 {
                in_crossings += 1;
            }
            if prev_out <= 0.0 && y > 0.0 {
                out_crossings += 1;
            }
        }
        prev_in = x;
        prev_out = y;
        n += 1;
    }
    let ratio = (out_crossings as f64) / (in_crossings as f64);
    assert!(ratio > 1.85 && ratio < 2.15);
    Ok(())
}

#[test]
fn stereo_engine_maintains_phase_offset_and_bypass() -> Result<(), PitchShifterError> {
    let cfg = PitchShifterConfig {
        pitch_cents: 500.0,
        smoothing_ms: 0.0,
        stereo_phase_offset: 0.25,
        ..PitchShifterConfig::default()
    };
    let mut stereo = StereoDualTapPitchShifter::new(cfg)?;
    let left_in = [0.1f32, 0.2, 0.3, 0.4];
    let right_in = [-0.1f32, -0.2, -0.3, -0.4];
    let mut left_out = [0.0f32; 4];
    let mut right_out = [0.0f32; 4];
    stereo.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out)?;
    let phase_l = stereo.left().telemetry().phase_tap_a;
    let phase_r = stereo.right().telemetry().phase_tap_a;
    let delta = (phase_r - phase_l).abs();
    assert!((delta - 0.25).abs() < 1.0e-9 || (delta - 0.75).abs() < 1.0e-9);

    stereo.set_bypass(true);
    let (bypass_l, bypass_r) = stereo.process_frame(0.75, -0.25);
    assert!((bypass_l - 0.75).abs() < 1.0e-6);
    assert!((bypass_r + 0.25).abs() < 1.0e-6);
    Ok(())
}
