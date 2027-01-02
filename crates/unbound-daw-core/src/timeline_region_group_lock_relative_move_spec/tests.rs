use super::*;

fn sample_clip(id: u64, track: u64, start: i64, duration: u64, label: &str) -> ClipItem {
    ClipItem {
        id: ClipId(id),
        track_id: TrackId(track),
        start: TickPos(start),
        duration,
        label: label.to_string(),
        group_id: None,
    }
}

fn setup_basic_group() -> TimelineGroupManager {
    let mut mgr = TimelineGroupManager::with_default_policy();
    let _ = mgr.add_clip(sample_clip(1, 10, 480, 960, "人声主轨"));
    let _ = mgr.add_clip(sample_clip(2, 11, 720, 480, "和声轨"));
    let _ = mgr.add_clip(sample_clip(3, 12, 1200, 240, "伴奏吉他"));
    let mut members = BTreeSet::new();
    members.insert(ClipId(1));
    members.insert(ClipId(2));
    members.insert(ClipId(3));
    let _ = mgr.create_group(GroupId(100), "副歌人声组".to_string(), members);
    mgr
}

#[test]
fn test_policy_validation_rejects_zero_limits() {
    let bad_depth = GroupPolicy {
        max_nesting_depth: 0,
        ..GroupPolicy::default()
    };
    assert!(matches!(
        TimelineGroupManager::new(bad_depth),
        Err(GroupSpecError::InvalidPolicy(_))
    ));

    let bad_min = GroupPolicy {
        min_members_to_keep_group: 0,
        ..GroupPolicy::default()
    };
    assert!(matches!(
        TimelineGroupManager::new(bad_min),
        Err(GroupSpecError::InvalidPolicy(_))
    ));

    let bad_unlock = GroupPolicy {
        allow_temp_unlock: true,
        max_concurrent_unlocks_per_group: 0,
        ..GroupPolicy::default()
    };
    assert!(matches!(
        TimelineGroupManager::new(bad_unlock),
        Err(GroupSpecError::InvalidPolicy(_))
    ));
}

#[test]
fn test_create_group_and_relative_offsets() {
    let mgr = setup_basic_group();
    let group = mgr.group(GroupId(100));
    assert!(group.is_some());
    if let Some(g) = group {
        assert_eq!(g.anchor_clip_id, ClipId(1));
        assert_eq!(g.anchor_start, 480);
        assert_eq!(
            g.relative_offsets
                .get(&ClipId(1))
                .map(|o| o.offset_from_anchor),
            Some(0)
        );
        assert_eq!(
            g.relative_offsets
                .get(&ClipId(2))
                .map(|o| o.offset_from_anchor),
            Some(240)
        );
        assert_eq!(
            g.relative_offsets
                .get(&ClipId(3))
                .map(|o| o.offset_from_anchor),
            Some(720)
        );
    }
    assert_eq!(mgr.verify_relative_offsets(GroupId(100)), Ok(0));
}

#[test]
fn test_create_group_rejects_invalid_inputs() {
    let mut mgr = TimelineGroupManager::with_default_policy();
    assert!(mgr.add_clip(sample_clip(1, 1, 100, 500, "甲")).is_ok());
    assert!(matches!(
        mgr.add_clip(sample_clip(1, 1, 200, 500, "重复")),
        Err(GroupSpecError::DuplicateClipId(ClipId(1)))
    ));
    assert!(matches!(
        mgr.add_clip(sample_clip(2, 1, 200, 0, "零时长")),
        Err(GroupSpecError::InvalidClipDuration(ClipId(2)))
    ));
    assert!(matches!(
        mgr.add_clip(sample_clip(3, 1, -10, 100, "负位置")),
        Err(GroupSpecError::NegativePosition(ClipId(3), -10))
    ));
    let mut one = BTreeSet::new();
    one.insert(ClipId(1));
    assert!(matches!(
        mgr.create_group(GroupId(1), "".to_string(), one.clone()),
        Err(GroupSpecError::EmptyGroupName)
    ));
    assert!(matches!(
        mgr.create_group(GroupId(1), "单成员组".to_string(), one),
        Err(GroupSpecError::InsufficientMembers(1, 2))
    ));
}

