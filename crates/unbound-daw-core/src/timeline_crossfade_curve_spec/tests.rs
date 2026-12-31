use super::*;

#[test]
fn curve_kind_labels_and_flags() {
    assert_eq!(CrossfadeCurveKind::EqualPower.label_zh(), "等功率");
    assert_eq!(CrossfadeCurveKind::EqualGain.label_zh(), "等增益");
    assert_eq!(CrossfadeCurveKind::SCurve.label_zh(), "S曲线");
    assert!(CrossfadeCurveKind::EqualPower.is_energy_preserving());
    assert!(!CrossfadeCurveKind::EqualPower.is_amplitude_preserving());
    assert!(CrossfadeCurveKind::EqualGain.is_amplitude_preserving());
    assert!(CrossfadeCurveKind::SCurve.is_amplitude_preserving());
    assert!(!CrossfadeCurveKind::SCurve.is_energy_preserving());
}

#[test]
fn defaults_match_spec_bounds() {
    let spec = CrossfadeCurveSpec::default();
    assert_eq!(spec.curve, CrossfadeCurveKind::EqualPower);
    assert_eq!(
        spec.duration_ms,
        CrossfadeSpecDefaults::default_duration_ms()
    );
    assert_eq!(CrossfadeSpecDefaults::min_duration_ms(), 2.0);
    assert_eq!(CrossfadeSpecDefaults::max_duration_ms(), 50.0);
    assert_eq!(CrossfadeSpecDefaults::max_adjacent_clip_ratio(), 0.5);
    assert_eq!(CrossfadeSpecDefaults::default_zero_cross_radius_ms(), 5.0);
    assert_eq!(CrossfadeSpecDefaults::equal_power_tolerance(), 1e-5);
    assert_eq!(CrossfadeSpecDefaults::equal_gain_tolerance(), 1e-6);
    assert!(spec.validate().is_ok());
}

#[test]
fn equal_power_invariant_holds_across_curve() {
    let spec = CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 10.0, 0.0, 1.0, true, 5.0);
    assert!(spec.is_ok());
    let Ok(spec) = spec else { return };
    let report = spec.verify_curve_invariant(257);
    assert!(report.is_ok());
    let Ok(report) = report else { return };
    assert!(report.passed);
    assert!(report.max_power_error <= 1e-5);
    assert!(report.monotonic_fade_in);
    assert!(report.monotonic_fade_out);
    assert_eq!(report.sample_count, 257);
    assert_eq!(report.curve, CrossfadeCurveKind::EqualPower);
}

#[test]
fn equal_gain_and_scurve_invariants_hold() {
    for kind in [CrossfadeCurveKind::EqualGain, CrossfadeCurveKind::SCurve] {
        let spec = CrossfadeCurveSpec::new(kind, 12.0, 0.0, 1.0, false, 0.0);
        assert!(spec.is_ok());
        let Ok(spec) = spec else { return };
        let report = spec.verify_curve_invariant(129);
        assert!(report.is_ok());
        let Ok(report) = report else { return };
        assert!(report.passed);
        assert!(report.max_amplitude_error <= 1e-6);
        assert!(report.monotonic_fade_in);
        assert!(report.monotonic_fade_out);
    }
}

#[test]
fn biased_and_shaped_scurve_remains_valid_and_monotonic() {
    let spec = CrossfadeCurveSpec::new(CrossfadeCurveKind::SCurve, 20.0, 0.5, 2.0, true, 5.0);
    assert!(spec.is_ok());
    let Ok(spec) = spec else { return };
    let report = spec.verify_curve_invariant(101);
    assert!(report.is_ok());
    let Ok(report) = report else { return };
    assert!(report.passed);
    let mid = spec.eval_gain(0.5);
    assert!(mid.is_ok());
    let Ok(mid) = mid else { return };
    assert!(mid.is_valid());
    assert!(mid.fade_in < 0.5);
}

