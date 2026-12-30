#[path = "../src/ab_loudness_matcher/mod.rs"]
mod ab_loudness_matcher;

use ab_loudness_matcher::{
    AbMatchPairInput, GainClampReason, LoudnessProfile, LoudnessSlot, MAX_BATCH_PAIRS,
    MAX_CEILING_DBTP, MAX_DEADBAND_LU, MAX_MAX_GAIN_STEP_DB, MAX_PAIR_ID_LEN,
    MAX_SAFETY_MARGIN_DB, MAX_TRUE_PEAK_DBTP, MAX_VALID_LUFS, MIN_CEILING_DBTP, MIN_DEADBAND_LU,
    MIN_MAX_GAIN_STEP_DB, MIN_SAFETY_MARGIN_DB, MIN_TRUE_PEAK_DBTP, MIN_VALID_LUFS, MatchMode,
    MatchPolicy, MatcherError, NonFinitePolicy, SCHEMA_VERSION, SanitizedField, SlotGainPlan,
    compute_lufs_delta, db_to_linear_gain, normalize_zero, plan_ab_batch, plan_ab_loudness_match,
    sanitize_finite, validate_plan_invariants,
};

const REF_FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const REF_FNV_PRIME: u64 = 0x0100_0000_01b3;

struct RefFnv64 {
    state: u64,
}

