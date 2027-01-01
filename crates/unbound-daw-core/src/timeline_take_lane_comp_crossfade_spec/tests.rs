use super::*;

fn build_demo_session() -> Result<TakeLaneCompSession, TakeLaneCompError> {
    let mut session = TakeLaneCompSession::new(TrackId(1), "主唱人声轨".to_owned(), 48_000, 1_000)?;

    let mut lane1 = TakeLane::new(TakeLaneId(1), 1, "第一遍主唱".to_owned())?;
    lane1.add_clip(TakeClip::new(
        TakeClipId(101),
        0,
        10_000,
        4_800,
        4_800,
        4_800,
        0.0,
    )?)?;

    let mut lane2 = TakeLane::new(TakeLaneId(2), 2, "第二遍主唱".to_owned())?;
    lane2.add_clip(TakeClip::new(
        TakeClipId(102),
        0,
        10_000,
        4_800,
        4_800,
        4_800,
        -3.0,
    )?)?;

    let mut lane3 = TakeLane::new(TakeLaneId(3), 3, "第三遍副歌".to_owned())?;
    lane3.add_clip(TakeClip::new(
        TakeClipId(103),
        0,
        10_000,
        4_800,
        4_800,
        4_800,
        1.5,
    )?)?;

    session.register_take_lane(lane1)?;
    session.register_take_lane(lane2)?;
    session.register_take_lane(lane3)?;
    Ok(session)
}

#[test]
fn test_default_constants_and_session_metadata() -> Result<(), TakeLaneCompError> {
    assert!((default_crossfade_ms() - 10.0).abs() <= 1e-12);
    assert!((min_crossfade_ms() - 2.0).abs() <= 1e-12);
    assert!((max_crossfade_ms() - 50.0).abs() <= 1e-12);
    assert_eq!(default_max_undo_depth(), 256);

    let session = build_demo_session()?;
    assert_eq!(session.track_id(), TrackId(1));
    assert_eq!(session.track_name(), "主唱人声轨");
    assert_eq!(session.sample_rate_hz(), 48_000);
    assert_eq!(session.ticks_per_second(), 1_000);
    assert_eq!(session.revision(), 0);
    assert_eq!(
        session.boundary_policy(),
        CrossfadeBoundaryPolicy::StrictRejectOverlap
    );
    assert_eq!(session.lanes().len(), 3);
    assert_eq!(session.default_crossfade(), CrossfadeSpec::default());
    Ok(())
}

#[test]
fn test_crossfade_curves_equal_power_linear_and_scurve() -> Result<(), TakeLaneCompError> {
    assert_eq!(CrossfadeCurveKind::EqualPower.label_zh(), "等功率");
    assert_eq!(CrossfadeCurveKind::Linear.label_zh(), "线性");
    assert_eq!(CrossfadeCurveKind::SCurve.label_zh(), "S 形等功率");

    for step in 0..=20 {
        let t = (step as f64) / 20.0;
        let (ep_out, ep_in) = CrossfadeCurveKind::EqualPower.gains_at(t)?;
        let energy = ep_out * ep_out + ep_in * ep_in;
        assert!((energy - 1.0).abs() <= 1e-12);

        let (lin_out, lin_in) = CrossfadeCurveKind::Linear.gains_at(t)?;
        assert!(((lin_out + lin_in) - 1.0).abs() <= 1e-12);

        let (sc_out, sc_in) = CrossfadeCurveKind::SCurve.gains_at(t)?;
        let sc_energy = sc_out * sc_out + sc_in * sc_in;
        assert!((sc_energy - 1.0).abs() <= 1e-12);
    }

    let nan_err = CrossfadeCurveKind::EqualPower.gains_at(f64::NAN);
    assert_eq!(
        nan_err,
        Err(TakeLaneCompError::NonFiniteCrossfadeParameter { field: "progress" })
    );
    Ok(())
}

