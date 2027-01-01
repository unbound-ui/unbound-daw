use super::*;

#[test]
fn tension_presets_produce_monotonic_segments() {
    let presets = [
        TensionSpec::linear(),
        TensionSpec::ease_in_out(0.8),
        TensionSpec::fast_attack(0.9),
        TensionSpec::slow_release(0.75),
    ];

    for spec in presets {
        let res = CubicBezierSegment::from_tension(
            0.0,
            0.0,
            2.0,
            1.0,
            spec,
            MonotonicClampMode::ClampToSegment,
        );
        assert!(res.is_ok());
        if let Ok((s, diags)) = res {
            assert!(s.is_monotonic_x());
            assert!((s.p0.x - 0.0).abs() < 1e-12);
            assert!((s.p3.x - 2.0).abs() < 1e-12);
            assert!(diags.is_empty());
        }
    }
}

#[test]
fn invalid_tension_and_time_span_are_rejected_in_chinese() {
    let bad_span = CubicBezierSegment::from_tension(
        1.0,
        0.0,
        1.0,
        1.0,
        TensionSpec::linear(),
        MonotonicClampMode::ClampToSegment,
    );
    assert_eq!(bad_span.err(), Some(BakeError::InvalidTimeSpan));
    assert!(BakeError::InvalidTimeSpan.message_zh().contains("时间跨度"));

    let bad_tension = TensionSpec {
        model: TensionModel::CustomClamped,
        out_tension: 1.5,
        in_tension: 0.3,
        out_bias: 0.0,
        in_bias: 0.0,
    };
    let res = CubicBezierSegment::from_tension(
        0.0,
        0.0,
        1.0,
        1.0,
        bad_tension,
        MonotonicClampMode::ClampToSegment,
    );
    assert_eq!(res.err(), Some(BakeError::TensionOutOfRange));
    assert!(
        BakeError::TensionOutOfRange
            .to_string()
            .contains("超出合法范围")
    );
}

#[test]
fn non_monotonic_handles_are_detected_and_clamped() {
    let looping = CubicBezierSegment {
        p0: ControlPoint2d::new(0.0, 0.0),
        p1: ControlPoint2d::new(2.0, 0.5),
        p2: ControlPoint2d::new(-1.0, 0.5),
        p3: ControlPoint2d::new(1.0, 1.0),
    };
    assert!(!looping.is_monotonic_x());

    let rejected = looping.clamp_monotonic_x(MonotonicClampMode::RejectNonMonotonic);
    assert_eq!(rejected.err(), Some(BakeError::NonMonotonicControlPoints));

    let clamped = looping.clamp_monotonic_x(MonotonicClampMode::ClampToSegment);
    assert!(clamped.is_ok());
    if let Ok((seg, diags)) = clamped {
        assert!(seg.is_monotonic_x());
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].kind,
            BakeDiagnosticKind::HandleClampedForMonotonicity
        );
        assert_eq!(diags[0].severity, DiagnosticSeverity::Warning);
    }

    let scaled = looping.clamp_monotonic_x(MonotonicClampMode::ScaleHandles);
    assert!(scaled.is_ok());
    if let Ok((seg, diags)) = scaled {
        assert!(seg.is_monotonic_x());
        assert_eq!(diags.len(), 1);
    }
}

#[test]
fn inverse_solver_matches_forward_eval_and_supports_fallback() {
    let seg = CubicBezierSegment {
        p0: ControlPoint2d::new(1.0, 0.0),
        p1: ControlPoint2d::new(1.0, 0.2),
        p2: ControlPoint2d::new(3.0, 0.8),
        p3: ControlPoint2d::new(3.0, 1.0),
    };

    let cfg = InverseSolverConfig::default();
    for i in 0..=20 {
        let u_expected = (i as f64) / 20.0;
        let x = seg.eval_x(u_expected);
        let solved = solve_u_for_x(&seg, x, &cfg);
        assert!(solved.is_ok());
        if let Ok(res) = solved {
            assert!(res.residual_x <= 1e-8);
            let y_got = seg.eval_y(res.u);
            let y_expected = seg.eval_y(u_expected);
            assert!((y_got - y_expected).abs() <= 1e-6);
        }
    }

    let bis_cfg = InverseSolverConfig {
        method: InverseSolverMethod::BisectionOnly,
        ..InverseSolverConfig::default()
    };
    let bis = solve_u_for_x(&seg, 2.0, &bis_cfg);
    assert!(bis.is_ok());
    if let Ok(res) = bis {
        assert!((seg.eval_x(res.u) - 2.0).abs() <= bis_cfg.tolerance_x);
    }
}

