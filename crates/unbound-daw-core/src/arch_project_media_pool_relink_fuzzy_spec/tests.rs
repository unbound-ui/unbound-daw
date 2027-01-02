use std::collections::BTreeSet;

use super::{
    AmbiguityReason, AssetPriorityTier, AssetResolutionOutcome, AudioContainerFormat,
    AutoRelinkBlockReason, CandidateMediaFile, ContentHash256, Head64KbFingerprint, MatchTier,
    MediaPoolRelinkEngine, MissingMediaAsset, OfflinePlaceholderContract, OfflinePlaceholderMode,
    PlaceholderState, QueueItemStatus, RelinkPolicyConfig, RelinkScoringWeights, RelinkSpecError,
    RelinkThresholds, is_channel_layout_compatible, score_channel_count_bps,
    score_filename_similarity_bps, score_frame_length_bps, score_path_context_similarity_bps,
    score_sample_rate_bps,
};

fn make_hash(seed: u8) -> ContentHash256 {
    let mut bytes = [0u8; 32];
    let mut i = 0usize;
    while i < 32 {
        bytes[i] = seed.wrapping_add((i as u8).wrapping_mul(7));
        i += 1;
    }
    ContentHash256::new(bytes)
}

fn make_head_fp(seed: u8, rms_x10: i16) -> Head64KbFingerprint {
    let mut buckets = [0u16; 16];
    let mut i = 0usize;
    while i < 16 {
        buckets[i] = u16::from(seed)
            .wrapping_mul(100)
            .wrapping_add(i as u16 * 17);
        i += 1;
    }
    Head64KbFingerprint {
        window_bytes: Head64KbFingerprint::standard_window_bytes(),
        digest: make_hash(seed),
        rolling_buckets: buckets,
        pcm_lead_rms_dbfs_x10: rms_x10,
    }
}

fn make_missing(
    id: &str,
    path: &str,
    name: &str,
    sr: u32,
    ch: u16,
    frames: u64,
    hash_seed: Option<u8>,
    fp_seed: u8,
    tier: AssetPriorityTier,
) -> MissingMediaAsset {
    MissingMediaAsset {
        asset_id: id.to_string(),
        original_relative_path: path.to_string(),
        file_name: name.to_string(),
        format: AudioContainerFormat::Wav,
        sample_rate_hz: sr,
        channels: ch,
        frame_count: frames,
        full_content_hash: hash_seed.map(make_hash),
        head_64kb: make_head_fp(fp_seed, -180),
        referenced_clip_ids: ["clip_01", "clip_02"]
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        priority_tier: tier,
    }
}

fn make_cand(
    id: &str,
    path: &str,
    name: &str,
    sr: u32,
    ch: u16,
    frames: u64,
    hash_seed: Option<u8>,
    fp_seed: u8,
) -> CandidateMediaFile {
    CandidateMediaFile {
        candidate_id: id.to_string(),
        resolved_path: path.to_string(),
        file_name: name.to_string(),
        format: AudioContainerFormat::Wav,
        sample_rate_hz: sr,
        channels: ch,
        frame_count: frames,
        full_content_hash: hash_seed.map(make_hash),
        head_64kb: make_head_fp(fp_seed, -180),
        is_readable: true,
    }
}

