use super::*;

#[test]
fn all_eight_frame_rates_exact_sample_boundaries_48k() {
    for rate in VideoFrameRate::all() {
        let table = build_frame_boundary_table(0, 120, rate, 48_000).ok();
        assert!(table.is_some());
        let table = match table {
            Some(v) => v,
            None => return,
        };
        assert_eq!(table.len(), 120);
        let mut prev_end = 0u64;
        for (idx, span) in &table {
            assert_eq!(*idx, span.frame_index);
            assert_eq!(span.start_sample, prev_end);
            assert_eq!(span.end_sample - span.start_sample, span.sample_count);
            assert!(span.sample_count > 0);
            prev_end = span.end_sample;
        }
    }
}

#[test]
fn exact_samples_per_frame_integer_rates_48k() {
    let cases = [
        (VideoFrameRate::Fps24, 2_000u64),
        (VideoFrameRate::Fps25, 1_920u64),
        (VideoFrameRate::Fps30, 1_600u64),
        (VideoFrameRate::Fps50, 960u64),
        (VideoFrameRate::Fps60, 800u64),
    ];
    for (rate, target) in cases {
        let span = frame_boundary_span(0, rate, 48_000);
        assert!(span.is_ok());
        if let Ok(s) = span {
            assert_eq!(s.start_sample, 0);
            assert_eq!(s.end_sample, target);
            assert_eq!(s.sample_count, target);
            assert_eq!(s.remainder_numerator, 0);
        }
    }
}

#[test]
fn pull_down_rates_match_ntsc_1001_denominator() {
    let span_23976 = frame_to_sample_nearest(24_000, VideoFrameRate::Fps23_976, 48_000);
    assert_eq!(span_23976, Ok(48_048_000));
    let span_2997 = frame_to_sample_nearest(30_000, VideoFrameRate::Fps29_97, 48_000);
    assert_eq!(span_2997, Ok(48_048_000));
    let span_5994 = frame_to_sample_nearest(60_000, VideoFrameRate::Fps59_94, 48_000);
    assert_eq!(span_5994, Ok(48_048_000));
}

#[test]
fn roundtrip_frame_and_sample_mapping() {
    for rate in VideoFrameRate::all() {
        for frame in [0u64, 1, 24, 100, 1_000, 86_400] {
            let sample_ceil = frame_to_sample_ceil(frame, rate, 48_000);
            assert!(sample_ceil.is_ok());
            if let Ok(s) = sample_ceil {
                let back = sample_to_frame_floor(s, rate, 48_000);
                assert_eq!(back, Ok(frame));
            }
            if !rate.is_pull_down() {
                let sample_floor = frame_to_sample_floor(frame, rate, 48_000);
                assert_eq!(sample_floor, sample_ceil);
            }
        }
    }
}

#[test]
fn drop_frame_timecode_validation_and_roundtrip() {
    let bad = TimecodePosition::new(
        0,
        1,
        0,
        0,
        0,
        true,
        VideoFrameRate::Fps29_97,
        SubframeResolution::Subframes80,
    );
    assert!(matches!(
        bad,
        Err(VideoSyncError::InvalidDropFrameLabel { .. })
    ));

    let bad_5994 = TimecodePosition::new(
        0,
        1,
        0,
        3,
        0,
        true,
        VideoFrameRate::Fps59_94,
        SubframeResolution::Subframes100,
    );
    assert!(matches!(
        bad_5994,
        Err(VideoSyncError::InvalidDropFrameLabel { .. })
    ));

    let tenth_min = TimecodePosition::new(
        0,
        10,
        0,
        0,
        0,
        true,
        VideoFrameRate::Fps29_97,
        SubframeResolution::Subframes80,
    );
    assert!(tenth_min.is_ok());

    let unsupported = TimecodePosition::new(
        0,
        0,
        0,
        0,
        0,
        true,
        VideoFrameRate::Fps24,
        SubframeResolution::Subframes80,
    );
    assert!(matches!(
        unsupported,
        Err(VideoSyncError::UnsupportedDropFrame { .. })
    ));

    for frame in [0u64, 1_799, 1_800, 1_801, 17_981, 17_982, 107_892] {
        let tc = TimecodePosition::from_total_frames(frame, VideoFrameRate::Fps29_97, true);
        assert!(tc.is_ok());
        if let Ok(t) = tc {
            let back = t.to_total_frames(VideoFrameRate::Fps29_97);
            assert_eq!(back, Ok(frame));
        }
    }
}