#[test]
fn parameter_validation_rejects_invalid_values() {
    assert_eq!(
        CrossfadeCurveSpec::new(
            CrossfadeCurveKind::EqualPower,
            f64::NAN,
            0.0,
            1.0,
            true,
            5.0
        ),
        Err(CrossfadeSpecError::NonFiniteParameter)
    );
    assert_eq!(
        CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 1.0, 0.0, 1.0, true, 5.0),
        Err(CrossfadeSpecError::DurationOutOfRange)
    );
    assert_eq!(
        CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 55.0, 0.0, 1.0, true, 5.0),
        Err(CrossfadeSpecError::DurationOutOfRange)
    );
    assert_eq!(
        CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 10.0, 1.5, 1.0, true, 5.0),
        Err(CrossfadeSpecError::CenterBiasOutOfRange)
    );
    assert_eq!(
        CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 10.0, 0.0, 0.1, true, 5.0),
        Err(CrossfadeSpecError::CurveShapeOutOfRange)
    );
    assert_eq!(
        CrossfadeCurveSpec::new(CrossfadeCurveKind::EqualPower, 10.0, 0.0, 1.0, true, 60.0),
        Err(CrossfadeSpecError::InvalidZeroCrossRadius)
    );
    assert_eq!(
        validate_sample_rate(4_000),
        Err(CrossfadeSpecError::InvalidSampleRate(4_000))
    );
    let spec = CrossfadeCurveSpec::default();
    assert_eq!(
        spec.eval_gain(1.2),
        Err(CrossfadeSpecError::InvalidPosition)
    );
    assert_eq!(
        spec.eval_curve_table(1),
        Err(CrossfadeSpecError::InvalidTableSteps)
    );
}

#[test]
fn clamp_and_duration_frames_at_48khz() {
    let spec = CrossfadeCurveSpec::default();
    let frames = spec.duration_frames(48_000);
    assert_eq!(frames, Ok(480));
    let clamped = spec.clamp_for_clips(600, 1_000, 48_000);
    assert_eq!(clamped, Ok(300));
    let unclamped = spec.clamp_for_clips(2_000, 2_000, 48_000);
    assert_eq!(unclamped, Ok(480));
    assert_eq!(
        spec.clamp_for_clips(1, 2_000, 48_000),
        Err(CrossfadeSpecError::DurationExceedsClipLimit)
    );
}

#[test]
fn validate_overlap_interval_and_eval_at_frame() {
    let outgoing = TimelineClipSpan {
        clip_id: 1,
        track_id: 10,
        start_frame: 0,
        end_frame: 2_000,
        pre_handle_frames: 100,
        post_handle_frames: 500,
    };
    let incoming = TimelineClipSpan {
        clip_id: 2,
        track_id: 10,
        start_frame: 1_520,
        end_frame: 4_000,
        pre_handle_frames: 500,
        post_handle_frames: 100,
    };
    let spec = CrossfadeCurveSpec::default();
    let ok = validate_overlap_interval(outgoing, incoming, 1_520, 2_000, spec, 48_000);
    assert!(ok.is_ok());
    let Ok(interval) = ok else { return };
    assert_eq!(interval.len_frames(), 480);
    let ms = interval.duration_ms(48_000);
    assert!(ms.is_ok());
    let Ok(ms) = ms else { return };
    assert!((ms - 10.0).abs() < 1e-9);
    let start_gain = interval.eval_at_frame(1_520);
    let end_gain = interval.eval_at_frame(2_000);
    assert!(start_gain.is_ok());
    assert!(end_gain.is_ok());
    if let (Ok(sg), Ok(eg)) = (start_gain, end_gain) {
        assert!((sg.fade_out - 1.0).abs() < 1e-12);
        assert!(sg.fade_in.abs() < 1e-12);
        assert!(eg.fade_out.abs() < 1e-12);
        assert!((eg.fade_in - 1.0).abs() < 1e-12);
    }
    assert_eq!(
        interval.eval_at_frame(1_000),
        Err(CrossfadeSpecError::InvalidPosition)
    );
}

