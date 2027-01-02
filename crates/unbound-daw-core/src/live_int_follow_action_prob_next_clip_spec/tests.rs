use super::{
    FollowActionDuration, FollowActionEngine, FollowActionError, FollowActionKind,
    FollowActionOutcome, FollowActionSpec, FollowActionTriggerMode, SelectedBranch,
    evaluate_trigger,
};

#[test]
fn duration_converts_bars_beats_sixteenths() {
    let duration = match FollowActionDuration::new(2, 1, 2) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(duration.to_sixteenths(4), Ok(38));
    assert_eq!(duration.to_sixteenths(3), Ok(30));
    assert!(FollowActionDuration::new(0, 0, 0).is_err());
    assert!(FollowActionDuration::new(1, 16, 0).is_err());
    assert!(FollowActionDuration::new(1, 0, 4).is_err());
    assert!(duration.to_sixteenths(0).is_err());
}

#[test]
fn evaluate_trigger_tracks_overshoot() {
    let not_yet = match evaluate_trigger(0, 12, 16) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(!not_yet.triggered);
    assert_eq!(not_yet.elapsed_sixteenths, 12);
    assert_eq!(not_yet.overshoot_sixteenths, 0);

    let fired = match evaluate_trigger(12, 7, 16) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(fired.triggered);
    assert_eq!(fired.elapsed_sixteenths, 19);
    assert_eq!(fired.overshoot_sixteenths, 3);
}

#[test]
fn dual_action_weight_validation_and_normalization() {
    let invalid_weight = FollowActionSpec::new(
        FollowActionKind::Next,
        1001,
        FollowActionKind::Stop,
        0,
        FollowActionTriggerMode::LinkedClipEnd,
        "主歌",
        true,
    );
    assert!(matches!(
        invalid_weight,
        Err(FollowActionError::InvalidWeight {
            field: "chance_a",
            value: 1001
        })
    ));

    let zero_sum = FollowActionSpec::new(
        FollowActionKind::Next,
        0,
        FollowActionKind::Stop,
        0,
        FollowActionTriggerMode::LinkedClipEnd,
        "主歌",
        true,
    );
    assert_eq!(zero_sum, Err(FollowActionError::ZeroProbabilityWeight));

    let spec = match FollowActionSpec::new(
        FollowActionKind::Next,
        3,
        FollowActionKind::Other,
        1,
        FollowActionTriggerMode::LinkedClipEnd,
        "主歌",
        true,
    ) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(spec.normalized_permille(), Ok((750, 250)));
}

#[test]
fn dual_action_probability_selection_distribution() {
    let spec = match FollowActionSpec::new(
        FollowActionKind::Next,
        750,
        FollowActionKind::Stop,
        250,
        FollowActionTriggerMode::LinkedClipEnd,
        "鼓组",
        true,
    ) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let mut count_a = 0usize;
    let mut count_b = 0usize;
    for seed in 0..400u64 {
        match spec.select_branch(seed) {
            Ok((SelectedBranch::ActionA, FollowActionKind::Next)) => count_a += 1,
            Ok((SelectedBranch::ActionB, FollowActionKind::Stop)) => count_b += 1,
            Ok(other) => return assert_eq!(format!("{other:?}"), ""),
            Err(err) => return assert_eq!(err.to_string(), ""),
        }
    }
    assert!(count_a > 240 && count_a < 360);
    assert_eq!(count_a + count_b, 400);
}

#[test]
fn group_next_previous_wrap_and_no_wrap() {
    let mut engine = match FollowActionEngine::new(4, 42) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    for idx in [1usize, 3, 5] {
        assert!(
            engine
                .register_clip(idx, format!("clip_{idx}"), 16, "副歌", None)
                .is_ok()
        );
    }

    assert_eq!(
        engine.resolve_action_target(1, "副歌", FollowActionKind::Next, true, 1),
        Ok(FollowActionOutcome::LaunchClip {
            from_slot: 1,
            target_slot: 3,
            wrapped: false,
        })
    );
    assert_eq!(
        engine.resolve_action_target(5, "副歌", FollowActionKind::Next, true, 1),
        Ok(FollowActionOutcome::LaunchClip {
            from_slot: 5,
            target_slot: 1,
            wrapped: true,
        })
    );
    assert_eq!(
        engine.resolve_action_target(5, "副歌", FollowActionKind::Next, false, 1),
        Ok(FollowActionOutcome::StopTrack { from_slot: 5 })
    );
    assert_eq!(
        engine.resolve_action_target(1, "副歌", FollowActionKind::Previous, true, 1),
        Ok(FollowActionOutcome::LaunchClip {
            from_slot: 1,
            target_slot: 5,
            wrapped: true,
        })
    );
    assert_eq!(
        engine.resolve_action_target(1, "副歌", FollowActionKind::Previous, false, 1),
        Ok(FollowActionOutcome::StopTrack { from_slot: 1 })
    );
    assert_eq!(
        engine.resolve_action_target(3, "副歌", FollowActionKind::First, true, 1),
        Ok(FollowActionOutcome::LaunchClip {
            from_slot: 3,
            target_slot: 1,
            wrapped: false,
        })
    );
    assert_eq!(
        engine.resolve_action_target(3, "副歌", FollowActionKind::Last, true, 1),
        Ok(FollowActionOutcome::LaunchClip {
            from_slot: 3,
            target_slot: 5,
            wrapped: false,
        })
    );
}

