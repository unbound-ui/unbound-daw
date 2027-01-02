use super::*;

fn make_asset(id: &str, total_samples: u64) -> SourceAudioAsset {
    SourceAudioAsset {
        source_id: id.to_string(),
        original_rel_path: format!("Media/{}.wav", id),
        total_samples,
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        is_external_unmanaged: false,
    }
}

fn make_clip(
    id: &str,
    track: &str,
    source: &str,
    start: u64,
    len: u64,
    muted: bool,
) -> ClipUsageRef {
    ClipUsageRef {
        clip_id: id.to_string(),
        track_id: track.to_string(),
        source_id: source.to_string(),
        source_start_sample: start,
        source_length_samples: len,
        timeline_start_sample: 0,
        fade_in_samples: 0,
        fade_out_samples: 0,
        muted,
    }
}

#[test]
fn single_clip_trim_and_rewrite_integrity() {
    let assets = vec![make_asset("Vocals_01", 1_000_000)];
    let clips = vec![make_clip(
        "clip_a",
        "trk_1",
        "Vocals_01",
        200_000,
        100_000,
        false,
    )];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 24_000,
        post_handle_samples: 36_000,
        merge_gap_samples: 10_000,
        ..ConsolidateHandlePolicy::default()
    };

    let plan = match build_consolidate_trim_plan(&assets, &clips, &policy, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert_eq!(plan.windows.len(), 1);
    let win = &plan.windows[0];
    assert_eq!(win.trim_start_sample, 176_000);
    assert_eq!(win.trim_end_sample, 336_000);
    assert_eq!(win.total_samples(), 160_000);
    assert_eq!(
        win.consolidated_rel_path,
        "Audio/Consolidated/vocals_01_w001.wav"
    );

    assert_eq!(plan.rewrites.len(), 1);
    let rw = &plan.rewrites[0];
    assert_eq!(rw.new_start_sample, 24_000);
    assert_eq!(rw.pre_handle_available_samples, 24_000);
    assert_eq!(rw.post_handle_available_samples, 36_000);
    assert_eq!(rw.preserved_length_samples, 100_000);
    assert_eq!(plan.summary.saved_samples, 840_000);
    assert_eq!(plan.summary.saved_ratio_bps, 8_400);

    assert!(verify_rewrite_integrity(&assets, &clips, &plan).is_ok());
}

#[test]
fn overlapping_and_nearby_clips_merge_into_one_window() {
    let assets = vec![make_asset("Drums_Take", 2_000_000)];
    let clips = vec![
        make_clip("c1", "t1", "Drums_Take", 100_000, 100_000, false),
        make_clip("c2", "t1", "Drums_Take", 250_000, 100_000, false),
        make_clip("c3", "t2", "Drums_Take", 900_000, 50_000, false),
    ];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 20_000,
        post_handle_samples: 20_000,
        merge_gap_samples: 15_000,
        ..ConsolidateHandlePolicy::default()
    };

    let plan = match build_consolidate_trim_plan(&assets, &clips, &policy, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert_eq!(plan.windows.len(), 2);
    assert_eq!(plan.windows[0].trim_start_sample, 80_000);
    assert_eq!(plan.windows[0].trim_end_sample, 370_000);
    assert_eq!(plan.windows[0].member_clip_ids, vec!["c1", "c2"]);
    assert_eq!(plan.windows[1].trim_start_sample, 880_000);
    assert_eq!(plan.windows[1].trim_end_sample, 970_000);
    assert_eq!(plan.windows[1].member_clip_ids, vec!["c3"]);
    assert!(verify_rewrite_integrity(&assets, &clips, &plan).is_ok());
}

#[test]
fn muted_clips_excluded_when_flag_false_and_orphans_reported() {
    let assets = vec![make_asset("Used", 500_000), make_asset("Unused", 300_000)];
    let clips = vec![
        make_clip("active", "t1", "Used", 50_000, 50_000, false),
        make_clip("muted", "t1", "Unused", 10_000, 20_000, true),
    ];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 10_000,
        post_handle_samples: 10_000,
        merge_gap_samples: 0,
        ..ConsolidateHandlePolicy::default()
    };

    let plan = match build_consolidate_trim_plan(&assets, &clips, &policy, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert_eq!(plan.summary.skipped_muted_clips, 1);
    assert_eq!(plan.orphan_source_ids, vec!["Unused".to_string()]);
    assert_eq!(plan.windows.len(), 1);
    assert_eq!(plan.rewrites.len(), 1);
    assert!(verify_rewrite_integrity(&assets, &clips, &plan).is_ok());
}

