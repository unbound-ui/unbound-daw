use super::*;

fn sample_spec(track_id: &str, frame_rate: VideoFrameRate) -> VideoTrackGridSpec {
    VideoTrackGridSpec {
        track_id: track_id.to_string(),
        frame_rate,
        sample_rate_hz: 48_000,
        subframe_scale: SubframeScale::HundredPerFrame,
        start_offset: StartTimecodeOffset::new(Timecode::hour_one(), 0, 0),
        snap_policy: SnapGridPolicy::default_frame_snap(),
        locked: false,
        audio_follow_grid: true,
    }
}

#[test]
fn non_drop_timecode_roundtrip() {
    let rate = VideoFrameRate::Fps25;
    let scale = SubframeScale::HundredPerFrame;
    let tc = Timecode::new(1, 23, 45, 19, 73);
    let total = match tc.to_total_subframes(rate, scale) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let back = match Timecode::from_total_subframes(total, rate, scale) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(back, tc);
    assert_eq!(back.format_smpte(rate), "01:23:45:19.073");
}

#[test]
fn drop_frame_2997_skips_invalid_and_roundtrips() {
    let rate = VideoFrameRate::Fps2997Drop;
    let scale = SubframeScale::EightyPerFrame;
    let invalid = Timecode::new(0, 1, 0, 0, 0);
    let err = invalid.validate(rate, scale);
    assert!(matches!(err, Err(FrameGridError::DropFrameSkipped { .. })));

    let valid_tenth = Timecode::new(0, 10, 0, 0, 12);
    assert!(valid_tenth.validate(rate, scale).is_ok());

    let tc_before = Timecode::new(0, 0, 59, 29, 0);
    let tc_after = Timecode::new(0, 1, 0, 2, 0);
    let f_before = tc_before.to_total_frames(rate, scale);
    let f_after = tc_after.to_total_frames(rate, scale);
    assert!(f_before.is_ok());
    assert!(f_after.is_ok());
    if let (Ok(a), Ok(b)) = (f_before, f_after) {
        assert_eq!(b, a + 1);
        let back = Timecode::from_total_frames(b, rate, 0, scale);
        assert_eq!(back, Ok(tc_after));
    }
    assert_eq!(tc_after.format_smpte(rate), "00:01:00;02.000");
}

#[test]
fn drop_frame_5994_skips_four_frames() {
    let rate = VideoFrameRate::Fps5994Drop;
    let scale = SubframeScale::QuarterFrame;
    let invalid = Timecode::new(0, 2, 0, 3, 0);
    assert!(matches!(
        invalid.validate(rate, scale),
        Err(FrameGridError::DropFrameSkipped { .. })
    ));
    let valid = Timecode::new(0, 2, 0, 4, 2);
    assert!(valid.validate(rate, scale).is_ok());
}

#[test]
fn snap_modes_and_magnet_threshold() {
    let mut spec = sample_spec("vid_main", VideoFrameRate::Fps24);
    spec.start_offset = StartTimecodeOffset::zero();
    spec.snap_policy = SnapGridPolicy {
        mode: SnapMode::FrameBoundary,
        rounding: RoundingDirection::Nearest,
        magnet_threshold_subframes: 30,
        max_offset_frames: 10_000,
        max_subframe_nudge: 200,
    };

    let close_res = spec.snap_subframe_position(120);
    assert!(close_res.is_ok());
    if let Ok(r) = close_res {
        assert_eq!(r.snapped_subframes, 100);
        assert_eq!(r.delta_subframes, -20);
        assert!(r.did_snap);
    }

    let far_res = spec.snap_subframe_position(145);
    assert!(far_res.is_ok());
    if let Ok(r) = far_res {
        assert_eq!(r.snapped_subframes, 145);
        assert_eq!(r.delta_subframes, 0);
        assert!(!r.did_snap);
    }

    spec.snap_policy.magnet_threshold_subframes = 0;
    spec.snap_policy.rounding = RoundingDirection::Ceil;
    spec.snap_policy.mode = SnapMode::HalfFrame;
    let half_res = spec.snap_subframe_position(101);
    assert!(half_res.is_ok());
    if let Ok(r) = half_res {
        assert_eq!(r.snapped_subframes, 150);
    }
}

