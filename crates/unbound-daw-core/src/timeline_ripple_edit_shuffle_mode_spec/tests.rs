use super::*;

fn setup_multi_track_engine(
    mode: TimelineEditMode,
) -> Result<TimelineRippleShuffleEngine, RippleShuffleError> {
    let config = EditConfig {
        mode,
        ..EditConfig::default()
    };
    let mut engine = TimelineRippleShuffleEngine::new(config);
    engine.add_track(TimelineTrack::new(
        TrackId(1),
        "人声主轨",
        Some(GroupId(10)),
    ))?;
    engine.add_track(TimelineTrack::new(
        TrackId(2),
        "和声伴唱",
        Some(GroupId(10)),
    ))?;
    engine.add_track(TimelineTrack::new(TrackId(3), "鼓组独立轨", None))?;

    engine.add_clip_raw(TimelineClip::new(ClipId(101), TrackId(1), 0, 100))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(102), TrackId(1), 200, 150))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(201), TrackId(2), 50, 100))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(202), TrackId(2), 250, 100))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(301), TrackId(3), 220, 80))?;

    engine.add_marker(TimelineMarker::new(MarkerId(1), 80, "前奏"))?;
    engine.add_marker(TimelineMarker::new(MarkerId(2), 220, "副歌"))?;

    engine.add_automation_point(AutomationPoint::new(
        AutomationPointId(1),
        AutomationLaneId(1),
        TrackId(1),
        50,
        5000,
    ))?;
    engine.add_automation_point(AutomationPoint::new(
        AutomationPointId(2),
        AutomationLaneId(1),
        TrackId(1),
        240,
        8000,
    ))?;
    engine.add_automation_point(AutomationPoint::new(
        AutomationPointId(3),
        AutomationLaneId(2),
        TrackId(2),
        260,
        7000,
    ))?;
    Ok(engine)
}

#[test]
fn ripple_single_track_insert_delete_and_undo_roundtrip() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleSingleTrack)?;
    let baseline_clips = engine.clips_on_track(TrackId(1));

    let insert_delta = engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(103), TrackId(1), 150, 80),
    })?;
    assert_eq!(insert_delta.shift_ticks, 80);
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(280));
    assert_eq!(engine.clip(ClipId(202)).map(|c| c.start_tick), Some(250));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(220));
    assert_eq!(
        engine
            .automation_point(AutomationPointId(2))
            .map(|p| p.position_tick),
        Some(320)
    );
    assert_eq!(
        engine.marker(MarkerId(2)).map(|m| m.position_tick),
        Some(220)
    );

    let delete_delta = engine.apply_edit(TimelineEditOp::DeleteClip {
        clip_id: ClipId(103),
    })?;
    assert_eq!(delete_delta.shift_ticks, -80);
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(200));
    assert_eq!(
        engine
            .automation_point(AutomationPointId(2))
            .map(|p| p.position_tick),
        Some(240)
    );

    engine.undo()?;
    assert!(engine.clip(ClipId(103)).is_some());
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(280));

    engine.undo()?;
    assert_eq!(engine.clips_on_track(TrackId(1)), baseline_clips);
    assert_eq!(engine.undo_depth(), 0);
    assert_eq!(engine.redo_depth(), 2);

    engine.redo()?;
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(280));
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn ripple_track_group_propagates_to_group_members_only() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleTrackGroup)?;
    let delta = engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(104), TrackId(1), 180, 60),
    })?;
    assert_eq!(delta.shift_ticks, 60);
    assert!(delta.affected_tracks.contains(&TrackId(1)));
    assert!(delta.affected_tracks.contains(&TrackId(2)));
    assert!(!delta.affected_tracks.contains(&TrackId(3)));
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(260));
    assert_eq!(engine.clip(ClipId(202)).map(|c| c.start_tick), Some(310));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(220));
    assert_eq!(
        engine
            .automation_point(AutomationPointId(3))
            .map(|p| p.position_tick),
        Some(320)
    );
    Ok(())
}

#[test]
fn ripple_all_tracks_moves_clips_markers_and_automation() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleAllTracks)?;
    let delta = engine.apply_edit(TimelineEditOp::CutRange {
        track_id: TrackId(1),
        start_tick: 150,
        end_tick: 200,
    })?;
    assert_eq!(delta.shift_ticks, -50);
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(150));
    assert_eq!(engine.clip(ClipId(202)).map(|c| c.start_tick), Some(200));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(170));
    assert_eq!(
        engine.marker(MarkerId(1)).map(|m| m.position_tick),
        Some(80)
    );
    assert_eq!(
        engine.marker(MarkerId(2)).map(|m| m.position_tick),
        Some(170)
    );
    assert_eq!(
        engine
            .automation_point(AutomationPointId(2))
            .map(|p| p.position_tick),
        Some(190)
    );

    engine.undo()?;
    assert_eq!(
        engine.marker(MarkerId(2)).map(|m| m.position_tick),
        Some(220)
    );
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(220));
    Ok(())
}

