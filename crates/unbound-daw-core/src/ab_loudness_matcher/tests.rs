use super::*;

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

#[test]
fn match_a_to_b_basic_boost() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("混音A", -18.0, -6.0);
    let profile_b = LoudnessProfile::new("参考B", -14.0, -1.5);
    let policy = MatchPolicy::transparent_ab();

    let plan = plan_ab_loudness_match("pair-01", &profile_a, &profile_b, MatchMode::MatchAToB, &policy)?;

    assert!(approx_eq(plan.raw_ab_diff_lu, 4.0, 1.0e-6));
    assert!(approx_eq(plan.slot_a.applied_gain_db, 4.0, 1.0e-6));
    assert!(approx_eq(plan.slot_b.applied_gain_db, 0.0, 1.0e-6));
    assert!(approx_eq(plan.projected_ab_diff_lu, 0.0, 1.0e-6));
    assert!(plan.is_fully_matched);
    assert!(!plan.any_clamped);
    assert!(!plan.any_sanitized);
    assert!(!plan.any_requires_limiter);
    assert_eq!(plan.deterministic_digest_hex.len(), 16);
    assert!(plan.summary_text.contains("pair-01"));
    Ok(())
}

#[test]
fn match_b_to_a_attenuation() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("混音A", -16.5, -3.0);
    let profile_b = LoudnessProfile::new("参考B", -10.5, -0.5);
    let policy = MatchPolicy::broadcast_safe();

    let plan = plan_ab_loudness_match("pair-02", &profile_a, &profile_b, MatchMode::MatchBToA, &policy)?;

    assert!(approx_eq(plan.slot_a.applied_gain_db, 0.0, 1.0e-6));
    assert!(approx_eq(plan.slot_b.applied_gain_db, -6.0, 1.0e-6));
    assert!(approx_eq(plan.slot_b.projected_peak_dbtp, -6.5, 1.0e-6));
    assert!(plan.is_fully_matched);
    Ok(())
}

#[test]
fn match_both_to_lower_avoids_boosting() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("A轨", -12.0, -0.8);
    let profile_b = LoudnessProfile::new("B轨", -17.0, -4.0);
    let policy = MatchPolicy::transparent_ab();

    let plan = plan_ab_loudness_match(
        "pair-lower",
        &profile_a,
        &profile_b,
        MatchMode::MatchBothToLower,
        &policy,
    )?;

    assert!(approx_eq(plan.slot_a.applied_gain_db, -5.0, 1.0e-6));
    assert!(approx_eq(plan.slot_b.applied_gain_db, 0.0, 1.0e-6));
    assert!(plan.slot_a.applied_gain_db <= 0.0);
    assert!(plan.slot_b.applied_gain_db <= 0.0);
    assert!(plan.is_fully_matched);
    Ok(())
}

#[test]
fn match_both_to_target_applies_headroom_clamp() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("母带A", -18.0, -3.0);
    let profile_b = LoudnessProfile::new("母带B", -16.0, -6.0);
    let policy = MatchPolicy::new(-1.0, 0.5, 12.0, 24.0, -70.0, 0.1, NonFinitePolicy::Reject)?;

    let plan = plan_ab_loudness_match(
        "pair-target",
        &profile_a,
        &profile_b,
        MatchMode::MatchBothToTarget { target_lufs: -12.0 },
        &policy,
    )?;

    assert!(approx_eq(plan.effective_ceiling_dbtp, -1.5, 1.0e-6));
    assert!(approx_eq(plan.slot_a.applied_gain_db, 1.5, 1.0e-6));
    assert!(approx_eq(plan.slot_a.projected_peak_dbtp, -1.5, 1.0e-6));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::TruePeakHeadroom));
    assert!(!plan.slot_a.is_matched);
    assert!(!plan.is_fully_matched);
    assert!(plan.any_clamped);
    assert!(!plan.slot_a.requires_limiter);
    assert!(approx_eq(plan.slot_b.applied_gain_db, 4.0, 1.0e-6));
    assert!(plan.slot_b.is_matched);
    assert!(plan.warnings.iter().any(|w| w.contains("安全限幅裕量")));
    Ok(())
}

