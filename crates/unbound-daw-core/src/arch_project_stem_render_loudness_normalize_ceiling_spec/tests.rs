use super::*;

fn sample_stem(
    stem_id: &str,
    group_id: Option<&str>,
    integrated_lufs: f64,
    true_peak_dbtp: f64,
    duration_frames: u64,
) -> StemRenderInput {
    StemRenderInput {
        stem_id: stem_id.to_string(),
        display_name: format!("轨道-{stem_id}"),
        group_id: group_id.map(str::to_string),
        channel_count: 2,
        sample_rate_hz: 48_000,
        duration_frames,
        integrated_lufs,
        true_peak_dbtp,
        loudness_range_lu: 6.5,
        explicit_bypass: false,
    }
}

#[test]
fn db_and_linear_roundtrip_and_energy_sum() {
    let linear = db_to_linear(-6.0);
    assert!((linear - 0.501_187).abs() < 1e-4);
    assert!((linear_to_db(linear) + 6.0).abs() < 1e-4);
    assert_eq!(db_to_linear(-180.0), 0.0);
    assert_eq!(linear_to_db(0.0), -150.0);

    let sum_eq = sum_energy_lufs(&[-20.0, -20.0]);
    match sum_eq {
        Some(v) => assert!((v - (-16.989_7)).abs() < 1e-2),
        None => assert!(false),
    }

    let avg_eq = average_energy_lufs(&[-20.0, -20.0]);
    match avg_eq {
        Some(v) => assert!((v - (-20.0)).abs() < 1e-4),
        None => assert!(false),
    }
}

#[test]
fn silence_skip_thresholds_and_bypass() {
    let policy = StemNormalizePolicy::default_streaming_policy();
    let s_loud = sample_stem("quiet_lufs", None, -62.0, -30.0, 48_000);
    let s_peak = sample_stem("quiet_peak", None, -45.0, -56.0, 48_000);
    let s_zero = sample_stem("zero_len", None, -18.0, -4.0, 0);
    let mut s_bypass = sample_stem("bypassed", None, -18.0, -4.0, 48_000);
    s_bypass.explicit_bypass = true;

    let manifest = plan_batch_stem_normalization(&[s_loud, s_peak, s_zero, s_bypass], &policy);
    let manifest = match manifest {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "规划失败：{e}");
            return;
        }
    };
    assert_eq!(manifest.processed_count, 0);
    assert_eq!(manifest.skipped_count, 4);
    assert_eq!(
        manifest.entries["quiet_lufs"].skip_decision,
        SilenceSkipDecision::SkippedBelowLoudnessThreshold
    );
    assert_eq!(
        manifest.entries["quiet_peak"].skip_decision,
        SilenceSkipDecision::SkippedBelowPeakThreshold
    );
    assert_eq!(
        manifest.entries["zero_len"].skip_decision,
        SilenceSkipDecision::SkippedZeroDuration
    );
    assert_eq!(
        manifest.entries["bypassed"].skip_decision,
        SilenceSkipDecision::SkippedExplicitBypass
    );
}

#[test]
fn independent_ceiling_attenuate_strategy() {
    let mut policy = StemNormalizePolicy::default_streaming_policy();
    policy.scope = StemNormalizeScope::IndependentPerStem;
    policy.ceiling_strategy = PeakCeilingStrategy::AttenuateGainOnly;
    policy.target_lufs = -14.0;
    policy.ceiling_dbtp = -1.0;
    policy.limiter_spec.ceiling_dbtp = -1.0;

    let stems = vec![
        sample_stem("clean", None, -18.0, -8.0, 48_000),
        sample_stem("hot_transient", None, -20.0, -2.0, 48_000),
    ];
    let manifest = match plan_batch_stem_normalization(&stems, &policy) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "规划失败：{e}");
            return;
        }
    };

    let clean = &manifest.entries["clean"];
    assert_eq!(
        clean.conflict_outcome,
        ConflictResolutionOutcome::NoConflict
    );
    assert!((clean.applied_gain_db - 4.0).abs() < 1e-6);
    assert!(!clean.limiter_engaged);
    assert!(clean.within_ceiling);

    let hot = &manifest.entries["hot_transient"];
    assert_eq!(
        hot.conflict_outcome,
        ConflictResolutionOutcome::AttenuatedToCeiling
    );
    assert!((hot.applied_gain_db - 1.0).abs() < 1e-6);
    assert!(!hot.limiter_engaged);
    assert!(hot.within_ceiling);
    assert!(!hot.within_loudness_tolerance);
    assert_eq!(manifest.attenuated_count, 1);
    assert_eq!(manifest.peak_violation_count, 0);
}

