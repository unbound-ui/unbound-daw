use std::collections::BTreeSet;
use std::f64::consts::PI;

use super::{
    AutomationPoint, CurveSegmentKind, DistanceMetric, FeatureProtectionPolicy,
    ProtectedFeatureKind, SelectionRange, ThinningAlgorithm, ThinningConfig, ThinningError,
    audit_bezier_error, audit_polyline_error, compare_thinning_algorithms,
    detect_protected_features, fit_piecewise_cubic_bezier, run_thinning_pipeline,
    thin_douglas_peucker, thin_visvalingam_whyatt, validate_automation_points,
};

fn must<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| err.to_string())
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn build_sine_curve(count: usize, cycles: f64, tick_step: u64) -> Vec<AutomationPoint> {
    let mut pts = Vec::with_capacity(count);
    let denom = (count.saturating_sub(1) as f64).max(1.0);
    for idx in 0..count {
        let u = (idx as f64) / denom;
        let val = 0.5 + 0.45 * (2.0 * PI * cycles * u).sin();
        pts.push(AutomationPoint::new((idx as u64) * tick_step, val));
    }
    pts
}

#[test]
fn test_validation_and_chinese_error_messages() -> Result<(), String> {
    let err_empty = validate_automation_points(&[]);
    assert_eq!(err_empty, Err(ThinningError::EmptyInput));
    if let Err(err) = err_empty {
        assert!(contains_cjk(&err.to_string()));
    }

    let bad_nan = vec![
        AutomationPoint::new(0, 0.2),
        AutomationPoint::new(10, f64::NAN),
    ];
    let res_nan = validate_automation_points(&bad_nan);
    assert_eq!(res_nan, Err(ThinningError::NonFiniteValue { index: 1 }));
    if let Err(err) = res_nan {
        assert!(contains_cjk(&err.to_string()));
    }

    let bad_time = vec![AutomationPoint::new(20, 0.2), AutomationPoint::new(10, 0.5)];
    let res_time = validate_automation_points(&bad_time);
    assert_eq!(
        res_time,
        Err(ThinningError::NonMonotonicTime {
            index: 1,
            prev_tick: 20,
            current_tick: 10,
        })
    );
    if let Err(err) = res_time {
        assert!(contains_cjk(&err.to_string()));
    }

    let triple_same_tick = vec![
        AutomationPoint::new(100, 0.1),
        AutomationPoint::new(100, 0.5),
        AutomationPoint::new(100, 0.9),
    ];
    let res_coincident = validate_automation_points(&triple_same_tick);
    assert_eq!(
        res_coincident,
        Err(ThinningError::ExcessiveCoincidentPoints {
            tick: 100,
            count: 3,
        })
    );
    if let Err(err) = res_coincident {
        assert!(contains_cjk(&err.to_string()));
    }

    let bad_sel = SelectionRange::new(500, 100);
    assert_eq!(
        bad_sel,
        Err(ThinningError::InvalidSelectionRange {
            start_tick: 500,
            end_tick: 100,
        })
    );

    let mut cfg = ThinningConfig::default();
    cfg.dp_tolerance = -0.1;
    assert!(matches!(
        cfg.validate(),
        Err(ThinningError::InvalidTolerance { .. })
    ));

    cfg = ThinningConfig::default();
    cfg.vw_area_threshold = f64::INFINITY;
    assert!(matches!(
        cfg.validate(),
        Err(ThinningError::InvalidAreaThreshold { .. })
    ));

    cfg = ThinningConfig::default();
    cfg.bezier_max_error = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(ThinningError::InvalidBezierErrorBound { .. })
    ));

    cfg = ThinningConfig::default();
    cfg.audit_subdivisions_per_segment = 0;
    assert!(matches!(
        cfg.validate(),
        Err(ThinningError::InvalidAuditSubdivisions { value: 0 })
    ));

    cfg = ThinningConfig::default();
    cfg.protection.extrema_prominence_threshold = -1.0;
    assert!(matches!(
        cfg.validate(),
        Err(ThinningError::InvalidFeatureThreshold { .. })
    ));

    Ok(())
}