#[test]
fn validate_overlap_rejects_mismatch_and_bounds() {
    let left = TimelineClipSpan {
        clip_id: 1,
        track_id: 10,
        start_frame: 0,
        end_frame: 1_000,
        pre_handle_frames: 0,
        post_handle_frames: 0,
    };
    let other_track = TimelineClipSpan {
        clip_id: 2,
        track_id: 11,
        start_frame: 800,
        end_frame: 2_000,
        pre_handle_frames: 0,
        post_handle_frames: 0,
    };
    let spec = CrossfadeCurveSpec::default();
    assert_eq!(
        validate_overlap_interval(left, other_track, 800, 1_000, spec, 48_000),
        Err(CrossfadeSpecError::TrackMismatch)
    );
    let right = TimelineClipSpan {
        clip_id: 2,
        track_id: 10,
        start_frame: 800,
        end_frame: 2_000,
        pre_handle_frames: 0,
        post_handle_frames: 0,
    };
    assert_eq!(
        validate_overlap_interval(left, right, 800, 1_200, spec, 48_000),
        Err(CrossfadeSpecError::OverlapExceedsClipBounds)
    );
    assert_eq!(
        validate_overlap_interval(left, right, 400, 950, spec, 48_000),
        Err(CrossfadeSpecError::OverlapExceedsClipBounds)
    );
    assert_eq!(
        validate_overlap_interval(left, right, 800, 800, spec, 48_000),
        Err(CrossfadeSpecError::InvalidFadeInterval)
    );
    let wide_left = TimelineClipSpan {
        clip_id: 1,
        track_id: 10,
        start_frame: 0,
        end_frame: 1_000,
        pre_handle_frames: 0,
        post_handle_frames: 0,
    };
    let wide_right = TimelineClipSpan {
        clip_id: 2,
        track_id: 10,
        start_frame: 200,
        end_frame: 2_000,
        pre_handle_frames: 0,
        post_handle_frames: 0,
    };
    assert_eq!(
        validate_overlap_interval(wide_left, wide_right, 200, 1_000, spec, 48_000),
        Err(CrossfadeSpecError::DurationExceedsClipLimit)
    );
}

#[test]
fn compute_centered_crossfade_checks_handles() {
    let outgoing = TimelineClipSpan {
        clip_id: 1,
        track_id: 5,
        start_frame: 0,
        end_frame: 2_000,
        pre_handle_frames: 0,
        post_handle_frames: 500,
    };
    let incoming = TimelineClipSpan {
        clip_id: 2,
        track_id: 5,
        start_frame: 1_500,
        end_frame: 4_000,
        pre_handle_frames: 500,
        post_handle_frames: 0,
    };
    let spec = CrossfadeCurveSpec::default();
    let res = compute_centered_crossfade(outgoing, incoming, 2_000, spec, 48_000);
    assert!(res.is_ok());
    let Ok(interval) = res else { return };
    assert_eq!(interval.start_frame, 1_760);
    assert_eq!(interval.end_frame, 2_240);

    let short_handle = TimelineClipSpan {
        post_handle_frames: 10,
        ..outgoing
    };
    assert_eq!(
        compute_centered_crossfade(short_handle, incoming, 2_000, spec, 48_000),
        Err(CrossfadeSpecError::InsufficientHandleMargin)
    );
}

#[test]
fn detect_and_validate_track_overlaps_sorts_and_clamps() {
    let clips = vec![
        TimelineClipSpan {
            clip_id: 3,
            track_id: 1,
            start_frame: 1_600,
            end_frame: 3_000,
            pre_handle_frames: 200,
            post_handle_frames: 200,
        },
        TimelineClipSpan {
            clip_id: 1,
            track_id: 1,
            start_frame: 0,
            end_frame: 1_000,
            pre_handle_frames: 0,
            post_handle_frames: 200,
        },
        TimelineClipSpan {
            clip_id: 2,
            track_id: 1,
            start_frame: 400,
            end_frame: 1_800,
            pre_handle_frames: 200,
            post_handle_frames: 200,
        },
    ];
    let spec = CrossfadeCurveSpec::default();
    let report = detect_and_validate_track_overlaps(&clips, spec, 48_000);
    assert!(report.is_ok());
    let Ok(report) = report else { return };
    assert_eq!(report.intervals.len(), 2);
    assert_eq!(report.clamped_count, 1);
    assert!(report.rejected_pairs.is_empty());
    assert_eq!(report.total_overlap_frames, 700);
}

