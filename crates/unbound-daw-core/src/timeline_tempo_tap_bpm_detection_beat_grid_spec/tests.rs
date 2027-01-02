use super::*;

#[test]
fn tap_tempo_sliding_median_locks_120_bpm_and_rejects_outliers() -> Result<(), String> {
    let mut session =
        TapTempoSession::new(TapTempoConfig::default()).map_err(|err| err.to_string())?;
    assert_eq!(
        session.record_tap(0.0).map_err(|err| err.to_string())?,
        None
    );

    let taps = [500.0, 1002.0, 1499.0, 2001.0, 2100.0, 2600.0, 3101.0];
    let mut last_estimate = None;
    for ts in taps {
        last_estimate = session.record_tap(ts).map_err(|err| err.to_string())?;
    }

    let Some(est) = last_estimate else {
        return Err("预期获得有效打拍测速结果".to_string());
    };
    assert!((est.bpm - 120.0).abs() < 0.8);
    assert_eq!(est.rejected_outlier_count, 1);
    assert_eq!(est.stability, TapStabilityGrade::Locked);
    assert!(est.confidence > 0.75);
    assert!(est.diagnostic_zh.contains("稳定锁定"));
    Ok(())
}

#[test]
fn tap_tempo_timeout_auto_resets_session() -> Result<(), String> {
    let config = TapTempoConfig {
        timeout_ms: 1500.0,
        ..TapTempoConfig::default()
    };
    let mut session = TapTempoSession::new(config).map_err(|err| err.to_string())?;
    assert_eq!(
        session.record_tap(100.0).map_err(|err| err.to_string())?,
        None
    );
    assert!(
        session
            .record_tap(600.0)
            .map_err(|err| err.to_string())?
            .is_some()
    );
    assert_eq!(session.reset_count(), 0);

    let after_timeout = session.record_tap(2600.0).map_err(|err| err.to_string())?;
    assert!(after_timeout.is_none());
    assert_eq!(session.reset_count(), 1);
    assert_eq!(session.tap_count(), 1);

    let Some(new_est) = session.record_tap(3000.0).map_err(|err| err.to_string())? else {
        return Err("超时重置后第二次打拍应产生新测速结果".to_string());
    };
    assert!((new_est.bpm - 150.0).abs() < 0.01);
    Ok(())
}

#[test]
fn tap_tempo_rejects_non_monotonic_and_invalid_config() {
    let bad_cfg = TapTempoConfig {
        window_size: 2,
        ..TapTempoConfig::default()
    };
    let cfg_err = TapTempoSession::new(bad_cfg);
    assert!(matches!(
        cfg_err,
        Err(TapTempoBeatGridError::InvalidWindowSize(2))
    ));
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("滑动中值滤波窗口长度无效"));
    }

    let ok_session = TapTempoSession::new(TapTempoConfig::default());
    assert!(ok_session.is_ok());
    if let Ok(mut session) = ok_session {
        assert!(session.record_tap(500.0).is_ok());
        let mono_err = session.record_tap(500.0);
        assert!(matches!(
            mono_err,
            Err(TapTempoBeatGridError::NonMonotonicTimestamp)
        ));
        let neg_err = session.record_tap(-10.0);
        assert!(matches!(
            neg_err,
            Err(TapTempoBeatGridError::NonMonotonicTimestamp)
        ));
    }
}

#[test]
fn tap_tempo_sliding_window_evicts_old_intervals_on_tempo_change() -> Result<(), String> {
    let config = TapTempoConfig {
        window_size: 4,
        outlier_ratio_min: 0.4,
        outlier_ratio_max: 2.2,
        ..TapTempoConfig::default()
    };
    let mut session = TapTempoSession::new(config).map_err(|err| err.to_string())?;
    let mut t = 0.0;
    let _ = session.record_tap(t).map_err(|err| err.to_string())?;
    for _ in 0..4 {
        t += 600.0;
        let _ = session.record_tap(t).map_err(|err| err.to_string())?;
    }
    let slow_est = session.current_estimate().map_err(|err| err.to_string())?;
    assert!((slow_est.bpm - 100.0).abs() < 0.01);

    for _ in 0..4 {
        t += 480.0;
        let _ = session.record_tap(t).map_err(|err| err.to_string())?;
    }
    let fast_est = session.current_estimate().map_err(|err| err.to_string())?;
    assert_eq!(session.window_intervals().len(), 4);
    assert!((fast_est.bpm - 125.0).abs() < 0.01);
    Ok(())
}

