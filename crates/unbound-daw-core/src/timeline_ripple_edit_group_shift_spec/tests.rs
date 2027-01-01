use super::*;

fn sample_snapshot() -> RippleShiftSnapshot {
    let mut track_ids = BTreeSet::new();
    track_ids.insert(1);
    track_ids.insert(2);
    track_ids.insert(3);

    let mut members = BTreeSet::new();
    members.insert(1);
    members.insert(2);

    let mut groups = BTreeMap::new();
    groups.insert(
        10,
        EditGroup {
            group_id: 10,
            name: "鼓组编组".to_string(),
            lock_mode: GroupLockMode::Unlocked,
            follow_ripple: true,
            member_track_ids: members,
        },
    );

    let clips = vec![
        TimelineClip {
            clip_id: 101,
            track_id: 1,
            start_frame: 1_000,
            len_frames: 2_000,
            fade_in_frames: 100,
            fade_out_frames: 100,
            locked: false,
            priority: 1,
        },
        TimelineClip {
            clip_id: 102,
            track_id: 1,
            start_frame: 5_000,
            len_frames: 3_000,
            fade_in_frames: 120,
            fade_out_frames: 120,
            locked: false,
            priority: 1,
        },
        TimelineClip {
            clip_id: 201,
            track_id: 2,
            start_frame: 5_500,
            len_frames: 2_500,
            fade_in_frames: 80,
            fade_out_frames: 80,
            locked: false,
            priority: 1,
        },
        TimelineClip {
            clip_id: 301,
            track_id: 3,
            start_frame: 5_200,
            len_frames: 2_000,
            fade_in_frames: 0,
            fade_out_frames: 0,
            locked: false,
            priority: 1,
        },
    ];

    let automation_points = vec![
        AutomationAnchor {
            point_id: 1,
            track_id: 1,
            frame: 5_000,
            value: 0.75,
            locked: false,
        },
        AutomationAnchor {
            point_id: 2,
            track_id: 2,
            frame: 6_000,
            value: 0.5,
            locked: false,
        },
        AutomationAnchor {
            point_id: 3,
            track_id: 3,
            frame: 5_500,
            value: 0.25,
            locked: false,
        },
    ];

    let markers = vec![
        TimelineMarker {
            marker_id: 1,
            frame: 2_000,
            label: "前奏".to_string(),
            locked: false,
        },
        TimelineMarker {
            marker_id: 2,
            frame: 5_000,
            label: "主歌".to_string(),
            locked: false,
        },
    ];

    let tempo_events = vec![TempoAnchor {
        event_id: 1,
        frame: 5_000,
        bpm: 120.0,
        locked: false,
    }];

    let time_signatures = vec![TimeSigAnchor {
        event_id: 1,
        frame: 5_000,
        numerator: 4,
        denominator: 4,
        locked: false,
    }];

    RippleShiftSnapshot {
        track_ids,
        groups,
        clips,
        automation_points,
        markers,
        tempo_events,
        time_signatures,
    }
}

#[test]
fn group_linked_insert_delay_preserves_relative_offsets_and_roundtrips()
-> Result<(), RippleGroupShiftError> {
    let mut config = RippleShiftConfig::default();
    config.sync_tempo_map = true;
    config.sync_time_signatures = true;

    let snapshot = sample_snapshot();
    let request = RippleShiftRequest {
        anchor_frame: 4_500,
        delta_frames: 2_000,
        direction: ShiftDirection::InsertDelay,
        source_track_id: 1,
        cut_start_frame: None,
        cut_len_frames: 0,
    };

    let plan = plan_ripple_group_shift(&config, &snapshot, &request)?;
    assert_eq!(plan.shifted_clip_count, 2);
    assert_eq!(plan.shifted_anchor_count, 5);
    assert_eq!(plan.resolved_tracks.len(), 2);
    assert!(plan.resolved_tracks.contains(&1));
    assert!(plan.resolved_tracks.contains(&2));
    assert!(!plan.resolved_tracks.contains(&3));

    for chk in &plan.offset_checks {
        assert!(chk.preserved);
        assert_eq!(chk.before_offset, chk.after_offset);
    }

    let applied = apply_ripple_group_shift(&snapshot, &plan)?;
    let back_req = invert_ripple_shift_plan(&plan)?;
    let back_snapshot = RippleShiftSnapshot {
        track_ids: snapshot.track_ids.clone(),
        groups: snapshot.groups.clone(),
        clips: applied.clips,
        automation_points: applied.automation_points,
        markers: applied.markers,
        tempo_events: applied.tempo_events,
        time_signatures: applied.time_signatures,
    };
    let back_plan = plan_ripple_group_shift(&config, &back_snapshot, &back_req)?;
    let restored = apply_ripple_group_shift(&back_snapshot, &back_plan)?;
    assert_eq!(restored.digest_fnv1a64, compute_snapshot_digest(&snapshot));
    Ok(())
}

