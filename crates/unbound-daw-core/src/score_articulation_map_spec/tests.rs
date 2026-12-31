use super::{
    ActiveArticulationState, ArticulationEntry, ArticulationKind, ArticulationTag, ConflictKind,
    ConflictPolicy, ExclusionGroupSpec, ResetScope, SpecError, TriggerAction,
    default_orchestral_strings_map,
};

#[test]
fn test_default_map_passes_bidirectional_validation() {
    let spec = default_orchestral_strings_map();
    let result = spec.validate_bidirectional();
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.is_valid());
        assert_eq!(report.forward_count, 7);
        assert_eq!(report.reverse_index_count, 7);
    }
}

#[test]
fn test_bidirectional_lookup_consistency() {
    let spec = default_orchestral_strings_map();
    let legato_triggers = spec.triggers_for(&ArticulationTag::Legato);
    assert!(legato_triggers.is_ok());
    if let Ok(actions) = legato_triggers {
        assert_eq!(actions.len(), 1);
        let reverse = spec.resolve_unique_tag_for_trigger(&actions[0]);
        assert_eq!(reverse, Ok(ArticulationTag::Legato));
    }

    let pizz_action = TriggerAction::ProgramChange {
        program: 45,
        bank_msb: Some(0),
        bank_lsb: Some(0),
        channel: Some(0),
    };
    let tags = spec.lookup_tags_by_trigger(&pizz_action);
    assert_eq!(tags, vec![ArticulationTag::Pizzicato]);
}

#[test]
fn test_detect_trigger_collision_across_tags() {
    let mut spec = default_orchestral_strings_map();
    if let Some(entry) = spec.entries.get_mut(&ArticulationTag::Tremolo) {
        entry.triggers = vec![TriggerAction::Keyswitch {
            note: 25,
            velocity: 100,
            channel: None,
            latch: true,
        }];
    }
    let err = spec.validate_bidirectional();
    assert!(err.is_err());
    if let Err(SpecError::ValidationFailed(conflicts)) = err {
        assert!(
            conflicts
                .iter()
                .any(|item| item.kind == ConflictKind::TriggerCollisionAcrossTags)
        );
    }
}

#[test]
fn test_detect_group_kind_mismatch_and_range_violation() {
    let mut spec = default_orchestral_strings_map();
    if let Some(entry) = spec.entries.get_mut(&ArticulationTag::Staccato) {
        entry.kind = ArticulationKind::Direction;
        entry.triggers = vec![TriggerAction::Keyswitch {
            note: 60,
            velocity: 100,
            channel: None,
            latch: false,
        }];
    }
    let err = spec.validate_bidirectional();
    assert!(err.is_err());
    if let Err(SpecError::ValidationFailed(conflicts)) = err {
        assert!(
            conflicts
                .iter()
                .any(|item| item.kind == ConflictKind::GroupKindMismatch)
        );
        assert!(
            conflicts
                .iter()
                .any(|item| item.kind == ConflictKind::KeyswitchOutOfRange)
        );
    }
}

#[test]
fn test_detect_multiple_defaults_in_same_group() {
    let mut spec = default_orchestral_strings_map();
    if let Some(entry) = spec.entries.get_mut(&ArticulationTag::Legato) {
        entry.is_default = true;
    }
    let err = spec.validate_bidirectional();
    assert!(err.is_err());
    if let Err(SpecError::ValidationFailed(conflicts)) = err {
        assert!(
            conflicts
                .iter()
                .any(|item| item.kind == ConflictKind::MultipleDefaultsInGroup)
        );
    }
}

#[test]
fn test_resolve_direction_supersedes_without_mutating_input() {
    let spec = default_orchestral_strings_map();
    let initial = ActiveArticulationState::empty();

    let first = spec.resolve_note_articulations(
        &initial,
        &[ArticulationTag::Legato, ArticulationTag::Mute],
        ConflictPolicy::Reject,
    );
    assert!(first.is_ok());
    assert!(initial.is_empty());

    if let Ok(step1) = first {
        assert_eq!(step1.next_state.active_directions.len(), 2);
        let second = spec.resolve_note_articulations(
            &step1.next_state,
            &[ArticulationTag::Tremolo],
            ConflictPolicy::Reject,
        );
        assert!(second.is_ok());
        if let Ok(step2) = second {
            assert_eq!(step2.superseded_tags, vec![ArticulationTag::Legato]);
            assert!(!step2.pre_note_resets.is_empty());
            assert_eq!(
                step2.next_state.active_directions.get("technique_dir"),
                Some(&ArticulationTag::Tremolo)
            );
            assert_eq!(
                step2.next_state.active_directions.get("mute_dir"),
                Some(&ArticulationTag::Mute)
            );
            assert_eq!(
                step1.next_state.active_directions.get("technique_dir"),
                Some(&ArticulationTag::Legato)
            );
        }
    }
}

