use super::*;
use std::collections::BTreeSet;

fn make_track(
    id: u64,
    name: &str,
    group_id: Option<u64>,
    lock_state: TrackLockState,
    sync_lock: SyncLockMode,
    automation_follows_clip: bool,
) -> TrackSpec {
    TrackSpec {
        id: TrackId(id),
        name: name.to_string(),
        group_id: group_id.map(GroupId),
        lock_state,
        sync_lock,
        automation_follows_clip,
    }
}

fn make_group(id: u64, name: &str, members: &[u64], coupled: bool, locked: bool) -> TrackGroupSpec {
    let mut member_tracks = BTreeSet::new();
    for m in members {
        member_tracks.insert(TrackId(*m));
    }
    TrackGroupSpec {
        id: GroupId(id),
        name: name.to_string(),
        member_tracks,
        ripple_coupled: coupled,
        locked,
    }
}

fn build_base_timeline() -> Result<TimelineSnapshot, String> {
    let mut tl = TimelineSnapshot::new();
    tl.add_track(make_track(
        1,
        "主唱轨",
        Some(10),
        TrackLockState::Unlocked,
        SyncLockMode::Disabled,
        true,
    ))
    .map_err(|e| e.to_string())?;
    tl.add_track(make_track(
        2,
        "和声轨",
        Some(10),
        TrackLockState::Unlocked,
        SyncLockMode::Disabled,
        true,
    ))
    .map_err(|e| e.to_string())?;
    tl.add_track(make_track(
        3,
        "鼓组轨",
        None,
        TrackLockState::Unlocked,
        SyncLockMode::Disabled,
        false,
    ))
    .map_err(|e| e.to_string())?;

    tl.add_group(make_group(10, "人声编组", &[1, 2], false, false))
        .map_err(|e| e.to_string())?;

    tl.add_clip(ClipSpec {
        id: ClipId(101),
        track_id: TrackId(1),
        start_tick: 0,
        end_tick: 100,
        source_offset_tick: 0,
    })
    .map_err(|e| e.to_string())?;
    tl.add_clip(ClipSpec {
        id: ClipId(102),
        track_id: TrackId(1),
        start_tick: 150,
        end_tick: 250,
        source_offset_tick: 10,
    })
    .map_err(|e| e.to_string())?;
    tl.add_clip(ClipSpec {
        id: ClipId(201),
        track_id: TrackId(2),
        start_tick: 50,
        end_tick: 200,
        source_offset_tick: 0,
    })
    .map_err(|e| e.to_string())?;
    tl.add_clip(ClipSpec {
        id: ClipId(301),
        track_id: TrackId(3),
        start_tick: 120,
        end_tick: 300,
        source_offset_tick: 0,
    })
    .map_err(|e| e.to_string())?;

    tl.add_automation_point(AutomationPointSpec {
        id: PointId(1001),
        track_id: TrackId(1),
        lane_id: LaneId(1),
        tick: 80,
        value_milli: 500,
    })
    .map_err(|e| e.to_string())?;
    tl.add_automation_point(AutomationPointSpec {
        id: PointId(1002),
        track_id: TrackId(1),
        lane_id: LaneId(1),
        tick: 160,
        value_milli: 900,
    })
    .map_err(|e| e.to_string())?;
    tl.add_automation_point(AutomationPointSpec {
        id: PointId(2001),
        track_id: TrackId(2),
        lane_id: LaneId(1),
        tick: 140,
        value_milli: 300,
    })
    .map_err(|e| e.to_string())?;
    tl.add_automation_point(AutomationPointSpec {
        id: PointId(3001),
        track_id: TrackId(3),
        lane_id: LaneId(1),
        tick: 180,
        value_milli: 750,
    })
    .map_err(|e| e.to_string())?;

    tl.add_marker(TimelineMarkerSpec {
        id: MarkerId(1),
        tick: 160,
        label: "副歌入口".to_string(),
        scope: MarkerScope::Global,
        locked: false,
    })
    .map_err(|e| e.to_string())?;
    tl.add_marker(TimelineMarkerSpec {
        id: MarkerId(2),
        tick: 170,
        label: "主唱换气".to_string(),
        scope: MarkerScope::Track(TrackId(1)),
        locked: false,
    })
    .map_err(|e| e.to_string())?;
    tl.add_marker(TimelineMarkerSpec {
        id: MarkerId(3),
        tick: 190,
        label: "人声齐唱".to_string(),
        scope: MarkerScope::Group(GroupId(10)),
        locked: false,
    })
    .map_err(|e| e.to_string())?;

    Ok(tl)
}

