use super::{
    AutomationPoint, ThinningError, ThinningTolerance, compute_deviation_metrics,
    rdp_thin_automation_lane, validate_monotonic_points, validate_tolerance,
    verify_thinning_report,
};

fn default_tolerance() -> ThinningTolerance {
    ThinningTolerance {
        max_vertical_error: 0.05,
        max_perpendicular_error: 0.05,
        time_normalization_span: 100.0,
        max_slope_delta: 0.5,
    }
}

#[test]
fn rejects_empty_and_non_monotonic_inputs() {
    let empty: Vec<AutomationPoint> = Vec::new();
    let err = validate_monotonic_points(&empty);
    assert_eq!(err, Err(ThinningError::EmptyInput));

    let dup = vec![
        AutomationPoint {
            tick: 10.0,
            value: 0.2,
            locked: false,
        },
        AutomationPoint {
            tick: 10.0,
            value: 0.3,
            locked: false,
        },
    ];
    let dup_err = validate_monotonic_points(&dup);
    assert_eq!(
        dup_err,
        Err(ThinningError::NonMonotonicTimestamp {
            prev_index: 0,
            prev_tick: 10.0,
            index: 1,
            tick: 10.0,
        })
    );

    let neg = vec![AutomationPoint {
        tick: -1.0,
        value: 0.0,
        locked: false,
    }];
    assert!(matches!(
        validate_monotonic_points(&neg),
        Err(ThinningError::NegativeTimestamp { index: 0, .. })
    ));

    let nan_pt = vec![AutomationPoint {
        tick: 0.0,
        value: f64::NAN,
        locked: false,
    }];
    assert_eq!(
        validate_monotonic_points(&nan_pt),
        Err(ThinningError::NonFinitePoint { index: 0 })
    );
}

#[test]
fn rejects_invalid_tolerance_parameters() {
    let bad_span = ThinningTolerance {
        time_normalization_span: 0.0,
        ..default_tolerance()
    };
    assert!(matches!(
        validate_tolerance(&bad_span),
        Err(ThinningError::InvalidTolerance {
            field: "时间归一化跨度",
            ..
        })
    ));

    let bad_vert = ThinningTolerance {
        max_vertical_error: -0.01,
        ..default_tolerance()
    };
    assert!(matches!(
        validate_tolerance(&bad_vert),
        Err(ThinningError::InvalidTolerance {
            field: "垂直偏差容差",
            ..
        })
    ));
}

#[test]
fn thins_collinear_points_while_protecting_endpoints() {
    let points = vec![
        AutomationPoint {
            tick: 0.0,
            value: 0.0,
            locked: false,
        },
        AutomationPoint {
            tick: 25.0,
            value: 0.25,
            locked: false,
        },
        AutomationPoint {
            tick: 50.0,
            value: 0.5,
            locked: false,
        },
        AutomationPoint {
            tick: 75.0,
            value: 0.75,
            locked: false,
        },
        AutomationPoint {
            tick: 100.0,
            value: 1.0,
            locked: false,
        },
    ];
    let tol = default_tolerance();
    let report = rdp_thin_automation_lane(&points, &tol);
    assert!(report.is_ok());
    if let Ok(ok_report) = report {
        assert_eq!(ok_report.kept_indices, vec![0, 4]);
        assert_eq!(ok_report.removed_count, 3);
        assert!(ok_report.endpoint_protected);
        assert!(ok_report.max_vertical_error <= 1e-12);
        assert!(ok_report.max_perpendicular_error <= 1e-12);
    }
}

#[test]
fn protects_locked_nodes_even_on_flat_line() {
    let points = vec![
        AutomationPoint {
            tick: 0.0,
            value: 0.5,
            locked: false,
        },
        AutomationPoint {
            tick: 25.0,
            value: 0.5,
            locked: false,
        },
        AutomationPoint {
            tick: 50.0,
            value: 0.5,
            locked: true,
        },
        AutomationPoint {
            tick: 75.0,
            value: 0.5,
            locked: false,
        },
        AutomationPoint {
            tick: 100.0,
            value: 0.5,
            locked: false,
        },
    ];
    let tol = default_tolerance();
    let report = rdp_thin_automation_lane(&points, &tol);
    assert!(report.is_ok());
    if let Ok(ok_report) = report {
        assert_eq!(ok_report.kept_indices, vec![0, 2, 4]);
        assert_eq!(ok_report.locked_kept_count, 1);
    }
}

