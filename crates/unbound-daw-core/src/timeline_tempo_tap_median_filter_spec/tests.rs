use super::{
    OctaveSnapResult, TapStabilityLevel, TapTempoConfig, TapTempoError, TapTempoEstimator,
    TempoOctaveSnap, clamp_bpm, compute_median, compute_trimmed_mean, filter_jitter_outliers,
    interval_ms_to_bpm, snap_octave_bpm,
};

fn approx_eq(lhs: f64, rhs: f64, tol: f64) -> bool {
    (lhs - rhs).abs() <= tol
}

#[test]
fn config_validation_rejects_invalid_bounds_with_chinese_messages() {
    let mut cfg = TapTempoConfig::default_config();
    cfg.window_capacity = 1;
    let err = TapTempoEstimator::new(cfg).err();
    assert_eq!(err, Some(TapTempoError::InvalidWindowCapacity));
    assert!(
        err.is_some_and(|e| e.to_string().contains("滑动窗口容量")),
        "expected chinese error message"
    );

    let mut cfg = TapTempoConfig::default_config();
    cfg.min_interval_ms = 0.0;
    assert_eq!(
        cfg.validate().err(),
        Some(TapTempoError::InvalidMinInterval)
    );

    let mut cfg = TapTempoConfig::default_config();
    cfg.timeout_ms = 100.0;
    assert_eq!(cfg.validate().err(), Some(TapTempoError::InvalidTimeout));

    let mut cfg = TapTempoConfig::default_config();
    cfg.min_bpm = 200.0;
    cfg.max_bpm = 100.0;
    assert_eq!(cfg.validate().err(), Some(TapTempoError::InvalidBpmBounds));

    let mut cfg = TapTempoConfig::default_config();
    cfg.trim_ratio = 0.5;
    assert_eq!(cfg.validate().err(), Some(TapTempoError::InvalidTrimRatio));

    let mut cfg = TapTempoConfig::default_config();
    cfg.outlier_deviation_ratio = 1.2;
    assert_eq!(
        cfg.validate().err(),
        Some(TapTempoError::InvalidOutlierDeviationRatio)
    );
}

#[test]
fn steady_120_bpm_taps_converge_to_locked() {
    let cfg = TapTempoConfig::default_config();
    let Ok(mut estimator) = TapTempoEstimator::new(cfg) else {
        return;
    };

    assert_eq!(estimator.config().window_capacity, 8);
    assert_eq!(estimator.tap_count(), 0);
    assert!(estimator.last_tap_ms().is_none());

    let timestamps = [0.0, 500.0, 1000.0, 1500.0, 2000.0, 2500.0];
    let mut last_snapshot = estimator.current_snapshot();
    for ts in timestamps {
        let Ok(snapshot) = estimator.record_tap(ts) else {
            return;
        };
        last_snapshot = snapshot;
    }

    assert_eq!(last_snapshot.tap_count, 6);
    assert_eq!(last_snapshot.window_len, 5);
    assert_eq!(last_snapshot.accepted_interval_count, 5);
    assert_eq!(last_snapshot.rejected_outlier_count, 0);
    assert!(!last_snapshot.reset_due_to_timeout);
    assert!(
        last_snapshot
            .raw_median_ms
            .is_some_and(|v| approx_eq(v, 500.0, 1e-6))
    );
    assert!(
        last_snapshot
            .trimmed_mean_ms
            .is_some_and(|v| approx_eq(v, 500.0, 1e-6))
    );
    assert!(
        last_snapshot
            .estimated_bpm
            .is_some_and(|v| approx_eq(v, 120.0, 1e-6))
    );
    assert!(
        last_snapshot
            .clamped_bpm
            .is_some_and(|v| approx_eq(v, 120.0, 1e-6))
    );
    assert!(last_snapshot.jitter_cv.is_some_and(|v| v <= 1e-9));
    assert!(last_snapshot.stability_score >= 0.99);
    assert_eq!(last_snapshot.stability_level, TapStabilityLevel::Locked);
}

#[test]
fn timeout_resets_session_and_restarts_window() {
    let mut cfg = TapTempoConfig::default_config();
    cfg.timeout_ms = 1200.0;
    let Ok(mut estimator) = TapTempoEstimator::new(cfg) else {
        return;
    };

    assert!(estimator.record_tap(0.0).is_ok());
    assert!(estimator.record_tap(500.0).is_ok());
    assert!(estimator.record_tap(1000.0).is_ok());
    assert_eq!(estimator.window_intervals().len(), 2);

    let Ok(reset_snap) = estimator.record_tap(2500.0) else {
        return;
    };
    assert!(reset_snap.reset_due_to_timeout);
    assert_eq!(reset_snap.tap_count, 1);
    assert_eq!(reset_snap.window_len, 0);
    assert_eq!(
        reset_snap.stability_level,
        TapStabilityLevel::InsufficientSamples
    );
    assert!(approx_eq(reset_snap.stability_score, 0.0, 1e-9));

    let Ok(next_snap) = estimator.record_tap(3100.0) else {
        return;
    };
    assert!(!next_snap.reset_due_to_timeout);
    assert_eq!(next_snap.window_len, 1);
    assert!(
        next_snap
            .estimated_bpm
            .is_some_and(|v| approx_eq(v, 100.0, 1e-6))
    );

    estimator.reset();
    assert_eq!(estimator.tap_count(), 0);
    assert!(estimator.window_intervals().is_empty());
}

