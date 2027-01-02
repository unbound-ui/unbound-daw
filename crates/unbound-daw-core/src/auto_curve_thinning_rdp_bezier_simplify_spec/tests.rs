use super::{
    CubicBezierSegment, CurvePoint, CurveSimplifyError, DistanceMetric, SimplifyConfig,
    TangentContinuity, deduplicate_and_validate_points, detect_locked_anchors, fit_cubic_beziers,
    format_audit_summary_zh, rdp_thin_points, simplify_automation_curve,
};

fn assert_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "预期成功但返回错误：{}", e);
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.rdp_epsilon = -0.1;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(CurveSimplifyError::InvalidConfig { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("抽稀容差"));
    }

    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.value_min = 1.0;
    cfg.value_max = 0.5;
    let err = cfg.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("上下界"));
    }

    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.max_split_depth = 0;
    assert!(cfg.validate().is_err());

    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.max_output_segments = Some(0);
    assert!(cfg.validate().is_err());
}

#[test]
fn point_validation_rejects_non_finite_and_backtracking_timestamps() {
    let cfg = SimplifyConfig::balanced_recording();
    let empty: Vec<CurvePoint> = Vec::new();
    let err_empty = deduplicate_and_validate_points(&empty, &cfg).err();
    assert!(matches!(
        err_empty,
        Some(CurveSimplifyError::EmptyPointCloud)
    ));
    if let Some(e) = err_empty {
        assert!(e.to_string().contains("点云为空"));
    }

    let bad_nan = vec![CurvePoint::new(0.0, 0.5), CurvePoint::new(100.0, f64::NAN)];
    let err_nan = deduplicate_and_validate_points(&bad_nan, &cfg).err();
    assert!(matches!(
        err_nan,
        Some(CurveSimplifyError::NonFinitePoint { index: 1 })
    ));

    let bad_order = vec![
        CurvePoint::new(0.0, 0.2),
        CurvePoint::new(240.0, 0.6),
        CurvePoint::new(120.0, 0.8),
    ];
    let err_order = deduplicate_and_validate_points(&bad_order, &cfg).err();
    assert!(matches!(
        err_order,
        Some(CurveSimplifyError::NonMonotonicTime { index: 2, .. })
    ));
    if let Some(e) = err_order {
        assert!(e.to_string().contains("非单调递增"));
    }
}

#[test]
fn deduplication_collapses_duplicate_ticks_deterministically() {
    let cfg = SimplifyConfig::balanced_recording();
    let raw = vec![
        CurvePoint::new(0.0, 0.2),
        CurvePoint::new(0.0, 0.4),
        CurvePoint::new(120.0, 1.5),
        CurvePoint::new(240.0, 0.8),
        CurvePoint::new(240.0, 0.6),
    ];
    let dedup = assert_ok(deduplicate_and_validate_points(&raw, &cfg));
    assert_eq!(dedup.len(), 3);
    assert!((dedup[0].value - 0.3).abs() < 1e-9);
    assert!((dedup[1].value - 1.0).abs() < 1e-9);
    assert!((dedup[2].value - 0.7).abs() < 1e-9);
}

#[test]
fn rdp_collapses_collinear_points_to_endpoints() {
    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.preserve_extrema = false;
    cfg.rdp_epsilon = 0.005;
    let pts: Vec<CurvePoint> = (0..=16)
        .map(|i| {
            let t = i as f64 * 120.0;
            let v = (i as f64) / 16.0;
            CurvePoint::new(t, v)
        })
        .collect();
    let res = assert_ok(rdp_thin_points(&pts, &cfg));
    assert_eq!(res.kept_indices, vec![0, 16]);
    assert!(res.max_removed_error < 1e-9);
    assert!(res.compression_ratio > 8.0);
}

#[test]
fn rdp_preserves_triangle_peak_and_vertical_metric() {
    let mut cfg = SimplifyConfig::balanced_recording();
    cfg.metric_mode = DistanceMetric::VerticalValueOnly;
    cfg.rdp_epsilon = 0.01;
    let pts = vec![
        CurvePoint::new(0.0, 0.0),
        CurvePoint::new(240.0, 0.25),
        CurvePoint::new(480.0, 0.5),
        CurvePoint::new(720.0, 0.75),
        CurvePoint::new(960.0, 1.0),
        CurvePoint::new(1200.0, 0.5),
        CurvePoint::new(1440.0, 0.0),
    ];
    let res = assert_ok(rdp_thin_points(&pts, &cfg));
    assert_eq!(res.kept_indices, vec![0, 4, 6]);
    assert!(res.max_removed_error < 1e-9);
}

#[test]
fn rdp_preserves_locked_extrema_and_sharp_corners() {
    let mut cfg = SimplifyConfig::stepped_preserve_corners();
    cfg.rdp_epsilon = 0.08;
    let pts = vec![
        CurvePoint::new(0.0, 0.1),
        CurvePoint::new(120.0, 0.1),
        CurvePoint::new(140.0, 0.9),
        CurvePoint::new(360.0, 0.9),
        CurvePoint::new(480.0, 0.2),
        CurvePoint::new(720.0, 0.8),
    ];
    let anchors = detect_locked_anchors(&pts, &cfg);
    assert!(anchors.contains(&0));
    assert!(anchors.contains(&2));
    assert!(anchors.contains(&4));
    assert!(anchors.contains(&5));

    let res = assert_ok(rdp_thin_points(&pts, &cfg));
    assert!(res.kept_indices.contains(&2));
    assert!(res.kept_indices.contains(&4));
}

