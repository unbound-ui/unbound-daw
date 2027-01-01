use super::*;

fn approx_eq(left: f64, right: f64, eps: f64) -> bool {
    (left - right).abs() <= eps
}

#[test]
fn config_validation_rejects_invalid_fields() {
    let mut cfg = TapDetectConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.window_size = 1;
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidWindowSize));

    cfg = TapDetectConfig::default();
    cfg.min_bpm = f64::NAN;
    assert_eq!(cfg.validate(), Err(TapTempoError::NonFiniteBpm));

    cfg = TapDetectConfig::default();
    cfg.max_bpm = cfg.min_bpm;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::BpmOutOfRange { .. })
    ));

    cfg = TapDetectConfig::default();
    cfg.reset_gap_ms = 0.0;
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidResetGap));

    cfg = TapDetectConfig::default();
    cfg.outlier_factor = -1.0;
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidOutlierThreshold));

    cfg = TapDetectConfig::default();
    cfg.smoothing = SmoothingMode::Exponential { alpha: 0.0 };
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidSmoothingAlpha));

    cfg = TapDetectConfig::default();
    cfg.smoothing = SmoothingMode::Exponential { alpha: 1.5 };
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidSmoothingAlpha));

    cfg = TapDetectConfig::default();
    cfg.octave_tolerance_ratio = 0.5;
    assert_eq!(cfg.validate(), Err(TapTempoError::InvalidOctaveTolerance));

    cfg = TapDetectConfig::default();
    cfg.reference_bpm = Some(999.0);
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::BpmOutOfRange { .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        TapTempoError::NonFiniteTimestamp,
        TapTempoError::NonMonotonicTimestamp,
        TapTempoError::NonFiniteBpm,
        TapTempoError::BpmOutOfRange {
            min: 30.0,
            max: 300.0,
        },
        TapTempoError::InvalidWindowSize,
        TapTempoError::InvalidOutlierThreshold,
        TapTempoError::InvalidResetGap,
        TapTempoError::InvalidSmoothingAlpha,
        TapTempoError::InvalidOctaveTolerance,
        TapTempoError::InsufficientTaps,
        TapTempoError::AllIntervalsRejected,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn steady_taps_detect_exact_bpm() -> Result<(), TapTempoError> {
    let mut detector = TapTempoDetector::new(TapDetectConfig::default())?;
    assert!(detector.record_tap(0.0)?.is_none());
    let analysis = detector.record_taps(&[500.0, 1000.0, 1500.0, 2000.0])?;
    let Some(result) = analysis else {
        return Err(TapTempoError::InsufficientTaps);
    };
    assert!(approx_eq(result.raw_bpm, 120.0, 1e-6));
    assert!(approx_eq(result.smoothed_bpm, 120.0, 1e-6));
    assert!(approx_eq(result.effective_bpm, 120.0, 1e-6));
    assert_eq!(result.accepted_intervals, 4);
    assert_eq!(result.rejected_intervals, 0);
    assert_eq!(result.octave_relation, OctaveRelation::Normal);
    assert!(!result.session_reset);
    assert!(approx_eq(result.confidence, 1.0, 1e-6));
    Ok(())
}

#[test]
fn sliding_window_evicts_oldest_intervals() -> Result<(), TapTempoError> {
    let cfg = TapDetectConfig {
        window_size: 3,
        smoothing: SmoothingMode::SimpleMean,
        ..TapDetectConfig::default()
    };
    let mut detector = TapTempoDetector::new(cfg)?;
    let _ = detector.record_taps(&[0.0, 1000.0, 1500.0, 2000.0, 2500.0])?;
    assert_eq!(detector.interval_count(), 3);
    let Some(last) = detector.last_analysis() else {
        return Err(TapTempoError::InsufficientTaps);
    };
    assert!(approx_eq(last.smoothed_bpm, 120.0, 1e-6));
    Ok(())
}

#[test]
fn gap_triggers_session_reset() -> Result<(), TapTempoError> {
    let cfg = TapDetectConfig {
        reset_gap_ms: 1200.0,
        ..TapDetectConfig::default()
    };
    let mut detector = TapTempoDetector::new(cfg)?;
    let _ = detector.record_taps(&[0.0, 500.0, 1000.0])?;
    assert_eq!(detector.interval_count(), 2);
    let after_gap = detector.record_tap(5000.0)?;
    assert!(after_gap.is_none());
    assert_eq!(detector.tap_count(), 1);
    assert_eq!(detector.interval_count(), 0);
    assert!(detector.last_analysis().is_none());
    Ok(())
}

#[test]
fn non_finite_and_non_monotonic_taps_fail() -> Result<(), TapTempoError> {
    let mut detector = TapTempoDetector::new(TapDetectConfig::default())?;
    assert_eq!(
        detector.record_tap(f64::INFINITY),
        Err(TapTempoError::NonFiniteTimestamp)
    );
    assert!(detector.record_tap(100.0)?.is_none());
    assert_eq!(
        detector.record_tap(100.0),
        Err(TapTempoError::NonMonotonicTimestamp)
    );
    assert_eq!(
        detector.record_tap(50.0),
        Err(TapTempoError::NonMonotonicTimestamp)
    );
    Ok(())
}

#[test]
fn median_mad_rejects_outlier_interval() -> Result<(), TapTempoError> {
    let cfg = TapDetectConfig {
        outlier_policy: OutlierPolicy::TrimMedianMad,
        smoothing: SmoothingMode::SimpleMean,
        ..TapDetectConfig::default()
    };
    let detector = TapTempoDetector::new(cfg)?;
    let result = detector.analyze_intervals(&[500.0, 502.0, 498.0, 1400.0, 501.0])?;
    assert_eq!(result.accepted_intervals, 4);
    assert_eq!(result.rejected_intervals, 1);
    assert!(approx_eq(result.smoothed_bpm, 119.94, 0.2));
    Ok(())
}

#[test]
fn iqr_fence_rejects_outlier_interval() -> Result<(), TapTempoError> {
    let cfg = TapDetectConfig {
        outlier_policy: OutlierPolicy::IqrFence,
        outlier_factor: 1.5,
        smoothing: SmoothingMode::SimpleMean,
        ..TapDetectConfig::default()
    };
    let detector = TapTempoDetector::new(cfg)?;
    let result = detector.analyze_intervals(&[500.0, 505.0, 495.0, 502.0, 1800.0])?;
    assert_eq!(result.accepted_intervals, 4);
    assert_eq!(result.rejected_intervals, 1);
    assert!(approx_eq(result.smoothed_bpm, 119.88, 0.5));
    Ok(())
}

#[test]
fn ignore_policy_keeps_all_intervals() -> Result<(), TapTempoError> {
    let cfg = TapDetectConfig {
        outlier_policy: OutlierPolicy::Ignore,
        smoothing: SmoothingMode::SimpleMean,
        ..TapDetectConfig::default()
    };
    let detector = TapTempoDetector::new(cfg)?;
    let result = detector.analyze_intervals(&[500.0, 500.0, 1000.0])?;
    assert_eq!(result.accepted_intervals, 3);
    assert_eq!(result.rejected_intervals, 0);
    assert!(approx_eq(result.mean_interval_ms, 2000.0 / 3.0, 1e-6));
    Ok(())
}

#[test]
fn smoothing_modes_follow_weighting_order() -> Result<(), TapTempoError> {
    let intervals = [600.0, 550.0, 500.0, 450.0];
    let simple = TapTempoDetector::new(TapDetectConfig {
        outlier_policy: OutlierPolicy::Ignore,
        smoothing: SmoothingMode::SimpleMean,
        ..TapDetectConfig::default()
    })?
    .analyze_intervals(&intervals)?;
    let weighted = TapTempoDetector::new(TapDetectConfig {
        outlier_policy: OutlierPolicy::Ignore,
        smoothing: SmoothingMode::WeightedMean,
        ..TapDetectConfig::default()
    })?
    .analyze_intervals(&intervals)?;
    let exponential = TapTempoDetector::new(TapDetectConfig {
        outlier_policy: OutlierPolicy::Ignore,
        smoothing: SmoothingMode::Exponential { alpha: 0.7 },
        ..TapDetectConfig::default()
    })?
    .analyze_intervals(&intervals)?;

    assert!(weighted.smoothed_bpm > simple.smoothed_bpm);
    assert!(exponential.smoothed_bpm > weighted.smoothed_bpm);
    Ok(())
}

#[test]
fn double_and_half_time_classification() -> Result<(), TapTempoError> {
    let double_cfg = TapDetectConfig {
        reference_bpm: Some(120.0),
        octave_tolerance_ratio: 0.08,
        ..TapDetectConfig::default()
    };
    let double_detector = TapTempoDetector::new(double_cfg)?;
    let double_res = double_detector.analyze_intervals(&[250.0, 250.0, 250.0])?;
    assert_eq!(double_res.octave_relation, OctaveRelation::DoubleTime);
    assert!(approx_eq(double_res.smoothed_bpm, 240.0, 1e-6));
    assert!(approx_eq(double_res.effective_bpm, 120.0, 1e-6));

    let half_cfg = TapDetectConfig {
        reference_bpm: Some(120.0),
        octave_tolerance_ratio: 0.08,
        ..TapDetectConfig::default()
    };
    let half_detector = TapTempoDetector::new(half_cfg)?;
    let half_res = half_detector.analyze_intervals(&[1000.0, 1000.0, 1000.0])?;
    assert_eq!(half_res.octave_relation, OctaveRelation::HalfTime);
    assert!(approx_eq(half_res.smoothed_bpm, 60.0, 1e-6));
    assert!(approx_eq(half_res.effective_bpm, 120.0, 1e-6));
    Ok(())
}

#[test]
fn jitter_reduces_confidence_and_reset_clears_state() -> Result<(), TapTempoError> {
    let detector = TapTempoDetector::new(TapDetectConfig {
        outlier_policy: OutlierPolicy::Ignore,
        ..TapDetectConfig::default()
    })?;
    let tight = detector.analyze_intervals(&[500.0, 500.0, 500.0, 500.0])?;
    let loose = detector.analyze_intervals(&[420.0, 580.0, 440.0, 560.0])?;
    assert!(tight.confidence > loose.confidence);

    let mut stateful = TapTempoDetector::new(TapDetectConfig::default())?;
    let _ = stateful.record_taps(&[0.0, 500.0, 1000.0])?;
    assert!(stateful.tap_count() > 0);
    stateful.reset();
    assert_eq!(stateful.tap_count(), 0);
    assert_eq!(stateful.interval_count(), 0);
    assert!(stateful.last_analysis().is_none());
    Ok(())
}

#[test]
fn analyze_rejects_empty_and_out_of_range_bpm() -> Result<(), TapTempoError> {
    let detector = TapTempoDetector::new(TapDetectConfig::default())?;
    assert_eq!(
        detector.analyze_intervals(&[]),
        Err(TapTempoError::InsufficientTaps)
    );
    assert!(matches!(
        detector.analyze_intervals(&[50.0, 50.0, 50.0]),
        Err(TapTempoError::BpmOutOfRange { .. })
    ));
    Ok(())
}