impl RefFnv64 {
    const fn new() -> Self {
        Self {
            state: REF_FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(REF_FNV_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_str(&mut self, value: &str) {
        self.write_usize(value.len());
        self.write_bytes(value.as_bytes());
    }

    fn write_f64(&mut self, value: f64) {
        let canonical = if value == 0.0 { 0.0 } else { value };
        self.write_bytes(&canonical.to_le_bytes());
    }

    fn write_opt_f64(&mut self, value: Option<f64>) {
        match value {
            Some(v) => {
                self.write_u8(1);
                self.write_f64(v);
            }
            None => {
                self.write_u8(0);
            }
        }
    }

    const fn finish(&self) -> u64 {
        self.state
    }
}

fn ref_slot_tag(slot: LoudnessSlot) -> u8 {
    match slot {
        LoudnessSlot::A => 1,
        LoudnessSlot::B => 2,
    }
}

fn ref_mode_tag(mode: MatchMode) -> u8 {
    match mode {
        MatchMode::MatchAToB => 1,
        MatchMode::MatchBToA => 2,
        MatchMode::MatchBothToLower => 3,
        MatchMode::MatchBothToTarget { .. } => 4,
    }
}

fn ref_non_finite_tag(policy: NonFinitePolicy) -> u8 {
    match policy {
        NonFinitePolicy::Reject => 1,
        NonFinitePolicy::SanitizeToSafe => 2,
    }
}

fn ref_clamp_tag(reason: GainClampReason) -> u8 {
    match reason {
        GainClampReason::DeadbandBypass => 1,
        GainClampReason::SilenceFloor => 2,
        GainClampReason::BoostLimit => 3,
        GainClampReason::CutLimit => 4,
        GainClampReason::TruePeakHeadroom => 5,
        GainClampReason::NonFiniteSanitized => 6,
    }
}

fn ref_sanitized_tag(field: SanitizedField) -> u8 {
    match field {
        SanitizedField::IntegratedLufs => 1,
        SanitizedField::TruePeakDbtp => 2,
        SanitizedField::SamplePeakDbfs => 3,
        SanitizedField::LoudnessRangeLu => 4,
        SanitizedField::ShortTermLufs => 5,
    }
}

fn ref_hash_slot(hasher: &mut RefFnv64, slot: &SlotGainPlan) {
    hasher.write_u8(ref_slot_tag(slot.slot));
    hasher.write_str(&slot.label);
    hasher.write_f64(slot.input_lufs);
    hasher.write_f64(slot.input_peak_dbtp);
    hasher.write_f64(slot.target_lufs);
    hasher.write_f64(slot.raw_delta_lufs);
    hasher.write_f64(slot.applied_gain_db);
    hasher.write_f64(slot.linear_gain);
    hasher.write_f64(slot.projected_lufs);
    hasher.write_f64(slot.projected_peak_dbtp);
    hasher.write_f64(slot.headroom_db);
    hasher.write_f64(slot.residual_delta_lu);
    hasher.write_f64(slot.limiter_reduction_db);
    hasher.write_u8(u8::from(slot.requires_limiter));
    hasher.write_u8(u8::from(slot.is_matched));
    hasher.write_usize(slot.clamp_reasons.len());
    for &reason in &slot.clamp_reasons {
        hasher.write_u8(ref_clamp_tag(reason));
    }
    hasher.write_usize(slot.sanitized_fields.len());
    for &field in &slot.sanitized_fields {
        hasher.write_u8(ref_sanitized_tag(field));
    }
}

fn ref_plan_digest(
    plan: &ab_loudness_matcher::AbMatchPlan,
    policy: &MatchPolicy,
    norm_a_lra: Option<f64>,
    norm_a_st: Option<f64>,
    norm_b_lra: Option<f64>,
    norm_b_st: Option<f64>,
) -> u64 {
    let mut hasher = RefFnv64::new();
    hasher.write_u32(SCHEMA_VERSION);
    hasher.write_str(&plan.pair_id);
    hasher.write_u8(ref_mode_tag(plan.mode));
    if let MatchMode::MatchBothToTarget { target_lufs } = plan.mode {
        hasher.write_f64(target_lufs);
    }
    hasher.write_f64(policy.ceiling_dbtp);
    hasher.write_f64(policy.safety_margin_db);
    hasher.write_f64(policy.max_boost_db);
    hasher.write_f64(policy.max_cut_db);
    hasher.write_f64(policy.silence_floor_lufs);
    hasher.write_f64(policy.deadband_lu);
    hasher.write_u8(ref_non_finite_tag(policy.non_finite_policy));
    hasher.write_f64(plan.raw_ab_diff_lu);
    hasher.write_f64(plan.projected_ab_diff_lu);
    hasher.write_opt_f64(norm_a_lra);
    hasher.write_opt_f64(norm_a_st);
    hasher.write_opt_f64(norm_b_lra);
    hasher.write_opt_f64(norm_b_st);
    ref_hash_slot(&mut hasher, &plan.slot_a);
    ref_hash_slot(&mut hasher, &plan.slot_b);
    hasher.write_usize(plan.warnings.len());
    for warning in &plan.warnings {
        hasher.write_str(warning);
    }
    hasher.finish()
}

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

fn is_pos_zero(value: f64) -> bool {
    value == 0.0 && value.to_bits() == 0.0_f64.to_bits()
}

#[test]
fn enum_labels_are_non_empty_chinese() {
    assert_eq!(LoudnessSlot::A.label_zh(), "槽位A");
    assert_eq!(LoudnessSlot::B.label_zh(), "槽位B");
    assert_eq!(MatchMode::MatchAToB.label_zh(), "将A匹配至B");
    assert_eq!(MatchMode::MatchBToA.label_zh(), "将B匹配至A");
    assert_eq!(MatchMode::MatchBothToLower.label_zh(), "双端匹配至较低响度");
    assert_eq!(
        MatchMode::MatchBothToTarget { target_lufs: -14.0 }.label_zh(),
        "双端匹配至目标响度"
    );
    assert_eq!(SanitizedField::IntegratedLufs.label_zh(), "综合响度");
    assert_eq!(SanitizedField::TruePeakDbtp.label_zh(), "真峰值");
    assert_eq!(SanitizedField::SamplePeakDbfs.label_zh(), "采样峰值");
    assert_eq!(SanitizedField::LoudnessRangeLu.label_zh(), "响度动态范围");
    assert_eq!(SanitizedField::ShortTermLufs.label_zh(), "短时响度");
    assert_eq!(GainClampReason::DeadbandBypass.label_zh(), "死区旁通");
    assert_eq!(GainClampReason::SilenceFloor.label_zh(), "静音下限保护");
    assert_eq!(GainClampReason::BoostLimit.label_zh(), "增益提升上限");
    assert_eq!(GainClampReason::CutLimit.label_zh(), "增益衰减上限");
    assert_eq!(GainClampReason::TruePeakHeadroom.label_zh(), "真峰值裕量限幅");
    assert_eq!(
        GainClampReason::NonFiniteSanitized.label_zh(),
        "非有限值已清洗"
    );
}

#[test]
fn all_four_match_strategies_compute_expected_gains() -> Result<(), MatcherError> {
    let policy = MatchPolicy::transparent_ab();
    let profile_a = LoudnessProfile::new("混音轨A", -19.0, -8.0);
    let profile_b = LoudnessProfile::new("参考轨B", -14.0, -2.5);

    let plan_a_to_b =
        plan_ab_loudness_match("mode-1", &profile_a, &profile_b, MatchMode::MatchAToB, &policy)?;
    assert!(approx_eq(plan_a_to_b.raw_ab_diff_lu, 5.0, 1.0e-9));
    assert!(approx_eq(plan_a_to_b.slot_a.applied_gain_db, 5.0, 1.0e-9));
    assert!(approx_eq(plan_a_to_b.slot_b.applied_gain_db, 0.0, 1.0e-9));
    assert!(approx_eq(plan_a_to_b.projected_ab_diff_lu, 0.0, 1.0e-9));
    assert!(plan_a_to_b.is_fully_matched);
    assert!(!plan_a_to_b.any_clamped);
    assert!(approx_eq(
        plan_a_to_b.slot_a.linear_gain,
        10.0_f64.powf(5.0 / 20.0),
        1.0e-9
    ));

    let plan_b_to_a =
        plan_ab_loudness_match("mode-2", &profile_a, &profile_b, MatchMode::MatchBToA, &policy)?;
    assert!(approx_eq(plan_b_to_a.slot_a.applied_gain_db, 0.0, 1.0e-9));
    assert!(approx_eq(plan_b_to_a.slot_b.applied_gain_db, -5.0, 1.0e-9));
    assert!(approx_eq(plan_b_to_a.slot_b.projected_lufs, -19.0, 1.0e-9));
    assert!(approx_eq(plan_b_to_a.slot_b.projected_peak_dbtp, -7.5, 1.0e-9));
    assert!(plan_b_to_a.is_fully_matched);

    let plan_lower = plan_ab_loudness_match(
        "mode-3",
        &profile_a,
        &profile_b,
        MatchMode::MatchBothToLower,
        &policy,
    )?;
    assert!(approx_eq(plan_lower.slot_a.target_lufs, -19.0, 1.0e-9));
    assert!(approx_eq(plan_lower.slot_b.target_lufs, -19.0, 1.0e-9));
    assert!(approx_eq(plan_lower.slot_a.applied_gain_db, 0.0, 1.0e-9));
    assert!(approx_eq(plan_lower.slot_b.applied_gain_db, -5.0, 1.0e-9));
    assert!(plan_lower.slot_a.applied_gain_db <= 0.0);
    assert!(plan_lower.slot_b.applied_gain_db <= 0.0);
    assert!(plan_lower.is_fully_matched);

    let plan_target = plan_ab_loudness_match(
        "mode-4",
        &profile_a,
        &profile_b,
        MatchMode::MatchBothToTarget { target_lufs: -16.0 },
        &policy,
    )?;
    assert!(approx_eq(plan_target.slot_a.applied_gain_db, 3.0, 1.0e-9));
    assert!(approx_eq(plan_target.slot_b.applied_gain_db, -2.0, 1.0e-9));
    assert!(approx_eq(plan_target.slot_a.projected_lufs, -16.0, 1.0e-9));
    assert!(approx_eq(plan_target.slot_b.projected_lufs, -16.0, 1.0e-9));
    assert!(approx_eq(plan_target.projected_ab_diff_lu, 0.0, 1.0e-9));
    assert!(plan_target.is_fully_matched);
    Ok(())
}

#[test]
fn safety_limiter_headroom_uses_max_of_true_and_sample_peak() -> Result<(), MatcherError> {
    let policy = MatchPolicy::new(-1.0, 1.5, 12.0, 24.0, -70.0, 0.1, NonFinitePolicy::Reject)?;
    assert!(approx_eq(policy.effective_ceiling_dbtp(), -2.5, 1.0e-9));

    let profile_a = LoudnessProfile::new("瞬态A", -20.0, -6.0).with_sample_peak(-4.0);
    let profile_b = LoudnessProfile::new("目标B", -14.0, -5.0);

    let plan = plan_ab_loudness_match(
        "headroom-sample",
        &profile_a,
        &profile_b,
        MatchMode::MatchAToB,
        &policy,
    )?;

    assert!(approx_eq(plan.effective_ceiling_dbtp, -2.5, 1.0e-9));
    assert!(approx_eq(plan.slot_a.input_peak_dbtp, -4.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.applied_gain_db, 1.5, 1.0e-9));
    assert!(approx_eq(plan.slot_a.projected_peak_dbtp, -2.5, 1.0e-9));
    assert!(approx_eq(plan.slot_a.headroom_db, 0.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.residual_delta_lu, 4.5, 1.0e-9));
    assert!(!plan.slot_a.requires_limiter);
    assert!(approx_eq(plan.slot_a.limiter_reduction_db, 0.0, 1.0e-9));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::TruePeakHeadroom));
    assert!(!plan.slot_a.is_matched);
    assert!(plan.any_clamped);
    assert!(!plan.any_requires_limiter);
    assert!(plan.warnings.iter().any(|w| w.contains("安全限幅裕量")));
    validate_plan_invariants(&plan, &policy)?;
    Ok(())
}

#[test]
fn cut_limit_combined_with_headroom_flags_limiter_reduction() -> Result<(), MatcherError> {
    let policy = MatchPolicy::new(-1.0, 1.0, 8.0, 3.0, -70.0, 0.1, NonFinitePolicy::Reject)?;
    let profile_a = LoudnessProfile::new("超峰A", -8.0, 9.0);
    let profile_b = LoudnessProfile::new("参考B", -14.0, -4.0);

    let plan = plan_ab_loudness_match(
        "limiter-flag",
        &profile_a,
        &profile_b,
        MatchMode::MatchAToB,
        &policy,
    )?;

    assert!(approx_eq(plan.effective_ceiling_dbtp, -2.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.applied_gain_db, -3.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.projected_peak_dbtp, 6.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.headroom_db, -8.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.limiter_reduction_db, 8.0, 1.0e-9));
    assert!(plan.slot_a.requires_limiter);
    assert!(plan.any_requires_limiter);
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::CutLimit));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::TruePeakHeadroom));
    assert!(plan.warnings.iter().any(|w| w.contains("建议挂载真峰值限幅器")));
    validate_plan_invariants(&plan, &policy)?;
    Ok(())
}

