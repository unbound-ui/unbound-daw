use std::collections::BTreeSet;

use super::{
    ClipId, EditGroupConfig, EditGroupError, EditGroupId, GroupClip, PhaseLockMode,
    PhaseLockedEditGroupEngine, SampleDelta, SampleLen, SamplePos, SliceId, SnapshotId, TrackId,
    TrimEdge,
};

fn build_drum_engine(mode: PhaseLockMode, max_drift_samples: u64) -> PhaseLockedEditGroupEngine {
    let mut engine = PhaseLockedEditGroupEngine::new();
    let mut tracks = BTreeSet::new();
    tracks.insert(TrackId(1));
    tracks.insert(TrackId(2));
    tracks.insert(TrackId(3));

    let cfg = EditGroupConfig {
        id: EditGroupId(10),
        name: String::from("鼓组多轨锁相"),
        mode,
        lead_track: TrackId(1),
        max_drift_samples,
        require_all_tracks_covered: true,
        tracks,
    };
    let created = engine.create_group(cfg);
    assert!(created.is_ok());

    for (clip_num, track_num, label) in [(1, 1, "底鼓"), (2, 2, "军鼓"), (3, 3, "吊镲")] {
        let clip = GroupClip {
            id: ClipId(clip_num),
            track_id: TrackId(track_num),
            slice_id: SliceId(1),
            start: SamplePos(1000),
            len: SampleLen(4000),
            source_offset: 0,
            label: String::from(label),
        };
        assert!(engine.register_clip(clip).is_ok());
    }
    assert!(
        engine
            .capture_phase_baseline(EditGroupId(10), SliceId(1))
            .is_ok()
    );
    engine
}

#[test]
fn create_group_validation_errors() {
    let mut engine = PhaseLockedEditGroupEngine::new();
    let mut tracks = BTreeSet::new();
    tracks.insert(TrackId(1));
    tracks.insert(TrackId(2));

    let empty_name = EditGroupConfig {
        id: EditGroupId(1),
        name: String::from("   "),
        mode: PhaseLockMode::StrictLocked,
        lead_track: TrackId(1),
        max_drift_samples: 0,
        require_all_tracks_covered: true,
        tracks: tracks.clone(),
    };
    assert_eq!(
        engine.create_group(empty_name),
        Err(EditGroupError::InvalidGroupName)
    );

    let empty_tracks = EditGroupConfig {
        id: EditGroupId(2),
        name: String::from("空组"),
        mode: PhaseLockMode::StrictLocked,
        lead_track: TrackId(1),
        max_drift_samples: 0,
        require_all_tracks_covered: true,
        tracks: BTreeSet::new(),
    };
    assert_eq!(
        engine.create_group(empty_tracks),
        Err(EditGroupError::EmptyGroup)
    );

    let missing_lead = EditGroupConfig {
        id: EditGroupId(3),
        name: String::from("引导缺失"),
        mode: PhaseLockMode::StrictLocked,
        lead_track: TrackId(9),
        max_drift_samples: 0,
        require_all_tracks_covered: true,
        tracks: tracks.clone(),
    };
    assert_eq!(
        engine.create_group(missing_lead),
        Err(EditGroupError::LeadTrackNotInGroup {
            group_id: EditGroupId(3),
            lead_track: TrackId(9),
        })
    );

    let ok_cfg = EditGroupConfig {
        id: EditGroupId(4),
        name: String::from("第一组"),
        mode: PhaseLockMode::StrictLocked,
        lead_track: TrackId(1),
        max_drift_samples: 0,
        require_all_tracks_covered: true,
        tracks: tracks.clone(),
    };
    assert!(engine.create_group(ok_cfg).is_ok());

    let conflict_cfg = EditGroupConfig {
        id: EditGroupId(5),
        name: String::from("冲突组"),
        mode: PhaseLockMode::StrictLocked,
        lead_track: TrackId(2),
        max_drift_samples: 0,
        require_all_tracks_covered: true,
        tracks,
    };
    assert_eq!(
        engine.create_group(conflict_cfg),
        Err(EditGroupError::TrackAlreadyInOtherGroup {
            track_id: TrackId(1),
            existing_group: EditGroupId(4),
        })
    );
}