#[test]
fn extreme_peak_exceeding_max_cut_flags_limiter_needed() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("过载A", -6.0, 10.0);
    let profile_b = LoudnessProfile::new("标准B", -14.0, -2.0);
    let policy = MatchPolicy::new(-1.0, 1.0, 6.0, 4.0, -70.0, 0.1, NonFinitePolicy::Reject)?;

    let plan = plan_ab_loudness_match(
        "pair-limit",
        &profile_a,
        &profile_b,
        MatchMode::MatchAToB,
        &policy,
    )?;

    assert!(approx_eq(plan.slot_a.applied_gain_db, -4.0, 1.0e-6));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::CutLimit));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::TruePeakHeadroom));
    assert!(plan.slot_a.requires_limiter);
    assert!(approx_eq(plan.slot_a.limiter_reduction_db, 8.0, 1.0e-6));
    assert!(plan.any_requires_limiter);
    assert!(plan.warnings.iter().any(|w| w.contains("限幅器")));
    Ok(())
}

#[test]
fn non_finite_input_rejected_under_reject_policy() -> Result<(), String> {
    let profile_a = LoudnessProfile::new("异常A", f64::NAN, -3.0);
    let profile_b = LoudnessProfile::new("正常B", -14.0, -1.5);
    let policy = MatchPolicy::broadcast_safe();

    let result = plan_ab_loudness_match("pair-nan", &profile_a, &profile_b, MatchMode::MatchAToB, &policy);
    match result {
        Err(MatcherError::NonFiniteInput { field }) => {
            assert_eq!(field, "profile_a.integrated_lufs");
            Ok(())
        }
        Err(other) => Err(format!("意外错误：{other}")),
        Ok(_) => Err(String::from("应拒绝非有限输入")),
    }
}

#[test]
fn non_finite_input_sanitized_under_safe_policy() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("异常A", f64::NEG_INFINITY, f64::INFINITY)
        .with_sample_peak(f64::NAN)
        .with_loudness_range(f64::NAN)
        .with_short_term(f64::INFINITY);
    let profile_b = LoudnessProfile::new("正常B", -14.0, -1.5);
    let policy = MatchPolicy::transparent_ab();

    let plan = plan_ab_loudness_match(
        "pair-sanitize",
        &profile_a,
        &profile_b,
        MatchMode::MatchAToB,
        &policy,
    )?;

    assert!(plan.any_sanitized);
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::IntegratedLufs));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::TruePeakDbtp));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::SamplePeakDbfs));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::LoudnessRangeLu));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::ShortTermLufs));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::SilenceFloor));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::NonFiniteSanitized));
    assert!(approx_eq(plan.slot_a.applied_gain_db, -1.5, 1.0e-6));
    assert!(plan.warnings.iter().any(|w| w.contains("已清洗")));
    validate_plan_invariants(&plan, &policy)?;
    Ok(())
}

#[test]
fn deadband_bypass_skips_tiny_gain_adjustment() -> Result<(), MatcherError> {
    let profile_a = LoudnessProfile::new("A", -14.05, -2.0);
    let profile_b = LoudnessProfile::new("B", -14.0, -2.0);
    let policy = MatchPolicy::transparent_ab();

    let plan = plan_ab_loudness_match(
        "pair-deadband",
        &profile_a,
        &profile_b,
        MatchMode::MatchAToB,
        &policy,
    )?;

    assert!(approx_eq(plan.slot_a.applied_gain_db, 0.0, 1.0e-6));
    assert!(approx_eq(plan.slot_a.linear_gain, 1.0, 1.0e-6));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::DeadbandBypass));
    assert!(plan.is_fully_matched);
    Ok(())
}