#[test]
fn test_move_group_relative_preserves_offsets_and_clamps_boundary() {
    let mut mgr = setup_basic_group();
    let outcome = mgr.move_group_relative(GroupId(100), 300);
    assert!(outcome.is_ok());
    if let Ok(res) = outcome {
        assert_eq!(res.applied_delta, 300);
        assert!(!res.clamped_by_boundary);
        assert_eq!(res.new_anchor_start, 780);
        assert_eq!(res.moved_clips.len(), 3);
    }
    assert_eq!(mgr.clip(ClipId(1)).map(|c| c.start.0), Some(780));
    assert_eq!(mgr.clip(ClipId(2)).map(|c| c.start.0), Some(1020));
    assert_eq!(mgr.clip(ClipId(3)).map(|c| c.start.0), Some(1500));
    assert_eq!(mgr.verify_relative_offsets(GroupId(100)), Ok(0));

    let clamped = mgr.move_group_relative(GroupId(100), -2000);
    assert!(clamped.is_ok());
    if let Ok(res) = clamped {
        assert_eq!(res.applied_delta, -780);
        assert!(res.clamped_by_boundary);
        assert_eq!(res.new_anchor_start, 0);
    }
    assert_eq!(mgr.clip(ClipId(1)).map(|c| c.start.0), Some(0));
    assert_eq!(mgr.clip(ClipId(2)).map(|c| c.start.0), Some(240));
    assert_eq!(mgr.clip(ClipId(3)).map(|c| c.start.0), Some(720));
    assert_eq!(mgr.verify_relative_offsets(GroupId(100)), Ok(0));
}

#[test]
fn test_temp_unlock_single_clip_move_and_relock_modes() {
    let mut mgr = setup_basic_group();
    let lease = mgr.temporarily_unlock_clip(GroupId(100), ClipId(2), UnlockReason::PhaseAlign, 2);
    assert!(lease.is_ok());

    let move_single = mgr.move_unlocked_clip(ClipId(2), 120);
    assert_eq!(move_single, Ok(840));

    let group_move = mgr.move_group_relative(GroupId(100), 100);
    assert!(group_move.is_ok());
    if let Ok(res) = group_move {
        assert!(res.skipped_unlocked_clips.contains(&ClipId(2)));
        assert_eq!(res.moved_clips.len(), 2);
    }
    assert_eq!(mgr.clip(ClipId(1)).map(|c| c.start.0), Some(580));
    assert_eq!(mgr.clip(ClipId(2)).map(|c| c.start.0), Some(840));
    assert_eq!(mgr.clip(ClipId(3)).map(|c| c.start.0), Some(1300));

    let relock_restore = mgr.relock_clip(ClipId(2), false);
    assert_eq!(relock_restore, Ok(240));
    assert_eq!(mgr.clip(ClipId(2)).map(|c| c.start.0), Some(820));
    assert_eq!(mgr.verify_relative_offsets(GroupId(100)), Ok(0));

    assert!(
        mgr.temporarily_unlock_clip(GroupId(100), ClipId(3), UnlockReason::SlipAdjust, 1)
            .is_ok()
    );
    assert_eq!(mgr.move_unlocked_clip(ClipId(3), -60), Ok(1240));
    assert!(matches!(
        mgr.move_unlocked_clip(ClipId(3), 10),
        Err(GroupSpecError::LeaseExhausted(ClipId(3)))
    ));
    assert_eq!(mgr.relock_clip(ClipId(3), true), Ok(660));
    assert_eq!(mgr.verify_relative_offsets(GroupId(100)), Ok(0));
}

#[test]
fn test_freeze_blocks_mutation_and_active_unlock_blocks_freeze() {
    let mut mgr = setup_basic_group();
    assert!(
        mgr.temporarily_unlock_clip(GroupId(100), ClipId(1), UnlockReason::FineTrim, 1)
            .is_ok()
    );
    assert!(matches!(
        mgr.set_lock_state(GroupId(100), GroupLockState::Frozen),
        Err(GroupSpecError::UnlockBlocksFreeze(GroupId(100), 1))
    ));
    assert!(mgr.relock_clip(ClipId(1), false).is_ok());
    assert!(
        mgr.set_lock_state(GroupId(100), GroupLockState::Frozen)
            .is_ok()
    );
    assert!(matches!(
        mgr.move_group_relative(GroupId(100), 50),
        Err(GroupSpecError::GroupFrozen(GroupId(100)))
    ));
    assert!(matches!(
        mgr.temporarily_unlock_clip(GroupId(100), ClipId(1), UnlockReason::ManualNudge, 1),
        Err(GroupSpecError::GroupFrozen(GroupId(100)))
    ));
    assert!(matches!(
        mgr.dissolve_group(GroupId(100), DissolveMode::ExplodeAll),
        Err(GroupSpecError::GroupFrozen(GroupId(100)))
    ));
}

