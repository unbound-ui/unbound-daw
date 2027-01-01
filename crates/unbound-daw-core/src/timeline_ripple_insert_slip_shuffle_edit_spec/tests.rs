use super::*;

fn build_clip(
    id: u64,
    track_id: u64,
    start_ticks: u64,
    duration_ticks: u64,
    source_offset_ticks: u64,
    source_total_ticks: u64,
) -> ClipSpec {
    ClipSpec {
        id: ClipId(id),
        track_id: TrackId(track_id),
        source_id: MediaSourceId(100 + id),
        start_ticks,
        duration_ticks,
        source_offset_ticks,
        source_total_ticks,
        locked: false,
    }
}

fn build_two_track_engine() -> TimelineEditEngine {
    let mut state = TimelineState::new(SnapConfig::default(), CrossfadePolicy::default());
    assert!(
        state
            .add_track(TrackSpec {
                id: TrackId(1),
                name: "人声主轨".to_string(),
                locked: false,
                shuffle_anchored: false,
            })
            .is_ok()
    );
    assert!(
        state
            .add_track(TrackSpec {
                id: TrackId(2),
                name: "伴奏和声轨".to_string(),
                locked: false,
                shuffle_anchored: false,
            })
            .is_ok()
    );
    assert!(
        state
            .insert_initial_clip(build_clip(1, 1, 0, 960, 0, 4800))
            .is_ok()
    );
    assert!(
        state
            .insert_initial_clip(build_clip(2, 1, 960, 960, 480, 4800))
            .is_ok()
    );
    assert!(
        state
            .insert_initial_clip(build_clip(3, 1, 1920, 960, 960, 4800))
            .is_ok()
    );
    assert!(
        state
            .insert_initial_clip(build_clip(10, 2, 0, 960, 0, 4800))
            .is_ok()
    );
    assert!(
        state
            .insert_initial_clip(build_clip(11, 2, 1440, 960, 0, 4800))
            .is_ok()
    );
    match TimelineEditEngine::new(state) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message(), "");
            TimelineEditEngine {
                state: TimelineState::new(SnapConfig::default(), CrossfadePolicy::default()),
                undo_log: Vec::new(),
                redo_log: Vec::new(),
                next_tx_id: 1,
                next_sequence: 1,
                next_split_clip_id: 100_000,
            }
        }
    }
}

#[test]
fn ripple_insert_single_track_shifts_only_target_track() {
    let mut engine = build_two_track_engine();
    let inserted = build_clip(20, 1, 960, 480, 0, 1920);
    let outcome = engine.apply(EditOperation::RippleInsert {
        clip: inserted,
        all_tracks: false,
        apply_snap: false,
    });
    assert!(outcome.is_ok());
    if let Ok(res) = outcome {
        assert_eq!(res.kind, EditOperationKind::RippleInsertSingleTrack);
        assert!(res.affected_tracks.contains(&TrackId(1)));
        assert!(!res.affected_tracks.contains(&TrackId(2)));
    }
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1.len(), 4);
    assert_eq!(track1[0].id, ClipId(1));
    assert_eq!(track1[0].start_ticks, 0);
    assert_eq!(track1[1].id, ClipId(20));
    assert_eq!(track1[1].start_ticks, 960);
    assert_eq!(track1[2].id, ClipId(2));
    assert_eq!(track1[2].start_ticks, 1440);
    assert_eq!(track1[3].id, ClipId(3));
    assert_eq!(track1[3].start_ticks, 2400);

    let track2 = engine.state().track_clips_sorted(TrackId(2));
    assert_eq!(track2[1].start_ticks, 1440);
}

#[test]
fn ripple_insert_all_tracks_shifts_and_splits_across_tracks() {
    let mut engine = build_two_track_engine();
    let inserted = build_clip(21, 1, 480, 480, 0, 1920);
    let outcome = engine.apply(EditOperation::RippleInsert {
        clip: inserted,
        all_tracks: true,
        apply_snap: false,
    });
    assert!(outcome.is_ok());
    if let Ok(res) = outcome {
        assert_eq!(res.kind, EditOperationKind::RippleInsertAllTracks);
        assert!(res.affected_tracks.contains(&TrackId(1)));
        assert!(res.affected_tracks.contains(&TrackId(2)));
    }
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1.len(), 5);
    assert_eq!(track1[0].start_ticks, 0);
    assert_eq!(track1[0].duration_ticks, 480);
    assert_eq!(track1[1].id, ClipId(21));
    assert_eq!(track1[1].start_ticks, 480);
    assert_eq!(track1[2].start_ticks, 960);
    assert_eq!(track1[2].source_offset_ticks, 480);
    assert_eq!(track1[2].duration_ticks, 480);

    let track2 = engine.state().track_clips_sorted(TrackId(2));
    assert_eq!(track2.len(), 3);
    assert_eq!(track2[0].duration_ticks, 480);
    assert_eq!(track2[1].start_ticks, 960);
    assert_eq!(track2[1].source_offset_ticks, 480);
    assert_eq!(track2[2].start_ticks, 1920);
}

