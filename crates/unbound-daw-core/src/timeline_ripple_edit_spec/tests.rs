use std::collections::{BTreeMap, BTreeSet};

use super::{
    ClipId, EditGroup, EditGroupId, LinkedShiftKind, MarkerId, RippleEditEngine, RippleEditError,
    RippleEditPhase, RippleEditRequest, RippleOperationKind, RippleScope, TempoPoint, TempoPointId,
    TimelineClip, TimelineMarker, TimelineSnapshot, TimelineTrack, TrackId, apply_ripple_edit,
    preview_ripple_edit,
};

fn build_demo_snapshot() -> TimelineSnapshot {
    let mut snapshot = TimelineSnapshot::new(1);

    let mut t1_clips = BTreeMap::new();
    t1_clips.insert(
        ClipId(101),
        TimelineClip {
            id: ClipId(101),
            start_tick: 0,
            end_tick: 480,
            label: "人声甲".to_string(),
        },
    );
    t1_clips.insert(
        ClipId(102),
        TimelineClip {
            id: ClipId(102),
            start_tick: 480,
            end_tick: 960,
            label: "人声乙".to_string(),
        },
    );
    t1_clips.insert(
        ClipId(103),
        TimelineClip {
            id: ClipId(103),
            start_tick: 960,
            end_tick: 1920,
            label: "人声丙".to_string(),
        },
    );

    let mut t2_clips = BTreeMap::new();
    t2_clips.insert(
        ClipId(201),
        TimelineClip {
            id: ClipId(201),
            start_tick: 240,
            end_tick: 1200,
            label: "吉他长音".to_string(),
        },
    );
    t2_clips.insert(
        ClipId(202),
        TimelineClip {
            id: ClipId(202),
            start_tick: 1200,
            end_tick: 1680,
            label: "吉他尾奏".to_string(),
        },
    );

    let mut t3_clips = BTreeMap::new();
    t3_clips.insert(
        ClipId(301),
        TimelineClip {
            id: ClipId(301),
            start_tick: 960,
            end_tick: 1440,
            label: "锁定参考轨".to_string(),
        },
    );

    let mut t4_clips = BTreeMap::new();
    t4_clips.insert(
        ClipId(401),
        TimelineClip {
            id: ClipId(401),
            start_tick: 960,
            end_tick: 1440,
            label: "独立贝斯".to_string(),
        },
    );

    snapshot.tracks.insert(
        TrackId(1),
        TimelineTrack {
            id: TrackId(1),
            name: "主唱".to_string(),
            group_id: Some(EditGroupId(10)),
            locked: false,
            frozen: false,
            clips: t1_clips,
        },
    );
    snapshot.tracks.insert(
        TrackId(2),
        TimelineTrack {
            id: TrackId(2),
            name: "吉他".to_string(),
            group_id: Some(EditGroupId(10)),
            locked: false,
            frozen: false,
            clips: t2_clips,
        },
    );
    snapshot.tracks.insert(
        TrackId(3),
        TimelineTrack {
            id: TrackId(3),
            name: "参考".to_string(),
            group_id: Some(EditGroupId(10)),
            locked: true,
            frozen: false,
            clips: t3_clips,
        },
    );
    snapshot.tracks.insert(
        TrackId(4),
        TimelineTrack {
            id: TrackId(4),
            name: "贝斯".to_string(),
            group_id: None,
            locked: false,
            frozen: false,
            clips: t4_clips,
        },
    );

    let mut members = BTreeSet::new();
    members.insert(TrackId(1));
    members.insert(TrackId(2));
    members.insert(TrackId(3));
    snapshot.groups.insert(
        EditGroupId(10),
        EditGroup {
            id: EditGroupId(10),
            name: "乐队编组".to_string(),
            ripple_linked: true,
            member_tracks: members,
        },
    );

    snapshot.markers.insert(
        MarkerId(1),
        TimelineMarker {
            id: MarkerId(1),
            tick: 240,
            label: "前奏".to_string(),
        },
    );
    snapshot.markers.insert(
        MarkerId(2),
        TimelineMarker {
            id: MarkerId(2),
            tick: 720,
            label: "删除区标记".to_string(),
        },
    );
    snapshot.markers.insert(
        MarkerId(3),
        TimelineMarker {
            id: MarkerId(3),
            tick: 1200,
            label: "副歌".to_string(),
        },
    );

    snapshot.tempo_points.insert(
        TempoPointId(1),
        TempoPoint {
            id: TempoPointId(1),
            tick: 0,
            bpm: 120.0,
        },
    );
    snapshot.tempo_points.insert(
        TempoPointId(2),
        TempoPoint {
            id: TempoPointId(2),
            tick: 1200,
            bpm: 132.0,
        },
    );

    snapshot
}