#[test]
fn test_temp_unlock_policy_and_limit_checks() {
    let mut disabled = TimelineGroupManager::new(GroupPolicy {
        allow_temp_unlock: false,
        ..GroupPolicy::default()
    })
    .unwrap_or_else(|_| TimelineGroupManager::with_default_policy());
    let _ = disabled.add_clip(sample_clip(1, 1, 100, 100, "甲"));
    let _ = disabled.add_clip(sample_clip(2, 2, 200, 100, "乙"));
    let mut set = BTreeSet::new();
    set.insert(ClipId(1));
    set.insert(ClipId(2));
    let _ = disabled.create_group(GroupId(1), "禁解锁组".to_string(), set);
    assert!(matches!(
        disabled.temporarily_unlock_clip(GroupId(1), ClipId(1), UnlockReason::FineTrim, 1),
        Err(GroupSpecError::TempUnlockDisabled)
    ));

    let mut limited = TimelineGroupManager::new(GroupPolicy {
        max_concurrent_unlocks_per_group: 1,
        ..GroupPolicy::default()
    })
    .unwrap_or_else(|_| TimelineGroupManager::with_default_policy());
    let _ = limited.add_clip(sample_clip(1, 1, 100, 100, "甲"));
    let _ = limited.add_clip(sample_clip(2, 2, 200, 100, "乙"));
    let mut set2 = BTreeSet::new();
    set2.insert(ClipId(1));
    set2.insert(ClipId(2));
    let _ = limited.create_group(GroupId(2), "限流组".to_string(), set2);
    assert!(
        limited
            .temporarily_unlock_clip(GroupId(2), ClipId(1), UnlockReason::FineTrim, 1)
            .is_ok()
    );
    assert!(matches!(
        limited.temporarily_unlock_clip(GroupId(2), ClipId(2), UnlockReason::FineTrim, 1),
        Err(GroupSpecError::TempUnlockLimitReached(GroupId(2), 1))
    ));
}

fn setup_nested_groups() -> TimelineGroupManager {
    let mut mgr = TimelineGroupManager::with_default_policy();
    for i in 1..=6 {
        let _ = mgr.add_clip(sample_clip(i, i, (i as i64) * 200, 400, "轨道片段"));
    }
    let mut g1 = BTreeSet::new();
    g1.insert(ClipId(1));
    g1.insert(ClipId(2));
    let _ = mgr.create_group(GroupId(10), "鼓组".to_string(), g1);

    let mut g2 = BTreeSet::new();
    g2.insert(ClipId(3));
    g2.insert(ClipId(4));
    let _ = mgr.create_group(GroupId(20), "贝斯组".to_string(), g2);

    let mut g3 = BTreeSet::new();
    g3.insert(ClipId(5));
    g3.insert(ClipId(6));
    let _ = mgr.create_group(GroupId(30), "节奏总组".to_string(), g3);

    let _ = mgr.nest_group(GroupId(20), GroupId(30));
    let _ = mgr.nest_group(GroupId(10), GroupId(20));
    mgr
}

#[test]
fn test_nested_move_and_cycle_and_depth_protection() {
    let mut mgr = setup_nested_groups();
    assert_eq!(mgr.group(GroupId(30)).map(|g| g.depth), Some(1));
    assert_eq!(mgr.group(GroupId(20)).map(|g| g.depth), Some(2));
    assert_eq!(mgr.group(GroupId(10)).map(|g| g.depth), Some(3));

    assert!(matches!(
        mgr.nest_group(GroupId(30), GroupId(10)),
        Err(GroupSpecError::CycleDetected(GroupId(10)))
    ));

    let moved = mgr.move_group_relative(GroupId(30), 150);
    assert!(moved.is_ok());
    if let Ok(res) = moved {
        assert_eq!(res.moved_clips.len(), 6);
        assert_eq!(res.affected_subgroups.len(), 2);
    }
    assert_eq!(mgr.clip(ClipId(1)).map(|c| c.start.0), Some(350));
    assert_eq!(mgr.clip(ClipId(6)).map(|c| c.start.0), Some(1350));

    let mut shallow = TimelineGroupManager::new(GroupPolicy {
        max_nesting_depth: 2,
        ..GroupPolicy::default()
    })
    .unwrap_or_else(|_| TimelineGroupManager::with_default_policy());
    for i in 1..=6 {
        let _ = shallow.add_clip(sample_clip(i, i, 100, 100, "甲"));
    }
    let _ = shallow.create_group(
        GroupId(1),
        "一".to_string(),
        BTreeSet::from([ClipId(1), ClipId(2)]),
    );
    let _ = shallow.create_group(
        GroupId(2),
        "二".to_string(),
        BTreeSet::from([ClipId(3), ClipId(4)]),
    );
    let _ = shallow.create_group(
        GroupId(3),
        "三".to_string(),
        BTreeSet::from([ClipId(5), ClipId(6)]),
    );
    assert!(shallow.nest_group(GroupId(2), GroupId(1)).is_ok());
    assert!(matches!(
        shallow.nest_group(GroupId(3), GroupId(2)),
        Err(GroupSpecError::NestingDepthExceeded(3, 2))
    ));
}

