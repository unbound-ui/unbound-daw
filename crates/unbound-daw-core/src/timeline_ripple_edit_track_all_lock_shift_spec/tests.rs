use super::{
    AutomationPoint, AutomationPointId, ClipEdge, ClipId, LaneId, LockPolicy, MarkerId, MarkerKind,
    MarkerRipplePolicy, RippleConfig, RippleEditOp, RippleError, RippleMode, RippleTimelineState,
    TimelineClip, TimelineMarker, TimelineTrack, TrackId, ZeroClampPolicy,
};

fn build_demo_state(mode: RippleMode) -> RippleTimelineState {
    let mut cfg = RippleConfig::default();
    cfg.mode = mode;
    let mut state = match RippleTimelineState::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            loop {}
        }
    };
    let tracks = [
        TimelineTrack {
            id: TrackId(1),
            name: String::from("主唱"),
            order_index: 0,
            locked: false,
            ripple_exempt: false,
        },
        TimelineTrack {
            id: TrackId(2),
            name: String::from("吉他"),
            order_index: 1,
            locked: false,
            ripple_exempt: false,
        },
        TimelineTrack {
            id: TrackId(3),
            name: String::from("节拍参考轨"),
            order_index: 2,
            locked: true,
            ripple_exempt: false,
        },
    ];
    for t in tracks {
        assert!(state.add_track(t).is_ok());
    }
    let clips = [
        TimelineClip {
            id: ClipId(101),
            track_id: TrackId(1),
            name: String::from("主歌"),
            start: 100,
            duration: 200,
            source_offset: 0,
            locked: false,
        },
        TimelineClip {
            id: ClipId(102),
            track_id: TrackId(1),
            name: String::from("副歌"),
            start: 400,
            duration: 300,
            source_offset: 50,
            locked: false,
        },
        TimelineClip {
            id: ClipId(201),
            track_id: TrackId(2),
            name: String::from("扫弦"),
            start: 420,
            duration: 250,
            source_offset: 0,
            locked: false,
        },
        TimelineClip {
            id: ClipId(301),
            track_id: TrackId(3),
            name: String::from("锁定节拍"),
            start: 400,
            duration: 400,
            source_offset: 0,
            locked: false,
        },
    ];
    for c in clips {
        assert!(state.add_clip(c).is_ok());
    }
    let points = [
        AutomationPoint {
            id: AutomationPointId(1),
            track_id: TrackId(1),
            lane_id: LaneId(10),
            position: 450,
            value_bps: 7500,
            locked: false,
        },
        AutomationPoint {
            id: AutomationPointId(2),
            track_id: TrackId(2),
            lane_id: LaneId(20),
            position: 480,
            value_bps: 5000,
            locked: false,
        },
        AutomationPoint {
            id: AutomationPointId(3),
            track_id: TrackId(3),
            lane_id: LaneId(30),
            position: 460,
            value_bps: 6000,
            locked: false,
        },
    ];
    for p in points {
        assert!(state.add_automation_point(p).is_ok());
    }
    let markers = [
        TimelineMarker {
            id: MarkerId(1),
            position: 400,
            label: String::from("全局副歌"),
            kind: MarkerKind::Section,
            track_scope: None,
            locked: false,
        },
        TimelineMarker {
            id: MarkerId(2),
            position: 410,
            label: String::from("主唱提示"),
            kind: MarkerKind::Cue,
            track_scope: Some(TrackId(1)),
            locked: false,
        },
        TimelineMarker {
            id: MarkerId(3),
            position: 430,
            label: String::from("锁定轨道提示"),
            kind: MarkerKind::Cue,
            track_scope: Some(TrackId(3)),
            locked: false,
        },
    ];
    for m in markers {
        assert!(state.add_marker(m).is_ok());
    }
    state
}

#[test]
fn ripple_off_keeps_downstream_items_unchanged() {
    let mut state = build_demo_state(RippleMode::Off);
    let report = state.apply_edit(RippleEditOp::InsertGap {
        anchor_track: TrackId(1),
        position: 350,
        length: 120,
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.shifted_clips, 0);
        assert_eq!(r.shifted_automation_points, 0);
        assert_eq!(r.shifted_markers, 0);
        assert!(r.snapshot.is_noop());
    }
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(400));
    assert_eq!(state.undo_len(), 0);
}

