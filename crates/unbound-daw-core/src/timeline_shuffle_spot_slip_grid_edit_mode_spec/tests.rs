use super::{
    EditMode, EditModeError, FrameRate, GridConfig, GridSnapStrategy, SmpteTimecode, SpotAnchor,
    SpotConflictPolicy, TimelineClip, TimelineTrack, validate_edit_mode_matrix,
};

fn build_track(interval: u64, strategy: GridSnapStrategy) -> TimelineTrack {
    let grid = GridConfig::new(interval, 0, strategy).ok();
    assert!(grid.is_some());
    let grid_cfg = grid.unwrap_or(GridConfig {
        interval_samples: interval,
        origin_samples: 0,
        strategy,
    });
    let track = TimelineTrack::new("track-main", 48_000, grid_cfg).ok();
    assert!(track.is_some());
    track.unwrap_or_else(|| fallback_track(grid_cfg))
}

fn fallback_track(grid: GridConfig) -> TimelineTrack {
    TimelineTrack {
        track_id: "track-fallback".to_string(),
        sample_rate: 48_000,
        shuffle_locked: false,
        shuffle_anchor_samples: 0,
        grid,
        clips: std::collections::BTreeMap::new(),
        clip_order: Vec::new(),
    }
}

fn make_clip(id: &str, start: u64, len: u64, src_dur: u64) -> TimelineClip {
    TimelineClip {
        id: id.to_string(),
        start_sample: start,
        length_samples: len,
        source_offset_samples: 0,
        source_duration_samples: src_dur,
        sync_point_offset: 0,
        original_timestamp_samples: None,
        locked: false,
    }
}

#[test]
fn shuffle_insert_delete_reorder_keep_zero_gap() {
    let mut track = build_track(1000, GridSnapStrategy::Nearest);
    assert!(
        track
            .shuffle_insert(make_clip("a", 500, 1000, 4000), 0)
            .is_ok()
    );
    assert!(
        track
            .shuffle_insert(make_clip("b", 9000, 2000, 4000), 1)
            .is_ok()
    );
    assert!(
        track
            .shuffle_insert(make_clip("c", 0, 500, 4000), 1)
            .is_ok()
    );

    let ordered = track.ordered_clips();
    assert_eq!(ordered.len(), 3);
    assert_eq!(ordered[0].id, "a");
    assert_eq!(ordered[0].start_sample, 0);
    assert_eq!(ordered[1].id, "c");
    assert_eq!(ordered[1].start_sample, 1000);
    assert_eq!(ordered[2].id, "b");
    assert_eq!(ordered[2].start_sample, 1500);
    assert_eq!(track.total_gap_samples(), Ok(0));

    let del_res = track.shuffle_delete("c");
    assert!(del_res.is_ok());
    let ordered_after_del = track.ordered_clips();
    assert_eq!(ordered_after_del.len(), 2);
    assert_eq!(ordered_after_del[0].id, "a");
    assert_eq!(ordered_after_del[0].start_sample, 0);
    assert_eq!(ordered_after_del[1].id, "b");
    assert_eq!(ordered_after_del[1].start_sample, 1000);
    assert_eq!(track.total_gap_samples(), Ok(0));

    let reorder_res = track.shuffle_reorder("b", 0);
    assert!(reorder_res.is_ok());
    let ordered_after_reorder = track.ordered_clips();
    assert_eq!(ordered_after_reorder[0].id, "b");
    assert_eq!(ordered_after_reorder[0].start_sample, 0);
    assert_eq!(ordered_after_reorder[1].id, "a");
    assert_eq!(ordered_after_reorder[1].start_sample, 2000);
    assert_eq!(track.total_gap_samples(), Ok(0));
}

#[test]
fn shuffle_lock_blocks_mutating_shuffle_operations() {
    let mut track = build_track(1000, GridSnapStrategy::Nearest);
    assert!(
        track
            .insert_clip_raw(make_clip("a", 200, 1000, 4000))
            .is_ok()
    );
    assert!(
        track
            .insert_clip_raw(make_clip("b", 2500, 1000, 4000))
            .is_ok()
    );

    track.set_shuffle_lock(true);
    assert!(track.is_shuffle_locked());
    assert_eq!(track.compact_shuffle(), Err(EditModeError::ShuffleLocked));
    assert_eq!(
        track.shuffle_insert(make_clip("c", 0, 500, 4000), 1),
        Err(EditModeError::ShuffleLocked)
    );
    assert_eq!(track.shuffle_delete("a"), Err(EditModeError::ShuffleLocked));
    assert_eq!(
        track.shuffle_reorder("b", 0),
        Err(EditModeError::ShuffleLocked)
    );

    track.set_shuffle_lock(false);
    let compacted = track.compact_shuffle();
    assert!(compacted.is_ok());
    assert_eq!(track.total_gap_samples(), Ok(0));
    assert_eq!(track.get_clip("a").map(|c| c.start_sample), Some(0));
    assert_eq!(track.get_clip("b").map(|c| c.start_sample), Some(1000));
}

