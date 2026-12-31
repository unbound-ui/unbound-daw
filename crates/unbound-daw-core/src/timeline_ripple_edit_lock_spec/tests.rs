use super::*;

fn sample_snapshot() -> Result<TimelineSnapshot, RippleEditError> {
    let tracks = vec![
        TimelineTrackSpec::new(1, "人声主轨", LockKind::Unlocked).with_sync_group(10),
        TimelineTrackSpec::new(2, "伴奏吉他", LockKind::Unlocked).with_sync_group(10),
        TimelineTrackSpec::new(3, "旁白底噪", LockKind::Unlocked),
    ];
    let clips = vec![
        TimelineClipSpec::new(101, 1, 0, 100)?,
        TimelineClipSpec::new(102, 1, 120, 80)?,
        TimelineClipSpec::new(103, 1, 250, 100)?,
        TimelineClipSpec::new(201, 2, 50, 200)?,
        TimelineClipSpec::new(301, 3, 200, 100)?,
    ];
    let markers = vec![
        TimelineMarkerSpec::new(1, 80, false, "前奏"),
        TimelineMarkerSpec::new(2, 150, false, "主歌"),
        TimelineMarkerSpec::new(3, 260, true, "锁定标记"),
    ];
    Ok(TimelineSnapshot {
        tracks,
        clips,
        markers,
    })
}

#[test]
fn ripple_delete_range_shifts_clips_and_splits_straddling() -> Result<(), RippleEditError> {
    let snap = sample_snapshot()?;
    let policy = RipplePolicy::default_all_tracks();
    let op = RippleOperation::DeleteRange {
        start: 100,
        end: 180,
    };

    let plan = plan_ripple_edit(&snap, op, &policy)?;
    let after = apply_ripple_plan(&snap, &plan)?;
    verify_ripple_invariants(&snap, &after, &plan)?;

    let summary = summarize_ripple_plan(&plan);
    assert_eq!(summary.net_delta, -80);
    assert_eq!(summary.split_clips, 1);
    assert_eq!(summary.trimmed_clips, 1);
    assert_eq!(summary.shifted_clips, 2);
    assert_eq!(summary.deleted_markers, 1);
    assert_eq!(summary.shifted_markers, 0);

    let c103 = after
        .clips
        .iter()
        .find(|c| c.id == 103)
        .ok_or(RippleEditError::ClipNotFound(103))?;
    assert_eq!(c103.start, 170);

    let c301 = after
        .clips
        .iter()
        .find(|c| c.id == 301)
        .ok_or(RippleEditError::ClipNotFound(301))?;
    assert_eq!(c301.start, 120);

    let c201_left = after
        .clips
        .iter()
        .find(|c| c.id == 201)
        .ok_or(RippleEditError::ClipNotFound(201))?;
    assert_eq!(c201_left.start, 50);
    assert_eq!(c201_left.duration, 50);

    let c201_right = after
        .clips
        .iter()
        .find(|c| c.track_id == 2 && c.id != 201)
        .ok_or(RippleEditError::ClipNotFound(201))?;
    assert_eq!(c201_right.start, 100);
    assert_eq!(c201_right.duration, 70);
    assert_eq!(c201_right.source_offset, 130);

    let m3 = after
        .markers
        .iter()
        .find(|m| m.id == 3)
        .ok_or(RippleEditError::EmptyTrackList)?;
    assert_eq!(m3.position, 260);
    Ok(())
}

#[test]
fn ripple_insert_gap_and_inverse_operation() -> Result<(), RippleEditError> {
    let snap = TimelineSnapshot {
        tracks: vec![TimelineTrackSpec::new(1, "主轨", LockKind::Unlocked)],
        clips: vec![
            TimelineClipSpec::new(1, 1, 0, 100)?,
            TimelineClipSpec::new(2, 1, 120, 80)?,
        ],
        markers: vec![TimelineMarkerSpec::new(1, 150, false, "副歌")],
    };
    let policy = RipplePolicy {
        mode: RippleMode::AllTracks,
        lock_conflict: LockConflictPolicy::AbortOnLocked,
        straddling: StraddlingClipPolicy::SplitAndShift,
        marker_sync: MarkerSyncPolicy::FollowAll,
        anchor_track_id: None,
        preserve_crossfades: true,
    };

    let insert_op = RippleOperation::InsertGap {
        at: 100,
        duration: 50,
    };
    let insert_plan = plan_ripple_edit(&snap, insert_op, &policy)?;
    let mid = apply_ripple_plan(&snap, &insert_plan)?;
    verify_ripple_invariants(&snap, &mid, &insert_plan)?;

    assert_eq!(mid.clips[1].start, 170);
    assert_eq!(mid.markers[0].position, 200);

    let undo_op = inverse_operation_for_gap(100, 50)?;
    let undo_plan = plan_ripple_edit(&mid, undo_op, &policy)?;
    let restored = apply_ripple_plan(&mid, &undo_plan)?;
    verify_ripple_invariants(&mid, &restored, &undo_plan)?;

    assert_eq!(restored, snap);
    Ok(())
}

