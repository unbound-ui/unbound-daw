use super::*;

fn make_clip(clip_id: u64, track_id: u64, timeline_start: u64, length: u64) -> SourceClip {
    SourceClip {
        clip_id: ClipId(clip_id),
        track_id: TrackId(track_id),
        timeline_start_frame: timeline_start,
        source_start_frame: 1000,
        length_frames: length,
        fade_in_frames: 0,
        fade_out_frames: 0,
        fade_curve: FadeCurveKind::EqualPower,
        source_asset_id: 77,
        label: format!("人声-{clip_id}"),
    }
}

fn make_window(start: u64, end: u64, level_db: f64) -> WindowLevel {
    let lin = db_to_linear(level_db);
    WindowLevel {
        start_frame: start,
        end_frame: end,
        level_linear: lin,
        peak_linear: lin,
        rms_linear: lin,
    }
}

#[test]
fn config_validation_rejects_invalid_hysteresis_and_ranges() {
    let mut cfg = StripSilenceConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.open_threshold_db = -50.0;
    cfg.close_threshold_db = -40.0;
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::InvalidHysteresisOrder)
    );

    let err_msg = StripSilenceError::InvalidHysteresisOrder.to_string();
    assert!(err_msg.contains("开启阈值"));
    assert!(err_msg.contains("关闭阈值"));

    cfg = StripSilenceConfig::default();
    cfg.sample_rate_hz = 1000;
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::InvalidSampleRate(1000))
    );

    cfg = StripSilenceConfig::default();
    cfg.pre_pad_ms = -1.0;
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::NegativePad("前置留白"))
    );

    cfg = StripSilenceConfig::default();
    cfg.fade_out_ms = f64::NAN;
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::NonFiniteParameter("淡出时长"))
    );

    cfg = StripSilenceConfig::default();
    cfg.max_undo_depth = 0;
    assert_eq!(cfg.validate(), Err(StripSilenceError::InvalidUndoDepth));
}

#[test]
fn hysteresis_gate_prevents_chatter_between_thresholds() {
    let open_lin = db_to_linear(-40.0);
    let close_lin = db_to_linear(-48.0);
    let levels = vec![
        make_window(0, 100, -60.0),
        make_window(100, 200, -44.0),
        make_window(200, 300, -35.0),
        make_window(300, 400, -45.0),
        make_window(400, 500, -42.0),
        make_window(500, 600, -49.0),
        make_window(600, 700, -60.0),
    ];

    let segments = detect_hysteresis_segments(&levels, open_lin, close_lin);
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].start_frame, 200);
    assert_eq!(segments[0].end_frame, 500);
}

#[test]
fn short_silence_bridged_and_short_active_discarded() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 8_000,
        window_ms: 10.0,
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_silence_ms: 100.0,
        min_active_ms: 80.0,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
        ..StripSilenceConfig::default()
    };

    let levels = vec![
        make_window(0, 320, -12.0),
        make_window(320, 1600, -70.0),
        make_window(1600, 2560, -10.0),
        make_window(2560, 3040, -70.0),
        make_window(3040, 3840, -12.0),
        make_window(3840, 5600, -70.0),
    ];
    let clip = make_clip(1, 10, 500, 5600);
    let mut next_id = 1;
    let plan = match plan_strip_silence_from_levels(&clip, &levels, &cfg, &mut next_id) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划不应失败: {err}");
            return;
        }
    };

    assert_eq!(plan.raw_segments.len(), 3);
    assert_eq!(plan.bridged_short_silence_count, 1);
    assert_eq!(plan.bridged_segments.len(), 2);
    assert_eq!(plan.discarded_short_active_count, 1);
    assert_eq!(plan.filtered_segments.len(), 1);
    assert_eq!(plan.output_clips.len(), 1);
    assert_eq!(plan.output_clips[0].timeline_start_frame, 2100);
    assert_eq!(plan.output_clips[0].timeline_end_frame, 4340);
    assert_eq!(plan.output_clips[0].source_start_frame, 2600);
}