#[test]
fn single_track_ripple_delete_removes_and_shifts() {
    let base = build_demo_snapshot();
    let req = RippleEditRequest {
        expected_revision: 1,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleOperationKind::Delete,
        anchor_tick: 480,
        duration_ticks: 480,
        shift_markers: false,
        shift_tempo_points: false,
    };

    let outcome = apply_ripple_edit(&base, &req);
    assert!(outcome.is_ok());
    let Ok(outcome) = outcome else {
        return;
    };

    assert_eq!(outcome.snapshot.revision, 2);
    assert_eq!(outcome.summary.phase, RippleEditPhase::Applied);
    assert!(outcome.summary.removed_clips.contains(&ClipId(102)));
    assert_eq!(outcome.summary.shifted_clip_count, 1);

    let t1 = outcome.snapshot.tracks.get(&TrackId(1));
    assert!(t1.is_some());
    if let Some(track) = t1 {
        assert!(!track.clips.contains_key(&ClipId(102)));
        assert_eq!(
            track
                .clips
                .get(&ClipId(103))
                .map(|c| (c.start_tick, c.end_tick)),
            Some((480, 1440))
        );
    }

    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(2))
            .and_then(|t| t.clips.get(&ClipId(202)))
            .map(|c| c.start_tick),
        Some(1200)
    );
}

#[test]
fn group_ripple_delete_skips_locked_and_shifts_markers_and_tempo() {
    let base = build_demo_snapshot();
    let req = RippleEditRequest {
        expected_revision: 1,
        scope: RippleScope::LockedGroup(EditGroupId(10)),
        kind: RippleOperationKind::Delete,
        anchor_tick: 480,
        duration_ticks: 480,
        shift_markers: true,
        shift_tempo_points: true,
    };

    let outcome = apply_ripple_edit(&base, &req);
    assert!(outcome.is_ok());
    let Ok(outcome) = outcome else {
        return;
    };

    assert!(outcome.summary.affected_tracks.contains(&TrackId(1)));
    assert!(outcome.summary.affected_tracks.contains(&TrackId(2)));
    assert!(!outcome.summary.affected_tracks.contains(&TrackId(3)));
    assert!(!outcome.summary.affected_tracks.contains(&TrackId(4)));
    assert!(outcome.summary.skipped_locked_tracks.contains(&TrackId(3)));

    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(2))
            .and_then(|t| t.clips.get(&ClipId(201)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((240, 720))
    );
    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(3))
            .and_then(|t| t.clips.get(&ClipId(301)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 1440))
    );
    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(4))
            .and_then(|t| t.clips.get(&ClipId(401)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 1440))
    );

    assert_eq!(
        outcome.snapshot.markers.get(&MarkerId(1)).map(|m| m.tick),
        Some(240)
    );
    assert_eq!(
        outcome.snapshot.markers.get(&MarkerId(2)).map(|m| m.tick),
        Some(480)
    );
    assert_eq!(
        outcome.snapshot.markers.get(&MarkerId(3)).map(|m| m.tick),
        Some(720)
    );
    assert_eq!(
        outcome
            .snapshot
            .tempo_points
            .get(&TempoPointId(2))
            .map(|p| p.tick),
        Some(720)
    );
    assert_eq!(outcome.summary.shifted_marker_count, 2);
    assert_eq!(outcome.summary.shifted_tempo_count, 1);
}

#[test]
fn global_ripple_insert_splits_crossing_clips_and_skips_frozen() {
    let mut base = build_demo_snapshot();
    if let Some(t3) = base.tracks.get_mut(&TrackId(3)) {
        t3.locked = false;
        t3.frozen = true;
    }

    let req = RippleEditRequest {
        expected_revision: 1,
        scope: RippleScope::AllUnlockedTracks,
        kind: RippleOperationKind::Insert,
        anchor_tick: 600,
        duration_ticks: 240,
        shift_markers: true,
        shift_tempo_points: true,
    };

    let outcome = apply_ripple_edit(&base, &req);
    assert!(outcome.is_ok());
    let Ok(outcome) = outcome else {
        return;
    };

    assert!(outcome.summary.skipped_locked_tracks.contains(&TrackId(3)));
    assert_eq!(outcome.summary.split_created_clips.len(), 2);

    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(1))
            .and_then(|t| t.clips.get(&ClipId(102)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((480, 600))
    );
    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(1))
            .and_then(|t| t.clips.get(&ClipId(103)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((1200, 2160))
    );
    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(4))
            .and_then(|t| t.clips.get(&ClipId(401)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((1200, 1680))
    );
    assert_eq!(
        outcome
            .snapshot
            .tracks
            .get(&TrackId(3))
            .and_then(|t| t.clips.get(&ClipId(301)))
            .map(|c| (c.start_tick, c.end_tick)),
        Some((960, 1440))
    );
    assert_eq!(
        outcome.snapshot.markers.get(&MarkerId(2)).map(|m| m.tick),
        Some(960)
    );
    assert_eq!(
        outcome
            .snapshot
            .tempo_points
            .get(&TempoPointId(2))
            .map(|p| p.tick),
        Some(1440)
    );
}

