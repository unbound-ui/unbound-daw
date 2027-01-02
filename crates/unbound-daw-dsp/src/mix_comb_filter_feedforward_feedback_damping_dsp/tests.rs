use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = CombFilterConfig::default();
    assert!(cfg.validate().is_ok());
    let filter = CombFilter::new(cfg);
    assert!(filter.is_ok());
}

#[test]
fn rejects_invalid_configs_with_chinese_messages() {
    let mut cfg = CombFilterConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = match CombFilter::new(cfg) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert_eq!(err, CombFilterError::InvalidSampleRate);
    assert!(format!("{err}").contains("采样率"));

    cfg = CombFilterConfig::default();
    cfg.delay_samples = 0.25;
    let err = match CombFilter::new(cfg) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert_eq!(err, CombFilterError::InvalidDelaySamples);
    assert!(format!("{err}").contains("延迟"));

    cfg = CombFilterConfig::default();
    cfg.feedback_gain = 1.05;
    let err = match CombFilter::new(cfg) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert_eq!(err, CombFilterError::InvalidFeedbackGain);
    assert!(format!("{err}").contains("反馈增益"));

    cfg = CombFilterConfig::default();
    cfg.damping = 1.2;
    let err = match CombFilter::new(cfg) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert_eq!(err, CombFilterError::InvalidDamping);
    assert!(format!("{err}").contains("阻尼"));

    cfg = CombFilterConfig::default();
    cfg.wet_mix = -0.1;
    let err = match CombFilter::new(cfg) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert_eq!(err, CombFilterError::InvalidMix);
    assert!(format!("{err}").contains("干湿比"));
}

#[test]
fn feedforward_impulse_produces_exact_echo_at_integer_delay() {
    let cfg = CombFilterConfig {
        delay_samples: 8.0,
        feedforward_gain: 0.75,
        feedback_gain: 0.0,
        dry_gain: 1.0,
        damping: 0.0,
        wet_mix: 1.0,
        topology: CombTopology::Feedforward,
        interpolation: InterpolationMode::Linear,
        dc_block_enabled: false,
        soft_clip_enabled: false,
        smoothing_coeff: 1.0,
        ..CombFilterConfig::default()
    };
    let mut filter = match CombFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let mut out = [0.0f32; 20];
    let mut input = [0.0f32; 20];
    input[0] = 1.0;
    assert!(filter.process_block(&input, &mut out).is_ok());
    assert!((out[0] - 1.0).abs() < 1.0e-6);
    assert!((out[8] - 0.75).abs() < 1.0e-6);
    assert!(out[16].abs() < 1.0e-6);
}

#[test]
fn feedback_damping_attenuates_high_frequencies_and_stays_stable() {
    let cfg = CombFilterConfig {
        delay_samples: 16.0,
        feedforward_gain: 0.0,
        feedback_gain: 0.99,
        dry_gain: 1.0,
        damping: 0.6,
        wet_mix: 1.0,
        topology: CombTopology::Feedback,
        interpolation: InterpolationMode::CubicHermite,
        dc_block_enabled: true,
        soft_clip_enabled: true,
        smoothing_coeff: 1.0,
        ..CombFilterConfig::default()
    };
    let mut filter = match CombFilter::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    for i in 0..4000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = filter.process_sample(x);
        assert!(y.is_finite());
        assert!(y.abs() <= 2.5);
    }
    let dc_mag = match evaluate_damping_magnitude(0.6, 0.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let nyq_mag = match evaluate_damping_magnitude(0.6, 0.5) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!((dc_mag - 1.0).abs() < 1.0e-4);
    assert!(nyq_mag < 0.3);
}

#[test]
fn hybrid_comb_handles_fractional_delay_across_all_interpolators() {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::Lagrange4,
        InterpolationMode::AllpassFirstOrder,
    ];
    for mode in modes {
        let cfg = CombFilterConfig {
            delay_samples: 12.37,
            feedforward_gain: 0.6,
            feedback_gain: 0.72,
            dry_gain: 1.0,
            damping: 0.25,
            wet_mix: 0.8,
            topology: CombTopology::Hybrid,
            interpolation: mode,
            smoothing_coeff: 1.0,
            ..CombFilterConfig::default()
        };
        let mut filter = match CombFilter::new(cfg) {
            Ok(f) => f,
            Err(_) => return assert!(false),
        };
        let mut energy = 0.0f32;
        for i in 0..256 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let y = filter.process_sample(x);
            assert!(y.is_finite());
            energy += y * y;
        }
        assert!(energy > 0.5);
    }
}

#[test]
fn non_finite_input_triggers_safe_reset_and_telemetry() {
    let mut filter = match CombFilter::new(CombFilterConfig::default()) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let y_nan = filter.process_sample(f32::NAN);
    assert_eq!(y_nan, 0.0);
    let y_inf = filter.process_sample(f32::INFINITY);
    assert_eq!(y_inf, 0.0);
    assert_eq!(filter.telemetry().non_finite_resets, 2);
}

#[test]
fn stereo_comb_spread_and_block_validation() {
    let cfg = CombFilterConfig {
        delay_samples: 32.0,
        lfo_rate_hz: 1.5,
        lfo_depth_samples: 2.0,
        wet_mix: 1.0,
        ..CombFilterConfig::default()
    };
    let mut stereo = match StereoCombFilter::new(cfg, 12.0) {
        Ok(s) => s,
        Err(_) => return assert!(false),
    };
    assert_eq!(stereo.spread_samples(), 12.0);
    let left_in = [1.0, 0.0, 0.0, 0.0];
    let right_in = [1.0, 0.0, 0.0, 0.0];
    let mut left_out = [0.0; 4];
    let mut right_out = [0.0; 4];
    assert!(
        stereo
            .process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out)
            .is_ok()
    );
    let bad = [0.0; 2];
    assert_eq!(
        stereo.process_stereo_block(&left_in, &bad, &mut left_out, &mut right_out),
        Err(CombFilterError::BufferLengthMismatch)
    );
}

#[test]
fn rt60_helper_and_magnitude_response_are_consistent() {
    let g = match compute_feedback_for_rt60(480.0, 48_000.0, 1.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(g > 0.9 && g < 0.95);
    let cfg = CombFilterConfig {
        delay_samples: 4.0,
        feedforward_gain: 1.0,
        feedback_gain: 0.0,
        dry_gain: 1.0,
        damping: 0.0,
        wet_mix: 1.0,
        topology: CombTopology::Feedforward,
        ..CombFilterConfig::default()
    };
    let dc = match evaluate_comb_magnitude_response(&cfg, 0.0) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let notch = match evaluate_comb_magnitude_response(&cfg, 0.125) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!((dc - 2.0).abs() < 1.0e-3);
    assert!(notch < 1.0e-2);
}

#[test]
fn cutoff_hz_damping_and_delay_ms_setters() {
    let mut filter = match CombFilter::new(CombFilterConfig::default()) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    assert!(filter.set_delay_ms(5.0).is_ok());
    assert!((filter.config().delay_samples - 240.0).abs() < 1.0e-3);
    assert!(filter.set_damping_cutoff_hz(4_000.0).is_ok());
    let d = filter.config().damping;
    assert!(d > 0.4 && d < 0.8);
    assert_eq!(
        filter.set_damping_cutoff_hz(30_000.0),
        Err(CombFilterError::InvalidCutoffHz)
    );
    assert!(filter.estimate_fundamental_hz() > 190.0 && filter.estimate_fundamental_hz() < 210.0);
}
