use super::*;

fn make_info(
    system_time_ns: u64,
    sample_position: u64,
    sample_rate: f64,
    buffer_size_frames: u32,
    flags: AsioTimeInfoFlags,
) -> AsioTimeInfo {
    AsioTimeInfo {
        speed: 1.0,
        system_time_ns,
        sample_position,
        sample_rate,
        flags,
        callback_arrival_ns: system_time_ns,
        buffer_size_frames,
    }
}

fn default_corrector() -> AsioTimeInfoDriftCorrector {
    match AsioTimeInfoDriftCorrector::new(DriftSpecConfig::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建默认校正器失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_asio_time_info_flags_parse_and_missing_set() {
    let raw = 0b0010_0111 | (1 << 12);
    let diag = AsioTimeInfoFlags::from_raw(raw).diagnose();
    assert!(diag.system_time_valid);
    assert!(diag.sample_position_valid);
    assert!(diag.sample_rate_valid);
    assert!(!diag.speed_valid);
    assert!(!diag.sample_rate_changed);
    assert!(diag.clock_source_changed);
    assert_eq!(diag.unknown_bits, 1 << 12);
    assert!(diag.usable_for_dll);
    assert!(diag.missing_required.contains(&MissingFlagKind::SpeedValid));
    assert_eq!(diag.missing_required.len(), 1);
}

#[test]
fn test_asio_64bit_pair_conversion_and_negative_rejection() {
    let time_val = AsioTimeInfo::from_asio_time_pair(2, 0x0000_0040);
    assert_eq!(time_val, Ok((2_u64 << 32) | 0x40));

    let neg_time = AsioTimeInfo::from_asio_time_pair(-1, 10);
    assert!(neg_time.is_err());

    let sample_val = AsioTimeInfo::from_asio_sample_pair(1, 512);
    assert_eq!(sample_val, Ok((1_u64 << 32) | 512));

    let neg_sample = AsioTimeInfo::from_asio_sample_pair(-3, 0);
    assert!(neg_sample.is_err());
}

#[test]
fn test_dll_tracks_positive_and_negative_clock_drift_ppm() {
    let sr = 48_000.0;
    let buf = 256_u32;
    let target_ppm = 120.0;
    let nominal_period_ns = (buf as f64) * 1_000_000_000.0 / sr;
    let actual_period_ns = nominal_period_ns / (1.0 + target_ppm / 1_000_000.0);

    let mut config = DriftSpecConfig::default();
    config.dll_bandwidth_hz = 2.0;
    config.window_capacity = 32;
    let mut corrector = match AsioTimeInfoDriftCorrector::new(config) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let flags = AsioTimeInfoFlags::standard_valid();
    let mut t_ns: f64 = 1_000_000_000.0;
    let mut pos = 0_u64;
    let mut last_snap = None;

    for _ in 0..120 {
        let info = make_info(t_ns.round() as u64, pos, sr, buf, flags);
        if let Ok(snap) = corrector.process(&info) {
            last_snap = Some(snap);
        }
        t_ns += actual_period_ns;
        pos += buf as u64;
    }

    if let Some(snap) = last_snap {
        assert!((snap.window_ppm - target_ppm).abs() < 2.0);
        assert!((snap.output_ppm - target_ppm).abs() < 15.0);
        assert!(snap.resampling_ratio > 1.0);
        assert!(snap.lock_confidence > 0.5);
    } else {
        assert!(false, "缺少快照输出");
    }

    let neg_ppm = -85.0;
    let neg_period_ns = nominal_period_ns / (1.0 + neg_ppm / 1_000_000.0);
    corrector.reset();
    let mut t_neg: f64 = 2_000_000_000.0;
    let mut pos_neg = 0_u64;
    let mut neg_snap = None;

    for _ in 0..120 {
        let info = make_info(t_neg.round() as u64, pos_neg, sr, buf, flags);
        if let Ok(snap) = corrector.process(&info) {
            neg_snap = Some(snap);
        }
        t_neg += neg_period_ns;
        pos_neg += buf as u64;
    }

    if let Some(snap) = neg_snap {
        assert!((snap.window_ppm - neg_ppm).abs() < 2.0);
        assert!(snap.output_ppm < 0.0);
        assert!(snap.resampling_ratio < 1.0);
    } else {
        assert!(false, "缺少负漂移快照输出");
    }
}

#[test]
fn test_detects_time_and_sample_regression_with_soft_reset() {
    let mut corrector = default_corrector();
    let flags = AsioTimeInfoFlags::standard_valid();
    let period_ns = 5_333_333_u64;

    let _ = corrector.process(&make_info(1_000_000_000, 0, 48_000.0, 256, flags));
    let _ = corrector.process(&make_info(
        1_000_000_000 + period_ns,
        256,
        48_000.0,
        256,
        flags,
    ));

    let reg_snap = corrector.process(&make_info(1_000_000_000, 256, 48_000.0, 256, flags));
    match reg_snap {
        Ok(snap) => {
            assert!(
                snap.anomalies
                    .contains(&DriftAnomalyKind::SystemTimeRegression)
            );
            assert!(
                snap.anomalies
                    .contains(&DriftAnomalyKind::SamplePositionRegression)
            );
            assert_eq!(snap.reset_action, ResetAction::SoftReset);
            assert!(snap.smooth_reset.active);
        }
        Err(err) => assert!(false, "倒流检测应返回快照而非错误：{}", err),
    }
}

#[test]
fn test_detects_sample_rate_jump_and_hard_reset_smooth_ramp() {
    let mut config = DriftSpecConfig::default();
    config.smooth_reset_callbacks = 4;
    let mut corrector = match AsioTimeInfoDriftCorrector::new(config) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建校正器失败：{}", err);
            return;
        }
    };
    let flags = AsioTimeInfoFlags::standard_valid();

    let _ = corrector.process(&make_info(1_000_000_000, 0, 48_000.0, 256, flags));
    let _ = corrector.process(&make_info(1_005_333_333, 256, 48_000.0, 256, flags));

    let jump = corrector.process(&make_info(1_010_666_666, 512, 96_000.0, 256, flags));
    match jump {
        Ok(snap) => {
            assert!(snap.anomalies.contains(&DriftAnomalyKind::SampleRateJump));
            assert_eq!(snap.reset_action, ResetAction::HardReset);
            assert!(snap.smooth_reset.active);
            assert_eq!(snap.smooth_reset.remaining_callbacks, 4);
        }
        Err(err) => assert!(false, "采样率突跳检测失败：{}", err),
    }

    let step_ns = 2_666_667_u64;
    let mut active_after = true;
    for i in 1..=4 {
        let info = make_info(
            1_010_666_666 + i * step_ns,
            512 + i * 256,
            96_000.0,
            256,
            flags,
        );
        if let Ok(snap) = corrector.process(&info) {
            active_after = snap.smooth_reset.active;
        }
    }
    assert!(!active_after);
}

