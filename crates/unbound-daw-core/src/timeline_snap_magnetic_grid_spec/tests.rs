use super::*;

#[test]
fn absolute_and_relative_grid_alignment() {
    let abs_engine = MagneticSnapEngine::new(
        SnapGridMode::Absolute,
        AdaptiveGridZoomSpec::default_spec(),
        SnapPriorityPolicy::default_policy(),
    );
    assert!(abs_engine.is_ok());
    if let Ok(engine) = abs_engine {
        assert_eq!(engine.compute_grid_position(500, 120, 480), Ok(480));
        assert_eq!(engine.compute_grid_position(730, 120, 480), Ok(960));
    }

    let rel_engine = MagneticSnapEngine::new(
        SnapGridMode::Relative,
        AdaptiveGridZoomSpec::default_spec(),
        SnapPriorityPolicy::default_policy(),
    );
    assert!(rel_engine.is_ok());
    if let Ok(engine) = rel_engine {
        assert_eq!(engine.compute_grid_position(610, 120, 480), Ok(600));
        assert_eq!(engine.compute_grid_position(1_050, 120, 480), Ok(1_080));
    }
}

#[test]
fn grid_division_step_ticks_supports_triplet_and_rejects_invalid() {
    let quarter = GridDivisionSpec::quarter_note();
    assert_eq!(quarter.step_ticks(480), Ok(480));

    let eighth_triplet = GridDivisionSpec::new(1, 8, true, 5_000);
    assert!(eighth_triplet.is_ok());
    if let Ok(div) = eighth_triplet {
        assert_eq!(div.step_ticks(480), Ok(160));
    }

    assert_eq!(
        GridDivisionSpec::new(0, 4, false, 5_000),
        Err(SnapSpecError::InvalidGridDivision("分子必须大于 0"))
    );
    assert_eq!(
        GridDivisionSpec::new(1, 0, false, 5_000),
        Err(SnapSpecError::InvalidGridDivision("分母必须大于 0"))
    );
    assert_eq!(
        GridDivisionSpec::new(1, 4, false, 10_001),
        Err(SnapSpecError::InvalidSwingRatio(10_001))
    );
    assert_eq!(quarter.step_ticks(0), Err(SnapSpecError::InvalidPpq(0)));
}

#[test]
fn zoom_adaptive_threshold_and_grid_density() {
    let spec = AdaptiveGridZoomSpec::default_spec();
    let far_out = spec.threshold_ticks(480, 12.0);
    let close_in = spec.threshold_ticks(480, 240.0);
    assert!(far_out.is_ok());
    assert!(close_in.is_ok());
    if let (Ok(far), Ok(close)) = (far_out, close_in) {
        assert!(far > close);
        assert_eq!(far, 400);
        assert_eq!(close, 20);
    }

    let far_grid = spec.resolve_grid_step_ticks(480, 12.0);
    let close_grid = spec.resolve_grid_step_ticks(480, 240.0);
    assert!(far_grid.is_ok());
    assert!(close_grid.is_ok());
    if let (Ok(fg), Ok(cg)) = (far_grid, close_grid) {
        assert!(fg > cg);
        assert_eq!(fg, 960);
        assert_eq!(cg, 60);
    }

    assert_eq!(
        spec.threshold_ticks(480, f64::NAN),
        Err(SnapSpecError::InvalidPixelsPerBeat)
    );
    assert_eq!(
        spec.threshold_ticks(480, -10.0),
        Err(SnapSpecError::InvalidPixelsPerBeat)
    );
}

#[test]
fn priority_marker_beats_region_edge_and_grid_line() {
    let engine_res = MagneticSnapEngine::new(
        SnapGridMode::Absolute,
        AdaptiveGridZoomSpec::default_spec(),
        SnapPriorityPolicy::default_policy(),
    );
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        assert!(
            engine
                .register_target(SnapTarget {
                    id: 1,
                    kind: SnapTargetKind::RegionStart,
                    position_ticks: 482,
                    label: String::from("片段起点"),
                    enabled: true,
                })
                .is_ok()
        );
        assert!(
            engine
                .register_target(SnapTarget {
                    id: 2,
                    kind: SnapTargetKind::Marker,
                    position_ticks: 486,
                    label: String::from("副歌标记"),
                    enabled: true,
                })
                .is_ok()
        );

        let decision_res = engine.evaluate_snap(481, 0, 480, 100.0);
        assert!(decision_res.is_ok());
        if let Ok(decision) = decision_res {
            assert_eq!(decision.snapped_ticks, 486);
            assert_eq!(decision.delta_ticks, 5);
            assert!(!decision.hysteresis_held);
            assert_eq!(
                decision.matched.as_ref().map(|m| m.kind),
                Some(SnapTargetKind::Marker)
            );
        }
    }
}

