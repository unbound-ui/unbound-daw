use super::*;

fn make_pts(pairs: &[(f64, f64)]) -> Vec<AutomationPoint> {
    pairs
        .iter()
        .map(|&(tick, value)| AutomationPoint { tick, value })
        .collect()
}

#[test]
fn collinear_points_reduce_to_endpoints() {
    let pts = make_pts(&[
        (0.0, 0.0),
        (10.0, 0.2),
        (20.0, 0.4),
        (30.0, 0.6),
        (40.0, 0.8),
    ]);
    let config = RdpThinningConfig::standard(0.01);
    let result = thin_automation_points(&pts, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.kept_indices, vec![0, 4]);
        assert_eq!(res.reasons.get(&0), Some(&KeepReason::EndpointStart));
        assert_eq!(res.reasons.get(&4), Some(&KeepReason::EndpointEnd));
        assert!(res.max_residual_error <= 1e-12);
        assert!((res.reduction_ratio - 0.6).abs() < 1e-12);
    }
}

#[test]
fn tolerance_controls_detail_preservation() {
    let pts = make_pts(&[
        (0.0, 0.0),
        (1.0, 0.02),
        (2.0, 0.25),
        (3.0, 0.03),
        (4.0, 0.0),
    ]);
    let tight = thin_automation_points(&pts, &RdpThinningConfig::standard(0.01));
    let loose = thin_automation_points(&pts, &RdpThinningConfig::standard(0.30));
    assert!(tight.is_ok());
    assert!(loose.is_ok());
    if let (Ok(tight_res), Ok(loose_res)) = (tight, loose) {
        assert!(tight_res.kept_indices.len() > loose_res.kept_indices.len());
        assert!(tight_res.max_residual_error <= 0.01);
        assert_eq!(loose_res.kept_indices, vec![0, 4]);
        assert!(loose_res.max_residual_error >= 0.24);
    }
}

#[test]
fn perpendicular_metric_scales_axes_properly() {
    let start = AutomationPoint {
        tick: 0.0,
        value: 0.0,
    };
    let end = AutomationPoint {
        tick: 100.0,
        value: 0.0,
    };
    let mid = AutomationPoint {
        tick: 50.0,
        value: 0.5,
    };
    let profile = ToleranceProfile::default_perpendicular(0.1, 100.0, 1.0);
    let err = segment_residual_error(mid, start, end, &profile);
    assert!((err - 0.5).abs() < 1e-12);
}

#[test]
fn slope_breaks_and_local_extrema_are_preserved() {
    let pts = make_pts(&[
        (0.0, 0.0),
        (1.0, 0.1),
        (2.0, 0.2),
        (3.0, 0.9),
        (4.0, 0.2),
        (5.0, 0.1),
        (6.0, 0.0),
    ]);
    let config = RdpThinningConfig {
        tolerance: ToleranceProfile::default_vertical(2.0),
        slope_break: SlopeBreakPolicy::strict(0.5, 0.1),
        anchors: AnchorPolicy::endpoints_only(),
        max_points: None,
    };
    let result = thin_automation_points(&pts, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!(res.slope_break_indices.contains(&2));
        assert!(res.slope_break_indices.contains(&3));
        assert!(res.slope_break_indices.contains(&4));
        assert!(res.extremum_indices.contains(&3));
        assert!(res.kept_indices.contains(&3));
        assert_eq!(res.reasons.get(&2), Some(&KeepReason::SlopeBreak));
        assert_eq!(res.reasons.get(&3), Some(&KeepReason::SlopeBreak));
        assert_eq!(res.reasons.get(&4), Some(&KeepReason::SlopeBreak));
    }
}

#[test]
fn explicit_anchors_are_locked_and_cannot_be_pruned() {
    let pts = make_pts(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (4.0, 0.0)]);
    let mut explicit = BTreeSet::new();
    explicit.insert(2);
    let config = RdpThinningConfig {
        tolerance: ToleranceProfile::default_vertical(1.0),
        slope_break: SlopeBreakPolicy::disabled(),
        anchors: AnchorPolicy {
            lock_endpoints: true,
            explicit_anchors: explicit,
        },
        max_points: Some(3),
    };
    let result = thin_automation_points(&pts, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.kept_indices, vec![0, 2, 4]);
        assert_eq!(res.reasons.get(&2), Some(&KeepReason::ExplicitAnchor));
    }

    let mut invalid_explicit = BTreeSet::new();
    invalid_explicit.insert(2);
    let too_small = RdpThinningConfig {
        tolerance: ToleranceProfile::default_vertical(1.0),
        slope_break: SlopeBreakPolicy::disabled(),
        anchors: AnchorPolicy {
            lock_endpoints: true,
            explicit_anchors: invalid_explicit,
        },
        max_points: Some(2),
    };
    let err = thin_automation_points(&pts, &too_small);
    assert_eq!(
        err,
        Err(RdpThinningError::MaxPointsBelowMinimum {
            max_points: 2,
            required_min: 3,
        })
    );
}

