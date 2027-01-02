use super::*;

fn default_cfg() -> EvaluationConfig {
    EvaluationConfig::default_with_bounds(ValueBounds::unit())
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn linear_segment_endpoints_and_midpoint() {
    let cfg = default_cfg();
    let k0 = KeyframePoint::linear(0, 0.2).ok();
    let k1 = KeyframePoint::linear(100, 0.8).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };
    let seg = build_segment_spec(k0, k1, &cfg);
    assert!(seg.is_ok());
    if let Ok(seg) = seg {
        let start = evaluate_segment_raw(&seg, 0.0, &cfg);
        let mid = evaluate_segment_raw(&seg, 0.5, &cfg);
        let end = evaluate_segment_raw(&seg, 1.0, &cfg);
        assert!(start.is_ok() && mid.is_ok() && end.is_ok());
        if let (Ok(s), Ok(m), Ok(e)) = (start, mid, end) {
            assert!((s - 0.2).abs() < 1.0e-9);
            assert!((m - 0.5).abs() < 1.0e-9);
            assert!((e - 0.8).abs() < 1.0e-9);
        }
        assert!(seg.monotonicity.x_monotonic);
        assert!(seg.monotonicity.y_monotonic);
    }
}

#[test]
fn cubic_bezier_s_curve_evaluation() {
    let cfg = default_cfg();
    let h_out = BezierHandle::new(0.42, 0.0).ok();
    let h_in = BezierHandle::new(0.42, 0.0).ok();
    let (Some(h_out), Some(h_in)) = (h_out, h_in) else {
        assert!(false);
        return;
    };
    let k0 = KeyframePoint::bezier(0, 0.0, BezierHandle::default_in(), h_out).ok();
    let k1 = KeyframePoint::bezier(1000, 1.0, h_in, BezierHandle::default_out()).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };
    let seg = build_segment_spec(k0, k1, &cfg);
    assert!(seg.is_ok());
    if let Ok(seg) = seg {
        let q1 = evaluate_segment_raw(&seg, 0.25, &cfg);
        let mid = evaluate_segment_raw(&seg, 0.5, &cfg);
        let q3 = evaluate_segment_raw(&seg, 0.75, &cfg);
        if let (Ok(q1), Ok(mid), Ok(q3)) = (q1, mid, q3) {
            assert!(q1 < 0.25);
            assert!((mid - 0.5).abs() < 1.0e-6);
            assert!(q3 > 0.75);
        } else {
            assert!(false);
        }
        assert!(seg.monotonicity.x_monotonic);
        assert!(seg.monotonicity.y_monotonic);
    }
}

#[test]
fn x_monotonicity_clamps_invalid_handles_when_enabled() {
    let cfg = default_cfg();
    let h_out = BezierHandle::new(1.4, 0.0).ok();
    let h_in = BezierHandle::new(1.2, 0.0).ok();
    let (Some(h_out), Some(h_in)) = (h_out, h_in) else {
        assert!(false);
        return;
    };
    let k0 = KeyframePoint::bezier(0, 0.0, BezierHandle::default_in(), h_out).ok();
    let k1 = KeyframePoint::bezier(100, 1.0, h_in, BezierHandle::default_out()).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };
    let seg = build_segment_spec(k0, k1, &cfg);
    assert!(seg.is_ok());
    if let Ok(seg) = seg {
        assert!(seg.monotonicity.adjusted_handles);
        assert!(seg.monotonicity.x_monotonic);
        assert!(seg.controls.p1_x >= 0.0 && seg.controls.p1_x <= 1.0);
        assert!(seg.controls.p2_x >= 0.0 && seg.controls.p2_x <= 1.0);
    }
}

#[test]
fn x_monotonicity_rejects_invalid_handles_when_disabled() {
    let mut cfg = default_cfg();
    cfg.enforce_x_monotonicity = false;
    let h_out = BezierHandle::new(1.5, 0.0).ok();
    let (Some(h_out), Some(k1)) = (h_out, KeyframePoint::linear(100, 1.0).ok()) else {
        assert!(false);
        return;
    };
    let Some(k0) = KeyframePoint::bezier(0, 0.0, BezierHandle::default_in(), h_out).ok() else {
        assert!(false);
        return;
    };
    let res = build_segment_spec(k0, k1, &cfg);
    assert!(matches!(res, Err(BezierCurveError::InvalidHandleX(_))));
    if let Err(err) = res {
        assert!(contains_cjk(&err.to_string()));
    }
}