#[test]
fn handle_clamping_to_asset_bounds_works() {
    let assets = vec![make_asset("Short", 100_000)];
    let clips = vec![make_clip("c1", "t1", "Short", 5_000, 90_000, false)];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 20_000,
        post_handle_samples: 20_000,
        clamp_handles_to_asset_bounds: true,
        ..ConsolidateHandlePolicy::default()
    };

    let plan = match build_consolidate_trim_plan(&assets, &clips, &policy, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert_eq!(plan.windows[0].trim_start_sample, 0);
    assert_eq!(plan.windows[0].trim_end_sample, 100_000);
    assert_eq!(plan.rewrites[0].pre_handle_available_samples, 5_000);
    assert_eq!(plan.rewrites[0].post_handle_available_samples, 5_000);
    assert_eq!(plan.summary.saved_samples, 0);
    assert_eq!(plan.summary.saved_ratio_bps, 0);
    assert!(verify_rewrite_integrity(&assets, &clips, &plan).is_ok());
}

#[test]
fn unclamped_handles_out_of_bounds_returns_error() {
    let assets = vec![make_asset("Short", 100_000)];
    let clips = vec![make_clip("c1", "t1", "Short", 5_000, 90_000, false)];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 20_000,
        post_handle_samples: 20_000,
        clamp_handles_to_asset_bounds: false,
        ..ConsolidateHandlePolicy::default()
    };

    let err = build_consolidate_trim_plan(&assets, &clips, &policy, false);
    assert!(matches!(
        err,
        Err(ConsolidateTrimError::ClipOutOfBounds { .. })
    ));
}

#[test]
fn invalid_policy_and_missing_source_and_duplicates_rejected() {
    let bad_policy = ConsolidateHandlePolicy {
        target_pool_dir: "../escape".to_string(),
        ..ConsolidateHandlePolicy::default()
    };
    assert!(matches!(
        bad_policy.validate(),
        Err(ConsolidateTrimError::InvalidPolicy(_))
    ));

    let policy = ConsolidateHandlePolicy::default();
    let assets = vec![make_asset("A", 100_000)];
    let missing_clip = vec![make_clip("c1", "t1", "B", 0, 10_000, false)];
    assert!(matches!(
        build_consolidate_trim_plan(&assets, &missing_clip, &policy, false),
        Err(ConsolidateTrimError::MissingSource { .. })
    ));

    let dup_assets = vec![make_asset("A", 100_000), make_asset("A", 200_000)];
    assert!(matches!(
        build_consolidate_trim_plan(&dup_assets, &[], &policy, false),
        Err(ConsolidateTrimError::DuplicateSourceId(_))
    ));

    let dup_clips = vec![
        make_clip("c1", "t1", "A", 0, 10_000, false),
        make_clip("c1", "t2", "A", 20_000, 10_000, false),
    ];
    assert!(matches!(
        build_consolidate_trim_plan(&assets, &dup_clips, &policy, false),
        Err(ConsolidateTrimError::DuplicateClipId(_))
    ));
}

#[test]
fn verify_rewrite_integrity_detects_tampering() {
    let assets = vec![make_asset("Base", 500_000)];
    let clips = vec![make_clip("c1", "t1", "Base", 100_000, 50_000, false)];
    let policy = ConsolidateHandlePolicy {
        pre_handle_samples: 10_000,
        post_handle_samples: 10_000,
        ..ConsolidateHandlePolicy::default()
    };

    let mut plan = match build_consolidate_trim_plan(&assets, &clips, &policy, false) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    plan.rewrites[0].new_start_sample = 9_999;

    assert!(matches!(
        verify_rewrite_integrity(&assets, &clips, &plan),
        Err(ConsolidateTrimError::RewriteIntegrityViolation(_))
    ));
}

#[test]
fn chinese_error_messages_and_savings_bps_edge_cases() {
    assert_eq!(compute_savings_ratio_bps(0, 0), 0);
    assert_eq!(compute_savings_ratio_bps(100, 150), 0);
    assert_eq!(compute_savings_ratio_bps(100, 25), 7_500);
    assert_eq!(compute_savings_ratio_bps(100, 0), 10_000);

    let err = ConsolidateTrimError::InvalidPolicy("测试错误".to_string());
    let msg = format!("{}", err);
    assert!(msg.contains("整理余量策略无效"));
}
