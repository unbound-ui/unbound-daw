use super::*;

#[test]
fn config_validation_rejects_invalid_bounds_in_zh() {
    let err = TapTempoSpecConfig::new(3000, 2500, 8, 30.0, 300.0, 3.0, 12.0, 70.0, 180.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("防抖最小间隔"));

    let err = TapTempoSpecConfig::new(120, 2500, 1, 30.0, 300.0, 3.0, 12.0, 70.0, 180.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("滑动窗口容量"));

    let err = TapTempoSpecConfig::new(120, 2500, 8, 200.0, 100.0, 3.0, 12.0, 70.0, 180.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("速度范围无效"));

    let err = TapTempoSpecConfig::new(120, 2500, 8, 30.0, 300.0, 0.0, 12.0, 70.0, 180.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("中值绝对偏差倍率"));

    let err = TapTempoSpecConfig::new(120, 2500, 8, 30.0, 300.0, 3.0, 12.0, 20.0, 180.0)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("常规速度偏好区间"));
}

#[test]
fn debounce_and_monotonic_timestamp_handling() {
    let mut estimator = TapTempoEstimator::with_default_config();
    let first = estimator.record_tap(1000);
    assert!(first.is_ok());
    if let Ok(est) = first {
        assert_eq!(est.disposition, TapEventDisposition::InitialAnchor);
        assert_eq!(est.active_tap_count, 1);
    }

    let debounced = estimator.record_tap(1080);
    assert!(debounced.is_ok());
    if let Ok(est) = debounced {
        assert_eq!(est.disposition, TapEventDisposition::Debounced);
        assert_eq!(est.active_tap_count, 1);
        assert_eq!(est.disposition_counts.get("防抖忽略").copied(), Some(1));
    }

    let backward = estimator.record_tap(950);
    assert!(backward.is_err());
    if let Err(err) = backward {
        assert!(err.to_string().contains("非单调递增"));
    }
}

#[test]
fn timeout_resets_session_epoch_and_window() {
    let mut estimator = TapTempoEstimator::with_default_config();
    assert!(estimator.record_tap(1000).is_ok());
    assert!(estimator.record_tap(1500).is_ok());
    assert_eq!(estimator.session_epoch(), 1);
    assert_eq!(estimator.active_tap_count(), 2);

    let after_timeout = estimator.record_tap(5000);
    assert!(after_timeout.is_ok());
    if let Ok(est) = after_timeout {
        assert_eq!(est.disposition, TapEventDisposition::WindowReset);
        assert_eq!(est.session_epoch, 2);
        assert_eq!(est.active_tap_count, 1);
        assert!(est.bpm.is_none());
    }
}

#[test]
fn steady_120_bpm_estimates_and_predicts_next_beat() {
    let mut estimator = TapTempoEstimator::with_default_config();
    let timestamps = [1000_u64, 1500, 2000, 2500, 3000, 3500];
    let mut last_estimate = None;
    for ts in timestamps {
        let res = estimator.record_tap(ts);
        assert!(res.is_ok());
        last_estimate = res.ok();
    }

    assert!(last_estimate.is_some());
    if let Some(est) = last_estimate {
        assert_eq!(est.disposition, TapEventDisposition::Accepted);
        assert_eq!(est.active_tap_count, 6);
        let bpm = est.bpm.unwrap_or(0.0);
        assert!((bpm - 120.0).abs() < 0.01);
        let pred = est.prediction;
        assert!(pred.is_some());
        if let Some(p) = pred {
            assert!((p.slope_ms_per_beat - 500.0).abs() < 0.01);
            assert!((p.next_beat_ms - 4000.0).abs() < 0.01);
            assert!(p.phase_residual_rms_ms < 0.01);
            assert!((p.confidence_ratio - 1.0).abs() < 0.01);
        }
        if let Some(hint) = est.fold_hint {
            assert_eq!(hint.direction, TempoFoldDirection::KeepOriginal);
            assert_eq!(hint.factor_label, "1x");
        }
    }
}