#[test]
fn detect_bpm_from_steady_transients_with_phase_offset() -> Result<(), String> {
    let phase = 125.0;
    let period = 60_000.0 / 128.0;
    let mut transients = Vec::new();
    for i in 0..16_u64 {
        transients.push(AudioTransient {
            id: i + 1,
            time_ms: phase + (i as f64) * period,
            strength: if i % 4 == 0 { 0.95 } else { 0.72 },
            is_downbeat_hint: i % 4 == 0,
        });
    }

    let report = detect_bpm_from_transients(&transients, &BpmDetectionConfig::default())
        .map_err(|err| err.to_string())?;
    assert!((report.detected_bpm - 128.0).abs() < 0.6);
    assert!((report.phase_offset_ms - phase).abs() < 2.0);
    assert!(report.confidence > 0.6);
    assert_eq!(report.used_transient_count, 16);
    assert!(report.diagnostic_zh.contains("音频瞬态测速"));
    Ok(())
}

#[test]
fn detect_bpm_filters_weak_noise_and_resolves_half_time_octave() -> Result<(), String> {
    let period_65 = 60_000.0 / 65.0;
    let mut transients = Vec::new();
    for i in 0..10_u64 {
        transients.push(AudioTransient {
            id: i * 2 + 1,
            time_ms: (i as f64) * period_65,
            strength: 0.85,
            is_downbeat_hint: i % 2 == 0,
        });
        transients.push(AudioTransient {
            id: i * 2 + 2,
            time_ms: (i as f64) * period_65 + 173.0,
            strength: 0.05,
            is_downbeat_hint: false,
        });
    }

    let cfg = BpmDetectionConfig {
        min_bpm: 90.0,
        max_bpm: 170.0,
        preferred_center_bpm: 130.0,
        min_transient_strength: 0.2,
        histogram_bin_bpm: 0.5,
    };
    let report = detect_bpm_from_transients(&transients, &cfg).map_err(|err| err.to_string())?;
    assert_eq!(report.used_transient_count, 10);
    assert!((report.detected_bpm - 130.0).abs() < 1.0);
    assert!(report.octave_adjusted);
    assert!(report.diagnostic_zh.contains("倍速折返校正"));
    Ok(())
}

