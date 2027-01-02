use super::*;

#[test]
fn default_config_passes_validation() {
    let cfg = PedalCalibConfig::default_stage("exp-1", "主表情踏板");
    assert_eq!(cfg.validate(), Ok(()));
}

#[test]
fn reject_invalid_configs_with_chinese_messages() {
    let mut cfg = PedalCalibConfig::default_stage(" ", "空标识");
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("不能为空"))
    );

    cfg = PedalCalibConfig::default_stage("exp-2", "范围过窄");
    cfg.raw_min = 1000;
    cfg.raw_max = 1100;
    cfg.min_span = 256;
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("校准区间"))
    );

    cfg = PedalCalibConfig::default_stage("exp-3", "死区过大");
    cfg.low_deadzone_ratio = 0.50;
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("死区"))
    );

    cfg = PedalCalibConfig::default_stage("exp-4", "滞回越界");
    cfg.hysteresis_threshold = 0.25;
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("滞回"))
    );

    cfg = PedalCalibConfig::default_stage("exp-5", "消抖越界");
    cfg.debounce_hold_ms = 500;
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("消抖"))
    );

    cfg = PedalCalibConfig::default_stage("exp-6", "曲线非法");
    cfg.curve = ResponseCurve::Exponential { gamma: 9.0 };
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("曲线"))
    );

    cfg = PedalCalibConfig::default_stage("exp-7", "滤波非法");
    cfg.smoothing = SmoothingMode::Ema { alpha: 0.0 };
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("滤波"))
    );

    cfg = PedalCalibConfig::default_stage("exp-8", "通道非法");
    cfg.midi_channel = 17;
    assert!(
        cfg.validate()
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("MIDI"))
    );
}

#[test]
fn calibration_capture_computes_range_with_margin() {
    let mut cap = RawCalibrationCapture::new();
    assert_eq!(
        cap.finish_into_range(256, 0.02),
        Err(PedalCalibError::CalibrationCaptureEmpty)
    );
    assert!(cap.push_sample(0).is_ok());
    assert!(cap.push_sample(16_383).is_ok());
    assert!(cap.push_sample(8_000).is_ok());
    assert_eq!(cap.sample_count(), 3);
    assert_eq!(cap.clipped_low_count(), 1);
    assert_eq!(cap.clipped_high_count(), 1);
    let range = cap.finish_into_range(256, 0.02);
    assert_eq!(range, Ok((328, 16_055)));
}

#[test]
fn deadzone_and_endpoint_snapping_behavior() {
    let mut cfg = PedalCalibConfig::default_stage("exp-dz", "死区测试");
    cfg.raw_min = 0;
    cfg.raw_max = 10_000;
    cfg.low_deadzone_ratio = 0.10;
    cfg.high_deadzone_ratio = 0.10;
    cfg.smoothing = SmoothingMode::Off;
    cfg.hysteresis_threshold = 0.02;
    cfg.debounce_hold_ms = 0;

    let Ok(mut proc) = PedalProcessor::new(cfg) else {
        assert!(false, "初始化处理器失败");
        return;
    };

    let low = proc.process_sample(500, 10);
    assert!(
        low.as_ref()
            .is_ok_and(|o| o.in_low_deadzone && o.normalized == 0.0 && o.midi_7bit == 0)
    );

    let mid = proc.process_sample(5_000, 20);
    assert!(mid.as_ref().is_ok_and(|o| {
        !o.in_low_deadzone && !o.in_high_deadzone && (o.normalized - 0.5).abs() < 1e-6
    }));

    let high = proc.process_sample(9_500, 30);
    assert!(
        high.as_ref()
            .is_ok_and(|o| o.in_high_deadzone && o.normalized == 1.0 && o.midi_7bit == 127)
    );
    assert!(proc.stats().endpoint_snap_count >= 2);
}

