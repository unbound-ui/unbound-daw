use super::*;

fn make_clip(id: u64, start: u64, end: u64, offset: u64) -> RippleClip {
    RippleClip {
        clip_id: ClipId(id),
        start_tick: start,
        end_tick: end,
        source_offset_ticks: offset,
    }
}

fn make_point(id: u64, tick: u64, value_milli: i64) -> RippleAutomationPoint {
    RippleAutomationPoint {
        point_id: AutomationPointId(id),
        tick,
        value_milli,
    }
}

fn make_track(
    id: u64,
    locked: bool,
    frozen: bool,
    group_id: Option<u32>,
    clips: Vec<RippleClip>,
    points: Vec<RippleAutomationPoint>,
) -> RippleTrackState {
    RippleTrackState {
        track_id: TrackId(id),
        locked,
        frozen,
        group_id: group_id.map(EditGroupId),
        clips,
        automation_points: points,
    }
}

fn build_snapshot(
    tracks: Vec<RippleTrackState>,
    markers: Vec<(u64, u64)>,
) -> RippleTimelineSnapshot {
    let mut track_map = BTreeMap::new();
    for track in tracks {
        track_map.insert(track.track_id, track);
    }
    let mut marker_map = BTreeMap::new();
    for (id, tick) in markers {
        marker_map.insert(
            MarkerId(id),
            RippleMarker {
                marker_id: MarkerId(id),
                tick,
            },
        );
    }
    RippleTimelineSnapshot {
        tracks: track_map,
        markers: marker_map,
    }
}

#[test]
fn single_track_ripple_delete_closes_gap_and_preserves_other_tracks() -> Result<(), GapCloseError> {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![
            make_clip(10, 0, 100, 0),
            make_clip(11, 100, 200, 0),
            make_clip(12, 200, 350, 50),
        ],
        vec![
            make_point(100, 50, 1000),
            make_point(101, 150, 500),
            make_point(102, 250, 800),
        ],
    );
    let t2 = make_track(
        2,
        false,
        false,
        None,
        vec![make_clip(20, 200, 300, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1, t2], vec![(1, 50), (2, 120), (3, 280)]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: true,
        next_synthetic_clip_id: 900,
    };

    let plan = plan_ripple_delete(&snapshot, &req)?;
    assert_eq!(plan.gap_ticks, 100);
    assert_eq!(plan.affected_tracks, BTreeSet::from([TrackId(1)]));
    assert_eq!(plan.removed_marker_ids, BTreeSet::from([MarkerId(2)]));
    assert_eq!(plan.shifted_marker_count, 1);

    let after_t1 = plan
        .after_snapshot
        .tracks
        .get(&TrackId(1))
        .ok_or(GapCloseError::TargetTrackNotFound(TrackId(1)))?;
    assert_eq!(after_t1.clips.len(), 2);
    assert_eq!(after_t1.clips[1].clip_id, ClipId(12));
    assert_eq!(after_t1.clips[1].start_tick, 100);
    assert_eq!(after_t1.clips[1].end_tick, 250);
    assert_eq!(after_t1.clips[1].source_offset_ticks, 50);

    assert_eq!(after_t1.automation_points.len(), 2);
    assert_eq!(after_t1.automation_points[1].tick, 150);

    let after_t2 = plan
        .after_snapshot
        .tracks
        .get(&TrackId(2))
        .ok_or(GapCloseError::TargetTrackNotFound(TrackId(2)))?;
    assert_eq!(after_t2.clips[0].start_tick, 200);
    assert_eq!(compute_total_shifted_entities(&plan), 3);
    Ok(())
}

#[test]
fn all_unlocked_tracks_skips_locked_and_frozen_tracks() -> Result<(), GapCloseError> {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(1, 200, 400, 0)],
        vec![],
    );
    let t2 = make_track(
        2,
        true,
        false,
        None,
        vec![make_clip(2, 200, 400, 0)],
        vec![],
    );
    let t3 = make_track(
        3,
        false,
        true,
        None,
        vec![make_clip(3, 200, 400, 0)],
        vec![],
    );
    let t4 = make_track(
        4,
        false,
        false,
        None,
        vec![make_clip(4, 200, 400, 0)],
        vec![],
    );

    let snapshot = build_snapshot(vec![t1, t2, t3, t4], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 50,
        end_tick: 150,
        scope: RippleDeleteScope::AllUnlockedTracks,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 500,
    };

    let plan = plan_ripple_delete(&snapshot, &req)?;
    assert_eq!(
        plan.affected_tracks,
        BTreeSet::from([TrackId(1), TrackId(4)])
    );
    assert_eq!(
        plan.skipped_protected_tracks,
        BTreeSet::from([TrackId(2), TrackId(3)])
    );
    assert_eq!(
        plan.after_snapshot
            .tracks
            .get(&TrackId(1))
            .map(|t| t.clips[0].start_tick),
        Some(100)
    );
    assert_eq!(
        plan.after_snapshot
            .tracks
            .get(&TrackId(2))
            .map(|t| t.clips[0].start_tick),
        Some(200)
    );
    assert_eq!(
        plan.after_snapshot
            .tracks
            .get(&TrackId(3))
            .map(|t| t.clips[0].start_tick),
        Some(200)
    );
    assert_eq!(
        plan.after_snapshot
            .tracks
            .get(&TrackId(4))
            .map(|t| t.clips[0].start_tick),
        Some(100)
    );
    Ok(())
}