#[test]
fn policy_config_validation_rejects_bad_weights_thresholds_and_contract() {
    assert!(RelinkPolicyConfig::recommended_default().validate().is_ok());

    let mut bad_w = RelinkScoringWeights::recommended_default();
    bad_w.filename_similarity_bps = 1_500;
    let err_w = bad_w.validate();
    assert!(matches!(
        err_w,
        Err(RelinkSpecError::InvalidWeightSum(9_500, 10_000))
    ));
    if let Err(e) = err_w {
        assert!(format!("{}", e).contains("基点"));
    }

    let mut bad_t = RelinkThresholds::recommended_default();
    bad_t.auto_relink_min_confidence_bps = 5_000;
    bad_t.ambiguity_queue_min_confidence_bps = 6_000;
    assert!(matches!(
        bad_t.validate(),
        Err(RelinkSpecError::InvalidThresholdOrdering(5_000, 6_000))
    ));

    let mut bad_c = OfflinePlaceholderContract::recommended_default();
    bad_c.preserve_original_clip_bounds = false;
    assert!(matches!(
        bad_c.validate(),
        Err(RelinkSpecError::InvalidPlaceholderContract(_))
    ));
    bad_c.preserve_original_clip_bounds = true;
    bad_c.preserve_original_metadata_on_save = false;
    assert!(matches!(
        bad_c.validate(),
        Err(RelinkSpecError::InvalidPlaceholderContract(_))
    ));
}

#[test]
fn dimension_scoring_functions_behave_monotonically() {
    assert_eq!(
        score_filename_similarity_bps("Lead_Vocal_Take03.wav", "lead_vocal_take03.wav"),
        10_000
    );
    let near = score_filename_similarity_bps("Lead_Vocal_Take03.wav", "Lead_Vocal_Take04.wav");
    let far = score_filename_similarity_bps("Lead_Vocal_Take03.wav", "Kick_Sub_808.wav");
    assert!(near > 8_000 && near > far);

    assert_eq!(
        score_frame_length_bps(480_000, 48_000, 480_000, 48_000, 64),
        10_000
    );
    let tol = score_frame_length_bps(480_000, 48_000, 480_032, 48_000, 64);
    assert!(tol >= 9_000 && tol < 10_000);
    assert_eq!(
        score_frame_length_bps(480_000, 48_000, 441_000, 44_100, 64),
        9_200
    );
    assert_eq!(
        score_frame_length_bps(480_000, 48_000, 240_000, 48_000, 64),
        0
    );

    assert_eq!(score_sample_rate_bps(48_000, 48_000), 10_000);
    assert_eq!(score_sample_rate_bps(48_000, 96_000), 7_000);
    assert_eq!(score_sample_rate_bps(48_000, 44_100), 4_500);

    assert_eq!(score_channel_count_bps(2, 2), 10_000);
    assert_eq!(score_channel_count_bps(1, 2), 5_000);
    assert_eq!(score_channel_count_bps(2, 6), 0);
    assert!(is_channel_layout_compatible(2, 2));
    assert!(!is_channel_layout_compatible(1, 2));

    let path_sim = score_path_context_similarity_bps(
        "Audio/Stems/Vocals/Lead_01.wav",
        "Backup/Audio/Stems/Vocals/Lead_01_copy.wav",
    );
    assert!(path_sim >= 7_000);
}

#[test]
fn head_64kb_fingerprint_exact_and_rolling_similarity() {
    let fp_a = make_head_fp(11, -140);
    assert_eq!(fp_a.similarity_bps(&make_head_fp(11, -140)), 10_000);

    let mut fp_shifted = fp_a;
    fp_shifted.digest = make_hash(99);
    fp_shifted.rolling_buckets[0] = fp_shifted.rolling_buckets[0].wrapping_add(8);
    let sim = fp_a.similarity_bps(&fp_shifted);
    assert!(sim >= 8_500 && sim <= 9_200);
    assert!(fp_a.similarity_bps(&make_head_fp(200, -400)) < 3_000);
}