#[test]
fn ripple_delete_range_closes_gap_on_all_tracks() {
    let mut engine = build_two_track_engine();
    let outcome = engine.apply(EditOperation::RippleDeleteRange {
        track_id: TrackId(1),
        start_ticks: 960,
        duration_ticks: 480,
        all_tracks: true,
    });
    assert!(outcome.is_ok());
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1.len(), 3);
    assert_eq!(track1[1].id, ClipId(2));
    assert_eq!(track1[1].start_ticks, 960);
    assert_eq!(track1[1].duration_ticks, 480);
    assert_eq!(track1[1].source_offset_ticks, 960);
    assert_eq!(track1[2].start_ticks, 1440);

    let track2 = engine.state().track_clips_sorted(TrackId(2));
    assert_eq!(track2[1].id, ClipId(11));
    assert_eq!(track2[1].start_ticks, 960);
}

#[test]
fn overwrite_insert_splits_and_trims_overlapping_clips() {
    let mut engine = build_two_track_engine();
    let inserted = build_clip(30, 1, 240, 480, 0, 1920);
    let outcome = engine.apply(EditOperation::OverwriteInsert {
        clip: inserted,
        apply_snap: false,
    });
    assert!(outcome.is_ok());
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1.len(), 5);
    assert_eq!(track1[0].id, ClipId(1));
    assert_eq!(track1[0].start_ticks, 0);
    assert_eq!(track1[0].duration_ticks, 240);
    assert_eq!(track1[1].id, ClipId(30));
    assert_eq!(track1[1].start_ticks, 240);
    assert_eq!(track1[1].duration_ticks, 480);
    assert_eq!(track1[2].start_ticks, 720);
    assert_eq!(track1[2].duration_ticks, 240);
    assert_eq!(track1[2].source_offset_ticks, 720);
    assert_eq!(track1[3].id, ClipId(2));
    assert_eq!(track1[3].start_ticks, 960);
}

#[test]
fn slip_changes_source_offset_without_moving_timeline_bounds() {
    let mut engine = build_two_track_engine();
    let outcome = engine.apply(EditOperation::SlipClip {
        clip_id: ClipId(2),
        delta_source_ticks: 300,
    });
    assert!(outcome.is_ok());
    if let Some(clip) = engine.state().clips.get(&ClipId(2)) {
        assert_eq!(clip.start_ticks, 960);
        assert_eq!(clip.duration_ticks, 960);
        assert_eq!(clip.source_offset_ticks, 780);
    } else {
        assert!(false);
    }

    let overflow = engine.apply(EditOperation::SlipClip {
        clip_id: ClipId(2),
        delta_source_ticks: 4000,
    });
    assert!(matches!(
        overflow,
        Err(EditError::SourceOffsetOutOfBounds { .. })
    ));

    let underflow = engine.apply(EditOperation::SlipClip {
        clip_id: ClipId(2),
        delta_source_ticks: -900,
    });
    assert!(matches!(
        underflow,
        Err(EditError::SourceOffsetOutOfBounds { .. })
    ));
}

#[test]
fn slide_adjusts_adjacent_neighbors_and_rejects_invalid_bounds() {
    let mut engine = build_two_track_engine();
    let outcome = engine.apply(EditOperation::SlideClip {
        clip_id: ClipId(2),
        delta_timeline_ticks: 240,
        apply_snap: false,
    });
    assert!(outcome.is_ok());
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1[0].id, ClipId(1));
    assert_eq!(track1[0].duration_ticks, 1200);
    assert_eq!(track1[1].id, ClipId(2));
    assert_eq!(track1[1].start_ticks, 1200);
    assert_eq!(track1[1].duration_ticks, 960);
    assert_eq!(track1[1].source_offset_ticks, 480);
    assert_eq!(track1[2].id, ClipId(3));
    assert_eq!(track1[2].start_ticks, 2160);
    assert_eq!(track1[2].duration_ticks, 720);
    assert_eq!(track1[2].source_offset_ticks, 1200);

    let too_far = engine.apply(EditOperation::SlideClip {
        clip_id: ClipId(2),
        delta_timeline_ticks: 720,
        apply_snap: false,
    });
    assert!(matches!(
        too_far,
        Err(EditError::InvalidSlideNeighbor { .. })
    ));
}