#[test]
fn spot_original_timestamp_and_smpte_anchor() {
    let mut track = build_track(4800, GridSnapStrategy::Nearest);
    let mut clip_a = make_clip("a", 0, 24_000, 96_000);
    clip_a.original_timestamp_samples = Some(48_000);
    clip_a.sync_point_offset = 6_000;
    assert!(track.insert_clip_raw(clip_a).is_ok());

    let res_ots = track.spot_place(
        "a",
        SpotAnchor::OriginalTimeStamp,
        true,
        SpotConflictPolicy::Reject,
    );
    assert!(res_ots.is_ok());
    assert_eq!(track.get_clip("a").map(|c| c.start_sample), Some(42_000));

    let tc = SmpteTimecode::parse("00:00:02:12", FrameRate::Fps24);
    assert!(tc.is_ok());
    let tc_val = tc.unwrap_or(SmpteTimecode {
        hours: 0,
        minutes: 0,
        seconds: 0,
        frames: 0,
        frame_rate: FrameRate::Fps24,
    });
    let res_smpte = track.spot_place(
        "a",
        SpotAnchor::UserSmpte(tc_val),
        false,
        SpotConflictPolicy::Reject,
    );
    assert!(res_smpte.is_ok());
    assert_eq!(track.get_clip("a").map(|c| c.start_sample), Some(120_000));

    let clip_no_ots = make_clip("b", 0, 4800, 48_000);
    assert!(track.insert_clip_raw(clip_no_ots).is_ok());
    assert_eq!(
        track.spot_place(
            "b",
            SpotAnchor::OriginalTimeStamp,
            false,
            SpotConflictPolicy::Reject
        ),
        Err(EditModeError::MissingOriginalTimestamp("b".to_string()))
    );
}

#[test]
fn spot_conflict_policies_reject_allow_and_push_right() {
    let mut track = build_track(1000, GridSnapStrategy::Nearest);
    assert!(track.insert_clip_raw(make_clip("a", 0, 1000, 5000)).is_ok());
    assert!(
        track
            .insert_clip_raw(make_clip("b", 2000, 1000, 5000))
            .is_ok()
    );
    assert!(
        track
            .insert_clip_raw(make_clip("c", 3100, 1000, 5000))
            .is_ok()
    );

    let reject = track.spot_place(
        "a",
        SpotAnchor::ExplicitSample(2500),
        false,
        SpotConflictPolicy::Reject,
    );
    assert!(matches!(reject, Err(EditModeError::ClipOverlap { .. })));

    let allow = track.spot_place(
        "a",
        SpotAnchor::ExplicitSample(2500),
        false,
        SpotConflictPolicy::AllowOverlap,
    );
    assert!(allow.is_ok());
    assert_eq!(track.detect_overlaps().map(|v| v.len()), Ok(2));

    let push = track.spot_place(
        "a",
        SpotAnchor::ExplicitSample(2500),
        false,
        SpotConflictPolicy::PushRight,
    );
    assert!(push.is_ok());
    assert_eq!(track.get_clip("a").map(|c| c.start_sample), Some(2500));
    assert_eq!(track.get_clip("b").map(|c| c.start_sample), Some(3500));
    assert_eq!(track.get_clip("c").map(|c| c.start_sample), Some(4500));
    assert_eq!(track.detect_overlaps().map(|v| v.len()), Ok(0));
}

#[test]
fn smpte_drop_frame_validation_and_roundtrip() {
    let invalid_df = SmpteTimecode::parse("00:01:00;00", FrameRate::Fps2997Drop);
    assert!(matches!(
        invalid_df,
        Err(EditModeError::InvalidSmpteDropFrame { .. })
    ));

    let valid_tenth_min = SmpteTimecode::parse("00:10:00;00", FrameRate::Fps2997Drop);
    assert!(valid_tenth_min.is_ok());

    let tc = SmpteTimecode::parse("00:01:00;02", FrameRate::Fps2997Drop);
    assert!(tc.is_ok());
    let tc_val = tc.unwrap_or(SmpteTimecode {
        hours: 0,
        minutes: 0,
        seconds: 0,
        frames: 0,
        frame_rate: FrameRate::Fps2997Drop,
    });
    assert_eq!(tc_val.to_total_frames(), Ok(1800));
    assert_eq!(tc_val.format_display(), "00:01:00;02");

    let samples = tc_val.to_samples(48_000);
    assert!(samples.is_ok());
    let recovered =
        SmpteTimecode::from_samples(samples.unwrap_or(0), 48_000, FrameRate::Fps2997Drop);
    assert_eq!(recovered, Ok(tc_val));
}