#[test]
fn pad_expansion_clamps_to_clip_bounds_and_merges_overlaps() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 8_000,
        window_ms: 10.0,
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_silence_ms: 10.0,
        min_active_ms: 10.0,
        pre_pad_ms: 30.0,
        post_pad_ms: 40.0,
        fade_in_ms: 10.0,
        fade_out_ms: 15.0,
        merge_policy: MergePolicy::MergeAdjacentOrOverlap,
        ..StripSilenceConfig::default()
    };

    let segments = vec![
        GateSegment {
            start_frame: 80,
            end_frame: 480,
            peak_linear: 0.5,
            peak_db: linear_to_db(0.5),
            mean_rms_linear: 0.3,
        },
        GateSegment {
            start_frame: 880,
            end_frame: 1440,
            peak_linear: 0.8,
            peak_db: linear_to_db(0.8),
            mean_rms_linear: 0.4,
        },
    ];

    let (regions, merged_pairs) = expand_and_resolve_pads(&segments, 1600, &cfg);
    assert_eq!(merged_pairs, 1);
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].start_frame, 0);
    assert_eq!(regions[0].end_frame, 1600);
    assert_eq!(regions[0].merged_source_count, 2);
    assert_eq!(regions[0].fade_in_frames, 80);
    assert_eq!(regions[0].fade_out_frames, 120);
}

#[test]
fn split_at_midpoint_keeps_regions_non_overlapping_and_clamps_fades() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 8_000,
        window_ms: 10.0,
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_silence_ms: 10.0,
        min_active_ms: 10.0,
        pre_pad_ms: 30.0,
        post_pad_ms: 30.0,
        fade_in_ms: 40.0,
        fade_out_ms: 40.0,
        merge_policy: MergePolicy::SplitAtMidpoint,
        ..StripSilenceConfig::default()
    };

    let segments = vec![
        GateSegment {
            start_frame: 160,
            end_frame: 400,
            peak_linear: 0.5,
            peak_db: linear_to_db(0.5),
            mean_rms_linear: 0.3,
        },
        GateSegment {
            start_frame: 720,
            end_frame: 960,
            peak_linear: 0.6,
            peak_db: linear_to_db(0.6),
            mean_rms_linear: 0.35,
        },
    ];

    let (regions, merged_pairs) = expand_and_resolve_pads(&segments, 1200, &cfg);
    assert_eq!(merged_pairs, 0);
    assert_eq!(regions.len(), 2);
    assert!(regions[0].end_frame <= regions[1].start_frame);
    assert!(regions[0].fade_in_frames + regions[0].fade_out_frames <= regions[0].len_frames());
    assert!(regions[1].fade_in_frames + regions[1].fade_out_frames <= regions[1].len_frames());
}

#[test]
fn equal_power_fade_preserves_unit_energy() {
    let steps = 64;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let g_in = evaluate_fade_gain(FadeCurveKind::EqualPower, t, true);
        let g_out = evaluate_fade_gain(FadeCurveKind::EqualPower, t, false);
        let energy = g_in * g_in + g_out * g_out;
        assert!((energy - 1.0).abs() <= 1.0e-12);
    }
    assert_eq!(evaluate_fade_gain(FadeCurveKind::Linear, 0.0, true), 0.0);
    assert_eq!(evaluate_fade_gain(FadeCurveKind::Linear, 1.0, true), 1.0);
    assert!((evaluate_fade_gain(FadeCurveKind::SCurve, 0.5, true) - 0.5).abs() <= 1.0e-12);
    assert_eq!(
        evaluate_fade_gain(FadeCurveKind::Logarithmic, 0.0, true),
        0.0
    );
    assert!((evaluate_fade_gain(FadeCurveKind::Logarithmic, 1.0, true) - 1.0).abs() <= 1.0e-12);
}