#[test]
fn exact_hash_single_and_duplicate_copies_routing() {
    let Ok(mut eng) = MediaPoolRelinkEngine::new(RelinkPolicyConfig::recommended_default()) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(
        eng.register_missing_asset(make_missing(
            "asset_v1",
            "Audio/Vocals/Lead.wav",
            "Lead.wav",
            48_000,
            2,
            480_000,
            Some(42),
            42,
            AssetPriorityTier::CriticalMasterStem,
        ))
        .is_ok()
    );
    assert!(
        eng.register_missing_asset(make_missing(
            "asset_d1",
            "Audio/Drums/OH.wav",
            "OH.wav",
            48_000,
            2,
            960_000,
            Some(77),
            77,
            AssetPriorityTier::PrimaryTrack,
        ))
        .is_ok()
    );
    assert!(
        eng.register_candidate_file(make_cand(
            "cand_v1",
            "Archive/Renamed.wav",
            "Renamed.wav",
            48_000,
            2,
            480_000,
            Some(42),
            42,
        ))
        .is_ok()
    );
    assert!(
        eng.register_candidate_file(make_cand(
            "cand_d1_a",
            "DriveA/Audio/Drums/OH.wav",
            "OH.wav",
            48_000,
            2,
            960_000,
            Some(77),
            77,
        ))
        .is_ok()
    );
    assert!(
        eng.register_candidate_file(make_cand(
            "cand_d1_b",
            "DriveB/Backup/OH.wav",
            "OH.wav",
            48_000,
            2,
            960_000,
            Some(77),
            77,
        ))
        .is_ok()
    );

    let Ok(report) = eng.execute_relink_pass() else {
        assert!(false, "执行重链接扫描失败");
        return;
    };
    assert_eq!(report.exact_hash_relinked_count, 1);
    assert_eq!(report.manual_review_queued_count, 1);
    assert_eq!(report.active_placeholder_count, 1);
    assert!(matches!(
        report.outcomes.get("asset_v1"),
        Some(AssetResolutionOutcome::AutoRelinked {
            match_tier: MatchTier::ExactContentHash,
            confidence_bps: 10_000,
            ..
        })
    ));
    let Some(item) = eng.ambiguity_queue().get("asset_d1") else {
        assert!(false, "缺少多副本歧义条目");
        return;
    };
    assert_eq!(item.reason, AmbiguityReason::MultipleExactHashCopies);
    assert_eq!(item.status, QueueItemStatus::PendingReview);
}

#[test]
fn fuzzy_auto_relink_vs_close_runner_up_and_compatibility_blocks() {
    let missing_bass = make_missing(
        "asset_bass",
        "Audio/Bass/DI_Bass.wav",
        "DI_Bass.wav",
        48_000,
        1,
        512_000,
        None,
        55,
        AssetPriorityTier::PrimaryTrack,
    );
    let strong = make_cand(
        "cand_strong",
        "Pool/Audio/Bass/DI_Bass_v2.wav",
        "DI_Bass_v2.wav",
        48_000,
        1,
        512_000,
        None,
        55,
    );
    let twin = make_cand(
        "cand_twin",
        "Pool/Audio/Bass/DI_Bass_v3.wav",
        "DI_Bass_v3.wav",
        48_000,
        1,
        512_000,
        None,
        55,
    );

    let Ok(mut eng1) = MediaPoolRelinkEngine::new(RelinkPolicyConfig::recommended_default()) else {
        assert!(false, "引擎初始化失败");
        return;
    };
    assert!(eng1.register_missing_asset(missing_bass.clone()).is_ok());
    assert!(eng1.register_candidate_file(strong.clone()).is_ok());
    let Ok(r1) = eng1.execute_relink_pass() else {
        assert!(false, "模糊扫描失败");
        return;
    };
    assert_eq!(r1.fuzzy_auto_relinked_count, 1);

    let Ok(mut eng2) = MediaPoolRelinkEngine::new(RelinkPolicyConfig::recommended_default()) else {
        assert!(false, "引擎初始化失败");
        return;
    };
    assert!(eng2.register_missing_asset(missing_bass).is_ok());
    assert!(eng2.register_candidate_file(strong).is_ok());
    assert!(eng2.register_candidate_file(twin).is_ok());
    let Ok(r2) = eng2.execute_relink_pass() else {
        assert!(false, "歧义扫描失败");
        return;
    };
    assert!(matches!(
        r2.outcomes.get("asset_bass"),
        Some(AssetResolutionOutcome::QueuedForManualReview {
            reason: AmbiguityReason::TopCandidatesTooClose,
            placeholder_active: true,
            ..
        })
    ));

    let missing_piano = make_missing(
        "asset_piano",
        "Audio/Keys/Piano.wav",
        "Piano.wav",
        48_000,
        2,
        720_000,
        None,
        33,
        AssetPriorityTier::CriticalMasterStem,
    );
    let sr_mismatch = make_cand(
        "cand_piano_96k",
        "Audio/Keys/Piano.wav",
        "Piano.wav",
        96_000,
        2,
        1_440_000,
        None,
        33,
    );
    let eval = eng2.evaluate_candidate_for_asset(&missing_piano, &sr_mismatch);
    assert!(eval.requires_runtime_resampling);
    assert!(
        eval.hard_blocks
            .contains(&AutoRelinkBlockReason::SampleRateRequiresResample)
    );

    let Ok(mut eng3) = MediaPoolRelinkEngine::new(RelinkPolicyConfig::recommended_default()) else {
        assert!(false, "引擎初始化失败");
        return;
    };
    assert!(eng3.register_missing_asset(missing_piano).is_ok());
    assert!(eng3.register_candidate_file(sr_mismatch).is_ok());
    let Ok(r3) = eng3.execute_relink_pass() else {
        assert!(false, "兼容性扫描失败");
        return;
    };
    assert!(matches!(
        r3.outcomes.get("asset_piano"),
        Some(AssetResolutionOutcome::QueuedForManualReview {
            reason: AmbiguityReason::HardCompatibilityWarning,
            ..
        })
    ));
}