#[test]
fn register_clip_rejects_overlap_and_invalid_range() {
    let mut engine = PhaseLockedEditGroupEngine::new();
    let bad = GroupClip {
        id: ClipId(1),
        track_id: TrackId(1),
        slice_id: SliceId(1),
        start: SamplePos(-5),
        len: SampleLen(100),
        source_offset: 0,
        label: String::from("越界"),
    };
    assert!(matches!(
        engine.register_clip(bad),
        Err(EditGroupError::InvalidClipRange { .. })
    ));

    let first = GroupClip {
        id: ClipId(10),
        track_id: TrackId(1),
        slice_id: SliceId(1),
        start: SamplePos(100),
        len: SampleLen(500),
        source_offset: 0,
        label: String::from("前段"),
    };
    assert!(engine.register_clip(first).is_ok());

    let overlapping = GroupClip {
        id: ClipId(11),
        track_id: TrackId(1),
        slice_id: SliceId(2),
        start: SamplePos(599),
        len: SampleLen(200),
        source_offset: 0,
        label: String::from("重叠"),
    };
    assert_eq!(
        engine.register_clip(overlapping),
        Err(EditGroupError::ClipOverlap {
            track_id: TrackId(1),
            first_clip: ClipId(10),
            second_clip: ClipId(11),
        })
    );

    let adjacent = GroupClip {
        id: ClipId(12),
        track_id: TrackId(1),
        slice_id: SliceId(3),
        start: SamplePos(600),
        len: SampleLen(200),
        source_offset: 0,
        label: String::from("相邻"),
    };
    assert!(engine.register_clip(adjacent).is_ok());
}

#[test]
fn sync_slice_splits_all_tracks_atomically() {
    let mut engine = build_drum_engine(PhaseLockMode::StrictLocked, 0);
    let plan = match engine.sync_slice_group(EditGroupId(10), SamplePos(2500)) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(plan.entries.len(), 3);
    for entry in &plan.entries {
        assert_eq!(entry.left_len, SampleLen(1500));
        assert_eq!(entry.right_len, SampleLen(2500));
        let right = engine.clip(entry.right_clip_id);
        assert!(right.is_some());
        if let Some(rc) = right {
            assert_eq!(rc.start, SamplePos(2500));
            assert_eq!(rc.source_offset, 1500);
            assert_eq!(rc.slice_id, plan.new_slice_id);
        }
    }

    let report = match engine.verify_phase_alignment(EditGroupId(10), plan.new_slice_id) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(report.is_aligned);
    assert_eq!(report.max_observed_drift, 0);
}

