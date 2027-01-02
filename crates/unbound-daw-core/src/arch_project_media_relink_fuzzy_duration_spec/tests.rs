use super::*;

fn sample_fp(bins: Vec<u16>, zcr: u16, crest: u16) -> WaveformFingerprint {
    match build_waveform_fingerprint(bins, zcr, crest) {
        Ok(fp) => fp,
        Err(err) => {
            assert!(false, "构造测试波形指纹失败：{}", err);
            WaveformFingerprint {
                bins: Vec::new(),
                zero_crossing_rate_permille: 0,
                crest_factor_permille: 0,
                fnv64_digest: 0,
            }
        }
    }
}

fn sample_missing(
    id: &str,
    name: &str,
    duration_samples: u64,
    sr: u32,
    ch: u16,
    fp: Option<WaveformFingerprint>,
) -> MissingMediaRef {
    MissingMediaRef {
        media_id: id.to_string(),
        target_file_name: name.to_string(),
        original_path: format!("/old/project/media/{}", name),
        duration_samples,
        sample_rate_hz: sr,
        channel_count: ch,
        target_file_size_bytes: Some(1_000_000),
        waveform_fingerprint: fp,
    }
}

fn sample_candidate(
    id: &str,
    name: &str,
    duration_samples: u64,
    sr: u32,
    ch: u16,
    size: u64,
    fp: Option<WaveformFingerprint>,
) -> CandidateMediaFile {
    CandidateMediaFile {
        candidate_id: id.to_string(),
        file_name: name.to_string(),
        resolved_path: format!("/new/archive/{}", name),
        duration_samples,
        sample_rate_hz: sr,
        channel_count: ch,
        file_size_bytes: size,
        waveform_fingerprint: fp,
    }
}

#[test]
fn test_exact_match_auto_relink() {
    let fp = sample_fp(vec![100, 450, 900, 300, 120], 220, 650);
    let missing = sample_missing("m1", "kick_main.wav", 48_000, 48_000, 2, Some(fp.clone()));
    let candidate = sample_candidate(
        "c1",
        "kick_main.wav",
        48_000,
        48_000,
        2,
        1_000_000,
        Some(fp),
    );
    let config = RelinkRuleConfig::default();

    let res = resolve_missing_media(&missing, &[candidate], &config);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.auto_relink_candidate_id.as_deref(), Some("c1"));
        assert!(!plan.requires_manual_review);
        assert!(!plan.ambiguous_tie);
        assert_eq!(plan.candidates.len(), 1);
        assert_eq!(plan.candidates[0].total_score_permille, 1000);
        assert_eq!(plan.candidates[0].confidence, RelinkConfidenceBand::Exact);
        assert_eq!(plan.candidates[0].confidence.label_zh(), "精确匹配");
    }
}

#[test]
fn test_fuzzy_duration_within_tolerance() {
    let fp_a = sample_fp(vec![100, 500, 880, 310, 120], 220, 640);
    let fp_b = sample_fp(vec![105, 490, 870, 305, 118], 225, 635);
    let missing = sample_missing("m2", "snare_take1.wav", 48_000, 48_000, 2, Some(fp_a));
    let candidate = sample_candidate(
        "c2",
        "snare_take1_copy.wav",
        50_400,
        48_000,
        2,
        1_020_000,
        Some(fp_b),
    );
    let config = RelinkRuleConfig::default();

    let score = score_candidate(&missing, &candidate, &config);
    assert!(score.is_ok());
    if let Ok(Some(item)) = score {
        assert_eq!(item.duration_delta_ms, 50);
        assert!(item.duration_score_permille >= 750);
        assert!(item.waveform_score_permille.is_some());
        assert!(item.total_score_permille >= 700);
        assert!(
            item.diagnostics
                .iter()
                .any(|d| d.dimension == MatchDimension::Duration)
        );
    } else {
        assert!(false, "模糊时长范围内的候选应被保留");
    }
}

#[test]
fn test_duration_exceeds_tolerance_rejected() {
    let missing = sample_missing("m3", "loop.wav", 48_000, 48_000, 2, None);
    let candidate = sample_candidate("c3", "loop.wav", 96_000, 48_000, 2, 1_000_000, None);
    let config = RelinkRuleConfig::default();

    let score = score_candidate(&missing, &candidate, &config);
    assert!(matches!(score, Ok(None)));
}

#[test]
fn test_waveform_mismatch_rejected() {
    let fp_a = sample_fp(vec![900, 900, 100, 100, 900], 100, 500);
    let fp_b = sample_fp(vec![100, 100, 900, 900, 100], 850, 900);
    let missing = sample_missing("m4", "vocal.wav", 96_000, 48_000, 1, Some(fp_a));
    let candidate = sample_candidate("c4", "vocal.wav", 96_000, 48_000, 1, 1_000_000, Some(fp_b));
    let config = RelinkRuleConfig::default();

    let score = score_candidate(&missing, &candidate, &config);
    assert!(matches!(score, Ok(None)));
}