#[test]
fn test_quick_swipe_carving_and_flattened_manifest() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    let s1 = session.assign_swipe_range(TakeLaneId(1), 0, 6_000)?;
    let s2 = session.assign_swipe_range(TakeLaneId(2), 2_000, 4_000)?;
    assert_ne!(s1, s2);
    assert_eq!(session.slices().len(), 3);

    let ordered: Vec<&CompSlice> = session.slices().values().collect();
    assert_eq!(ordered[0].lane_id, TakeLaneId(1));
    assert_eq!(ordered[0].start_tick, 0);
    assert_eq!(ordered[0].end_tick, 2_000);
    assert_eq!(ordered[1].lane_id, TakeLaneId(2));
    assert_eq!(ordered[1].start_tick, 2_000);
    assert_eq!(ordered[1].end_tick, 4_000);
    assert_eq!(ordered[2].lane_id, TakeLaneId(1));
    assert_eq!(ordered[2].start_tick, 4_000);
    assert_eq!(ordered[2].end_tick, 6_000);
    assert_eq!(ordered[2].source_offset_frames, 4_800 + 4_000 * 48);

    let manifest = session.build_flattened_manifest()?;
    assert_eq!(manifest.segments.len(), 3);
    assert_eq!(manifest.crossfades.len(), 2);
    assert_eq!(manifest.total_covered_ticks, 6_000);
    assert_eq!(manifest.total_covered_frames, 6_000 * 48);
    assert_eq!(manifest.referenced_lanes.len(), 2);
    assert_eq!(manifest.crossfades[0].seam_tick, 2_000);
    assert_eq!(manifest.crossfades[1].seam_tick, 4_000);
    assert_eq!(manifest.segments[0].fade_out_frames, 480);
    assert_eq!(manifest.segments[1].fade_in_frames, 480);
    assert_eq!(manifest.segments[1].fade_out_frames, 480);
    assert_eq!(manifest.segments[2].fade_in_frames, 480);
    assert_ne!(manifest.deterministic_digest, 0);
    Ok(())
}

#[test]
fn test_strict_overlap_rejection_and_clamp_mode() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    let default_20ms = CrossfadeSpec::new(20.0, 0.0, CrossfadeCurveKind::EqualPower, true)?;
    session.set_default_crossfade(default_20ms)?;

    let _s1 = session.assign_swipe_range(TakeLaneId(1), 0, 1_000)?;
    let err = session.assign_swipe_range(TakeLaneId(2), 1_000, 1_016);
    assert!(matches!(
        err,
        Err(TakeLaneCompError::CrossfadeExceedsSegmentHalf {
            seam_tick: 1_000,
            required_ticks: 10,
            max_allowed_ticks: 8,
        })
    ));

    session.set_boundary_policy(CrossfadeBoundaryPolicy::ClampToNonOverlapping);
    let _s2 = session.assign_swipe_range(TakeLaneId(2), 1_000, 1_016)?;
    let _s3 = session.assign_swipe_range(TakeLaneId(3), 1_016, 2_000)?;
    let report = session.validate_crossfades()?;
    assert!(report.overlap_free);
    assert_eq!(report.clamped_seam_ticks.len(), 2);

    let windows: Vec<&CrossfadeWindow> = report.seam_windows.values().collect();
    assert_eq!(windows.len(), 2);
    assert!(windows[0].window_end_tick <= windows[1].window_start_tick);
    assert!(windows[0].was_clamped && windows[1].was_clamped);
    Ok(())
}

#[test]
fn test_strict_boundary_overlap_with_biased_crossfades() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    let s1 = session.assign_swipe_range(TakeLaneId(1), 0, 1_000)?;
    let s2 = session.assign_swipe_range(TakeLaneId(2), 1_000, 1_060)?;
    let s3 = session.assign_swipe_range(TakeLaneId(3), 1_060, 2_000)?;

    let right_biased = CrossfadeSpec::new(30.0, 1.0, CrossfadeCurveKind::Linear, false)?;
    let w1 = session.set_seam_crossfade(s1, s2, right_biased)?;
    assert_eq!(w1.window_start_tick, 1_000);
    assert_eq!(w1.window_end_tick, 1_030);

    let left_biased = CrossfadeSpec::new(30.0, -1.0, CrossfadeCurveKind::Linear, false)?;
    let w2 = session.set_seam_crossfade(s2, s3, left_biased)?;
    assert_eq!(w2.window_start_tick, 1_030);
    assert_eq!(w2.window_end_tick, 1_060);
    assert_eq!(session.seam_specs().len(), 2);

    let wider_right = CrossfadeSpec::new(40.0, 1.0, CrossfadeCurveKind::Linear, false)?;
    let overlap_err = session.set_seam_crossfade(s1, s2, wider_right);
    assert!(matches!(
        overlap_err,
        Err(TakeLaneCompError::CrossfadeExceedsSegmentHalf { .. })
    ));
    Ok(())
}