#[test]
fn ripple_per_track_shifts_only_anchor_track_and_scoped_markers() {
    let mut state = build_demo_state(RippleMode::PerTrack);
    let before_fp = state.state_fingerprint();
    let report = state.apply_edit(RippleEditOp::InsertGap {
        anchor_track: TrackId(1),
        position: 350,
        length: 100,
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.shifted_clips, 1);
        assert_eq!(r.shifted_automation_points, 1);
        assert_eq!(r.shifted_markers, 1);
        assert_eq!(r.snapshot.effective_delta, 100);
    }
    assert_eq!(state.clips().get(&ClipId(101)).map(|c| c.start), Some(100));
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(500));
    assert_eq!(state.clips().get(&ClipId(201)).map(|c| c.start), Some(420));
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(1))
            .map(|p| p.position),
        Some(550)
    );
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(2))
            .map(|p| p.position),
        Some(480)
    );
    assert_eq!(
        state.markers().get(&MarkerId(1)).map(|m| m.position),
        Some(400)
    );
    assert_eq!(
        state.markers().get(&MarkerId(2)).map(|m| m.position),
        Some(510)
    );

    assert!(state.undo_last().is_ok());
    assert_eq!(state.state_fingerprint(), before_fp);
    assert!(state.redo_last().is_ok());
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(500));
}

#[test]
fn ripple_all_tracks_shifts_unlocked_tracks_and_exempts_locked_track() {
    let mut state = build_demo_state(RippleMode::AllTracks);
    let report = state.apply_edit(RippleEditOp::InsertGap {
        anchor_track: TrackId(1),
        position: 350,
        length: 80,
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.shifted_clips, 2);
        assert_eq!(r.shifted_automation_points, 2);
        assert_eq!(r.shifted_markers, 2);
        assert!(r.snapshot.skipped_locked_tracks.contains(&TrackId(3)));
    }
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(480));
    assert_eq!(state.clips().get(&ClipId(201)).map(|c| c.start), Some(500));
    assert_eq!(state.clips().get(&ClipId(301)).map(|c| c.start), Some(400));
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(3))
            .map(|p| p.position),
        Some(460)
    );
    assert_eq!(
        state.markers().get(&MarkerId(1)).map(|m| m.position),
        Some(480)
    );
    assert_eq!(
        state.markers().get(&MarkerId(2)).map(|m| m.position),
        Some(490)
    );
    assert_eq!(
        state.markers().get(&MarkerId(3)).map(|m| m.position),
        Some(430)
    );
}

#[test]
fn lock_policy_reject_blocks_operation_when_locked_track_affected() {
    let mut state = build_demo_state(RippleMode::AllTracks);
    let mut cfg = state.config().clone();
    cfg.lock_policy = LockPolicy::RejectIfLockedAffected;
    assert!(state.set_config(cfg).is_ok());
    let before_fp = state.state_fingerprint();
    let res = state.apply_edit(RippleEditOp::InsertGap {
        anchor_track: TrackId(1),
        position: 350,
        length: 80,
    });
    assert!(matches!(res, Err(RippleError::LockedProtected(_))));
    if let Err(err) = res {
        assert!(err.to_string().contains("锁定"));
    }
    assert_eq!(state.state_fingerprint(), before_fp);
}

#[test]
fn delete_range_removes_inside_and_ripples_downstream_with_undo_roundtrip() {
    let mut state = build_demo_state(RippleMode::PerTrack);
    let before_fp = state.state_fingerprint();
    let report = state.apply_edit(RippleEditOp::DeleteRange {
        anchor_track: TrackId(1),
        start: 80,
        end: 320,
        remove_fully_inside: true,
    });
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.removed_clips, 1);
        assert_eq!(r.shifted_clips, 1);
        assert_eq!(r.shifted_automation_points, 1);
        assert_eq!(r.shifted_markers, 1);
    }
    assert!(!state.clips().contains_key(&ClipId(101)));
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(160));
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(1))
            .map(|p| p.position),
        Some(210)
    );
    assert_eq!(
        state.markers().get(&MarkerId(2)).map(|m| m.position),
        Some(170)
    );

    assert!(state.undo_last().is_ok());
    assert_eq!(state.state_fingerprint(), before_fp);
    assert!(state.clips().contains_key(&ClipId(101)));
}

#[test]
fn trim_edge_end_and_start_preserve_ripple_and_source_offset() {
    let mut state = build_demo_state(RippleMode::PerTrack);
    let before_fp = state.state_fingerprint();
    let end_report = state.apply_edit(RippleEditOp::TrimEdge {
        anchor_track: TrackId(1),
        clip_id: ClipId(101),
        edge: ClipEdge::End,
        new_position: 360,
    });
    assert!(end_report.is_ok());
    assert_eq!(
        state.clips().get(&ClipId(101)).map(|c| c.duration),
        Some(260)
    );
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(460));

    let start_report = state.apply_edit(RippleEditOp::TrimEdge {
        anchor_track: TrackId(1),
        clip_id: ClipId(102),
        edge: ClipEdge::Start,
        new_position: 500,
    });
    assert!(start_report.is_ok());
    assert_eq!(
        state
            .clips()
            .get(&ClipId(102))
            .map(|c| (c.start, c.duration, c.source_offset)),
        Some((500, 260, 90))
    );

    assert!(state.undo_last().is_ok());
    assert!(state.undo_last().is_ok());
    assert_eq!(state.state_fingerprint(), before_fp);
}

