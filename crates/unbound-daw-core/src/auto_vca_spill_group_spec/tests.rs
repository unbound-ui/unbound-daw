use super::{
    AutomationPoint, ChannelId, CoalesceScope, GainMode, MAX_GAIN_DB, MAX_VCA_NESTING_DEPTH,
    MIN_GAIN_DB, SpillEntry, SpillMode, UNITY_GAIN_DB, VcaGroupId, VcaMixerSpec, VcaSpecError,
    clamp_gain_db, db_to_linear, resolve_gain_db,
};

fn build_sample_mixer() -> Result<VcaMixerSpec, VcaSpecError> {
    let mut mixer = VcaMixerSpec::new(SpillMode::Exclusive);
    mixer.add_group(VcaGroupId(1), "总鼓编组", None)?;
    mixer.add_group(VcaGroupId(2), "底鼓军鼓", Some(VcaGroupId(1)))?;
    mixer.add_channel(ChannelId(10), "底鼓", -3.0)?;
    mixer.add_channel(ChannelId(11), "军鼓", -6.0)?;
    mixer.add_channel(ChannelId(12), "人声", 0.0)?;
    mixer.assign_channel(ChannelId(10), VcaGroupId(2))?;
    mixer.assign_channel(ChannelId(11), VcaGroupId(2))?;
    Ok(mixer)
}

#[test]
fn nested_cycle_detection_and_depth_guard() -> Result<(), VcaSpecError> {
    let mut mixer = VcaMixerSpec::default();
    mixer.add_group(VcaGroupId(1), "一级编组", None)?;
    mixer.add_group(VcaGroupId(2), "二级编组", Some(VcaGroupId(1)))?;
    mixer.add_group(VcaGroupId(3), "三级编组", Some(VcaGroupId(2)))?;

    assert_eq!(
        mixer.reparent_group(VcaGroupId(1), Some(VcaGroupId(1))),
        Err(VcaSpecError::SelfParentingNotAllowed)
    );
    assert_eq!(
        mixer.reparent_group(VcaGroupId(1), Some(VcaGroupId(3))),
        Err(VcaSpecError::CycleDetected)
    );
    assert_eq!(
        mixer.remove_group(VcaGroupId(1)),
        Err(VcaSpecError::GroupHasNestedChildren)
    );
    assert_eq!(
        mixer.descendant_groups(VcaGroupId(1))?,
        vec![VcaGroupId(2), VcaGroupId(3)]
    );

    let mut deep = VcaMixerSpec::default();
    deep.add_group(VcaGroupId(100), "根编组", None)?;
    for offset in 1..=MAX_VCA_NESTING_DEPTH {
        let current = VcaGroupId(100 + offset as u64);
        let parent = VcaGroupId(100 + (offset - 1) as u64);
        deep.add_group(current, "嵌套编组", Some(parent))?;
    }
    let overflow_id = VcaGroupId(100 + MAX_VCA_NESTING_DEPTH as u64 + 1);
    let last_parent = VcaGroupId(100 + MAX_VCA_NESTING_DEPTH as u64);
    assert_eq!(
        deep.add_group(overflow_id, "超限编组", Some(last_parent)),
        Err(VcaSpecError::MaxNestingDepthExceeded)
    );
    Ok(())
}

#[test]
fn gain_stacking_clamping_and_linear_conversion() -> Result<(), VcaSpecError> {
    assert_eq!(
        clamp_gain_db(f64::NAN),
        Err(VcaSpecError::NonFiniteGainValue)
    );
    assert_eq!(
        clamp_gain_db(f64::INFINITY),
        Err(VcaSpecError::NonFiniteGainValue)
    );
    assert_eq!(clamp_gain_db(-200.0)?, (MIN_GAIN_DB, true));
    assert_eq!(clamp_gain_db(40.0)?, (MAX_GAIN_DB, true));
    assert_eq!(db_to_linear(MIN_GAIN_DB)?, 0.0);

    let (relative_db, clamped) = resolve_gain_db(18.0, 12.0, GainMode::Relative, 0.0)?;
    assert_eq!(relative_db, MAX_GAIN_DB);
    assert!(clamped);

    let (absolute_db, abs_clamped) = resolve_gain_db(-12.0, -6.0, GainMode::Absolute, -3.5)?;
    assert_eq!(absolute_db, -3.5);
    assert!(!abs_clamped);

    let mut mixer = build_sample_mixer()?;
    mixer.set_group_gain_db(VcaGroupId(1), -4.0)?;
    mixer.set_group_gain_db(VcaGroupId(2), 2.5)?;
    let kick = mixer.evaluate_channel(ChannelId(10))?;
    assert!((kick.vca_offset_db - (-1.5)).abs() < 1e-9);
    assert!((kick.effective_gain_db - (-4.5)).abs() < 1e-9);
    assert!(!kick.gain_clamped);
    Ok(())
}