#[test]
fn y_monotonicity_constraint_clamps_reversal() {
    let mut cfg = default_cfg();
    cfg.enforce_y_monotonicity = true;
    let h_out = BezierHandle::new(0.3, -0.8).ok();
    let h_in = BezierHandle::new(0.3, 0.6).ok();
    let (Some(h_out), Some(h_in)) = (h_out, h_in) else {
        assert!(false);
        return;
    };
    let k0 = KeyframePoint::bezier(0, 0.2, BezierHandle::default_in(), h_out).ok();
    let k1 = KeyframePoint::bezier(100, 0.8, h_in, BezierHandle::default_out()).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };
    let seg = build_segment_spec(k0, k1, &cfg);
    assert!(seg.is_ok());
    if let Ok(seg) = seg {
        assert!(seg.monotonicity.adjusted_handles);
        assert!(seg.monotonicity.y_monotonic);
        assert!(seg.controls.p1_y >= 0.2 && seg.controls.p1_y <= 0.8);
        assert!(seg.controls.p2_y >= 0.2 && seg.controls.p2_y <= 0.8);
    }
}

#[test]
fn tension_curve_symmetry_and_validation() {
    let cfg = default_cfg();
    let k_zero = KeyframePoint::with_tension(0, 0.0, 0.0).ok();
    let k_pos = KeyframePoint::with_tension(0, 0.0, 0.8).ok();
    let k_neg = KeyframePoint::with_tension(0, 0.0, -0.8).ok();
    let k_end = KeyframePoint::linear(100, 1.0).ok();
    let (Some(k_zero), Some(k_pos), Some(k_neg), Some(k_end)) = (k_zero, k_pos, k_neg, k_end)
    else {
        assert!(false);
        return;
    };

    let s_zero = build_segment_spec(k_zero, k_end, &cfg);
    let s_pos = build_segment_spec(k_pos, k_end, &cfg);
    let s_neg = build_segment_spec(k_neg, k_end, &cfg);
    if let (Ok(sz), Ok(sp), Ok(sn)) = (s_zero, s_pos, s_neg) {
        let mz = evaluate_segment_raw(&sz, 0.5, &cfg).ok();
        let mp = evaluate_segment_raw(&sp, 0.5, &cfg).ok();
        let mn = evaluate_segment_raw(&sn, 0.5, &cfg).ok();
        if let (Some(mz), Some(mp), Some(mn)) = (mz, mp, mn) {
            assert!((mz - 0.5).abs() < 1.0e-9);
            assert!(mp > 0.5);
            assert!(mn < 0.5);
            assert!(((mp - 0.5) - (0.5 - mn)).abs() < 1.0e-6);
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }

    let bad = KeyframePoint::with_tension(0, 0.0, 1.5);
    assert!(matches!(bad, Err(BezierCurveError::InvalidTension(_))));
    if let Err(err) = bad {
        assert!(contains_cjk(&err.to_string()));
    }
}

#[test]
fn step_hold_holds_start_until_end() {
    let cfg = default_cfg();
    let k0 = KeyframePoint::step_hold(10, 0.25).ok();
    let k1 = KeyframePoint::linear(50, 0.9).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };
    let seg = build_segment_spec(k0, k1, &cfg);
    assert!(seg.is_ok());
    if let Ok(seg) = seg {
        let a = evaluate_segment_raw(&seg, 0.0, &cfg).ok();
        let b = evaluate_segment_raw(&seg, 0.99, &cfg).ok();
        let c = evaluate_segment_raw(&seg, 1.0, &cfg).ok();
        assert_eq!(a, Some(0.25));
        assert_eq!(b, Some(0.25));
        assert_eq!(c, Some(0.9));
    }
}