#[test]
fn hysteresis_and_debounce_suppress_micro_jitter() {
    let mut cfg = PedalCalibConfig::default_stage("exp-hys", "滞回消抖");
    cfg.raw_min = 0;
    cfg.raw_max = 10_000;
    cfg.low_deadzone_ratio = 0.0;
    cfg.high_deadzone_ratio = 0.0;
    cfg.smoothing = SmoothingMode::Off;
    cfg.hysteresis_threshold = 0.03;
    cfg.debounce_hold_ms = 20;

    let Ok(mut proc) = PedalProcessor::new(cfg) else {
        assert!(false, "初始化处理器失败");
        return;
    };

    let Ok(first) = proc.process_sample(5_000, 100) else {
        assert!(false, "首次采样失败");
        return;
    };
    assert!(first.emitted);

    let Ok(jitter) = proc.process_sample(5_150, 110) else {
        assert!(false, "抖动采样失败");
        return;
    };
    assert!(!jitter.emitted);

    let Ok(too_soon) = proc.process_sample(6_000, 115) else {
        assert!(false, "过早采样失败");
        return;
    };
    assert!(!too_soon.emitted);

    let Ok(accepted) = proc.process_sample(6_000, 125) else {
        assert!(false, "有效变化采样失败");
        return;
    };
    assert!(accepted.emitted);
    assert_eq!(proc.stats().emitted_count, 2);
    assert_eq!(proc.stats().suppressed_count, 2);
}

#[test]
fn smoothing_modes_and_inverted_polarity() {
    let mut cfg = PedalCalibConfig::default_stage("exp-sm", "平滑反转");
    cfg.raw_min = 0;
    cfg.raw_max = 10_000;
    cfg.low_deadzone_ratio = 0.0;
    cfg.high_deadzone_ratio = 0.0;
    cfg.hysteresis_threshold = 0.0;
    cfg.debounce_hold_ms = 0;
    cfg.polarity = PedalPolarity::RingWiper;
    cfg.smoothing = SmoothingMode::DualSpeed {
        rise_alpha: 0.5,
        fall_alpha: 0.25,
    };

    let Ok(mut proc) = PedalProcessor::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let Ok(s0) = proc.process_sample(10_000, 0) else {
        assert!(false, "采样失败");
        return;
    };
    assert!((s0.normalized - 0.0).abs() < 1e-9);
    let Ok(s1) = proc.process_sample(0, 10) else {
        assert!(false, "采样失败");
        return;
    };
    assert!((s1.smoothed - 0.5).abs() < 1e-9);
    let Ok(s2) = proc.process_sample(10_000, 20) else {
        assert!(false, "采样失败");
        return;
    };
    assert!((s2.smoothed - 0.375).abs() < 1e-9);
}

#[test]
fn registry_lock_prevents_overwrite_and_removal() {
    let mut reg = PedalCalibrationRegistry::new();
    let cfg = PedalCalibConfig::default_stage("exp-a", "踏板 A");
    assert_eq!(reg.register(cfg.clone()), Ok(()));
    assert_eq!(
        reg.register(cfg.clone()),
        Err(PedalCalibError::DuplicatePedalId("exp-a".to_string()))
    );
    assert_eq!(reg.lock("exp-a"), Ok(()));
    assert!(reg.is_locked("exp-a"));
    assert_eq!(
        reg.update(cfg),
        Err(PedalCalibError::PedalLocked("exp-a".to_string()))
    );
    assert_eq!(
        reg.remove("exp-a"),
        Err(PedalCalibError::PedalLocked("exp-a".to_string()))
    );
    assert_eq!(reg.unlock("exp-a"), Ok(()));
    assert!(reg.remove("exp-a").is_ok());
}

#[test]
fn reject_out_of_range_sample_and_non_monotonic_timestamp() {
    let cfg = PedalCalibConfig::default_stage("exp-err", "异常输入");
    let Ok(mut proc) = PedalProcessor::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    assert!(proc.process_sample(20_000, 10).is_err());
    assert!(proc.process_sample(5_000, 50).is_ok());
    assert!(proc.process_sample(5_000, 40).is_err());
}

#[test]
fn slewed_smoothing_limits_step_rate() {
    let mut cfg = PedalCalibConfig::default_stage("exp-slew", "斜率限幅");
    cfg.raw_min = 0;
    cfg.raw_max = 10_000;
    cfg.low_deadzone_ratio = 0.0;
    cfg.high_deadzone_ratio = 0.0;
    cfg.hysteresis_threshold = 0.0;
    cfg.debounce_hold_ms = 0;
    cfg.smoothing = SmoothingMode::Slewed {
        max_delta_per_ms: 0.01,
    };

    let Ok(mut proc) = PedalProcessor::new(cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let Ok(s0) = proc.process_sample(0, 0) else {
        assert!(false, "采样失败");
        return;
    };
    assert!((s0.smoothed - 0.0).abs() < 1e-9);
    let Ok(s1) = proc.process_sample(10_000, 20) else {
        assert!(false, "采样失败");
        return;
    };
    assert!((s1.smoothed - 0.2).abs() < 1e-9);
}
