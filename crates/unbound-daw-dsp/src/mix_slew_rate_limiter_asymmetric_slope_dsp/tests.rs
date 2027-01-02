use super::{
    AsymmetricSlewLimiter, SlewConfig, SlewError, SlewLimitMode, SlewSlopeMode, StereoLinkMode,
    StereoSlewLimiter, apply_soft_knee_limit, apply_soft_rational_limit,
    compute_effective_slope_limits,
};

#[test]
fn config_validation_rejects_out_of_range_values() {
    assert!(matches!(
        SlewConfig::new(500.0, 1_000.0, 1_000.0),
        Err(SlewError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        SlewConfig::new(48_000.0, 0.0, 1_000.0),
        Err(SlewError::InvalidRiseRate(_))
    ));
    assert!(matches!(
        SlewConfig::new(48_000.0, 1_000.0, -5.0),
        Err(SlewError::InvalidFallRate(_))
    ));

    let bad_knee = SlewConfig {
        knee_ratio: 1.5,
        ..SlewConfig::default()
    };
    assert!(matches!(
        bad_knee.validate(),
        Err(SlewError::InvalidKneeRatio(_))
    ));

    let bad_mix = SlewConfig {
        mix: -0.1,
        ..SlewConfig::default()
    };
    assert!(matches!(bad_mix.validate(), Err(SlewError::InvalidMix(_))));

    let bad_max = SlewConfig {
        max_output_abs: f64::NAN,
        ..SlewConfig::default()
    };
    assert!(matches!(
        bad_max.validate(),
        Err(SlewError::InvalidMaxOutputAbs(_))
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        SlewError::InvalidSampleRate(0.0),
        SlewError::InvalidRiseRate(0.0),
        SlewError::InvalidFallRate(0.0),
        SlewError::InvalidKneeRatio(2.0),
        SlewError::InvalidMix(2.0),
        SlewError::InvalidMaxOutputAbs(0.0),
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn effective_slope_limits_match_ratio() {
    let Ok(cfg) = SlewConfig::new(48_000.0, 9_600.0, 2_400.0) else {
        assert!(false, "有效配置不应失败");
        return;
    };
    let Ok(limits) = compute_effective_slope_limits(&cfg) else {
        assert!(false, "计算步长上限不应失败");
        return;
    };
    assert!((limits.rise_step - 0.2).abs() < 1.0e-12);
    assert!((limits.fall_step - 0.05).abs() < 1.0e-12);
    assert!((cfg.asymmetry_ratio() - 4.0).abs() < 1.0e-12);
}

#[test]
fn hard_asymmetric_step_response_rises_faster_than_falls() {
    let Ok(mut lim) = AsymmetricSlewLimiter::new(1_000.0, 400.0, 100.0) else {
        assert!(false, "初始化限制器不应失败");
        return;
    };
    let r1 = lim.process_sample_detailed(1.0);
    assert!((r1.output - 0.4).abs() < 1.0e-12);
    assert!(r1.is_rise && r1.limited);

    let r2 = lim.process_sample_detailed(1.0);
    assert!((r2.output - 0.8).abs() < 1.0e-12);

    let r3 = lim.process_sample_detailed(1.0);
    assert!((r3.output - 1.0).abs() < 1.0e-12);
    assert!(!r3.limited);

    let f1 = lim.process_sample_detailed(0.0);
    assert!((f1.output - 0.9).abs() < 1.0e-12);
    assert!(!f1.is_rise && f1.limited);

    let f2 = lim.process_sample_detailed(0.0);
    assert!((f2.output - 0.8).abs() < 1.0e-12);

    let tel = lim.telemetry();
    assert_eq!(tel.processed_frames, 5);
    assert_eq!(tel.rise_limited_count, 2);
    assert_eq!(tel.fall_limited_count, 2);
    assert!(tel.peak_rise_rate_per_sec <= 400.0 + 1.0e-9);
    assert!(tel.peak_fall_rate_per_sec <= 100.0 + 1.0e-9);
}

#[test]
fn soft_knee_and_soft_rational_remain_bounded_and_monotonic() {
    let lim = 0.5;
    let mut prev_knee = -1.0;
    let mut prev_rat = -1.0;
    let mut i = 0;
    while i <= 40 {
        let mag = (i as f64) * 0.05;
        let out_knee = apply_soft_knee_limit(mag, lim, 0.4);
        let out_rat = apply_soft_rational_limit(mag, lim);
        assert!(out_knee >= prev_knee - 1.0e-12);
        assert!(out_knee <= lim + 1.0e-12);
        assert!(out_rat >= prev_rat - 1.0e-12);
        assert!(out_rat <= lim + 1.0e-12);
        prev_knee = out_knee;
        prev_rat = out_rat;
        i += 1;
    }

    let cfg = SlewConfig {
        sample_rate_hz: 4_000.0,
        rise_rate_per_sec: 1_000.0,
        fall_rate_per_sec: 500.0,
        limit_mode: SlewLimitMode::SoftRational,
        knee_ratio: 0.3,
        ..SlewConfig::default()
    };
    let Ok(mut processor) = AsymmetricSlewLimiter::from_config(cfg) else {
        assert!(false, "软有理模式初始化不应失败");
        return;
    };
    let res = processor.process_sample_detailed(10.0);
    assert!(res.output > 0.0 && res.output < 0.25);
    assert!(res.limited);
}

#[test]
fn magnitude_envelope_mode_handles_negative_peaks_symmetrically() {
    let cfg = SlewConfig {
        sample_rate_hz: 1_000.0,
        rise_rate_per_sec: 500.0,
        fall_rate_per_sec: 100.0,
        slope_mode: SlewSlopeMode::MagnitudeEnvelope,
        ..SlewConfig::default()
    };
    let Ok(mut lim) = AsymmetricSlewLimiter::from_config(cfg) else {
        assert!(false, "包络模式初始化不应失败");
        return;
    };
    let r1 = lim.process_sample_detailed(-1.0);
    assert!((r1.output - (-0.5)).abs() < 1.0e-12);
    assert!(r1.is_rise && r1.limited);

    let f1 = lim.process_sample_detailed(0.0);
    assert!((f1.output - (-0.4)).abs() < 1.0e-12);
    assert!(!f1.is_rise && f1.limited);
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() {
    let Ok(mut lim) = AsymmetricSlewLimiter::new(1_000.0, 1_000.0, 1_000.0) else {
        assert!(false, "初始化失败");
        return;
    };
    lim.reset(0.5);
    let _ = lim.process_sample(f64::NAN);
    let _ = lim.process_sample(f64::INFINITY);
    let _ = lim.process_sample(f64::NEG_INFINITY);
    let tel = lim.telemetry();
    assert_eq!(tel.non_finite_sanitized_count, 3);
    assert!(lim.last_output().is_finite());
}

#[test]
fn stereo_linked_mode_preserves_channel_ratio() {
    let cfg = SlewConfig {
        sample_rate_hz: 1_000.0,
        rise_rate_per_sec: 200.0,
        fall_rate_per_sec: 200.0,
        stereo_link: StereoLinkMode::LinkedMax,
        ..SlewConfig::default()
    };
    let Ok(mut st) = StereoSlewLimiter::from_config(cfg) else {
        assert!(false, "立体声初始化失败");
        return;
    };
    let (out_l, out_r) = st.process_frame(1.0, 0.5);
    assert!((out_l - 0.2).abs() < 1.0e-12);
    assert!((out_r - 0.1).abs() < 1.0e-12);
    assert!((out_l / out_r - 2.0).abs() < 1.0e-12);

    let mut interleaved = [0.4, 0.2, 0.0, 0.0];
    st.process_interleaved(&mut interleaved);
    assert!(interleaved[0].is_finite() && interleaved[1].is_finite());

    let mut left = [0.5, 0.1];
    let mut right = [0.5, 0.1];
    st.process_planar(&mut left, &mut right);
    assert!(left[0].is_finite() && right[0].is_finite());
}

#[test]
fn block_processing_and_time_estimates() {
    let Ok(mut lim) = AsymmetricSlewLimiter::new(48_000.0, 2_000.0, 500.0) else {
        assert!(false, "初始化失败");
        return;
    };
    assert!((lim.estimate_rise_time_ms(1.0) - 0.5).abs() < 1.0e-12);
    assert!((lim.estimate_fall_time_ms(1.0) - 2.0).abs() < 1.0e-12);

    let mut buf = [1.0, 1.0, 1.0, 0.0, 0.0];
    lim.process_block(&mut buf);
    assert!(buf[0] > 0.0 && buf[1] > buf[0] && buf[2] > buf[1]);
    assert!(buf[3] < buf[2] && buf[4] < buf[3]);
    assert_eq!(lim.telemetry().processed_frames, 5);
    lim.reset_telemetry();
    assert_eq!(lim.telemetry().processed_frames, 0);
}