#[test]
fn overshoot_modes_behave_as_specified() {
    let h_out = BezierHandle::new(0.25, 1.2).ok();
    let h_in = BezierHandle::new(0.25, 0.8).ok();
    let (Some(h_out), Some(h_in)) = (h_out, h_in) else {
        assert!(false);
        return;
    };
    let k0 = KeyframePoint::bezier(0, 0.2, BezierHandle::default_in(), h_out).ok();
    let k1 = KeyframePoint::bezier(100, 0.8, h_in, BezierHandle::default_out()).ok();
    let (Some(k0), Some(k1)) = (k0, k1) else {
        assert!(false);
        return;
    };

    let mut cfg_clamp_env = default_cfg();
    cfg_clamp_env.overshoot_mode = OvershootMode::ClampToEnvelope;
    let mut curve_env = match AutomationCurveSpec::new(cfg_clamp_env) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(curve_env.insert_keyframe(k0).is_ok());
    assert!(curve_env.insert_keyframe(k1).is_ok());
    let eval_env = curve_env.sample_uniform(65);
    assert!(eval_env.is_ok());
    if let Ok(res) = eval_env {
        assert!(res.overshoot.detected);
        assert!(res.overshoot.clamped_count > 0);
        assert!(res.samples.iter().all(|s| s.value >= 0.0 && s.value <= 1.0));
    }

    let mut cfg_seg = default_cfg();
    cfg_seg.overshoot_mode = OvershootMode::ClampToSegmentBounds;
    let mut curve_seg = match AutomationCurveSpec::new(cfg_seg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(curve_seg.insert_keyframe(k0).is_ok());
    assert!(curve_seg.insert_keyframe(k1).is_ok());
    let eval_seg = curve_seg.sample_uniform(65);
    assert!(eval_seg.is_ok());
    if let Ok(res) = eval_seg {
        assert!(res.overshoot.detected);
        assert!(res.samples.iter().all(|s| s.value >= 0.2 && s.value <= 0.8));
    }

    let mut cfg_reject = default_cfg();
    cfg_reject.overshoot_mode = OvershootMode::RejectOvershoot;
    let mut curve_reject = match AutomationCurveSpec::new(cfg_reject) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(curve_reject.insert_keyframe(k0).is_ok());
    assert!(curve_reject.insert_keyframe(k1).is_ok());
    let eval_reject = curve_reject.sample_uniform(65);
    assert!(matches!(
        eval_reject,
        Err(BezierCurveError::OvershootViolation { .. })
    ));
    if let Err(err) = eval_reject {
        assert!(contains_cjk(&err.to_string()));
    }

    let mut cfg_unbounded = default_cfg();
    cfg_unbounded.overshoot_mode = OvershootMode::AllowUnbounded;
    let mut curve_unbounded = match AutomationCurveSpec::new(cfg_unbounded) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(curve_unbounded.insert_keyframe(k0).is_ok());
    assert!(curve_unbounded.insert_keyframe(k1).is_ok());
    let eval_unbounded = curve_unbounded.sample_uniform(65);
    assert!(eval_unbounded.is_ok());
    if let Ok(res) = eval_unbounded {
        assert!(!res.overshoot.detected);
        assert!(res.overshoot.raw_max > 1.0);
        assert_eq!(res.overshoot.clamped_count, 0);
    }
}

#[test]
fn compute_extrema_and_audit_overshoot() {
    let controls = CubicControlPoints {
        p0_x: 0.0,
        p0_y: 0.2,
        p1_x: 0.25,
        p1_y: 3.0,
        p2_x: 0.75,
        p2_y: -2.5,
        p3_x: 1.0,
        p3_y: 0.8,
    };
    let (min_y, max_y) = compute_segment_extrema(controls);
    assert!(min_y < 0.0);
    assert!(max_y > 1.0);

    let report = audit_segment_overshoot(
        controls,
        ValueBounds::unit(),
        OvershootMode::ClampToEnvelope,
        1.0e-6,
    );
    assert!(report.detected);
    assert_eq!(report.clamped_min, 0.0);
    assert_eq!(report.clamped_max, 1.0);
    assert_eq!(report.clamped_count, 2);
}

#[test]
fn solver_converges_on_extreme_handles() {
    let controls = CubicControlPoints {
        p0_x: 0.0,
        p0_y: 0.0,
        p1_x: 0.0,
        p1_y: 1.0,
        p2_x: 1.0,
        p2_y: 0.0,
        p3_x: 1.0,
        p3_y: 1.0,
    };
    for idx in 1..20 {
        let target_x = idx as f64 / 20.0;
        let t = solve_parameter_for_x(controls, target_x, 1.0e-9, 64);
        assert!(t.is_ok());
        if let Ok(t) = t {
            let solved_x = controls.eval_x(t);
            assert!((solved_x - target_x).abs() <= 1.0e-6);
        }
    }
}

#[test]
fn curve_spec_crud_and_boundary_queries() {
    let mut curve = match AutomationCurveSpec::new(default_cfg()) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        curve.evaluate_tick(0),
        Err(BezierCurveError::EmptyCurve)
    ));

    let k1 = KeyframePoint::linear(100, 0.2).ok();
    let k2 = KeyframePoint::linear(200, 0.8).ok();
    let (Some(k1), Some(k2)) = (k1, k2) else {
        assert!(false);
        return;
    };
    assert!(curve.insert_keyframe(k2).is_ok());
    assert!(curve.insert_keyframe(k1).is_ok());
    assert_eq!(curve.keyframe_count(), 2);
    assert!(matches!(
        curve.insert_keyframe(k1),
        Err(BezierCurveError::DuplicateKeyframe(100))
    ));

    let before = curve.evaluate_tick(50).ok().map(|s| s.value);
    let exact = curve.evaluate_tick(100).ok().map(|s| s.value);
    let mid = curve.evaluate_tick(150).ok().map(|s| s.value);
    let after = curve.evaluate_tick(300).ok().map(|s| s.value);
    assert_eq!(before, Some(0.2));
    assert_eq!(exact, Some(0.2));
    assert!(mid.is_some_and(|v| (v - 0.5).abs() < 1.0e-9));
    assert_eq!(after, Some(0.8));

    let updated = KeyframePoint::linear(200, 0.6).ok();
    if let Some(updated) = updated {
        assert!(curve.replace_keyframe(updated).is_ok());
        assert_eq!(curve.get_keyframe(200).map(|k| k.value), Some(0.6));
    }

    assert!(curve.remove_keyframe(100).is_ok());
    assert_eq!(curve.keyframe_count(), 1);
    assert!(matches!(
        curve.remove_keyframe(100),
        Err(BezierCurveError::KeyframeNotFound(100))
    ));
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let bad_bounds = ValueBounds::new(1.0, 0.0);
    assert!(matches!(
        bad_bounds,
        Err(BezierCurveError::InvalidBounds { .. })
    ));
    if let Err(err) = bad_bounds {
        assert!(contains_cjk(&err.to_string()));
    }

    let bad_nan = KeyframePoint::linear(0, f64::NAN);
    assert!(matches!(bad_nan, Err(BezierCurveError::NonFiniteValue(_))));
    if let Err(err) = bad_nan {
        assert!(contains_cjk(&err.to_string()));
    }

    let mut cfg = default_cfg();
    cfg.overshoot_tolerance = -0.1;
    let bad_cfg = AutomationCurveSpec::new(cfg);
    assert!(matches!(
        bad_cfg,
        Err(BezierCurveError::InvalidOvershootTolerance(_))
    ));
    if let Err(err) = bad_cfg {
        assert!(contains_cjk(&err.to_string()));
    }

    let mut cfg2 = default_cfg();
    cfg2.solver_tolerance = 0.0;
    let bad_solver = AutomationCurveSpec::new(cfg2);
    assert!(matches!(
        bad_solver,
        Err(BezierCurveError::InvalidSolverConfig(_))
    ));

    let curve = match AutomationCurveSpec::new(default_cfg()) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        curve.sample_uniform(1),
        Err(BezierCurveError::InvalidSampleCount(1))
    ));
    assert!(matches!(
        curve.sample_uniform(5000),
        Err(BezierCurveError::SampleLimitExceeded { .. })
    ));
}