#[test]
fn partial_head_and_tail_trim_during_ripple_delete() {
    let mut snapshot = TimelineSnapshot::new(0);
    let mut clips = BTreeMap::new();
    clips.insert(
        ClipId(1),
        TimelineClip {
            id: ClipId(1),
            start_tick: 100,
            end_tick: 400,
            label: "尾部重叠".to_string(),
        },
    );
    clips.insert(
        ClipId(2),
        TimelineClip {
            id: ClipId(2),
            start_tick: 500,
            end_tick: 900,
            label: "头部重叠".to_string(),
        },
    );
    snapshot.tracks.insert(
        TrackId(1),
        TimelineTrack {
            id: TrackId(1),
            name: "测试轨".to_string(),
            group_id: None,
            locked: false,
            frozen: false,
            clips,
        },
    );

    let req = RippleEditRequest {
        expected_revision: 0,
        scope: RippleScope::SingleTrack(TrackId(1)),
        kind: RippleOperationKind::Delete,
        anchor_tick: 300,
        duration_ticks: 300,
        shift_markers: false,
        shift_tempo_points: false,
    };

    let outcome = apply_ripple_edit(&snapshot, &req);
    assert!(outcome.is_ok());
    let Ok(outcome) = outcome else {
        return;
    };

    let track = outcome.snapshot.tracks.get(&TrackId(1));
    assert!(track.is_some());
    if let Some(t) = track {
        assert_eq!(
            t.clips.get(&ClipId(1)).map(|c| (c.start_tick, c.end_tick)),
            Some((100, 300))
        );
        assert_eq!(
            t.clips.get(&ClipId(2)).map(|c| (c.start_tick, c.end_tick)),
            Some((300, 600))
        );
    }
    assert_eq!(outcome.summary.trimmed_clips.len(), 2);
}

#[test]
fn overflow_rolls_back_engine_without_mutating_snapshot() {
    let mut base = build_demo_snapshot();
    base.markers.insert(
        MarkerId(99),
        TimelineMarker {
            id: MarkerId(99),
            tick: u64::MAX - 10,
            label: "极限标记".to_string(),
        },
    );
    let frozen_copy = base.clone();
    let mut engine = RippleEditEngine::new(base);

    let req = RippleEditRequest {
        expected_revision: 1,
        scope: RippleScope::AllUnlockedTracks,
        kind: RippleOperationKind::Insert,
        anchor_tick: 100,
        duration_ticks: 100,
        shift_markers: true,
        shift_tempo_points: true,
    };

    let result = engine.execute(&req);
    assert!(matches!(
        result,
        Err(RippleEditError::TickOverflow { entity_id: 99, .. })
    ));
    assert_eq!(engine.last_phase, RippleEditPhase::RolledBack);
    assert_eq!(engine.current, frozen_copy);
    assert!(engine.history.is_empty());
    assert!(
        engine
            .last_error
            .as_ref()
            .map(|e| e.to_string().contains("操作已回滚"))
            .unwrap_or(false)
    );
}

#[test]
fn deterministic_diff_summary_and_digest_match_preview() {
    let base = build_demo_snapshot();
    let req = RippleEditRequest {
        expected_revision: 1,
        scope: RippleScope::LockedGroup(EditGroupId(10)),
        kind: RippleOperationKind::Delete,
        anchor_tick: 480,
        duration_ticks: 480,
        shift_markers: true,
        shift_tempo_points: true,
    };

    let first = preview_ripple_edit(&base, &req);
    let second = preview_ripple_edit(&base, &req);
    assert!(first.is_ok());
    assert!(second.is_ok());
    let (Ok(s1), Ok(s2)) = (first, second) else {
        return;
    };

    assert_eq!(s1, s2);
    assert_eq!(s1.digest_hex.len(), 16);
    assert!(s1.shifted_entities.windows(2).all(|w| (
        w[0].kind.rank(),
        w[0].track_id,
        w[0].entity_id
    ) <= (
        w[1].kind.rank(),
        w[1].track_id,
        w[1].entity_id
    )));
    assert_eq!(LinkedShiftKind::Clip.rank(), 0);
    assert_eq!(LinkedShiftKind::Marker.rank(), 1);
    assert_eq!(LinkedShiftKind::TempoPoint.rank(), 2);
}

