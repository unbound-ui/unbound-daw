use super::*;

fn sample_clip(clip_id: u64, start: u64, len: u64, offset: u64) -> SourceClip {
    SourceClip {
        clip_id,
        timeline_start_frame: start,
        timeline_end_frame: start + len,
        source_offset_frame: offset,
        label: format!("片段-{clip_id}"),
    }
}

fn simple_config() -> StripSilenceConfig {
    StripSilenceConfig {
        sample_rate_hz: 48_000,
        open_threshold_dbfs: -20.0,
        close_threshold_dbfs: -26.0,
        min_silence_frames: 4,
        min_active_frames: 4,
        pre_pad_frames: 2,
        post_pad_frames: 2,
        merge_gap_frames: 0,
        fade_in_frames: 2,
        fade_out_frames: 2,
        fade_curve: FadeCurveShape::EqualPower,
        overlap_policy: OverlapMergePolicy::MergeAdjacent,
        detection_mode: DetectionMode::Peak,
        rms_window_frames: 4,
    }
}

#[test]
fn dbfs_linear_roundtrip_and_bounds() {
    assert_eq!(linear_to_dbfs(0.0), -120.0);
    assert_eq!(linear_to_dbfs(-0.5), -120.0);
    assert_eq!(dbfs_to_linear(-120.0), 0.0);
    assert_eq!(dbfs_to_linear(0.0), 1.0);
    let lin = dbfs_to_linear(-6.0);
    let back = linear_to_dbfs(lin);
    assert!((back - (-6.0)).abs() < 1e-9);
}

#[test]
fn default_config_and_validation_errors_in_chinese() {
    let cfg = StripSilenceConfig::default_for_sample_rate(48_000);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        assert_eq!(c.hysteresis_db(), 6.0);
        assert!(c.open_threshold_linear() > c.close_threshold_linear());
    }

    let bad_sr = StripSilenceConfig::default_for_sample_rate(1_000);
    assert!(matches!(
        bad_sr,
        Err(StripSilenceError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    ));
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率无效"));
    }

    let mut bad_order = simple_config();
    bad_order.close_threshold_dbfs = -12.0;
    let err = bad_order.validate();
    assert!(matches!(
        err,
        Err(StripSilenceError::InvalidThresholdOrder { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("滞回门限顺序无效"));
    }
}

#[test]
fn ms_and_frames_conversion() {
    let frames = ms_to_frames(100.0, 48_000);
    assert_eq!(frames, Ok(4_800));
    let ms = frames_to_ms(4_800, 48_000);
    assert!(matches!(ms, Ok(v) if (v - 100.0).abs() < 1e-9));
    assert!(matches!(
        ms_to_frames(-1.0, 48_000),
        Err(StripSilenceError::InvalidMilliseconds { .. })
    ));
}

#[test]
fn hysteresis_keeps_gate_open_between_close_and_open_thresholds() {
    let cfg = simple_config();
    let mid = dbfs_to_linear(-23.0);
    let loud = dbfs_to_linear(-10.0);
    let quiet = dbfs_to_linear(-40.0);
    let samples = vec![quiet, quiet, loud, mid, mid, mid, loud, quiet, quiet];
    let regions = detect_hysteresis_regions(&samples, &cfg, 1);
    assert!(regions.is_ok());
    if let Ok(r) = regions {
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].start_frame, 2);
        assert_eq!(r[0].end_frame, 7);
    }
}

#[test]
fn bridge_short_silence_and_filter_short_active() {
    let regions = vec![
        RawRegion {
            start_frame: 0,
            end_frame: 5,
            peak_linear: 0.5,
            peak_dbfs: linear_to_dbfs(0.5),
        },
        RawRegion {
            start_frame: 7,
            end_frame: 12,
            peak_linear: 0.8,
            peak_dbfs: linear_to_dbfs(0.8),
        },
        RawRegion {
            start_frame: 30,
            end_frame: 32,
            peak_linear: 0.4,
            peak_dbfs: linear_to_dbfs(0.4),
        },
    ];
    let (bridged, bridged_count) = bridge_short_silences(&regions, 4);
    assert_eq!(bridged_count, 1);
    assert_eq!(bridged.len(), 2);
    assert_eq!(bridged[0].start_frame, 0);
    assert_eq!(bridged[0].end_frame, 12);

    let (filtered, removed_count) = filter_short_actives(&bridged, 4);
    assert_eq!(removed_count, 1);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].end_frame, 12);
}