#[test]
fn negative_zero_and_digest_determinism() -> Result<(), MatcherError> {
    let profile_a1 = LoudnessProfile::new("A", -14.0, -0.0);
    let profile_b1 = LoudnessProfile::new("B", -14.0, 0.0);
    let profile_a2 = LoudnessProfile::new("A", -14.0, 0.0);
    let profile_b2 = LoudnessProfile::new("B", -14.0, -0.0);
    let policy = MatchPolicy::transparent_ab();

    let plan1 = plan_ab_loudness_match("det-1", &profile_a1, &profile_b1, MatchMode::MatchAToB, &policy)?;
    let plan2 = plan_ab_loudness_match("det-1", &profile_a2, &profile_b2, MatchMode::MatchAToB, &policy)?;
    let plan3 = plan_ab_loudness_match("det-2", &profile_a2, &profile_b2, MatchMode::MatchAToB, &policy)?;

    assert_eq!(plan1.deterministic_digest, plan2.deterministic_digest);
    assert_eq!(plan1.deterministic_digest_hex, plan2.deterministic_digest_hex);
    assert_ne!(plan1.deterministic_digest, plan3.deterministic_digest);
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn batch_report_is_order_independent_and_deterministic() -> Result<(), MatcherError> {
    let policy = MatchPolicy::transparent_ab();
    let item_a = AbMatchPairInput {
        pair_id: String::from("alpha"),
        profile_a: LoudnessProfile::new("A1", -18.0, -6.0),
        profile_b: LoudnessProfile::new("B1", -14.0, -2.0),
        mode: MatchMode::MatchAToB,
    };
    let item_b = AbMatchPairInput {
        pair_id: String::from("beta"),
        profile_a: LoudnessProfile::new("A2", -10.0, -1.0),
        profile_b: LoudnessProfile::new("B2", -16.0, -3.0),
        mode: MatchMode::MatchBothToLower,
    };

    let report_1 = plan_ab_batch(&[item_a.clone(), item_b.clone()], &policy)?;
    let report_2 = plan_ab_batch(&[item_b, item_a], &policy)?;

    assert_eq!(report_1.total_pairs, 2);
    assert_eq!(report_1.matched_pairs, 2);
    assert_eq!(report_1.batch_digest, report_2.batch_digest);
    assert_eq!(report_1.batch_digest_hex, report_2.batch_digest_hex);
    let keys: Vec<&str> = report_1.plans.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["alpha", "beta"]);
    Ok(())
}

#[test]
fn batch_rejects_duplicate_pair_id() -> Result<(), String> {
    let policy = MatchPolicy::transparent_ab();
    let item = AbMatchPairInput {
        pair_id: String::from("dup"),
        profile_a: LoudnessProfile::new("A", -14.0, -2.0),
        profile_b: LoudnessProfile::new("B", -14.0, -2.0),
        mode: MatchMode::MatchAToB,
    };
    let result = plan_ab_batch(&[item.clone(), item], &policy);
    match result {
        Err(MatcherError::DuplicatePairId { pair_id }) => {
            assert_eq!(pair_id, "dup");
            assert!(
                MatcherError::DuplicatePairId { pair_id }
                    .to_string()
                    .contains("重复配对标识")
            );
            Ok(())
        }
        Err(other) => Err(format!("意外错误：{other}")),
        Ok(_) => Err(String::from("应拒绝重复配对标识")),
    }
}

#[test]
fn helper_functions_and_chinese_errors() -> Result<(), MatcherError> {
    assert!(approx_eq(db_to_linear_gain(0.0)?, 1.0, 1.0e-9));
    assert!(approx_eq(db_to_linear_gain(6.020599913)?, 2.0, 1.0e-5));
    assert!(approx_eq(compute_lufs_delta(-18.0, -14.0)?, 4.0, 1.0e-9));

    let (clean, changed) = sanitize_finite(f64::NAN, -70.0);
    assert!(changed);
    assert!(approx_eq(clean, -70.0, 1.0e-9));

    let err_empty = MatcherError::EmptyIdentifier { field: "pair_id" };
    assert!(err_empty.to_string().contains("不能为空"));

    let err_policy = MatchPolicy::new(2.0, 0.5, 12.0, 24.0, -70.0, 0.1, NonFinitePolicy::Reject);
    assert!(err_policy.is_err());
    Ok(())
}