#[test]
fn boost_limit_silence_floor_and_deadband_behave_independently() -> Result<(), MatcherError> {
    let policy = MatchPolicy::new(-1.0, 0.5, 4.0, 6.0, -60.0, 0.25, NonFinitePolicy::Reject)?;

    let boost_plan = plan_ab_loudness_match(
        "boost-cap",
        &LoudnessProfile::new("弱A", -24.0, -18.0),
        &LoudnessProfile::new("强B", -14.0, -3.0),
        MatchMode::MatchAToB,
        &policy,
    )?;
    assert!(approx_eq(boost_plan.slot_a.applied_gain_db, 4.0, 1.0e-9));
    assert!(boost_plan.slot_a.clamp_reasons.contains(&GainClampReason::BoostLimit));
    assert!(!boost_plan.slot_a.is_matched);
    assert!(boost_plan.any_clamped);

    let silence_plan = plan_ab_loudness_match(
        "silence-floor",
        &LoudnessProfile::new("静音A", -65.0, -60.0),
        &LoudnessProfile::new("正常B", -14.0, -3.0),
        MatchMode::MatchAToB,
        &policy,
    )?;
    assert!(approx_eq(silence_plan.slot_a.applied_gain_db, 0.0, 1.0e-9));
    assert!(silence_plan.slot_a.clamp_reasons.contains(&GainClampReason::SilenceFloor));
    assert!(silence_plan.warnings.iter().any(|w| w.contains("静音下限")));

    let deadband_plan = plan_ab_loudness_match(
        "deadband",
        &LoudnessProfile::new("微偏A", -14.2, -3.0),
        &LoudnessProfile::new("基准B", -14.0, -3.0),
        MatchMode::MatchAToB,
        &policy,
    )?;
    assert!(approx_eq(deadband_plan.slot_a.applied_gain_db, 0.0, 1.0e-9));
    assert!(approx_eq(deadband_plan.slot_a.linear_gain, 1.0, 1.0e-9));
    assert!(deadband_plan.slot_a.clamp_reasons.contains(&GainClampReason::DeadbandBypass));
    assert!(deadband_plan.is_fully_matched);
    assert!(!deadband_plan.any_clamped);
    Ok(())
}