#[test]
fn test_waveform_resample_different_bin_counts() {
    let fp_a = sample_fp(vec![200, 400, 600, 800, 600, 400], 300, 500);
    let fp_b = sample_fp(vec![300, 700, 500], 305, 505);
    let sim = compute_waveform_similarity(&fp_a, &fp_b);
    assert!(sim.is_ok());
    if let Ok(value) = sim {
        assert!(value >= 950, "重采样相似度应较高，实际为 {}", value);
    }
}

#[test]
fn test_channel_and_sample_rate_policy() {
    let missing = sample_missing("m5", "bass.wav", 48_000, 48_000, 2, None);
    let cand_ch = sample_candidate("c_ch", "bass.wav", 48_000, 48_000, 1, 1_000_000, None);
    let cand_sr = sample_candidate("c_sr", "bass.wav", 44_100, 44_100, 2, 1_000_000, None);

    let default_cfg = RelinkRuleConfig::default();
    assert!(matches!(
        score_candidate(&missing, &cand_ch, &default_cfg),
        Ok(None)
    ));
    assert!(matches!(
        score_candidate(&missing, &cand_sr, &default_cfg),
        Ok(Some(_))
    ));

    let strict_cfg = RelinkRuleConfig {
        allow_sample_rate_mismatch: false,
        allow_channel_mismatch: true,
        ..RelinkRuleConfig::default()
    };
    assert!(matches!(
        score_candidate(&missing, &cand_ch, &strict_cfg),
        Ok(Some(_))
    ));
    assert!(matches!(
        score_candidate(&missing, &cand_sr, &strict_cfg),
        Ok(None)
    ));
}

#[test]
fn test_ambiguous_tie_requires_manual_review() {
    let fp = sample_fp(vec![200, 600, 800, 400], 250, 600);
    let missing = sample_missing("m6", "synth.wav", 48_000, 48_000, 2, Some(fp.clone()));
    let c1 = sample_candidate(
        "c_a",
        "synth_1.wav",
        48_000,
        48_000,
        2,
        1_000_000,
        Some(fp.clone()),
    );
    let c2 = sample_candidate("c_b", "synth_2.wav", 48_000, 48_000, 2, 1_000_000, Some(fp));
    let config = RelinkRuleConfig::default();

    let res = resolve_missing_media(&missing, &[c1, c2], &config);
    assert!(res.is_ok());
    if let Ok(resolved) = res {
        assert!(resolved.ambiguous_tie);
        assert!(resolved.requires_manual_review);
        assert_eq!(resolved.auto_relink_candidate_id, None);
        assert_eq!(resolved.candidates.len(), 2);
    }
}

#[test]
fn test_batch_plan_prevents_duplicate_auto_claim() {
    let fp = sample_fp(vec![300, 700, 500, 200], 180, 550);
    let m1 = sample_missing("m1", "hit.wav", 48_000, 48_000, 2, Some(fp.clone()));
    let m2 = sample_missing("m2", "hit.wav", 48_000, 48_000, 2, Some(fp.clone()));
    let m3 = sample_missing("m3", "unmatched.wav", 240_000, 48_000, 2, None);
    let c1 = sample_candidate("shared", "hit.wav", 48_000, 48_000, 2, 1_000_000, Some(fp));
    let config = RelinkRuleConfig::default();

    let plan_res = plan_batch_relink(&[m2, m3, m1], &[c1], &config);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.auto_relink_count, 1);
        assert_eq!(plan.manual_review_count, 2);
        assert_eq!(plan.unmatched_count, 1);
        assert!(plan.used_candidate_ids.contains("shared"));
        let report = format_resolution_report(&plan);
        assert!(report.contains("批量重链接计划"));
        assert!(report.contains("已被其他素材自动占用"));
    }
}

#[test]
fn test_validation_errors_in_chinese() {
    let mut bad_cfg = RelinkRuleConfig::default();
    bad_cfg.weights.duration_weight = 100;
    let err = validate_config(&bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("评分权重之和必须等于 1000"));
    }

    let mut bad_fp = sample_fp(vec![10, 20], 100, 200);
    bad_fp.fnv64_digest = bad_fp.fnv64_digest.wrapping_add(1);
    let fp_err = validate_fingerprint(&bad_fp);
    assert!(fp_err.is_err());
    if let Err(e) = fp_err {
        assert!(e.to_string().contains("摘要与分箱内容不一致"));
    }

    let bad_ref = sample_missing("", "a.wav", 48_000, 48_000, 2, None);
    assert!(validate_missing_ref(&bad_ref).is_err());

    let bad_cand = sample_candidate("c1", "", 48_000, 48_000, 2, 100, None);
    assert!(validate_candidate(&bad_cand).is_err());

    assert_eq!(MatchDimension::Waveform.label_zh(), "波形指纹");
    assert_eq!(duration_ms(48_000, 0).is_err(), true);
    let file_score = compute_filename_similarity("guitar_lead.wav", "guitar_lead.wav");
    assert_eq!(file_score, 1000);
    let partial_score = compute_filename_similarity("guitar_lead.wav", "guitar_read.flac");
    assert!(partial_score > 600 && partial_score < 1000);
}
