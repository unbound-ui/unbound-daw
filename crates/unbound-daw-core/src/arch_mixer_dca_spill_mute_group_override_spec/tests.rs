use super::{
    ChannelMuteSafePolicy, MixerMuteOverrideStateMachine, OverrideLayer, OverrideSpecError,
    SpillMode, TransitionReason,
};

fn build_fixture() -> Result<MixerMuteOverrideStateMachine, OverrideSpecError> {
    let mut sm = MixerMuteOverrideStateMachine::new();
    sm.register_channel(1, "主唱话筒", ChannelMuteSafePolicy::None)?;
    sm.register_channel(
        2,
        "主持人话筒",
        ChannelMuteSafePolicy::FullSafeExceptEmergency,
    )?;
    sm.register_channel(3, "伴奏立体声", ChannelMuteSafePolicy::IgnoreMuteGroups)?;
    sm.register_channel(4, "鼓组总线", ChannelMuteSafePolicy::IgnoreDcaGroups)?;
    sm.register_mute_group(10, "乐队静音组")?;
    sm.register_dca_group(20, "节奏编组")?;
    sm.assign_channel_to_mute_group(1, 10)?;
    sm.assign_channel_to_mute_group(2, 10)?;
    sm.assign_channel_to_mute_group(3, 10)?;
    sm.assign_channel_to_dca_group(1, 20)?;
    sm.assign_channel_to_dca_group(4, 20)?;
    Ok(sm)
}

#[test]
fn layer_priority_ordering_and_labels() {
    assert!(OverrideLayer::ManualChannel.priority() < OverrideLayer::MuteGroup.priority());
    assert!(OverrideLayer::MuteGroup.priority() < OverrideLayer::DcaGroup.priority());
    assert!(OverrideLayer::DcaGroup.priority() < OverrideLayer::SpillOverride.priority());
    assert!(OverrideLayer::SpillOverride.priority() < OverrideLayer::HardMuteEmergency.priority());
    assert_eq!(OverrideLayer::HardMuteEmergency.label_zh(), "紧急硬静音");
    assert_eq!(
        ChannelMuteSafePolicy::FullSafeExceptEmergency.label_zh(),
        "全安全隔离（紧急硬静音除外）"
    );
}

#[test]
fn registration_validation_and_duplicate_errors() {
    let mut sm = MixerMuteOverrideStateMachine::with_limits(2, 4, 8);
    assert_eq!(
        sm.register_channel(1, "   ", ChannelMuteSafePolicy::None),
        Err(OverrideSpecError::InvalidName("   ".to_owned()))
    );
    assert!(
        sm.register_channel(1, "通道一", ChannelMuteSafePolicy::None)
            .is_ok()
    );
    assert_eq!(
        sm.register_channel(1, "重复", ChannelMuteSafePolicy::None),
        Err(OverrideSpecError::DuplicateChannel(1))
    );
    assert!(
        sm.register_channel(2, "通道二", ChannelMuteSafePolicy::None)
            .is_ok()
    );
    assert!(matches!(
        sm.register_channel(3, "超限", ChannelMuteSafePolicy::None),
        Err(OverrideSpecError::CapacityExceeded { .. })
    ));
    let err = OverrideSpecError::UnknownChannel(99);
    assert!(err.to_string().contains("未找到通道编号 99"));
}

#[test]
fn precedence_and_mute_safe_suppression() -> Result<(), OverrideSpecError> {
    let mut sm = build_fixture()?;
    sm.set_manual_mute(1, true)?;
    sm.set_mute_group_muted(10, true)?;

    let ch1 = sm.evaluate_channel(1)?;
    assert!(ch1.effective_muted);
    assert_eq!(ch1.winning_layer, Some(OverrideLayer::MuteGroup));

    let ch2 = sm.evaluate_channel(2)?;
    assert!(!ch2.effective_muted);
    assert!(ch2.suppressed_by_safe.contains(&OverrideLayer::MuteGroup));

    let ch3 = sm.evaluate_channel(3)?;
    assert!(!ch3.effective_muted);
    assert!(ch3.suppressed_by_safe.contains(&OverrideLayer::MuteGroup));

    sm.set_dca_group_muted(20, true)?;
    let ch1_after_dca = sm.evaluate_channel(1)?;
    assert_eq!(ch1_after_dca.winning_layer, Some(OverrideLayer::DcaGroup));

    let ch4_after_dca = sm.evaluate_channel(4)?;
    assert!(!ch4_after_dca.effective_muted);
    assert!(
        ch4_after_dca
            .suppressed_by_safe
            .contains(&OverrideLayer::DcaGroup)
    );
    Ok(())
}

