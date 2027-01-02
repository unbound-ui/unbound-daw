use super::*;

fn setup_vocal_registry() -> Result<MultiTrackLaneRegistry, LaneCollapseSoloError> {
    let mut reg = MultiTrackLaneRegistry::new();
    reg.register_track("trk-vocal", "主唱录制轨")?;

    let lane_1 = RecordingLane::new(
        "lane-1",
        "trk-vocal",
        "录制 1",
        LaneSourceKind::RecordingTake,
        1,
    )?;
    let lane_2 = RecordingLane::new(
        "lane-2",
        "trk-vocal",
        "录制 2",
        LaneSourceKind::OverdubTake,
        2,
    )?;
    let lane_3 = RecordingLane::new(
        "lane-3",
        "trk-vocal",
        "补录 3",
        LaneSourceKind::PunchInTake,
        3,
    )?;

    reg.add_lane(lane_1)?;
    reg.add_lane(lane_2)?;
    reg.add_lane(lane_3)?;

    let s1 = TakeSlice::new(
        "slice-a",
        "trk-vocal",
        "lane-1",
        TickRange::new(0, 1920)?,
        1,
        80,
        false,
        false,
        true,
        0.0,
        0,
        SliceSelectionState::Candidate,
    )?;
    let s2 = TakeSlice::new(
        "slice-b",
        "trk-vocal",
        "lane-2",
        TickRange::new(960, 2880)?,
        2,
        92,
        false,
        false,
        true,
        0.0,
        0,
        SliceSelectionState::ActiveComp,
    )?;
    let s3 = TakeSlice::new(
        "slice-c",
        "trk-vocal",
        "lane-3",
        TickRange::new(1440, 2400)?,
        3,
        65,
        true,
        false,
        false,
        -1.5,
        0,
        SliceSelectionState::Candidate,
    )?;

    reg.add_slice(s1)?;
    reg.add_slice(s2)?;
    reg.add_slice(s3)?;
    Ok(reg)
}

#[test]
fn test_validation_and_chinese_error_messages() -> Result<(), LaneCollapseSoloError> {
    let mut reg = MultiTrackLaneRegistry::new();
    let err = reg.register_track("   ", "空轨");
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不能为空"));
    }

    let range_err = TickRange::new(960, 960);
    assert!(range_err.is_err());
    if let Err(e) = range_err {
        assert!(e.to_string().contains("时间范围非法"));
    }

    let gain_err = TakeSlice::new(
        "s-bad",
        "t",
        "l",
        TickRange::new(0, 10)?,
        1,
        50,
        false,
        false,
        false,
        f64::NAN,
        0,
        SliceSelectionState::Candidate,
    );
    assert!(gain_err.is_err());
    if let Err(e) = gain_err {
        assert!(e.to_string().contains("切片增益非法"));
    }
    Ok(())
}

#[test]
fn test_priority_arbitration_with_pin_and_overlap() -> Result<(), LaneCollapseSoloError> {
    let reg = setup_vocal_registry()?;
    let window = TickRange::new(0, 3840)?;
    let solo_policy = SoloPreviewPolicy::default();
    let priority_policy = PriorityArbitrationPolicy::default();

    let segments = reg.arbitrate_window("trk-vocal", window, &solo_policy, &priority_policy)?;
    assert_eq!(segments.len(), 6);

    assert_eq!(segments[0].range, TickRange::new(0, 960)?);
    assert_eq!(segments[0].winning_slice_id.as_deref(), Some("slice-a"));
    assert_eq!(segments[0].resolution, ConflictResolutionKind::UniqueWinner);

    assert_eq!(segments[1].range, TickRange::new(960, 1440)?);
    assert_eq!(segments[1].winning_slice_id.as_deref(), Some("slice-b"));
    assert_eq!(
        segments[1].resolution,
        ConflictResolutionKind::HigherPriorityWins
    );

    assert_eq!(segments[2].range, TickRange::new(1440, 1920)?);
    assert_eq!(segments[2].winning_slice_id.as_deref(), Some("slice-c"));
    assert_eq!(segments[2].competing_slice_ids.len(), 3);

    assert_eq!(segments[3].range, TickRange::new(1920, 2400)?);
    assert_eq!(segments[3].winning_slice_id.as_deref(), Some("slice-c"));
    assert_eq!(segments[3].competing_slice_ids.len(), 2);

    assert_eq!(segments[4].range, TickRange::new(2400, 2880)?);
    assert_eq!(segments[4].winning_slice_id.as_deref(), Some("slice-b"));
    assert_eq!(segments[4].resolution, ConflictResolutionKind::UniqueWinner);

    assert_eq!(segments[5].range, TickRange::new(2880, 3840)?);
    assert_eq!(segments[5].winning_slice_id, None);
    assert_eq!(
        segments[5].resolution,
        ConflictResolutionKind::NoActiveCandidate
    );
    Ok(())
}

