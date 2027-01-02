use super::{
    DetectorMode, EnvelopeFrame, FadeCurveShape, FadeEnvelope, OverlapTrimMode, RawActiveSpan,
    SplitEventKind, StripSilenceConfig, StripSilenceError, amplitude_to_dbfs,
    apply_padding_and_overlap_trim, dbfs_to_amplitude, detect_hysteresis_spans, frames_to_ms,
    merge_and_filter_spans, ms_to_frames, plan_strip_silence_from_envelope,
    plan_strip_silence_from_samples,
};

fn make_frame(start: u64, end: u64, level_db: f64) -> EnvelopeFrame {
    EnvelopeFrame {
        start_frame: start,
        end_frame: end,
        level_db,
    }
}

#[test]
fn config_validation_rejects_invalid_inputs_in_chinese() {
    let mut cfg = StripSilenceConfig {
        sample_rate_hz: 0,
        ..Default::default()
    };
    let err = cfg.validate();
    assert_eq!(err, Err(StripSilenceError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    cfg = StripSilenceConfig {
        window_frames: 128,
        hop_frames: 256,
        ..Default::default()
    };
    let err = cfg.validate();
    assert_eq!(err, Err(StripSilenceError::InvalidWindowFrames));
    if let Err(e) = err {
        assert!(e.to_string().contains("窗口"));
    }

    cfg = StripSilenceConfig {
        open_threshold_db: -48.0,
        close_threshold_db: -36.0,
        ..Default::default()
    };
    let err = cfg.validate();
    assert_eq!(
        err,
        Err(StripSilenceError::InvalidThresholdOrder {
            open_db: -48.0,
            close_db: -36.0
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("开启门限"));
    }

    cfg = StripSilenceConfig {
        pre_pad_ms: -5.0,
        ..Default::default()
    };
    let err = cfg.validate();
    assert_eq!(
        err,
        Err(StripSilenceError::InvalidDurationParameter { name: "pre_pad_ms" })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("pre_pad_ms"));
    }

    cfg = StripSilenceConfig {
        open_threshold_db: f64::NAN,
        ..Default::default()
    };
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::NonFiniteParameter {
            name: "open_threshold_db"
        })
    );
}

#[test]
fn db_and_time_conversions_are_consistent() {
    assert_eq!(amplitude_to_dbfs(0.0), -144.0);
    assert!((amplitude_to_dbfs(1.0) - 0.0).abs() < 1.0e-6);
    assert!((amplitude_to_dbfs(0.5) - (-6.0205999)).abs() < 1.0e-4);
    assert_eq!(dbfs_to_amplitude(-144.0), 0.0);
    assert!((dbfs_to_amplitude(0.0) - 1.0).abs() < 1.0e-6);
    assert!((dbfs_to_amplitude(-20.0) - 0.1).abs() < 1.0e-6);
    assert_eq!(ms_to_frames(100.0, 48_000), 4_800);
    assert!((frames_to_ms(4_800, 48_000) - 100.0).abs() < 1.0e-6);
}

#[test]
fn hysteresis_keeps_gate_open_inside_deadband() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 1_000,
        open_threshold_db: -20.0,
        close_threshold_db: -30.0,
        ..Default::default()
    };
    let frames = vec![
        make_frame(0, 10, -40.0),
        make_frame(10, 20, -25.0),
        make_frame(20, 30, -18.0),
        make_frame(30, 40, -26.0),
        make_frame(40, 50, -29.5),
        make_frame(50, 60, -31.0),
        make_frame(60, 70, -22.0),
    ];
    let result = detect_hysteresis_spans(&frames, &cfg);
    assert!(result.is_ok());
    if let Ok((spans, events)) = result {
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].start_frame, 20);
        assert_eq!(spans[0].end_frame, 50);
        assert!((spans[0].peak_db - (-18.0)).abs() < 1.0e-6);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, SplitEventKind::GateOpened);
        assert_eq!(events[1].kind, SplitEventKind::GateClosed);
    }
}

#[test]
fn merge_and_filter_prevents_fragmentation() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 1_000,
        min_active_ms: 50.0,
        min_silence_ms: 40.0,
        ..Default::default()
    };
    let spans = vec![
        RawActiveSpan {
            start_frame: 100,
            end_frame: 140,
            peak_db: -10.0,
            mean_db: -14.0,
        },
        RawActiveSpan {
            start_frame: 170,
            end_frame: 210,
            peak_db: -8.0,
            mean_db: -12.0,
        },
        RawActiveSpan {
            start_frame: 300,
            end_frame: 320,
            peak_db: -15.0,
            mean_db: -18.0,
        },
    ];
    let (filtered, events, merged_gaps, dropped_short) = merge_and_filter_spans(&spans, &cfg);
    assert_eq!(merged_gaps, 1);
    assert_eq!(dropped_short, 1);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].start_frame, 100);
    assert_eq!(filtered[0].end_frame, 210);
    assert!((filtered[0].peak_db - (-8.0)).abs() < 1.0e-6);
    assert!(
        events
            .iter()
            .any(|e| e.kind == SplitEventKind::SilenceMerged)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == SplitEventKind::ShortActiveDropped)
    );
}

