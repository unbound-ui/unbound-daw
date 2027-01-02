use super::{
    CompGroupId, IsolationKind, PlaylistCompSwipeEngine, PlaylistTrackId, SeamFadeCurve,
    SilencePolicy, SwipeLaneError, TakeLaneId, TickRange,
};

fn build_two_lane_engine(policy: SilencePolicy) -> PlaylistCompSwipeEngine {
    let mut engine = PlaylistCompSwipeEngine::new(PlaylistTrackId(1), policy);
    assert_eq!(engine.add_lane(TakeLaneId(1), "遍次一".to_string()), Ok(()));
    assert_eq!(engine.add_lane(TakeLaneId(2), "遍次二".to_string()), Ok(()));
    assert!(engine.add_segment(TakeLaneId(1), 0, 1000, 0).is_ok());
    assert!(engine.add_segment(TakeLaneId(2), 0, 1000, 5000).is_ok());
    engine
}

#[test]
fn split_segment_preserves_continuity_and_offset() {
    let mut engine = PlaylistCompSwipeEngine::new(PlaylistTrackId(7), SilencePolicy::SkipAndBridge);
    assert_eq!(
        engine.add_lane(TakeLaneId(10), "主唱遍".to_string()),
        Ok(())
    );
    let seg_id = match engine.add_segment(TakeLaneId(10), 100, 500, 2000) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let pair = match engine.split_segment_at(TakeLaneId(10), seg_id, 250) {
        Ok(ids) => ids,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let lane = match engine.lane(TakeLaneId(10)) {
        Some(l) => l,
        None => {
            assert!(false, "lane missing");
            return;
        }
    };
    let left = match lane.segments.get(&pair.0) {
        Some(s) => s,
        None => {
            assert!(false, "left missing");
            return;
        }
    };
    let right = match lane.segments.get(&pair.1) {
        Some(s) => s,
        None => {
            assert!(false, "right missing");
            return;
        }
    };
    assert_eq!(left.start_tick, 100);
    assert_eq!(left.end_tick, 250);
    assert_eq!(left.source_offset_frames, 2000);
    assert_eq!(right.start_tick, 250);
    assert_eq!(right.end_tick, 500);
    assert_eq!(right.source_offset_frames, 2150);

    let err = engine.split_segment_at(TakeLaneId(10), pair.0, 100);
    assert_eq!(
        err,
        Err(SwipeLaneError::SplitOutOfBounds {
            split_tick: 100,
            start_tick: 100,
            end_tick: 250,
        })
    );
}

#[test]
fn quick_swipe_creates_mutually_exclusive_comp_and_seams() {
    let mut engine = build_two_lane_engine(SilencePolicy::SkipAndBridge);
    assert_eq!(
        engine.set_default_crossfade(12, SeamFadeCurve::SCurve),
        Ok(())
    );
    assert!(engine.quick_swipe_select(TakeLaneId(1), 0, 1000).is_ok());
    let receipt = match engine.quick_swipe_select(TakeLaneId(2), 300, 700) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(receipt.split_count, 4);
    assert_eq!(receipt.isolated_skipped_ranges.len(), 0);
    assert_eq!(engine.validate_invariants(), Ok(()));

    let active = engine.active_comp_segments();
    assert_eq!(active.len(), 3);
    assert_eq!(active[0].lane_id, TakeLaneId(1));
    assert_eq!(active[0].start_tick, 0);
    assert_eq!(active[0].end_tick, 300);
    assert_eq!(active[1].lane_id, TakeLaneId(2));
    assert_eq!(active[1].start_tick, 300);
    assert_eq!(active[1].end_tick, 700);
    assert_eq!(active[2].lane_id, TakeLaneId(1));
    assert_eq!(active[2].start_tick, 700);
    assert_eq!(active[2].end_tick, 1000);

    let seams = engine.seams();
    assert_eq!(seams.len(), 2);
    assert_eq!(seams[0].boundary_tick, 300);
    assert_eq!(seams[0].duration_ms, 12);
    assert_eq!(seams[0].curve, SeamFadeCurve::SCurve);
    assert_eq!(seams[1].boundary_tick, 700);
}

#[test]
fn strict_isolate_rejects_swipe_hitting_silence_zone() {
    let mut engine = build_two_lane_engine(SilencePolicy::StrictIsolate);
    let zone_id = match engine.add_silence_zone(
        TakeLaneId(2),
        400,
        500,
        IsolationKind::BreathNoiseGate,
        true,
    ) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let rev_before = engine.revision();
    let res = engine.quick_swipe_select(TakeLaneId(2), 300, 600);
    assert_eq!(res, Err(SwipeLaneError::SwipeTargetsSilenceZone(zone_id)));
    assert_eq!(engine.revision(), rev_before);
    assert!(engine.active_comp_segments().is_empty());

    assert_eq!(
        engine.add_silence_zone(TakeLaneId(2), 450, 550, IsolationKind::ManualMuteMask, true),
        Err(SwipeLaneError::OverlappingSilenceZone(zone_id))
    );
}

#[test]
fn skip_and_bridge_isolates_silence_zone_cleanly() {
    let mut engine = build_two_lane_engine(SilencePolicy::SkipAndBridge);
    assert!(engine.quick_swipe_select(TakeLaneId(1), 0, 1000).is_ok());
    assert!(
        engine
            .add_silence_zone(
                TakeLaneId(2),
                400,
                500,
                IsolationKind::BleedSuppression,
                true
            )
            .is_ok()
    );
    let receipt = match engine.quick_swipe_select(TakeLaneId(2), 200, 800) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        receipt.isolated_skipped_ranges,
        vec![TickRange {
            start_tick: 400,
            end_tick: 500
        }]
    );
    assert_eq!(engine.validate_invariants(), Ok(()));

    let active = engine.active_comp_segments();
    assert_eq!(active.len(), 5);
    assert_eq!(
        (active[0].lane_id, active[0].start_tick, active[0].end_tick),
        (TakeLaneId(1), 0, 200)
    );
    assert_eq!(
        (active[1].lane_id, active[1].start_tick, active[1].end_tick),
        (TakeLaneId(2), 200, 400)
    );
    assert_eq!(
        (active[2].lane_id, active[2].start_tick, active[2].end_tick),
        (TakeLaneId(1), 400, 500)
    );
    assert_eq!(
        (active[3].lane_id, active[3].start_tick, active[3].end_tick),
        (TakeLaneId(2), 500, 800)
    );
    assert_eq!(
        (active[4].lane_id, active[4].start_tick, active[4].end_tick),
        (TakeLaneId(1), 800, 1000)
    );
}

