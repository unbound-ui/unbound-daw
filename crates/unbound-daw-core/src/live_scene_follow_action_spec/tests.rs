use super::{
    FollowActionBoundary, FollowActionChance, FollowActionKind, FollowActionRuntimeState,
    FollowActionTriggerMode, FollowActionValidationError, LoopLimitMode, ResolutionOutcome,
    SceneDurationSpec, SceneFollowActionSpec, SelectedBranch, default_history_capacity,
    estimate_distribution, evaluate_follow_action, max_loop_count, max_probability_weight,
    resolve_action_target, select_branch, simulate_scene_sequence, validate_spec,
};

#[test]
fn constants_accessors_match_limits() {
    assert_eq!(max_probability_weight(), 10_000);
    assert_eq!(max_loop_count(), 999);
    assert_eq!(default_history_capacity(), 64);
}

#[test]
fn duration_spec_calculates_sixteenths_and_beats() {
    let d44 = SceneDurationSpec {
        bars: 2,
        beats: 1,
        sixteenths: 3,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
    };
    assert_eq!(d44.total_sixteenths(), Some(39));
    assert_eq!(d44.total_beats(), Some(9.75));

    let d68 = SceneDurationSpec {
        bars: 1,
        beats: 2,
        sixteenths: 1,
        time_signature_numerator: 6,
        time_signature_denominator: 8,
    };
    assert_eq!(d68.total_sixteenths(), Some(17));
    assert_eq!(d68.total_beats(), Some(8.5));
}

#[test]
fn validate_spec_rejects_invalid_configs_with_chinese_messages() {
    let mut bad = SceneFollowActionSpec::simple(0, 0, 4, FollowActionKind::Next);
    let err = validate_spec(&bad).err();
    assert_eq!(err, Some(FollowActionValidationError::EmptySceneList));
    if let Some(e) = err {
        assert!(e.to_string().contains("场景列表"));
    }

    bad = SceneFollowActionSpec::simple(3, 3, 4, FollowActionKind::Next);
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::SceneIndexOutOfRange {
            index: 3,
            scene_count: 3
        })
    ));

    bad = SceneFollowActionSpec::simple(0, 4, 4, FollowActionKind::JumpToIndex(4));
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::TargetIndexOutOfRange {
            target: 4,
            scene_count: 4
        })
    ));

    bad = SceneFollowActionSpec::simple(0, 4, 0, FollowActionKind::Next);
    assert_eq!(
        validate_spec(&bad),
        Err(FollowActionValidationError::ZeroTriggerDuration)
    );

    bad = SceneFollowActionSpec::simple(0, 4, 2, FollowActionKind::Next);
    bad.duration.time_signature_denominator = 3;
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::InvalidTimeSignature { .. })
    ));

    bad = SceneFollowActionSpec::simple(0, 4, 2, FollowActionKind::Next);
    bad.loop_limit = LoopLimitMode::Finite(0);
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::InvalidLoopCount { count: 0, .. })
    ));

    bad = SceneFollowActionSpec::simple(0, 4, 2, FollowActionKind::Next);
    bad.loop_limit = LoopLimitMode::Finite(max_loop_count() + 1);
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::InvalidLoopCount { .. })
    ));

    bad = SceneFollowActionSpec::simple(0, 4, 2, FollowActionKind::Next);
    bad.chance = FollowActionChance::new(0, 0);
    assert_eq!(
        validate_spec(&bad),
        Err(FollowActionValidationError::ZeroProbabilitySum)
    );

    bad = SceneFollowActionSpec::simple(0, 4, 2, FollowActionKind::Next);
    bad.chance = FollowActionChance::new(max_probability_weight() + 1, 0);
    assert!(matches!(
        validate_spec(&bad),
        Err(FollowActionValidationError::WeightOutOfRange { .. })
    ));
}

#[test]
fn chance_probabilities_and_branch_selection_are_deterministic() {
    let chance = FollowActionChance::new(7500, 2500);
    assert_eq!(chance.total_weight(), 10_000);
    assert_eq!(chance.probability_a(), Some(0.75));
    assert_eq!(chance.probability_b(), Some(0.25));

    let zero = FollowActionChance::new(0, 0);
    assert_eq!(zero.probability_a(), None);
    assert_eq!(zero.probability_b(), None);

    let first = select_branch(chance, 42);
    let second = select_branch(chance, 42);
    assert_eq!(first, second);

    let only_a = select_branch(FollowActionChance::only_a(), 123);
    assert!(matches!(
        only_a,
        Ok((SelectedBranch::ActionA, _, b, _)) if b < u32::from(max_probability_weight())
    ));

    let only_b = select_branch(FollowActionChance::only_b(), 123);
    assert!(matches!(
        only_b,
        Ok((SelectedBranch::ActionB, _, b, _)) if b < u32::from(max_probability_weight())
    ));
}