#[test]
fn single_track_ripple_insert_and_reversible_undo_redo() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    let original = tl.clone();

    let req = RippleEditRequest {
        operation_id: 1,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 120,
            duration_tick: 40,
        },
        automation_policy: AutomationFollowPolicy::FollowAllInScope,
        marker_policy: MarkerFollowPolicy::FollowMatchingScope,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };

    let report = RippleArbitrationEngine::execute(&mut tl, &req).map_err(|e| e.to_string())?;
    assert_eq!(report.verdict, ArbitrationVerdict::Approved);
    assert!(report.summary_zh.contains("仲裁通过"));

    let c101 = tl.clips.get(&ClipId(101)).ok_or("缺少片段 101")?;
    assert_eq!((c101.start_tick, c101.end_tick), (0, 100));
    let c102 = tl.clips.get(&ClipId(102)).ok_or("缺少片段 102")?;
    assert_eq!((c102.start_tick, c102.end_tick), (190, 290));
    let c201 = tl.clips.get(&ClipId(201)).ok_or("缺少片段 201")?;
    assert_eq!((c201.start_tick, c201.end_tick), (50, 200));

    let p1001 = tl
        .automation_points
        .get(&PointId(1001))
        .ok_or("缺少自动化点 1001")?;
    assert_eq!(p1001.tick, 80);
    let p1002 = tl
        .automation_points
        .get(&PointId(1002))
        .ok_or("缺少自动化点 1002")?;
    assert_eq!(p1002.tick, 200);

    let m1 = tl.markers.get(&MarkerId(1)).ok_or("缺少标记 1")?;
    assert_eq!(m1.tick, 160);
    let m2 = tl.markers.get(&MarkerId(2)).ok_or("缺少标记 2")?;
    assert_eq!(m2.tick, 210);

    let after_apply = tl.clone();
    RippleArbitrationEngine::undo(&mut tl, &report.diff).map_err(|e| e.to_string())?;
    assert_eq!(tl, original);

    RippleArbitrationEngine::redo(&mut tl, &report.diff).map_err(|e| e.to_string())?;
    assert_eq!(tl, after_apply);
    Ok(())
}

#[test]
fn group_ripple_delete_handles_clip_boundaries_automation_and_markers() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    tl.add_clip(ClipSpec {
        id: ClipId(103),
        track_id: TrackId(1),
        start_tick: 110,
        end_tick: 140,
        source_offset_tick: 0,
    })
    .map_err(|e| e.to_string())?;
    tl.add_clip(ClipSpec {
        id: ClipId(202),
        track_id: TrackId(2),
        start_tick: 130,
        end_tick: 240,
        source_offset_tick: 20,
    })
    .map_err(|e| e.to_string())?;
    let original = tl.clone();

    let range = TimeRange::new(100, 180).map_err(|e| e.to_string())?;
    let req = RippleEditRequest {
        operation_id: 2,
        scope: RippleScope::TrackGroup(GroupId(10)),
        kind: RippleEditKind::RippleDelete { range },
        automation_policy: AutomationFollowPolicy::FollowAllInScope,
        marker_policy: MarkerFollowPolicy::FollowMatchingScope,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };

    let report = RippleArbitrationEngine::execute(&mut tl, &req).map_err(|e| e.to_string())?;
    assert_eq!(report.verdict, ArbitrationVerdict::Approved);

    assert!(!tl.clips.contains_key(&ClipId(103)));
    let c102 = tl.clips.get(&ClipId(102)).ok_or("缺少片段 102")?;
    assert_eq!(
        (c102.start_tick, c102.end_tick, c102.source_offset_tick),
        (100, 170, 40)
    );

    let c201 = tl.clips.get(&ClipId(201)).ok_or("缺少片段 201")?;
    assert_eq!((c201.start_tick, c201.end_tick), (50, 120));

    let c202 = tl.clips.get(&ClipId(202)).ok_or("缺少片段 202")?;
    assert_eq!(
        (c202.start_tick, c202.end_tick, c202.source_offset_tick),
        (100, 160, 70)
    );

    let c301 = tl.clips.get(&ClipId(301)).ok_or("缺少片段 301")?;
    assert_eq!((c301.start_tick, c301.end_tick), (120, 300));

    assert!(!tl.automation_points.contains_key(&PointId(1002)));
    assert!(!tl.automation_points.contains_key(&PointId(2001)));

    assert!(!tl.markers.contains_key(&MarkerId(2)));
    let m3 = tl.markers.get(&MarkerId(3)).ok_or("缺少标记 3")?;
    assert_eq!(m3.tick, 110);

    RippleArbitrationEngine::undo(&mut tl, &report.diff).map_err(|e| e.to_string())?;
    assert_eq!(tl, original);
    Ok(())
}

