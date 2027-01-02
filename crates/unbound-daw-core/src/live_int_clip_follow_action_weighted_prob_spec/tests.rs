use super::*;

fn sample_config() -> FollowActionClipConfig {
    FollowActionClipConfig {
        clip_slot: 1,
        scene_count: 6,
        trigger: FollowActionTriggerSpec {
            bars: 2,
            beats: 0,
            sixteenths: 0,
            mode: FollowActionLaunchMode::Linked,
            enabled: true,
        },
        branches: vec![
            WeightedFollowActionBranch {
                id: "next".to_string(),
                action: FollowActionKind::NextClip,
                weight: 60,
                enabled: true,
                exclusive_group: None,
            },
            WeightedFollowActionBranch {
                id: "prev".to_string(),
                action: FollowActionKind::PreviousClip,
                weight: 20,
                enabled: true,
                exclusive_group: None,
            },
            WeightedFollowActionBranch {
                id: "other".to_string(),
                action: FollowActionKind::OtherClip,
                weight: 20,
                enabled: true,
                exclusive_group: None,
            },
        ],
        exclusive_lock: false,
        cooldown_beats: 4,
        max_consecutive_repeats: Some(2),
    }
}

#[test]
fn validate_rejects_invalid_scene_and_slot_bounds() {
    let mut cfg = sample_config();
    cfg.scene_count = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(FollowActionError::InvalidSceneCount)
    );

    cfg.scene_count = 4;
    cfg.clip_slot = 4;
    assert_eq!(
        validate_config(&cfg),
        Err(FollowActionError::ClipSlotOutOfRange {
            slot: 4,
            scene_count: 4,
        })
    );
}

#[test]
fn validate_rejects_duplicate_ids_and_out_of_range_jump() {
    let mut cfg = sample_config();
    cfg.branches[1].id = "next".to_string();
    assert_eq!(
        validate_config(&cfg),
        Err(FollowActionError::DuplicateBranchId("next".to_string()))
    );

    cfg = sample_config();
    cfg.branches.push(WeightedFollowActionBranch {
        id: "bad_jump".to_string(),
        action: FollowActionKind::JumpToSlot(9),
        weight: 10,
        enabled: true,
        exclusive_group: None,
    });
    assert_eq!(
        validate_config(&cfg),
        Err(FollowActionError::InvalidTargetSlot {
            target: 9,
            scene_count: 6,
        })
    );
}

#[test]
fn normalize_weights_bps_sums_to_exact_ten_thousand() {
    let branches = vec![
        WeightedFollowActionBranch {
            id: "a".to_string(),
            action: FollowActionKind::NextClip,
            weight: 1,
            enabled: true,
            exclusive_group: None,
        },
        WeightedFollowActionBranch {
            id: "b".to_string(),
            action: FollowActionKind::PreviousClip,
            weight: 1,
            enabled: true,
            exclusive_group: None,
        },
        WeightedFollowActionBranch {
            id: "c".to_string(),
            action: FollowActionKind::FirstClip,
            weight: 1,
            enabled: true,
            exclusive_group: None,
        },
        WeightedFollowActionBranch {
            id: "disabled".to_string(),
            action: FollowActionKind::Stop,
            weight: 50,
            enabled: false,
            exclusive_group: None,
        },
    ];
    let normalized = normalize_weights_bps(&branches);
    assert!(normalized.is_ok());
    if let Ok(map) = normalized {
        assert_eq!(map.len(), 3);
        let sum: u32 = map.values().copied().sum();
        assert_eq!(sum, 10_000);
        assert_eq!(map.get("a"), Some(&3334));
        assert_eq!(map.get("b"), Some(&3333));
        assert_eq!(map.get("c"), Some(&3333));
        assert!(!map.contains_key("disabled"));
    }
}

#[test]
fn trigger_duration_checks_enabled_and_nonzero() {
    let disabled = FollowActionTriggerSpec {
        bars: 1,
        beats: 0,
        sixteenths: 0,
        mode: FollowActionLaunchMode::Unlinked,
        enabled: false,
    };
    assert_eq!(
        trigger_duration_sixteenths(&disabled),
        Err(FollowActionError::TriggerDisabled)
    );

    let zero = FollowActionTriggerSpec {
        bars: 0,
        beats: 0,
        sixteenths: 0,
        mode: FollowActionLaunchMode::Linked,
        enabled: true,
    };
    assert_eq!(
        trigger_duration_sixteenths(&zero),
        Err(FollowActionError::InvalidTriggerDuration)
    );

    let valid = FollowActionTriggerSpec {
        bars: 2,
        beats: 1,
        sixteenths: 3,
        mode: FollowActionLaunchMode::Unlinked,
        enabled: true,
    };
    assert_eq!(trigger_duration_sixteenths(&valid), Ok(39));
}