#[test]
fn subframe_80_and_100_fine_tuning_and_roundtrip() {
    let tc80 = TimecodePosition::new(
        1,
        0,
        0,
        0,
        40,
        false,
        VideoFrameRate::Fps24,
        SubframeResolution::Subframes80,
    );
    assert!(tc80.is_ok());
    if let Ok(t) = tc80 {
        let total_sub =
            t.to_total_subframes(VideoFrameRate::Fps24, SubframeResolution::Subframes80);
        assert!(total_sub.is_ok());
        if let Ok(sub) = total_sub {
            let s = subframe_to_sample_nearest(
                sub,
                VideoFrameRate::Fps24,
                SubframeResolution::Subframes80,
                48_000,
            );
            assert_eq!(s, Ok(172_801_000));
            let back = sample_to_subframe_position(
                172_801_000,
                VideoFrameRate::Fps24,
                SubframeResolution::Subframes80,
                48_000,
                false,
            );
            assert_eq!(back, Ok(t));
        }
    }

    let delta_100 = subframe_delta_to_samples(
        25,
        VideoFrameRate::Fps24,
        SubframeResolution::Subframes100,
        48_000,
    );
    assert_eq!(delta_100, Ok(500));

    let delta_neg = subframe_delta_to_samples(
        -20,
        VideoFrameRate::Fps24,
        SubframeResolution::Subframes80,
        48_000,
    );
    assert_eq!(delta_neg, Ok(-500));
}

#[test]
fn two_pop_and_ffoa_sync_anchor_validation_with_latency_compensation() {
    let spec = SyncAnchorSpec {
        two_pop: TimecodePosition::two_pop(false),
        ffoa: TimecodePosition::ffoa(false),
        target_lead_seconds: 2,
        frame_rate: VideoFrameRate::Fps24,
        subframe_resolution: SubframeResolution::Subframes80,
        sample_rate_hz: 48_000,
        subframe_trim: 8,
        hardware_video_latency_ms: 40,
        max_drift_samples: 0,
    };
    let report = validate_sync_anchor(&spec);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.two_pop_frame, 86_352);
        assert_eq!(r.ffoa_frame, 86_400);
        assert_eq!(r.measured_lead_frames, 48);
        assert_eq!(r.target_lead_frames, 48);
        assert_eq!(r.lead_delta_frames, 0);
        assert_eq!(r.two_pop_sample, 172_704_000);
        assert_eq!(r.ffoa_sample, 172_800_000);
        assert_eq!(r.subframe_trim_samples, 200);
        assert_eq!(r.latency_compensation_samples, 1_920);
        assert_eq!(r.pull_offset_samples, 2_120);
        assert_eq!(r.effective_ffoa_sample, 172_802_120);
        assert_eq!(r.drift_samples, 0);
        assert_eq!(r.drift_microseconds, 0);
        assert_eq!(r.status, SyncDriftStatus::Aligned);
    }
}

#[test]
fn two_pop_drift_exceeded_detected() {
    let shifted_ffoa = TimecodePosition {
        hours: 1,
        minutes: 0,
        seconds: 0,
        frames: 1,
        subframes: 0,
        drop_frame: false,
    };
    let spec = SyncAnchorSpec {
        two_pop: TimecodePosition::two_pop(false),
        ffoa: shifted_ffoa,
        target_lead_seconds: 2,
        frame_rate: VideoFrameRate::Fps25,
        subframe_resolution: SubframeResolution::Subframes100,
        sample_rate_hz: 48_000,
        subframe_trim: 0,
        hardware_video_latency_ms: 0,
        max_drift_samples: 480,
    };
    let report = validate_sync_anchor(&spec);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.measured_lead_frames, 51);
        assert_eq!(r.lead_delta_frames, 1);
        assert_eq!(r.drift_samples, 1_920);
        assert_eq!(r.drift_microseconds, 40_000);
        assert_eq!(r.status, SyncDriftStatus::ExceededDrift);
    }
}

#[test]
fn anchor_order_invalid_returns_chinese_error() {
    let spec = SyncAnchorSpec {
        two_pop: TimecodePosition::ffoa(false),
        ffoa: TimecodePosition::two_pop(false),
        target_lead_seconds: 2,
        frame_rate: VideoFrameRate::Fps24,
        subframe_resolution: SubframeResolution::Subframes80,
        sample_rate_hz: 48_000,
        subframe_trim: 0,
        hardware_video_latency_ms: 0,
        max_drift_samples: 10,
    };
    let err = validate_sync_anchor(&spec);
    assert!(matches!(
        err,
        Err(VideoSyncError::AnchorOrderInvalid { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("同步锚点顺序无效"));
    }
}

#[test]
fn drift_checkpoint_audit_tracks_exceeding_frames() {
    let mut map = BTreeMap::new();
    map.insert(0, 0i64);
    map.insert(24, 48_010i64);
    map.insert(48, 96_050i64);
    let summary = evaluate_drift_checkpoints(&map, VideoFrameRate::Fps24, 48_000, 24);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_checkpoints, 3);
        assert_eq!(s.max_abs_drift_samples, 50);
        assert_eq!(s.max_abs_drift_microseconds, 1_042);
        assert_eq!(s.exceeding_frames.len(), 1);
        assert!(s.exceeding_frames.contains(&48));
        assert_eq!(s.status, SyncDriftStatus::ExceededDrift);
    }
}

#[test]
fn error_messages_and_smpte_format_checks() {
    let e = VideoSyncError::InvalidSampleRate { sample_rate_hz: 0 };
    assert!(e.to_string().contains("音频采样率无效"));
    assert_eq!(
        TimecodePosition::two_pop(false).format_smpte(),
        "00:59:58:00.00"
    );
    assert_eq!(
        TimecodePosition::ffoa(true).format_smpte(),
        "01:00:00;00.00"
    );
}