#[test]
fn test_solo_preview_exclusive_and_additive_modes() -> Result<(), LaneCollapseSoloError> {
    let mut reg = setup_vocal_registry()?;
    let window = TickRange::new(0, 2880)?;
    let priority_policy = PriorityArbitrationPolicy::default();

    let exclusive = SoloPreviewPolicy {
        mode: SoloPreviewMode::ExclusiveLane,
        max_simultaneous_lanes: 2,
        mute_non_solo_sibling_lanes: true,
        allow_solo_on_muted_lane: true,
        allow_solo_on_archived_lane: false,
        clear_previous_on_exclusive: true,
    };

    let plan = reg.request_solo_preview("trk-vocal", "lane-1", &exclusive)?;
    assert_eq!(plan.active_solo_lane_ids.len(), 1);
    assert!(plan.active_solo_lane_ids.contains("lane-1"));
    assert!(plan.audible_lane_ids.contains("lane-1"));
    assert!(plan.silenced_lane_ids.contains("lane-2"));
    assert!(plan.silenced_lane_ids.contains("lane-3"));

    let segs = reg.arbitrate_window("trk-vocal", window, &exclusive, &priority_policy)?;
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].range, TickRange::new(0, 1920)?);
    assert_eq!(segs[0].winning_slice_id.as_deref(), Some("slice-a"));
    assert!(segs[0].solo_overridden);
    assert_eq!(segs[1].range, TickRange::new(1920, 2880)?);
    assert_eq!(segs[1].winning_slice_id, None);

    let additive = SoloPreviewPolicy {
        mode: SoloPreviewMode::AdditiveLane,
        max_simultaneous_lanes: 2,
        mute_non_solo_sibling_lanes: true,
        allow_solo_on_muted_lane: true,
        allow_solo_on_archived_lane: false,
        clear_previous_on_exclusive: false,
    };

    let plan2 = reg.request_solo_preview("trk-vocal", "lane-2", &additive)?;
    assert_eq!(plan2.active_solo_lane_ids.len(), 2);
    assert!(plan2.active_solo_lane_ids.contains("lane-1"));
    assert!(plan2.active_solo_lane_ids.contains("lane-2"));

    let limit_err = reg.request_solo_preview("trk-vocal", "lane-3", &additive);
    assert!(limit_err.is_err());
    if let Err(e) = limit_err {
        assert!(e.to_string().contains("超出上限"));
    }

    reg.clear_solo_preview("trk-vocal")?;
    let cleared = reg.build_solo_preview_plan("trk-vocal", &additive)?;
    assert!(cleared.active_solo_lane_ids.is_empty());
    assert_eq!(cleared.audible_lane_ids.len(), 3);
    Ok(())
}

#[test]
fn test_collapse_summary_and_auto_collapse_guard() -> Result<(), LaneCollapseSoloError> {
    let mut reg = setup_vocal_registry()?;
    let lane_4 = RecordingLane::new(
        "lane-4",
        "trk-vocal",
        "归档备选",
        LaneSourceKind::CompBackup,
        4,
    )?;
    reg.add_lane(lane_4)?;
    reg.set_lane_archived("trk-vocal", "lane-4", true)?;

    let collapse_policy = CollapsePolicy {
        hide_muted_lanes_in_summary: true,
        hide_archived_lanes_in_summary: true,
        preserve_solo_preview_on_collapse: true,
        max_summary_segments: 64,
        auto_collapse_lane_threshold: 4,
    };
    let solo_policy = SoloPreviewPolicy::default();
    let priority_policy = PriorityArbitrationPolicy::default();

    let state = reg.evaluate_auto_collapse("trk-vocal", &collapse_policy)?;
    assert_eq!(state, LaneCollapseState::AutoCollapsedOnIdle);

    reg.set_lane_muted("trk-vocal", "lane-1", true)?;
    let summary = reg.summarize_collapsed_track(
        "trk-vocal",
        TickRange::new(0, 3840)?,
        &collapse_policy,
        &solo_policy,
        &priority_policy,
    )?;
    assert_eq!(summary.total_lane_count, 4);
    assert_eq!(summary.visible_lane_count, 2);
    assert_eq!(summary.muted_lane_count, 1);
    assert_eq!(summary.archived_lane_count, 1);
    assert_eq!(summary.total_slice_count, 3);
    assert_eq!(summary.active_slice_count, 2);
    assert_eq!(summary.total_covered_ticks, 1920);
    assert_eq!(summary.gap_ticks, 1920);
    assert!(summary.summary_fingerprint != 0);

    let summary_repeat = reg.summarize_collapsed_track(
        "trk-vocal",
        TickRange::new(0, 3840)?,
        &collapse_policy,
        &solo_policy,
        &priority_policy,
    )?;
    assert_eq!(
        summary.summary_fingerprint,
        summary_repeat.summary_fingerprint
    );
    Ok(())
}