#[test]
fn lock_conflict_abort_on_locked_returns_chinese_error() -> Result<(), RippleEditError> {
    let mut snap = sample_snapshot()?;
    snap.tracks[1].lock = LockKind::HardLock;
    let policy = RipplePolicy::default_all_tracks();
    let op = RippleOperation::InsertGap {
        at: 100,
        duration: 40,
    };

    let err = plan_ripple_edit(&snap, op, &policy).err();
    assert_eq!(
        err,
        Some(RippleEditError::TrackLocked {
            track_id: 2,
            policy: LockKind::HardLock
        })
    );
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("硬锁定"));
        assert!(msg.contains("轨道 2"));
    }
    Ok(())
}

#[test]
fn lock_conflict_skip_locked_preserves_locked_track_and_holds_markers()
-> Result<(), RippleEditError> {
    let mut snap = sample_snapshot()?;
    snap.tracks[1].lock = LockKind::HardLock;
    let policy = RipplePolicy {
        mode: RippleMode::AllTracks,
        lock_conflict: LockConflictPolicy::SkipLockedTracks,
        straddling: StraddlingClipPolicy::SplitAndShift,
        marker_sync: MarkerSyncPolicy::FollowUnlockedOnly,
        anchor_track_id: None,
        preserve_crossfades: true,
    };
    let op = RippleOperation::InsertGap {
        at: 100,
        duration: 50,
    };

    let plan = plan_ripple_edit(&snap, op, &policy)?;
    let after = apply_ripple_plan(&snap, &plan)?;
    verify_ripple_invariants(&snap, &after, &plan)?;

    assert!(plan.has_lock_conflicts);
    assert_eq!(plan.skipped_tracks.len(), 1);
    assert_eq!(plan.skipped_tracks[0].track_id, 2);

    let c201 = after
        .clips
        .iter()
        .find(|c| c.id == 201)
        .ok_or(RippleEditError::ClipNotFound(201))?;
    assert_eq!(c201.start, 50);

    let m2 = after
        .markers
        .iter()
        .find(|m| m.id == 2)
        .ok_or(RippleEditError::EmptyTrackList)?;
    assert_eq!(m2.position, 150);
    Ok(())
}

#[test]
fn sync_group_blocked_when_member_track_locked() -> Result<(), RippleEditError> {
    let mut snap = sample_snapshot()?;
    snap.tracks[1].lock = LockKind::SoftLock;
    let policy = RipplePolicy {
        mode: RippleMode::SyncGroup(10),
        lock_conflict: LockConflictPolicy::BlockSyncGroup,
        straddling: StraddlingClipPolicy::SplitAndShift,
        marker_sync: MarkerSyncPolicy::Ignore,
        anchor_track_id: None,
        preserve_crossfades: true,
    };
    let op = RippleOperation::InsertGap {
        at: 50,
        duration: 20,
    };

    let err = plan_ripple_edit(&snap, op, &policy).err();
    assert_eq!(
        err,
        Some(RippleEditError::SyncGroupBlockedByLock {
            group_id: 10,
            locked_track_id: 2
        })
    );
    Ok(())
}