#[test]
fn test_detects_late_callback_and_holds_state() {
    let mut corrector = default_corrector();
    let flags = AsioTimeInfoFlags::standard_valid();

    let _ = corrector.process(&make_info(1_000_000_000, 0, 48_000.0, 256, flags));
    let late = corrector.process(&make_info(1_025_000_000, 256, 48_000.0, 256, flags));
    match late {
        Ok(snap) => {
            assert!(snap.anomalies.contains(&DriftAnomalyKind::LateCallback));
            assert_eq!(snap.reset_action, ResetAction::HoldState);
            assert_eq!(snap.window_len, 0);
        }
        Err(err) => assert!(false, "回调迟到检测失败：{}", err),
    }
}

#[test]
fn test_invalid_config_and_inputs_return_simplified_chinese_errors() {
    let mut cfg = DriftSpecConfig::default();
    cfg.nominal_sample_rate = 100.0;
    match AsioTimeInfoDriftCorrector::new(cfg) {
        Ok(_) => assert!(false, "非法采样率应报错"),
        Err(err) => {
            let msg = format!("{}", err);
            assert!(msg.contains("标称采样率无效"));
        }
    }

    let mut corrector = default_corrector();
    let flags = AsioTimeInfoFlags::standard_valid();
    match corrector.process(&make_info(1_000_000_000, 0, 48_000.0, 0, flags)) {
        Ok(_) => assert!(false, "零缓冲帧数应报错"),
        Err(err) => {
            let msg = format!("{}", err);
            assert!(msg.contains("缓冲帧数无效"));
        }
    }

    let mut bad_speed = make_info(1_000_000_000, 0, 48_000.0, 256, flags);
    bad_speed.speed = f64::NAN;
    match corrector.process(&bad_speed) {
        Ok(_) => assert!(false, "NaN 倍速应报错"),
        Err(err) => {
            let msg = format!("{}", err);
            assert!(msg.contains("非有限数值"));
        }
    }
}

#[test]
fn test_clock_source_changed_and_fingerprint_determinism() {
    let mut c1 = default_corrector();
    let mut c2 = default_corrector();
    let flags_normal = AsioTimeInfoFlags::standard_valid();
    let flags_changed = flags_normal.with_clock_source_changed(true);

    let seq = [
        make_info(1_000_000_000, 0, 48_000.0, 256, flags_normal),
        make_info(1_005_333_333, 256, 48_000.0, 256, flags_normal),
        make_info(1_010_666_666, 512, 48_000.0, 256, flags_changed),
        make_info(1_016_000_000, 768, 48_000.0, 256, flags_normal),
    ];

    for item in &seq {
        let _ = c1.process(item);
        let _ = c2.process(item);
    }

    assert_eq!(
        c1.deterministic_fingerprint(),
        c2.deterministic_fingerprint()
    );
    assert!(c1.deterministic_fingerprint().starts_with("asio-drift-v1:"));
    assert_eq!(
        c1.anomaly_counts()
            .get(&DriftAnomalyKind::ClockSourceChanged),
        Some(&1)
    );
}
