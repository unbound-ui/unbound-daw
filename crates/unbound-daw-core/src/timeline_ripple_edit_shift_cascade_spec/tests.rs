use super::*;

fn sample_timeline() -> Result<RippleTimeline, RippleShiftError> {
    let mut timeline = RippleTimeline::new();

    let mut t1 = TrackState::new(TrackId(1));
    t1.group_id = Some(EditGroupId(10));
    timeline.insert_track(t1);

    let mut t2 = TrackState::new(TrackId(2));
    t2.group_id = Some(EditGroupId(10));
    timeline.insert_track(t2);

    let mut t3 = TrackState::new(TrackId(3));
    t3.locked = true;
    timeline.insert_track(t3);

    let mut t4 = TrackState::new(TrackId(4));
    t4.frozen = true;
    timeline.insert_track(t4);

    timeline.insert_track(TrackState::new(TrackId(5)));

    timeline.insert_clip(TimelineClip {
        id: ClipId(101),
        track_id: TrackId(1),
        start_tick: 100,
        duration_ticks: 200,
        pinned: false,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(102),
        track_id: TrackId(1),
        start_tick: 480,
        duration_ticks: 240,
        pinned: false,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(103),
        track_id: TrackId(1),
        start_tick: 960,
        duration_ticks: 240,
        pinned: true,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(201),
        track_id: TrackId(2),
        start_tick: 500,
        duration_ticks: 100,
        pinned: false,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(301),
        track_id: TrackId(3),
        start_tick: 500,
        duration_ticks: 100,
        pinned: false,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(401),
        track_id: TrackId(4),
        start_tick: 500,
        duration_ticks: 100,
        pinned: false,
    })?;
    timeline.insert_clip(TimelineClip {
        id: ClipId(501),
        track_id: TrackId(5),
        start_tick: 600,
        duration_ticks: 120,
        pinned: false,
    })?;

    timeline.insert_automation(AutomationPoint {
        id: AutomationPointId(1),
        track_id: TrackId(1),
        tick: 480,
        value_milli: 500,
    })?;
    timeline.insert_automation(AutomationPoint {
        id: AutomationPointId(2),
        track_id: TrackId(2),
        tick: 600,
        value_milli: 750,
    })?;

    Ok(timeline)
}

#[test]
fn single_track_ripple_shifts_only_anchor_track() -> Result<(), RippleShiftError> {
    let mut timeline = sample_timeline()?;
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 480,
        delta_ticks: 120,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: true,
        respect_pinned_clips: false,
    };

    let plan = timeline.apply_ripple(&request)?;
    assert_eq!(plan.affected_tracks, BTreeSet::from([TrackId(1)]));
    assert_eq!(plan.clip_shifts.len(), 2);
    assert_eq!(plan.automation_shifts.len(), 1);
    assert_eq!(plan.total_shifted_entities(), 3);

    let t1 = &timeline.tracks[&TrackId(1)];
    assert_eq!(t1.clips[&ClipId(101)].start_tick, 100);
    assert_eq!(t1.clips[&ClipId(102)].start_tick, 600);
    assert_eq!(t1.clips[&ClipId(103)].start_tick, 1080);
    assert_eq!(t1.automation_points[&AutomationPointId(1)].tick, 600);

    let t2 = &timeline.tracks[&TrackId(2)];
    assert_eq!(t2.clips[&ClipId(201)].start_tick, 500);
    Ok(())
}

#[test]
fn all_tracks_ripple_protects_locked_and_frozen_tracks() -> Result<(), RippleShiftError> {
    let mut timeline = sample_timeline()?;
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 480,
        delta_ticks: 240,
        scope: RippleScope::AllTracks,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: true,
        respect_pinned_clips: true,
    };

    let plan = timeline.apply_ripple(&request)?;
    assert_eq!(
        plan.affected_tracks,
        BTreeSet::from([TrackId(1), TrackId(2), TrackId(5)])
    );
    assert_eq!(plan.skipped_locked_tracks, BTreeSet::from([TrackId(3)]));
    assert_eq!(plan.skipped_frozen_tracks, BTreeSet::from([TrackId(4)]));
    assert_eq!(plan.skipped_pinned_clips, BTreeSet::from([ClipId(103)]));

    assert_eq!(
        timeline.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick,
        720
    );
    assert_eq!(
        timeline.tracks[&TrackId(1)].clips[&ClipId(103)].start_tick,
        960
    );
    assert_eq!(
        timeline.tracks[&TrackId(2)].clips[&ClipId(201)].start_tick,
        740
    );
    assert_eq!(
        timeline.tracks[&TrackId(3)].clips[&ClipId(301)].start_tick,
        500
    );
    assert_eq!(
        timeline.tracks[&TrackId(4)].clips[&ClipId(401)].start_tick,
        500
    );
    assert_eq!(
        timeline.tracks[&TrackId(5)].clips[&ClipId(501)].start_tick,
        840
    );
    Ok(())
}