#[test]
fn chinese_error_messages_and_validation_guards() {
    let mut base = build_demo_snapshot();

    let locked_err = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::SingleTrack(TrackId(3)),
            kind: RippleOperationKind::Insert,
            anchor_tick: 0,
            duration_ticks: 120,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        locked_err,
        Err(RippleEditError::TargetTrackLocked(TrackId(3)))
    );
    if let Err(err) = locked_err {
        assert!(err.to_string().contains("已锁定"));
    }

    let rev_err = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 99,
            scope: RippleScope::SingleTrack(TrackId(1)),
            kind: RippleOperationKind::Delete,
            anchor_tick: 0,
            duration_ticks: 120,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        rev_err,
        Err(RippleEditError::RevisionConflict {
            expected: 99,
            actual: 1,
        })
    );
    if let Err(err) = rev_err {
        assert!(err.to_string().contains("修订号冲突"));
    }

    let zero_ins = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::SingleTrack(TrackId(1)),
            kind: RippleOperationKind::Insert,
            anchor_tick: 0,
            duration_ticks: 0,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(zero_ins, Err(RippleEditError::ZeroInsertDuration));
    if let Err(err) = zero_ins {
        assert!(err.to_string().contains("大于零"));
    }

    let zero_del = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::SingleTrack(TrackId(1)),
            kind: RippleOperationKind::Delete,
            anchor_tick: 120,
            duration_ticks: 0,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        zero_del,
        Err(RippleEditError::InvalidRange {
            start_tick: 120,
            end_tick: 120,
        })
    );

    let missing_track = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::SingleTrack(TrackId(999)),
            kind: RippleOperationKind::Insert,
            anchor_tick: 0,
            duration_ticks: 60,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        missing_track,
        Err(RippleEditError::TrackNotFound(TrackId(999)))
    );

    let missing_group = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::LockedGroup(EditGroupId(999)),
            kind: RippleOperationKind::Insert,
            anchor_tick: 0,
            duration_ticks: 60,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        missing_group,
        Err(RippleEditError::GroupNotFound(EditGroupId(999)))
    );

    base.groups.insert(
        EditGroupId(77),
        EditGroup {
            id: EditGroupId(77),
            name: "空编组".to_string(),
            ripple_linked: true,
            member_tracks: BTreeSet::new(),
        },
    );
    let empty_group = apply_ripple_edit(
        &base,
        &RippleEditRequest {
            expected_revision: 1,
            scope: RippleScope::LockedGroup(EditGroupId(77)),
            kind: RippleOperationKind::Insert,
            anchor_tick: 0,
            duration_ticks: 60,
            shift_markers: false,
            shift_tempo_points: false,
        },
    );
    assert_eq!(
        empty_group,
        Err(RippleEditError::GroupEmpty(EditGroupId(77)))
    );

    let mut bad_tempo = base.clone();
    bad_tempo.tempo_points.insert(
        TempoPointId(5),
        TempoPoint {
            id: TempoPointId(5),
            tick: 100,
            bpm: -10.0,
        },
    );
    assert_eq!(
        bad_tempo.validate(),
        Err(RippleEditError::InvalidTempoBpm {
            tempo_id: TempoPointId(5),
        })
    );

    let mut all_locked = TimelineSnapshot::new(0);
    all_locked.tracks.insert(
        TrackId(1),
        TimelineTrack {
            id: TrackId(1),
            name: "唯一锁定轨".to_string(),
            group_id: None,
            locked: true,
            frozen: false,
            clips: BTreeMap::new(),
        },
    );
    assert_eq!(
        apply_ripple_edit(
            &all_locked,
            &RippleEditRequest {
                expected_revision: 0,
                scope: RippleScope::AllUnlockedTracks,
                kind: RippleOperationKind::Insert,
                anchor_tick: 0,
                duration_ticks: 10,
                shift_markers: false,
                shift_tempo_points: false,
            },
        ),
        Err(RippleEditError::NoUnlockedTracks)
    );
}