#[test]
fn mad_outlier_filter_rejects_sudden_spike_and_preserves_tempo() {
    let mut estimator = TapTempoEstimator::with_default_config();
    let timestamps = [1000_u64, 1500, 2000, 2500, 3000, 4200];
    let mut spike_est = None;
    for ts in timestamps {
        let res = estimator.record_tap(ts);
        assert!(res.is_ok());
        spike_est = res.ok();
    }

    assert!(spike_est.is_some());
    if let Some(est) = spike_est {
        assert_eq!(est.disposition, TapEventDisposition::OutlierRejected);
        assert_eq!(est.rejected_sequences.len(), 1);
        let bpm = est.bpm.unwrap_or(0.0);
        assert!((bpm - 120.0).abs() < 0.5);
        if let Some(stats) = est.outlier_stats {
            assert_eq!(stats.rejected_interval_count, 1);
            assert_eq!(stats.kept_interval_count, 4);
            assert!((stats.median_interval_ms - 500.0).abs() < 0.01);
        }
    }

    let samples = estimator.recent_samples();
    assert_eq!(samples.len(), 6);
    assert_eq!(samples[5].disposition, TapEventDisposition::OutlierRejected);
}

#[test]
fn fold_hints_suggest_double_and_half_time() {
    let slow = suggest_tempo_fold(55.0, 70.0, 180.0, 30.0, 300.0);
    assert_eq!(slow.direction, TempoFoldDirection::SuggestDoubleTime);
    assert!((slow.suggested_bpm - 110.0).abs() < 0.01);
    assert_eq!(slow.factor_label, "2x");
    assert!(slow.message_zh.contains("倍速"));

    let fast = suggest_tempo_fold(240.0, 70.0, 180.0, 30.0, 300.0);
    assert_eq!(fast.direction, TempoFoldDirection::SuggestHalfTime);
    assert!((fast.suggested_bpm - 120.0).abs() < 0.01);
    assert_eq!(fast.factor_label, "0.5x");
    assert!(fast.message_zh.contains("半速"));

    let normal = suggest_tempo_fold(120.0, 70.0, 180.0, 30.0, 300.0);
    assert_eq!(normal.direction, TempoFoldDirection::KeepOriginal);
    assert_eq!(normal.factor_label, "1x");
}

#[test]
fn predict_phase_at_reports_phase_offset_and_next_beat() {
    let mut estimator = TapTempoEstimator::with_default_config();
    for ts in [1000_u64, 1500, 2000, 2500] {
        assert!(estimator.record_tap(ts).is_ok());
    }
    let query = estimator.predict_phase_at(2620);
    assert!(query.is_some());
    if let Some(p) = query {
        assert!((p.current_phase_offset_ms - 120.0).abs() < 0.5);
        assert_eq!(p.next_beat_index, 4);
        assert!((p.next_beat_ms - 3000.0).abs() < 0.5);
    }
}

#[test]
fn sliding_window_evicts_oldest_taps_and_tracks_capacity() {
    let cfg = TapTempoSpecConfig::new(120, 2500, 5, 30.0, 300.0, 3.0, 12.0, 70.0, 180.0);
    assert!(cfg.is_ok());
    let mut estimator = TapTempoEstimator::new(cfg.unwrap_or_default())
        .unwrap_or_else(|_| TapTempoEstimator::with_default_config());
    for i in 0..8_u64 {
        assert!(estimator.record_tap(1000 + i * 400).is_ok());
    }
    assert_eq!(estimator.active_tap_count(), 5);
    let est = estimator.evaluate(TapEventDisposition::Accepted);
    let bpm = est.bpm.unwrap_or(0.0);
    assert!((bpm - 150.0).abs() < 0.01);
}

#[test]
fn compute_median_and_mad_basic_cases() {
    assert_eq!(compute_median(&[]), None);
    assert_eq!(compute_median(&[500.0]), Some(500.0));
    assert_eq!(compute_median(&[400.0, 600.0]), Some(500.0));
    assert_eq!(compute_median(&[700.0, 400.0, 500.0]), Some(500.0));

    let vals = [490.0, 500.0, 500.0, 510.0, 900.0];
    let med = compute_median(&vals).unwrap_or(0.0);
    assert!((med - 500.0).abs() < 0.01);
    let mad = compute_mad(&vals, med).unwrap_or(0.0);
    assert!((mad - 10.0).abs() < 0.01);
}