#[test]
fn reject_policy_blocks_nan_pos_inf_neg_inf_and_out_of_range() -> Result<(), String> {
    let policy = MatchPolicy::broadcast_safe();
    let ok_profile = LoudnessProfile::new("正常", -14.0, -2.0);

    let non_finite_cases: [(&str, LoudnessProfile, MatchMode); 6] = [
        (
            "profile_a.integrated_lufs",
            LoudnessProfile::new("坏1", f64::NAN, -2.0),
            MatchMode::MatchAToB,
        ),
        (
            "profile_a.true_peak_dbtp",
            LoudnessProfile::new("坏2", -14.0, f64::INFINITY),
            MatchMode::MatchAToB,
        ),
        (
            "profile_a.sample_peak_dbfs",
            LoudnessProfile::new("坏3", -14.0, -2.0).with_sample_peak(f64::NEG_INFINITY),
            MatchMode::MatchAToB,
        ),
        (
            "profile_a.loudness_range_lu",
            LoudnessProfile::new("坏4", -14.0, -2.0).with_loudness_range(f64::NAN),
            MatchMode::MatchAToB,
        ),
        (
            "profile_a.short_term_lufs",
            LoudnessProfile::new("坏5", -14.0, -2.0).with_short_term(f64::INFINITY),
            MatchMode::MatchAToB,
        ),
        (
            "mode.target_lufs",
            LoudnessProfile::new("好6", -14.0, -2.0),
            MatchMode::MatchBothToTarget {
                target_lufs: f64::NEG_INFINITY,
            },
        ),
    ];

    for (expected_field, bad_profile, mode) in non_finite_cases {
        match plan_ab_loudness_match("reject-nf", &bad_profile, &ok_profile, mode, &policy) {
            Err(MatcherError::NonFiniteInput { field }) => {
                assert_eq!(field, expected_field);
            }
            other => {
                return Err(format!("期望拒绝字段 {expected_field}，实际：{other:?}"));
            }
        }
    }

    let range_profile = LoudnessProfile::new("越界", MAX_VALID_LUFS + 1.0, -2.0);
    match plan_ab_loudness_match(
        "reject-oor",
        &range_profile,
        &ok_profile,
        MatchMode::MatchAToB,
        &policy,
    ) {
        Err(MatcherError::OutOfRange { field, .. }) => {
            assert_eq!(field, "profile_a.integrated_lufs");
        }
        other => {
            return Err(format!("期望越界错误，实际：{other:?}"));
        }
    }
    Ok(())
}

