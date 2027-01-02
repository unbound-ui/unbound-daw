use super::*;

fn default_clock() -> TransportClock {
    TransportClock {
        sample_rate_hz: 48_000,
        bpm_x100: 12_000,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    }
}

fn default_tracks() -> BTreeMap<String, TrackArmState> {
    let mut tracks = BTreeMap::new();
    tracks.insert(
        "track-vocal".to_string(),
        TrackArmState {
            track_id: "track-vocal".to_string(),
            armed: true,
            input_monitor_enabled: true,
            record_offset_samples: -120,
            existing_take_count: 2,
        },
    );
    tracks.insert(
        "track-guide".to_string(),
        TrackArmState {
            track_id: "track-guide".to_string(),
            armed: false,
            input_monitor_enabled: false,
            record_offset_samples: 0,
            existing_take_count: 1,
        },
    );
    tracks
}

fn default_request() -> PunchRecordingRequest {
    PunchRecordingRequest {
        session_id: "session-001".to_string(),
        timeline_end_sample: 2_000_000,
        clock: default_clock(),
        boundary: PunchBoundarySpec {
            punch_in_sample: 192_000,
            punch_out_sample: 384_000,
            entry_crossfade_samples: 480,
            exit_crossfade_samples: 480,
            preroll: PrerollSpec {
                enabled: true,
                duration_samples: 96_000,
                clamp_to_timeline_start: false,
                monitor_existing_audio: true,
            },
            postroll: PostrollSpec {
                enabled: true,
                duration_samples: 48_000,
                auto_stop_after_postroll: true,
                continue_monitoring: true,
            },
            count_in: CountInSpec {
                mode: CountInMode::BeforePlayback,
                bars: 2,
                subdivision: 1,
                accent_first_beat: true,
                audible_in_playback: true,
            },
        },
        tracks: default_tracks(),
        allow_count_in_with_preroll: false,
    }
}

#[test]
fn valid_plan_and_audit_pass() {
    let req = default_request();
    let result = build_and_audit(&req);
    assert!(result.is_ok());
    let Ok((plan, report)) = result else {
        return;
    };
    assert!(report.is_valid);
    assert_eq!(plan.playback_start_sample, 96_000);
    assert_eq!(plan.playback_end_sample, 432_000);
    assert_eq!(plan.effective_preroll_samples, 96_000);
    assert_eq!(plan.effective_postroll_samples, 48_000);
    assert_eq!(plan.count_in_cues.len(), 8);
    assert_eq!(plan.phases.len(), 4);
    assert_eq!(report.armed_count, 1);
    assert_eq!(report.total_playback_samples, 336_000);
    assert!(plan.count_in_cues[0].accented);
    assert!(!plan.count_in_cues[1].accented);
    let vocal_plan = plan.track_plans.get("track-vocal");
    assert!(vocal_plan.is_some());
    if let Some(vp) = vocal_plan {
        assert_eq!(vp.compensated_start_sample, 191_880);
        assert_eq!(vp.next_take_number, 3);
    }
}

#[test]
fn clamp_preroll_to_timeline_start() {
    let mut req = default_request();
    req.boundary.punch_in_sample = 30_000;
    req.boundary.preroll.duration_samples = 96_000;
    req.boundary.preroll.clamp_to_timeline_start = true;
    let result = build_punch_execution_plan(&req);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.playback_start_sample, 0);
        assert_eq!(plan.effective_preroll_samples, 30_000);
    }
}

#[test]
fn reject_preroll_underflow_without_clamp() {
    let mut req = default_request();
    req.boundary.punch_in_sample = 10_000;
    req.boundary.preroll.duration_samples = 20_000;
    req.boundary.preroll.clamp_to_timeline_start = false;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::PreRollUnderflow {
            punch_in_sample: 10_000,
            preroll_samples: 20_000,
        })
    );
}

#[test]
fn reject_count_in_preroll_conflict() {
    let mut req = default_request();
    req.boundary.count_in.mode = CountInMode::DuringPreroll;
    req.allow_count_in_with_preroll = false;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::CountInAndPrerollConflict {
            count_in_bars: 2,
            preroll_samples: 96_000,
        })
    );
}

#[test]
fn allow_count_in_during_preroll_when_enabled() {
    let mut req = default_request();
    req.boundary.count_in.mode = CountInMode::DuringPreroll;
    req.allow_count_in_with_preroll = true;
    let result = build_and_audit(&req);
    assert!(result.is_ok());
    if let Ok((plan, report)) = result {
        assert!(report.is_valid);
        assert_eq!(plan.phases[0].kind, RecordingPhaseKind::PreRoll);
        assert!(plan.phases[0].metronome_active);
    }
}

#[test]
fn reject_invalid_clock_and_time_signature() {
    let mut req = default_request();
    req.clock.sample_rate_hz = 4_000;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::InvalidSampleRate {
            sample_rate_hz: 4_000,
        })
    );

    let mut req2 = default_request();
    req2.clock.time_signature.denominator = 3;
    assert_eq!(
        build_punch_execution_plan(&req2),
        Err(PunchPrerollError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn reject_crossfade_exceeding_punch_window() {
    let mut req = default_request();
    req.boundary.punch_in_sample = 100_000;
    req.boundary.punch_out_sample = 100_500;
    req.boundary.entry_crossfade_samples = 300;
    req.boundary.exit_crossfade_samples = 300;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::CrossfadeExceedsPunchWindow {
            crossfade_samples: 600,
            punch_samples: 500,
        })
    );
}

#[test]
fn reject_no_armed_tracks_and_duplicate_id() {
    let mut req = default_request();
    for state in req.tracks.values_mut() {
        state.armed = false;
    }
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::NoArmedTracks)
    );

    let mut req2 = default_request();
    req2.tracks.insert(
        "wrong-key".to_string(),
        TrackArmState {
            track_id: "track-vocal".to_string(),
            armed: true,
            input_monitor_enabled: true,
            record_offset_samples: 0,
            existing_take_count: 0,
        },
    );
    assert_eq!(
        build_punch_execution_plan(&req2),
        Err(PunchPrerollError::DuplicateTrackId {
            track_id: "track-vocal".to_string(),
        })
    );
}

#[test]
fn reject_disabled_count_in_with_nonzero_bars() {
    let mut req = default_request();
    req.boundary.count_in.mode = CountInMode::Disabled;
    req.boundary.count_in.bars = 1;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::CountInModeMismatch { bars: 1 })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = PunchPrerollError::NoArmedTracks;
    assert!(err.to_string().contains("轨道"));
    let err2 = PunchPrerollError::EmptyIdentifier {
        field: "session_id",
    };
    assert!(err2.to_string().contains("不能为空"));
}

#[test]
fn reject_timeline_bound_exceeded() {
    let mut req = default_request();
    req.timeline_end_sample = 400_000;
    assert_eq!(
        build_punch_execution_plan(&req),
        Err(PunchPrerollError::TimelineBoundExceeded {
            end_sample: 432_000,
            timeline_end_sample: 400_000,
        })
    );
}

#[test]
fn audit_detects_mismatched_armed_tracks() {
    let req = default_request();
    let result = build_punch_execution_plan(&req);
    assert!(result.is_ok());
    if let Ok(mut plan) = result {
        plan.armed_track_ids.insert("ghost-track".to_string());
        let report_res = audit_punch_execution_plan(&plan, req.timeline_end_sample);
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            assert!(!report.is_valid);
        }
    }
}