#[test]
fn bezier_fits_linear_ramp_with_zero_error() {
    let cfg = SimplifyConfig::balanced_recording();
    let pts: Vec<CurvePoint> = (0..=12)
        .map(|i| CurvePoint::new(i as f64 * 100.0, (i as f64) / 12.0))
        .collect();
    let segs = assert_ok(fit_cubic_beziers(&pts, &cfg));
    assert_eq!(segs.len(), 1);
    assert!(segs[0].is_time_monotonic());
    let mid_val = assert_ok(segs[0].sample_value_at_tick(600.0));
    assert!((mid_val - 0.5).abs() < 1e-3);
}

#[test]
fn bezier_fits_sine_wave_within_error_tolerance_and_monotonic() {
    let cfg = SimplifyConfig::high_precision_vocal();
    let count = 65usize;
    let pts: Vec<CurvePoint> = (0..count)
        .map(|i| {
            let phase = (i as f64) / ((count - 1) as f64) * std::f64::consts::TAU;
            let tick = i as f64 * 60.0;
            let value = 0.5 + 0.4 * phase.sin();
            CurvePoint::new(tick, value)
        })
        .collect();
    let out = assert_ok(simplify_automation_curve(&pts, &cfg));
    assert!(out.segments.len() >= 2);
    assert!(out.segments.len() < count);
    assert_eq!(out.report.monotonic_segment_count, out.segments.len());
    assert!(out.report.max_bezier_error <= 0.04);
}

#[test]
fn bezier_respects_value_clamp_and_segment_evaluation() {
    let seg = CubicBezierSegment::linear(CurvePoint::new(0.0, 0.2), CurvePoint::new(100.0, 0.8));
    let out_of_range = seg.sample_value_at_tick(150.0).err();
    assert!(matches!(
        out_of_range,
        Some(CurveSimplifyError::TickOutOfSegmentRange { .. })
    ));
    if let Some(e) = out_of_range {
        assert!(e.to_string().contains("超出贝塞尔段范围"));
    }
    let q = seg.evaluate(0.25);
    assert!((q.time_tick - 25.0).abs() < 1e-9);
    assert!((q.value - 0.35).abs() < 1e-9);
}

#[test]
fn pipeline_handles_single_and_two_point_degenerate_inputs() {
    let cfg = SimplifyConfig::balanced_recording();
    let single = vec![CurvePoint::new(480.0, 0.75)];
    let out_single = assert_ok(simplify_automation_curve(&single, &cfg));
    assert_eq!(out_single.segments.len(), 1);
    assert_eq!(out_single.report.after_rdp_count, 1);

    let pair = vec![CurvePoint::new(0.0, 0.1), CurvePoint::new(960.0, 0.9)];
    let out_pair = assert_ok(simplify_automation_curve(&pair, &cfg));
    assert_eq!(out_pair.segments.len(), 1);
    assert_eq!(out_pair.report.after_rdp_count, 2);
    assert!(out_pair.segments[0].is_time_monotonic());
}

#[test]
fn pipeline_audit_fingerprint_is_deterministic_and_chinese_diagnostics() {
    let cfg = SimplifyConfig::balanced_recording();
    let pts: Vec<CurvePoint> = (0..=40)
        .map(|i| {
            let t = i as f64 * 96.0;
            let x = i as f64 / 40.0;
            let v = (0.15 + 0.7 * x * x).clamp(0.0, 1.0);
            CurvePoint::new(t, v)
        })
        .collect();
    let out_a = assert_ok(simplify_automation_curve(&pts, &cfg));
    let out_b = assert_ok(simplify_automation_curve(&pts, &cfg));
    assert_eq!(
        out_a.report.fingerprint_fnv1a64,
        out_b.report.fingerprint_fnv1a64
    );
    assert!(out_a.report.stage_counts.contains_key("原始采样点"));
    assert!(out_a.report.stage_counts.contains_key("贝塞尔段数"));
    let summary = format_audit_summary_zh(&out_a.report);
    assert!(summary.contains("曲线压缩审计摘要"));
    assert!(summary.contains("精简率"));
    assert!(summary.contains("指纹"));
}

#[test]
fn presets_and_budget_flag_work_across_recorded_gesture() {
    let mut cfg = SimplifyConfig::aggressive_pad_sweep();
    cfg.rdp_epsilon = 0.002;
    cfg.bezier_max_error = 0.002;
    cfg.max_output_segments = Some(1);
    cfg.tangent_mode = TangentContinuity::CornerBreak;
    let pts: Vec<CurvePoint> = (0..=30)
        .map(|i| {
            let t = i as f64 * 120.0;
            let p = (i as f64) * 0.6;
            let v = 0.5 + 0.45 * p.sin() * (p * 0.35).cos();
            CurvePoint::new(t, v)
        })
        .collect();
    let out = assert_ok(simplify_automation_curve(&pts, &cfg));
    assert!(out.segments.len() > 1);
    assert!(out.report.budget_exceeded);
    assert!(
        out.report
            .diagnostics
            .iter()
            .any(|d| d.contains("超出配置上限"))
    );
}