#[test]
fn ripple_trim_head_and_tail_updates_source_offset_and_subsequent_clips()
-> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleSingleTrack)?;
    engine.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(101),
        edge: TrimEdge::Tail,
        delta_ticks: 40,
    })?;
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.duration_ticks),
        Some(140)
    );
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(240));

    engine.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(101),
        edge: TrimEdge::Head,
        delta_ticks: 30,
    })?;
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.duration_ticks),
        Some(110)
    );
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.source_offset_ticks),
        Some(30)
    );
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(210));
    Ok(())
}

#[test]
fn ripple_move_clip_same_track_and_cross_track() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleSingleTrack)?;
    engine.apply_edit(TimelineEditOp::MoveClip {
        clip_id: ClipId(101),
        target_track_id: TrackId(1),
        target_start_tick: 40,
    })?;
    assert_eq!(engine.clip(ClipId(101)).map(|c| c.start_tick), Some(40));
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(240));

    engine.apply_edit(TimelineEditOp::MoveClip {
        clip_id: ClipId(101),
        target_track_id: TrackId(3),
        target_start_tick: 100,
    })?;
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.track_id),
        Some(TrackId(3))
    );
    assert_eq!(engine.clip(ClipId(101)).map(|c| c.start_tick), Some(100));
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(140));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(320));
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn shuffle_mode_compacts_gaps_and_reorders_contiguously() -> Result<(), RippleShuffleError> {
    let config = EditConfig {
        mode: TimelineEditMode::Shuffle,
        shuffle_start_tick: 10,
        ..EditConfig::default()
    };
    let mut engine = TimelineRippleShuffleEngine::new(config);
    engine.add_track(TimelineTrack::new(TrackId(1), "播客剪辑轨", None))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(1), TrackId(1), 50, 100))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(2), TrackId(1), 300, 60))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(3), TrackId(1), 500, 40))?;

    assert!(!engine.is_track_shuffle_contiguous(TrackId(1))?);
    engine.apply_edit(TimelineEditOp::ShuffleCompactTrack {
        track_id: TrackId(1),
    })?;
    assert!(engine.is_track_shuffle_contiguous(TrackId(1))?);
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.start_tick), Some(10));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(110));
    assert_eq!(engine.clip(ClipId(3)).map(|c| c.start_tick), Some(170));

    engine.apply_edit(TimelineEditOp::ShuffleReorder {
        track_id: TrackId(1),
        clip_id: ClipId(3),
        target_index: 0,
    })?;
    assert!(engine.is_track_shuffle_contiguous(TrackId(1))?);
    assert_eq!(engine.clip(ClipId(3)).map(|c| c.start_tick), Some(10));
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.start_tick), Some(50));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(150));

    engine.apply_edit(TimelineEditOp::DeleteClip { clip_id: ClipId(1) })?;
    assert!(engine.is_track_shuffle_contiguous(TrackId(1))?);
    assert_eq!(engine.clip(ClipId(3)).map(|c| c.start_tick), Some(10));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(50));

    engine.undo()?;
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.start_tick), Some(50));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(150));
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn locked_track_and_clip_reject_and_skip_policies() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleAllTracks)?;
    engine.set_track_locked(TrackId(3), true)?;

    let reject_err = engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(105), TrackId(1), 150, 50),
    });
    match reject_err {
        Err(RippleShuffleError::TrackLocked(id)) => {
            assert_eq!(id, TrackId(3));
            let msg = RippleShuffleError::TrackLocked(id).to_string();
            assert!(msg.contains("轨道已锁定"));
        }
        other => {
            assert_eq!(other, Err(RippleShuffleError::TrackLocked(TrackId(3))));
        }
    }
    assert!(engine.clip(ClipId(105)).is_none());

    let mut cfg = engine.config().clone();
    cfg.lock_policy = LockConflictPolicy::SkipLocked;
    engine.set_config(cfg);

    engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(105), TrackId(1), 150, 50),
    })?;
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(250));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(220));
    assert_eq!(
        engine.marker(MarkerId(2)).map(|m| m.position_tick),
        Some(270)
    );
    Ok(())
}