#[test]
fn padding_and_overlap_trim_modes_respect_bounds() {
    let spans = vec![
        RawActiveSpan {
            start_frame: 50,
            end_frame: 150,
            peak_db: -6.0,
            mean_db: -12.0,
        },
        RawActiveSpan {
            start_frame: 200,
            end_frame: 300,
            peak_db: -9.0,
            mean_db: -15.0,
        },
    ];
    let mid_cfg = StripSilenceConfig {
        sample_rate_hz: 1_000,
        pre_pad_ms: 40.0,
        post_pad_ms: 40.0,
        fade_in_ms: 20.0,
        fade_out_ms: 20.0,
        overlap_mode: OverlapTrimMode::MidpointSplit,
        ..Default::default()
    };
    let (clips, events, trims) = apply_padding_and_overlap_trim(&spans, 320, &mid_cfg);
    assert_eq!(clips.len(), 2);
    assert_eq!(trims, 1);
    assert_eq!(clips[0].start_frame, 10);
    assert_eq!(clips[0].end_frame, 175);
    assert_eq!(clips[1].start_frame, 175);
    assert_eq!(clips[1].end_frame, 320);
    assert!(clips[0].trimmed_right_overlap);
    assert!(clips[1].trimmed_left_overlap);
    assert_eq!(events[0].kind, SplitEventKind::OverlapTrimmed);

    let cross_cfg = StripSilenceConfig {
        overlap_mode: OverlapTrimMode::Crossfade,
        ..mid_cfg
    };
    let (cross_clips, _, cross_trims) = apply_padding_and_overlap_trim(&spans, 320, &cross_cfg);
    assert_eq!(cross_trims, 1);
    assert_eq!(cross_clips[0].end_frame, 190);
    assert_eq!(cross_clips[1].start_frame, 160);
    assert_eq!(cross_clips[0].fade.crossfade_overlap_frames, 30);
    assert_eq!(cross_clips[1].fade.crossfade_overlap_frames, 30);
}

#[test]
fn fade_envelope_scales_and_evaluates_curves() {
    let env_linear = FadeEnvelope {
        fade_in_frames: 10,
        fade_out_frames: 10,
        curve: FadeCurveShape::Linear,
        crossfade_overlap_frames: 0,
    };
    assert!((env_linear.gain_at(100, 0) - 0.0).abs() < 1.0e-6);
    assert!((env_linear.gain_at(100, 5) - 0.5).abs() < 1.0e-6);
    assert!((env_linear.gain_at(100, 50) - 1.0).abs() < 1.0e-6);
    assert!((env_linear.gain_at(100, 99) - 0.0).abs() < 1.0e-6);

    let env_eq = FadeEnvelope {
        curve: FadeCurveShape::EqualPower,
        ..env_linear
    };
    assert!(env_eq.gain_at(100, 5) > 0.7);

    let env_s = FadeEnvelope {
        curve: FadeCurveShape::SCurve,
        ..env_linear
    };
    assert!((env_s.gain_at(100, 5) - 0.5).abs() < 1.0e-6);
}

#[test]
fn short_clip_auto_clamps_fades_within_duration() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 1_000,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        fade_in_ms: 80.0,
        fade_out_ms: 80.0,
        ..Default::default()
    };
    let spans = vec![RawActiveSpan {
        start_frame: 0,
        end_frame: 50,
        peak_db: -3.0,
        mean_db: -6.0,
    }];
    let (clips, _, _) = apply_padding_and_overlap_trim(&spans, 50, &cfg);
    assert_eq!(clips.len(), 1);
    assert!(clips[0].fade.fade_in_frames + clips[0].fade.fade_out_frames <= 50);
}

#[test]
fn end_to_end_sample_pipeline_splits_two_regions() {
    let sample_rate = 1_000_u32;
    let mut samples = vec![0.0_f32; 1_000];
    for sample in samples.iter_mut().take(280).skip(100) {
        *sample = 0.5;
    }
    for sample in samples.iter_mut().take(820).skip(600) {
        *sample = -0.4;
    }
    let cfg = StripSilenceConfig {
        sample_rate_hz: sample_rate,
        open_threshold_db: -20.0,
        close_threshold_db: -28.0,
        min_active_ms: 60.0,
        min_silence_ms: 100.0,
        pre_pad_ms: 15.0,
        post_pad_ms: 25.0,
        fade_in_ms: 10.0,
        fade_out_ms: 10.0,
        detector_mode: DetectorMode::Peak,
        window_frames: 10,
        hop_frames: 10,
        ..Default::default()
    };
    let plan = plan_strip_silence_from_samples(&samples, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.verify_invariants(), Ok(()));
        assert_eq!(p.summary.clip_count, 2);
        assert_eq!(p.summary.total_source_frames, 1_000);
        assert_eq!(p.summary.kept_frames + p.summary.removed_frames, 1_000);
        assert_eq!(p.clips[0].start_frame, 85);
        assert_eq!(p.clips[0].end_frame, 305);
        assert_eq!(p.clips[1].start_frame, 585);
        assert_eq!(p.clips[1].end_frame, 845);
        assert!(p.summary.event_counts.contains_key("gate_opened"));
        assert!(p.summary.event_counts.contains_key("gate_closed"));
    }
}

#[test]
fn empty_envelope_source_returns_error() {
    let cfg = StripSilenceConfig::default();
    let err = plan_strip_silence_from_envelope(&[], 0, &cfg);
    assert_eq!(err, Err(StripSilenceError::EmptySourceRange));
}