#[test]
fn ripple_delete_clip_in_single_track_mode() -> Result<(), RippleEditError> {
    let snap = sample_snapshot()?;
    let policy = RipplePolicy {
        mode: RippleMode::SingleTrack,
        lock_conflict: LockConflictPolicy::AbortOnLocked,
        straddling: StraddlingClipPolicy::SplitAndShift,
        marker_sync: MarkerSyncPolicy::Ignore,
        anchor_track_id: None,
        preserve_crossfades: true,
    };
    let op = RippleOperation::RippleDeleteClip { clip_id: 102 };

    let plan = plan_ripple_edit(&snap, op, &policy)?;
    let after = apply_ripple_plan(&snap, &plan)?;
    verify_ripple_invariants(&snap, &after, &plan)?;

    assert_eq!(plan.affected_tracks, vec![1]);
    assert!(after.clips.iter().all(|c| c.id != 102));

    let c103 = after
        .clips
        .iter()
        .find(|c| c.id == 103)
        .ok_or(RippleEditError::ClipNotFound(103))?;
    assert_eq!(c103.start, 170);

    let c301 = after
        .clips
        .iter()
        .find(|c| c.id == 301)
        .ok_or(RippleEditError::ClipNotFound(301))?;
    assert_eq!(c301.start, 200);
    Ok(())
}

#[test]
fn all_tracks_locked_and_mode_off_are_rejected() -> Result<(), RippleEditError> {
    let snap = TimelineSnapshot {
        tracks: vec![TimelineTrackSpec::new(1, "锁定轨", LockKind::EditOnlyLock)],
        clips: vec![TimelineClipSpec::new(1, 1, 0, 100)?],
        markers: vec![],
    };
    let mut policy = RipplePolicy::default_all_tracks();
    policy.lock_conflict = LockConflictPolicy::SkipLockedTracks;

    assert_eq!(
        plan_ripple_edit(
            &snap,
            RippleOperation::InsertGap {
                at: 10,
                duration: 20
            },
            &policy
        )
        .err(),
        Some(RippleEditError::AllTracksBlockedByLock)
    );

    policy.mode = RippleMode::Off;
    assert_eq!(
        plan_ripple_edit(
            &snap,
            RippleOperation::InsertGap {
                at: 10,
                duration: 20
            },
            &policy
        )
        .err(),
        Some(RippleEditError::RippleModeOff)
    );
    Ok(())
}

#[test]
fn slip_gap_signed_delta_and_fade_clamping() -> Result<(), RippleEditError> {
    let mut clip = TimelineClipSpec::new(1, 1, 100, 100)?;
    clip.fade_in = 30;
    clip.fade_out = 40;
    let snap = TimelineSnapshot {
        tracks: vec![TimelineTrackSpec::new(1, "人声", LockKind::Unlocked)],
        clips: vec![clip],
        markers: vec![],
    };
    let policy = RipplePolicy {
        mode: RippleMode::AllTracks,
        lock_conflict: LockConflictPolicy::AbortOnLocked,
        straddling: StraddlingClipPolicy::TrimAndShift,
        marker_sync: MarkerSyncPolicy::Ignore,
        anchor_track_id: None,
        preserve_crossfades: true,
    };

    let shrink_op = RippleOperation::SlipGap {
        at: 120,
        delta: -60,
    };
    let plan = plan_ripple_edit(&snap, shrink_op, &policy)?;
    let after = apply_ripple_plan(&snap, &plan)?;
    assert_eq!(after.clips[0].duration, 40);
    assert_eq!(after.clips[0].fade_in, 30);
    assert_eq!(after.clips[0].fade_out, 10);

    assert_eq!(
        plan_ripple_edit(&snap, RippleOperation::SlipGap { at: 0, delta: 0 }, &policy).err(),
        Some(RippleEditError::InvalidOperationDelta)
    );
    Ok(())
}

#[test]
fn validation_rejects_duplicates_and_overflow() -> Result<(), RippleEditError> {
    let snap = TimelineSnapshot {
        tracks: vec![
            TimelineTrackSpec::new(1, "A", LockKind::Unlocked),
            TimelineTrackSpec::new(1, "B", LockKind::Unlocked),
        ],
        clips: vec![],
        markers: vec![],
    };
    assert_eq!(
        snap.validate().err(),
        Some(RippleEditError::DuplicateTrackId(1))
    );
    assert_eq!(
        TimelineClipSpec::new(1, 1, u64::MAX - 5, 10).err(),
        Some(RippleEditError::ClipPositionOverflow { clip_id: 1 })
    );
    assert!(!can_ripple_track(&TimelineTrackSpec::new(
        1,
        "L",
        LockKind::SoftLock
    )));
    assert!(can_ripple_track(&TimelineTrackSpec::new(
        2,
        "U",
        LockKind::Unlocked
    )));
    Ok(())
}