#[test]
fn sync_slice_rejects_incomplete_coverage_without_mutation() {
    let mut engine = PhaseLockedEditGroupEngine::new();
    let mut tracks = BTreeSet::new();
    tracks.insert(TrackId(1));
    tracks.insert(TrackId(2));
    assert!(
        engine
            .create_group(EditGroupConfig {
                id: EditGroupId(20),
                name: String::from("吉他双轨"),
                mode: PhaseLockMode::StrictLocked,
                lead_track: TrackId(1),
                max_drift_samples: 0,
                require_all_tracks_covered: true,
                tracks,
            })
            .is_ok()
    );
    assert!(
        engine
            .register_clip(GroupClip {
                id: ClipId(1),
                track_id: TrackId(1),
                slice_id: SliceId(1),
                start: SamplePos(0),
                len: SampleLen(4000),
                source_offset: 0,
                label: String::from("左声道"),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_clip(GroupClip {
                id: ClipId(2),
                track_id: TrackId(2),
                slice_id: SliceId(1),
                start: SamplePos(0),
                len: SampleLen(1000),
                source_offset: 0,
                label: String::from("右声道短段"),
            })
            .is_ok()
    );

    let rev_before = engine.revision();
    let res = engine.sync_slice_group(EditGroupId(20), SamplePos(2000));
    assert_eq!(
        res,
        Err(EditGroupError::SliceCoverageIncomplete {
            group_id: EditGroupId(20),
            cut_pos: SamplePos(2000),
            missing_tracks: vec![TrackId(2)],
        })
    );
    assert_eq!(engine.revision(), rev_before);
    assert_eq!(engine.clips_on_track(TrackId(1)).len(), 1);
}

#[test]
fn sync_move_and_collision_rollback_safety() {
    let mut engine = build_drum_engine(PhaseLockMode::StrictLocked, 0);
    let blocker = GroupClip {
        id: ClipId(50),
        track_id: TrackId(2),
        slice_id: SliceId(99),
        start: SamplePos(5500),
        len: SampleLen(500),
        source_offset: 0,
        label: String::from("阻挡片段"),
    };
    assert!(engine.register_clip(blocker).is_ok());

    let below_zero = engine.sync_move_group(EditGroupId(10), SliceId(1), SampleDelta(-1001));
    assert!(matches!(
        below_zero,
        Err(EditGroupError::OffsetBelowZero { .. })
    ));

    let rev_before = engine.revision();
    let collide = engine.sync_move_group(EditGroupId(10), SliceId(1), SampleDelta(600));
    assert!(matches!(collide, Err(EditGroupError::ClipOverlap { .. })));
    assert_eq!(engine.revision(), rev_before);
    if let Some(c1) = engine.clip(ClipId(1)) {
        assert_eq!(c1.start, SamplePos(1000));
    }

    let ok_move = engine.sync_move_group(EditGroupId(10), SliceId(1), SampleDelta(400));
    assert!(ok_move.is_ok());
    for cid in [ClipId(1), ClipId(2), ClipId(3)] {
        if let Some(c) = engine.clip(cid) {
            assert_eq!(c.start, SamplePos(1400));
        }
    }
}

#[test]
fn sync_trim_start_and_end_preserves_phase() {
    let mut engine = build_drum_engine(PhaseLockMode::StrictLocked, 0);
    let trim_start = engine.sync_trim_group(
        EditGroupId(10),
        SliceId(1),
        TrimEdge::Start,
        SampleDelta(500),
    );
    assert!(trim_start.is_ok());
    for cid in [ClipId(1), ClipId(2), ClipId(3)] {
        if let Some(c) = engine.clip(cid) {
            assert_eq!(c.start, SamplePos(1500));
            assert_eq!(c.len, SampleLen(3500));
            assert_eq!(c.source_offset, 500);
        }
    }

    let trim_end = engine.sync_trim_group(
        EditGroupId(10),
        SliceId(1),
        TrimEdge::End,
        SampleDelta(-500),
    );
    assert!(trim_end.is_ok());
    for cid in [ClipId(1), ClipId(2), ClipId(3)] {
        if let Some(c) = engine.clip(cid) {
            assert_eq!(c.start, SamplePos(1500));
            assert_eq!(c.len, SampleLen(3000));
            assert_eq!(c.source_offset, 500);
        }
    }

    let over_trim = engine.sync_trim_group(
        EditGroupId(10),
        SliceId(1),
        TrimEdge::End,
        SampleDelta(-3000),
    );
    assert!(matches!(
        over_trim,
        Err(EditGroupError::InvalidClipRange { .. })
    ));
}

#[test]
fn single_track_bypass_policies_enforce_phase_lock() {
    let mut strict = build_drum_engine(PhaseLockMode::StrictLocked, 0);
    assert_eq!(
        strict.attempt_single_track_move(TrackId(2), ClipId(2), SampleDelta(5)),
        Err(EditGroupError::SingleTrackBypassForbidden {
            group_id: EditGroupId(10),
            track_id: TrackId(2),
            mode: PhaseLockMode::StrictLocked,
        })
    );

    let mut follow = build_drum_engine(PhaseLockMode::FollowLeadOnly, 0);
    assert_eq!(
        follow.attempt_single_track_move(TrackId(2), ClipId(2), SampleDelta(10)),
        Err(EditGroupError::SingleTrackBypassForbidden {
            group_id: EditGroupId(10),
            track_id: TrackId(2),
            mode: PhaseLockMode::FollowLeadOnly,
        })
    );
    assert!(
        follow
            .attempt_single_track_move(TrackId(1), ClipId(1), SampleDelta(120))
            .is_ok()
    );
    if let Some(c3) = follow.clip(ClipId(3)) {
        assert_eq!(c3.start, SamplePos(1120));
    }

    let mut anchored = build_drum_engine(PhaseLockMode::TransientAnchored, 16);
    assert!(
        anchored
            .attempt_single_track_move(TrackId(2), ClipId(2), SampleDelta(12))
            .is_ok()
    );
    let torn = anchored.attempt_single_track_move(TrackId(2), ClipId(2), SampleDelta(10));
    assert!(matches!(
        torn,
        Err(EditGroupError::PhaseTearDetected { .. })
    ));
    if let Some(c2) = anchored.clip(ClipId(2)) {
        assert_eq!(c2.start, SamplePos(1012));
    }
}

#[test]
fn snapshot_rollback_and_disband_restore_state() {
    let mut engine = build_drum_engine(PhaseLockMode::StrictLocked, 0);
    let snap = match engine.create_snapshot(EditGroupId(10)) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let rev_at_snap = engine.revision();

    assert!(
        engine
            .sync_slice_group(EditGroupId(10), SamplePos(2000))
            .is_ok()
    );
    assert_eq!(engine.clips_on_track(TrackId(1)).len(), 2);

    assert!(engine.rollback_snapshot(snap).is_ok());
    assert_eq!(engine.revision(), rev_at_snap);
    assert_eq!(engine.clips_on_track(TrackId(1)).len(), 1);
    assert_eq!(
        engine.rollback_snapshot(SnapshotId(999)),
        Err(EditGroupError::SnapshotNotFound(SnapshotId(999)))
    );

    assert!(engine.disband_group(EditGroupId(10)).is_ok());
    assert_eq!(engine.group_for_track(TrackId(2)), None);
    assert!(
        engine
            .attempt_single_track_move(TrackId(2), ClipId(2), SampleDelta(250))
            .is_ok()
    );
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let sample_errors = [
        EditGroupError::InvalidGroupName,
        EditGroupError::EmptyGroup,
        EditGroupError::GroupNotFound(EditGroupId(1)),
        EditGroupError::SnapshotNotFound(SnapshotId(2)),
        EditGroupError::OffsetOverflow { clip_id: ClipId(3) },
        EditGroupError::PhaseTearDetected {
            group_id: EditGroupId(1),
            track_id: TrackId(2),
            drift_samples: 32,
            max_drift_samples: 8,
        },
        EditGroupError::SingleTrackBypassForbidden {
            group_id: EditGroupId(1),
            track_id: TrackId(2),
            mode: PhaseLockMode::StrictLocked,
        },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
