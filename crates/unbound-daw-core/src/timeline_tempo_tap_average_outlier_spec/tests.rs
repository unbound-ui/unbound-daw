use super::{
    IntervalClassification, OutlierMethod, TapEvent, TapStatus, TapTempoError, TapTempoPolicy,
    TapTempoTracker, bpm_to_interval_ms, interval_ms_to_bpm, process_tap_sequence, validate_policy,
};

#[test]
fn steady_120_bpm_taps_estimate_accurately() {
    let policy = TapTempoPolicy::default();
    let events = vec![
        TapEvent {
            tap_id: 1,
            timestamp_ms: 0,
        },
        TapEvent {
            tap_id: 2,
            timestamp_ms: 500,
        },
        TapEvent {
            tap_id: 3,
            timestamp_ms: 1000,
        },
        TapEvent {
            tap_id: 4,
            timestamp_ms: 1500,
        },
        TapEvent {
            tap_id: 5,
            timestamp_ms: 2000,
        },
    ];
    let (statuses, report) = match process_tap_sequence(&policy, &events) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(statuses[0], TapStatus::Primed);
    assert_eq!(report.total_taps, 5);
    assert_eq!(report.accepted_intervals, 4);
    assert_eq!(report.timeout_resets, 0);
    assert_eq!(report.seen_tap_ids.len(), 5);
    let Some(estimate) = report.estimate else {
        assert!(false, "应产出有效速度估计");
        return;
    };
    assert!((estimate.bpm - 120.0).abs() < 1e-6);
    assert!((estimate.rounded_bpm - 120.0).abs() < 1e-6);
    assert_eq!(estimate.inlier_count, 4);
    assert_eq!(estimate.outlier_count, 0);
    assert!((estimate.stability_ratio - 1.0).abs() < 1e-6);
    assert!((estimate.jitter_ms - 0.0).abs() < 1e-6);
    assert_eq!(
        report.classification_counts.get("有效内点").copied(),
        Some(4)
    );
}

#[test]
fn mad_outlier_rejection_removes_spurious_long_interval() {
    let policy = TapTempoPolicy {
        outlier_method: OutlierMethod::MedianAbsoluteDeviation,
        outlier_threshold: 2.0,
        window_size: 6,
        ..TapTempoPolicy::default()
    };
    let events = vec![
        TapEvent {
            tap_id: 10,
            timestamp_ms: 0,
        },
        TapEvent {
            tap_id: 11,
            timestamp_ms: 500,
        },
        TapEvent {
            tap_id: 12,
            timestamp_ms: 1002,
        },
        TapEvent {
            tap_id: 13,
            timestamp_ms: 1500,
        },
        TapEvent {
            tap_id: 14,
            timestamp_ms: 2800,
        },
        TapEvent {
            tap_id: 15,
            timestamp_ms: 3300,
        },
    ];
    let (_statuses, report) = match process_tap_sequence(&policy, &events) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    let Some(estimate) = report.estimate else {
        assert!(false, "应产出有效速度估计");
        return;
    };
    assert_eq!(estimate.raw_interval_count, 5);
    assert_eq!(estimate.outlier_count, 1);
    assert_eq!(estimate.inlier_count, 4);
    assert!((estimate.bpm - 119.88).abs() < 0.25);
    assert!(
        estimate
            .samples
            .iter()
            .any(|s| s.tap_id == 14 && s.classification == IntervalClassification::OutlierHigh)
    );
}

#[test]
fn iqr_and_relative_mean_methods_reject_short_outlier() {
    for method in [
        OutlierMethod::InterquartileRange,
        OutlierMethod::RelativeMeanDeviation,
    ] {
        let policy = TapTempoPolicy {
            outlier_method: method,
            outlier_threshold: 1.5,
            debounce_ms: 40,
            ..TapTempoPolicy::default()
        };
        let events = vec![
            TapEvent {
                tap_id: 1,
                timestamp_ms: 0,
            },
            TapEvent {
                tap_id: 2,
                timestamp_ms: 500,
            },
            TapEvent {
                tap_id: 3,
                timestamp_ms: 1000,
            },
            TapEvent {
                tap_id: 4,
                timestamp_ms: 1500,
            },
            TapEvent {
                tap_id: 5,
                timestamp_ms: 1710,
            },
            TapEvent {
                tap_id: 6,
                timestamp_ms: 2210,
            },
        ];
        let (_statuses, report) = match process_tap_sequence(&policy, &events) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "意外失败：{err}");
                return;
            }
        };
        let Some(estimate) = report.estimate else {
            assert!(false, "应产出有效速度估计");
            return;
        };
        assert!(estimate.outlier_count >= 1);
        assert!(
            estimate
                .samples
                .iter()
                .any(|s| s.tap_id == 5 && s.classification == IntervalClassification::OutlierLow)
        );
    }
}