#[test]
fn all_tracks_trim_ripple_and_minimum_duration_guard() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    let req_ok = RippleEditRequest {
        operation_id: 3,
        scope: RippleScope::AllTracks,
        kind: RippleEditKind::TrimRipple {
            clip_id: ClipId(101),
            delta_tick: 30,
        },
        automation_policy: AutomationFollowPolicy::RespectTrackSetting,
        marker_policy: MarkerFollowPolicy::FollowGlobalAndScoped,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };

    let report = RippleArbitrationEngine::execute(&mut tl, &req_ok).map_err(|e| e.to_string())?;
    assert_eq!(report.verdict, ArbitrationVerdict::Approved);

    let c101 = tl.clips.get(&ClipId(101)).ok_or("缺少片段 101")?;
    assert_eq!(c101.end_tick, 130);
    let c301 = tl.clips.get(&ClipId(301)).ok_or("缺少片段 301")?;
    assert_eq!((c301.start_tick, c301.end_tick), (150, 330));

    let p3001 = tl
        .automation_points
        .get(&PointId(3001))
        .ok_or("缺少自动化点 3001")?;
    assert_eq!(p3001.tick, 180);

    let m1 = tl.markers.get(&MarkerId(1)).ok_or("缺少标记 1")?;
    assert_eq!(m1.tick, 190);

    let req_bad = RippleEditRequest {
        operation_id: 4,
        scope: RippleScope::AllTracks,
        kind: RippleEditKind::TrimRipple {
            clip_id: ClipId(101),
            delta_tick: -200,
        },
        automation_policy: AutomationFollowPolicy::FollowAllInScope,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let bad_report = RippleArbitrationEngine::evaluate(&tl, &req_bad).map_err(|e| e.to_string())?;
    assert_eq!(bad_report.verdict, ArbitrationVerdict::Blocked);
    assert!(bad_report.diff.is_empty());
    assert!(bad_report.diff.diagnostics.iter().any(|d| matches!(
        d.kind,
        ConflictKind::TrimBelowMinimum {
            clip_id: ClipId(101),
            ..
        }
    )));
    Ok(())
}

#[test]
fn locked_track_strict_abort_vs_skip_vs_soft_override() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    if let Some(t2) = tl.tracks.get_mut(&TrackId(2)) {
        t2.lock_state = TrackLockState::PositionLocked;
    }

    let base_req = RippleEditRequest {
        operation_id: 5,
        scope: RippleScope::TrackGroup(GroupId(10)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 100,
            duration_tick: 25,
        },
        automation_policy: AutomationFollowPolicy::FollowAllInScope,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };

    let strict_res =
        RippleArbitrationEngine::evaluate(&tl, &base_req).map_err(|e| e.to_string())?;
    assert_eq!(strict_res.verdict, ArbitrationVerdict::Blocked);
    assert!(strict_res.diff.is_empty());

    let skip_req = RippleEditRequest {
        conflict_policy: LockConflictPolicy::SkipLockedTracks,
        ..base_req
    };
    let skip_res = RippleArbitrationEngine::evaluate(&tl, &skip_req).map_err(|e| e.to_string())?;
    assert_eq!(skip_res.verdict, ArbitrationVerdict::ApprovedWithSkips);
    assert!(skip_res.diff.skipped_tracks.contains(&TrackId(2)));
    assert!(skip_res.diff.affected_tracks.contains(&TrackId(1)));

    let override_req = RippleEditRequest {
        conflict_policy: LockConflictPolicy::ForceOverrideSoftLock,
        ..base_req
    };
    let override_res =
        RippleArbitrationEngine::evaluate(&tl, &override_req).map_err(|e| e.to_string())?;
    assert_eq!(override_res.verdict, ArbitrationVerdict::ApprovedWithSkips);
    assert!(override_res.diff.affected_tracks.contains(&TrackId(2)));

    if let Some(t2) = tl.tracks.get_mut(&TrackId(2)) {
        t2.lock_state = TrackLockState::FullLocked;
    }
    let hard_res =
        RippleArbitrationEngine::evaluate(&tl, &override_req).map_err(|e| e.to_string())?;
    assert_eq!(hard_res.verdict, ArbitrationVerdict::Blocked);
    Ok(())
}

