use super::{
    ClipFollowActionRule, ClipSlotSpec, ClipSlotState, FallbackPolicy, FallbackReason,
    FollowActionKind, FollowActionScheduler, FollowActionSpecError, QuantizeGrid, ResolvedTarget,
    TimeSignature, align_tick_to_quantize, validate_rule,
};

fn build_sample_scheduler() -> Result<FollowActionScheduler, FollowActionSpecError> {
    let sig = TimeSignature::new(4, 4, 480)?;
    let mut sched = FollowActionScheduler::new(sig)?;
    sched.set_slots(vec![
        ClipSlotSpec {
            slot_index: 0,
            state: ClipSlotState::Occupied {
                clip_id: String::from("clip-a"),
                muted: false,
                locked: false,
            },
        },
        ClipSlotSpec {
            slot_index: 1,
            state: ClipSlotState::Empty,
        },
        ClipSlotSpec {
            slot_index: 2,
            state: ClipSlotState::Occupied {
                clip_id: String::from("clip-b"),
                muted: true,
                locked: false,
            },
        },
        ClipSlotSpec {
            slot_index: 3,
            state: ClipSlotState::Occupied {
                clip_id: String::from("clip-c"),
                muted: false,
                locked: true,
            },
        },
        ClipSlotSpec {
            slot_index: 4,
            state: ClipSlotState::Occupied {
                clip_id: String::from("clip-d"),
                muted: false,
                locked: false,
            },
        },
    ])?;
    Ok(sched)
}

#[test]
fn time_signature_and_quantize_step_calculation() -> Result<(), FollowActionSpecError> {
    let sig_4_4 = TimeSignature::new(4, 4, 480)?;
    assert_eq!(sig_4_4.ticks_per_beat()?, 480);
    assert_eq!(sig_4_4.ticks_per_bar()?, 1920);
    assert_eq!(QuantizeGrid::Immediate.step_ticks(&sig_4_4)?, 0);
    assert_eq!(QuantizeGrid::Beat1.step_ticks(&sig_4_4)?, 480);
    assert_eq!(QuantizeGrid::Beat2.step_ticks(&sig_4_4)?, 960);
    assert_eq!(QuantizeGrid::Bar1.step_ticks(&sig_4_4)?, 1920);
    assert_eq!(QuantizeGrid::Bar2.step_ticks(&sig_4_4)?, 3840);
    assert_eq!(QuantizeGrid::Bar4.step_ticks(&sig_4_4)?, 7680);
    assert_eq!(QuantizeGrid::Bar8.step_ticks(&sig_4_4)?, 15360);

    let sig_3_8 = TimeSignature::new(3, 8, 480)?;
    assert_eq!(sig_3_8.ticks_per_beat()?, 240);
    assert_eq!(sig_3_8.ticks_per_bar()?, 720);
    assert_eq!(QuantizeGrid::Bar1.label_zh(), "一小节量化");
    Ok(())
}

#[test]
fn align_tick_boundary_and_ceiling() -> Result<(), FollowActionSpecError> {
    let sig = TimeSignature::new(4, 4, 480)?;
    assert_eq!(
        align_tick_to_quantize(1234, QuantizeGrid::Immediate, &sig)?,
        1234
    );
    assert_eq!(
        align_tick_to_quantize(1920, QuantizeGrid::Bar1, &sig)?,
        1920
    );
    assert_eq!(
        align_tick_to_quantize(1921, QuantizeGrid::Bar1, &sig)?,
        3840
    );
    assert_eq!(align_tick_to_quantize(500, QuantizeGrid::Beat1, &sig)?, 960);
    assert_eq!(
        align_tick_to_quantize(3841, QuantizeGrid::Bar2, &sig)?,
        7680
    );
    assert_eq!(align_tick_to_quantize(0, QuantizeGrid::Bar4, &sig)?, 0);
    Ok(())
}