#[test]
fn sanitize_policy_cleans_nan_infinities_and_out_of_range_target() -> Result<(), MatcherError> {
    let policy = MatchPolicy::transparent_ab();
    let bad_a = LoudnessProfile::new("异常A", f64::NAN, f64::INFINITY)
        .with_sample_peak(f64::NEG_INFINITY)
        .with_loudness_range(f64::INFINITY)
        .with_short_term(f64::NEG_INFINITY);
    let bad_b = LoudnessProfile::new("异常B", -16.0, MAX_TRUE_PEAK_DBTP + 10.0)
        .with_sample_peak(MIN_TRUE_PEAK_DBTP - 5.0);

    let plan = plan_ab_loudness_match(
        "sanitize-all",
        &bad_a,
        &bad_b,
        MatchMode::MatchBothToTarget {
            target_lufs: f64::NAN,
        },
        &policy,
    )?;

    assert!(plan.any_sanitized);
    assert_eq!(plan.slot_a.sanitized_fields.len(), 5);
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::IntegratedLufs));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::TruePeakDbtp));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::SamplePeakDbfs));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::LoudnessRangeLu));
    assert!(plan.slot_a.sanitized_fields.contains(&SanitizedField::ShortTermLufs));
    assert!(plan.slot_b.sanitized_fields.contains(&SanitizedField::TruePeakDbtp));
    assert!(plan.slot_b.sanitized_fields.contains(&SanitizedField::SamplePeakDbfs));
    assert!(plan.slot_a.clamp_reasons.contains(&GainClampReason::NonFiniteSanitized));
    assert!(plan.slot_b.clamp_reasons.contains(&GainClampReason::NonFiniteSanitized));
    assert!(approx_eq(plan.slot_a.input_lufs, policy.silence_floor_lufs, 1.0e-9));
    assert!(approx_eq(plan.slot_a.input_peak_dbtp, 0.0, 1.0e-9));
    assert!(approx_eq(plan.slot_a.target_lufs, policy.silence_floor_lufs, 1.0e-9));
    assert!(approx_eq(plan.slot_b.input_peak_dbtp, MAX_TRUE_PEAK_DBTP, 1.0e-9));
    validate_plan_invariants(&plan, &policy)?;
    Ok(())
}