#[test]
fn mute_solo_propagation_and_decoupling() -> Result<(), VcaSpecError> {
    let mut mixer = build_sample_mixer()?;
    mixer.set_group_mute(VcaGroupId(1), true)?;
    mixer.set_channel_solo_safe(ChannelId(12), true)?;

    assert!(mixer.evaluate_channel(ChannelId(10))?.effective_mute);
    assert!(!mixer.evaluate_channel(ChannelId(10))?.audible);

    mixer.decouple_channel(ChannelId(10))?;
    assert_eq!(
        mixer.decouple_channel(ChannelId(10)),
        Err(VcaSpecError::ChannelAlreadyDecoupled)
    );
    let decoupled_kick = mixer.evaluate_channel(ChannelId(10))?;
    assert!(decoupled_kick.decoupled);
    assert!(!decoupled_kick.effective_mute);
    assert!(decoupled_kick.audible);

    mixer.set_group_mute(VcaGroupId(1), false)?;
    mixer.set_group_solo(VcaGroupId(1), true)?;
    let snare = mixer.evaluate_channel(ChannelId(11))?;
    assert!(snare.effective_solo);
    assert!(snare.audible);
    let kick_after_solo = mixer.evaluate_channel(ChannelId(10))?;
    assert!(!kick_after_solo.effective_solo);
    assert!(kick_after_solo.muted_by_solo_in_place);
    assert!(!kick_after_solo.audible);
    let vocal = mixer.evaluate_channel(ChannelId(12))?;
    assert!(!vocal.muted_by_solo_in_place);
    assert!(vocal.audible);

    mixer.recouple_channel(ChannelId(10))?;
    assert_eq!(
        mixer.recouple_channel(ChannelId(10)),
        Err(VcaSpecError::ChannelAlreadyCoupled)
    );
    assert!(mixer.evaluate_channel(ChannelId(10))?.effective_solo);
    Ok(())
}

#[test]
fn spill_modes_exclusive_and_nested_expansion() -> Result<(), VcaSpecError> {
    let mut mixer = build_sample_mixer()?;
    mixer.decouple_channel(ChannelId(11))?;
    mixer.expand_spill(VcaGroupId(1), true)?;
    let nested_view = mixer.spill_view()?;
    assert_eq!(
        nested_view,
        vec![
            SpillEntry::VcaMaster {
                group_id: VcaGroupId(1),
                depth: 0,
            },
            SpillEntry::VcaMaster {
                group_id: VcaGroupId(2),
                depth: 1,
            },
            SpillEntry::MemberChannel {
                channel_id: ChannelId(10),
                owner_group: VcaGroupId(2),
                depth: 2,
                decoupled: false,
            },
            SpillEntry::MemberChannel {
                channel_id: ChannelId(11),
                owner_group: VcaGroupId(2),
                depth: 2,
                decoupled: true,
            },
        ]
    );

    mixer.expand_spill(VcaGroupId(2), false)?;
    let exclusive_view = mixer.spill_view()?;
    assert_eq!(exclusive_view.len(), 3);

    mixer.set_spill_mode(SpillMode::Additive);
    mixer.expand_spill(VcaGroupId(1), false)?;
    let additive_view = mixer.spill_view()?;
    assert_eq!(additive_view.len(), 4);

    mixer.collapse_all_spills();
    assert!(mixer.spill_view()?.is_empty());
    Ok(())
}