#[test]
fn test_resolve_attribute_conflict_reject_and_priority() {
    let spec = default_orchestral_strings_map();
    let initial = ActiveArticulationState::empty();

    let rejected = spec.resolve_note_articulations(
        &initial,
        &[ArticulationTag::Staccato, ArticulationTag::Pizzicato],
        ConflictPolicy::Reject,
    );
    assert!(matches!(
        rejected,
        Err(SpecError::MutualExclusionConflict { .. })
    ));

    let prioritized = spec.resolve_note_articulations(
        &initial,
        &[ArticulationTag::Staccato, ArticulationTag::Pizzicato],
        ConflictPolicy::PreferHighestPriority,
    );
    assert!(prioritized.is_ok());
    if let Ok(res) = prioritized {
        assert_eq!(res.applied_tags, vec![ArticulationTag::Pizzicato]);
        assert_eq!(res.discarded_conflicts, vec![ArticulationTag::Staccato]);
        assert!(!res.post_note_resets.is_empty());
        assert!(res.next_state.active_attributes.is_empty());
    }
}

#[test]
fn test_reset_plan_is_side_effect_free_and_idempotent() {
    let spec = default_orchestral_strings_map();
    let initial = ActiveArticulationState::empty();
    let step = spec.resolve_note_articulations(
        &initial,
        &[ArticulationTag::Legato, ArticulationTag::Mute],
        ConflictPolicy::Reject,
    );
    assert!(step.is_ok());
    if let Ok(res) = step {
        let single_plan = spec.compute_reset_plan(
            &res.next_state,
            ResetScope::SingleTag(ArticulationTag::Mute),
        );
        assert!(single_plan.is_ok());
        if let Ok(plan) = single_plan {
            assert_eq!(plan.cleared_tags, vec![ArticulationTag::Mute]);
            assert_eq!(plan.next_state.active_directions.len(), 1);
            assert_eq!(res.next_state.active_directions.len(), 2);

            let repeat_plan = spec.compute_reset_plan(
                &plan.next_state,
                ResetScope::SingleTag(ArticulationTag::Mute),
            );
            assert!(repeat_plan.is_ok());
            if let Ok(second_plan) = repeat_plan {
                assert!(second_plan.actions.is_empty());
                assert!(second_plan.cleared_tags.is_empty());
                assert_eq!(second_plan.next_state, plan.next_state);
            }
        }

        let full_plan = spec.compute_reset_plan(&res.next_state, ResetScope::FullMap);
        assert!(full_plan.is_ok());
        if let Ok(plan) = full_plan {
            assert!(plan.next_state.is_empty());
            assert!(plan.actions.len() >= 3);
            assert_eq!(res.next_state.active_directions.len(), 2);
        }
    }
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let spec = default_orchestral_strings_map();
    let err = spec.triggers_for(&ArticulationTag::BartokPizzicato);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.message_zh();
        assert!(msg.contains("未找到指定的演奏法标签"));
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn test_missing_reset_rule_for_direction_without_default_detected() {
    let mut spec = default_orchestral_strings_map();
    spec.global_reset_actions.clear();
    spec.groups.insert(
        "special_dir".to_owned(),
        ExclusionGroupSpec {
            group_id: "special_dir".to_owned(),
            label: "特殊方向组".to_owned(),
            kind: ArticulationKind::Direction,
            default_tag: None,
            allow_multiple_in_resolve: false,
        },
    );
    spec.entries.insert(
        ArticulationTag::SulPonticello,
        ArticulationEntry {
            tag: ArticulationTag::SulPonticello,
            display_name: "近琴马".to_owned(),
            kind: ArticulationKind::Direction,
            group_id: "special_dir".to_owned(),
            triggers: vec![TriggerAction::ControlChange {
                cc: 24,
                value: 127,
                channel: None,
            }],
            reset_actions: Vec::new(),
            is_default: false,
            priority: 15,
        },
    );
    let err = spec.validate_bidirectional();
    assert!(err.is_err());
    if let Err(SpecError::ValidationFailed(conflicts)) = err {
        assert!(
            conflicts
                .iter()
                .any(|item| item.kind == ConflictKind::MissingResetRuleForDirection)
        );
    }
}

#[test]
fn test_custom_tag_validation() {
    let valid = ArticulationTag::Custom("flautando".to_owned());
    let invalid = ArticulationTag::Custom("   ".to_owned());
    assert!(valid.is_valid());
    assert!(!invalid.is_valid());
    assert_eq!(valid.default_kind(), ArticulationKind::Attribute);
}
