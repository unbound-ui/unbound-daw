use super::{
    DcBlockerConfig, DcBlockerError, FirstOrderDcBlockerDsp, FixedNoiseShaping, GainCompensation,
    compute_gain_factor, compute_pole_radius, flush_denormal, magnitude_response_squared,
};

fn build_default_blocker() -> Result<FirstOrderDcBlockerDsp, DcBlockerError> {
    FirstOrderDcBlockerDsp::new(DcBlockerConfig::default())
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = DcBlockerConfig::default();
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidSampleRate)
    );

    cfg = DcBlockerConfig::default();
    cfg.sample_rate_hz = f64::NAN;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidSampleRate)
    );

    cfg = DcBlockerConfig::default();
    cfg.channels = 0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidChannelCount)
    );

    cfg = DcBlockerConfig::default();
    cfg.channels = 17;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidChannelCount)
    );

    cfg = DcBlockerConfig::default();
    cfg.cutoff_hz = 0.5;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidCutoffHz)
    );

    cfg = DcBlockerConfig::default();
    cfg.cutoff_hz = 250.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidCutoffHz)
    );

    cfg = DcBlockerConfig::default();
    cfg.bypass_fade_ms = -1.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidBypassFadeMs)
    );

    cfg = DcBlockerConfig::default();
    cfg.coeff_smooth_ms = 600.0;
    assert_eq!(
        FirstOrderDcBlockerDsp::new(cfg).err(),
        Some(DcBlockerError::InvalidCoeffSmoothMs)
    );
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        DcBlockerError::InvalidSampleRate,
        DcBlockerError::InvalidChannelCount,
        DcBlockerError::InvalidCutoffHz,
        DcBlockerError::CutoffExceedsNyquistLimit,
        DcBlockerError::InvalidBypassFadeMs,
        DcBlockerError::InvalidCoeffSmoothMs,
        DcBlockerError::InvalidPoleRadius,
        DcBlockerError::ChannelIndexOutOfRange,
        DcBlockerError::InvalidInitialDcOffset,
        DcBlockerError::EmptyBuffer,
    ];
    for err in errors {
        let msg = err.as_str_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(
        GainCompensation::Direct
            .label_zh()
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    );
    assert!(
        FixedNoiseShaping::FirstOrderErrorFeedback
            .label_zh()
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    );
}

#[test]
fn f64_dc_offset_is_attenuated_toward_zero() {
    let mut cfg = DcBlockerConfig::default();
    cfg.cutoff_hz = 20.0;
    let Ok(mut dsp) = FirstOrderDcBlockerDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let mut last = 1.0_f64;
    let mut i = 0;
    while i < 24_000 {
        if let Ok(y) = dsp.process_sample_f64(0, 0.5) {
            last = y;
        }
        i += 1;
    }
    assert!(last.abs() < 1.0e-5);
    let Ok(tel) = dsp.telemetry(0) else {
        assert!(false, "读取遥测失败");
        return;
    };
    assert!((tel.last_dc_estimate - 0.5).abs() < 1.0e-4);
    assert_eq!(tel.processed_samples, 24_000);
}

#[test]
fn q31_fixed_point_blocks_dc_without_overflow_or_deadband() {
    let mut cfg = DcBlockerConfig::default();
    cfg.cutoff_hz = 25.0;
    cfg.channels = 1;
    cfg.fixed_noise_shaping = FixedNoiseShaping::FirstOrderErrorFeedback;
    let Ok(mut dsp) = FirstOrderDcBlockerDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let dc_input = (0.4 * 2_147_483_648.0) as i32;
    let mut last = i32::MAX;
    let mut i = 0;
    while i < 30_000 {
        if let Ok(y) = dsp.process_sample_q31(0, dc_input) {
            last = y;
        }
        i += 1;
    }
    let residual = (last as f64).abs() / 2_147_483_648.0;
    assert!(residual < 1.0e-3);
    let Ok(tel) = dsp.telemetry(0) else {
        assert!(false, "读取遥测失败");
        return;
    };
    assert_eq!(tel.fixed_point_saturations, 0);
}

#[test]
fn warm_reset_to_dc_eliminates_startup_pop() {
    let Ok(mut dsp) = build_default_blocker() else {
        assert!(false, "初始化失败");
        return;
    };
    assert!(dsp.reset_channel_to_dc(0, 0.35).is_ok());
    let Ok(first) = dsp.process_sample_f64(0, 0.35) else {
        assert!(false, "处理样本失败");
        return;
    };
    assert!(first.abs() < 1.0e-12);
}

#[test]
fn non_finite_inputs_are_sanitized_without_poisoning_state() {
    let Ok(mut dsp) = build_default_blocker() else {
        assert!(false, "初始化失败");
        return;
    };
    let Ok(y_nan) = dsp.process_sample_f64(0, f64::NAN) else {
        assert!(false, "处理 NaN 失败");
        return;
    };
    let Ok(y_inf) = dsp.process_sample_f64(0, f64::INFINITY) else {
        assert!(false, "处理 Inf 失败");
        return;
    };
    let Ok(y_neg_inf) = dsp.process_sample_f64(0, f64::NEG_INFINITY) else {
        assert!(false, "处理负 Inf 失败");
        return;
    };
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(y_neg_inf.is_finite());
    let Ok(tel) = dsp.telemetry(0) else {
        assert!(false, "读取遥测失败");
        return;
    };
    assert_eq!(tel.non_finite_sanitized_count, 3);
}