#[test]
fn zero_clamp_and_reject_negative_policies_work_correctly() {
    let mut state = build_demo_state(RippleMode::PerTrack);
    let before_fp = state.state_fingerprint();
    let res = state.apply_edit(RippleEditOp::ShiftDownstream {
        anchor_track: TrackId(1),
        pivot: 350,
        delta: -430,
    });
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.clamped_count, 2);
        assert_eq!(r.shifted_clips, 1);
        assert_eq!(r.shifted_automation_points, 1);
        assert_eq!(r.shifted_markers, 1);
    }
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(0));
    assert_eq!(
        state.markers().get(&MarkerId(2)).map(|m| m.position),
        Some(0)
    );
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(1))
            .map(|p| p.position),
        Some(20)
    );
    assert!(state.undo_last().is_ok());
    assert_eq!(state.state_fingerprint(), before_fp);

    let mut cfg = state.config().clone();
    cfg.zero_clamp_policy = ZeroClampPolicy::RejectNegative;
    assert!(state.set_config(cfg).is_ok());
    let blocked = state.apply_edit(RippleEditOp::ShiftDownstream {
        anchor_track: TrackId(1),
        pivot: 350,
        delta: -430,
    });
    assert!(matches!(
        blocked,
        Err(RippleError::NegativeTimelineBlocked(_))
    ));
    assert_eq!(state.state_fingerprint(), before_fp);
}

#[test]
fn limit_delta_to_zero_preserves_relative_spacing() {
    let mut state = build_demo_state(RippleMode::AllTracks);
    let mut cfg = state.config().clone();
    cfg.zero_clamp_policy = ZeroClampPolicy::LimitDeltaToZero;
    cfg.marker_policy = MarkerRipplePolicy::GlobalOnlyInAllTracks;
    assert!(state.set_config(cfg).is_ok());

    let res = state.apply_edit(RippleEditOp::ShiftDownstream {
        anchor_track: TrackId(1),
        pivot: 350,
        delta: -500,
    });
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.snapshot.requested_delta, -500);
        assert_eq!(r.snapshot.effective_delta, -400);
    }
    assert_eq!(state.clips().get(&ClipId(102)).map(|c| c.start), Some(0));
    assert_eq!(state.clips().get(&ClipId(201)).map(|c| c.start), Some(20));
    assert_eq!(
        state
            .automation_points()
            .get(&AutomationPointId(1))
            .map(|p| p.position),
        Some(50)
    );
    assert_eq!(
        state.markers().get(&MarkerId(1)).map(|m| m.position),
        Some(0)
    );

    let mut state2 = build_demo_state(RippleMode::AllTracks);
    let mut cfg2 = state2.config().clone();
    cfg2.marker_policy = MarkerRipplePolicy::NeverShift;
    assert!(state2.set_config(cfg2).is_ok());
    let res2 = state2.apply_edit(RippleEditOp::ShiftDownstream {
        anchor_track: TrackId(1),
        pivot: 350,
        delta: -50,
    });
    assert!(res2.is_ok());
    assert_eq!(
        state2.markers().get(&MarkerId(1)).map(|m| m.position),
        Some(400)
    );
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let mut bad_cfg = RippleConfig::default();
    bad_cfg.min_clip_duration = 0;
    let err = RippleTimelineState::new(bad_cfg);
    assert!(matches!(err, Err(RippleError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("最小片段时长"));
    }

    let mut state = build_demo_state(RippleMode::PerTrack);
    let undo_err = state.undo_last();
    assert!(matches!(undo_err, Err(RippleError::EmptyUndoStack)));
    let redo_err = state.redo_last();
    assert!(matches!(redo_err, Err(RippleError::EmptyRedoStack)));
    let range_err = state.apply_edit(RippleEditOp::DeleteRange {
        anchor_track: TrackId(1),
        start: 300,
        end: 300,
        remove_fully_inside: true,
    });
    assert!(matches!(range_err, Err(RippleError::InvalidRange(_))));
    assert!(state.track_has_overlapping_clips(TrackId(1)).is_empty());
}
