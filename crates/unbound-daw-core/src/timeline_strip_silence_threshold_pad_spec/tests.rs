use super::{
    ClipBounds, DetectionMetric, EnvelopeWindow, PadClampPolicy, StripClipId, StripPresetKind,
    StripRegionId, StripSilenceAction, StripSilenceConfig, StripSilenceEngine, StripSilenceError,
    detect_raw_spans, ms_to_frames,
};

fn build_windows(levels_db: &[f64], window_frames: u64) -> Vec<EnvelopeWindow> {
    levels_db
        .iter()
        .enumerate()
        .map(|(idx, level)| {
            let start = (idx as u64).saturating_mul(window_frames);
            EnvelopeWindow {
                start_frame: start,
                end_frame: start.saturating_add(window_frames),
                peak_db: *level,
                rms_db: *level - 3.0,
            }
        })
        .collect()
}

fn default_clip(clip_id: u64, total_frames: u64) -> ClipBounds {
    ClipBounds {
        clip_id: StripClipId(clip_id),
        clip_start_frame: 0,
        clip_end_frame: total_frames,
        source_start_frame: 0,
        source_end_frame: total_frames,
        sample_rate_hz: 1000,
    }
}

#[test]
fn config_validation_rejects_invalid_hysteresis_and_ranges() {
    let mut cfg = StripSilenceConfig::for_preset(StripPresetKind::VocalPhrase);
    assert!(cfg.validate().is_ok());
    assert!((cfg.hysteresis_db() - 8.0).abs() < 1e-9);

    cfg.open_threshold_db = -50.0;
    cfg.close_threshold_db = -40.0;
    assert_eq!(
        cfg.validate(),
        Err(StripSilenceError::InvalidHysteresisOrder)
    );

    cfg.open_threshold_db = 2.0;
    cfg.close_threshold_db = -10.0;
    assert_eq!(cfg.validate(), Err(StripSilenceError::ThresholdOutOfRange));

    cfg.open_threshold_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(StripSilenceError::NonFiniteThreshold));

    let mut pad_cfg = StripSilenceConfig::default();
    pad_cfg.pre_pad_ms = -1.0;
    assert_eq!(
        pad_cfg.validate(),
        Err(StripSilenceError::InvalidPadDuration)
    );

    let mut gap_cfg = StripSilenceConfig::default();
    gap_cfg.merge_gap_ms = 6000.0;
    assert_eq!(
        gap_cfg.validate(),
        Err(StripSilenceError::InvalidMergeGapDuration)
    );
}

#[test]
fn ms_to_frames_handles_edge_cases() {
    assert_eq!(ms_to_frames(25.0, 48000), 1200);
    assert_eq!(ms_to_frames(0.0, 48000), 0);
    assert_eq!(ms_to_frames(-10.0, 48000), 0);
    assert_eq!(ms_to_frames(f64::NAN, 48000), 0);
    assert_eq!(ms_to_frames(100.0, 0), 0);
}

#[test]
fn hysteresis_keeps_gate_open_inside_band() {
    let cfg = StripSilenceConfig {
        open_threshold_db: -30.0,
        close_threshold_db: -42.0,
        min_open_ms: 10.0,
        min_close_ms: 20.0,
        min_keep_ms: 10.0,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        merge_gap_ms: 0.0,
        pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
        action: StripSilenceAction::Remove,
        preset: StripPresetKind::Custom,
    };
    let windows = build_windows(&[-60.0, -25.0, -35.0, -40.0, -28.0, -50.0, -55.0], 10);
    let spans = detect_raw_spans(&windows, &cfg, 1000, DetectionMetric::Peak);
    let Ok(spans) = spans else {
        assert!(false);
        return;
    };
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start_frame, 10);
    assert_eq!(spans[0].end_frame, 50);
    assert!((spans[0].max_peak_db - (-25.0)).abs() < 1e-9);
}

#[test]
fn short_spike_below_min_open_is_rejected() {
    let cfg = StripSilenceConfig {
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_open_ms: 25.0,
        min_close_ms: 10.0,
        min_keep_ms: 10.0,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        merge_gap_ms: 0.0,
        pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
        action: StripSilenceAction::Remove,
        preset: StripPresetKind::Custom,
    };
    let windows = build_windows(&[-60.0, -20.0, -20.0, -60.0, -20.0, -20.0, -20.0], 10);
    let spans = detect_raw_spans(&windows, &cfg, 1000, DetectionMetric::Peak);
    let Ok(spans) = spans else {
        assert!(false);
        return;
    };
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start_frame, 40);
    assert_eq!(spans[0].end_frame, 70);
}

#[test]
fn pad_clamping_and_region_merging_preserve_frame_accounting() {
    let cfg = StripSilenceConfig {
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_open_ms: 10.0,
        min_close_ms: 20.0,
        min_keep_ms: 20.0,
        pre_pad_ms: 15.0,
        post_pad_ms: 15.0,
        merge_gap_ms: 10.0,
        pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
        action: StripSilenceAction::Remove,
        preset: StripPresetKind::Custom,
    };
    let Ok(mut engine) = StripSilenceEngine::new(cfg, DetectionMetric::Peak) else {
        assert!(false);
        return;
    };
    let clip = default_clip(7, 120);
    assert!(engine.register_clip(clip).is_ok());
    let windows = build_windows(
        &[
            -20.0, -20.0, -60.0, -60.0, -60.0, -20.0, -20.0, -60.0, -60.0, -60.0, -20.0, -60.0,
        ],
        10,
    );
    let Ok(plan) = engine.analyze_clip(StripClipId(7), &windows) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.discarded_short_count, 1);
    assert_eq!(plan.merged_pair_count, 1);
    assert_eq!(plan.regions.len(), 1);
    assert_eq!(plan.regions[0].padded_start_frame, 0);
    assert_eq!(plan.regions[0].pre_pad_applied_frames, 0);
    assert_eq!(plan.regions[0].padded_end_frame, 85);
    assert_eq!(plan.regions[0].merged_span_count, 2);
    assert_eq!(
        plan.kept_frames + plan.stripped_frames,
        plan.original_frames
    );
    assert_eq!(plan.silence_gaps, vec![(85, 120)]);
    assert!(plan.summary_label_zh().contains("片段 7"));
}

