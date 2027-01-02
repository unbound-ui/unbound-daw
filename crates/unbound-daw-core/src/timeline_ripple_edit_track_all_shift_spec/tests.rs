use super::{
    AutomationLane, AutomationLaneId, AutomationPoint, AutomationPointId, Clip, ClipId,
    RippleAutomationFollow, RippleBoundaryPolicy, RippleEditConfig, RippleEditError,
    RippleLockedTrackPolicy, RippleSkipReason, TimelineState, Track, TrackId, apply_delta_checked,
    apply_ripple_edit, apply_ripple_edit_in_place, invert_ripple_config, plan_ripple_edit,
};

fn build_fixture() -> Result<TimelineState, RippleEditError> {
    let mut state = TimelineState::new();

    state.add_track(Track::new(TrackId(1), false))?;
    state.add_track(Track::new(TrackId(2), false))?;
    state.add_track(Track::new(TrackId(3), true))?;

    state.add_clip(Clip::new(ClipId(101), TrackId(1), 0, 100, false))?;
    state.add_clip(Clip::new(ClipId(102), TrackId(1), 200, 100, false))?;
    state.add_clip(Clip::new(ClipId(201), TrackId(2), 150, 100, false))?;
    state.add_clip(Clip::new(ClipId(202), TrackId(2), 300, 100, false))?;
    state.add_clip(Clip::new(ClipId(301), TrackId(3), 200, 100, false))?;

    state.add_lane(AutomationLane::new(AutomationLaneId(10), TrackId(1), true))?;
    state.add_point(
        TrackId(1),
        AutomationLaneId(10),
        AutomationPoint::new(AutomationPointId(1), 50, 200),
    )?;
    state.add_point(
        TrackId(1),
        AutomationLaneId(10),
        AutomationPoint::new(AutomationPointId(2), 200, 800),
    )?;

    state.add_lane(AutomationLane::new(AutomationLaneId(20), TrackId(2), false))?;
    state.add_point(
        TrackId(2),
        AutomationLaneId(20),
        AutomationPoint::new(AutomationPointId(3), 250, 500),
    )?;

    state.add_lane(AutomationLane::new(AutomationLaneId(30), TrackId(3), true))?;
    state.add_point(
        TrackId(3),
        AutomationLaneId(30),
        AutomationPoint::new(AutomationPointId(4), 220, 900),
    )?;

    Ok(state)
}

#[test]
fn single_track_ripple_shifts_only_target_track_and_follows_automation()
-> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let config = RippleEditConfig::single_track(TrackId(1), 200, 50);
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(report.applied_clip_count, 1);
    assert_eq!(report.applied_point_count, 1);
    assert_eq!(report.exempt_track_count, 0);

    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(101)].start_tick, 0);
    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick, 250);
    assert_eq!(next.tracks[&TrackId(2)].clips[&ClipId(202)].start_tick, 300);
    assert_eq!(next.tracks[&TrackId(3)].clips[&ClipId(301)].start_tick, 200);

    assert_eq!(
        next.tracks[&TrackId(1)].lanes[&AutomationLaneId(10)].points[&AutomationPointId(1)].tick,
        50
    );
    assert_eq!(
        next.tracks[&TrackId(1)].lanes[&AutomationLaneId(10)].points[&AutomationPointId(2)].tick,
        250
    );
    Ok(())
}

#[test]
fn all_tracks_ripple_exempts_locked_track_and_respects_lane_follow_flag()
-> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let config = RippleEditConfig::all_tracks(200, 100);
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(report.exempt_track_count, 1);
    assert!(report.plan.exempt_tracks.contains(&TrackId(3)));
    assert_eq!(report.plan.skipped_tracks.len(), 1);
    assert_eq!(
        report.plan.skipped_tracks[0].reason,
        RippleSkipReason::TrackLocked
    );

    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick, 300);
    assert_eq!(next.tracks[&TrackId(2)].clips[&ClipId(201)].start_tick, 150);
    assert_eq!(next.tracks[&TrackId(2)].clips[&ClipId(202)].start_tick, 400);
    assert_eq!(next.tracks[&TrackId(3)].clips[&ClipId(301)].start_tick, 200);

    assert_eq!(
        next.tracks[&TrackId(1)].lanes[&AutomationLaneId(10)].points[&AutomationPointId(2)].tick,
        300
    );
    assert_eq!(
        next.tracks[&TrackId(2)].lanes[&AutomationLaneId(20)].points[&AutomationPointId(3)].tick,
        250
    );
    assert_eq!(
        next.tracks[&TrackId(3)].lanes[&AutomationLaneId(30)].points[&AutomationPointId(4)].tick,
        220
    );
    Ok(())
}

#[test]
fn all_tracks_reject_policy_blocks_on_locked_track() -> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let mut config = RippleEditConfig::all_tracks(200, 40);
    config.locked_policy = RippleLockedTrackPolicy::Reject;

    let result = plan_ripple_edit(&state, &config);
    assert_eq!(result, Err(RippleEditError::LockedTrackBlocked(TrackId(3))));
    Ok(())
}