#[test]
fn validate_interval_batch_detects_missing_and_duplicates() {
    let clips = vec![
        TimelineClipSpan {
            clip_id: 1,
            track_id: 1,
            start_frame: 0,
            end_frame: 2_000,
            pre_handle_frames: 0,
            post_handle_frames: 0,
        },
        TimelineClipSpan {
            clip_id: 2,
            track_id: 1,
            start_frame: 1_600,
            end_frame: 3_600,
            pre_handle_frames: 0,
            post_handle_frames: 0,
        },
    ];
    let spec = CrossfadeCurveSpec::default();
    let batch = vec![OverlapInterval {
        outgoing_clip_id: 1,
        incoming_clip_id: 2,
        track_id: 1,
        start_frame: 1_600,
        end_frame: 2_000,
        spec,
    }];
    let ok = validate_interval_batch(&clips, &batch, 48_000);
    assert!(ok.is_ok());
    let Ok(ok) = ok else { return };
    assert_eq!(ok.total_overlap_frames, 400);

    let missing = vec![OverlapInterval {
        outgoing_clip_id: 1,
        incoming_clip_id: 99,
        track_id: 1,
        start_frame: 1_600,
        end_frame: 2_000,
        spec,
    }];
    assert_eq!(
        validate_interval_batch(&clips, &missing, 48_000),
        Err(CrossfadeSpecError::ClipNotFound(99))
    );

    let dup_clips = vec![clips[0], clips[0]];
    assert_eq!(
        validate_interval_batch(&dup_clips, &batch, 48_000),
        Err(CrossfadeSpecError::DuplicateClipId(1))
    );
}

#[test]
fn snap_zero_cross_picks_nearest_crossing() {
    let samples = [0.5_f32, 0.3, -0.02, -0.4, -0.2, 0.01, 0.5];
    let snapped = snap_frame_to_zero_cross(3, 3, &samples);
    assert_eq!(snapped, Ok(2));
    assert_eq!(
        snap_frame_to_zero_cross(0, 2, &[]),
        Err(CrossfadeSpecError::ZeroCrossSpanEmpty)
    );
    assert_eq!(
        snap_frame_to_zero_cross(10, 2, &samples),
        Err(CrossfadeSpecError::InvalidPosition)
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        CrossfadeSpecError::InvalidSampleRate(1234),
        CrossfadeSpecError::NonFiniteParameter,
        CrossfadeSpecError::DurationOutOfRange,
        CrossfadeSpecError::DurationExceedsClipLimit,
        CrossfadeSpecError::CenterBiasOutOfRange,
        CrossfadeSpecError::CurveShapeOutOfRange,
        CrossfadeSpecError::EmptyClipInterval(1),
        CrossfadeSpecError::ClipNotFound(2),
        CrossfadeSpecError::OverlapNotDetected,
        CrossfadeSpecError::OverlapExceedsClipBounds,
        CrossfadeSpecError::InvalidFadeInterval,
        CrossfadeSpecError::InsufficientHandleMargin,
        CrossfadeSpecError::TooManyIntervals,
        CrossfadeSpecError::DuplicateClipId(3),
        CrossfadeSpecError::InvalidPosition,
        CrossfadeSpecError::InvalidZeroCrossRadius,
        CrossfadeSpecError::InvalidTableSteps,
        CrossfadeSpecError::TrackMismatch,
        CrossfadeSpecError::ZeroCrossSpanEmpty,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
