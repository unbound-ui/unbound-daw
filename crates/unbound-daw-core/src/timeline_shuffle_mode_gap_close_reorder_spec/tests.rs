use super::{
    ClipId, ShuffleClip, ShuffleMode, ShuffleSpecError, ShuffleTimeline, ShuffleTrack, TrackId,
    apply_batch_shuffle_deletes, capture_isolation_snapshot, compute_insert_index_for_sample,
    delete_clip_and_close_gap, reorder_clip_by_insert, validate_shuffle_track_contiguity,
    validate_timeline_integrity, verify_track_isolation,
};

fn build_two_track_timeline() -> ShuffleTimeline {
    let mut timeline = ShuffleTimeline::new();
    let track_a = ShuffleTrack::new(
        TrackId(1),
        ShuffleMode::Enabled,
        vec![
            ShuffleClip::new(ClipId(101), TrackId(1), "A1", 0, 1000, false),
            ShuffleClip::new(ClipId(102), TrackId(1), "A2", 1000, 1500, false),
            ShuffleClip::new(ClipId(103), TrackId(1), "A3", 2500, 500, false),
            ShuffleClip::new(ClipId(104), TrackId(1), "A4", 3000, 2000, false),
        ],
    );
    let track_b = ShuffleTrack::new(
        TrackId(2),
        ShuffleMode::Enabled,
        vec![
            ShuffleClip::new(ClipId(201), TrackId(2), "B1", 0, 800, false),
            ShuffleClip::new(ClipId(202), TrackId(2), "B2", 800, 1200, false),
        ],
    );
    let _ = timeline.insert_track(track_a);
    let _ = timeline.insert_track(track_b);
    timeline
}

#[test]
fn delete_middle_clip_closes_gap_and_preserves_other_track() {
    let mut timeline = build_two_track_timeline();
    let before = capture_isolation_snapshot(&timeline);

    let report = delete_clip_and_close_gap(&mut timeline, TrackId(1), ClipId(102));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.track_id, TrackId(1));
        assert_eq!(r.removed_clip_id, ClipId(102));
        assert_eq!(r.removed_length_samples, 1500);
        assert_eq!(r.shifted_clip_ids, vec![ClipId(103), ClipId(104)]);
        assert_eq!(r.new_total_duration_samples, 3500);
    }

    if let Ok(track_a) = timeline.track(TrackId(1)) {
        assert_eq!(track_a.clips.len(), 3);
        assert_eq!(track_a.clips[0].start_samples, 0);
        assert_eq!(track_a.clips[1].id, ClipId(103));
        assert_eq!(track_a.clips[1].start_samples, 1000);
        assert_eq!(track_a.clips[2].id, ClipId(104));
        assert_eq!(track_a.clips[2].start_samples, 1500);
    } else {
        assert!(false);
    }

    let iso = verify_track_isolation(&before, &timeline, TrackId(1));
    assert!(iso.is_ok());
    if let Ok(report) = iso {
        assert!(report.unchanged_tracks.contains(&TrackId(2)));
        assert!(!report.unchanged_tracks.contains(&TrackId(1)));
    }
}

#[test]
fn delete_first_and_last_clip_keeps_seamless_packing() {
    let mut timeline = build_two_track_timeline();
    let first = delete_clip_and_close_gap(&mut timeline, TrackId(1), ClipId(101));
    assert!(first.is_ok());
    let last = delete_clip_and_close_gap(&mut timeline, TrackId(1), ClipId(104));
    assert!(last.is_ok());

    if let Ok(track_a) = timeline.track(TrackId(1)) {
        assert_eq!(track_a.clips.len(), 2);
        assert_eq!(track_a.clips[0].id, ClipId(102));
        assert_eq!(track_a.clips[0].start_samples, 0);
        assert_eq!(track_a.clips[1].id, ClipId(103));
        assert_eq!(track_a.clips[1].start_samples, 1500);
        assert_eq!(validate_shuffle_track_contiguity(track_a), Ok(2000));
    } else {
        assert!(false);
    }
}