#[test]
fn sync_lock_mismatch_blocks_skip_and_single_track_drift() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    if let Some(t2) = tl.tracks.get_mut(&TrackId(2)) {
        t2.lock_state = TrackLockState::FullLocked;
        t2.sync_lock = SyncLockMode::TrackGroupSync;
    }

    let skip_req = RippleEditRequest {
        operation_id: 6,
        scope: RippleScope::TrackGroup(GroupId(10)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 60,
            duration_tick: 20,
        },
        automation_policy: AutomationFollowPolicy::Frozen,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::SkipLockedTracks,
    };

    let res = RippleArbitrationEngine::evaluate(&tl, &skip_req).map_err(|e| e.to_string())?;
    assert_eq!(res.verdict, ArbitrationVerdict::Blocked);
    assert!(res.diff.diagnostics.iter().any(|d| matches!(
        d.kind,
        ConflictKind::SyncLockMismatch {
            blocked_track_id: TrackId(2),
            sync_mode: SyncLockMode::TrackGroupSync,
            ..
        }
    )));

    if let Some(t3) = tl.tracks.get_mut(&TrackId(3)) {
        t3.lock_state = TrackLockState::PositionLocked;
        t3.sync_lock = SyncLockMode::GlobalSync;
    }
    let single_req = RippleEditRequest {
        operation_id: 7,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 120,
            duration_tick: 15,
        },
        automation_policy: AutomationFollowPolicy::Frozen,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let single_res =
        RippleArbitrationEngine::evaluate(&tl, &single_req).map_err(|e| e.to_string())?;
    assert_eq!(single_res.verdict, ArbitrationVerdict::Blocked);
    assert!(single_res.diff.diagnostics.iter().any(|d| matches!(
        d.kind,
        ConflictKind::SyncLockMismatch {
            blocked_track_id: TrackId(3),
            sync_mode: SyncLockMode::GlobalSync,
            ..
        }
    )));
    Ok(())
}

#[test]
fn locked_group_and_locked_marker_interception() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    if let Some(g) = tl.groups.get_mut(&GroupId(10)) {
        g.ripple_coupled = true;
        g.locked = true;
    }

    let req = RippleEditRequest {
        operation_id: 8,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 100,
            duration_tick: 20,
        },
        automation_policy: AutomationFollowPolicy::Frozen,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let res = RippleArbitrationEngine::evaluate(&tl, &req).map_err(|e| e.to_string())?;
    assert_eq!(res.verdict, ArbitrationVerdict::Blocked);
    assert!(res.diff.diagnostics.iter().any(|d| matches!(
        d.kind,
        ConflictKind::GroupLocked {
            group_id: GroupId(10)
        }
    )));

    if let Some(g) = tl.groups.get_mut(&GroupId(10)) {
        g.locked = false;
        g.ripple_coupled = false;
    }
    if let Some(m) = tl.markers.get_mut(&MarkerId(2)) {
        m.locked = true;
    }
    let marker_req = RippleEditRequest {
        operation_id: 9,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 100,
            duration_tick: 20,
        },
        automation_policy: AutomationFollowPolicy::Frozen,
        marker_policy: MarkerFollowPolicy::FollowMatchingScope,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let marker_res =
        RippleArbitrationEngine::evaluate(&tl, &marker_req).map_err(|e| e.to_string())?;
    assert_eq!(marker_res.verdict, ArbitrationVerdict::Blocked);
    assert!(marker_res.diff.diagnostics.iter().any(|d| matches!(
        d.kind,
        ConflictKind::MarkerLocked {
            marker_id: MarkerId(2),
            ..
        }
    )));
    Ok(())
}

#[test]
fn error_validation_and_deterministic_audit_fingerprint() -> Result<(), String> {
    let mut tl = build_base_timeline()?;
    let zero_req = RippleEditRequest {
        operation_id: 10,
        scope: RippleScope::AllTracks,
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 0,
            duration_tick: 0,
        },
        automation_policy: AutomationFollowPolicy::Frozen,
        marker_policy: MarkerFollowPolicy::Frozen,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let err = RippleArbitrationEngine::evaluate(&tl, &zero_req);
    assert_eq!(err, Err(RippleSpecError::ZeroDurationEdit));

    let valid_req = RippleEditRequest {
        operation_id: 11,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleEditKind::RippleInsert {
            insert_at_tick: 50,
            duration_tick: 10,
        },
        automation_policy: AutomationFollowPolicy::FollowAllInScope,
        marker_policy: MarkerFollowPolicy::FollowMatchingScope,
        conflict_policy: LockConflictPolicy::StrictAbort,
    };
    let r1 = RippleArbitrationEngine::evaluate(&tl, &valid_req).map_err(|e| e.to_string())?;
    let r2 = RippleArbitrationEngine::evaluate(&tl, &valid_req).map_err(|e| e.to_string())?;
    assert_eq!(r1.diff.audit_fingerprint, r2.diff.audit_fingerprint);
    assert_ne!(r1.diff.audit_fingerprint, 0);

    let applied =
        RippleArbitrationEngine::execute(&mut tl, &valid_req).map_err(|e| e.to_string())?;
    if let Some(clip) = tl.clips.get_mut(&ClipId(101)) {
        clip.end_tick = 999;
    }
    let revert_err = RippleArbitrationEngine::undo(&mut tl, &applied.diff);
    assert!(matches!(
        revert_err,
        Err(RippleSpecError::StateMismatchForDiff(_))
    ));
    Ok(())
}