#[test]
fn test_feature_protection_extrema_inflection_step_and_locked() -> Result<(), String> {
    let mut pts = Vec::new();
    for idx in 0..=40 {
        let u = (idx as f64) / 40.0;
        let val = 0.5 + 0.4 * (2.0 * PI * u).sin();
        let tick = (idx as u64) * 20;
        if idx == 5 {
            pts.push(AutomationPoint::locked(tick, val));
        } else {
            pts.push(AutomationPoint::new(tick, val));
        }
    }
    let last_tick = pts[pts.len() - 1].tick;
    pts.push(AutomationPoint::new(last_tick, 0.95));
    pts.push(AutomationPoint::new(last_tick + 100, 0.95));

    let policy = FeatureProtectionPolicy::default();
    let features = must(detect_protected_features(&pts, &policy))?;

    let mut observed = BTreeSet::new();
    for kinds in features.values() {
        for &kind in kinds {
            observed.insert(kind);
            assert!(contains_cjk(kind.label_zh()));
        }
    }

    assert!(observed.contains(&ProtectedFeatureKind::Endpoint));
    assert!(observed.contains(&ProtectedFeatureKind::UserLocked));
    assert!(observed.contains(&ProtectedFeatureKind::LocalMaximum));
    assert!(observed.contains(&ProtectedFeatureKind::LocalMinimum));
    assert!(observed.contains(&ProtectedFeatureKind::InflectionPoint));
    assert!(observed.contains(&ProtectedFeatureKind::StepDiscontinuity));

    assert!(
        features
            .get(&0)
            .is_some_and(|s| s.contains(&ProtectedFeatureKind::Endpoint))
    );
    assert!(
        features
            .get(&5)
            .is_some_and(|s| s.contains(&ProtectedFeatureKind::UserLocked))
    );
    Ok(())
}

#[test]
fn test_douglas_peucker_vertical_and_perpendicular_metrics() -> Result<(), String> {
    let pts = build_sine_curve(201, 2.0, 10);
    let policy = FeatureProtectionPolicy::default();
    let features = must(detect_protected_features(&pts, &policy))?;
    let protected: BTreeSet<usize> = features.keys().copied().collect();

    let tolerance = 0.01;
    let kept_vertical = must(thin_douglas_peucker(
        &pts,
        tolerance,
        DistanceMetric::VerticalValueDeviation,
        &protected,
    ))?;
    assert!(kept_vertical.len() < pts.len() / 2);
    for &p_idx in &protected {
        assert!(kept_vertical.contains(&p_idx));
    }

    let audit = audit_polyline_error(&pts, &kept_vertical, &features, tolerance);
    assert!(audit.l_inf_error <= tolerance + 1e-9);
    assert!(audit.within_tolerance);
    assert!(audit.protected_features_preserved);

    let kept_perp = must(thin_douglas_peucker(
        &pts,
        tolerance,
        DistanceMetric::NormalizedPerpendicularDistance,
        &protected,
    ))?;
    assert!(kept_perp.len() < pts.len() / 2);
    for &p_idx in &protected {
        assert!(kept_perp.contains(&p_idx));
    }

    Ok(())
}

#[test]
fn test_douglas_peucker_max_output_points_budget_and_overflow_rejection() -> Result<(), String> {
    let pts = build_sine_curve(161, 1.5, 15);
    let mut cfg = ThinningConfig::default();
    cfg.algorithm = ThinningAlgorithm::DouglasPeucker;
    cfg.dp_tolerance = 0.001;
    cfg.max_output_points = Some(24);
    cfg.protection = FeatureProtectionPolicy::minimal();

    let outcome = must(run_thinning_pipeline(&pts, &cfg))?;
    assert!(outcome.thinned_points.len() <= 24);
    assert!(outcome.stats.point_reduction_ratio > 0.8);

    cfg.max_output_points = Some(1);
    let rejected = run_thinning_pipeline(&pts, &cfg);
    assert!(matches!(
        rejected,
        Err(ThinningError::InvalidMaxOutputPoints {
            requested: 1,
            minimum_required: 2
        })
    ));

    Ok(())
}

#[test]
fn test_visvalingam_whyatt_area_threshold_and_target_count() -> Result<(), String> {
    let pts = build_sine_curve(181, 2.0, 12);
    let policy = FeatureProtectionPolicy::default();
    let features = must(detect_protected_features(&pts, &policy))?;
    let protected: BTreeSet<usize> = features.keys().copied().collect();

    let kept_by_area = must(thin_visvalingam_whyatt(&pts, 0.001, None, &protected))?;
    assert!(kept_by_area.len() < pts.len() / 2);
    for &p_idx in &protected {
        assert!(kept_by_area.contains(&p_idx));
    }

    let target = protected.len() + 12;
    let kept_by_target = must(thin_visvalingam_whyatt(&pts, 0.0, Some(target), &protected))?;
    assert_eq!(kept_by_target.len(), target);
    for &p_idx in &protected {
        assert!(kept_by_target.contains(&p_idx));
    }

    Ok(())
}