#[test]
fn padding_and_overlap_merge_policies() {
    let r = vec![
        RawRegion {
            start_frame: 1,
            end_frame: 5,
            peak_linear: 0.5,
            peak_dbfs: linear_to_dbfs(0.5),
        },
        RawRegion {
            start_frame: 8,
            end_frame: 12,
            peak_linear: 0.9,
            peak_dbfs: linear_to_dbfs(0.9),
        },
    ];
    let padded = apply_padding(&r, 15, 2, 2);
    assert_eq!(padded[0].start_frame, 0);
    assert_eq!(padded[0].end_frame, 7);
    assert_eq!(padded[1].start_frame, 6);
    assert_eq!(padded[1].end_frame, 14);

    let (merged, merged_cnt) = resolve_overlaps(&padded, OverlapMergePolicy::MergeAdjacent, 0);
    assert_eq!(merged_cnt, 1);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].0.start_frame, 0);
    assert_eq!(merged[0].0.end_frame, 14);
    assert_eq!(merged[0].1, 2);

    let (clamped, clamped_cnt) = resolve_overlaps(&padded, OverlapMergePolicy::ClampAtMidpoint, 0);
    assert_eq!(clamped_cnt, 0);
    assert_eq!(clamped.len(), 2);
    assert_eq!(clamped[0].0.end_frame, clamped[1].0.start_frame);

    let (separate, _) = resolve_overlaps(&padded, OverlapMergePolicy::KeepSeparate, 0);
    assert_eq!(separate.len(), 2);
    assert_eq!(separate[1].2, 1);
}

#[test]
fn fades_clamping_and_curve_values() {
    let (fi, fo) = compute_clamped_fades(10, 6, 6);
    assert_eq!(fi + fo, 10);
    assert_eq!(fi, 5);
    assert_eq!(fo, 5);
    assert_eq!(fade_gain_at(0, 10, FadeCurveShape::Linear, true), 0.0);
    assert_eq!(fade_gain_at(10, 10, FadeCurveShape::Linear, true), 1.0);
    assert_eq!(fade_gain_at(0, 10, FadeCurveShape::Linear, false), 1.0);
    assert_eq!(fade_gain_at(10, 10, FadeCurveShape::Linear, false), 0.0);
    let ep_mid = fade_gain_at(5, 10, FadeCurveShape::EqualPower, true);
    assert!((ep_mid - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
    assert_eq!(fade_gain_at(0, 0, FadeCurveShape::SCurve, true), 1.0);
}

#[test]
fn strip_silence_clip_full_pipeline_splits_and_reports_gaps() {
    let cfg = simple_config();
    let clip = sample_clip(7, 100, 30, 500);
    let mut samples = vec![0.0; 30];
    for s in samples.iter_mut().take(10).skip(4) {
        *s = 0.5;
    }
    for s in samples.iter_mut().take(26).skip(20) {
        *s = 0.8;
    }
    let result = strip_silence_clip(&clip, &samples, &cfg);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.source_clip_id, 7);
        assert_eq!(res.kept_clips.len(), 2);
        assert_eq!(res.kept_clips[0].timeline_start_frame, 102);
        assert_eq!(res.kept_clips[0].timeline_end_frame, 112);
        assert_eq!(res.kept_clips[0].source_offset_frame, 502);
        assert_eq!(res.kept_clips[1].timeline_start_frame, 118);
        assert_eq!(res.kept_clips[1].timeline_end_frame, 128);
        assert_eq!(res.kept_clips[1].source_offset_frame, 518);
        assert_eq!(res.total_kept_frames, 20);
        assert_eq!(res.total_removed_frames, 10);
        assert!((res.retention_ratio - (20.0 / 30.0)).abs() < 1e-9);
        assert_eq!(res.removed_silences.len(), 3);
    }
}

#[test]
fn batch_strip_and_rms_mode_and_error_paths() {
    let mut cfg = simple_config();
    cfg.detection_mode = DetectionMode::RmsWindow;
    cfg.rms_window_frames = 4;
    let c1 = sample_clip(1, 0, 20, 0);
    let c2 = sample_clip(2, 50, 20, 10);
    let mut s1 = vec![0.0; 20];
    let mut s2 = vec![0.0; 20];
    for s in s1.iter_mut().take(12).skip(4) {
        *s = 0.6;
    }
    for s in s2.iter_mut().take(15).skip(7) {
        *s = 0.7;
    }
    let report = strip_silence_batch(&[(c1.clone(), s1.clone()), (c2, s2)], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.total_input_clips, 2);
        assert_eq!(rep.total_input_frames, 40);
        assert_eq!(rep.processed_clip_ids.len(), 2);
        assert_eq!(rep.total_output_clips, 2);
        assert_eq!(rep.all_kept_clips[0].parent_clip_id, 1);
        assert_eq!(rep.all_kept_clips[1].parent_clip_id, 2);
    }

    let dup = strip_silence_batch(&[(c1.clone(), s1.clone()), (c1.clone(), s1)], &cfg);
    assert!(matches!(
        dup,
        Err(StripSilenceError::DuplicateClipId { clip_id: 1 })
    ));

    let empty = strip_silence_batch(&[], &cfg);
    assert!(matches!(empty, Err(StripSilenceError::EmptyBatch)));

    let mismatch = strip_silence_clip(&c1, &[0.0; 5], &cfg);
    assert!(matches!(
        mismatch,
        Err(StripSilenceError::EnvelopeLengthMismatch {
            clip_id: 1,
            expected_frames: 20,
            actual_frames: 5
        })
    ));

    let mut nan_samples = vec![0.0; 20];
    nan_samples[3] = f64::NAN;
    let nan_err = strip_silence_clip(&c1, &nan_samples, &cfg);
    assert!(matches!(
        nan_err,
        Err(StripSilenceError::InvalidSampleValue {
            clip_id: 1,
            frame_index: 3,
            ..
        })
    ));
}
