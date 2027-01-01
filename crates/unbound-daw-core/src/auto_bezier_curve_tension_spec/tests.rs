use super::{
    ArcLengthTable, BezierCurveError, BoundaryClampMode, CubicBezierSegment, Point2D,
    SamplingConfig, TensionParams, ValueBounds, clamp_segment_values, compute_samples_digest,
    sample_uniform_arc_length,
};

#[test]
fn tension_params_validation_and_chinese_errors() {
    let ok = TensionParams::new(0.4, 0.5, 0.1, -0.2);
    assert!(ok.is_ok());

    let bad_out = TensionParams::new(1.5, 0.3, 0.0, 0.0);
    assert!(matches!(
        bad_out,
        Err(BezierCurveError::TensionOutOfRange {
            field: "out_tension",
            ..
        })
    ));
    if let Err(err) = bad_out {
        assert!(err.message_zh().contains("张力参数"));
        assert_eq!(err.to_string(), err.message_zh());
    }

    let bad_in = TensionParams::new(0.3, -0.1, 0.0, 0.0);
    assert!(matches!(
        bad_in,
        Err(BezierCurveError::TensionOutOfRange {
            field: "in_tension",
            ..
        })
    ));

    let bad_nan = TensionParams::new(f64::NAN, 0.3, 0.0, 0.0);
    assert!(matches!(
        bad_nan,
        Err(BezierCurveError::NonFiniteInput {
            field: "out_tension",
            ..
        })
    ));
    if let Err(err) = bad_nan {
        assert!(err.message_zh().contains("非有限数值"));
    }
}

#[test]
fn monotonic_foldback_detection_and_constraint() {
    let p0 = match Point2D::new(0.0, 0.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let p3 = match Point2D::new(1.0, 1.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let folded = CubicBezierSegment {
        p0,
        p1: Point2D { x: 1.25, y: 0.2 },
        p2: Point2D { x: -0.25, y: 0.8 },
        p3,
    };
    let check = folded.check_monotonic_x();
    assert!(matches!(
        check,
        Err(BezierCurveError::NonMonotonicCurve { .. })
    ));
    if let Err(err) = check {
        assert!(err.message_zh().contains("回折"));
    }

    let rejected = CubicBezierSegment::new(p0, folded.p1, folded.p2, p3);
    assert!(matches!(
        rejected,
        Err(BezierCurveError::ControlPointOutOfXBounds { field: "p1", .. })
    ));

    let fixed = match folded.constrain_monotonic_x() {
        Ok(seg) => seg,
        Err(err) => {
            assert!(false, "单调约束修复失败: {err}");
            return;
        }
    };
    assert!(fixed.check_monotonic_x().is_ok());
    assert!(fixed.p1.x >= p0.x && fixed.p1.x <= p3.x);
    assert!(fixed.p2.x >= p0.x && fixed.p2.x <= p3.x);
}

#[test]
fn cubic_eval_derivative_and_inverse_x_lookup() {
    let bounds = ValueBounds::default();
    let start = match Point2D::new(0.0, 0.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let end = match Point2D::new(2.0, 1.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let seg = match CubicBezierSegment::from_tension(
        start,
        end,
        TensionParams::ease_in_out(),
        bounds,
        BoundaryClampMode::ClampToBounds,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "构造曲线失败: {err}");
            return;
        }
    };

    let s0 = seg.eval(0.0);
    let s1 = seg.eval(1.0);
    assert!((s0.x - 0.0).abs() < 1e-12 && (s0.y - 0.0).abs() < 1e-12);
    assert!((s1.x - 2.0).abs() < 1e-12 && (s1.y - 1.0).abs() < 1e-12);

    let mid_y = match seg.eval_y_at_x(1.0, bounds) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "反求 y 失败: {err}");
            return;
        }
    };
    assert!((mid_y - 0.5).abs() < 1e-6);

    let d1 = seg.derivative(0.5);
    assert!(d1.x > 0.0 && d1.y > 0.0);
    let d2 = seg.second_derivative(0.5);
    assert!(d2.x.abs() < 1e-9 && d2.y.abs() < 1e-9);
    assert!(seg.curvature(0.5).abs() < 1e-9);

    let oob = seg.eval_y_at_x(2.5, bounds);
    assert!(matches!(
        oob,
        Err(BezierCurveError::TargetXOutOfRange { .. })
    ));
}