#[test]
fn test_hybrid_pipeline_and_presets() -> Result<(), String> {
    let pts = build_sine_curve(257, 3.0, 10);

    let gentle = must(run_thinning_pipeline(&pts, &ThinningConfig::gentle()))?;
    let balanced = must(run_thinning_pipeline(&pts, &ThinningConfig::balanced()))?;
    let aggressive = must(run_thinning_pipeline(&pts, &ThinningConfig::aggressive()))?;

    assert!(gentle.stats.thinned_point_count >= balanced.stats.thinned_point_count);
    assert!(balanced.stats.thinned_point_count >= aggressive.stats.thinned_point_count);
    assert!(aggressive.stats.point_reduction_ratio > 0.7);
    assert!(contains_cjk(&balanced.stats.summary_zh()));
    assert!(contains_cjk(&balanced.polyline_audit.summary_zh()));

    let mid_tick = 1280.0;
    let poly_val = balanced.evaluate_polyline_at_tick(mid_tick);
    let bez_val = balanced.evaluate_bezier_at_tick(mid_tick);
    assert!(poly_val.is_some());
    assert!(bez_val.is_some());

    Ok(())
}

#[test]
fn test_piecewise_cubic_bezier_exact_cubic_and_sine_fitting() -> Result<(), String> {
    let mut cubic_pts = Vec::new();
    for idx in 0..=64 {
        let u = (idx as f64) / 64.0;
        let val = 0.2 + 1.5 * u - 2.1 * u * u + 1.1 * u * u * u;
        cubic_pts.push(AutomationPoint::new((idx as u64) * 20, val));
    }

    let policy = FeatureProtectionPolicy::minimal();
    let cubic_segments = must(fit_piecewise_cubic_bezier(&cubic_pts, 1e-4, 6, &policy))?;
    assert_eq!(cubic_segments.len(), 1);
    assert!(cubic_segments[0].max_fit_error < 1e-9);
    if let CurveSegmentKind::CubicBezier { p0, p1, p2, p3 } = cubic_segments[0].kind {
        assert!(p0.tick <= p1.tick);
        assert!(p1.tick <= p2.tick);
        assert!(p2.tick <= p3.tick);
    } else {
        return Err("三次多项式曲线应拟合为三次贝塞尔段".to_string());
    }

    let sine_pts = build_sine_curve(201, 2.0, 10);
    let sine_segments = must(fit_piecewise_cubic_bezier(&sine_pts, 0.004, 6, &policy))?;
    assert!(sine_segments.len() >= 2);
    assert!(sine_segments.len() < 32);
    for seg in &sine_segments {
        assert!(seg.max_fit_error <= 0.004 + 1e-6);
        if let CurveSegmentKind::CubicBezier { p0, p1, p2, p3 } = seg.kind {
            assert!(p0.tick <= p1.tick + 1e-9);
            assert!(p1.tick <= p2.tick + 1e-9);
            assert!(p2.tick <= p3.tick + 1e-9);
        }
    }

    Ok(())
}

#[test]
fn test_bezier_fitting_respects_step_discontinuities() -> Result<(), String> {
    let mut pts = Vec::new();
    for idx in 0..=20 {
        let u = (idx as f64) / 20.0;
        pts.push(AutomationPoint::new((idx as u64) * 25, 0.1 + 0.2 * u * u));
    }
    pts.push(AutomationPoint::new(500, 0.9));
    for idx in 1..=20 {
        let u = (idx as f64) / 20.0;
        pts.push(AutomationPoint::new(500 + (idx as u64) * 25, 0.9 - 0.3 * u));
    }

    let policy = FeatureProtectionPolicy::default();
    let segments = must(fit_piecewise_cubic_bezier(&pts, 0.005, 6, &policy))?;

    let step_count = segments
        .iter()
        .filter(|s| matches!(s.kind, CurveSegmentKind::Step { .. }))
        .count();
    assert_eq!(step_count, 1);

    if let Some(step_seg) = segments
        .iter()
        .find(|s| matches!(s.kind, CurveSegmentKind::Step { .. }))
    {
        assert!((step_seg.evaluate_at_tick(499.0) - 0.3).abs() < 1e-9);
        assert!((step_seg.evaluate_at_tick(500.0) - 0.9).abs() < 1e-9);
    }

    Ok(())
}