#[test]
fn abort_policy_rejects_locked_track_in_edit_group() {
    let t1 = make_track(
        1,
        false,
        false,
        Some(7),
        vec![make_clip(1, 300, 400, 0)],
        vec![],
    );
    let t2 = make_track(
        2,
        true,
        false,
        Some(7),
        vec![make_clip(2, 300, 400, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1, t2], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
        scope: RippleDeleteScope::EditGroup(EditGroupId(7)),
        locked_policy: LockedTrackPolicy::AbortOnProtectedConflict,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 100,
    };

    let err = plan_ripple_delete(&snapshot, &req);
    assert_eq!(err, Err(GapCloseError::ProtectedTrackConflict(TrackId(2))));
}

#[test]
fn anchor_track_protected_is_always_rejected() {
    let t1 = make_track(
        1,
        false,
        true,
        None,
        vec![make_clip(1, 100, 200, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 0,
        end_tick: 50,
        scope: RippleDeleteScope::AllUnlockedTracks,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 10,
    };

    assert_eq!(
        plan_ripple_delete(&snapshot, &req),
        Err(GapCloseError::ProtectedTrackConflict(TrackId(1)))
    );
}

#[test]
fn spanning_clip_split_and_close_gap_updates_source_offset() -> Result<(), GapCloseError> {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(10, 0, 500, 20), make_clip(11, 500, 600, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 300,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 800,
    };

    let plan = plan_ripple_delete(&snapshot, &req)?;
    let after_t1 = plan
        .after_snapshot
        .tracks
        .get(&TrackId(1))
        .ok_or(GapCloseError::TargetTrackNotFound(TrackId(1)))?;
    assert_eq!(after_t1.clips.len(), 3);
    assert_eq!(after_t1.clips[0], make_clip(10, 0, 100, 20));
    assert_eq!(after_t1.clips[1], make_clip(800, 100, 300, 320));
    assert_eq!(after_t1.clips[2], make_clip(11, 300, 400, 0));

    let action = plan
        .track_actions
        .get(&TrackId(1))
        .ok_or(GapCloseError::TargetTrackNotFound(TrackId(1)))?;
    assert_eq!(action.split_clip_pairs.get(&ClipId(10)), Some(&ClipId(800)));
    Ok(())
}

#[test]
fn spanning_clip_reject_policy_returns_conflict() {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(10, 0, 500, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::RejectSpanningClip,
        ripple_markers: false,
        next_synthetic_clip_id: 99,
    };

    assert_eq!(
        plan_ripple_delete(&snapshot, &req),
        Err(GapCloseError::SpanningClipConflict {
            track_id: TrackId(1),
            clip_id: ClipId(10),
        })
    );
}

#[test]
fn partial_boundary_overlaps_trim_and_shift_cleanly() -> Result<(), GapCloseError> {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(1, 0, 150, 10), make_clip(2, 180, 300, 5)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 50,
    };

    let plan = plan_ripple_delete(&snapshot, &req)?;
    let after_t1 = plan
        .after_snapshot
        .tracks
        .get(&TrackId(1))
        .ok_or(GapCloseError::TargetTrackNotFound(TrackId(1)))?;
    assert_eq!(after_t1.clips[0], make_clip(1, 0, 100, 10));
    assert_eq!(after_t1.clips[1], make_clip(2, 100, 200, 25));
    Ok(())
}

#[test]
fn synthetic_id_conflict_and_invalid_ranges_are_rejected() {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(10, 0, 500, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1], vec![]);

    let empty_req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 100,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 10,
    };
    assert_eq!(
        plan_ripple_delete(&snapshot, &empty_req),
        Err(GapCloseError::EmptyDeletionRange)
    );

    let conflict_req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
        scope: RippleDeleteScope::SingleTrack,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 10,
    };
    assert_eq!(
        plan_ripple_delete(&snapshot, &conflict_req),
        Err(GapCloseError::SyntheticClipIdConflict(ClipId(10)))
    );
}

#[test]
fn postcondition_verification_detects_protected_track_mutation() -> Result<(), GapCloseError> {
    let t1 = make_track(
        1,
        false,
        false,
        None,
        vec![make_clip(1, 200, 300, 0)],
        vec![],
    );
    let t2 = make_track(
        2,
        true,
        false,
        None,
        vec![make_clip(2, 200, 300, 0)],
        vec![],
    );
    let snapshot = build_snapshot(vec![t1, t2], vec![]);
    let req = RippleDeleteRequest {
        anchor_track_id: TrackId(1),
        start_tick: 50,
        end_tick: 100,
        scope: RippleDeleteScope::AllUnlockedTracks,
        locked_policy: LockedTrackPolicy::SkipProtected,
        spanning_policy: SpanningClipPolicy::SplitAndCloseGap,
        ripple_markers: false,
        next_synthetic_clip_id: 99,
    };

    let mut plan = plan_ripple_delete(&snapshot, &req)?;
    if let Some(protected) = plan.after_snapshot.tracks.get_mut(&TrackId(2)) {
        protected.clips[0].start_tick = 150;
        protected.clips[0].end_tick = 250;
    }

    assert_eq!(
        verify_ripple_delete_postconditions(&snapshot, &req, &plan),
        Err(GapCloseError::PostConditionProtectedTrackMutated(TrackId(
            2
        )))
    );
    Ok(())
}

#[test]
fn error_display_messages_are_chinese() {
    let msg = GapCloseError::ProtectedTrackConflict(TrackId(42)).to_string();
    assert!(msg.contains("锁定或冻结"));
    assert!(msg.contains("42"));
    assert!(
        GapCloseError::EmptyDeletionRange
            .to_string()
            .contains("大于零")
    );
}