#[test]
fn locked_group_blocks_ripple_shift_with_chinese_error() {
    let config = RippleShiftConfig::default();
    let mut snapshot = sample_snapshot();
    if let Some(group) = snapshot.groups.get_mut(&10) {
        group.lock_mode = GroupLockMode::PositionLocked;
    }
    let request = RippleShiftRequest {
        anchor_frame: 4_500,
        delta_frames: 1_000,
        direction: ShiftDirection::InsertDelay,
        source_track_id: 1,
        cut_start_frame: None,
        cut_len_frames: 0,
    };

    let err = plan_ripple_group_shift(&config, &snapshot, &request).err();
    assert!(matches!(
        err,
        Some(RippleGroupShiftError::LockedGroupConflict {
            group_id: 10,
            lock_mode: GroupLockMode::PositionLocked
        })
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("位置锁定"));
    }
}

#[test]
fn delete_close_gap_removes_cut_clip_and_handles_collision_trim()
-> Result<(), RippleGroupShiftError> {
    let mut config = RippleShiftConfig::default();
    config.collision_policy = CollisionPolicy::TrimEarlier;
    config.preserve_relative_group_offsets = false;

    let mut snapshot = sample_snapshot();
    snapshot.clips.push(TimelineClip {
        clip_id: 103,
        track_id: 1,
        start_frame: 3_100,
        len_frames: 800,
        fade_in_frames: 50,
        fade_out_frames: 50,
        locked: false,
        priority: 1,
    });

    let request = RippleShiftRequest {
        anchor_frame: 3_000,
        delta_frames: 2_500,
        direction: ShiftDirection::DeleteCloseGap,
        source_track_id: 1,
        cut_start_frame: Some(3_000),
        cut_len_frames: 1_000,
    };

    let plan = plan_ripple_group_shift(&config, &snapshot, &request)?;
    assert_eq!(plan.removed_count, 1);
    assert!(plan.trimmed_count >= 1);

    let applied = apply_ripple_group_shift(&snapshot, &plan)?;
    assert!(!applied.clips.iter().any(|c| c.clip_id == 103));
    if let Some(c101) = applied.clips.iter().find(|c| c.clip_id == 101) {
        assert_eq!(c101.start_frame, 1_000);
        assert_eq!(c101.len_frames, 1_500);
    }
    Ok(())
}

#[test]
fn reject_overlap_reports_clip_collision() {
    let config = RippleShiftConfig::default();
    let snapshot = sample_snapshot();
    let request = RippleShiftRequest {
        anchor_frame: 4_500,
        delta_frames: 2_500,
        direction: ShiftDirection::DeleteCloseGap,
        source_track_id: 1,
        cut_start_frame: None,
        cut_len_frames: 0,
    };

    let err = plan_ripple_group_shift(&config, &snapshot, &request).err();
    assert!(matches!(
        err,
        Some(RippleGroupShiftError::ClipCollision {
            track_id: 1,
            earlier_clip_id: 101,
            later_clip_id: 102,
            overlap_frames: 500
        })
    ));
}

