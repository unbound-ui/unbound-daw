use super::{
    CurveEvalConfig, CurveEvalError, CurveInterpolationKind, CurveIssueCode, CurvePoint,
    CurveSegmentSpec, MonotonicityPolicy, bezier_1d, bezier_1d_derivative, build_segments,
    evaluate_curve_at_tick, evaluate_scurve_progress, evaluate_segment_at_u,
    evaluate_tension_progress, export_sampled_lookup_table, is_cubic_bezier_x_monotonic,
    sample_curve_uniform, solve_bezier_t_for_x, validate_config, validate_curve,
};

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "预期值为 {}，实际值为 {}，偏差超过容限 {}",
        expected,
        actual,
        tol
    );
}

#[test]
fn linear_curve_validation_and_midpoint_eval() {
    let points = vec![
        CurvePoint::new(0, 0.0, CurveInterpolationKind::Linear),
        CurvePoint::new(960, 1.0, CurveInterpolationKind::Linear),
    ];
    let config = CurveEvalConfig::default();
    let report = validate_curve(&points, &config);
    assert!(report.is_ok());
    let report = match report {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };
    assert!(report.is_valid);
    assert_eq!(report.segment_count, 1);
    assert_eq!(report.total_duration_ticks, 960);
    assert_eq!(report.total_samples_checked, config.samples_per_segment);
    assert!(report.issues.is_empty());

    let mid = evaluate_curve_at_tick(&points, 480, &config);
    assert!(mid.is_ok());
    if let Ok(sample) = mid {
        assert_close(sample.raw_value, 0.5, 1e-6);
        assert_close(sample.clamped_value, 0.5, 1e-6);
        assert_close(sample.derivative_estimate, 1.0, 1e-3);
    }
}

#[test]
fn cubic_bezier_monotonic_solver_roundtrip() {
    assert!(is_cubic_bezier_x_monotonic(0.42, 0.58, 32));
    assert!(!is_cubic_bezier_x_monotonic(1.2, 0.5, 32));
    assert!(!is_cubic_bezier_x_monotonic(-0.1, 0.5, 32));

    let targets = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];
    for u in targets {
        let solved = solve_bezier_t_for_x(0.25, 0.75, u, 32);
        assert!(solved.is_ok());
        if let Ok(t) = solved {
            let x = bezier_1d(0.0, 0.25, 0.75, 1.0, t);
            let dx = bezier_1d_derivative(0.0, 0.25, 0.75, 1.0, t);
            assert_close(x, u, 1e-6);
            assert!(dx >= 0.0);
        }
    }
}

#[test]
fn cubic_bezier_overshoot_policy_toggle() {
    let points = vec![
        CurvePoint::new(
            0,
            0.2,
            CurveInterpolationKind::CubicBezier {
                x1: 0.2,
                y1: 1.5,
                x2: 0.8,
                y2: -0.4,
            },
        ),
        CurvePoint::new(1000, 0.8, CurveInterpolationKind::Linear),
    ];

    let allow_cfg = CurveEvalConfig {
        monotonicity_policy: MonotonicityPolicy::AllowControlOvershootY,
        ..CurveEvalConfig::default()
    };
    let allow_report = validate_curve(&points, &allow_cfg);
    assert!(allow_report.is_ok());
    if let Ok(report) = allow_report {
        assert!(report.is_valid);
    }

    let forbid_cfg = CurveEvalConfig {
        monotonicity_policy: MonotonicityPolicy::ForbidControlOvershootY,
        ..CurveEvalConfig::default()
    };
    let forbid_report = validate_curve(&points, &forbid_cfg);
    assert!(forbid_report.is_ok());
    if let Ok(report) = forbid_report {
        assert!(!report.is_valid);
        assert!(
            report
                .summary_by_code
                .contains_key(&CurveIssueCode::BezierControlYOutOfRange)
        );
        assert!(report.flagged_segments.contains(&0));
    }
}

#[test]
fn tension_and_scurve_endpoints_and_monotonicity() {
    let pos_mid = evaluate_tension_progress(0.5, 0.8);
    let neg_mid = evaluate_tension_progress(0.5, -0.8);
    let zero_mid = evaluate_tension_progress(0.5, 0.0);
    let s_mid = evaluate_scurve_progress(0.5);

    assert!(pos_mid.is_ok() && neg_mid.is_ok() && zero_mid.is_ok() && s_mid.is_ok());
    if let (Ok(p), Ok(n), Ok(z), Ok(s)) = (pos_mid, neg_mid, zero_mid, s_mid) {
        assert!(p < 0.5);
        assert!(n > 0.5);
        assert_close(z, 0.5, 1e-9);
        assert_close(s, 0.5, 1e-9);
    }

    let points = vec![
        CurvePoint::new(
            0,
            0.0,
            CurveInterpolationKind::TensionPower { tension: 0.6 },
        ),
        CurvePoint::new(480, 1.0, CurveInterpolationKind::SCurveSmooth),
        CurvePoint::new(960, 0.0, CurveInterpolationKind::StepHold),
        CurvePoint::new(1440, 0.5, CurveInterpolationKind::Linear),
    ];
    let config = CurveEvalConfig::default();
    let report = validate_curve(&points, &config);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert!(rep.is_valid);
        assert_eq!(rep.segment_count, 3);
        assert!(rep.segment_diagnostics[0].y_monotonic_with_endpoints);
        assert!(rep.segment_diagnostics[1].y_monotonic_with_endpoints);
    }
}