#[test]
fn beat_grid_spec_tick_sample_roundtrip_and_swing_lines() -> Result<(), String> {
    let spec = BeatGridSpec {
        bpm: 120.0,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        origin_offset_ms: 100.0,
        sample_rate_hz: 48_000,
        ppqn: 960,
        swing_ratio: 0.6,
    };
    spec.validate().map_err(|err| err.to_string())?;

    let ticks = spec.ms_to_ticks(600.0);
    assert_eq!(ticks, 960);
    assert!((spec.ticks_to_ms(ticks) - 600.0).abs() < 1e-6);
    assert_eq!(spec.ms_to_sample_frame(1000.0), 48_000);

    let lines = spec
        .build_grid_lines(100.0, 1100.0, BeatGridDivision::Eighth)
        .map_err(|err| err.to_string())?;
    assert_eq!(lines.len(), 5);
    assert!(lines[0].is_downbeat);
    assert!((lines[0].time_ms - 100.0).abs() < 1e-6);
    assert!((lines[1].time_ms - 400.0).abs() < 1e-6);
    assert!((lines[2].time_ms - 600.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn align_transients_pull_within_tolerance_respects_boundary_and_strength() -> Result<(), String> {
    let spec = BeatGridSpec {
        bpm: 120.0,
        origin_offset_ms: 0.0,
        ..BeatGridSpec::default()
    };
    let transients = [
        AudioTransient {
            id: 10,
            time_ms: 20.0,
            strength: 0.9,
            is_downbeat_hint: true,
        },
        AudioTransient {
            id: 11,
            time_ms: 515.0,
            strength: 0.8,
            is_downbeat_hint: false,
        },
        AudioTransient {
            id: 12,
            time_ms: 1120.0,
            strength: 0.8,
            is_downbeat_hint: false,
        },
    ];
    let cfg = BeatGridAlignmentConfig {
        division: BeatGridDivision::Quarter,
        policy: GridAlignmentPolicy::PullWithinTolerance,
        tolerance_ms: 35.0,
        quantize_strength: 0.5,
        min_transient_strength: 0.1,
    };

    let plan =
        align_transients_to_beat_grid(&spec, &transients, &cfg).map_err(|err| err.to_string())?;
    assert_eq!(plan.snapped_count, 2);
    assert_eq!(plan.unaligned_count, 1);
    assert!(plan.snapped_transient_ids.contains(&10));
    assert!(plan.snapped_transient_ids.contains(&11));
    assert!(!plan.snapped_transient_ids.contains(&12));
    assert!((plan.items[0].aligned_time_ms - 10.0).abs() < 1e-6);
    assert!((plan.items[1].aligned_time_ms - 507.5).abs() < 1e-6);
    assert!((plan.items[2].aligned_time_ms - 1120.0).abs() < 1e-6);
    assert!(plan.mean_abs_error_after_ms < plan.mean_abs_error_before_ms);
    assert_eq!(plan.by_bar_counts.get(&1), Some(&3));
    Ok(())
}

#[test]
fn align_transients_downbeat_priority_snaps_bar_hints() -> Result<(), String> {
    let spec = BeatGridSpec {
        bpm: 120.0,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        origin_offset_ms: 0.0,
        ..BeatGridSpec::default()
    };
    let transients = [
        AudioTransient {
            id: 1,
            time_ms: 80.0,
            strength: 0.95,
            is_downbeat_hint: true,
        },
        AudioTransient {
            id: 2,
            time_ms: 2090.0,
            strength: 0.95,
            is_downbeat_hint: true,
        },
    ];
    let cfg = BeatGridAlignmentConfig {
        division: BeatGridDivision::Quarter,
        policy: GridAlignmentPolicy::DownbeatPriority,
        tolerance_ms: 20.0,
        quantize_strength: 1.0,
        min_transient_strength: 0.1,
    };

    let plan =
        align_transients_to_beat_grid(&spec, &transients, &cfg).map_err(|err| err.to_string())?;
    assert_eq!(plan.snapped_count, 2);
    assert!((plan.items[0].aligned_time_ms - 0.0).abs() < 1e-6);
    assert!((plan.items[1].aligned_time_ms - 2000.0).abs() < 1e-6);
    assert_eq!(plan.items[0].target_bar_index, 1);
    assert_eq!(plan.items[1].target_bar_index, 2);
    assert!((plan.mean_abs_error_after_ms).abs() < 1e-6);
    Ok(())
}

#[test]
fn fuse_tap_and_transient_grid_reconciles_octave_difference() -> Result<(), String> {
    let mut session =
        TapTempoSession::new(TapTempoConfig::default()).map_err(|err| err.to_string())?;
    for i in 0..6 {
        let _ = session
            .record_tap((i as f64) * 500.0)
            .map_err(|err| err.to_string())?;
    }
    let tap_est = session.current_estimate().map_err(|err| err.to_string())?;

    let detection = BpmDetectionReport {
        detected_bpm: 240.0,
        raw_median_bpm: 240.0,
        phase_offset_ms: 42.5,
        confidence: 0.9,
        used_transient_count: 16,
        octave_adjusted: false,
        candidates: Vec::new(),
        diagnostic_zh: String::from("测试报告"),
    };

    let fused =
        fuse_tap_and_transient_grid(&tap_est, &detection, TimeSignature::default(), 48_000, 960)
            .map_err(|err| err.to_string())?;
    assert!((fused.bpm - 120.0).abs() < 0.05);
    assert!((fused.origin_offset_ms - 42.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn validation_errors_report_simplified_chinese_diagnostics() {
    let bad_sig = TimeSignature {
        numerator: 3,
        denominator: 6,
    };
    let sig_err = bad_sig.validate();
    assert!(matches!(
        sig_err,
        Err(TapTempoBeatGridError::InvalidTimeSignature {
            numerator: 3,
            denominator: 6
        })
    ));
    if let Err(err) = sig_err {
        assert!(err.to_string().contains("拍号无效"));
    }

    let bad_spec = BeatGridSpec {
        sample_rate_hz: 4_000,
        ..BeatGridSpec::default()
    };
    let sr_err = bad_spec.validate();
    assert!(matches!(
        sr_err,
        Err(TapTempoBeatGridError::InvalidSampleRate(4_000))
    ));
    if let Err(err) = sr_err {
        assert!(err.to_string().contains("采样率超出支持范围"));
    }

    let bad_align = BeatGridAlignmentConfig {
        quantize_strength: 1.5,
        ..BeatGridAlignmentConfig::default()
    };
    let align_err = bad_align.validate();
    assert!(matches!(
        align_err,
        Err(TapTempoBeatGridError::InvalidQuantizeStrength)
    ));
}

#[test]
fn beat_grid_division_and_policy_labels_are_simplified_chinese() {
    assert_eq!(BeatGridDivision::Bar.label_zh(), "小节网格");
    assert_eq!(BeatGridDivision::Quarter.label_zh(), "四分音符网格");
    assert_eq!(BeatGridDivision::TripletEighth.label_zh(), "八分三连音网格");
    assert_eq!(
        GridAlignmentPolicy::NearestGridLine.label_zh(),
        "最近网格线吸附"
    );
    assert_eq!(
        GridAlignmentPolicy::PullWithinTolerance.label_zh(),
        "容差区间内牵引吸附"
    );
    assert_eq!(
        GridAlignmentPolicy::DownbeatPriority.label_zh(),
        "强拍优先对齐"
    );
}