#[test]
fn brickwall_limiter_and_hybrid_fallback() {
    let mut policy = StemNormalizePolicy::default_streaming_policy();
    policy.scope = StemNormalizeScope::IndependentPerStem;
    policy.target_lufs = -14.0;
    policy.ceiling_dbtp = -1.0;
    policy.limiter_spec.ceiling_dbtp = -1.0;
    policy.limiter_spec.max_allowed_gr_db = 3.0;
    policy.ceiling_strategy = PeakCeilingStrategy::HybridAttenuateThenLimit;

    let stems = vec![
        sample_stem("mild_limit", None, -16.0, -1.5, 48_000),
        sample_stem("heavy_hybrid", None, -20.0, -2.0, 48_000),
    ];
    let manifest = match plan_batch_stem_normalization(&stems, &policy) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "规划失败：{e}");
            return;
        }
    };

    let mild = &manifest.entries["mild_limit"];
    assert_eq!(
        mild.conflict_outcome,
        ConflictResolutionOutcome::LimitedAtCeiling
    );
    assert!(mild.limiter_engaged);
    assert!((mild.estimated_max_gr_db - 1.5).abs() < 1e-6);
    assert!(mild.within_ceiling);

    let heavy = &manifest.entries["heavy_hybrid"];
    assert_eq!(
        heavy.conflict_outcome,
        ConflictResolutionOutcome::HybridAttenuatedAndLimited
    );
    assert!(heavy.limiter_engaged);
    assert!((heavy.applied_gain_db - 4.0).abs() < 1e-6);
    assert!((heavy.estimated_max_gr_db - 3.0).abs() < 1e-6);
    assert!(heavy.within_ceiling);
}

#[test]
fn linked_group_common_gain_preserves_balance() {
    let mut policy = StemNormalizePolicy::default_broadcast_ebu_r128_policy();
    policy.target_lufs = -23.0;
    policy.ceiling_dbtp = -1.0;
    policy.limiter_spec.ceiling_dbtp = -1.0;
    policy.ceiling_strategy = PeakCeilingStrategy::AttenuateGainOnly;

    let stems = vec![
        sample_stem("drums_kick", Some("drums"), -29.0, -2.0, 96_000),
        sample_stem("drums_oh", Some("drums"), -29.0, -12.0, 96_000),
        sample_stem("drums_silent", Some("drums"), -70.0, -75.0, 96_000),
    ];
    let manifest = match plan_batch_stem_normalization(&stems, &policy) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "规划失败：{e}");
            return;
        }
    };

    let grp = &manifest.groups["drums"];
    assert_eq!(grp.member_count, 3);
    assert_eq!(grp.active_count, 2);
    assert_eq!(grp.skipped_count, 1);
    assert!(grp.balance_preserved);
    assert_eq!(
        grp.conflict_outcome,
        ConflictResolutionOutcome::AttenuatedToCeiling
    );

    let kick_gain = manifest.entries["drums_kick"].applied_gain_db;
    let oh_gain = manifest.entries["drums_oh"].applied_gain_db;
    assert!((kick_gain - oh_gain).abs() < 1e-9);
    assert!((kick_gain - 1.0).abs() < 1e-6);
    assert_eq!(
        manifest.entries["drums_silent"].skip_decision,
        SilenceSkipDecision::SkippedBelowLoudnessThreshold
    );
}

#[test]
fn strict_reject_strategy_returns_chinese_error() {
    let policy = StemNormalizePolicy::default_film_archive_policy();
    let stems = vec![sample_stem("boom", Some("sfx"), -30.0, -1.5, 48_000)];
    let err = plan_batch_stem_normalization(&stems, &policy);
    match &err {
        Err(StemLoudnessError::StrictCeilingConflict { subject, .. }) => {
            assert!(subject.contains("sfx"));
        }
        _ => assert!(false, "预期返回严格冲突错误"),
    }
    if let Err(e) = err {
        let msg = format!("{e}");
        assert!(msg.contains("冲突"));
        assert!(msg.contains("dBTP"));
    }
}

#[test]
fn validation_rejects_bad_inputs_and_report_is_deterministic() {
    let policy = StemNormalizePolicy::default_streaming_policy();
    assert!(matches!(
        plan_batch_stem_normalization(&[], &policy),
        Err(StemLoudnessError::EmptyStemBatch)
    ));

    let dup = vec![
        sample_stem("vox", None, -18.0, -6.0, 48_000),
        sample_stem("vox", None, -19.0, -7.0, 48_000),
    ];
    assert!(matches!(
        plan_batch_stem_normalization(&dup, &policy),
        Err(StemLoudnessError::DuplicateStemId(_))
    ));

    let valid = vec![
        sample_stem("vox_lead", Some("vox"), -18.0, -6.0, 48_000),
        sample_stem("bass", None, -17.0, -5.0, 48_000),
    ];
    let m1 = plan_batch_stem_normalization(&valid, &policy);
    let m2 = plan_batch_stem_normalization(&valid, &policy);
    if let (Ok(a), Ok(b)) = (m1, m2) {
        assert_eq!(a.manifest_fingerprint, b.manifest_fingerprint);
        assert!(a.manifest_fingerprint.starts_with("stem-norm-v1:"));
        let report = export_audit_report(&a);
        assert!(report.contains("批量分轨离线渲染响度归一化审计清单"));
        assert!(report.contains("vox_lead"));
        assert!(report.contains("bass"));
    } else {
        assert!(false, "有效输入不应失败");
    }
}