#[test]
fn negative_zero_normalization_and_reference_fnv1a_digest_match() -> Result<(), MatcherError> {
    let policy_neg = MatchPolicy::new(-1.0, -0.0, 12.0, 24.0, -70.0, -0.0, NonFinitePolicy::Reject)?;
    let policy_pos = MatchPolicy::new(-1.0, 0.0, 12.0, 24.0, -70.0, 0.0, NonFinitePolicy::Reject)?;

    assert!(is_pos_zero(policy_neg.safety_margin_db));
    assert!(is_pos_zero(policy_neg.deadband_lu));
    assert!(is_pos_zero(normalize_zero(-0.0)));
    assert_eq!(sanitize_finite(-0.0, -1.0), (0.0, false));
    assert!(is_pos_zero(sanitize_finite(-0.0, -1.0).0));
    assert_eq!(sanitize_finite(f64::INFINITY, -0.0), (0.0, true));
    assert!(is_pos_zero(sanitize_finite(f64::INFINITY, -0.0).0));

    let profile_a_neg = LoudnessProfile::new("轨A", -14.0, -0.0)
        .with_loudness_range(-0.0)
        .with_short_term(-14.0);
    let profile_b_neg = LoudnessProfile::new("轨B", -14.0, -0.0)
        .with_loudness_range(0.0)
        .with_short_term(-14.0);

    let profile_a_pos = LoudnessProfile::new("轨A", -14.0, 0.0)
        .with_loudness_range(0.0)
        .with_short_term(-14.0);
    let profile_b_pos = LoudnessProfile::new("轨B", -14.0, 0.0)
        .with_loudness_range(0.0)
        .with_short_term(-14.0);

    let plan_neg = plan_ab_loudness_match(
        "fnv-pair",
        &profile_a_neg,
        &profile_b_neg,
        MatchMode::MatchBothToTarget { target_lufs: -0.0 },
        &policy_neg,
    )?;
    let plan_pos = plan_ab_loudness_match(
        "fnv-pair",
        &profile_a_pos,
        &profile_b_pos,
        MatchMode::MatchBothToTarget { target_lufs: 0.0 },
        &policy_pos,
    )?;

    assert!(is_pos_zero(plan_neg.slot_a.input_peak_dbtp));
    assert!(is_pos_zero(plan_neg.slot_b.input_peak_dbtp));
    assert!(is_pos_zero(plan_neg.raw_ab_diff_lu));
    assert!(is_pos_zero(plan_neg.projected_ab_diff_lu));
    assert_eq!(plan_neg.deterministic_digest, plan_pos.deterministic_digest);
    assert_eq!(
        plan_neg.deterministic_digest_hex,
        plan_pos.deterministic_digest_hex
    );

    let expected_digest = ref_plan_digest(
        &plan_pos,
        &policy_pos,
        Some(0.0),
        Some(-14.0),
        Some(0.0),
        Some(-14.0),
    );
    assert_eq!(plan_pos.deterministic_digest, expected_digest);
    assert_eq!(plan_pos.deterministic_digest_hex, format!("{expected_digest:016x}"));

    let plan_diff_lra = plan_ab_loudness_match(
        "fnv-pair",
        &LoudnessProfile::new("轨A", -14.0, 0.0)
            .with_loudness_range(3.5)
            .with_short_term(-14.0),
        &profile_b_pos,
        MatchMode::MatchBothToTarget { target_lufs: 0.0 },
        &policy_pos,
    )?;
    assert_ne!(plan_pos.deterministic_digest, plan_diff_lra.deterministic_digest);
    Ok(())
}