#[test]
fn sample_and_subframe_conversion_consistency() {
    let spec = sample_spec("vid_audio", VideoFrameRate::Fps24);
    let one_sec_subframes = 24_u64 * 100;
    let samples = spec.subframes_to_samples(one_sec_subframes);
    assert_eq!(samples, Ok(48_000));
    let roundtrip = spec.samples_to_subframes(48_000);
    assert_eq!(roundtrip, Ok(one_sec_subframes));
}

#[test]
fn start_offset_and_subframe_nudge_validation() {
    let mut spec = sample_spec("vid_offset", VideoFrameRate::Fps30);
    spec.start_offset = StartTimecodeOffset::new(Timecode::new(0, 0, 10, 0, 0), -5, 12);
    let resolved = spec.start_offset.resolve_start_subframes(
        spec.frame_rate,
        spec.subframe_scale,
        spec.snap_policy,
    );
    assert_eq!(resolved, Ok(29_512));

    let nudged = spec.apply_subframe_nudge(29_512, -12);
    assert_eq!(nudged, Ok(29_500));

    let underflow = spec.apply_subframe_nudge(10, -20);
    assert!(matches!(
        underflow,
        Err(FrameGridError::StartOffsetOutOfRange { .. })
    ));

    spec.locked = true;
    let locked_err = spec.apply_subframe_nudge(29_512, 5);
    assert!(matches!(
        locked_err,
        Err(FrameGridError::TrackLocked { .. })
    ));
}

#[test]
fn registry_duplicate_and_sync_audit() {
    let mut reg = VideoTrackGridRegistry::new();
    let spec_a = sample_spec("vid_a", VideoFrameRate::Fps24);
    let mut spec_b = sample_spec("vid_b", VideoFrameRate::Fps24);
    spec_b.locked = true;

    assert!(reg.register(spec_a.clone()).is_ok());
    assert!(matches!(
        reg.register(spec_a),
        Err(FrameGridError::DuplicateTrackId { .. })
    ));
    assert!(reg.register(spec_b).is_ok());
    assert_eq!(reg.len(), 2);

    let uniform = reg.audit_sync_consistency();
    assert!(uniform.is_uniform_clock);
    assert_eq!(uniform.locked_tracks.len(), 1);

    let mut spec_c = sample_spec("vid_c", VideoFrameRate::Fps25);
    spec_c.audio_follow_grid = false;
    assert!(reg.register(spec_c).is_ok());

    let mixed = reg.audit_sync_consistency();
    assert!(!mixed.is_uniform_clock);
    assert_eq!(mixed.frame_rates.len(), 2);

    let snapped = reg.snap_all_audio_follow(120);
    assert!(snapped.is_ok());
    if let Ok(map) = snapped {
        assert_eq!(map.len(), 2);
        assert!(map.contains_key("vid_a"));
        assert!(map.contains_key("vid_b"));
        assert!(!map.contains_key("vid_c"));
    }

    assert!(reg.remove("vid_b").is_ok());
    assert_eq!(reg.len(), 2);
    assert!(matches!(
        reg.remove("missing"),
        Err(FrameGridError::TrackNotFound { .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        FrameGridError::EmptyTrackId,
        FrameGridError::UnsupportedSampleRate {
            sample_rate_hz: 22_050,
        },
        FrameGridError::InvalidSnapStep {
            step_subframes: 0,
            subframes_per_frame: 100,
        },
        FrameGridError::InvalidOffsetLimit {
            max_offset_frames: -1,
        },
        FrameGridError::InvalidNudgeLimit {
            max_subframe_nudge: 0,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