#[test]
fn resolve_action_target_handles_all_boundaries() {
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Next,
            2,
            3,
            FollowActionBoundary::WrapAround,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(0))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Next,
            2,
            3,
            FollowActionBoundary::StopAtEdge,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::Stop)
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Next,
            2,
            3,
            FollowActionBoundary::ClampAtEdge,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(2))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Previous,
            0,
            3,
            FollowActionBoundary::WrapAround,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(2))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Previous,
            0,
            3,
            FollowActionBoundary::StopAtEdge,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::Stop)
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Previous,
            0,
            3,
            FollowActionBoundary::ClampAtEdge,
            7,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(0))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::First,
            2,
            4,
            FollowActionBoundary::StopAtEdge,
            1,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(0))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Last,
            0,
            4,
            FollowActionBoundary::StopAtEdge,
            1,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(3))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Again,
            1,
            4,
            FollowActionBoundary::StopAtEdge,
            1,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::LaunchScene(1))
    );
    assert_eq!(
        resolve_action_target(
            FollowActionKind::Other,
            0,
            1,
            FollowActionBoundary::WrapAround,
            1,
        )
        .map(|(o, _)| o),
        Ok(ResolutionOutcome::Stop)
    );
}

#[test]
fn other_never_selects_current_scene() {
    let mut seed = 99_u64;
    for _ in 0..200 {
        let res = resolve_action_target(
            FollowActionKind::Other,
            2,
            5,
            FollowActionBoundary::WrapAround,
            seed,
        );
        assert!(res.is_ok());
        if let Ok((ResolutionOutcome::LaunchScene(target), next)) = res {
            assert_ne!(target, 2);
            assert!(target < 5);
            seed = next;
        }
    }
}

#[test]
fn prevent_consecutive_repeat_avoids_previous_scene() {
    let mut spec = SceneFollowActionSpec::simple(1, 4, 2, FollowActionKind::Any);
    spec.prevent_consecutive_repeat = true;
    let mut seed = 1_u64;
    for _ in 0..200 {
        let res = evaluate_follow_action(&spec, 0, seed, Some(0));
        assert!(res.is_ok());
        if let Ok(decision) = res {
            if let ResolutionOutcome::LaunchScene(target) = decision.outcome {
                assert_ne!(target, 0);
            }
            seed = decision.next_seed;
        }
    }
}

#[test]
fn runtime_state_handles_disabled_loop_count_and_fixed_duration_triggers() {
    let mut state_res = FollowActionRuntimeState::new(0, 777, 2);
    assert!(state_res.is_ok());
    let Ok(mut state) = state_res else {
        return;
    };
    assert_eq!(state.rng_state(), 777);
    assert!(state.last_decision().is_none());

    let mut disabled = SceneFollowActionSpec::simple(0, 3, 1, FollowActionKind::Next);
    disabled.trigger_mode = FollowActionTriggerMode::Disabled;
    assert_eq!(state.step(&disabled, 999), Ok(None));

    let mut spec = SceneFollowActionSpec::simple(0, 3, 1, FollowActionKind::Next);
    spec.trigger_mode = FollowActionTriggerMode::LoopCount;
    spec.loop_limit = LoopLimitMode::Finite(3);

    assert_eq!(state.step(&spec, 16), Ok(None));
    assert_eq!(state.record_loop_completed(), 1);
    assert_eq!(state.step(&spec, 16), Ok(None));
    assert_eq!(state.record_loop_completed(), 2);
    assert_eq!(state.step(&spec, 16), Ok(None));
    assert_eq!(state.record_loop_completed(), 3);

    let fired = state.step(&spec, 0);
    assert!(matches!(
        fired,
        Ok(Some(d)) if d.outcome == ResolutionOutcome::LaunchScene(1) && d.completed_loops == 3
    ));
    assert_eq!(state.current_scene(), 1);
    assert_eq!(state.previous_scene(), Some(0));
    assert_eq!(state.completed_loops(), 0);
    assert_eq!(state.total_transitions(), 1);
    assert_ne!(state.rng_state(), 777);
    assert!(matches!(
        state.last_decision(),
        Some(d) if d.source_scene == 0 && d.outcome == ResolutionOutcome::LaunchScene(1)
    ));

    let mut spec1 = SceneFollowActionSpec::simple(1, 3, 2, FollowActionKind::Stop);
    spec1.trigger_mode = FollowActionTriggerMode::FixedBarsBeats;
    assert_eq!(state.step(&spec1, 31), Ok(None));
    let stop_res = state.step(&spec1, 32);
    assert!(matches!(
        stop_res,
        Ok(Some(d)) if d.outcome == ResolutionOutcome::Stop
    ));
    assert!(state.is_stopped());
    assert_eq!(state.step(&spec1, 64), Ok(None));

    state.reset_for_scene(2);
    assert!(!state.is_stopped());
    assert_eq!(state.current_scene(), 2);

    state_res = FollowActionRuntimeState::new(0, 0, 0);
    assert!(matches!(
        state_res,
        Err(FollowActionValidationError::InvalidHistoryCapacity { capacity: 0, .. })
    ));
}