#[test]
fn uniform_arc_length_sampling_and_digest_determinism() {
    let bounds = ValueBounds::default();
    let start = match Point2D::new(0.0, 0.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let end = match Point2D::new(1.0, 1.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let tension = match TensionParams::new(0.15, 0.85, 0.0, 0.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "张力参数错误: {err}");
            return;
        }
    };
    let seg = match CubicBezierSegment::from_tension(
        start,
        end,
        tension,
        bounds,
        BoundaryClampMode::ClampToBounds,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "构造曲线失败: {err}");
            return;
        }
    };

    let cfg = match SamplingConfig::new(21, 128, bounds, BoundaryClampMode::ClampToBounds) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "采样配置错误: {err}");
            return;
        }
    };

    let r1 = match sample_uniform_arc_length(&seg, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "采样失败: {err}");
            return;
        }
    };
    let r2 = match sample_uniform_arc_length(&seg, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "二次采样失败: {err}");
            return;
        }
    };

    assert_eq!(r1.samples.len(), 21);
    assert!(r1.is_monotonic_x);
    assert!(r1.total_length > 1.4);
    assert!(r1.max_spacing_error < 0.02);
    assert_eq!(r1.digest, r2.digest);
    assert_eq!(r1.digest, compute_samples_digest(&r1.samples));
    for w in r1.samples.windows(2) {
        assert!(w[1].point.x >= w[0].point.x);
        assert!(w[1].arc_length > w[0].arc_length);
        assert!(bounds.contains(w[0].point.y));
    }
}

#[test]
fn boundary_clamping_and_reject_mode() {
    let bounds = match ValueBounds::new(0.0, 1.0) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "边界构造失败: {err}");
            return;
        }
    };
    let start = Point2D { x: 0.0, y: 0.5 };
    let end = Point2D { x: 1.0, y: 0.5 };
    let steep = match TensionParams::new(0.5, 0.5, 5.0, -5.0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "张力构造失败: {err}");
            return;
        }
    };

    let clamped = match CubicBezierSegment::from_tension(
        start,
        end,
        steep,
        bounds,
        BoundaryClampMode::ClampToBounds,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "钳位模式失败: {err}");
            return;
        }
    };
    assert_eq!(clamped.p1.y, 1.0);
    assert_eq!(clamped.p2.y, 1.0);

    let rejected = CubicBezierSegment::from_tension(
        start,
        end,
        steep,
        bounds,
        BoundaryClampMode::RejectOutOfBounds,
    );
    assert!(matches!(
        rejected,
        Err(BezierCurveError::ControlPointOutOfYBounds { field: "p1", .. })
    ));

    let raw_seg = CubicBezierSegment {
        p0: Point2D { x: 0.0, y: -0.2 },
        p1: Point2D { x: 0.3, y: 1.5 },
        p2: Point2D { x: 0.7, y: -0.5 },
        p3: Point2D { x: 1.0, y: 1.2 },
    };
    let clamped_seg = match clamp_segment_values(&raw_seg, bounds) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "段钳位失败: {err}");
            return;
        }
    };
    assert_eq!(clamped_seg.p0.y, 0.0);
    assert_eq!(clamped_seg.p1.y, 1.0);
    assert_eq!(clamped_seg.p2.y, 0.0);
    assert_eq!(clamped_seg.p3.y, 1.0);

    let cfg = SamplingConfig {
        bounds,
        clamp_mode: BoundaryClampMode::RejectOutOfBounds,
        ..SamplingConfig::default()
    };
    assert!(matches!(
        sample_uniform_arc_length(&raw_seg, cfg),
        Err(BezierCurveError::ControlPointOutOfYBounds { .. })
    ));
}

#[test]
fn arc_length_table_edges_and_invalid_inputs() {
    let seg = match CubicBezierSegment::from_tension(
        Point2D { x: 0.0, y: 0.0 },
        Point2D { x: 1.0, y: 0.0 },
        TensionParams::linear(),
        ValueBounds::default(),
        BoundaryClampMode::ClampToBounds,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "构造直线失败: {err}");
            return;
        }
    };
    assert!(matches!(
        ArcLengthTable::build(&seg, 4),
        Err(BezierCurveError::InvalidLutSteps { .. })
    ));
    let table = match ArcLengthTable::build(&seg, 32) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构建弧长表失败: {err}");
            return;
        }
    };
    assert_eq!(table.entries().len(), 33);
    assert!((table.total_length() - 1.0).abs() < 1e-6);
    assert_eq!(table.t_at_length(-1.0), 0.0);
    assert_eq!(table.t_at_length(9.0), 1.0);
    let mid = table.point_at_length(&seg, 0.5, ValueBounds::default());
    assert!((mid.x - 0.5).abs() < 1e-6);

    assert!(matches!(
        ValueBounds::new(1.0, 1.0),
        Err(BezierCurveError::InvalidValueBounds { .. })
    ));
    assert!(matches!(
        SamplingConfig::new(
            1,
            32,
            ValueBounds::default(),
            BoundaryClampMode::ClampToBounds
        ),
        Err(BezierCurveError::InvalidSampleCount { .. })
    ));
    assert!(matches!(
        CubicBezierSegment::new(
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 1.0, y: 0.0 },
            Point2D { x: 0.5, y: 0.0 },
        ),
        Err(BezierCurveError::InvalidXSpan { .. })
    ));
}
