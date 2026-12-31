use super::*;

#[test]
fn steady_120_bpm_estimates_accurately_with_high_confidence() {
    let mut tracker = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!(tracker.is_empty());
    assert_eq!(tracker.len(), 0);
    assert_eq!(tracker.config().max_history, 16);

    for i in 0..8 {
        let ts = (i as f64) * 500.0;
        let status = match tracker.record_tap(ts) {
            Ok(value) => value,
            Err(err) => assert_unreachable_err(&err),
        };
        assert_eq!(
            status,
            TapRecordStatus::Recorded {
                tap_count: i + 1,
                reset_due_to_timeout: false,
            }
        );
    }

    assert_eq!(tracker.timestamps().len(), 8);
    let estimate = match tracker.estimate() {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!((estimate.bpm - 120.0).abs() < 0.01);
    assert!((estimate.beat_period_ms - 500.0).abs() < 0.01);
    assert!(estimate.confidence > 0.95);
    assert!(estimate.r_squared > 0.999);
    assert!(estimate.cv_interval < 0.001);
    assert_eq!(estimate.kept_intervals, 7);
    assert!(estimate.rejected_intervals.is_empty());
    assert!((estimate.median_interval_ms - 500.0).abs() < 0.01);
    assert!(estimate.mad_ms < 0.01);
    assert_eq!(
        estimate.multiplier_advice.suggestion,
        TempoMultiplierSuggestion::KeepCurrent
    );
    assert_eq!(
        estimate.multiplier_advice.suggestion.label_zh(),
        "保持当前速度"
    );
    assert_eq!(estimate.multiplier_advice.ratio, 1.0);
}

#[test]
fn mad_outlier_rejection_removes_spike_interval() {
    let mut tracker = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    let taps = [0.0, 500.0, 1002.0, 1498.0, 2250.0, 2751.0, 3250.0, 3749.0];
    for ts in taps {
        assert!(tracker.record_tap(ts).is_ok());
    }
    let estimate = match tracker.estimate() {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert_eq!(estimate.rejected_intervals.len(), 1);
    assert_eq!(estimate.rejected_intervals[0].index, 3);
    assert!(estimate.rejected_intervals[0].reason.contains("MAD"));
    assert!((estimate.bpm - 120.0).abs() < 0.8);
    assert_eq!(estimate.kept_intervals, 6);
}

#[test]
fn timeout_auto_resets_queue_and_reports_flag() {
    let mut tracker = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!(tracker.record_tap(0.0).is_ok());
    assert!(tracker.record_tap(500.0).is_ok());
    let status = match tracker.record_tap(5_000.0) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert_eq!(
        status,
        TapRecordStatus::Recorded {
            tap_count: 1,
            reset_due_to_timeout: true,
        }
    );
    assert_eq!(tracker.len(), 1);
    tracker.reset();
    assert!(tracker.is_empty());
}

#[test]
fn half_time_and_double_time_suggestions_trigger_correctly() {
    let mut fast = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    for i in 0..5 {
        assert!(fast.record_tap((i as f64) * 300.0).is_ok());
    }
    let fast_est = match fast.estimate() {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!((fast_est.bpm - 200.0).abs() < 0.1);
    assert_eq!(
        fast_est.multiplier_advice.suggestion,
        TempoMultiplierSuggestion::HalfTime
    );
    assert!((fast_est.multiplier_advice.suggested_bpm - 100.0).abs() < 0.1);
    assert_eq!(
        fast_est.multiplier_advice.suggestion.label_zh(),
        "建议半速修正（×0.5）"
    );

    let mut slow = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    for i in 0..5 {
        assert!(slow.record_tap((i as f64) * 1_000.0).is_ok());
    }
    let slow_est = match slow.estimate() {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!((slow_est.bpm - 60.0).abs() < 0.1);
    assert_eq!(
        slow_est.multiplier_advice.suggestion,
        TempoMultiplierSuggestion::DoubleTime
    );
    assert!((slow_est.multiplier_advice.suggested_bpm - 120.0).abs() < 0.1);
    assert_eq!(
        slow_est.multiplier_advice.suggestion.label_zh(),
        "建议倍速修正（×2）"
    );
}

#[test]
fn beat_snap_alignment_works_with_grid_and_tolerance() {
    let mut tracker = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    for i in 0..5 {
        assert!(tracker.record_tap(1_000.0 + (i as f64) * 500.0).is_ok());
    }
    let snap = match tracker.snap_timestamp(1_242.0, 2, 15.0) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert_eq!(snap.grid_step_index, 1);
    assert!((snap.grid_step_ms - 250.0).abs() < 0.01);
    assert!((snap.snapped_ms - 1_250.0).abs() < 0.01);
    assert!((snap.delta_ms - 8.0).abs() < 0.01);
    assert!(snap.within_tolerance);

    let outside = match snap_to_beat_grid(1_300.0, 1_000.0, 500.0, 2, 10.0) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    assert!(!outside.within_tolerance);
    assert!((outside.original_ms - 1_300.0).abs() < 0.01);
    assert!((outside.snapped_ms - 1_250.0).abs() < 0.01);
    assert!((outside.delta_ms + 50.0).abs() < 0.01);
}

#[test]
fn queue_evicts_oldest_when_exceeding_max_history() {
    let config = TapTempoConfig {
        max_history: 4,
        ..TapTempoConfig::default()
    };
    let mut tracker = match TapTempoTracker::new(config) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    for i in 0..6 {
        assert!(tracker.record_tap((i as f64) * 500.0).is_ok());
    }
    assert_eq!(tracker.len(), 4);
    assert_eq!(tracker.timestamps().front().copied(), Some(1_000.0));
}

#[test]
fn error_variants_report_simplified_chinese_messages() {
    let invalid_cfg = TapTempoConfig {
        max_history: 2,
        ..TapTempoConfig::default()
    };
    let cfg_err = TapTempoTracker::new(invalid_cfg);
    assert!(cfg_err.is_err());
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("打拍测速配置无效"));
    }

    let mut tracker = match TapTempoTracker::new(TapTempoConfig::default()) {
        Ok(value) => value,
        Err(err) => assert_unreachable_err(&err),
    };
    let nan_err = tracker.record_tap(f64::NAN);
    assert_eq!(nan_err, Err(TapTempoError::NonFiniteTimestamp));
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("有限数值"));
    }

    assert!(tracker.record_tap(500.0).is_ok());
    let mono_err = tracker.record_tap(500.0);
    assert!(matches!(
        mono_err,
        Err(TapTempoError::NonMonotonicTimestamp { .. })
    ));
    if let Err(err) = mono_err {
        assert!(err.to_string().contains("严格递增"));
    }

    let insuf_err = tracker.estimate();
    assert!(matches!(
        insuf_err,
        Err(TapTempoError::InsufficientTaps {
            required: 3,
            actual: 1
        })
    ));
    if let Err(err) = insuf_err {
        assert!(err.to_string().contains("有效拍点数量不足"));
    }

    assert!(tracker.record_tap(600.0).is_ok());
    assert!(tracker.record_tap(700.0).is_ok());
    let rejected_err = tracker.estimate();
    assert_eq!(rejected_err, Err(TapTempoError::AllIntervalsRejected));
    if let Err(err) = rejected_err {
        assert!(err.to_string().contains("离群剔除"));
    }

    let bpm_err = TapTempoError::BpmOutOfRange {
        bpm: 300.0,
        min_bpm: 40.0,
        max_bpm: 240.0,
    };
    assert!(bpm_err.to_string().contains("超出允许范围"));

    let grid_err = snap_to_beat_grid(100.0, 0.0, 500.0, 0, 5.0);
    assert_eq!(grid_err, Err(TapTempoError::InvalidGridDivision));
    if let Err(err) = grid_err {
        assert!(err.to_string().contains("大于零"));
    }

    let nf_err = snap_to_beat_grid(f64::INFINITY, 0.0, 500.0, 1, 5.0);
    assert!(matches!(
        nf_err,
        Err(TapTempoError::NonFiniteValue {
            field: "timestamp_ms"
        })
    ));
    if let Err(err) = nf_err {
        assert!(err.to_string().contains("字段"));
    }

    let period_err = snap_to_beat_grid(100.0, 0.0, 0.0, 1, 5.0);
    assert_eq!(period_err, Err(TapTempoError::InvalidBeatPeriod));
    if let Err(err) = period_err {
        assert!(err.to_string().contains("拍周期"));
    }

    let tol_err = snap_to_beat_grid(100.0, 0.0, 500.0, 1, -1.0);
    assert_eq!(tol_err, Err(TapTempoError::NegativeTolerance));
    if let Err(err) = tol_err {
        assert!(err.to_string().contains("吸附容差"));
    }
}

fn assert_unreachable_err(err: &TapTempoError) -> ! {
    assert!(false, "预期成功但返回错误：{err}");
    std::process::abort()
}