#[test]
fn batch_digest_matches_reference_and_is_order_independent() -> Result<(), MatcherError> {
    let policy = MatchPolicy::transparent_ab();
    let empty_report = plan_ab_batch(&[], &policy)?;
    assert_eq!(empty_report.total_pairs, 0);
    assert_eq!(empty_report.matched_pairs, 0);
    let mut empty_hasher = RefFnv64::new();
    empty_hasher.write_u32(SCHEMA_VERSION);
    empty_hasher.write_usize(0);
    assert_eq!(empty_report.batch_digest, empty_hasher.finish());

    let p1 = AbMatchPairInput {
        pair_id: String::from("z-pair"),
        profile_a: LoudnessProfile::new("A1", -18.0, -6.0),
        profile_b: LoudnessProfile::new("B1", -14.0, -2.0),
        mode: MatchMode::MatchAToB,
    };
    let p2 = AbMatchPairInput {
        pair_id: String::from("a-pair"),
        profile_a: LoudnessProfile::new("A2", f64::NAN, -2.0),
        profile_b: LoudnessProfile::new("B2", -14.0, -2.0),
        mode: MatchMode::MatchBToA,
    };

    let report_1 = plan_ab_batch(&[p1.clone(), p2.clone()], &policy)?;
    let report_2 = plan_ab_batch(&[p2, p1], &policy)?;

    assert_eq!(report_1.total_pairs, 2);
    assert_eq!(report_1.sanitized_pairs, 1);
    assert_eq!(report_1.clamped_pairs, 1);
    assert_eq!(report_1.batch_digest, report_2.batch_digest);
    assert_eq!(report_1.batch_digest_hex, report_2.batch_digest_hex);

    let keys: Vec<&str> = report_1.plans.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["a-pair", "z-pair"]);

    let mut ref_hasher = RefFnv64::new();
    ref_hasher.write_u32(SCHEMA_VERSION);
    ref_hasher.write_usize(report_1.plans.len());
    for (id, plan) in &report_1.plans {
        ref_hasher.write_str(id);
        ref_hasher.write_u64(plan.deterministic_digest);
    }
    let expected_batch = ref_hasher.finish();
    assert_eq!(report_1.batch_digest, expected_batch);
    assert_eq!(report_1.batch_digest_hex, format!("{expected_batch:016x}"));
    Ok(())
}