#[test]
fn test_handle_budget_validation_rejects_and_clamps() -> Result<(), TakeLaneCompError> {
    let mut session = TakeLaneCompSession::new(TrackId(2), "吉他轨".to_owned(), 48_000, 1_000)?;
    let mut lane1 = TakeLane::new(TakeLaneId(1), 1, "吉他第一遍".to_owned())?;
    lane1.add_clip(TakeClip::new(TakeClipId(201), 0, 1_000, 0, 0, 48, 0.0)?)?;
    let mut lane2 = TakeLane::new(TakeLaneId(2), 2, "吉他第二遍".to_owned())?;
    lane2.add_clip(TakeClip::new(TakeClipId(202), 1_000, 2_000, 0, 48, 0, 0.0)?)?;
    session.register_take_lane(lane1)?;
    session.register_take_lane(lane2)?;

    session.assign_swipe_range(TakeLaneId(1), 0, 1_000)?;
    let err = session.assign_swipe_range(TakeLaneId(2), 1_000, 2_000);
    assert!(matches!(
        err,
        Err(TakeLaneCompError::CrossfadeExceedsHandleBudget { .. })
    ));

    session.set_boundary_policy(CrossfadeBoundaryPolicy::ClampToNonOverlapping);
    session.assign_swipe_range(TakeLaneId(2), 1_000, 2_000)?;
    let report = session.validate_crossfades()?;
    assert!(report.clamped_seam_ticks.contains(&1_000));
    let win = report.seam_windows.get(&1_000);
    assert!(win.is_some());
    if let Some(w) = win {
        assert!((w.effective_duration_ms - 2.0).abs() <= 1e-6);
    }
    Ok(())
}

#[test]
fn test_split_slice_and_slide_seam_updates_offsets() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    let s1 = session.assign_swipe_range(TakeLaneId(1), 0, 4_000)?;
    let (left_id, right_id) = session.split_slice_at(s1, 2_000)?;
    assert_eq!(left_id, s1);
    assert_ne!(left_id, right_id);
    assert_eq!(session.slices().len(), 2);

    let s2 = session.assign_swipe_range(TakeLaneId(2), 2_000, 4_000)?;
    session.slide_seam(left_id, s2, 2_500)?;

    let ordered: Vec<&CompSlice> = session.slices().values().collect();
    assert_eq!(ordered[0].end_tick, 2_500);
    assert_eq!(ordered[1].start_tick, 2_500);
    assert_eq!(ordered[1].source_offset_frames, 4_800 + 2_500 * 48);

    let oob_err = session.slide_seam(left_id, s2, 4_000);
    assert!(matches!(
        oob_err,
        Err(TakeLaneCompError::SeamSlideOutOfBounds { .. })
    ));
    Ok(())
}

#[test]
fn test_clear_range_and_undo_redo_snapshot_roundtrip() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    let initial_digest = session.state_digest();

    let s1 = session.assign_swipe_range(TakeLaneId(1), 0, 5_000)?;
    let rev1_digest = session.state_digest();
    let s2 = session.assign_swipe_range(TakeLaneId(2), 2_000, 4_000)?;
    let _ = (s1, s2);
    let rev2_digest = session.state_digest();

    let cleared = session.clear_range(2_500, 3_500)?;
    assert_eq!(cleared, 1);
    assert_eq!(session.slices().len(), 4);
    assert_eq!(session.undo_depth(), 3);
    assert_eq!(session.redo_depth(), 0);

    session.undo()?;
    assert_eq!(session.state_digest(), rev2_digest);
    session.undo()?;
    assert_eq!(session.state_digest(), rev1_digest);
    session.undo()?;
    assert_eq!(session.state_digest(), initial_digest);
    assert_eq!(session.undo(), Err(TakeLaneCompError::NothingToUndo));

    session.redo()?;
    assert_eq!(session.state_digest(), rev1_digest);
    session.redo()?;
    assert_eq!(session.state_digest(), rev2_digest);
    session.redo()?;
    assert_eq!(session.redo(), Err(TakeLaneCompError::NothingToRedo));

    let target_snap_id = session.undo_history()[1].snapshot_id;
    session.restore_snapshot(target_snap_id)?;
    assert_eq!(session.state_digest(), rev1_digest);
    Ok(())
}

#[test]
fn test_undo_depth_limit_and_lane_locking_guards() -> Result<(), TakeLaneCompError> {
    let mut session = build_demo_session()?;
    assert_eq!(
        session.set_max_undo_depth(0),
        Err(TakeLaneCompError::InvalidUndoDepth)
    );
    session.set_max_undo_depth(2)?;

    session.assign_swipe_range(TakeLaneId(1), 0, 1_000)?;
    session.assign_swipe_range(TakeLaneId(2), 1_000, 2_000)?;
    session.assign_swipe_range(TakeLaneId(3), 2_000, 3_000)?;
    assert_eq!(session.undo_depth(), 2);

    session.set_lane_locked(TakeLaneId(1), true)?;
    let locked_err = session.assign_swipe_range(TakeLaneId(1), 3_000, 4_000);
    assert_eq!(
        locked_err,
        Err(TakeLaneCompError::TakeLaneLocked(TakeLaneId(1)))
    );

    let clip_err = session.add_take_clip(
        TakeLaneId(1),
        TakeClip::new(TakeClipId(999), 11_000, 12_000, 0, 0, 0, 0.0)?,
    );
    assert_eq!(
        clip_err,
        Err(TakeLaneCompError::TakeLaneLocked(TakeLaneId(1)))
    );
    Ok(())
}