#[test]
fn source_handle_clamp_policy_allows_pad_beyond_clip_bounds() {
    let cfg = StripSilenceConfig {
        open_threshold_db: -30.0,
        close_threshold_db: -40.0,
        min_open_ms: 10.0,
        min_close_ms: 10.0,
        min_keep_ms: 10.0,
        pre_pad_ms: 30.0,
        post_pad_ms: 30.0,
        merge_gap_ms: 0.0,
        pad_clamp_policy: PadClampPolicy::ClampToSourceHandles,
        action: StripSilenceAction::Mute,
        preset: StripPresetKind::RoomAmbience,
    };
    let Ok(mut engine) = StripSilenceEngine::new(cfg, DetectionMetric::Peak) else {
        assert!(false);
        return;
    };
    let clip = ClipBounds {
        clip_id: StripClipId(2),
        clip_start_frame: 100,
        clip_end_frame: 160,
        source_start_frame: 80,
        source_end_frame: 180,
        sample_rate_hz: 1000,
    };
    assert!(engine.register_clip(clip).is_ok());
    let windows = vec![
        EnvelopeWindow {
            start_frame: 100,
            end_frame: 120,
            peak_db: -18.0,
            rms_db: -22.0,
        },
        EnvelopeWindow {
            start_frame: 120,
            end_frame: 160,
            peak_db: -60.0,
            rms_db: -64.0,
        },
    ];
    let Ok(plan) = engine.analyze_clip(StripClipId(2), &windows) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.regions.len(), 1);
    assert_eq!(plan.regions[0].padded_start_frame, 80);
    assert_eq!(plan.regions[0].pre_pad_applied_frames, 20);
    assert_eq!(plan.regions[0].padded_end_frame, 150);
    assert_eq!(plan.kept_frames, 50);
    assert_eq!(plan.stripped_frames, 10);
}

#[test]
fn commit_batch_overrides_and_undo_redo_restore_exact_state() {
    let cfg = StripSilenceConfig {
        open_threshold_db: -32.0,
        close_threshold_db: -42.0,
        min_open_ms: 10.0,
        min_close_ms: 10.0,
        min_keep_ms: 10.0,
        pre_pad_ms: 0.0,
        post_pad_ms: 0.0,
        merge_gap_ms: 0.0,
        pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
        action: StripSilenceAction::Remove,
        preset: StripPresetKind::Custom,
    };
    let Ok(mut engine) = StripSilenceEngine::new(cfg, DetectionMetric::HybridMax) else {
        assert!(false);
        return;
    };
    assert!(engine.register_clip(default_clip(1, 40)).is_ok());
    assert!(engine.register_clip(default_clip(2, 40)).is_ok());
    let w1 = build_windows(&[-10.0, -60.0, -60.0, -10.0], 10);
    let w2 = build_windows(&[-60.0, -15.0, -15.0, -60.0], 10);
    let batch = [
        (StripClipId(1), w1.as_slice()),
        (StripClipId(2), w2.as_slice()),
    ];
    let Ok(plans) = engine.commit_batch(&batch) else {
        assert!(false);
        return;
    };
    assert_eq!(plans.len(), 2);
    let first_region = plans[0].regions[0].region_id;
    assert_eq!(
        engine.effective_action(first_region),
        Some(StripSilenceAction::Remove)
    );
    assert!(
        engine
            .override_region_action(first_region, StripSilenceAction::Keep)
            .is_ok()
    );
    assert_eq!(
        engine.effective_action(first_region),
        Some(StripSilenceAction::Keep)
    );
    assert_eq!(
        engine.override_region_action(StripRegionId(9999), StripSilenceAction::Mute),
        Err(StripSilenceError::RegionNotFound(StripRegionId(9999)))
    );

    let snap_after_override = engine.snapshot();
    assert!(engine.undo().is_ok());
    assert_eq!(
        engine.effective_action(first_region),
        Some(StripSilenceAction::Remove)
    );
    assert!(engine.redo().is_ok());
    assert_eq!(engine.snapshot(), snap_after_override);

    let stats = engine.total_stats();
    assert_eq!(stats.analyzed_clips, 2);
    assert_eq!(stats.total_regions, 3);
    assert_eq!(stats.total_kept_frames, 40);
    assert_eq!(stats.total_stripped_frames, 40);
    assert!(stats.overridden_regions.contains(&first_region));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = StripSilenceError::ClipNotFound(StripClipId(42));
    assert_eq!(format!("{err}"), "找不到指定音频片段：42");
    let err2 = StripSilenceError::InvalidHysteresisOrder;
    assert_eq!(format!("{err2}"), "开启阈值必须大于或等于闭合阈值");
}