#[test]
fn automation_coalesce_preview_commit_and_rollback() -> Result<(), VcaSpecError> {
    let mut mixer = build_sample_mixer()?;
    mixer.decouple_channel(ChannelId(11))?;
    mixer.set_group_automation(
        VcaGroupId(2),
        &[
            AutomationPoint {
                tick: 0,
                value_db: 2.0,
            },
            AutomationPoint {
                tick: 100,
                value_db: -4.0,
            },
            AutomationPoint {
                tick: 200,
                value_db: 6.0,
            },
        ],
    )?;
    mixer.set_channel_automation(
        ChannelId(10),
        &[
            AutomationPoint {
                tick: 0,
                value_db: -6.0,
            },
            AutomationPoint {
                tick: 100,
                value_db: -2.0,
            },
        ],
    )?;

    assert_eq!(
        mixer.preview_coalesce(
            VcaGroupId(2),
            CoalesceScope::TickRange {
                start_tick: 150,
                end_tick: 50,
            },
        ),
        Err(VcaSpecError::InvalidTickRange)
    );

    let scope = CoalesceScope::TickRange {
        start_tick: 0,
        end_tick: 100,
    };
    let preview = mixer.preview_coalesce(VcaGroupId(2), scope)?;
    assert_eq!(preview.member_diffs.len(), 1);
    assert_eq!(preview.skipped_decoupled, vec![ChannelId(11)]);
    assert_eq!(preview.vca_after[0].value_db, UNITY_GAIN_DB);
    assert_eq!(preview.vca_after[1].value_db, UNITY_GAIN_DB);
    assert_eq!(preview.vca_after[2].value_db, 6.0);
    assert_eq!(preview.member_diffs[0].after[0].value_db, -4.0);
    assert_eq!(preview.member_diffs[0].after[1].value_db, -6.0);

    let receipt = mixer.commit_coalesce(preview.preview_id)?;
    assert_eq!(receipt.coalesced_channels, 1);
    assert_eq!(receipt.skipped_decoupled, 1);

    let vca_after_commit = mixer
        .group(VcaGroupId(2))
        .ok_or(VcaSpecError::GroupNotFound)?;
    assert_eq!(vca_after_commit.automation[0].value_db, UNITY_GAIN_DB);
    let kick_after_commit = mixer
        .channel(ChannelId(10))
        .ok_or(VcaSpecError::ChannelNotFound)?;
    assert_eq!(kick_after_commit.automation[0].value_db, -4.0);
    assert_eq!(kick_after_commit.automation[1].value_db, -6.0);

    let restored_rev = mixer.rollback_coalesce(receipt.rollback_token)?;
    assert_eq!(restored_rev, preview.base_revision);
    let vca_after_rollback = mixer
        .group(VcaGroupId(2))
        .ok_or(VcaSpecError::GroupNotFound)?;
    assert_eq!(vca_after_rollback.automation[0].value_db, 2.0);
    let kick_after_rollback = mixer
        .channel(ChannelId(10))
        .ok_or(VcaSpecError::ChannelNotFound)?;
    assert_eq!(kick_after_rollback.automation[0].value_db, -6.0);
    Ok(())
}

#[test]
fn stale_preview_and_mismatched_rollback_are_rejected() -> Result<(), VcaSpecError> {
    let mut mixer = build_sample_mixer()?;
    let preview = mixer.preview_coalesce(VcaGroupId(2), CoalesceScope::EntireTimeline)?;
    mixer.set_group_gain_db(VcaGroupId(2), -3.0)?;
    assert_eq!(
        mixer.commit_coalesce(preview.preview_id),
        Err(VcaSpecError::PreviewRevisionMismatch)
    );

    let fresh_preview = mixer.preview_coalesce(VcaGroupId(2), CoalesceScope::EntireTimeline)?;
    let receipt = mixer.commit_coalesce(fresh_preview.preview_id)?;
    mixer.set_group_gain_db(VcaGroupId(2), 1.0)?;
    assert_eq!(
        mixer.rollback_coalesce(receipt.rollback_token),
        Err(VcaSpecError::RollbackRevisionMismatch)
    );
    Ok(())
}

#[test]
fn error_messages_are_non_empty_static_chinese() {
    let errors = [
        VcaSpecError::DuplicateGroupId,
        VcaSpecError::DuplicateChannelId,
        VcaSpecError::GroupNotFound,
        VcaSpecError::ChannelNotFound,
        VcaSpecError::ParentGroupNotFound,
        VcaSpecError::EmptyGroupName,
        VcaSpecError::EmptyChannelName,
        VcaSpecError::SelfParentingNotAllowed,
        VcaSpecError::CycleDetected,
        VcaSpecError::MaxNestingDepthExceeded,
        VcaSpecError::GroupHasNestedChildren,
        VcaSpecError::NonFiniteGainValue,
        VcaSpecError::NonFiniteAutomationValue,
        VcaSpecError::InvalidTickRange,
        VcaSpecError::DuplicateAutomationTick,
        VcaSpecError::PreviewNotFound,
        VcaSpecError::PreviewRevisionMismatch,
        VcaSpecError::RollbackSnapshotNotFound,
        VcaSpecError::RollbackRevisionMismatch,
        VcaSpecError::ChannelAlreadyDecoupled,
        VcaSpecError::ChannelAlreadyCoupled,
    ];
    for err in errors {
        let text = err.message();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert_eq!(err.to_string(), text);
    }
}