#[test]
fn delete_rejects_locked_clip_and_locked_trailing_clip() {
    let mut timeline = build_two_track_timeline();
    if let Ok(track_a) = timeline.track_mut(TrackId(1)) {
        track_a.clips[2].locked = true;
    }

    let direct = delete_clip_and_close_gap(&mut timeline, TrackId(1), ClipId(103));
    assert_eq!(
        direct,
        Err(ShuffleSpecError::LockedClipImmutable {
            track_id: TrackId(1),
            clip_id: ClipId(103),
        })
    );

    let trailing = delete_clip_and_close_gap(&mut timeline, TrackId(1), ClipId(102));
    assert_eq!(
        trailing,
        Err(ShuffleSpecError::LockedClipImmutable {
            track_id: TrackId(1),
            clip_id: ClipId(103),
        })
    );
}

#[test]
fn reorder_forward_and_backward_repacks_seamlessly() {
    let mut timeline = build_two_track_timeline();
    let before = capture_isolation_snapshot(&timeline);

    let forward = reorder_clip_by_insert(&mut timeline, TrackId(1), ClipId(101), 2);
    assert!(forward.is_ok());
    if let Ok(r) = forward {
        assert_eq!(r.from_index, 0);
        assert_eq!(r.to_index, 2);
        assert_eq!(
            r.affected_clip_ids,
            vec![ClipId(102), ClipId(103), ClipId(101)]
        );
        assert_eq!(r.new_total_duration_samples, 5000);
    }

    if let Ok(track_a) = timeline.track(TrackId(1)) {
        let ids: Vec<ClipId> = track_a.clips.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![ClipId(102), ClipId(103), ClipId(101), ClipId(104)]
        );
        assert_eq!(track_a.clips[0].start_samples, 0);
        assert_eq!(track_a.clips[1].start_samples, 1500);
        assert_eq!(track_a.clips[2].start_samples, 2000);
        assert_eq!(track_a.clips[3].start_samples, 3000);
    } else {
        assert!(false);
    }

    let backward = reorder_clip_by_insert(&mut timeline, TrackId(1), ClipId(104), 0);
    assert!(backward.is_ok());
    if let Ok(track_a) = timeline.track(TrackId(1)) {
        let ids: Vec<ClipId> = track_a.clips.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![ClipId(104), ClipId(102), ClipId(103), ClipId(101)]
        );
        assert_eq!(track_a.clips[0].start_samples, 0);
        assert_eq!(track_a.clips[1].start_samples, 2000);
    } else {
        assert!(false);
    }

    assert!(verify_track_isolation(&before, &timeline, TrackId(1)).is_ok());
}

#[test]
fn reorder_rejects_out_of_bounds_index_and_locked_range() {
    let mut timeline = build_two_track_timeline();
    let oob = reorder_clip_by_insert(&mut timeline, TrackId(1), ClipId(101), 4);
    assert_eq!(
        oob,
        Err(ShuffleSpecError::InvalidInsertIndex {
            track_id: TrackId(1),
            index: 4,
            max_index: 3,
        })
    );

    if let Ok(track_a) = timeline.track_mut(TrackId(1)) {
        track_a.clips[1].locked = true;
    }
    let locked = reorder_clip_by_insert(&mut timeline, TrackId(1), ClipId(101), 2);
    assert_eq!(
        locked,
        Err(ShuffleSpecError::LockedClipImmutable {
            track_id: TrackId(1),
            clip_id: ClipId(102),
        })
    );
}

#[test]
fn disabled_track_allows_gaps_but_rejects_shuffle_operations() {
    let mut timeline = ShuffleTimeline::new();
    let disabled_track = ShuffleTrack::new(
        TrackId(9),
        ShuffleMode::Disabled,
        vec![
            ShuffleClip::new(ClipId(901), TrackId(9), "D1", 200, 300, false),
            ShuffleClip::new(ClipId(902), TrackId(9), "D2", 1000, 400, false),
        ],
    );
    assert!(timeline.insert_track(disabled_track).is_ok());
    assert!(validate_timeline_integrity(&timeline).is_ok());

    assert_eq!(
        delete_clip_and_close_gap(&mut timeline, TrackId(9), ClipId(901)),
        Err(ShuffleSpecError::ShuffleModeDisabled(TrackId(9)))
    );
    assert_eq!(
        reorder_clip_by_insert(&mut timeline, TrackId(9), ClipId(901), 1),
        Err(ShuffleSpecError::ShuffleModeDisabled(TrackId(9)))
    );
}