#[test]
fn simulate_scene_sequence_stops_at_edge_and_tracks_visits() {
    let specs = vec![
        SceneFollowActionSpec {
            scene_index: 0,
            scene_count: 3,
            trigger_mode: FollowActionTriggerMode::FixedBarsBeats,
            duration: SceneDurationSpec::bars_4_4(2),
            loop_limit: LoopLimitMode::Unlimited,
            action_a: FollowActionKind::Next,
            action_b: FollowActionKind::Stop,
            chance: FollowActionChance::only_a(),
            boundary: FollowActionBoundary::StopAtEdge,
            linked_to_scene_length: true,
            prevent_consecutive_repeat: false,
        },
        SceneFollowActionSpec {
            scene_index: 1,
            scene_count: 3,
            trigger_mode: FollowActionTriggerMode::FixedBarsBeats,
            duration: SceneDurationSpec::bars_4_4(2),
            loop_limit: LoopLimitMode::Unlimited,
            action_a: FollowActionKind::Next,
            action_b: FollowActionKind::Stop,
            chance: FollowActionChance::only_a(),
            boundary: FollowActionBoundary::StopAtEdge,
            linked_to_scene_length: true,
            prevent_consecutive_repeat: false,
        },
        SceneFollowActionSpec {
            scene_index: 2,
            scene_count: 3,
            trigger_mode: FollowActionTriggerMode::FixedBarsBeats,
            duration: SceneDurationSpec::bars_4_4(2),
            loop_limit: LoopLimitMode::Unlimited,
            action_a: FollowActionKind::Next,
            action_b: FollowActionKind::Stop,
            chance: FollowActionChance::only_a(),
            boundary: FollowActionBoundary::StopAtEdge,
            linked_to_scene_length: true,
            prevent_consecutive_repeat: false,
        },
    ];

    let summary_res = simulate_scene_sequence(&specs, 0, 2026, 10);
    assert!(summary_res.is_ok());
    if let Ok(summary) = summary_res {
        assert_eq!(summary.entries.len(), 3);
        assert_eq!(summary.stopped_at_step, Some(2));
        assert_eq!(summary.action_a_count, 3);
        assert_eq!(summary.action_b_count, 0);
        assert_eq!(summary.scene_visit_counts.get(&0), Some(&1));
        assert_eq!(summary.scene_visit_counts.get(&1), Some(&1));
        assert_eq!(summary.scene_visit_counts.get(&2), Some(&1));
    }

    assert!(matches!(
        simulate_scene_sequence(&specs, 0, 2026, 0),
        Err(FollowActionValidationError::InvalidMaxSteps { steps: 0, .. })
    ));
}

#[test]
fn estimate_distribution_converges_near_configured_weights() {
    let mut spec = SceneFollowActionSpec::simple(0, 4, 1, FollowActionKind::Next);
    spec.action_b = FollowActionKind::Stop;
    spec.chance = FollowActionChance::new(7000, 3000);

    let est_res = estimate_distribution(&spec, 314_159, 4000);
    assert!(est_res.is_ok());
    if let Ok(est) = est_res {
        assert_eq!(est.action_a_hits + est.action_b_hits, 4000);
        assert_eq!(est.stop_hits, est.action_b_hits);
        assert_eq!(est.scene_hits.get(&1).copied(), Some(est.action_a_hits));
        assert!(est.action_a_hits > 2600 && est.action_a_hits < 3000);
    }
}

#[test]
fn history_buffer_caps_at_configured_capacity() {
    let state_res = FollowActionRuntimeState::new(0, 12345, 2);
    assert!(state_res.is_ok());
    let Ok(mut state) = state_res else {
        return;
    };
    let spec = SceneFollowActionSpec::simple(0, 1, 1, FollowActionKind::Again);
    for _ in 0..5 {
        assert!(state.force_evaluate(&spec).is_ok());
    }
    assert_eq!(state.history().len(), 2);
    assert_eq!(state.total_transitions(), 5);
}