#[test]
fn test_deterministic_tie_breaking_modes() -> Result<(), LaneCollapseSoloError> {
    let mut reg = MultiTrackLaneRegistry::new();
    reg.register_track("trk-tie", "平局测试轨")?;
    reg.add_lane(RecordingLane::new(
        "l1",
        "trk-tie",
        "泳道一",
        LaneSourceKind::RecordingTake,
        1,
    )?)?;
    reg.add_lane(RecordingLane::new(
        "l2",
        "trk-tie",
        "泳道二",
        LaneSourceKind::OverdubTake,
        1,
    )?)?;

    let sa = TakeSlice::new(
        "alpha",
        "trk-tie",
        "l1",
        TickRange::new(0, 1000)?,
        5,
        80,
        false,
        false,
        false,
        0.0,
        0,
        SliceSelectionState::Candidate,
    )?;
    let sb = TakeSlice::new(
        "beta",
        "trk-tie",
        "l2",
        TickRange::new(0, 2000)?,
        5,
        80,
        false,
        false,
        false,
        0.0,
        0,
        SliceSelectionState::Candidate,
    )?;
    reg.add_slice(sa)?;
    reg.add_slice(sb)?;

    let solo_policy = SoloPreviewPolicy::default();
    let window = TickRange::new(0, 1000)?;

    let longest_policy = PriorityArbitrationPolicy {
        tie_breaker: PriorityTieBreaker::LongestDurationFirst,
        ..PriorityArbitrationPolicy::default()
    };
    let res_longest = reg.arbitrate_window("trk-tie", window, &solo_policy, &longest_policy)?;
    assert_eq!(res_longest[0].winning_slice_id.as_deref(), Some("beta"));
    assert_eq!(
        res_longest[0].resolution,
        ConflictResolutionKind::TieBrokenDeterministically
    );

    let lexical_policy = PriorityArbitrationPolicy {
        tie_breaker: PriorityTieBreaker::LexicalSliceId,
        ..PriorityArbitrationPolicy::default()
    };
    let res_lexical = reg.arbitrate_window("trk-tie", window, &solo_policy, &lexical_policy)?;
    assert_eq!(res_lexical[0].winning_slice_id.as_deref(), Some("alpha"));
    assert_eq!(
        res_lexical[0].resolution,
        ConflictResolutionKind::TieBrokenDeterministically
    );
    Ok(())
}

#[test]
fn test_locked_track_and_lane_protection() -> Result<(), LaneCollapseSoloError> {
    let mut reg = setup_vocal_registry()?;
    reg.set_lane_locked("trk-vocal", "lane-1", true)?;
    let mute_err = reg.set_lane_muted("trk-vocal", "lane-1", true);
    assert!(mute_err.is_err());
    if let Err(e) = mute_err {
        assert!(e.to_string().contains("泳道已锁定"));
    }

    let rm_err = reg.remove_slice("trk-vocal", "slice-a");
    assert!(rm_err.is_err());

    reg.set_track_locked("trk-vocal", true)?;
    let track_err = reg.set_collapse_state("trk-vocal", LaneCollapseState::Collapsed);
    assert!(track_err.is_err());
    if let Err(e) = track_err {
        assert!(e.to_string().contains("录制轨已锁定"));
    }
    Ok(())
}

#[test]
fn test_summarize_all_tracks_and_fallback_to_unmuted() -> Result<(), LaneCollapseSoloError> {
    let mut reg = setup_vocal_registry()?;
    reg.set_lane_muted("trk-vocal", "lane-2", true)?;
    reg.set_lane_muted("trk-vocal", "lane-3", true)?;

    let solo_policy = SoloPreviewPolicy::default();
    let priority_policy = PriorityArbitrationPolicy::default();
    let collapse_policy = CollapsePolicy::default();

    let all = reg.summarize_all_tracks(
        TickRange::new(0, 1920)?,
        &collapse_policy,
        &solo_policy,
        &priority_policy,
    )?;
    assert_eq!(all.len(), 1);
    let summary = all
        .get("trk-vocal")
        .ok_or_else(|| LaneCollapseSoloError::TrackNotFound {
            track_id: "trk-vocal".to_owned(),
        })?;
    assert_eq!(summary.segments.len(), 2);
    assert_eq!(
        summary.segments[0].resolution,
        ConflictResolutionKind::UniqueWinner
    );
    assert_eq!(
        summary.segments[1].resolution,
        ConflictResolutionKind::FallbackToUnmuted
    );
    Ok(())
}