#[test]
fn shuffle_reorder_insert_and_delete_eliminate_gaps() {
    let mut engine = build_two_track_engine();
    let reorder = engine.apply(EditOperation::ShuffleReorder {
        track_id: TrackId(1),
        clip_id: ClipId(3),
        target_index: 0,
    });
    assert!(reorder.is_ok());
    let track1 = engine.state().track_clips_sorted(TrackId(1));
    assert_eq!(track1[0].id, ClipId(3));
    assert_eq!(track1[0].start_ticks, 0);
    assert_eq!(track1[1].id, ClipId(1));
    assert_eq!(track1[1].start_ticks, 960);
    assert_eq!(track1[2].id, ClipId(2));
    assert_eq!(track1[2].start_ticks, 1920);

    let insert = engine.apply(EditOperation::ShuffleInsert {
        clip: build_clip(40, 2, 5000, 320, 0, 1280),
        target_index: 1,
    });
    assert!(insert.is_ok());
    let track2 = engine.state().track_clips_sorted(TrackId(2));
    assert_eq!(track2.len(), 3);
    assert_eq!(track2[0].id, ClipId(10));
    assert_eq!(track2[0].start_ticks, 0);
    assert_eq!(track2[1].id, ClipId(40));
    assert_eq!(track2[1].start_ticks, 960);
    assert_eq!(track2[2].id, ClipId(11));
    assert_eq!(track2[2].start_ticks, 1280);

    let del = engine.apply(EditOperation::ShuffleDelete {
        clip_id: ClipId(40),
    });
    assert!(del.is_ok());
    let track2_after = engine.state().track_clips_sorted(TrackId(2));
    assert_eq!(track2_after.len(), 2);
    assert_eq!(track2_after[0].start_ticks, 0);
    assert_eq!(track2_after[1].start_ticks, 960);
}

#[test]
fn snapping_prefers_closest_grid_boundary_or_marker_deterministically() {
    let mut engine = build_two_track_engine();
    assert!(
        engine
            .state_mut_checked()
            .add_marker(TimelineMarker {
                id: MarkerId(1),
                position_ticks: 1000,
                label: "副歌切入点".to_string(),
            })
            .is_ok()
    );
    let snap_marker = engine.snap_position(TrackId(1), 995, None);
    assert_eq!(snap_marker.snapped_ticks, 1000);
    assert_eq!(snap_marker.distance_ticks, 5);
    assert_eq!(snap_marker.kind, SnapKind::Marker(MarkerId(1)));

    let snap_grid = engine.snap_position(TrackId(1), 495, None);
    assert_eq!(snap_grid.snapped_ticks, 480);
    assert_eq!(snap_grid.distance_ticks, 15);
    assert_eq!(snap_grid.kind, SnapKind::Grid);

    let snap_none = engine.snap_position(TrackId(1), 700, None);
    assert_eq!(snap_none.snapped_ticks, 700);
    assert_eq!(snap_none.kind, SnapKind::None);
}

#[test]
fn crossfade_is_preserved_and_clamped_across_edits() {
    let mut engine = build_two_track_engine();
    let set_cf = engine.apply(EditOperation::SetCrossfade {
        track_id: TrackId(1),
        left_clip_id: ClipId(1),
        right_clip_id: ClipId(2),
        duration_ticks: 300,
        curve: CrossfadeCurve::SCurve,
    });
    assert!(set_cf.is_ok());
    let key = CrossfadeKey {
        track_id: TrackId(1),
        left_clip_id: ClipId(1),
        right_clip_id: ClipId(2),
    };
    assert!(engine.state().crossfades.contains_key(&key));

    let slide = engine.apply(EditOperation::SlideClip {
        clip_id: ClipId(2),
        delta_timeline_ticks: -800,
        apply_snap: false,
    });
    assert!(slide.is_ok());
    if let Some(cf) = engine.state().crossfades.get(&key) {
        assert_eq!(cf.curve, CrossfadeCurve::SCurve);
        assert_eq!(cf.duration_ticks, 160);
        assert!(cf.preserved);
    } else {
        assert!(false);
    }
}