#[test]
fn preserves_sharp_peak_for_deviation_and_slope_fidelity() {
    let points = vec![
        AutomationPoint {
            tick: 0.0,
            value: 0.0,
            locked: false,
        },
        AutomationPoint {
            tick: 25.0,
            value: 0.01,
            locked: false,
        },
        AutomationPoint {
            tick: 50.0,
            value: 0.9,
            locked: false,
        },
        AutomationPoint {
            tick: 75.0,
            value: 0.01,
            locked: false,
        },
        AutomationPoint {
            tick: 100.0,
            value: 0.0,
            locked: false,
        },
    ];
    let tol = ThinningTolerance {
        max_vertical_error: 0.05,
        max_perpendicular_error: 0.05,
        time_normalization_span: 100.0,
        max_slope_delta: 0.25,
    };
    let report = rdp_thin_automation_lane(&points, &tol);
    assert!(report.is_ok());
    if let Ok(ok_report) = report {
        assert!(ok_report.kept_indices.contains(&0));
        assert!(ok_report.kept_indices.contains(&2));
        assert!(ok_report.kept_indices.contains(&4));
        assert!(ok_report.max_vertical_error <= tol.max_vertical_error);
        assert!(ok_report.max_perpendicular_error <= tol.max_perpendicular_error);
        assert!(ok_report.max_slope_delta <= tol.max_slope_delta);
    }
}

#[test]
fn verifies_deviation_metrics_scale_with_time_normalization() {
    let start = AutomationPoint {
        tick: 0.0,
        value: 0.0,
        locked: false,
    };
    let end = AutomationPoint {
        tick: 100.0,
        value: 1.0,
        locked: false,
    };
    let mid = AutomationPoint {
        tick: 50.0,
        value: 0.7,
        locked: false,
    };
    let wide = compute_deviation_metrics(mid, start, end, 1000.0);
    let tight = compute_deviation_metrics(mid, start, end, 10.0);
    assert!((wide.vertical_error - 0.2).abs() < 1e-12);
    assert!((tight.vertical_error - 0.2).abs() < 1e-12);
    assert!(tight.perpendicular_error > wide.perpendicular_error);
}

#[test]
fn verification_rejects_missing_endpoint_and_dropped_locked_node() {
    let points = vec![
        AutomationPoint {
            tick: 0.0,
            value: 0.0,
            locked: false,
        },
        AutomationPoint {
            tick: 50.0,
            value: 0.5,
            locked: true,
        },
        AutomationPoint {
            tick: 100.0,
            value: 1.0,
            locked: false,
        },
    ];
    let tol = default_tolerance();

    let missing_head = verify_thinning_report(&points, &[1, 2], &tol);
    assert_eq!(
        missing_head,
        Err(ThinningError::MissingEndpointProtection { endpoint: "首" })
    );

    let missing_tail = verify_thinning_report(&points, &[0, 1], &tol);
    assert_eq!(
        missing_tail,
        Err(ThinningError::MissingEndpointProtection { endpoint: "尾" })
    );

    let dropped_locked = verify_thinning_report(&points, &[0, 2], &tol);
    assert_eq!(
        dropped_locked,
        Err(ThinningError::DroppedLockedNode { index: 1 })
    );
}

#[test]
fn verification_rejects_excess_error_and_slope_delta() {
    let points = vec![
        AutomationPoint {
            tick: 0.0,
            value: 0.0,
            locked: false,
        },
        AutomationPoint {
            tick: 50.0,
            value: 0.3,
            locked: false,
        },
        AutomationPoint {
            tick: 100.0,
            value: 0.0,
            locked: false,
        },
    ];
    let strict_tol = ThinningTolerance {
        max_vertical_error: 0.1,
        max_perpendicular_error: 0.1,
        time_normalization_span: 100.0,
        max_slope_delta: 0.1,
    };
    let err = verify_thinning_report(&points, &[0, 2], &strict_tol);
    assert!(matches!(
        err,
        Err(ThinningError::MaxVerticalErrorExceeded { index: 1, .. })
    ));

    let slope_only_tol = ThinningTolerance {
        max_vertical_error: 1.0,
        max_perpendicular_error: 1.0,
        time_normalization_span: 100.0,
        max_slope_delta: 0.1,
    };
    let slope_err = verify_thinning_report(&points, &[0, 2], &slope_only_tol);
    assert!(matches!(
        slope_err,
        Err(ThinningError::MaxSlopeDeltaExceeded { index: 1, .. })
    ));
}