#[test]
fn sliding_window_evicts_oldest_interval_and_filters_outliers() {
    let mut cfg = TapTempoConfig::default_config();
    cfg.window_capacity = 5;
    let Ok(mut estimator) = TapTempoEstimator::new(cfg) else {
        return;
    };

    let timestamps = [0.0, 500.0, 1002.0, 2200.0, 2698.0, 3199.0, 3701.0];
    let mut last_snapshot = estimator.current_snapshot();
    for ts in timestamps {
        let Ok(snapshot) = estimator.record_tap(ts) else {
            return;
        };
        last_snapshot = snapshot;
    }

    assert_eq!(last_snapshot.window_len, 5);
    assert_eq!(last_snapshot.rejected_outlier_count, 1);
    assert_eq!(last_snapshot.accepted_interval_count, 4);
    assert!(
        last_snapshot
            .clamped_bpm
            .is_some_and(|v| approx_eq(v, 120.0, 1.0))
    );
    assert_eq!(last_snapshot.stability_level, TapStabilityLevel::Locked);
}

#[test]
fn timestamp_error_cases_are_handled_deterministically() {
    let Ok(mut estimator) = TapTempoEstimator::new(TapTempoConfig::default_config()) else {
        return;
    };

    assert_eq!(
        estimator.record_tap(-1.0).err(),
        Some(TapTempoError::InvalidTimestamp)
    );
    assert_eq!(
        estimator.record_tap(f64::NAN).err(),
        Some(TapTempoError::InvalidTimestamp)
    );
    assert!(estimator.record_tap(1000.0).is_ok());
    assert_eq!(
        estimator.record_tap(900.0).err(),
        Some(TapTempoError::NonMonotonicTimestamp)
    );
    assert_eq!(
        estimator.record_tap(1000.0).err(),
        Some(TapTempoError::ZeroInterval)
    );
}

#[test]
fn debounce_ignores_sub_minimum_interval_and_clamps_bpm() {
    let mut cfg = TapTempoConfig::default_config();
    cfg.min_interval_ms = 200.0;
    cfg.min_bpm = 80.0;
    cfg.max_bpm = 160.0;
    let Ok(mut estimator) = TapTempoEstimator::new(cfg) else {
        return;
    };

    assert!(estimator.record_tap(0.0).is_ok());
    let Ok(bounce_snap) = estimator.record_tap(80.0) else {
        return;
    };
    assert_eq!(bounce_snap.window_len, 0);

    assert!(estimator.record_tap(1100.0).is_ok());
    let Ok(slow_snap) = estimator.record_tap(2120.0) else {
        return;
    };
    assert!(slow_snap.estimated_bpm.is_some_and(|v| v < 80.0));
    assert!(
        slow_snap
            .clamped_bpm
            .is_some_and(|v| approx_eq(v, 80.0, 1e-6))
    );
}

#[test]
fn statistical_helpers_and_octave_snap_work_as_specified() {
    assert!(compute_median(&[]).is_none());
    assert!(compute_median(&[500.0, 480.0, 520.0]).is_some_and(|v| approx_eq(v, 500.0, 1e-6)));
    assert!(
        compute_median(&[480.0, 500.0, 520.0, 540.0]).is_some_and(|v| approx_eq(v, 510.0, 1e-6))
    );

    let trimmed = compute_trimmed_mean(&[100.0, 498.0, 500.0, 502.0, 1200.0], 0.2);
    assert!(trimmed.is_some_and(|v| approx_eq(v, 500.0, 1e-6)));

    let (accepted, rejected) = filter_jitter_outliers(&[500.0, 505.0, 495.0, 1000.0], 0.2);
    assert_eq!(accepted.len(), 3);
    assert_eq!(rejected, 1);

    assert!(interval_ms_to_bpm(0.0).is_none());
    assert!(interval_ms_to_bpm(500.0).is_some_and(|v| approx_eq(v, 120.0, 1e-6)));
    assert!(approx_eq(clamp_bpm(420.0, 40.0, 240.0), 240.0, 1e-6));

    let Ok(double_snap) = snap_octave_bpm(61.0, 120.0, 0.1, 30.0, 300.0) else {
        return;
    };
    assert_eq!(
        double_snap,
        OctaveSnapResult {
            source_bpm: 61.0,
            anchor_bpm: 120.0,
            snapped_bpm: 122.0,
            relation: TempoOctaveSnap::DoubleTime,
            relative_error: (2.0_f64 / 120.0_f64).abs(),
        }
    );

    let Ok(half_snap) = snap_octave_bpm(236.0, 120.0, 0.1, 30.0, 300.0) else {
        return;
    };
    assert_eq!(half_snap.relation, TempoOctaveSnap::HalfTime);
    assert!(approx_eq(half_snap.snapped_bpm, 118.0, 1e-6));

    let Ok(original_snap) = snap_octave_bpm(121.0, 120.0, 0.1, 30.0, 300.0) else {
        return;
    };
    assert_eq!(original_snap.relation, TempoOctaveSnap::Original);
    assert!(approx_eq(original_snap.snapped_bpm, 121.0, 1e-6));

    assert_eq!(
        snap_octave_bpm(120.0, 0.0, 0.1, 30.0, 300.0).err(),
        Some(TapTempoError::InvalidAnchorBpm)
    );
    assert_eq!(
        snap_octave_bpm(120.0, 120.0, 0.5, 30.0, 300.0).err(),
        Some(TapTempoError::InvalidSnapTolerance)
    );
}