#[test]
fn bypass_crossfade_is_click_free_and_settles() {
    let mut cfg = DcBlockerConfig::default();
    cfg.bypass_fade_ms = 2.0;
    cfg.sample_rate_hz = 48_000.0;
    let Ok(mut dsp) = FirstOrderDcBlockerDsp::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let mut i = 0;
    while i < 2_000 {
        let _ = dsp.process_sample_f64(0, 0.5);
        i += 1;
    }
    dsp.set_bypassed(true);
    let Ok(mut prev) = dsp.process_sample_f64(0, 0.5) else {
        assert!(false, "处理样本失败");
        return;
    };
    let mut max_step = 0.0_f64;
    i = 0;
    while i < 120 {
        if let Ok(curr) = dsp.process_sample_f64(0, 0.5) {
            let step = (curr - prev).abs();
            if step > max_step {
                max_step = step;
            }
            prev = curr;
        }
        i += 1;
    }
    assert!(max_step < 0.05);
    let Ok(tel) = dsp.telemetry(0) else {
        assert!(false, "读取遥测失败");
        return;
    };
    assert!(tel.is_bypassed);
    assert!(tel.is_bypass_settled);
    assert!((prev - 0.5).abs() < 1.0e-6);
}

#[test]
fn cutoff_change_ramps_smoothly_and_preserves_checksum_determinism() {
    let Ok(mut dsp_a) = build_default_blocker() else {
        assert!(false, "初始化失败");
        return;
    };
    let Ok(mut dsp_b) = build_default_blocker() else {
        assert!(false, "初始化失败");
        return;
    };
    assert!(dsp_a.set_cutoff_hz(40.0).is_ok());
    assert!(dsp_b.set_cutoff_hz(40.0).is_ok());
    let mut i = 0;
    while i < 512 {
        let sample = if i % 2 == 0 { 0.25 } else { -0.25 };
        assert!(dsp_a.process_sample_f64(0, sample).is_ok());
        assert!(dsp_b.process_sample_f64(0, sample).is_ok());
        i += 1;
    }
    assert_eq!(
        dsp_a.state_checksum_fnv1a64(),
        dsp_b.state_checksum_fnv1a64()
    );
    let Ok(tel) = dsp_a.telemetry(0) else {
        assert!(false, "读取遥测失败");
        return;
    };
    let Ok(r10) = compute_pole_radius(10.0, 48_000.0) else {
        assert!(false, "计算极点失败");
        return;
    };
    assert!(tel.current_pole_r < r10);
}

#[test]
fn frequency_response_blocks_dc_and_preserves_nyquist_gain() {
    let Ok(pole_r) = compute_pole_radius(15.0, 48_000.0) else {
        assert!(false, "计算极点失败");
        return;
    };
    let dc_mag_sq =
        magnitude_response_squared(0.0, 48_000.0, pole_r, GainCompensation::UnityNyquist);
    let nyq_mag_sq =
        magnitude_response_squared(24_000.0, 48_000.0, pole_r, GainCompensation::UnityNyquist);
    let mid_mag_sq =
        magnitude_response_squared(1_000.0, 48_000.0, pole_r, GainCompensation::UnityNyquist);
    assert!(dc_mag_sq < 1.0e-12);
    assert!((nyq_mag_sq - 1.0).abs() < 1.0e-9);
    assert!((mid_mag_sq - 1.0).abs() < 1.0e-3);
    assert!(compute_gain_factor(pole_r, GainCompensation::UnityNyquist) > 1.0);
    assert_eq!(flush_denormal(1.0e-22), 0.0);
    assert_eq!(flush_denormal(0.1), 0.1);
}

#[test]
fn block_processing_rejects_empty_and_out_of_range_channel() {
    let Ok(mut dsp) = build_default_blocker() else {
        assert!(false, "初始化失败");
        return;
    };
    let mut empty_f32: [f32; 0] = [];
    let mut empty_q31: [i32; 0] = [];
    assert_eq!(
        dsp.process_block_f32_in_place(0, &mut empty_f32).err(),
        Some(DcBlockerError::EmptyBuffer)
    );
    assert_eq!(
        dsp.process_block_q31_in_place(0, &mut empty_q31).err(),
        Some(DcBlockerError::EmptyBuffer)
    );
    let mut buf_f32 = [0.25_f32; 8];
    assert_eq!(
        dsp.process_block_f32_in_place(2, &mut buf_f32).err(),
        Some(DcBlockerError::ChannelIndexOutOfRange)
    );
    assert!(dsp.process_block_f32_in_place(1, &mut buf_f32).is_ok());
    let mut buf_q31 = [100_000_i32; 8];
    assert!(dsp.process_block_q31_in_place(1, &mut buf_q31).is_ok());
}