#[test]
fn invalid_time_signature_and_rule_errors_in_chinese() {
    let err_num = TimeSignature::new(0, 4, 480);
    assert!(matches!(
        err_num,
        Err(FollowActionSpecError::InvalidTimeSignature(_))
    ));
    if let Err(err) = err_num {
        assert!(err.to_string().contains("无效拍号配置"));
    }

    let err_den = TimeSignature::new(4, 3, 480);
    assert!(matches!(
        err_den,
        Err(FollowActionSpecError::InvalidTimeSignature(_))
    ));

    let bad_rule = ClipFollowActionRule {
        clip_id: String::from("   "),
        trigger_loop_count: 1,
        clip_length_ticks: 1920,
        quantize: QuantizeGrid::Bar1,
        primary_action: FollowActionKind::NextSlot,
        fallback_action: None,
        fallback_policy: FallbackPolicy::StopOnInvalid,
        chance_permille: 1000,
        enabled: true,
    };
    assert!(matches!(
        validate_rule(&bad_rule),
        Err(FollowActionSpecError::InvalidClipId(_))
    ));

    let bad_chance = ClipFollowActionRule {
        clip_id: String::from("clip-a"),
        trigger_loop_count: 1,
        clip_length_ticks: 1920,
        quantize: QuantizeGrid::Bar1,
        primary_action: FollowActionKind::NextSlot,
        fallback_action: None,
        fallback_policy: FallbackPolicy::StopOnInvalid,
        chance_permille: 1001,
        enabled: true,
    };
    assert!(matches!(
        validate_rule(&bad_chance),
        Err(FollowActionSpecError::InvalidChancePermille(_))
    ));
}

#[test]
fn loop_count_trigger_idempotence_and_quantize_offset() -> Result<(), FollowActionSpecError> {
    let mut sched = build_sample_scheduler()?;
    sched.register_rule(ClipFollowActionRule {
        clip_id: String::from("clip-a"),
        trigger_loop_count: 3,
        clip_length_ticks: 1000,
        quantize: QuantizeGrid::Bar1,
        primary_action: FollowActionKind::JumpToSlot { slot_index: 4 },
        fallback_action: None,
        fallback_policy: FallbackPolicy::StopOnInvalid,
        chance_permille: 1000,
        enabled: true,
    })?;
    sched.start_clip("clip-a", 0, 0)?;

    let early = sched.advance_loop_completion("clip-a", 2, 2000, 0, 0)?;
    assert!(early.is_none());

    let fired = sched.advance_loop_completion("clip-a", 3, 3000, 0, 0)?;
    assert!(fired.is_some());
    if let Some(decision) = fired {
        assert_eq!(decision.scheduled_fire_tick, 3840);
        assert_eq!(decision.quantization_offset_ticks, 840);
        assert!(!decision.used_fallback);
        assert_eq!(
            decision.resolved_target,
            ResolvedTarget::LaunchSlot {
                slot_index: 4,
                clip_id: String::from("clip-d"),
            }
        );
    }

    let dup = sched.advance_loop_completion("clip-a", 3, 3000, 0, 0)?;
    assert!(dup.is_none());
    assert_eq!(sched.audit_log().len(), 1);
    Ok(())
}

