use super::{VcaAutomationMode, VcaError, VcaGroup, VcaMemberTrack, VcaSpillMode, VcaSpillPlan};

fn build_drum_hierarchy() -> Result<VcaSpillPlan, VcaError> {
    let mut plan = VcaSpillPlan::new();

    let mut band = VcaGroup::new(1, "乐队总编组", None);
    band.master_fader_db = -3.0;
    band.members.push(VcaMemberTrack::new(100, "贝斯", 1));
    plan.add_group(band)?;

    let mut drums = VcaGroup::new(2, "鼓组", Some(1));
    drums.master_fader_db = -2.0;
    drums.automation_mode = VcaAutomationMode::Touch;
    let mut kick = VcaMemberTrack::new(10, "底鼓", 1);
    kick.local_fader_db = -1.0;
    let mut snare = VcaMemberTrack::new(11, "军鼓", 2);
    snare.local_fader_db = -4.0;
    let mut room = VcaMemberTrack::new(12, "房间话筒", 3);
    room.solo_safe = true;
    drums.members.push(kick);
    drums.members.push(snare);
    drums.members.push(room);
    plan.add_group(drums)?;

    Ok(plan)
}

#[test]
fn fader_linkage_accumulates_nested_master_offsets() -> Result<(), VcaError> {
    let plan = build_drum_hierarchy()?;
    assert!((plan.accumulate_master_offset_db(2)? - (-5.0)).abs() < 1e-9);

    let resolved = plan.resolve_all()?;
    let kick = resolved
        .iter()
        .find(|item| item.track_id == 10)
        .ok_or(VcaError::MemberNotFound { track_id: 10 })?;
    assert!((kick.effective_fader_db - (-6.0)).abs() < 1e-9);
    assert!((kick.master_offset_db - (-5.0)).abs() < 1e-9);
    let expected_gain = 10.0_f64.powf(-6.0 / 20.0);
    assert!((kick.effective_linear_gain - expected_gain).abs() < 1e-9);

    let bass = resolved
        .iter()
        .find(|item| item.track_id == 100)
        .ok_or(VcaError::MemberNotFound { track_id: 100 })?;
    assert!((bass.effective_fader_db - (-3.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn mute_and_solo_inheritance_respects_solo_safe() -> Result<(), VcaError> {
    let mut plan = build_drum_hierarchy()?;
    plan.set_master_solo(2, true)?;
    plan.set_member_mute(2, 11, true)?;

    let resolved = plan.resolve_all()?;
    let kick = resolved
        .iter()
        .find(|item| item.track_id == 10)
        .ok_or(VcaError::MemberNotFound { track_id: 10 })?;
    assert!(kick.inherited_solo);
    assert!(kick.effective_soloed);
    assert!(!kick.effective_muted);

    let snare = resolved
        .iter()
        .find(|item| item.track_id == 11)
        .ok_or(VcaError::MemberNotFound { track_id: 11 })?;
    assert!(snare.effective_soloed);
    assert!(snare.effective_muted);
    assert!((snare.effective_linear_gain - 0.0).abs() < 1e-12);

    let bass = resolved
        .iter()
        .find(|item| item.track_id == 100)
        .ok_or(VcaError::MemberNotFound { track_id: 100 })?;
    assert!(!bass.effective_soloed);
    assert!(bass.solo_suppressed_by_other);
    assert!(bass.effective_muted);

    let mut plan_member_solo = build_drum_hierarchy()?;
    plan_member_solo.set_member_solo(2, 10, true)?;
    let resolved_safe = plan_member_solo.resolve_all()?;
    let room = resolved_safe
        .iter()
        .find(|item| item.track_id == 12)
        .ok_or(VcaError::MemberNotFound { track_id: 12 })?;
    assert!(!room.effective_soloed);
    assert!(!room.solo_suppressed_by_other);
    assert!(!room.effective_muted);
    Ok(())
}

#[test]
fn spill_toggle_orders_nested_members_and_switches_active_group() -> Result<(), VcaError> {
    let mut plan = build_drum_hierarchy()?;
    let view = plan.toggle_spill(1, VcaSpillMode::Spilled)?;
    let ids: Vec<u32> = view.iter().map(|entry| entry.track_id).collect();
    assert_eq!(ids, vec![100, 10, 11, 12]);
    assert_eq!(plan.active_spill_group_id(), Some(1));
    assert!(!view[0].is_pinned);

    let pinned_view = plan.toggle_spill(2, VcaSpillMode::SpilledPinned)?;
    let pinned_ids: Vec<u32> = pinned_view.iter().map(|entry| entry.track_id).collect();
    assert_eq!(pinned_ids, vec![10, 11, 12]);
    assert!(pinned_view.iter().all(|entry| entry.is_pinned));
    assert_eq!(plan.active_spill_group_id(), Some(2));
    assert_eq!(
        plan.group(1).map(|group| group.spill_mode),
        Some(VcaSpillMode::Collapsed)
    );

    let collapsed = plan.toggle_spill(2, VcaSpillMode::Collapsed)?;
    assert!(collapsed.is_empty());
    assert_eq!(plan.active_spill_group_id(), None);
    Ok(())
}

#[test]
fn coalesce_commits_delta_and_skips_locked_members() -> Result<(), VcaError> {
    let mut plan = VcaSpillPlan::new();
    let mut group = VcaGroup::new(7, "人声", None);
    group.master_fader_db = 4.0;
    let mut lead = VcaMemberTrack::new(20, "主唱", 1);
    lead.local_fader_db = 10.0;
    let mut backing = VcaMemberTrack::new(21, "和声", 2);
    backing.local_fader_db = -6.0;
    backing.automation_locked = true;
    group.members.push(lead);
    group.members.push(backing);
    plan.add_group(group)?;

    let summary = plan.coalesce_master_to_members(7)?;
    assert_eq!(summary.group_id, 7);
    assert!((summary.applied_delta_db - 4.0).abs() < 1e-9);
    assert_eq!(summary.updated_member_ids, vec![20]);
    assert_eq!(summary.skipped_locked_ids, vec![21]);

    let updated = plan.group(7).ok_or(VcaError::GroupNotFound { id: 7 })?;
    assert!((updated.master_fader_db - 0.0).abs() < 1e-9);
    assert!((updated.members[0].local_fader_db - 12.0).abs() < 1e-9);
    assert!((updated.members[1].local_fader_db - (-6.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn validation_rejects_cycles_conflicts_and_out_of_range_values() -> Result<(), VcaError> {
    let mut plan = VcaSpillPlan::new();
    plan.add_group(VcaGroup::new(1, "编组一", Some(2)))?;
    plan.add_group(VcaGroup::new(2, "编组二", Some(1)))?;
    let cycle_err = plan.validate_hierarchy();
    assert!(matches!(cycle_err, Err(VcaError::CycleDetected { .. })));

    let mut range_plan = VcaSpillPlan::new();
    range_plan.add_group(VcaGroup::new(3, "吉他", None))?;
    assert_eq!(
        range_plan.set_master_fader_db(3, 24.0),
        Err(VcaError::GainOutOfRange {
            value: 24.0,
            min: -96.0,
            max: 12.0
        })
    );
    assert!(matches!(
        range_plan.set_master_fader_db(3, f64::NAN),
        Err(VcaError::NonFiniteGainDb { .. })
    ));

    range_plan.add_member(3, VcaMemberTrack::new(30, "节奏吉他", 1))?;
    assert_eq!(
        range_plan.add_member(3, VcaMemberTrack::new(31, "主音吉他", 1)),
        Err(VcaError::SpillOrderConflict {
            group_id: 3,
            track_id: 31
        })
    );
    assert_eq!(
        range_plan.add_group(VcaGroup::new(4, "  ", None)),
        Err(VcaError::EmptyGroupName)
    );
    Ok(())
}

#[test]
fn nesting_depth_limit_and_error_messages_are_chinese() -> Result<(), VcaError> {
    let mut plan = VcaSpillPlan::with_limits(-60.0, 6.0, 2)?;
    plan.add_group(VcaGroup::new(1, "一级", None))?;
    plan.add_group(VcaGroup::new(2, "二级", Some(1)))?;
    plan.add_group(VcaGroup::new(3, "三级", Some(2)))?;
    let err = match plan.validate_hierarchy() {
        Ok(()) => return Err(VcaError::GroupNotFound { id: 0 }),
        Err(error) => error,
    };
    assert_eq!(
        err,
        VcaError::MaxNestingDepthExceeded {
            group_id: 1,
            limit: 2
        }
    );
    assert!(err.to_string().contains("嵌套层级超过上限"));
    assert_eq!(VcaSpillPlan::db_to_linear_gain(-60.0, -60.0), 0.0);
    assert!(VcaSpillPlan::db_to_linear_gain(0.0, -60.0) > 0.999);
    Ok(())
}