#[test]
fn hysteresis_holds_latch_until_release_threshold() {
    let mut policy = SnapPriorityPolicy::default_policy();
    policy.enabled_kinds.remove(&SnapTargetKind::GridLine);
    let engine_res = MagneticSnapEngine::new(
        SnapGridMode::Absolute,
        AdaptiveGridZoomSpec::default_spec(),
        policy,
    );
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        assert!(
            engine
                .register_target(SnapTarget {
                    id: 9,
                    kind: SnapTargetKind::Playhead,
                    position_ticks: 1_000,
                    label: String::from("播放头"),
                    enabled: true,
                })
                .is_ok()
        );

        let first = engine.evaluate_snap(1_010, 0, 480, 100.0);
        assert!(first.is_ok());
        if let Ok(d1) = first {
            assert_eq!(d1.snapped_ticks, 1_000);
            assert_eq!(d1.effective_threshold_ticks, 48);
            assert!(!d1.hysteresis_held);
        }

        let held = engine.evaluate_snap(1_055, 0, 480, 100.0);
        assert!(held.is_ok());
        if let Ok(d2) = held {
            assert_eq!(d2.snapped_ticks, 1_000);
            assert_eq!(d2.effective_threshold_ticks, 64);
            assert!(d2.hysteresis_held);
        }

        let released = engine.evaluate_snap(1_070, 0, 480, 100.0);
        assert!(released.is_ok());
        if let Ok(d3) = released {
            assert_eq!(d3.snapped_ticks, 1_070);
            assert_eq!(d3.delta_ticks, 0);
            assert!(d3.matched.is_none());
            assert!(engine.active_latch().is_none());
        }
    }
}

#[test]
fn partial_magnetic_strength_and_target_lifecycle() {
    let mut policy = SnapPriorityPolicy::default_policy();
    policy.magnetic_strength_bps = 5_000;
    policy.enabled_kinds.remove(&SnapTargetKind::GridLine);
    let engine_res = MagneticSnapEngine::new(
        SnapGridMode::Absolute,
        AdaptiveGridZoomSpec::default_spec(),
        policy,
    );
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        let target = SnapTarget {
            id: 42,
            kind: SnapTargetKind::RegionEnd,
            position_ticks: 500,
            label: String::from("片段终点"),
            enabled: true,
        };
        assert!(engine.register_target(target.clone()).is_ok());
        assert_eq!(
            engine.register_target(target),
            Err(SnapSpecError::DuplicateTargetId(42))
        );

        let pulled = engine.evaluate_snap(480, 0, 480, 100.0);
        assert!(pulled.is_ok());
        if let Ok(d) = pulled {
            assert_eq!(d.snapped_ticks, 490);
            assert_eq!(d.delta_ticks, 10);
        }

        assert!(engine.set_target_enabled(42, false).is_ok());
        assert!(engine.active_latch().is_none());
        let disabled_eval = engine.evaluate_snap(480, 0, 480, 100.0);
        assert!(disabled_eval.is_ok());
        if let Ok(d) = disabled_eval {
            assert_eq!(d.snapped_ticks, 480);
            assert!(d.matched.is_none());
        }

        assert!(engine.remove_target(42).is_ok());
        assert_eq!(engine.target_count(), 0);
        assert_eq!(
            engine.remove_target(42),
            Err(SnapSpecError::TargetNotFound(42))
        );
    }
}

#[test]
fn strict_and_nearest_priority_modes_diverge_as_expected() {
    let mut policy = SnapPriorityPolicy::default_policy();
    policy.mode = SnapPriorityMode::NearestThenPriority;
    let engine_res = MagneticSnapEngine::new(
        SnapGridMode::Absolute,
        AdaptiveGridZoomSpec::default_spec(),
        policy,
    );
    assert!(engine_res.is_ok());
    if let Ok(mut engine) = engine_res {
        assert!(
            engine
                .register_target(SnapTarget {
                    id: 10,
                    kind: SnapTargetKind::Transient,
                    position_ticks: 501,
                    label: String::from("瞬态点"),
                    enabled: true,
                })
                .is_ok()
        );
        assert!(
            engine
                .register_target(SnapTarget {
                    id: 11,
                    kind: SnapTargetKind::Playhead,
                    position_ticks: 520,
                    label: String::from("播放头"),
                    enabled: true,
                })
                .is_ok()
        );

        let nearest = engine.evaluate_snap(500, 0, 480, 100.0);
        assert!(nearest.is_ok());
        if let Ok(d) = nearest {
            assert_eq!(
                d.matched.as_ref().map(|m| m.kind),
                Some(SnapTargetKind::Transient)
            );
        }

        engine.policy.mode = SnapPriorityMode::StrictPriorityThenDistance;
        engine.release_latch();
        let strict = engine.evaluate_snap(500, 0, 480, 100.0);
        assert!(strict.is_ok());
        if let Ok(d) = strict {
            assert_eq!(
                d.matched.as_ref().map(|m| m.kind),
                Some(SnapTargetKind::Playhead)
            );
        }
    }
}

#[test]
fn error_display_messages_are_chinese() {
    let err = SnapSpecError::InvalidPixelsPerBeat;
    assert!(err.to_string().contains("无效的每拍像素数"));
    let err2 = SnapSpecError::InvalidReleaseMultiplier(9_000);
    assert!(err2.to_string().contains("滞回释放倍率"));
}