#[test]
fn timeout_resets_window_and_increments_session_index() {
    let policy = TapTempoPolicy {
        timeout_ms: 1200,
        min_intervals_for_estimate: 2,
        auto_reset_on_timeout: true,
        ..TapTempoPolicy::default()
    };
    let mut tracker = match TapTempoTracker::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let first = [
        TapEvent {
            tap_id: 1,
            timestamp_ms: 0,
        },
        TapEvent {
            tap_id: 2,
            timestamp_ms: 600,
        },
        TapEvent {
            tap_id: 3,
            timestamp_ms: 1200,
        },
    ];
    for event in first {
        assert!(tracker.record_tap(event).is_ok());
    }
    assert_eq!(tracker.window_len(), 2);
    assert_eq!(tracker.session_index(), 1);

    let reset_status = tracker.record_tap(TapEvent {
        tap_id: 4,
        timestamp_ms: 3000,
    });
    assert_eq!(reset_status, Ok(TapStatus::ResetByTimeout { gap_ms: 1800 }));
    assert_eq!(tracker.window_len(), 0);
    assert_eq!(tracker.session_index(), 2);
    assert!(matches!(
        tracker.evaluate_window(),
        Err(TapTempoError::InsufficientTaps {
            recorded: 0,
            required: 2
        })
    ));

    let second = [
        TapEvent {
            tap_id: 5,
            timestamp_ms: 3400,
        },
        TapEvent {
            tap_id: 6,
            timestamp_ms: 3800,
        },
    ];
    for event in second {
        assert!(tracker.record_tap(event).is_ok());
    }
    let report = tracker.build_report();
    assert_eq!(report.timeout_resets, 1);
    let Some(estimate) = report.estimate else {
        assert!(false, "新会话应产出速度估计");
        return;
    };
    assert!((estimate.bpm - 150.0).abs() < 1e-6);
}

#[test]
fn debounce_and_out_of_range_intervals_are_filtered() {
    let policy = TapTempoPolicy {
        min_bpm: 60.0,
        max_bpm: 180.0,
        debounce_ms: 80,
        ..TapTempoPolicy::default()
    };
    let events = vec![
        TapEvent {
            tap_id: 1,
            timestamp_ms: 0,
        },
        TapEvent {
            tap_id: 2,
            timestamp_ms: 40,
        },
        TapEvent {
            tap_id: 3,
            timestamp_ms: 500,
        },
        TapEvent {
            tap_id: 4,
            timestamp_ms: 1700,
        },
        TapEvent {
            tap_id: 5,
            timestamp_ms: 2200,
        },
    ];
    let (statuses, report) = match process_tap_sequence(&policy, &events) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(statuses[1], TapStatus::IgnoredDebounce { interval_ms: 40 });
    assert!(matches!(
        statuses[3],
        TapStatus::OutOfRangeInterval {
            interval_ms: 1200,
            ..
        }
    ));
    assert_eq!(report.debounced_taps, 1);
    assert_eq!(report.out_of_range_taps, 1);
    assert_eq!(report.accepted_intervals, 2);
}

#[test]
fn duplicate_tap_id_and_timestamp_regression_fail_with_chinese_messages() {
    let policy = TapTempoPolicy::default();
    let mut tracker = match TapTempoTracker::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        tracker
            .record_tap(TapEvent {
                tap_id: 7,
                timestamp_ms: 1000,
            })
            .is_ok()
    );
    let dup = tracker.record_tap(TapEvent {
        tap_id: 7,
        timestamp_ms: 1500,
    });
    assert!(matches!(
        dup,
        Err(TapTempoError::DuplicateTapId { tap_id: 7 })
    ));
    if let Err(err) = dup {
        assert!(err.to_string().contains("重复敲击编号"));
    }

    let reg = tracker.record_tap(TapEvent {
        tap_id: 8,
        timestamp_ms: 900,
    });
    assert!(matches!(
        reg,
        Err(TapTempoError::TimestampRegression {
            previous_ms: 1000,
            current_ms: 900
        })
    ));
    if let Err(err) = reg {
        assert!(err.to_string().contains("时间戳倒退"));
    }
}

#[test]
fn sliding_window_evicts_oldest_interval_when_full() {
    let policy = TapTempoPolicy {
        window_size: 3,
        min_intervals_for_estimate: 2,
        ..TapTempoPolicy::default()
    };
    let events = vec![
        TapEvent {
            tap_id: 1,
            timestamp_ms: 0,
        },
        TapEvent {
            tap_id: 2,
            timestamp_ms: 1000,
        },
        TapEvent {
            tap_id: 3,
            timestamp_ms: 1500,
        },
        TapEvent {
            tap_id: 4,
            timestamp_ms: 2000,
        },
        TapEvent {
            tap_id: 5,
            timestamp_ms: 2500,
        },
    ];
    let (_statuses, report) = match process_tap_sequence(&policy, &events) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    let Some(estimate) = report.estimate else {
        assert!(false, "应产出有效速度估计");
        return;
    };
    assert_eq!(estimate.raw_interval_count, 3);
    assert!((estimate.bpm - 120.0).abs() < 1e-6);
}

#[test]
fn policy_and_conversion_validation_boundaries() {
    let invalid_bpm = TapTempoPolicy {
        min_bpm: 200.0,
        max_bpm: 100.0,
        ..TapTempoPolicy::default()
    };
    assert!(matches!(
        validate_policy(&invalid_bpm),
        Err(TapTempoError::InvalidPolicy(_))
    ));

    let invalid_window = TapTempoPolicy {
        window_size: 1,
        ..TapTempoPolicy::default()
    };
    assert!(matches!(
        validate_policy(&invalid_window),
        Err(TapTempoError::InvalidPolicy(_))
    ));

    let invalid_nan = TapTempoPolicy {
        outlier_threshold: f64::NAN,
        ..TapTempoPolicy::default()
    };
    assert!(matches!(
        validate_policy(&invalid_nan),
        Err(TapTempoError::InvalidPolicy(_))
    ));

    assert!(matches!(
        interval_ms_to_bpm(0),
        Err(TapTempoError::IntervalTooShort {
            interval_ms: 0,
            min_allowed_ms: 1
        })
    ));
    assert!(matches!(
        bpm_to_interval_ms(f64::INFINITY),
        Err(TapTempoError::NonFiniteValue(_))
    ));
    if let Ok(ms) = bpm_to_interval_ms(120.0) {
        assert!((ms - 500.0).abs() < 1e-9);
    } else {
        assert!(false, "120 BPM 换算不应失败");
    }
}