#[test]
fn step_hold_behavior_and_lookup_export() {
    let seg = CurveSegmentSpec {
        segment_index: 0,
        start_tick: 100,
        end_tick: 500,
        start_value: 0.25,
        end_value: 0.9,
        interpolation: CurveInterpolationKind::StepHold,
    };
    let config = CurveEvalConfig::default();
    let before_end = evaluate_segment_at_u(&seg, 0.85, &config);
    let at_end = evaluate_segment_at_u(&seg, 1.0, &config);
    assert!(before_end.is_ok() && at_end.is_ok());
    if let (Ok(b), Ok(e)) = (before_end, at_end) {
        assert_close(b.raw_value, 0.25, 1e-9);
        assert_close(e.raw_value, 0.9, 1e-9);
    }

    let points = vec![
        CurvePoint::new(0, 0.0, CurveInterpolationKind::Linear),
        CurvePoint::new(400, 1.0, CurveInterpolationKind::Linear),
    ];
    let table = export_sampled_lookup_table(&points, &config);
    assert!(table.is_ok());
    if let Ok(map) = table {
        assert_eq!(map.len(), config.samples_per_segment);
        assert!(map.contains_key(&0));
        assert!(map.contains_key(&400));
    }
}

#[test]
fn rejects_invalid_inputs_and_reports_issues() {
    let bad_cfg = CurveEvalConfig {
        samples_per_segment: 1,
        ..CurveEvalConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_cfg),
        Err(CurveEvalError::InvalidConfig(_))
    ));

    let empty: Vec<CurvePoint> = Vec::new();
    assert!(matches!(
        build_segments(&empty),
        Err(CurveEvalError::EmptyCurve(_))
    ));

    let single = vec![CurvePoint::new(0, 0.5, CurveInterpolationKind::Linear)];
    let config = CurveEvalConfig::default();
    let single_report = validate_curve(&single, &config);
    assert!(single_report.is_ok());
    if let Ok(rep) = single_report {
        assert!(!rep.is_valid);
        assert!(
            rep.summary_by_code
                .contains_key(&CurveIssueCode::InsufficientPoints)
        );
    }

    let non_increasing = vec![
        CurvePoint::new(100, 0.0, CurveInterpolationKind::Linear),
        CurvePoint::new(100, 1.0, CurveInterpolationKind::Linear),
    ];
    let ni_report = validate_curve(&non_increasing, &config);
    assert!(ni_report.is_ok());
    if let Ok(rep) = ni_report {
        assert!(!rep.is_valid);
        assert!(
            rep.summary_by_code
                .contains_key(&CurveIssueCode::TimeNotStrictlyIncreasing)
        );
    }

    let bad_tension = vec![
        CurvePoint::new(
            0,
            0.0,
            CurveInterpolationKind::TensionPower { tension: 2.5 },
        ),
        CurvePoint::new(500, 1.0, CurveInterpolationKind::Linear),
    ];
    let t_report = validate_curve(&bad_tension, &config);
    assert!(t_report.is_ok());
    if let Ok(rep) = t_report {
        assert!(!rep.is_valid);
        assert!(
            rep.summary_by_code
                .contains_key(&CurveIssueCode::TensionOutOfRange)
        );
    }

    let bad_x = vec![
        CurvePoint::new(
            0,
            0.0,
            CurveInterpolationKind::CubicBezier {
                x1: -0.2,
                y1: 0.3,
                x2: 1.4,
                y2: 0.8,
            },
        ),
        CurvePoint::new(500, 1.0, CurveInterpolationKind::Linear),
    ];
    let x_report = validate_curve(&bad_x, &config);
    assert!(x_report.is_ok());
    if let Ok(rep) = x_report {
        assert!(!rep.is_valid);
        assert!(
            rep.summary_by_code
                .contains_key(&CurveIssueCode::BezierControlXOutOfRange)
        );
    }

    let valid_pts = vec![
        CurvePoint::new(0, 0.0, CurveInterpolationKind::Linear),
        CurvePoint::new(100, 1.0, CurveInterpolationKind::Linear),
    ];
    assert!(matches!(
        evaluate_curve_at_tick(&valid_pts, 101, &config),
        Err(CurveEvalError::QueryOutOfRange(_))
    ));
    let uniform = sample_curve_uniform(&valid_pts, 5, &config);
    assert!(uniform.is_ok());
    if let Ok(samples) = uniform {
        assert_eq!(samples.len(), 5);
        assert_close(samples[0].clamped_value, 0.0, 1e-9);
        assert_close(samples[2].clamped_value, 0.5, 1e-9);
        assert_close(samples[4].clamped_value, 1.0, 1e-9);
    }
}