#[test]
fn locked_track_and_locked_clip_reject_conflicting_edits_atomically() {
    let mut engine = build_two_track_engine();
    let before_checksum = engine.state().compute_checksum();
    assert!(
        engine
            .state_mut_checked()
            .set_track_locked(TrackId(2), true)
            .is_ok()
    );

    let ripple_all = engine.apply(EditOperation::RippleInsert {
        clip: build_clip(50, 1, 960, 240, 0, 1200),
        all_tracks: true,
        apply_snap: false,
    });
    assert!(matches!(
        ripple_all,
        Err(EditError::LockedTrackConflict {
            track_id: TrackId(2),
            ..
        })
    ));

    assert!(
        engine
            .state_mut_checked()
            .set_track_locked(TrackId(2), false)
            .is_ok()
    );
    assert!(
        engine
            .state_mut_checked()
            .set_clip_locked(ClipId(2), true)
            .is_ok()
    );

    let slip_locked = engine.apply(EditOperation::SlipClip {
        clip_id: ClipId(2),
        delta_source_ticks: 100,
    });
    assert!(matches!(
        slip_locked,
        Err(EditError::LockedClipConflict {
            clip_id: ClipId(2),
            ..
        })
    ));

    let overwrite_locked = engine.apply(EditOperation::OverwriteInsert {
        clip: build_clip(51, 1, 1000, 240, 0, 1200),
        apply_snap: false,
    });
    assert!(matches!(
        overwrite_locked,
        Err(EditError::LockedClipConflict {
            clip_id: ClipId(2),
            ..
        })
    ));

    assert!(
        engine
            .state_mut_checked()
            .set_clip_locked(ClipId(2), false)
            .is_ok()
    );
    assert_eq!(engine.state().compute_checksum(), before_checksum);
}

#[test]
fn undo_redo_transaction_log_and_rollback_verification_are_deterministic() {
    let mut engine = build_two_track_engine();
    let initial_checksum = engine.state().compute_checksum();

    let tx1 = engine.apply(EditOperation::RippleInsert {
        clip: build_clip(60, 1, 960, 480, 0, 1920),
        all_tracks: false,
        apply_snap: false,
    });
    assert!(tx1.is_ok());
    let after_tx1_checksum = engine.state().compute_checksum();
    assert_ne!(initial_checksum, after_tx1_checksum);

    let tx2 = engine.apply(EditOperation::SlipClip {
        clip_id: ClipId(60),
        delta_source_ticks: 120,
    });
    assert!(tx2.is_ok());
    let after_tx2_checksum = engine.state().compute_checksum();
    assert_eq!(engine.undo_log().len(), 2);

    let roundtrip = engine.verify_rollback_roundtrip();
    assert!(roundtrip.is_ok());
    if let Ok(audit) = roundtrip {
        assert!(audit.invariants_valid);
        assert!(audit.exact_match);
        assert_eq!(audit.restored_checksum, after_tx2_checksum);
    }

    let undo_2 = engine.undo();
    assert!(undo_2.is_ok());
    assert_eq!(engine.state().compute_checksum(), after_tx1_checksum);

    let undo_1 = engine.undo();
    assert!(undo_1.is_ok());
    assert_eq!(engine.state().compute_checksum(), initial_checksum);
    assert!(engine.undo().is_err());

    let redo_1 = engine.redo();
    assert!(redo_1.is_ok());
    assert_eq!(engine.state().compute_checksum(), after_tx1_checksum);

    let branch_tx = engine.apply(EditOperation::ShuffleDelete {
        clip_id: ClipId(60),
    });
    assert!(branch_tx.is_ok());
    assert!(engine.redo_log().is_empty());
}

#[test]
fn invariant_validation_rejects_zero_duration_source_oob_and_duplicate_id() {
    let mut state = TimelineState::new(SnapConfig::default(), CrossfadePolicy::default());
    assert!(
        state
            .add_track(TrackSpec {
                id: TrackId(1),
                name: "测试轨".to_string(),
                locked: false,
                shuffle_anchored: false,
            })
            .is_ok()
    );
    let zero_dur = state.insert_initial_clip(build_clip(1, 1, 0, 0, 0, 1000));
    assert!(matches!(zero_dur, Err(EditError::InvalidDuration { .. })));

    let oob_src = state.insert_initial_clip(build_clip(2, 1, 0, 600, 500, 1000));
    assert!(matches!(
        oob_src,
        Err(EditError::SourceOffsetOutOfBounds { .. })
    ));

    assert!(
        state
            .insert_initial_clip(build_clip(3, 1, 0, 480, 0, 1000))
            .is_ok()
    );
    let dup = state.insert_initial_clip(build_clip(3, 1, 480, 480, 0, 1000));
    assert!(matches!(dup, Err(EditError::DuplicateClipId { .. })));
}