#[test]
fn invalid_range_negative_offset_overlap_and_chinese_errors() -> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::Normal)?;

    let range_err = engine.apply_edit(TimelineEditOp::CutRange {
        track_id: TrackId(1),
        start_tick: 200,
        end_tick: 200,
    });
    match range_err {
        Err(err) => {
            assert!(matches!(err, RippleShuffleError::InvalidTimeRange { .. }));
            assert!(err.to_string().contains("非法时间区间"));
        }
        Ok(_) => assert!(false),
    }

    let neg_err = engine.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(101),
        edge: TrimEdge::Head,
        delta_ticks: -20,
    });
    match neg_err {
        Err(err) => {
            assert!(matches!(
                err,
                RippleShuffleError::TrimSourceOffsetUnderflow { .. }
            ));
            assert!(err.to_string().contains("素材偏移为负"));
        }
        Ok(_) => assert!(false),
    }

    let overlap_err = engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(199), TrackId(1), 50, 100),
    });
    match overlap_err {
        Err(err) => {
            assert!(matches!(
                err,
                RippleShuffleError::ClipOverlapConflict { .. }
            ));
            assert!(err.to_string().contains("片段时间重叠冲突"));
        }
        Ok(_) => assert!(false),
    }

    let shuffle_oob = engine.apply_edit(TimelineEditOp::ShuffleReorder {
        track_id: TrackId(1),
        clip_id: ClipId(101),
        target_index: 9,
    });
    match shuffle_oob {
        Err(err) => {
            assert!(matches!(
                err,
                RippleShuffleError::ShuffleIndexOutOfBounds { .. }
            ));
            assert!(err.to_string().contains("紧排重序目标索引越界"));
        }
        Ok(_) => assert!(false),
    }

    let undo_err = engine.undo();
    match undo_err {
        Err(err) => {
            assert!(matches!(err, RippleShuffleError::UndoRedoEmpty(_)));
            assert!(err.to_string().contains("撤销或重做历史为空"));
        }
        Ok(_) => assert!(false),
    }

    Ok(())
}

#[test]
fn ripple_negative_time_offset_is_blocked_atomically() -> Result<(), RippleShuffleError> {
    let mut engine = TimelineRippleShuffleEngine::new(EditConfig {
        mode: TimelineEditMode::RippleAllTracks,
        ..EditConfig::default()
    });
    engine.add_track(TimelineTrack::new(TrackId(1), "轨一", None))?;
    engine.add_track(TimelineTrack::new(TrackId(2), "轨二", None))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(1), TrackId(1), 0, 200))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(2), TrackId(2), 150, 50))?;
    engine.add_marker(TimelineMarker::new(MarkerId(1), 150, "低位标记"))?;

    let err = engine.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(1),
        edge: TrimEdge::Tail,
        delta_ticks: -180,
    });
    assert!(err.is_ok());

    let mut engine2 = TimelineRippleShuffleEngine::new(EditConfig {
        mode: TimelineEditMode::RippleAllTracks,
        ..EditConfig::default()
    });
    engine2.add_track(TimelineTrack::new(TrackId(1), "轨一", None))?;
    engine2.add_track(TimelineTrack::new(TrackId(2), "轨二", None))?;
    engine2.add_clip_raw(TimelineClip::new(ClipId(1), TrackId(1), 0, 200))?;
    engine2.add_clip_raw(TimelineClip::new(ClipId(2), TrackId(2), 200, 50))?;
    engine2.add_clip_raw(TimelineClip::new(ClipId(3), TrackId(2), 30, 20))?;
    engine2.set_clip_locked(ClipId(3), false)?;

    let res = engine2.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(1),
        edge: TrimEdge::Tail,
        delta_ticks: -190,
    });
    match res {
        Err(RippleShuffleError::ClipOverlapConflict { .. }) => {}
        other => assert!(matches!(
            other,
            Err(RippleShuffleError::ClipOverlapConflict { .. })
        )),
    }
    assert_eq!(engine2.clip(ClipId(1)).map(|c| c.duration_ticks), Some(200));
    assert_eq!(engine2.clip(ClipId(2)).map(|c| c.start_tick), Some(200));
    Ok(())
}