#[test]
fn test_dissolve_flatten_one_level() {
    let mut mgr = setup_nested_groups();
    assert!(
        mgr.temporarily_unlock_clip(GroupId(20), ClipId(3), UnlockReason::PhaseAlign, 1)
            .is_ok()
    );
    let res = mgr.dissolve_group(GroupId(20), DissolveMode::FlattenOneLevel);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(out.dissolved_groups, BTreeSet::from([GroupId(20)]));
        assert_eq!(
            out.promoted_groups.get(&GroupId(10)),
            Some(&Some(GroupId(30)))
        );
        assert_eq!(out.released_clips, BTreeSet::from([ClipId(3), ClipId(4)]));
        assert_eq!(out.revoked_unlock_leases, BTreeSet::from([ClipId(3)]));
        assert_eq!(out.preserved_parent_id, Some(GroupId(30)));
    }
    assert_eq!(mgr.group(GroupId(10)).map(|g| g.depth), Some(2));
    assert_eq!(
        mgr.group(GroupId(10)).and_then(|g| g.parent_id),
        Some(GroupId(30))
    );
    assert_eq!(
        mgr.clip(ClipId(3)).and_then(|c| c.group_id),
        Some(GroupId(30))
    );
    assert!(mgr.unlock_lease(ClipId(3)).is_none());
}

#[test]
fn test_dissolve_explode_all() {
    let mut mgr = setup_nested_groups();
    assert!(
        mgr.temporarily_unlock_clip(GroupId(10), ClipId(1), UnlockReason::FineTrim, 2)
            .is_ok()
    );
    let res = mgr.dissolve_group(GroupId(30), DissolveMode::ExplodeAll);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(
            out.dissolved_groups,
            BTreeSet::from([GroupId(10), GroupId(20), GroupId(30)])
        );
        assert_eq!(out.released_clips.len(), 6);
        assert_eq!(out.revoked_unlock_leases, BTreeSet::from([ClipId(1)]));
    }
    let snap = mgr.audit_snapshot();
    assert_eq!(snap.group_count, 0);
    assert_eq!(snap.active_unlock_count, 0);
    assert!(snap.orphan_clips.is_empty());
}

#[test]
fn test_dissolve_promote_children_only() {
    let mut mgr = setup_nested_groups();
    let res = mgr.dissolve_group(GroupId(20), DissolveMode::PromoteChildrenOnly);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert!(out.dissolved_groups.is_empty());
        assert_eq!(
            out.promoted_groups.get(&GroupId(10)),
            Some(&Some(GroupId(30)))
        );
    }
    assert!(mgr.group(GroupId(20)).is_some());
    assert_eq!(
        mgr.group(GroupId(10)).and_then(|g| g.parent_id),
        Some(GroupId(30))
    );
    assert_eq!(mgr.group(GroupId(10)).map(|g| g.depth), Some(2));
}

#[test]
fn test_audit_snapshot_clean_state() {
    let mgr = setup_nested_groups();
    let snap = mgr.audit_snapshot();
    assert_eq!(snap.group_count, 3);
    assert_eq!(snap.clip_count, 6);
    assert_eq!(snap.active_unlock_count, 0);
    assert_eq!(snap.max_observed_depth, 3);
    assert_eq!(snap.max_offset_drift, 0);
    assert!(!snap.has_cycle);
    assert!(snap.orphan_clips.is_empty());
}