#[test]
fn mute_active_output_marks_isolated_slice_muted() {
    let mut engine = build_two_lane_engine(SilencePolicy::MuteActiveOutput);
    assert!(
        engine
            .add_silence_zone(TakeLaneId(2), 250, 350, IsolationKind::ManualMuteMask, true)
            .is_ok()
    );
    assert!(engine.quick_swipe_select(TakeLaneId(2), 100, 500).is_ok());

    let lane = match engine.lane(TakeLaneId(2)) {
        Some(l) => l,
        None => {
            assert!(false, "lane missing");
            return;
        }
    };
    let muted_selected: Vec<(u64, u64)> = lane
        .segments
        .values()
        .filter(|s| s.selected && s.muted)
        .map(|s| (s.start_tick, s.end_tick))
        .collect();
    assert_eq!(muted_selected, vec![(250, 350)]);

    let active = engine.active_comp_segments();
    assert_eq!(active.len(), 2);
    assert_eq!((active[0].start_tick, active[0].end_tick), (100, 250));
    assert_eq!((active[1].start_tick, active[1].end_tick), (350, 500));
    assert_eq!(engine.validate_invariants(), Ok(()));
}

#[test]
fn undo_redo_restores_exact_snapshot() {
    let mut engine = build_two_lane_engine(SilencePolicy::SkipAndBridge);
    assert!(engine.quick_swipe_select(TakeLaneId(1), 0, 1000).is_ok());
    let snap_after_first = engine.snapshot();

    assert!(engine.quick_swipe_select(TakeLaneId(2), 200, 600).is_ok());
    let snap_after_second = engine.snapshot();
    assert_ne!(snap_after_first, snap_after_second);

    assert!(engine.undo().is_ok());
    assert_eq!(engine.snapshot(), snap_after_first);

    assert!(engine.redo().is_ok());
    assert_eq!(engine.snapshot(), snap_after_second);

    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    assert_eq!(engine.undo(), Err(SwipeLaneError::NothingToUndo));
}

#[test]
fn protected_track_and_chinese_error_messages() {
    let mut engine = build_two_lane_engine(SilencePolicy::SkipAndBridge);
    engine.set_group_id(Some(CompGroupId(9)));
    assert_eq!(engine.group_id(), Some(CompGroupId(9)));
    engine.set_protected(true);
    let err = engine.quick_swipe_select(TakeLaneId(1), 0, 100);
    assert_eq!(err, Err(SwipeLaneError::TrackProtected(PlaylistTrackId(1))));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("已锁定"));
        assert!(msg.contains("刷选拼轨"));
    }
    assert_eq!(
        engine.set_default_crossfade(1, SeamFadeCurve::Linear),
        Err(SwipeLaneError::CrossfadeOutOfRange { duration_ms: 1 })
    );
}
