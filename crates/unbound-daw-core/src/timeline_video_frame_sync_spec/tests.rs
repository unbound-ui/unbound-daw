use super::*;

#[test]
fn frame_rate_catalog_covers_all_six_rates() {
    let all = VideoFrameRate::all();
    assert_eq!(all.len(), 6);
    for rate in all {
        assert!(rate.fps_f64() > 0.0);
        assert!(rate.frame_duration_ms() > 0.0);
        assert!(!rate.label_zh().is_empty());
        assert!(rate.max_frames_per_day() > 0);
    }
    assert!(VideoFrameRate::Fps29_97DropFrame.is_drop_frame());
    assert!(!VideoFrameRate::Fps30.is_drop_frame());
}

#[test]
fn drop_frame_boundaries_round_trip() {
    let rate = VideoFrameRate::Fps29_97DropFrame;
    let cases = [
        (0, "00:00:00;00"),
        (1_799, "00:00:59;29"),
        (1_800, "00:01:00;02"),
        (17_981, "00:09:59;29"),
        (17_982, "00:10:00;00"),
        (17_983, "00:10:00;01"),
        (17_984, "00:10:00;02"),
        (107_892, "01:00:00;00"),
    ];
    for (idx, text) in cases {
        let tc = SmpteTimecode::from_frame_index(idx, rate);
        assert_eq!(
            tc.as_ref().map(SmpteTimecode::format_smpte),
            Ok(text.to_string())
        );
        let parsed = SmpteTimecode::parse_smpte(text, rate);
        assert_eq!(parsed.and_then(|v| v.to_frame_index()), Ok(idx));
    }
}

#[test]
fn drop_frame_rejects_skipped_frames_and_wrong_separator() {
    let rate = VideoFrameRate::Fps29_97DropFrame;
    let dropped_0 = SmpteTimecode::new(0, 1, 0, 0, rate);
    let dropped_1 = SmpteTimecode::new(0, 1, 0, 1, rate);
    assert!(matches!(
        dropped_0,
        Err(VideoSyncError::DroppedFrameTimecode { .. })
    ));
    assert!(matches!(
        dropped_1,
        Err(VideoSyncError::DroppedFrameTimecode { .. })
    ));
    let msg = dropped_0.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("29.97 丢帧"));

    let bad_sep = SmpteTimecode::parse_smpte("00:01:00:02", rate);
    assert!(matches!(
        bad_sep,
        Err(VideoSyncError::TimecodeSeparatorMismatch {
            expected: ';',
            actual: ':'
        })
    ));
}

#[test]
fn non_drop_timecode_round_trips_for_all_non_drop_rates() {
    let rates = [
        VideoFrameRate::Fps23_976,
        VideoFrameRate::Fps24,
        VideoFrameRate::Fps25,
        VideoFrameRate::Fps30,
        VideoFrameRate::Fps60,
    ];
    for rate in rates {
        for idx in [0u64, 1, 23, 24, 59, 3_600, 86_399] {
            let round = SmpteTimecode::from_frame_index(idx, rate)
                .map(|t| t.format_smpte())
                .and_then(|s| SmpteTimecode::parse_smpte(&s, rate))
                .and_then(|t| t.to_frame_index());
            assert_eq!(round, Ok(idx));
        }
    }
}

#[test]
fn sample_and_frame_conversion_accuracy() {
    assert_eq!(
        frame_to_sample(24, VideoFrameRate::Fps24, 48_000),
        Ok(48_000)
    );
    assert_eq!(
        sample_to_frame(48_000, VideoFrameRate::Fps24, 48_000),
        Ok(24)
    );
    assert_eq!(
        frame_to_sample(25, VideoFrameRate::Fps25, 48_000),
        Ok(48_000)
    );
    assert_eq!(
        frame_to_sample(30, VideoFrameRate::Fps30, 48_000),
        Ok(48_000)
    );
    assert_eq!(
        frame_to_sample(60, VideoFrameRate::Fps60, 48_000),
        Ok(48_000)
    );

    let s_23976 = frame_to_sample(24_000, VideoFrameRate::Fps23_976, 48_000);
    assert_eq!(s_23976, Ok(48_048_000));
    assert_eq!(
        sample_to_frame(48_048_000, VideoFrameRate::Fps23_976, 48_000),
        Ok(24_000)
    );

    let s_2997 = frame_to_sample(30_000, VideoFrameRate::Fps29_97DropFrame, 48_000);
    assert_eq!(s_2997, Ok(48_048_000));
}

#[test]
fn subframe_offset_and_snap_work() {
    let rate = VideoFrameRate::Fps24;
    assert_eq!(frame_to_sample(1, rate, 48_000), Ok(2_000));
    assert_eq!(snap_sample_to_frame(2_015, rate, 48_000), Ok(2_000));
    assert_eq!(subframe_offset_samples(2_015, rate, 48_000), Ok(15));
    assert_eq!(subframe_offset_samples(1_985, rate, 48_000), Ok(-15));
}

#[test]
fn ticks_and_cross_rate_conversions_work() {
    assert_eq!(frame_to_ticks(24, VideoFrameRate::Fps24, 960), Ok(960));
    assert_eq!(ticks_to_frame(960, VideoFrameRate::Fps24, 960), Ok(24));
    assert_eq!(
        convert_frame_between_rates(24, VideoFrameRate::Fps24, VideoFrameRate::Fps60),
        Ok(60)
    );
    assert_eq!(
        convert_frame_between_rates(25, VideoFrameRate::Fps25, VideoFrameRate::Fps30),
        Ok(30)
    );
    assert!(matches!(
        frame_to_ticks(1, VideoFrameRate::Fps24, 0),
        Err(VideoSyncError::InvalidTicksPerSecond {
            ticks_per_second: 0
        })
    ));
}

#[test]
fn sync_offset_calibration_and_drift_validation() {
    let start = SmpteTimecode::new(1, 0, 0, 0, VideoFrameRate::Fps29_97DropFrame);
    assert!(start.is_ok());
    let start = match start {
        Ok(v) => v,
        Err(_) => return,
    };
    let cal = SyncOffsetCalibration {
        video_start_timecode: start,
        audio_offset_samples: -1_600,
        sample_rate_hz: 48_000,
        pull_mode: PullSyncMode::None,
        drift_ppm: 10.0,
    };
    let snap = cal.apply_sync_calibration(1_600);
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert_eq!(s.calibrated_sample, 0);
        assert_eq!(s.timecode.format_smpte(), "01:00:00;00");
        assert!(s.in_frame_lock);
    }

    let drift = cal.estimate_drift_samples(1_000.0);
    assert!(drift.is_ok());
    if let Ok(d) = drift {
        assert!((d - 480.0).abs() < 1e-6);
    }

    assert!(matches!(
        cal.calibrated_audio_sample(100),
        Err(VideoSyncError::NegativeSampleUnderflow)
    ));

    let bad_drift = SyncOffsetCalibration {
        drift_ppm: f64::NAN,
        ..cal
    };
    assert!(matches!(
        bad_drift.validate(),
        Err(VideoSyncError::NonFiniteParameter { .. })
    ));
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let errs = [
        VideoSyncError::InvalidSampleRate {
            sample_rate_hz: 1_000,
        },
        VideoSyncError::InvalidTicksPerSecond {
            ticks_per_second: 0,
        },
        VideoSyncError::ArithmeticOverflow,
        VideoSyncError::NegativeSampleUnderflow,
        VideoSyncError::NegativeDuration,
        VideoSyncError::InvalidTimecodeFormat {
            detail: "长度不足".to_string(),
        },
    ];
    for err in errs {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