#[test]
fn locked_group_scope_limits_cascade_to_group_members() -> Result<(), RippleShiftError> {
    let mut timeline = sample_timeline()?;
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 480,
        delta_ticks: 100,
        scope: RippleScope::LockedGroup(EditGroupId(10)),
        eligibility: ClipEligibility::StrictlyAfterAnchor,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: false,
        respect_pinned_clips: true,
    };

    let plan = timeline.apply_ripple(&request)?;
    assert_eq!(
        plan.affected_tracks,
        BTreeSet::from([TrackId(1), TrackId(2)])
    );
    assert_eq!(
        timeline.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick,
        480
    );
    assert_eq!(
        timeline.tracks[&TrackId(2)].clips[&ClipId(201)].start_tick,
        600
    );
    assert_eq!(
        timeline.tracks[&TrackId(5)].clips[&ClipId(501)].start_tick,
        600
    );
    assert!(plan.automation_shifts.is_empty());
    Ok(())
}

#[test]
fn reject_underflow_blocks_mutation_atomically() -> Result<(), RippleShiftError> {
    let mut timeline = sample_timeline()?;
    let before = timeline.clone();
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 480,
        delta_ticks: -600,
        scope: RippleScope::AllTracks,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: true,
        respect_pinned_clips: false,
    };

    let result = timeline.apply_ripple(&request);
    assert_eq!(
        result,
        Err(RippleShiftError::NegativeShiftUnderflow {
            track_id: TrackId(1),
            clip_id: ClipId(102),
            original_start: 480,
            delta: -600,
        })
    );
    assert_eq!(timeline, before);
    Ok(())
}

#[test]
fn clamp_to_zero_truncates_negative_origins_cleanly() -> Result<(), RippleShiftError> {
    let mut timeline = sample_timeline()?;
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 480,
        delta_ticks: -600,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::ClampToZero,
        include_automation: true,
        respect_pinned_clips: false,
    };

    let plan = timeline.apply_ripple(&request)?;
    assert_eq!(plan.clamped_count, 2);
    assert_eq!(
        timeline.tracks[&TrackId(1)].clips[&ClipId(102)].start_tick,
        0
    );
    assert_eq!(
        timeline.tracks[&TrackId(1)].clips[&ClipId(103)].start_tick,
        360
    );
    assert_eq!(
        timeline.tracks[&TrackId(1)].automation_points[&AutomationPointId(1)].tick,
        0
    );

    let clamped_clip = plan.clip_shifts.iter().find(|s| s.clip_id == ClipId(102));
    assert!(clamped_clip.is_some());
    if let Some(outcome) = clamped_clip {
        assert!(outcome.clamped_to_zero);
        assert_eq!(outcome.applied_delta, -480);
    }
    Ok(())
}

#[test]
fn anchor_track_guards_return_simplified_chinese_errors() -> Result<(), RippleShiftError> {
    let timeline = sample_timeline()?;
    let locked_req = RippleRequest {
        anchor_track_id: TrackId(3),
        anchor_tick: 0,
        delta_ticks: 10,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: false,
        respect_pinned_clips: false,
    };
    let locked_err = timeline.preview_ripple(&locked_req);
    assert_eq!(
        locked_err,
        Err(RippleShiftError::AnchorTrackLocked(TrackId(3)))
    );
    if let Err(err) = locked_err {
        assert!(err.to_string().contains("已锁定"));
    }

    let frozen_req = RippleRequest {
        anchor_track_id: TrackId(4),
        anchor_tick: 0,
        delta_ticks: 10,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: false,
        respect_pinned_clips: false,
    };
    let frozen_err = timeline.preview_ripple(&frozen_req);
    assert_eq!(
        frozen_err,
        Err(RippleShiftError::AnchorTrackFrozen(TrackId(4)))
    );
    if let Err(err) = frozen_err {
        assert!(err.to_string().contains("已冻结"));
    }
    Ok(())
}

#[test]
fn overflow_protection_rejects_u64_max_shift() -> Result<(), RippleShiftError> {
    let mut timeline = RippleTimeline::new();
    timeline.insert_track(TrackState::new(TrackId(1)));
    timeline.insert_clip(TimelineClip {
        id: ClipId(999),
        track_id: TrackId(1),
        start_tick: u64::MAX - 10,
        duration_ticks: 5,
        pinned: false,
    })?;

    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 0,
        delta_ticks: 100,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: false,
        respect_pinned_clips: false,
    };
    assert_eq!(
        timeline.preview_ripple(&request),
        Err(RippleShiftError::TickOverflow {
            track_id: TrackId(1),
            original_tick: u64::MAX - 10,
            delta: 100,
        })
    );
    Ok(())
}

#[test]
fn empty_timeline_and_zero_duration_validation() {
    let empty = RippleTimeline::new();
    let request = RippleRequest {
        anchor_track_id: TrackId(1),
        anchor_tick: 0,
        delta_ticks: 10,
        scope: RippleScope::SingleTrack,
        eligibility: ClipEligibility::AnchorAndAfter,
        negative_policy: NegativeOriginPolicy::RejectUnderflow,
        include_automation: false,
        respect_pinned_clips: false,
    };
    assert_eq!(
        empty.preview_ripple(&request),
        Err(RippleShiftError::EmptyTimeline)
    );

    let mut timeline = RippleTimeline::new();
    timeline.insert_track(TrackState::new(TrackId(1)));
    let bad = timeline.insert_clip(TimelineClip {
        id: ClipId(7),
        track_id: TrackId(1),
        start_tick: 0,
        duration_ticks: 0,
        pinned: false,
    });
    assert_eq!(
        bad,
        Err(RippleShiftError::InvalidClipDuration {
            clip_id: ClipId(7),
            duration: 0,
        })
    );
}