#[test]
fn test_take_lane_clip_overlap_and_session_validation_errors() -> Result<(), TakeLaneCompError> {
    assert_eq!(
        TakeLaneCompSession::new(TrackId(1), "   ".to_owned(), 48_000, 1_000),
        Err(TakeLaneCompError::EmptyTrackName)
    );
    assert_eq!(
        TakeLaneCompSession::new(TrackId(1), "主轨".to_owned(), 0, 1_000),
        Err(TakeLaneCompError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        TakeLaneCompSession::new(TrackId(1), "主轨".to_owned(), 48_000, 0),
        Err(TakeLaneCompError::InvalidTicksPerSecond {
            ticks_per_second: 0,
        })
    );

    let mut lane = TakeLane::new(TakeLaneId(5), 1, "人声子轨".to_owned())?;
    lane.add_clip(TakeClip::new(TakeClipId(1), 100, 500, 0, 0, 0, 0.0)?)?;
    let overlap = lane.add_clip(TakeClip::new(TakeClipId(2), 400, 800, 0, 0, 0, 0.0)?);
    assert_eq!(
        overlap,
        Err(TakeLaneCompError::TakeClipOverlap {
            lane_id: TakeLaneId(5),
            start_tick: 400,
            end_tick: 800,
        })
    );
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese_and_complete() -> Result<(), TakeLaneCompError> {
    let mut lane = TakeLane::new(TakeLaneId(10), 1, "人声轨".to_owned())?;
    lane.add_clip(TakeClip::new(TakeClipId(1), 0, 1_000, 0, 0, 0, 0.0)?)?;
    assert_eq!(lane.clip_count(), 1);
    assert_eq!(lane.clips().len(), 1);

    let errors = [
        TakeLaneCompError::EmptyTrackName,
        TakeLaneCompError::EmptyTakeLaneLabel,
        TakeLaneCompError::InvalidSampleRate { sample_rate_hz: 0 },
        TakeLaneCompError::InvalidTicksPerSecond {
            ticks_per_second: 0,
        },
        TakeLaneCompError::InvalidTickRange {
            start_tick: 100,
            end_tick: 50,
        },
        TakeLaneCompError::NonFiniteGainDb { gain_db: f64::NAN },
        TakeLaneCompError::TakeLaneAlreadyExists(TakeLaneId(1)),
        TakeLaneCompError::TakeLaneNotFound(TakeLaneId(9)),
        TakeLaneCompError::TakeLaneLimitExceeded { max_lanes: 64 },
        TakeLaneCompError::TakeLaneLocked(TakeLaneId(2)),
        TakeLaneCompError::TakeClipOverlap {
            lane_id: TakeLaneId(1),
            start_tick: 10,
            end_tick: 20,
        },
        TakeLaneCompError::TakeCoverageMissing {
            lane_id: TakeLaneId(1),
            start_tick: 0,
            end_tick: 500,
        },
        TakeLaneCompError::CompSliceNotFound(CompSliceId(42)),
        TakeLaneCompError::SplitTickOutOfBounds {
            slice_id: CompSliceId(1),
            split_tick: 999,
        },
        TakeLaneCompError::NonFiniteCrossfadeParameter {
            field: "duration_ms",
        },
        TakeLaneCompError::CrossfadeDurationOutOfRange { duration_ms: 80.0 },
        TakeLaneCompError::CrossfadeCenterBiasOutOfRange { center_bias: 2.0 },
        TakeLaneCompError::CrossfadeBoundaryOverlap {
            left_seam_tick: 100,
            right_seam_tick: 110,
            required_ticks: 20,
            available_ticks: 10,
        },
        TakeLaneCompError::CrossfadeExceedsSegmentHalf {
            seam_tick: 100,
            required_ticks: 20,
            max_allowed_ticks: 10,
        },
        TakeLaneCompError::CrossfadeExceedsHandleBudget {
            seam_tick: 100,
            required_frames: 480,
            available_frames: 100,
        },
        TakeLaneCompError::AdjacentSeamNotFound {
            left_slice_id: CompSliceId(1),
            right_slice_id: CompSliceId(3),
        },
        TakeLaneCompError::SeamSlideOutOfBounds {
            new_boundary_tick: 10,
            min_tick: 100,
            max_tick: 200,
        },
        TakeLaneCompError::NothingToUndo,
        TakeLaneCompError::NothingToRedo,
        TakeLaneCompError::SnapshotNotFound(SnapshotId(7)),
        TakeLaneCompError::InvalidUndoDepth,
        TakeLaneCompError::TickArithmeticOverflow,
    ];

    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