#[test]
fn include_crossing_boundary_shifts_clip_spanning_anchor() -> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let mut config = RippleEditConfig::single_track(TrackId(2), 200, 60);
    config.boundary_policy = RippleBoundaryPolicy::IncludeCrossing;
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(report.applied_clip_count, 2);
    assert_eq!(next.tracks[&TrackId(2)].clips[&ClipId(201)].start_tick, 210);
    assert_eq!(next.tracks[&TrackId(2)].clips[&ClipId(202)].start_tick, 360);
    Ok(())
}

#[test]
fn freeze_automation_keeps_points_stationary() -> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let mut config = RippleEditConfig::single_track(TrackId(1), 200, 80);
    config.automation_follow = RippleAutomationFollow::Freeze;
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(report.applied_clip_count, 1);
    assert_eq!(report.applied_point_count, 0);
    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick, 280);
    assert_eq!(
        next.tracks[&TrackId(1)].lanes[&AutomationLaneId(10)].points[&AutomationPointId(2)].tick,
        200
    );
    Ok(())
}

#[test]
fn negative_ripple_rejects_overlap_and_preserves_state_in_place() -> Result<(), RippleEditError> {
    let mut state = build_fixture()?;
    let original = state.clone();
    let config = RippleEditConfig::single_track(TrackId(1), 200, -120);

    let result = apply_ripple_edit_in_place(&mut state, &config);
    assert_eq!(
        result,
        Err(RippleEditError::ClipOverlap {
            track_id: TrackId(1),
            left_clip_id: ClipId(101),
            right_clip_id: ClipId(102),
            overlap_start: 80,
            overlap_end: 100,
        })
    );
    assert_eq!(state, original);
    Ok(())
}

#[test]
fn negative_ripple_rejects_automation_collision() -> Result<(), RippleEditError> {
    let mut state = build_fixture()?;
    state.add_point(
        TrackId(1),
        AutomationLaneId(10),
        AutomationPoint::new(AutomationPointId(9), 120, 400),
    )?;
    let mut config = RippleEditConfig::single_track(TrackId(1), 200, -80);
    config.allow_overlap = true;

    let result = plan_ripple_edit(&state, &config);
    assert_eq!(
        result,
        Err(RippleEditError::AutomationPointCollision {
            track_id: TrackId(1),
            lane_id: AutomationLaneId(10),
            tick: 120,
        })
    );
    Ok(())
}

#[test]
fn locked_clip_is_exempt_during_ripple() -> Result<(), RippleEditError> {
    let mut state = TimelineState::new();
    state.add_track(Track::new(TrackId(1), false))?;
    state.add_clip(Clip::new(ClipId(1), TrackId(1), 100, 50, true))?;
    state.add_clip(Clip::new(ClipId(2), TrackId(1), 200, 50, false))?;

    let config = RippleEditConfig::single_track(TrackId(1), 100, 40);
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(report.applied_clip_count, 1);
    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(1)].start_tick, 100);
    assert_eq!(next.tracks[&TrackId(1)].clips[&ClipId(2)].start_tick, 240);
    Ok(())
}

#[test]
fn zero_delta_is_noop_and_records_skip() -> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let config = RippleEditConfig::all_tracks(100, 0);
    let (next, report) = apply_ripple_edit(&state, &config)?;

    assert_eq!(next, state);
    assert_eq!(report.applied_clip_count, 0);
    assert_eq!(report.applied_point_count, 0);
    assert_eq!(report.plan.skipped_tracks.len(), 3);
    assert!(
        report
            .plan
            .skipped_tracks
            .iter()
            .all(|entry| entry.reason == RippleSkipReason::ZeroDelta)
    );
    Ok(())
}

#[test]
fn forward_and_inverse_roundtrip_restores_timeline() -> Result<(), RippleEditError> {
    let state = build_fixture()?;
    let config = RippleEditConfig::all_tracks(200, 75);
    let inverse = invert_ripple_config(&config)?;

    let (shifted, _) = apply_ripple_edit(&state, &config)?;
    let (restored, _) = apply_ripple_edit(&shifted, &inverse)?;

    assert_eq!(restored, state);
    Ok(())
}

#[test]
fn overflow_and_underflow_and_error_messages_are_chinese() {
    let over = apply_delta_checked(u64::MAX - 5, 10, 0);
    assert!(matches!(over, Err(RippleEditError::TickOverflow { .. })));

    let under = apply_delta_checked(10, -25, 0);
    assert!(matches!(under, Err(RippleEditError::TickUnderflow { .. })));

    let neg = RippleEditConfig::single_track(TrackId(1), 0, i64::MIN);
    let inv_err = invert_ripple_config(&neg);
    assert_eq!(
        inv_err,
        Err(RippleEditError::DeltaNegationOverflow {
            delta_ticks: i64::MIN
        })
    );

    if let Err(err) = over {
        assert!(err.to_string().contains("时间刻度溢出"));
    }
    if let Err(err) = under {
        assert!(err.to_string().contains("时间刻度下溢"));
    }
}