#[test]
fn slip_move_content_and_trim_bounds() {
    let mut track = build_track(1000, GridSnapStrategy::Nearest);
    let mut clip = make_clip("s1", 1000, 2000, 6000);
    clip.source_offset_samples = 1000;
    assert!(track.insert_clip_raw(clip).is_ok());

    let moved = track.slip_move("s1", 123);
    assert!(moved.is_ok());
    assert_eq!(track.get_clip("s1").map(|c| c.start_sample), Some(1123));

    let slipped = track.slip_content("s1", 500);
    assert!(slipped.is_ok());
    assert_eq!(
        track.get_clip("s1").map(|c| c.source_offset_samples),
        Some(1500)
    );

    let oob_slip = track.slip_content("s1", 3000);
    assert!(matches!(
        oob_slip,
        Err(EditModeError::SourceOffsetOutOfBounds { .. })
    ));

    let trimmed = track.slip_trim("s1", 623, 2500);
    assert!(trimmed.is_ok());
    assert_eq!(track.get_clip("s1").map(|c| c.start_sample), Some(623));
    assert_eq!(track.get_clip("s1").map(|c| c.length_samples), Some(2500));
    assert_eq!(
        track.get_clip("s1").map(|c| c.source_offset_samples),
        Some(1000)
    );
}

#[test]
fn absolute_vs_relative_grid_snap_behavior_differs() {
    let mut track = build_track(1000, GridSnapStrategy::Nearest);
    assert!(
        track
            .insert_clip_raw(make_clip("g1", 1250, 500, 4000))
            .is_ok()
    );

    let compared = track.compare_grid_modes("g1", 4100);
    assert_eq!(compared, Ok((4000, 4250)));

    let abs_res = track.grid_move("g1", 4100, false);
    assert!(abs_res.is_ok());
    assert_eq!(abs_res.map(|r| r.mode), Ok(EditMode::GridAbsolute));
    assert_eq!(track.get_clip("g1").map(|c| c.start_sample), Some(4000));

    let mut rel_track = build_track(1000, GridSnapStrategy::Nearest);
    assert!(
        rel_track
            .insert_clip_raw(make_clip("g1", 1250, 500, 4000))
            .is_ok()
    );
    let rel_res = rel_track.grid_move("g1", 4100, true);
    assert!(rel_res.is_ok());
    assert_eq!(rel_res.map(|r| r.mode), Ok(EditMode::GridRelative));
    assert_eq!(rel_track.get_clip("g1").map(|c| c.start_sample), Some(4250));
}

#[test]
fn grid_snap_strategies_floor_ceil_nearest_and_matrix() {
    let floor_grid = GridConfig::new(1000, 100, GridSnapStrategy::Floor);
    let ceil_grid = GridConfig::new(1000, 100, GridSnapStrategy::Ceil);
    let nearest_grid = GridConfig::new(1000, 100, GridSnapStrategy::Nearest);
    assert!(floor_grid.is_ok() && ceil_grid.is_ok() && nearest_grid.is_ok());

    if let (Ok(fg), Ok(cg), Ok(ng)) = (floor_grid, ceil_grid, nearest_grid) {
        assert_eq!(fg.snap_absolute(1600), Ok(1100));
        assert_eq!(cg.snap_absolute(1600), Ok(2100));
        assert_eq!(ng.snap_absolute(1600), Ok(2100));
        assert_eq!(ng.snap_absolute(1599), Ok(1100));
    }

    let matrix = validate_edit_mode_matrix(48_000, 1000);
    assert!(matrix.is_ok());
    assert_eq!(matrix.map(|m| m.len()), Ok(5));
    assert_eq!(
        validate_edit_mode_matrix(0, 1000),
        Err(EditModeError::InvalidSampleRate)
    );
    assert_eq!(
        validate_edit_mode_matrix(48_000, 0),
        Err(EditModeError::InvalidGridInterval)
    );
}
