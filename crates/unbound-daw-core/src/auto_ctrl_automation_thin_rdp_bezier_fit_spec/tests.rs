use super::*;

fn sample_sine_curve(count: usize, step_ticks: u64) -> Vec<AutomationPoint> {
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let phase = (i as f64) / ((count - 1).max(1) as f64) * std::f64::consts::TAU;
        let val = 0.5 + 0.4 * phase.sin();
        pts.push(AutomationPoint {
            tick: (i as u64) * step_ticks,
            value: val,
        });
    }
    pts
}

#[test]
fn validate_budget_rejects_invalid_values() {
    let mut bad = ErrorBudgetSpec::default_budget();
    bad.max_vertical_error = -0.1;
    let err = bad.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("误差预算参数"));
    }

    let mut bad_pts = ErrorBudgetSpec::default_budget();
    bad_pts.max_points = 1;
    assert!(bad_pts.validate().is_err());
}

#[test]
fn validate_points_rejects_empty_and_non_monotonic() {
    let empty: Vec<AutomationPoint> = Vec::new();
    assert_eq!(validate_points(&empty), Err(ThinFitError::EmptyPoints));

    let single = vec![AutomationPoint {
        tick: 0,
        value: 0.5,
    }];
    assert_eq!(
        validate_points(&single),
        Err(ThinFitError::InsufficientPoints { count: 1 })
    );

    let bad_order = vec![
        AutomationPoint {
            tick: 10,
            value: 0.1,
        },
        AutomationPoint {
            tick: 5,
            value: 0.2,
        },
    ];
    assert_eq!(
        validate_points(&bad_order),
        Err(ThinFitError::NonMonotonicTick {
            prev_tick: 10,
            next_tick: 5,
        })
    );

    let bad_nan = AutomationPoint::new(0, f64::NAN);
    assert!(bad_nan.is_err());
}

#[test]
fn rdp_simplify_linear_curve_keeps_endpoints_only() {
    let mut pts = Vec::new();
    for i in 0..21 {
        pts.push(AutomationPoint {
            tick: (i as u64) * 100,
            value: (i as f64) * 0.05,
        });
    }
    let cfg = RdpConfig {
        epsilon: 0.001,
        min_tick_gap: 1,
        preserve_extremes: true,
        max_output_points: 16,
    };
    let res = rdp_simplify(&pts, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.kept_indices, vec![0, 20]);
        assert_eq!(r.points.len(), 2);
        assert!(r.max_vertical_error < 1e-12);
        assert!(r.compression_ratio < 0.2);
    }
}

#[test]
fn rdp_preserves_local_extremes() {
    let pts = vec![
        AutomationPoint {
            tick: 0,
            value: 0.0,
        },
        AutomationPoint {
            tick: 10,
            value: 0.9,
        },
        AutomationPoint {
            tick: 20,
            value: 0.0,
        },
        AutomationPoint {
            tick: 30,
            value: -0.8,
        },
        AutomationPoint {
            tick: 40,
            value: 0.0,
        },
    ];
    let cfg = RdpConfig {
        epsilon: 0.5,
        min_tick_gap: 1,
        preserve_extremes: true,
        max_output_points: 10,
    };
    let res = rdp_simplify(&pts, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!(r.kept_indices.contains(&1));
        assert!(r.kept_indices.contains(&3));
    }
}

#[test]
fn fit_linear_curve_has_near_zero_error() {
    let mut pts = Vec::new();
    for i in 0..11 {
        pts.push(AutomationPoint {
            tick: (i as u64) * 50,
            value: (i as f64) * 0.1,
        });
    }
    let budget = ErrorBudgetSpec::default_budget();
    let res = fit_automation_curve(&pts, &budget);
    assert!(res.is_ok());
    if let Ok(fit) = res {
        assert_eq!(fit.segments.len(), 1);
        assert!(fit.metrics.max_vertical_error < 1e-9);
        assert!(fit.metrics.integral_area_error < 1e-6);
        assert!(fit.audit.within_budget);
        let mid = evaluate_fitted_curve(&fit.segments, 250);
        assert!(mid.is_ok());
        if let Ok(v) = mid {
            assert!((v - 0.5).abs() < 1e-6);
        }
    }
}

#[test]
fn fit_sine_curve_stays_within_strict_budget() {
    let pts = sample_sine_curve(129, 10);
    let budget = ErrorBudgetSpec::strict_mixing_budget();
    let res = fit_automation_curve(&pts, &budget);
    assert!(res.is_ok());
    if let Ok(fit) = res {
        assert!(fit.segments.len() >= 2);
        assert!(fit.metrics.max_vertical_error <= budget.max_vertical_error);
        assert!(fit.compression_ratio < 0.5);
        for seg in &fit.segments {
            assert!(seg.is_monotonic_in_tick());
        }
        assert_eq!(fit.audit.segment_errors.len(), fit.segments.len());
    }
}

#[test]
fn fit_budget_violation_reports_simplified_chinese() {
    let pts = sample_sine_curve(65, 20);
    let tiny_budget = ErrorBudgetSpec {
        max_vertical_error: 1e-9,
        max_area_error: 1e-6,
        max_slope_error: 1e-6,
        max_chord_deviation: 1.0,
        max_points: 2,
        min_tick_gap: 1,
        preserve_extremes: false,
        preserve_endpoints: true,
    };
    let res = fit_automation_curve(&pts, &tiny_budget);
    assert!(res.is_ok());
    if let Ok(fit) = res {
        assert!(!fit.audit.within_budget);
        assert!(!fit.audit.violations.is_empty());
        assert!(fit.audit.violations[0].contains("误差"));
    }
}

#[test]
fn batch_lane_compression_and_summary_work() {
    let mut lanes = BTreeMap::new();
    lanes.insert("音量".to_string(), sample_sine_curve(41, 12));
    lanes.insert("声像".to_string(), sample_sine_curve(25, 20));
    let budget = ErrorBudgetSpec::compact_ui_budget();
    let batch = compress_batch_lanes(&lanes, &budget);
    assert!(batch.is_ok());
    if let Ok(results) = batch {
        assert_eq!(results.len(), 2);
        let summary = summarize_batch_lanes(&lanes, &results);
        assert_eq!(summary.len(), 2);
        if let Some(vol) = summary.get("音量") {
            assert_eq!(vol.source_points, 41);
            assert!(vol.segment_count >= 1);
            assert!(vol.within_budget);
        }
    }
}

#[test]
fn evaluate_out_of_range_returns_chinese_error() {
    let pts = vec![
        AutomationPoint {
            tick: 100,
            value: 0.2,
        },
        AutomationPoint {
            tick: 200,
            value: 0.8,
        },
    ];
    let res = fit_automation_curve(&pts, &ErrorBudgetSpec::default_budget());
    assert!(res.is_ok());
    if let Ok(fit) = res {
        let out = evaluate_fitted_curve(&fit.segments, 50);
        assert!(out.is_err());
        if let Err(err) = out {
            assert!(err.to_string().contains("超出曲线范围"));
        }
    }
}