#[test]
fn max_points_prunes_lowest_error_non_mandatory_points() {
    let pts = make_pts(&[
        (0.0, 0.0),
        (1.0, 0.05),
        (2.0, 0.60),
        (3.0, 0.31),
        (4.0, 0.0),
    ]);
    let config = RdpThinningConfig {
        tolerance: ToleranceProfile::default_vertical(0.001),
        slope_break: SlopeBreakPolicy::disabled(),
        anchors: AnchorPolicy::endpoints_only(),
        max_points: Some(3),
    };
    let result = thin_automation_points(&pts, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.kept_indices, vec![0, 2, 4]);
    }
}

#[test]
fn adaptive_tolerance_scales_with_value_span() {
    let pts = make_pts(&[(0.0, 0.0), (1.0, 0.5), (2.0, 10.0), (3.0, 10.0)]);
    let config = RdpThinningConfig {
        tolerance: ToleranceProfile {
            metric: ErrorMetric::Vertical,
            base_epsilon: 0.1,
            time_scale: 1.0,
            value_scale: 1.0,
            adaptive_ratio: 0.2,
        },
        slope_break: SlopeBreakPolicy::disabled(),
        anchors: AnchorPolicy::endpoints_only(),
        max_points: None,
    };
    let result = thin_automation_points(&pts, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!((res.effective_epsilon - 2.0).abs() < 1e-12);
    }
}

#[test]
fn error_messages_are_chinese_and_validation_catches_bad_inputs() {
    let empty_err = thin_automation_points(&[], &RdpThinningConfig::standard(0.01));
    assert!(matches!(empty_err, Err(RdpThinningError::EmptyInput)));
    if let Err(err) = empty_err {
        assert_eq!(err.to_string(), "自动化录制点序列不能为空");
    }

    let unsorted = make_pts(&[(1.0, 0.0), (0.5, 0.2)]);
    let unsorted_err = thin_automation_points(&unsorted, &RdpThinningConfig::standard(0.01));
    assert!(matches!(
        unsorted_err,
        Err(RdpThinningError::UnsortedTime { index: 1, .. })
    ));

    let non_finite = make_pts(&[(0.0, f64::NAN), (1.0, 0.5)]);
    let nf_err = thin_automation_points(&non_finite, &RdpThinningConfig::standard(0.01));
    assert!(matches!(
        nf_err,
        Err(RdpThinningError::NonFinitePoint { index: 0 })
    ));

    let valid = make_pts(&[(0.0, 0.0), (1.0, 1.0)]);
    let mut bad_anchors = BTreeSet::new();
    bad_anchors.insert(5);
    let anchor_cfg = RdpThinningConfig {
        tolerance: ToleranceProfile::default_vertical(0.1),
        slope_break: SlopeBreakPolicy::disabled(),
        anchors: AnchorPolicy {
            lock_endpoints: true,
            explicit_anchors: bad_anchors,
        },
        max_points: None,
    };
    let anchor_err = thin_automation_points(&valid, &anchor_cfg);
    assert!(matches!(
        anchor_err,
        Err(RdpThinningError::InvalidAnchorIndex { index: 5, len: 2 })
    ));

    let bad_tol = RdpThinningConfig::standard(-0.1);
    assert!(matches!(
        thin_automation_points(&valid, &bad_tol),
        Err(RdpThinningError::InvalidTolerance { .. })
    ));
}

#[test]
fn reason_summary_and_fingerprint_are_deterministic() {
    let pts = make_pts(&[(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (3.0, 0.0)]);
    let config = RdpThinningConfig::standard(0.1);
    let r1 = thin_automation_points(&pts, &config);
    let r2 = thin_automation_points(&pts, &config);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(
            fingerprint_points(&a.kept_points),
            fingerprint_points(&b.kept_points)
        );
        let counts = summarize_reason_counts(&a.reasons);
        assert_eq!(counts.get(&KeepReason::EndpointStart), Some(&1));
        assert_eq!(counts.get(&KeepReason::EndpointEnd), Some(&1));
    }
}
