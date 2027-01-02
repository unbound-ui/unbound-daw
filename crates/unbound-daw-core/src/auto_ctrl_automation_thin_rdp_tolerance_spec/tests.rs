use super::*;

fn pt(time_us: u64, value: f64) -> AutomationPoint {
    AutomationPoint { time_us, value }
}

#[test]
fn linear_ramp_collapses_to_endpoints() {
    let pts: Vec<AutomationPoint> = (0..=10).map(|i| pt(i * 10_000, i as f64 / 10.0)).collect();
    let cfg = ThinningToleranceConfig::balanced();
    let report = thin_automation_rdp(&pts, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.output_count, 2);
        assert_eq!(r.removed_count, 9);
        assert!(r.endpoints_locked_ok);
        assert!(r.monotonic_preserved);
        assert!(r.max_observed_error < 1e-9);
        assert_eq!(r.reasons.get(&0), Some(&PointKeepReason::LockedStart));
        assert_eq!(r.reasons.get(&10), Some(&PointKeepReason::LockedEnd));
    }
}

#[test]
fn local_peak_preserved_even_with_large_epsilon() {
    let pts = vec![
        pt(0, 0.0),
        pt(10_000, 0.05),
        pt(20_000, 0.15),
        pt(30_000, 0.05),
        pt(40_000, 0.0),
    ];
    let mut cfg = ThinningToleranceConfig::aggressive();
    cfg.preserve_local_extrema = true;
    cfg.value_epsilon = 0.2;
    let report = thin_automation_rdp(&pts, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.kept_indices.contains(&2));
        assert_eq!(r.reasons.get(&2), Some(&PointKeepReason::LocalExtremum));
    }
}

#[test]
fn rdp_splits_at_max_deviation_point() {
    let pts = vec![
        pt(0, 0.0),
        pt(10_000, 0.02),
        pt(20_000, 0.65),
        pt(30_000, 0.03),
        pt(40_000, 0.0),
    ];
    let mut cfg = ThinningToleranceConfig::balanced();
    cfg.preserve_local_extrema = false;
    cfg.value_epsilon = 0.05;
    let report = thin_automation_rdp(&pts, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.kept_indices.contains(&2));
        assert_eq!(r.reasons.get(&2), Some(&PointKeepReason::RdpDeviation));
        assert!(r.max_observed_error <= cfg.value_epsilon + 1e-9);
    }
}

#[test]
fn max_time_span_inserts_anchor_points() {
    let pts: Vec<AutomationPoint> = (0..=10).map(|i| pt(i * 100_000, i as f64 / 10.0)).collect();
    let mut cfg = ThinningToleranceConfig::balanced();
    cfg.max_time_span_us = 350_000;
    cfg.value_epsilon = 0.05;
    let report = thin_automation_rdp(&pts, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.output_count > 2);
        for pair in r.points.windows(2) {
            assert!(pair[1].time_us - pair[0].time_us <= cfg.max_time_span_us);
        }
        assert!(
            r.reasons
                .values()
                .any(|&reason| reason == PointKeepReason::MaxTimeSpanAnchor)
        );
    }
}

#[test]
fn reject_empty_and_invalid_inputs() {
    let cfg = ThinningToleranceConfig::balanced();
    assert_eq!(
        thin_automation_rdp(&[], &cfg),
        Err(ThinningError::EmptyInput)
    );

    let bad_val = vec![pt(0, 0.1), pt(10_000, 1.5)];
    assert_eq!(
        thin_automation_rdp(&bad_val, &cfg),
        Err(ThinningError::InvalidValue { index: 1 })
    );

    let bad_time = vec![pt(20_000, 0.1), pt(10_000, 0.2)];
    assert_eq!(
        thin_automation_rdp(&bad_time, &cfg),
        Err(ThinningError::NonMonotonicTime {
            index: 1,
            prev_us: 20_000,
            curr_us: 10_000,
        })
    );
}