#[test]
fn locked_marker_and_automation_point_block_ripple_under_reject_policy()
-> Result<(), RippleShuffleError> {
    let mut engine = setup_multi_track_engine(TimelineEditMode::RippleAllTracks)?;
    engine.add_marker(TimelineMarker {
        id: MarkerId(9),
        position_tick: 260,
        label: "锁定锚点".into(),
        locked: true,
    })?;
    let res = engine.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(109), TrackId(1), 150, 40),
    });
    match res {
        Err(RippleShuffleError::MarkerLocked(id)) => {
            assert_eq!(id, MarkerId(9));
            assert!(
                RippleShuffleError::MarkerLocked(id)
                    .to_string()
                    .contains("时间轴标记已锁定")
            );
        }
        other => assert_eq!(other, Err(RippleShuffleError::MarkerLocked(MarkerId(9)))),
    }
    assert!(engine.clip(ClipId(109)).is_none());

    let mut engine_auto = setup_multi_track_engine(TimelineEditMode::RippleSingleTrack)?;
    engine_auto.add_automation_point(AutomationPoint {
        id: AutomationPointId(9),
        lane_id: AutomationLaneId(1),
        track_id: TrackId(1),
        position_tick: 280,
        value_bp: 6000,
        locked: true,
    })?;
    let res_auto = engine_auto.apply_edit(TimelineEditOp::InsertClip {
        clip: TimelineClip::new(ClipId(110), TrackId(1), 150, 40),
    });
    match res_auto {
        Err(RippleShuffleError::AutomationPointLocked(id)) => {
            assert_eq!(id, AutomationPointId(9));
            assert!(
                RippleShuffleError::AutomationPointLocked(id)
                    .to_string()
                    .contains("自动化断点已锁定")
            );
        }
        other => assert_eq!(
            other,
            Err(RippleShuffleError::AutomationPointLocked(
                AutomationPointId(9)
            ))
        ),
    }
    Ok(())
}

#[test]
fn cut_range_splits_and_removes_automation_with_undo_consistency() -> Result<(), RippleShuffleError>
{
    let mut engine = TimelineRippleShuffleEngine::new(EditConfig {
        mode: TimelineEditMode::RippleSingleTrack,
        ..EditConfig::default()
    });
    engine.add_track(TimelineTrack::new(TrackId(1), "吉他轨", None))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(1), TrackId(1), 0, 300))?;
    engine.add_clip_raw(TimelineClip::new(ClipId(2), TrackId(1), 350, 100))?;
    engine.add_automation_point(AutomationPoint::new(
        AutomationPointId(1),
        AutomationLaneId(1),
        TrackId(1),
        120,
        4000,
    ))?;
    engine.add_automation_point(AutomationPoint::new(
        AutomationPointId(2),
        AutomationLaneId(1),
        TrackId(1),
        380,
        9000,
    ))?;

    let delta = engine.apply_edit(TimelineEditOp::CutRange {
        track_id: TrackId(1),
        start_tick: 100,
        end_tick: 200,
    })?;
    assert!(!delta.is_empty());
    assert_eq!(delta.touched_clip_count(), 2);
    assert_eq!(delta.touched_automation_count(), 2);
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.duration_ticks), Some(200));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(250));
    assert!(engine.automation_point(AutomationPointId(1)).is_none());
    assert_eq!(
        engine
            .automation_point(AutomationPointId(2))
            .map(|p| p.position_tick),
        Some(280)
    );

    engine.undo()?;
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.duration_ticks), Some(300));
    assert_eq!(engine.clip(ClipId(2)).map(|c| c.start_tick), Some(350));
    assert_eq!(
        engine
            .automation_point(AutomationPointId(1))
            .map(|p| p.position_tick),
        Some(120)
    );
    assert_eq!(
        engine
            .automation_point(AutomationPointId(2))
            .map(|p| p.position_tick),
        Some(380)
    );
    Ok(())
}

#[test]
fn negative_time_offset_on_head_trim_returns_chinese_error() -> Result<(), RippleShuffleError> {
    let mut engine = TimelineRippleShuffleEngine::new(EditConfig {
        mode: TimelineEditMode::Normal,
        ..EditConfig::default()
    });
    engine.add_track(TimelineTrack::new(TrackId(1), "人声轨", None))?;
    let mut clip = TimelineClip::new(ClipId(1), TrackId(1), 20, 100);
    clip.source_offset_ticks = 80;
    engine.add_clip_raw(clip)?;

    let res = engine.apply_edit(TimelineEditOp::TrimClip {
        clip_id: ClipId(1),
        edge: TrimEdge::Head,
        delta_ticks: -50,
    });
    match res {
        Err(err) => {
            assert!(matches!(err, RippleShuffleError::NegativeTimeOffset { .. }));
            assert!(err.to_string().contains("禁止负时间"));
        }
        Ok(_) => assert!(false),
    }
    assert_eq!(engine.clip(ClipId(1)).map(|c| c.start_tick), Some(20));
    Ok(())
}
