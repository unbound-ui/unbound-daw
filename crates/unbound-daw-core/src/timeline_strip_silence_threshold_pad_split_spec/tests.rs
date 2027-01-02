use super::{
    ClipId, DetectionMode, EnvelopeFrame, SourceAssetId, SourceClipSpan, StripSilenceConfig,
    StripSilenceError, analyze_samples_to_envelope, linear_to_dbfs, plan_strip_silence,
    plan_strip_silence_from_samples, spec_version, summarize_plan_zh, verify_plan_invariants,
};

fn base_clip(length_frames: u64) -> SourceClipSpan {
    SourceClipSpan {
        clip_id: ClipId(101),
        asset_id: SourceAssetId(7),
        timeline_start_frame: 1000,
        source_offset_frames: 200,
        length_frames,
        sample_rate_hz: 48_000,
    }
}

fn base_config() -> StripSilenceConfig {
    StripSilenceConfig {
        open_threshold_dbfs: -30.0,
        close_threshold_dbfs: -40.0,
        min_active_frames: 100,
        min_silence_frames: 200,
        pre_pad_frames: 50,
        post_pad_frames: 80,
        merge_overlapping_padded: true,
        fade_in_frames: 40,
        fade_out_frames: 40,
        zero_cross_snap: false,
        zero_cross_radius_frames: 0,
        analysis_window_frames: 100,
        sample_rate_hz: 48_000,
        max_output_slices: 64,
    }
}

#[test]
fn spec_version_is_stable() {
    assert_eq!(
        spec_version(),
        "timeline_strip_silence_threshold_pad_split_v1"
    );
}

#[test]
fn default_vocal_config_is_valid() {
    let cfg = StripSilenceConfig::default_vocal(48_000);
    assert!(cfg.validate().is_ok());
    assert!((cfg.hysteresis_db() - 6.0).abs() < 1e-9);
}

#[test]
fn invalid_config_returns_chinese_errors() {
    let mut cfg = base_config();
    cfg.sample_rate_hz = 0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(StripSilenceError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut cfg = base_config();
    cfg.close_threshold_dbfs = -20.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(StripSilenceError::InvalidHysteresisOrder));
    if let Some(e) = err {
        assert!(e.to_string().contains("关闭门限"));
    }

    let mut cfg = base_config();
    cfg.open_threshold_dbfs = f64::NAN;
    let err = cfg.validate().err();
    assert_eq!(err, Some(StripSilenceError::NonFiniteLevel));
}

#[test]
fn hysteresis_keeps_signal_between_open_and_close() {
    let clip = base_clip(1000);
    let cfg = base_config();
    let frames = vec![
        EnvelopeFrame {
            frame_offset: 0,
            length_frames: 100,
            level_dbfs: -60.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 100,
            length_frames: 100,
            level_dbfs: -25.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 200,
            length_frames: 200,
            level_dbfs: -35.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 400,
            length_frames: 300,
            level_dbfs: -60.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 700,
            length_frames: 300,
            level_dbfs: -60.0,
            zero_cross_offset: None,
        },
    ];

    let plan = match plan_strip_silence(&clip, &frames, &cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.slices.len(), 1);
    let slice = &plan.slices[0];
    assert_eq!(slice.raw_active_start_frame, 100);
    assert_eq!(slice.raw_active_end_frame, 400);
    assert_eq!(slice.padded_start_frame, 50);
    assert_eq!(slice.padded_end_frame, 480);
    assert_eq!(slice.timeline_start_frame, 1050);
    assert_eq!(slice.source_offset_frames, 250);
    assert_eq!(slice.pre_pad_applied_frames, 50);
    assert_eq!(slice.post_pad_applied_frames, 80);
    assert_eq!(plan.stats.kept_frames + plan.stats.removed_frames, 1000);
    assert!(verify_plan_invariants(&clip, &plan, &cfg).is_ok());
}