#[test]
fn sample_analysis_detects_rms_and_rejects_non_finite() {
    let mut samples = vec![0.0_f32; 400];
    for s in &mut samples[100..200] {
        *s = 0.5;
    }
    let windows = match analyze_window_levels(&samples, 100, DetectionMode::Rms) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "窗口分析失败: {err}");
            return;
        }
    };
    assert_eq!(windows.len(), 4);
    assert!((windows[1].rms_linear - 0.5).abs() <= 1.0e-6);

    samples[250] = f32::NAN;
    assert_eq!(
        analyze_window_levels(&samples, 100, DetectionMode::Peak),
        Err(StripSilenceError::NonFiniteSample { sample_index: 250 })
    );
}

#[test]
fn batch_from_samples_and_preserve_on_empty_work() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 8_000,
        window_ms: 10.0,
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_active_ms: 20.0,
        min_silence_ms: 20.0,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
        preserve_original_on_empty: true,
        ..StripSilenceConfig::default()
    };

    let mut session = match StripSilenceSession::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建会话失败: {err}");
            return;
        }
    };
    let clip = make_clip(9, 1, 0, 800);
    assert!(session.insert_clip(clip).is_ok());

    let silent_samples = vec![0.0_f32; 800];
    let summary = match session.apply_batch_from_samples(
        "纯静音保留原片段",
        &[(ClipId(9), &silent_samples)],
        &cfg,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "采样批处理失败: {err}");
            return;
        }
    };
    assert_eq!(summary.produced_region_count, 1);
    assert_eq!(summary.kept_active_frames, 800);
    assert_eq!(summary.stripped_silence_frames, 0);
}

#[test]
fn batch_non_destructive_undo_redo_roundtrip_is_exact() {
    let cfg = StripSilenceConfig {
        sample_rate_hz: 8_000,
        window_ms: 10.0,
        open_threshold_db: -35.0,
        close_threshold_db: -45.0,
        min_active_ms: 20.0,
        min_silence_ms: 20.0,
        pre_pad_ms: 10.0,
        post_pad_ms: 10.0,
        fade_in_ms: 5.0,
        fade_out_ms: 5.0,
        ..StripSilenceConfig::default()
    };

    let mut session = match StripSilenceSession::new(8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建会话失败: {err}");
            return;
        }
    };
    let clip1 = make_clip(1, 10, 0, 2400);
    let clip2 = make_clip(2, 20, 8000, 2400);
    assert!(session.insert_clip(clip1.clone()).is_ok());
    assert!(session.insert_clip(clip2.clone()).is_ok());

    let initial_digest = session.snapshot_digest();

    let levels1 = vec![
        make_window(0, 400, -70.0),
        make_window(400, 960, -18.0),
        make_window(960, 1440, -70.0),
        make_window(1440, 2080, -16.0),
        make_window(2080, 2400, -70.0),
    ];
    let levels2 = vec![
        make_window(0, 640, -70.0),
        make_window(640, 1600, -20.0),
        make_window(1600, 2400, -70.0),
    ];

    let summary = match session.apply_batch_from_levels(
        "批量静音剥离",
        &[(ClipId(1), &levels1), (ClipId(2), &levels2)],
        &cfg,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "批量剥离失败: {err}");
            return;
        }
    };

    assert_eq!(summary.clip_count, 2);
    assert_eq!(summary.produced_region_count, 3);
    assert_eq!(summary.affected_tracks.len(), 2);
    assert_eq!(session.active_clip(ClipId(1)), Some(&clip1));
    assert_eq!(session.active_clip(ClipId(2)), Some(&clip2));

    let after_digest = session.snapshot_digest();
    assert_eq!(after_digest.total_region_count, 3);
    assert_eq!(session.undo_len(), 1);
    assert_eq!(session.redo_len(), 0);

    assert!(session.undo_last().is_ok());
    assert_eq!(session.snapshot_digest(), initial_digest);
    assert_eq!(session.undo_len(), 0);
    assert_eq!(session.redo_len(), 1);

    assert!(session.redo_last().is_ok());
    assert_eq!(session.snapshot_digest(), after_digest);
    assert!(session.undo_last().is_ok());
    assert_eq!(session.undo_last(), Err(StripSilenceError::NothingToUndo));
}