#[test]
fn emergency_hard_mute_overrides_full_safe_and_blocks_restore() -> Result<(), OverrideSpecError> {
    let mut sm = build_fixture()?;
    sm.snapshot_channel_state(2, OverrideLayer::ManualChannel)?;
    sm.set_hard_mute(2, true)?;

    let decision = sm.evaluate_channel(2)?;
    assert!(decision.effective_muted);
    assert_eq!(
        decision.winning_layer,
        Some(OverrideLayer::HardMuteEmergency)
    );
    assert_eq!(
        sm.restore_channel_last(2),
        Err(OverrideSpecError::EmergencyLockActive(2))
    );

    sm.set_hard_mute(2, false)?;
    let restored = sm.restore_channel_last(2)?;
    assert!(!restored.effective_muted);
    Ok(())
}

#[test]
fn exclusive_spill_engage_and_linked_restore() -> Result<(), OverrideSpecError> {
    let mut sm = build_fixture()?;
    sm.set_manual_mute(3, true)?;
    sm.set_hard_mute(1, true)?;
    sm.engage_dca_spill(20, SpillMode::ExclusiveSoloLike)?;

    assert_eq!(
        sm.engage_dca_spill(20, SpillMode::Additive),
        Err(OverrideSpecError::SpillAlreadyActive(20))
    );

    assert!(sm.evaluate_channel(1)?.effective_muted);
    assert_eq!(
        sm.evaluate_channel(1)?.winning_layer,
        Some(OverrideLayer::HardMuteEmergency)
    );
    assert!(!sm.evaluate_channel(2)?.effective_muted);
    assert!(
        sm.evaluate_channel(2)?
            .suppressed_by_safe
            .contains(&OverrideLayer::SpillOverride)
    );
    assert_eq!(
        sm.evaluate_channel(3)?.winning_layer,
        Some(OverrideLayer::SpillOverride)
    );
    assert!(!sm.evaluate_channel(4)?.effective_muted);

    let report = sm.release_dca_spill()?;
    assert!(report.restored_channels.contains(&3));
    assert!(report.skipped_safe_channels.contains(&2));
    assert!(sm.channel(3).is_some_and(|ch| ch.manual_muted));
    assert!(sm.active_spill().is_none());
    assert_eq!(
        sm.release_dca_spill(),
        Err(OverrideSpecError::NoActiveSpill)
    );
    Ok(())
}

#[test]
fn additive_spill_and_audit_log_tracking() -> Result<(), OverrideSpecError> {
    let mut sm = build_fixture()?;
    assert_eq!(sm.channel_count(), 4);
    assert!(sm.muted_channel_ids().is_empty());

    sm.engage_dca_spill(20, SpillMode::Additive)?;
    assert!(sm.muted_channel_ids().is_empty());
    assert_eq!(
        sm.engage_dca_spill(20, SpillMode::Inactive),
        Err(OverrideSpecError::InvalidSpillMode)
    );
    let _ = sm.release_dca_spill()?;

    sm.set_mute_group_muted(10, true)?;
    assert_eq!(sm.muted_channel_ids().len(), 1);
    assert!(sm.audit_log().iter().any(|entry| {
        entry.channel_id == 1
            && entry.new_muted
            && entry.reason == TransitionReason::MuteGroupToggle
    }));

    sm.set_channel_safe_policy(1, ChannelMuteSafePolicy::IgnoreMuteGroups)?;
    assert!(sm.muted_channel_ids().is_empty());
    let _ = sm.recompute_all(TransitionReason::BatchRecall);
    assert!(sm.epoch() > 0);
    Ok(())
}

#[test]
fn restore_stack_depth_bound_and_empty_error() -> Result<(), OverrideSpecError> {
    let mut sm = MixerMuteOverrideStateMachine::with_limits(8, 2, 16);
    sm.register_channel(1, "合成器", ChannelMuteSafePolicy::None)?;
    assert_eq!(
        sm.restore_channel_last(1),
        Err(OverrideSpecError::EmptyRestoreStack(1))
    );

    sm.set_manual_mute(1, false)?;
    sm.snapshot_channel_state(1, OverrideLayer::ManualChannel)?;
    sm.set_manual_mute(1, true)?;
    sm.snapshot_channel_state(1, OverrideLayer::MuteGroup)?;
    sm.set_manual_mute(1, false)?;
    sm.snapshot_channel_state(1, OverrideLayer::DcaGroup)?;

    let first_restore = sm.restore_channel_last(1)?;
    assert!(!first_restore.effective_muted);
    let second_restore = sm.restore_channel_last(1)?;
    assert!(second_restore.effective_muted);
    assert_eq!(
        sm.restore_channel_last(1),
        Err(OverrideSpecError::EmptyRestoreStack(1))
    );
    Ok(())
}