#[test]
fn short_active_spike_is_suppressed() {
    let clip = base_clip(600);
    let mut cfg = base_config();
    cfg.min_active_frames = 200;
    let frames = vec![
        EnvelopeFrame {
            frame_offset: 0,
            length_frames: 100,
            level_dbfs: -20.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 100,
            length_frames: 500,
            level_dbfs: -70.0,
            zero_cross_offset: None,
        },
    ];

    let plan = match plan_strip_silence(&clip, &frames, &cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(plan.slices.is_empty());
    assert_eq!(plan.stats.suppressed_short_active_count, 1);
    assert_eq!(plan.stats.removed_frames, 600);
}

#[test]
fn short_silence_is_bridged() {
    let clip = base_clip(800);
    let mut cfg = base_config();
    cfg.min_silence_frames = 250;
    let frames = vec![
        EnvelopeFrame {
            frame_offset: 0,
            length_frames: 200,
            level_dbfs: -18.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 200,
            length_frames: 100,
            level_dbfs: -70.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 300,
            length_frames: 200,
            level_dbfs: -16.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 500,
            length_frames: 300,
            level_dbfs: -70.0,
            zero_cross_offset: None,
        },
    ];

    let plan = match plan_strip_silence(&clip, &frames, &cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.slices.len(), 1);
    assert_eq!(plan.stats.bridged_short_silence_count, 1);
    assert_eq!(plan.slices[0].raw_active_start_frame, 0);
    assert_eq!(plan.slices[0].raw_active_end_frame, 500);
    assert_eq!(plan.slices[0].padded_start_frame, 0);
    assert_eq!(plan.stats.clamped_pre_pad_count, 1);
}

#[test]
fn overlapping_padded_regions_merge_or_split() {
    let clip = base_clip(1000);
    let mut merge_cfg = base_config();
    merge_cfg.min_silence_frames = 100;
    merge_cfg.pre_pad_frames = 80;
    merge_cfg.post_pad_frames = 80;
    merge_cfg.merge_overlapping_padded = true;

    let frames = vec![
        EnvelopeFrame {
            frame_offset: 0,
            length_frames: 200,
            level_dbfs: -12.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 200,
            length_frames: 120,
            level_dbfs: -70.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 320,
            length_frames: 200,
            level_dbfs: -10.0,
            zero_cross_offset: None,
        },
        EnvelopeFrame {
            frame_offset: 520,
            length_frames: 480,
            level_dbfs: -70.0,
            zero_cross_offset: None,
        },
    ];

    let merged = match plan_strip_silence(&clip, &frames, &merge_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(merged.slices.len(), 1);
    assert_eq!(merged.slices[0].merged_count, 2);
    assert_eq!(merged.stats.merged_region_count, 1);

    let mut split_cfg = merge_cfg;
    split_cfg.merge_overlapping_padded = false;
    let split = match plan_strip_silence(&clip, &frames, &split_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(split.slices.len(), 2);
    assert!(split.slices[0].padded_end_frame <= split.slices[1].padded_start_frame);
    assert!(verify_plan_invariants(&clip, &split, &split_cfg).is_ok());
}

#[test]
fn fade_durations_are_clamped_to_half_slice_length() {
    let clip = base_clip(100);
    let mut cfg = base_config();
    cfg.min_active_frames = 50;
    cfg.min_silence_frames = 0;
    cfg.pre_pad_frames = 0;
    cfg.post_pad_frames = 0;
    cfg.fade_in_frames = 999;
    cfg.fade_out_frames = 999;
    let frames = vec![EnvelopeFrame {
        frame_offset: 10,
        length_frames: 50,
        level_dbfs: -10.0,
        zero_cross_offset: None,
    }];

    let plan = match plan_strip_silence(&clip, &frames, &cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.slices.len(), 1);
    assert_eq!(plan.slices[0].fade_in_frames, 25);
    assert_eq!(plan.slices[0].fade_out_frames, 25);
}

#[test]
fn sample_analysis_and_end_to_end_strip_silence() {
    let mut samples = vec![0.0_f32; 1200];
    for (idx, item) in samples[200..500].iter_mut().enumerate() {
        let sign = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        *item = 0.25 * sign;
    }
    for (idx, item) in samples[800..1000].iter_mut().enumerate() {
        let sign = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        *item = 0.5 * sign;
    }

    let clip = base_clip(1200);
    let mut cfg = base_config();
    cfg.analysis_window_frames = 100;
    cfg.min_active_frames = 100;
    cfg.min_silence_frames = 200;
    cfg.pre_pad_frames = 20;
    cfg.post_pad_frames = 30;
    cfg.zero_cross_snap = true;
    cfg.zero_cross_radius_frames = 10;

    let env = match analyze_samples_to_envelope(&samples, 100, DetectionMode::Rms) {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(env.len(), 12);

    let plan = match plan_strip_silence_from_samples(&clip, &samples, DetectionMode::Peak, &cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.slices.len(), 2);
    assert_eq!(plan.stats.removed_frames + plan.stats.kept_frames, 1200);
    let summary = summarize_plan_zh(&plan);
    assert!(summary.contains("静音切除完成"));
    assert!(linear_to_dbfs(0.0) <= -119.0);
}
