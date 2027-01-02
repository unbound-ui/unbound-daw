use super::*;

fn default_states() -> BTreeMap<StripModuleKind, ModuleDspState> {
    let mut map = BTreeMap::new();
    for module in StripModuleKind::canonical_order() {
        let mut st = ModuleDspState::default_for(module);
        st.energy_rms = 0.25;
        map.insert(module, st);
    }
    map
}

fn new_coordinator() -> ChannelStripOrderSwapCoordinator {
    let initial = StripModuleKind::canonical_order();
    let states = default_states();
    let created = ChannelStripOrderSwapCoordinator::new(7, initial, states);
    assert!(created.is_ok());
    match created {
        Ok(c) => c,
        Err(_) => loop {},
    }
}

#[test]
fn test_adjacent_drag_swap_full_lifecycle() {
    let mut coord = new_coordinator();
    let req =
        SwapOrderRequest::from_drag_indices(7, coord.current_order().to_vec(), 2, 1, 48_000, 1);
    assert!(req.is_ok());
    let req = match req {
        Ok(r) => r,
        Err(_) => return,
    };

    let policy = CrossfadePolicy::default();
    let plan = coord.begin_swap(&req, &policy);
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(!plan.is_noop);
    assert_eq!(plan.crossfade_frames, 384);
    assert_eq!(plan.tail_drain_frames, 24);
    assert_eq!(plan.latency_delta_samples, 0);
    assert_eq!(plan.moved_modules.len(), 2);
    assert!(plan.moved_modules.contains(&StripModuleKind::Eq));
    assert!(plan.moved_modules.contains(&StripModuleKind::Gate));
    assert_eq!(
        plan.per_module_actions.get(&StripModuleKind::PreFilter),
        Some(&ModuleMigrationAction::KeepInPlace)
    );
    assert_eq!(coord.phase(), MigrationPhase::SnapshotPrepared);

    assert!(coord.start_crossfade().is_ok());
    assert_eq!(coord.phase(), MigrationPhase::Crossfading);

    let mid = coord.advance_frames(192);
    assert!(mid.is_ok());
    let mid = match mid {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(!mid.completed);
    assert_eq!(mid.phase, MigrationPhase::Crossfading);
    let power = mid.old_bus_gain * mid.old_bus_gain + mid.new_bus_gain * mid.new_bus_gain;
    assert!((power - 1.0).abs() < 1e-9);

    let drain = coord.advance_frames(192);
    assert!(drain.is_ok());
    let drain = match drain {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(!drain.completed);
    assert_eq!(drain.phase, MigrationPhase::TailDraining);

    let done = coord.advance_frames(24);
    assert!(done.is_ok());
    let done = match done {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(done.completed);
    assert_eq!(done.phase, MigrationPhase::Committed);
    assert_eq!(
        coord.current_order(),
        &[
            StripModuleKind::PreFilter,
            StripModuleKind::Eq,
            StripModuleKind::Gate,
            StripModuleKind::Dynamics,
        ]
    );
    assert_eq!(coord.current_epoch(), 1);
    assert_eq!(coord.audit_log().len(), 1);

    assert!(coord.reset_to_idle().is_ok());
    assert_eq!(coord.phase(), MigrationPhase::Idle);
}

#[test]
fn test_noop_swap_commits_immediately() {
    let mut coord = new_coordinator();
    let req = SwapOrderRequest {
        strip_id: 7,
        source_order: coord.current_order().to_vec(),
        target_order: coord.current_order().to_vec(),
        sample_rate_hz: 48_000,
        commit_epoch: 1,
    };
    let plan = coord.begin_swap(&req, &CrossfadePolicy::default());
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.is_noop);
    assert_eq!(plan.crossfade_frames, 0);
    assert_eq!(plan.total_transition_frames, 0);
    assert!(coord.start_crossfade().is_ok());
    let outcome = coord.advance_frames(1);
    assert!(outcome.is_ok());
    assert_eq!(coord.phase(), MigrationPhase::Committed);
}

#[test]
fn test_rollback_restores_original_order() {
    let mut coord = new_coordinator();
    let req =
        SwapOrderRequest::from_drag_indices(7, coord.current_order().to_vec(), 0, 3, 44_100, 5);
    let req = match req {
        Ok(r) => r,
        Err(_) => return,
    };
    let orig = coord.current_order().to_vec();
    assert!(coord.begin_swap(&req, &CrossfadePolicy::default()).is_ok());
    assert!(coord.start_crossfade().is_ok());
    assert!(coord.advance_frames(100).is_ok());

    let receipt = coord.rollback("音频引擎检测到欠载");
    assert!(receipt.is_ok());
    let receipt = match receipt {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(receipt.restored_order, orig);
    assert_eq!(receipt.previous_phase, MigrationPhase::Crossfading);
    assert_eq!(coord.current_order(), orig.as_slice());
    assert_eq!(coord.phase(), MigrationPhase::RolledBack);
    assert!(coord.reset_to_idle().is_ok());
}

#[test]
fn test_permutation_and_bounds_validation() {
    let src = StripModuleKind::canonical_order();
    assert_eq!(
        validate_order_permutation(&[], &[]),
        Err(OrderSwapError::EmptyModuleOrder)
    );
    assert_eq!(
        validate_order_permutation(&src, &[StripModuleKind::Eq, StripModuleKind::Gate]),
        Err(OrderSwapError::OrderLengthMismatch {
            source_len: 4,
            target_len: 2,
        })
    );
    assert_eq!(
        validate_order_permutation(
            &src,
            &[
                StripModuleKind::PreFilter,
                StripModuleKind::Eq,
                StripModuleKind::Eq,
                StripModuleKind::Dynamics,
            ],
        ),
        Err(OrderSwapError::DuplicateModule {
            module: StripModuleKind::Eq,
            in_target: true,
        })
    );
    assert_eq!(
        SwapOrderRequest::from_drag_indices(7, src, 0, 9, 48_000, 1),
        Err(OrderSwapError::DragIndexOutOfBounds {
            from_index: 0,
            to_index: 9,
            order_len: 4,
        })
    );
}

#[test]
fn test_epoch_sample_rate_and_concurrency_guards() {
    let mut coord = new_coordinator();
    let bad_epoch = SwapOrderRequest {
        strip_id: 7,
        source_order: coord.current_order().to_vec(),
        target_order: coord.current_order().to_vec(),
        sample_rate_hz: 48_000,
        commit_epoch: 0,
    };
    assert_eq!(
        coord.begin_swap(&bad_epoch, &CrossfadePolicy::default()),
        Err(OrderSwapError::NonMonotonicEpoch {
            current_epoch: 0,
            requested_epoch: 0,
        })
    );

    let bad_rate = SwapOrderRequest {
        strip_id: 7,
        source_order: coord.current_order().to_vec(),
        target_order: coord.current_order().to_vec(),
        sample_rate_hz: 4_000,
        commit_epoch: 1,
    };
    assert_eq!(
        coord.begin_swap(&bad_rate, &CrossfadePolicy::default()),
        Err(OrderSwapError::InvalidSampleRate {
            sample_rate_hz: 4_000,
        })
    );

    let good = SwapOrderRequest {
        strip_id: 7,
        source_order: coord.current_order().to_vec(),
        target_order: vec![
            StripModuleKind::Dynamics,
            StripModuleKind::Eq,
            StripModuleKind::Gate,
            StripModuleKind::PreFilter,
        ],
        sample_rate_hz: 48_000,
        commit_epoch: 2,
    };
    assert!(coord.begin_swap(&good, &CrossfadePolicy::default()).is_ok());
    assert_eq!(
        coord.begin_swap(&good, &CrossfadePolicy::default()),
        Err(OrderSwapError::ConcurrentSwapRejected {
            current_phase: MigrationPhase::SnapshotPrepared,
        })
    );
}

#[test]
fn test_invalid_module_state_and_click_risk_threshold() {
    let mut coord = new_coordinator();
    let mut bad_state = ModuleDspState::default_for(StripModuleKind::Eq);
    bad_state.wet_gain_db = f64::NAN;
    assert!(coord.update_module_state(bad_state).is_err());

    let mut loud = ModuleDspState::default_for(StripModuleKind::Eq);
    loud.energy_rms = 1.0;
    assert!(coord.update_module_state(loud).is_ok());

    let req =
        SwapOrderRequest::from_drag_indices(7, coord.current_order().to_vec(), 2, 0, 48_000, 1);
    let req = match req {
        Ok(r) => r,
        Err(_) => return,
    };
    let strict_policy = CrossfadePolicy {
        curve: CrossfadeCurve::Linear,
        duration_ms: 1.0,
        min_frames: 16,
        max_click_step_db: -90.0,
        latency_mode: LatencyAlignmentMode::ZeroLatencyBypass,
    };
    assert!(matches!(
        coord.begin_swap(&req, &strict_policy),
        Err(OrderSwapError::ClickRiskExceeded { .. })
    ));
}

#[test]
fn test_all_crossfade_curves_are_continuous() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::CosineSCurve,
    ] {
        let verified = validate_click_free_curve(curve, 64);
        assert!(verified.is_ok());
        let verified = match verified {
            Ok(v) => v,
            Err(_) => return,
        };
        assert!(verified.endpoint_continuous);
        assert!(verified.energy_error_max < 1e-9);
        assert!(verified.max_step_delta < 0.05);
    }
    assert_eq!(
        validate_click_free_curve(CrossfadeCurve::EqualPower, 1),
        Err(OrderSwapError::InvalidCurveSteps { steps: 1 })
    );
}

#[test]
fn test_summary_report_is_chinese_and_deterministic() {
    let coord = new_coordinator();
    let report = coord.render_summary_report();
    assert!(report.contains("通道条=7"));
    assert!(report.contains("前置滤波 -> 门限 -> 均衡 -> 动态"));
    assert!(report.contains("阶段=空闲"));
}