#[test]
fn validation_limits_helpers_and_invariant_guards() -> Result<(), String> {
    assert!(MatchPolicy::new(MIN_CEILING_DBTP - 0.1, 0.0, 6.0, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(MAX_CEILING_DBTP + 0.1, 0.0, 6.0, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, MIN_SAFETY_MARGIN_DB - 0.1, 6.0, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, MAX_SAFETY_MARGIN_DB + 0.1, 6.0, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, 0.5, MAX_MAX_GAIN_STEP_DB + 0.1, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, 0.5, MIN_MAX_GAIN_STEP_DB - 0.1, 6.0, -70.0, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, 0.5, 6.0, 6.0, MIN_VALID_LUFS - 0.1, 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, 0.5, 6.0, 6.0, -70.0, MIN_DEADBAND_LU - 0.1, NonFinitePolicy::Reject).is_err());
    assert!(MatchPolicy::new(-1.0, 0.5, 6.0, 6.0, -70.0, MAX_DEADBAND_LU + 0.1, NonFinitePolicy::Reject).is_err());

    let policy = MatchPolicy::transparent_ab();
    let ok_a = LoudnessProfile::new("A", -18.0, -6.0);
    let ok_b = LoudnessProfile::new("B", -14.0, -2.0);

    match plan_ab_loudness_match("   ", &ok_a, &ok_b, MatchMode::MatchAToB, &policy) {
        Err(MatcherError::EmptyIdentifier { field }) => assert_eq!(field, "pair_id"),
        other => return Err(format!("期望空标识错误，实际：{other:?}")),
    }

    let long_id = "x".repeat(MAX_PAIR_ID_LEN + 1);
    match plan_ab_loudness_match(&long_id, &ok_a, &ok_b, MatchMode::MatchAToB, &policy) {
        Err(MatcherError::IdentifierTooLong { field, len, max }) => {
            assert_eq!(field, "pair_id");
            assert_eq!(len, MAX_PAIR_ID_LEN + 1);
            assert_eq!(max, MAX_PAIR_ID_LEN);
        }
        other => return Err(format!("期望超长标识错误，实际：{other:?}")),
    }

    let mut oversized = Vec::with_capacity(MAX_BATCH_PAIRS + 1);
    for idx in 0..=MAX_BATCH_PAIRS {
        oversized.push(AbMatchPairInput {
            pair_id: format!("p-{idx}"),
            profile_a: ok_a.clone(),
            profile_b: ok_b.clone(),
            mode: MatchMode::MatchAToB,
        });
    }
    match plan_ab_batch(&oversized, &policy) {
        Err(MatcherError::BatchTooLarge { count, max }) => {
            assert_eq!(count, MAX_BATCH_PAIRS + 1);
            assert_eq!(max, MAX_BATCH_PAIRS);
        }
        other => return Err(format!("期望批处理超限错误，实际：{other:?}")),
    }

    match compute_lufs_delta(f64::NAN, -14.0) {
        Err(MatcherError::NonFiniteInput { field }) => assert_eq!(field, "source_lufs"),
        other => return Err(format!("期望 source_lufs 非有限错误，实际：{other:?}")),
    }
    match db_to_linear_gain(MAX_MAX_GAIN_STEP_DB + 1.0) {
        Err(MatcherError::OutOfRange { field, .. }) => assert_eq!(field, "gain_db"),
        other => return Err(format!("期望 gain_db 越界错误，实际：{other:?}")),
    }

    let base_plan = plan_ab_loudness_match("inv-test", &ok_a, &ok_b, MatchMode::MatchAToB, &policy)
        .map_err(|e| e.to_string())?;
    let mut bad_ver = base_plan.clone();
    bad_ver.schema_version = SCHEMA_VERSION + 1;
    assert!(matches!(
        validate_plan_invariants(&bad_ver, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    let mut bad_nan = base_plan.clone();
    bad_nan.raw_ab_diff_lu = f64::NAN;
    assert!(matches!(
        validate_plan_invariants(&bad_nan, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    let mut bad_boost = base_plan.clone();
    bad_boost.slot_a.applied_gain_db = policy.max_boost_db + 1.0;
    assert!(matches!(
        validate_plan_invariants(&bad_boost, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    let mut bad_cut = base_plan.clone();
    bad_cut.slot_a.applied_gain_db = -policy.max_cut_db - 1.0;
    assert!(matches!(
        validate_plan_invariants(&bad_cut, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    let mut bad_lin = base_plan.clone();
    bad_lin.slot_a.linear_gain = -0.1;
    assert!(matches!(
        validate_plan_invariants(&bad_lin, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    let mut bad_lim = base_plan;
    bad_lim.slot_a.limiter_reduction_db = -0.1;
    assert!(matches!(
        validate_plan_invariants(&bad_lim, &policy),
        Err(MatcherError::InternalInvariant { .. })
    ));

    Ok(())
}