#[test]
fn group_random_any_other_and_empty_error() {
    let mut engine = match FollowActionEngine::new(4, 99) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(engine.register_clip(0, "solo", 16, "独奏", None).is_ok());
    assert_eq!(
        engine.resolve_action_target(0, "独奏", FollowActionKind::Other, true, 7),
        Err(FollowActionError::NoOtherClipInGroup {
            group: "独奏".to_owned(),
            current_slot: 0,
        })
    );

    assert!(engine.register_clip(1, "bass_a", 16, "低音", None).is_ok());
    assert!(engine.register_clip(2, "bass_b", 16, "低音", None).is_ok());
    assert!(engine.register_clip(3, "bass_c", 16, "低音", None).is_ok());
    assert!(engine.set_slot_occupied(2, false).is_ok());

    for seed in 0..32u64 {
        let other = engine.resolve_action_target(1, "低音", FollowActionKind::Other, true, seed);
        assert_eq!(
            other,
            Ok(FollowActionOutcome::LaunchClip {
                from_slot: 1,
                target_slot: 3,
                wrapped: false,
            })
        );
    }

    let any = engine.resolve_action_target(1, "低音", FollowActionKind::Any, true, 11);
    assert!(matches!(
        any,
        Ok(FollowActionOutcome::LaunchClip {
            target_slot: 1 | 3,
            ..
        })
    ));

    let jump_empty =
        engine.resolve_action_target(1, "低音", FollowActionKind::JumpToIndex(2), true, 11);
    assert!(matches!(
        jump_empty,
        Err(FollowActionError::TargetSlotNotInGroup { .. })
    ));
}

#[test]
fn engine_step_triggers_on_bar_count_and_preserves_overshoot() {
    let mut engine = match FollowActionEngine::new(4, 12345) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let one_bar = match FollowActionDuration::bars_only(1) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let spec_a = match FollowActionSpec::new(
        FollowActionKind::Next,
        1000,
        FollowActionKind::Stop,
        0,
        FollowActionTriggerMode::FixedDuration(one_bar),
        "主循环",
        true,
    ) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let spec_b = match FollowActionSpec::new(
        FollowActionKind::Stop,
        1000,
        FollowActionKind::NoAction,
        0,
        FollowActionTriggerMode::LinkedClipEnd,
        "主循环",
        true,
    ) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert!(
        engine
            .register_clip(0, "clip_a", 32, "主循环", Some(spec_a))
            .is_ok()
    );
    assert!(
        engine
            .register_clip(1, "clip_b", 16, "主循环", Some(spec_b))
            .is_ok()
    );
    assert!(engine.launch_slot(0).is_ok());

    assert_eq!(engine.step_sixteenths(10), Ok(None));
    assert_eq!(engine.elapsed_sixteenths(), 10);

    let first_event = match engine.step_sixteenths(8) {
        Ok(Some(rec)) => rec,
        other => return assert_eq!(format!("{other:?}"), ""),
    };
    assert_eq!(first_event.sequence, 1);
    assert_eq!(first_event.from_slot, 0);
    assert_eq!(
        first_event.outcome,
        FollowActionOutcome::LaunchClip {
            from_slot: 0,
            target_slot: 1,
            wrapped: false,
        }
    );
    assert_eq!(engine.active_slot(), Some(1));
    assert_eq!(engine.elapsed_sixteenths(), 2);

    let second_event = match engine.step_sixteenths(14) {
        Ok(Some(rec)) => rec,
        other => return assert_eq!(format!("{other:?}"), ""),
    };
    assert_eq!(second_event.sequence, 2);
    assert_eq!(
        second_event.outcome,
        FollowActionOutcome::StopTrack { from_slot: 1 }
    );
    assert_eq!(engine.active_slot(), None);
    assert_eq!(engine.elapsed_sixteenths(), 0);
    assert_eq!(engine.history().len(), 2);

    let summary = engine.summary();
    assert_eq!(summary.clip_count, 2);
    assert_eq!(summary.occupied_clip_count, 2);
    assert_eq!(summary.group_count, 1);
    assert_eq!(summary.trigger_count, 2);
}

#[test]
fn error_messages_are_chinese() {
    let err = FollowActionError::ZeroProbabilityWeight;
    assert_eq!(err.to_string(), "双动作概率权重之和不能为零");
    let err2 = FollowActionError::InvalidBeatsPerBar { value: 0 };
    assert!(err2.to_string().contains("每小节拍数无效"));
    assert_eq!(FollowActionEngine::default_group_name(), "默认组");
}

#[test]
fn disabled_trigger_never_fires() {
    let mut engine = match FollowActionEngine::new(4, 7) {
        Ok(val) => val,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let spec =
        match FollowActionSpec::single(FollowActionKind::Stop, FollowActionTriggerMode::Disabled) {
            Ok(val) => val,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
    assert!(
        engine
            .register_clip(
                0,
                "pad",
                16,
                FollowActionEngine::default_group_name(),
                Some(spec)
            )
            .is_ok()
    );
    assert!(engine.launch_slot(0).is_ok());
    assert_eq!(engine.step_sixteenths(64), Ok(None));
    assert_eq!(engine.active_slot(), Some(0));
    assert_eq!(engine.elapsed_sixteenths(), 64);
    assert_eq!(engine.trigger_count(), 0);
}