#[test]
fn offline_placeholder_zero_fill_crash_guard_and_hot_swap_lifecycle() {
    let Ok(mut eng) = MediaPoolRelinkEngine::new(RelinkPolicyConfig::recommended_default()) else {
        assert!(false, "引擎初始化失败");
        return;
    };
    assert!(
        eng.register_missing_asset(make_missing(
            "asset_fx",
            "Audio/FX/Riser.wav",
            "Riser.wav",
            48_000,
            2,
            240_000,
            None,
            88,
            AssetPriorityTier::AuxiliaryBus,
        ))
        .is_ok()
    );
    assert!(
        eng.register_candidate_file(make_cand(
            "cand_a",
            "Pool/FX/Riser_A.wav",
            "Riser_A.wav",
            48_000,
            2,
            240_000,
            None,
            88,
        ))
        .is_ok()
    );
    assert!(
        eng.register_candidate_file(make_cand(
            "cand_b",
            "Pool/FX/Riser_B.wav",
            "Riser_B.wav",
            48_000,
            2,
            240_000,
            None,
            88,
        ))
        .is_ok()
    );
    assert!(eng.execute_relink_pass().is_ok());

    let mut dirty = vec![f32::NAN; 512];
    dirty[0] = f32::INFINITY;
    dirty[1] = -99.5_f32;
    let Ok(res) = eng.render_placeholder_block("asset_fx", &mut dirty, 2, 128) else {
        assert!(false, "离线占位渲染失败");
        return;
    };
    assert_eq!(res.samples_zeroed, 256);
    assert_eq!(res.peak_abs_sample, 0.0_f32);
    assert!(
        dirty
            .iter()
            .take(256)
            .all(|s| *s == 0.0_f32 && s.is_finite())
    );

    let mut tiny = vec![0.0_f32; 10];
    assert!(matches!(
        eng.render_placeholder_block("asset_fx", &mut tiny, 2, 128),
        Err(RelinkSpecError::RenderBufferTooSmall(256, 10))
    ));
    assert!(matches!(
        eng.render_placeholder_block("asset_fx", &mut dirty, 0, 128),
        Err(RelinkSpecError::InvalidRenderDimensions(0, 128))
    ));

    assert!(
        eng.resolve_ambiguity_with_candidate(
            "asset_fx",
            "cand_a",
            Some(String::from("人工试听确认版本一致")),
        )
        .is_ok()
    );
    if let Some(ph) = eng.placeholder("asset_fx") {
        assert!(matches!(
            ph.state,
            PlaceholderState::PendingHotSwap {
                remaining_crossfade_frames: 128,
                ..
            }
        ));
    }
    let Ok(swap) = eng.render_placeholder_block("asset_fx", &mut dirty, 2, 128) else {
        assert!(false, "热切换淡变渲染失败");
        return;
    };
    assert!(swap.hot_swap_completed);
    assert_eq!(eng.active_placeholder_count(), 0);
    assert!(eng.verify_project_save_safety_invariants().is_ok());
}