#[test]
fn boundary_policies_clamp_and_truncate_safely() -> Result<(), RippleGroupShiftError> {
    let mut snapshot = sample_snapshot();
    snapshot.clips.retain(|c| c.clip_id == 102);

    let mut clamp_cfg = RippleShiftConfig::default();
    clamp_cfg.timeline_end_frame = 9_000;
    clamp_cfg.boundary_policy = BoundaryPolicy::ClampToZero;
    let req = RippleShiftRequest {
        anchor_frame: 4_000,
        delta_frames: 2_000,
        direction: ShiftDirection::InsertDelay,
        source_track_id: 1,
        cut_start_frame: None,
        cut_len_frames: 0,
    };
    let clamp_plan = plan_ripple_group_shift(&clamp_cfg, &snapshot, &req)?;
    assert_eq!(clamp_plan.clamped_count, 1);
    let clamped = apply_ripple_group_shift(&snapshot, &clamp_plan)?;
    assert_eq!(clamped.clips[0].start_frame, 6_000);
    assert_eq!(clamped.clips[0].len_frames, 3_000);

    let mut trunc_cfg = clamp_cfg;
    trunc_cfg.boundary_policy = BoundaryPolicy::TruncateTail;
    let trunc_plan = plan_ripple_group_shift(&trunc_cfg, &snapshot, &req)?;
    assert_eq!(trunc_plan.trimmed_count, 1);
    let truncated = apply_ripple_group_shift(&snapshot, &trunc_plan)?;
    assert_eq!(truncated.clips[0].start_frame, 7_000);
    assert_eq!(truncated.clips[0].len_frames, 2_000);
    Ok(())
}

#[test]
fn config_and_snapshot_validation_enforce_chinese_errors() {
    let mut bad_cfg = RippleShiftConfig::default();
    bad_cfg.sample_rate_hz = 1_000;
    let err = validate_config(&bad_cfg).err();
    assert!(matches!(
        err,
        Some(RippleGroupShiftError::InvalidSampleRate { rate_hz: 1_000 })
    ));

    let cfg = RippleShiftConfig::default();
    let mut snap = sample_snapshot();
    snap.time_signatures.push(TimeSigAnchor {
        event_id: 99,
        frame: 0,
        numerator: 4,
        denominator: 3,
        locked: false,
    });
    let err2 = validate_snapshot(&cfg, &snap).err();
    assert!(matches!(
        err2,
        Some(RippleGroupShiftError::InvalidTimeSignature {
            event_id: 99,
            numerator: 4,
            denominator: 3
        })
    ));
    if let Some(e) = err2 {
        assert!(e.message_zh().contains("无效"));
    }
}

#[test]
fn deterministic_digest_and_enum_labels_are_complete() -> Result<(), RippleGroupShiftError> {
    let config = RippleShiftConfig::default();
    let snapshot = sample_snapshot();
    let request = RippleShiftRequest {
        anchor_frame: 4_500,
        delta_frames: 1_000,
        direction: ShiftDirection::InsertDelay,
        source_track_id: 1,
        cut_start_frame: None,
        cut_len_frames: 0,
    };
    let p1 = plan_ripple_group_shift(&config, &snapshot, &request)?;
    let p2 = plan_ripple_group_shift(&config, &snapshot, &request)?;
    assert_eq!(p1.digest_fnv1a64, p2.digest_fnv1a64);
    assert_eq!(RippleScope::GroupLinked.label_zh(), "编组联动");
    assert_eq!(ShiftDirection::InsertDelay.label_zh(), "后移插入");
    assert_eq!(BoundaryPolicy::StrictReject.label_zh(), "严格拒绝");
    assert_eq!(GroupLockMode::FullLocked.label_zh(), "完全锁定");
    assert_eq!(AnchorSyncKind::AutomationPoint.label_zh(), "自动化点");
    assert_eq!(CollisionPolicy::TrimLater.label_zh(), "裁剪后项");
    assert_eq!(
        ShiftOutcomeStatus::RemovedInGap.label_zh(),
        "落入删除区间移除"
    );
    Ok(())
}