#[test]
fn fallback_reasons_and_policies() -> Result<(), FollowActionSpecError> {
    let sched = build_sample_scheduler()?;

    let rule_empty = ClipFollowActionRule {
        clip_id: String::from("clip-a"),
        trigger_loop_count: 1,
        clip_length_ticks: 1920,
        quantize: QuantizeGrid::Bar1,
        primary_action: FollowActionKind::JumpToSlot { slot_index: 1 },
        fallback_action: None,
        fallback_policy: FallbackPolicy::NextOccupiedOrStop,
        chance_permille: 1000,
        enabled: true,
    };
    let dec_empty = sched.evaluate_action(&rule_empty, 0, 1, 1920, 0, 0)?;
    assert!(dec_empty.used_fallback);
    assert_eq!(
        dec_empty.fallback_reason,
        Some(FallbackReason::TargetSlotEmpty)
    );
    assert_eq!(
        dec_empty.resolved_target,
        ResolvedTarget::LaunchSlot {
            slot_index: 4,
            clip_id: String::from("clip-d"),
        }
    );

    let rule_muted = ClipFollowActionRule {
        primary_action: FollowActionKind::JumpToSlot { slot_index: 2 },
        fallback_policy: FallbackPolicy::PlayAgainOnInvalid,
        ..rule_empty.clone()
    };
    let dec_muted = sched.evaluate_action(&rule_muted, 0, 1, 1920, 0, 0)?;
    assert_eq!(
        dec_muted.fallback_reason,
        Some(FallbackReason::TargetSlotMuted)
    );
    assert_eq!(
        dec_muted.resolved_target,
        ResolvedTarget::ReplayCurrent { slot_index: 0 }
    );

    let rule_locked = ClipFollowActionRule {
        primary_action: FollowActionKind::JumpToSlot { slot_index: 3 },
        fallback_policy: FallbackPolicy::StopOnInvalid,
        ..rule_empty.clone()
    };
    let dec_locked = sched.evaluate_action(&rule_locked, 0, 1, 1920, 0, 0)?;
    assert_eq!(
        dec_locked.fallback_reason,
        Some(FallbackReason::TargetSlotLocked)
    );
    assert_eq!(dec_locked.resolved_target, ResolvedTarget::Stop);

    let rule_oob = ClipFollowActionRule {
        primary_action: FollowActionKind::JumpToSlot { slot_index: 99 },
        fallback_policy: FallbackPolicy::PreviousOccupiedOrStop,
        ..rule_empty
    };
    let dec_oob = sched.evaluate_action(&rule_oob, 4, 1, 1920, 0, 0)?;
    assert_eq!(
        dec_oob.fallback_reason,
        Some(FallbackReason::TargetOutOfRange)
    );
    assert_eq!(
        dec_oob.resolved_target,
        ResolvedTarget::LaunchSlot {
            slot_index: 0,
            clip_id: String::from("clip-a"),
        }
    );
    Ok(())
}

#[test]
fn chance_selection_and_cancel_pending() -> Result<(), FollowActionSpecError> {
    let mut sched = build_sample_scheduler()?;
    sched.register_rule(ClipFollowActionRule {
        clip_id: String::from("clip-a"),
        trigger_loop_count: 1,
        clip_length_ticks: 1920,
        quantize: QuantizeGrid::Beat1,
        primary_action: FollowActionKind::JumpToSlot { slot_index: 4 },
        fallback_action: Some(FollowActionKind::Stop),
        fallback_policy: FallbackPolicy::StopOnInvalid,
        chance_permille: 400,
        enabled: true,
    })?;
    sched.start_clip("clip-a", 0, 0)?;

    let dec = sched.advance_loop_completion("clip-a", 1, 1920, 750, 0)?;
    assert!(dec.is_some());
    if let Some(d) = dec {
        assert!(d.used_fallback);
        assert_eq!(d.selected_action, FollowActionKind::Stop);
        assert_eq!(d.resolved_target, ResolvedTarget::Stop);
        assert_eq!(
            d.fallback_reason,
            Some(FallbackReason::SecondaryChanceSelected)
        );
    }

    let had_armed = sched.cancel_pending("clip-a")?;
    assert!(had_armed);
    let after_cancel = sched.advance_loop_completion("clip-a", 2, 3840, 100, 0)?;
    assert!(after_cancel.is_none());
    Ok(())
}

#[test]
fn random_other_and_nearest_fallback() -> Result<(), FollowActionSpecError> {
    let sched = build_sample_scheduler()?;
    let (rand_target, rand_reason) = sched.resolve_target(FollowActionKind::RandomOther, 0, 7);
    assert!(rand_reason.is_none());
    assert_eq!(
        rand_target,
        ResolvedTarget::LaunchSlot {
            slot_index: 4,
            clip_id: String::from("clip-d"),
        }
    );

    let (near_target, near_reason, used_fb) = sched.apply_fallback_policy(
        FallbackPolicy::NearestOccupiedOrStop,
        2,
        FallbackReason::TargetSlotEmpty,
    );
    assert!(used_fb);
    assert_eq!(near_reason, FallbackReason::TargetSlotEmpty);
    assert_eq!(
        near_target,
        ResolvedTarget::LaunchSlot {
            slot_index: 0,
            clip_id: String::from("clip-a"),
        }
    );
    Ok(())
}