#[test]
fn adaptive_bake_respects_error_tolerance_and_digest_is_deterministic() {
    let (seg, _) = match CubicBezierSegment::from_tension(
        0.0,
        0.0,
        4.0,
        1.0,
        TensionSpec::ease_in_out(0.95),
        MonotonicClampMode::ClampToSegment,
    ) {
        Ok(pair) => pair,
        Err(_) => {
            assert!(false, "preset segment must succeed");
            return;
        }
    };

    let cfg = BakeConfig {
        max_value_error: 0.005,
        max_subdivision_depth: 10,
        max_samples: 512,
        strategy: SubdivisionStrategy::HybridError,
        clamp_values: true,
        value_min: 0.0,
        value_max: 1.0,
        dedup_time_epsilon: 1e-9,
        slope_warning_threshold: 50.0,
    };

    let baked_a = bake_cubic_segment(&seg, &cfg);
    let baked_b = bake_cubic_segment(&seg, &cfg);
    assert!(baked_a.is_ok());
    assert!(baked_b.is_ok());
    if let (Ok(a), Ok(b)) = (baked_a, baked_b) {
        assert_eq!(a.summary.digest, b.summary.digest);
        assert_eq!(a.samples.len(), b.samples.len());
        assert!(a.samples.len() >= 2);
        for w in a.samples.windows(2) {
            assert!(w[1].time > w[0].time);
        }
        let measured = measure_max_bake_error(&seg, &a, &InverseSolverConfig::default(), 65);
        assert!(measured.is_ok());
        if let Ok(err) = measured {
            assert!(err <= 0.006);
        }
    }
}

#[test]
fn multi_segment_bake_checks_continuity_and_clamps_overshoot() {
    let overshoot = CubicBezierSegment {
        p0: ControlPoint2d::new(0.0, 0.2),
        p1: ControlPoint2d::new(0.3, 1.8),
        p2: ControlPoint2d::new(0.7, -0.5),
        p3: ControlPoint2d::new(1.0, 0.8),
    };
    let tail = CubicBezierSegment {
        p0: ControlPoint2d::new(1.0, 0.8),
        p1: ControlPoint2d::new(1.4, 0.85),
        p2: ControlPoint2d::new(1.6, 0.95),
        p3: ControlPoint2d::new(2.0, 1.0),
    };

    let cfg = BakeConfig {
        max_value_error: 0.01,
        clamp_values: true,
        value_min: 0.0,
        value_max: 1.0,
        ..BakeConfig::default()
    };

    let baked = bake_multi_segments(&[overshoot, tail], &cfg);
    assert!(baked.is_ok());
    if let Ok(curve) = baked {
        for s in &curve.samples {
            assert!(s.value >= 0.0 && s.value <= 1.0);
        }
        let mid_val = evaluate_baked_linear(&curve, 1.0);
        assert!(mid_val.is_ok());
        if let Ok(v) = mid_val {
            assert!((v - 0.8).abs() <= 0.02);
        }
    }

    let gap_seg = CubicBezierSegment {
        p0: ControlPoint2d::new(1.5, 0.8),
        p1: ControlPoint2d::new(1.7, 0.9),
        p2: ControlPoint2d::new(1.8, 0.95),
        p3: ControlPoint2d::new(2.0, 1.0),
    };
    let dis = bake_multi_segments(&[overshoot, gap_seg], &cfg);
    assert_eq!(dis.err(), Some(BakeError::DiscontinuousSegments));
}

#[test]
fn enum_display_labels_are_all_simplified_chinese() {
    assert!(TensionModel::SymmetricalEase.to_string().contains("缓动"));
    assert!(
        MonotonicClampMode::ScaleHandles
            .to_string()
            .contains("缩放")
    );
    assert!(
        SubdivisionStrategy::HybridError
            .to_string()
            .contains("混合")
    );
    assert!(
        InverseSolverMethod::NewtonWithBisectionFallback
            .to_string()
            .contains("回退")
    );
    assert!(DiagnosticSeverity::Warning.to_string().contains("警告"));
    assert!(
        BakeDiagnosticKind::NearVerticalSlope
            .to_string()
            .contains("斜率")
    );
}