#[test]
fn manual_keep_offline_fallback_and_order_determinism() {
    let mut cfg = RelinkPolicyConfig::recommended_default();
    cfg.placeholder_contract.mode = OfflinePlaceholderMode::BypassClipWithTimelineGuard;
    let Ok(mut eng) = MediaPoolRelinkEngine::new(cfg) else {
        assert!(false, "引擎初始化失败");
        return;
    };

    let m1 = make_missing(
        "asset_orphan",
        "Audio/Cello.wav",
        "Cello.wav",
        48_000,
        1,
        1_200_000,
        None,
        12,
        AssetPriorityTier::UnusedPoolEntry,
    );
    let m2 = make_missing(
        "asset_gtr",
        "Audio/Gtr/Rhythm.wav",
        "Rhythm.wav",
        48_000,
        2,
        360_000,
        None,
        66,
        AssetPriorityTier::CriticalMasterStem,
    );
    let c1 = make_cand(
        "cand_g1",
        "Pool/Gtr/Rhythm_1.wav",
        "Rhythm_1.wav",
        48_000,
        2,
        360_000,
        None,
        66,
    );
    let c2 = make_cand(
        "cand_g2",
        "Pool/Gtr/Rhythm_2.wav",
        "Rhythm_2.wav",
        48_000,
        2,
        360_000,
        None,
        66,
    );

    assert!(eng.register_missing_asset(m1.clone()).is_ok());
    assert!(eng.register_missing_asset(m2.clone()).is_ok());
    assert!(eng.register_candidate_file(c1.clone()).is_ok());
    assert!(eng.register_candidate_file(c2.clone()).is_ok());

    let Ok(rep) = eng.execute_relink_pass() else {
        assert!(false, "扫描失败");
        return;
    };
    assert_eq!(rep.offline_placeholder_fallback_count, 1);
    assert_eq!(rep.manual_review_queued_count, 1);
    assert_eq!(eng.ambiguity_queue().pending_items_sorted().len(), 1);

    assert!(
        eng.resolve_ambiguity_keep_offline("asset_gtr", Some(String::from("母带在归档硬盘")))
            .is_ok()
    );
    assert_eq!(eng.ambiguity_queue().pending_count(), 0);
    assert_eq!(eng.ambiguity_queue().resolved_count(), 1);
    assert!(eng.verify_project_save_safety_invariants().is_ok());
    assert!(eng.audit_log().len() >= 3);

    let Ok(mut rev) = MediaPoolRelinkEngine::new(cfg) else {
        assert!(false, "反向引擎初始化失败");
        return;
    };
    assert!(rev.register_missing_asset(m2).is_ok());
    assert!(rev.register_missing_asset(m1).is_ok());
    assert!(rev.register_candidate_file(c2).is_ok());
    assert!(rev.register_candidate_file(c1).is_ok());
    let Ok(rep_rev) = rev.execute_relink_pass() else {
        assert!(false, "反向扫描失败");
        return;
    };
    assert_eq!(rep.outcomes, rep_rev.outcomes);
    let _empty_set: BTreeSet<String> = BTreeSet::new();
}