#[test]
fn resolve_target_slot_covers_all_modes() {
    assert_eq!(
        resolve_target_slot(&FollowActionKind::NoAction, 2, 5, 7),
        Ok(None)
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::Stop, 2, 5, 7),
        Ok(None)
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::PlayAgain, 2, 5, 7),
        Ok(Some(2))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::PreviousClip, 0, 5, 7),
        Ok(Some(4))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::NextClip, 4, 5, 7),
        Ok(Some(0))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::FirstClip, 3, 5, 7),
        Ok(Some(0))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::LastClip, 1, 5, 7),
        Ok(Some(4))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::AnyClip, 1, 5, 7),
        Ok(Some(2))
    );
    assert_eq!(
        resolve_target_slot(&FollowActionKind::OtherClip, 0, 1, 0),
        Ok(None)
    );
    let other = resolve_target_slot(&FollowActionKind::OtherClip, 2, 5, 3);
    assert!(matches!(other, Ok(Some(slot)) if slot != 2 && slot < 5));
    assert_eq!(
        resolve_target_slot(&FollowActionKind::JumpToSlot(3), 1, 5, 0),
        Ok(Some(3))
    );
}

#[test]
fn weighted_selection_is_deterministic_and_respects_distribution() {
    let cfg = sample_config();
    let mut state_a = FollowActionRuntimeState::new(1, 42);
    let mut state_b = FollowActionRuntimeState::new(1, 42);

    let mut beat = 0_u64;
    for _ in 0..300 {
        let dec_a = select_weighted_branch(&cfg, &mut state_a, beat);
        let dec_b = select_weighted_branch(&cfg, &mut state_b, beat);
        assert_eq!(dec_a, dec_b);
        beat = beat.saturating_add(4);
    }

    assert_eq!(state_a.total_transitions, 300);
    let next_hits = state_a.action_hit_counts.get("next").copied().unwrap_or(0);
    let prev_hits = state_a.action_hit_counts.get("prev").copied().unwrap_or(0);
    let other_hits = state_a.action_hit_counts.get("other").copied().unwrap_or(0);
    assert_eq!(next_hits + prev_hits + other_hits, 300);
    assert!(next_hits > prev_hits);
    assert!(next_hits > other_hits);
}

#[test]
fn cooldown_and_exclusive_group_lock_and_preempt() {
    let cfg = FollowActionClipConfig {
        clip_slot: 0,
        scene_count: 4,
        trigger: FollowActionTriggerSpec {
            bars: 1,
            beats: 0,
            sixteenths: 0,
            mode: FollowActionLaunchMode::Linked,
            enabled: true,
        },
        branches: vec![WeightedFollowActionBranch {
            id: "solo".to_string(),
            action: FollowActionKind::JumpToSlot(2),
            weight: 100,
            enabled: true,
            exclusive_group: Some(7),
        }],
        exclusive_lock: true,
        cooldown_beats: 8,
        max_consecutive_repeats: None,
    };

    let mut state = FollowActionRuntimeState::new(0, 99);
    let first = select_weighted_branch(&cfg, &mut state, 0);
    assert!(matches!(first, Ok(ref d) if d.target_slot == Some(2) && !d.exclusive_preempted));

    let too_soon = select_weighted_branch(&cfg, &mut state, 4);
    assert_eq!(
        too_soon,
        Err(FollowActionError::CooldownActive {
            current_beat: 4,
            ready_beat: 8,
        })
    );

    let blocked = select_weighted_branch(&cfg, &mut state, 8);
    assert_eq!(blocked, Err(FollowActionError::ExclusiveGroupBlocked(7)));

    assert!(release_exclusive_group(&mut state, 7));
    assert!(!release_exclusive_group(&mut state, 7));

    let mut preempt_cfg = cfg;
    preempt_cfg.exclusive_lock = false;
    state.active_exclusive_groups.insert(7);
    let preempted = select_weighted_branch(&preempt_cfg, &mut state, 16);
    assert!(matches!(preempted, Ok(ref d) if d.exclusive_preempted));
}

#[test]
fn max_consecutive_repeats_switches_to_alternate_branch() {
    let cfg = FollowActionClipConfig {
        clip_slot: 0,
        scene_count: 3,
        trigger: FollowActionTriggerSpec {
            bars: 1,
            beats: 0,
            sixteenths: 0,
            mode: FollowActionLaunchMode::Linked,
            enabled: true,
        },
        branches: vec![
            WeightedFollowActionBranch {
                id: "repeat_zero".to_string(),
                action: FollowActionKind::JumpToSlot(0),
                weight: 999,
                enabled: true,
                exclusive_group: None,
            },
            WeightedFollowActionBranch {
                id: "escape_one".to_string(),
                action: FollowActionKind::JumpToSlot(1),
                weight: 1,
                enabled: true,
                exclusive_group: None,
            },
        ],
        exclusive_lock: false,
        cooldown_beats: 0,
        max_consecutive_repeats: Some(1),
    };

    let mut state = FollowActionRuntimeState::new(0, 123);
    state.last_target_slot = Some(0);
    state.consecutive_same_target = 1;
    let dec = select_weighted_branch(&cfg, &mut state, 4);
    assert!(
        matches!(dec, Ok(ref d) if d.selected_branch_id == "escape_one" && d.target_slot == Some(1))
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = FollowActionError::ZeroTotalWeight;
    assert_eq!(err.to_string(), "可用后续动作分支的总权重必须大于零");
    let err2 = FollowActionError::ExclusiveGroupBlocked(3);
    assert!(err2.to_string().contains("排他跳转组 3"));
}