#[test]
fn integrity_detects_gap_overlap_duplicate_and_mismatch() {
    let gap_track = ShuffleTrack::new(
        TrackId(3),
        ShuffleMode::Enabled,
        vec![
            ShuffleClip::new(ClipId(301), TrackId(3), "G1", 0, 500, false),
            ShuffleClip::new(ClipId(302), TrackId(3), "G2", 600, 400, false),
        ],
    );
    assert_eq!(
        validate_shuffle_track_contiguity(&gap_track),
        Err(ShuffleSpecError::NonContiguousGap {
            track_id: TrackId(3),
            clip_id: ClipId(302),
            required_start: 500,
            actual_start: 600,
        })
    );

    let overlap_track = ShuffleTrack::new(
        TrackId(4),
        ShuffleMode::Enabled,
        vec![
            ShuffleClip::new(ClipId(401), TrackId(4), "O1", 0, 500, false),
            ShuffleClip::new(ClipId(402), TrackId(4), "O2", 450, 400, false),
        ],
    );
    assert_eq!(
        validate_shuffle_track_contiguity(&overlap_track),
        Err(ShuffleSpecError::ClipOverlap {
            track_id: TrackId(4),
            previous_clip: ClipId(401),
            next_clip: ClipId(402),
            previous_end: 500,
            next_start: 450,
        })
    );

    let mismatch_track = ShuffleTrack::new(
        TrackId(5),
        ShuffleMode::Enabled,
        vec![ShuffleClip::new(
            ClipId(501),
            TrackId(99),
            "M1",
            0,
            500,
            false,
        )],
    );
    assert_eq!(
        validate_shuffle_track_contiguity(&mismatch_track),
        Err(ShuffleSpecError::CrossTrackClipMismatch {
            owner_track: TrackId(5),
            actual_track: TrackId(99),
            clip_id: ClipId(501),
        })
    );

    let mut dup_timeline = build_two_track_timeline();
    if let Ok(track_b) = dup_timeline.track_mut(TrackId(2)) {
        track_b.clips[0].id = ClipId(101);
    }
    assert_eq!(
        validate_timeline_integrity(&dup_timeline),
        Err(ShuffleSpecError::DuplicateClip(ClipId(101)))
    );
}

#[test]
fn isolation_verifier_detects_unrelated_track_mutation() {
    let mut timeline = build_two_track_timeline();
    let before = capture_isolation_snapshot(&timeline);

    if let Ok(track_b) = timeline.track_mut(TrackId(2)) {
        track_b.clips[0].start_samples = 10;
    }

    assert_eq!(
        verify_track_isolation(&before, &timeline, TrackId(1)),
        Err(ShuffleSpecError::UnrelatedTrackMutated {
            track_id: TrackId(2),
        })
    );
}

#[test]
fn compute_insert_index_uses_midpoints() {
    let timeline = build_two_track_timeline();
    if let Ok(track_a) = timeline.track(TrackId(1)) {
        assert_eq!(compute_insert_index_for_sample(track_a, 0), Ok(0));
        assert_eq!(compute_insert_index_for_sample(track_a, 499), Ok(0));
        assert_eq!(compute_insert_index_for_sample(track_a, 600), Ok(1));
        assert_eq!(compute_insert_index_for_sample(track_a, 2700), Ok(2));
        assert_eq!(compute_insert_index_for_sample(track_a, 9999), Ok(3));
    } else {
        assert!(false);
    }
}

#[test]
fn batch_delete_and_chinese_error_messages() {
    let mut timeline = build_two_track_timeline();
    let before = capture_isolation_snapshot(&timeline);

    let reports =
        apply_batch_shuffle_deletes(&mut timeline, TrackId(1), &[ClipId(102), ClipId(104)]);
    assert!(reports.is_ok());
    if let Ok(list) = reports {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].new_total_duration_samples, 3500);
        assert_eq!(list[1].new_total_duration_samples, 1500);
    }
    assert!(verify_track_isolation(&before, &timeline, TrackId(1)).is_ok());

    let msg = format!(
        "{}",
        ShuffleSpecError::UnrelatedTrackMutated {
            track_id: TrackId(2)
        }
    );
    assert!(msg.contains("轨间独立隔离"));
}