#[test]
fn reject_invalid_config_and_budget_exceeded() {
    let pts: Vec<AutomationPoint> = (0..=5)
        .map(|i| pt(i * 10_000, if i % 2 == 0 { 0.0 } else { 1.0 }))
        .collect();
    let mut cfg = ThinningToleranceConfig::balanced();
    cfg.value_epsilon = 0.9;
    assert!(matches!(
        thin_automation_rdp(&pts, &cfg),
        Err(ThinningError::InvalidTolerance(_))
    ));

    let mut small = ThinningToleranceConfig::balanced();
    small.max_output_points = 2;
    assert!(matches!(
        thin_automation_rdp(&pts, &small),
        Err(ThinningError::BudgetExceeded { .. })
    ));

    let mut zero_budget = ThinningToleranceConfig::balanced();
    zero_budget.max_output_points = 0;
    assert_eq!(
        thin_automation_rdp(&pts, &zero_budget),
        Err(ThinningError::InvalidMaxOutputPoints)
    );
}

#[test]
fn duplicate_timestamp_merge_keeps_latest_value() {
    let pts = vec![
        pt(0, 0.1),
        pt(10_000, 0.3),
        pt(10_000, 0.7),
        pt(20_000, 0.9),
    ];
    let mut cfg = ThinningToleranceConfig::balanced();
    cfg.enable_time_merge = true;
    cfg.value_epsilon = 0.01;
    let report = thin_automation_rdp(&pts, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.input_count, 3);
        assert!(
            r.points
                .iter()
                .any(|p| p.time_us == 10_000 && (p.value - 0.7).abs() < 1e-9)
        );
    }
}

#[test]
fn monotonic_non_decreasing_rejects_drop() {
    let pts = vec![pt(0, 0.2), pt(10_000, 0.6), pt(20_000, 0.4)];
    let mut cfg = ThinningToleranceConfig::balanced();
    cfg.monotonic_mode = MonotonicMode::NonDecreasing;
    assert_eq!(
        thin_automation_rdp(&pts, &cfg),
        Err(ThinningError::MonotonicViolation { index: 2 })
    );
}

#[test]
fn perpendicular_deviation_matches_diagonal_distance() {
    let s = pt(0, 0.0);
    let e = pt(1000, 1.0);
    let t = pt(500, 0.5);
    assert!(perpendicular_deviation(s, e, t, 1000.0) < 1e-9);
    let off = pt(500, 1.0);
    let dist = perpendicular_deviation(s, e, off, 1000.0);
    assert!((dist - (0.5 / 2.0_f64.sqrt())).abs() < 1e-6);
}

#[test]
fn endpoint_lock_policies_respected() {
    let pts = vec![pt(0, 0.2), pt(10_000, 0.2), pt(20_000, 0.2)];
    for policy in [
        EndpointLockPolicy::LockBoth,
        EndpointLockPolicy::LockStartOnly,
        EndpointLockPolicy::LockEndOnly,
        EndpointLockPolicy::LockNone,
    ] {
        let mut cfg = ThinningToleranceConfig::balanced();
        cfg.endpoint_lock = policy;
        let report = thin_automation_rdp(&pts, &cfg);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.endpoints_locked_ok);
            match policy {
                EndpointLockPolicy::LockBoth => {
                    assert!(r.kept_indices.contains(&0) && r.kept_indices.contains(&2));
                }
                EndpointLockPolicy::LockStartOnly => {
                    assert!(r.kept_indices.contains(&0));
                }
                EndpointLockPolicy::LockEndOnly => {
                    assert!(r.kept_indices.contains(&2));
                }
                EndpointLockPolicy::LockNone => {
                    assert!(!r.points.is_empty());
                }
            }
        }
    }
}

#[test]
fn chinese_error_display_messages() {
    let msg = ThinningError::EmptyInput.to_string();
    assert!(msg.contains("空"));
    let msg2 = ThinningError::EndpointLockViolation.to_string();
    assert!(msg2.contains("端点锁定"));
}