#[test]
fn test_error_audit_report_l_inf_rmse_mae_and_segment_breakdown() -> Result<(), String> {
    let pts = build_sine_curve(161, 2.0, 10);
    let mut cfg = ThinningConfig::default();
    cfg.dp_tolerance = 0.008;
    cfg.bezier_max_error = 0.005;
    cfg.audit_subdivisions_per_segment = 12;

    let outcome = must(run_thinning_pipeline(&pts, &cfg))?;
    let poly_audit = &outcome.polyline_audit;
    assert!(poly_audit.l_inf_error >= poly_audit.rmse - 1e-12);
    assert!(poly_audit.rmse >= poly_audit.mae - 1e-12);
    assert!(poly_audit.mae >= 0.0);
    assert!(poly_audit.within_tolerance);
    assert!(poly_audit.protected_features_preserved);
    assert!(!poly_audit.per_segment_audits.is_empty());

    let bez_audit = match &outcome.bezier_audit {
        Some(a) => a,
        None => return Err("启用贝塞尔拟合时应生成贝塞尔误差审计报告".to_string()),
    };
    assert!(bez_audit.l_inf_error >= bez_audit.rmse - 1e-12);
    assert!(bez_audit.rmse >= bez_audit.mae - 1e-12);
    assert!(bez_audit.within_tolerance);
    assert!(bez_audit.protected_features_preserved);
    assert_eq!(
        bez_audit.per_segment_audits.len(),
        outcome.bezier_segments.len()
    );

    let direct_audit = audit_bezier_error(
        &pts,
        &outcome.bezier_segments,
        &outcome.protected_features,
        cfg.bezier_max_error,
        cfg.audit_subdivisions_per_segment,
    );
    assert!((direct_audit.l_inf_error - bez_audit.l_inf_error).abs() < 1e-12);

    Ok(())
}

#[test]
fn test_reversibility_snapshot_roundtrip_and_mismatch_detection() -> Result<(), String> {
    let mut pts = build_sine_curve(121, 1.5, 16);
    pts[17].locked = true;
    pts[73].locked = true;

    let cfg = ThinningConfig::balanced();
    let outcome = must(run_thinning_pipeline(&pts, &cfg))?;

    assert!(outcome.stats.removed_point_count > 0);
    let verified = must(
        outcome
            .snapshot
            .verify_reversibility(&pts, &outcome.thinned_points),
    )?;
    assert!(verified);

    let restored = must(outcome.restore_original())?;
    assert_eq!(restored, pts);

    let mut tampered = outcome.thinned_points.clone();
    tampered.pop();
    let mismatch = outcome.snapshot.restore_original(&tampered);
    assert!(matches!(
        mismatch,
        Err(ThinningError::ReversibilityMismatch { .. })
    ));

    Ok(())
}

#[test]
fn test_selection_range_isolates_thinning_outside_window() -> Result<(), String> {
    let pts = build_sine_curve(101, 2.0, 10);
    let sel = must(SelectionRange::new(300, 700))?;
    let mut cfg = ThinningConfig::default();
    cfg.dp_tolerance = 0.02;
    cfg.selection = Some(sel);
    cfg.protection = FeatureProtectionPolicy::minimal();

    let outcome = must(run_thinning_pipeline(&pts, &cfg))?;
    for (idx, pt) in pts.iter().enumerate() {
        if !sel.contains(pt.tick) {
            assert!(outcome.kept_indices.contains(&idx));
        }
    }
    assert!(outcome.stats.removed_point_count > 0);

    Ok(())
}

#[test]
fn test_compare_thinning_algorithms_and_compression_stats() -> Result<(), String> {
    let pts = build_sine_curve(241, 2.5, 10);
    let cfg = ThinningConfig::default();
    let report = must(compare_thinning_algorithms(&pts, &cfg))?;

    assert_eq!(report.rows.len(), 3);
    assert!(contains_cjk(&report.recommendation_reason_zh));
    assert!(contains_cjk(report.recommended_algorithm.label_zh()));

    for row in &report.rows {
        assert!(row.thinned_point_count < pts.len());
        assert!(row.point_reduction_ratio > 0.0);
        assert!(row.polyline_l_inf_error >= 0.0);
        assert!(row.bezier_segment_count > 0);
        assert!(row.bezier_l_inf_error.is_some());
    }

    Ok(())
}
