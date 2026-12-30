use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const SCHEMA_VERSION: u32 = 1;
pub const MIN_VALID_LUFS: f64 = -120.0;
pub const MAX_VALID_LUFS: f64 = 12.0;
pub const MIN_TRUE_PEAK_DBTP: f64 = -120.0;
pub const MAX_TRUE_PEAK_DBTP: f64 = 24.0;
pub const MIN_CEILING_DBTP: f64 = -24.0;
pub const MAX_CEILING_DBTP: f64 = 0.0;
pub const MIN_SAFETY_MARGIN_DB: f64 = 0.0;
pub const MAX_SAFETY_MARGIN_DB: f64 = 12.0;
pub const MIN_MAX_GAIN_STEP_DB: f64 = 0.0;
pub const MAX_MAX_GAIN_STEP_DB: f64 = 48.0;
pub const MIN_DEADBAND_LU: f64 = 0.0;
pub const MAX_DEADBAND_LU: f64 = 6.0;
pub const MAX_PAIR_ID_LEN: usize = 128;
pub const MAX_BATCH_PAIRS: usize = 256;
pub const EPSILON_DB: f64 = 1.0e-6;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatcherError {
    EmptyIdentifier { field: &'static str },
    IdentifierTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
    NonFiniteInput { field: &'static str },
    OutOfRange {
        field: &'static str,
        detail: String,
    },
    InvalidPolicy { detail: String },
    BatchTooLarge { count: usize, max: usize },
    DuplicatePairId { pair_id: String },
    InternalInvariant { detail: String },
}

impl fmt::Display for MatcherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段「{field}」不能为空")
            }
            Self::IdentifierTooLong { field, len, max } => {
                write!(f, "标识符字段「{field}」长度 {len} 超过上限 {max}")
            }
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段「{field}」包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "输入字段「{field}」超出有效范围：{detail}")
            }
            Self::InvalidPolicy { detail } => {
                write!(f, "匹配策略配置无效：{detail}")
            }
            Self::BatchTooLarge { count, max } => {
                write!(f, "批处理配对数量 {count} 超过上限 {max}")
            }
            Self::DuplicatePairId { pair_id } => {
                write!(f, "批处理中存在重复配对标识「{pair_id}」")
            }
            Self::InternalInvariant { detail } => {
                write!(f, "内部不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for MatcherError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessSlot {
    A,
    B,
}

impl LoudnessSlot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::A => "槽位A",
            Self::B => "槽位B",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::A => 1,
            Self::B => 2,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NonFinitePolicy {
    Reject,
    SanitizeToSafe,
}

impl NonFinitePolicy {
    const fn tag_byte(self) -> u8 {
        match self {
            Self::Reject => 1,
            Self::SanitizeToSafe => 2,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum MatchMode {
    MatchAToB,
    MatchBToA,
    MatchBothToLower,
    MatchBothToTarget { target_lufs: f64 },
}

impl MatchMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MatchAToB => "将A匹配至B",
            Self::MatchBToA => "将B匹配至A",
            Self::MatchBothToLower => "双端匹配至较低响度",
            Self::MatchBothToTarget { .. } => "双端匹配至目标响度",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::MatchAToB => 1,
            Self::MatchBToA => 2,
            Self::MatchBothToLower => 3,
            Self::MatchBothToTarget { .. } => 4,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SanitizedField {
    IntegratedLufs,
    TruePeakDbtp,
    SamplePeakDbfs,
    LoudnessRangeLu,
    ShortTermLufs,
}

impl SanitizedField {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::IntegratedLufs => "综合响度",
            Self::TruePeakDbtp => "真峰值",
            Self::SamplePeakDbfs => "采样峰值",
            Self::LoudnessRangeLu => "响度动态范围",
            Self::ShortTermLufs => "短时响度",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::IntegratedLufs => 1,
            Self::TruePeakDbtp => 2,
            Self::SamplePeakDbfs => 3,
            Self::LoudnessRangeLu => 4,
            Self::ShortTermLufs => 5,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainClampReason {
    DeadbandBypass,
    SilenceFloor,
    BoostLimit,
    CutLimit,
    TruePeakHeadroom,
    NonFiniteSanitized,
}

impl GainClampReason {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::DeadbandBypass => "死区旁通",
            Self::SilenceFloor => "静音下限保护",
            Self::BoostLimit => "增益提升上限",
            Self::CutLimit => "增益衰减上限",
            Self::TruePeakHeadroom => "真峰值裕量限幅",
            Self::NonFiniteSanitized => "非有限值已清洗",
        }
    }

    const fn tag_byte(self) -> u8 {
        match self {
            Self::DeadbandBypass => 1,
            Self::SilenceFloor => 2,
            Self::BoostLimit => 3,
            Self::CutLimit => 4,
            Self::TruePeakHeadroom => 5,
            Self::NonFiniteSanitized => 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessProfile {
    pub label: String,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: Option<f64>,
    pub loudness_range_lu: Option<f64>,
    pub short_term_lufs: Option<f64>,
}

impl LoudnessProfile {
    #[must_use]
    pub fn new(label: impl Into<String>, integrated_lufs: f64, true_peak_dbtp: f64) -> Self {
        Self {
            label: label.into(),
            integrated_lufs,
            true_peak_dbtp,
            sample_peak_dbfs: None,
            loudness_range_lu: None,
            short_term_lufs: None,
        }
    }

    #[must_use]
    pub const fn with_sample_peak(mut self, sample_peak_dbfs: f64) -> Self {
        self.sample_peak_dbfs = Some(sample_peak_dbfs);
        self
    }

    #[must_use]
    pub const fn with_loudness_range(mut self, loudness_range_lu: f64) -> Self {
        self.loudness_range_lu = Some(loudness_range_lu);
        self
    }

    #[must_use]
    pub const fn with_short_term(mut self, short_term_lufs: f64) -> Self {
        self.short_term_lufs = Some(short_term_lufs);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchPolicy {
    pub ceiling_dbtp: f64,
    pub safety_margin_db: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub silence_floor_lufs: f64,
    pub deadband_lu: f64,
    pub non_finite_policy: NonFinitePolicy,
}

impl MatchPolicy {
    pub fn new(
        ceiling_dbtp: f64,
        safety_margin_db: f64,
        max_boost_db: f64,
        max_cut_db: f64,
        silence_floor_lufs: f64,
        deadband_lu: f64,
        non_finite_policy: NonFinitePolicy,
    ) -> Result<Self, MatcherError> {
        let policy = Self {
            ceiling_dbtp: normalize_zero(ceiling_dbtp),
            safety_margin_db: normalize_zero(safety_margin_db),
            max_boost_db: normalize_zero(max_boost_db),
            max_cut_db: normalize_zero(max_cut_db),
            silence_floor_lufs: normalize_zero(silence_floor_lufs),
            deadband_lu: normalize_zero(deadband_lu),
            non_finite_policy,
        };
        policy.validate()?;
        Ok(policy)
    }

    #[must_use]
    pub const fn transparent_ab() -> Self {
        Self {
            ceiling_dbtp: -1.0,
            safety_margin_db: 0.5,
            max_boost_db: 12.0,
            max_cut_db: 24.0,
            silence_floor_lufs: -70.0,
            deadband_lu: 0.1,
            non_finite_policy: NonFinitePolicy::SanitizeToSafe,
        }
    }

    #[must_use]
    pub const fn broadcast_safe() -> Self {
        Self {
            ceiling_dbtp: -1.0,
            safety_margin_db: 1.0,
            max_boost_db: 10.0,
            max_cut_db: 24.0,
            silence_floor_lufs: -70.0,
            deadband_lu: 0.2,
            non_finite_policy: NonFinitePolicy::Reject,
        }
    }

    #[must_use]
    pub fn effective_ceiling_dbtp(&self) -> f64 {
        normalize_zero(self.ceiling_dbtp - self.safety_margin_db)
    }

    pub fn validate(&self) -> Result<(), MatcherError> {
        ensure_finite_range(
            "ceiling_dbtp",
            self.ceiling_dbtp,
            MIN_CEILING_DBTP,
            MAX_CEILING_DBTP,
        )?;
        ensure_finite_range(
            "safety_margin_db",
            self.safety_margin_db,
            MIN_SAFETY_MARGIN_DB,
            MAX_SAFETY_MARGIN_DB,
        )?;
        ensure_finite_range(
            "max_boost_db",
            self.max_boost_db,
            MIN_MAX_GAIN_STEP_DB,
            MAX_MAX_GAIN_STEP_DB,
        )?;
        ensure_finite_range(
            "max_cut_db",
            self.max_cut_db,
            MIN_MAX_GAIN_STEP_DB,
            MAX_MAX_GAIN_STEP_DB,
        )?;
        ensure_finite_range(
            "silence_floor_lufs",
            self.silence_floor_lufs,
            MIN_VALID_LUFS,
            MAX_VALID_LUFS,
        )?;
        ensure_finite_range(
            "deadband_lu",
            self.deadband_lu,
            MIN_DEADBAND_LU,
            MAX_DEADBAND_LU,
        )?;
        if self.effective_ceiling_dbtp() < MIN_CEILING_DBTP - MAX_SAFETY_MARGIN_DB {
            return Err(MatcherError::InvalidPolicy {
                detail: String::from("有效限幅天花板低于允许下限"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SlotGainPlan {
    pub slot: LoudnessSlot,
    pub label: String,
    pub input_lufs: f64,
    pub input_peak_dbtp: f64,
    pub target_lufs: f64,
    pub raw_delta_lufs: f64,
    pub applied_gain_db: f64,
    pub linear_gain: f64,
    pub projected_lufs: f64,
    pub projected_peak_dbtp: f64,
    pub headroom_db: f64,
    pub residual_delta_lu: f64,
    pub limiter_reduction_db: f64,
    pub requires_limiter: bool,
    pub is_matched: bool,
    pub clamp_reasons: BTreeSet<GainClampReason>,
    pub sanitized_fields: BTreeSet<SanitizedField>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbMatchPlan {
    pub schema_version: u32,
    pub pair_id: String,
    pub mode: MatchMode,
    pub raw_ab_diff_lu: f64,
    pub projected_ab_diff_lu: f64,
    pub effective_ceiling_dbtp: f64,
    pub slot_a: SlotGainPlan,
    pub slot_b: SlotGainPlan,
    pub is_fully_matched: bool,
    pub any_sanitized: bool,
    pub any_clamped: bool,
    pub any_requires_limiter: bool,
    pub warnings: Vec<String>,
    pub deterministic_digest: u64,
    pub deterministic_digest_hex: String,
    pub summary_text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbMatchPairInput {
    pub pair_id: String,
    pub profile_a: LoudnessProfile,
    pub profile_b: LoudnessProfile,
    pub mode: MatchMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbBatchReport {
    pub schema_version: u32,
    pub plans: BTreeMap<String, AbMatchPlan>,
    pub total_pairs: usize,
    pub matched_pairs: usize,
    pub clamped_pairs: usize,
    pub sanitized_pairs: usize,
    pub limiter_warning_pairs: usize,
    pub batch_digest: u64,
    pub batch_digest_hex: String,
    pub summary_text: String,
}

#[derive(Clone, Debug)]
struct NormalizedProfile {
    label: String,
    integrated_lufs: f64,
    effective_peak_dbtp: f64,
    loudness_range_lu: Option<f64>,
    short_term_lufs: Option<f64>,
    sanitized_fields: BTreeSet<SanitizedField>,
}

#[must_use]
pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[must_use]
pub fn sanitize_finite(value: f64, fallback: f64) -> (f64, bool) {
    if value.is_finite() {
        (normalize_zero(value), false)
    } else {
        (normalize_zero(fallback), true)
    }
}

pub fn compute_lufs_delta(source_lufs: f64, target_lufs: f64) -> Result<f64, MatcherError> {
    if !source_lufs.is_finite() {
        return Err(MatcherError::NonFiniteInput {
            field: "source_lufs",
        });
    }
    if !target_lufs.is_finite() {
        return Err(MatcherError::NonFiniteInput {
            field: "target_lufs",
        });
    }
    let delta = target_lufs - source_lufs;
    if !delta.is_finite() {
        return Err(MatcherError::OutOfRange {
            field: "delta_lufs",
            detail: String::from("LUFS 差值溢出为非有限值"),
        });
    }
    Ok(normalize_zero(delta))
}

pub fn db_to_linear_gain(gain_db: f64) -> Result<f64, MatcherError> {
    if !gain_db.is_finite() {
        return Err(MatcherError::NonFiniteInput { field: "gain_db" });
    }
    if !(MIN_VALID_LUFS..=MAX_MAX_GAIN_STEP_DB).contains(&gain_db) {
        return Err(MatcherError::OutOfRange {
            field: "gain_db",
            detail: format!("数值 {gain_db:.3} dB 不在 [{MIN_VALID_LUFS:.1}, {MAX_MAX_GAIN_STEP_DB:.1}] 范围内"),
        });
    }
    let linear = 10.0_f64.powf(gain_db / 20.0);
    if !linear.is_finite() || linear < 0.0 {
        return Err(MatcherError::OutOfRange {
            field: "linear_gain",
            detail: String::from("线性增益换算结果非法"),
        });
    }
    Ok(normalize_zero(linear))
}

pub fn plan_ab_loudness_match(
    pair_id: &str,
    profile_a: &LoudnessProfile,
    profile_b: &LoudnessProfile,
    mode: MatchMode,
    policy: &MatchPolicy,
) -> Result<AbMatchPlan, MatcherError> {
    validate_identifier("pair_id", pair_id)?;
    policy.validate()?;

    let norm_a = normalize_profile(LoudnessSlot::A, profile_a, policy)?;
    let norm_b = normalize_profile(LoudnessSlot::B, profile_b, policy)?;

    let (target_a, target_b) = resolve_targets(&norm_a, &norm_b, mode, policy)?;
    let effective_ceiling = policy.effective_ceiling_dbtp();

    let slot_a = build_slot_plan(LoudnessSlot::A, &norm_a, target_a, effective_ceiling, policy)?;
    let slot_b = build_slot_plan(LoudnessSlot::B, &norm_b, target_b, effective_ceiling, policy)?;

    let raw_ab_diff_lu = normalize_zero(norm_b.integrated_lufs - norm_a.integrated_lufs);
    let projected_ab_diff_lu = normalize_zero(slot_b.projected_lufs - slot_a.projected_lufs);

    let any_sanitized = !slot_a.sanitized_fields.is_empty() || !slot_b.sanitized_fields.is_empty();
    let any_clamped = has_limiting_clamp(&slot_a) || has_limiting_clamp(&slot_b);
    let any_requires_limiter = slot_a.requires_limiter || slot_b.requires_limiter;
    let is_fully_matched = slot_a.is_matched && slot_b.is_matched;

    let warnings = build_warnings(&slot_a, &slot_b, effective_ceiling);

    let digest = compute_plan_digest(
        pair_id,
        mode,
        policy,
        raw_ab_diff_lu,
        projected_ab_diff_lu,
        &norm_a,
        &norm_b,
        &slot_a,
        &slot_b,
        &warnings,
    );
    let digest_hex = format!("{digest:016x}");
    let summary_text = format!(
        "配对[{pair_id}] 模式[{}] 原始差值{raw_ab_diff_lu:+.2} LU A增益{:+.2} dB B增益{:+.2} dB 残留差值{projected_ab_diff_lu:+.2} LU 摘要{digest_hex}",
        mode.label_zh(),
        slot_a.applied_gain_db,
        slot_b.applied_gain_db,
    );

    let plan = AbMatchPlan {
        schema_version: SCHEMA_VERSION,
        pair_id: String::from(pair_id),
        mode,
        raw_ab_diff_lu,
        projected_ab_diff_lu,
        effective_ceiling_dbtp: effective_ceiling,
        slot_a,
        slot_b,
        is_fully_matched,
        any_sanitized,
        any_clamped,
        any_requires_limiter,
        warnings,
        deterministic_digest: digest,
        deterministic_digest_hex: digest_hex,
        summary_text,
    };

    validate_plan_invariants(&plan, policy)?;
    Ok(plan)
}

pub fn plan_ab_batch(
    pairs: &[AbMatchPairInput],
    policy: &MatchPolicy,
) -> Result<AbBatchReport, MatcherError> {
    if pairs.len() > MAX_BATCH_PAIRS {
        return Err(MatcherError::BatchTooLarge {
            count: pairs.len(),
            max: MAX_BATCH_PAIRS,
        });
    }
    policy.validate()?;

    let mut plans = BTreeMap::new();
    let mut matched_pairs = 0_usize;
    let mut clamped_pairs = 0_usize;
    let mut sanitized_pairs = 0_usize;
    let mut limiter_warning_pairs = 0_usize;

    for pair in pairs {
        if plans.contains_key(&pair.pair_id) {
            return Err(MatcherError::DuplicatePairId {
                pair_id: pair.pair_id.clone(),
            });
        }
        let plan = plan_ab_loudness_match(
            &pair.pair_id,
            &pair.profile_a,
            &pair.profile_b,
            pair.mode,
            policy,
        )?;
        if plan.is_fully_matched {
            matched_pairs += 1;
        }
        if plan.any_clamped {
            clamped_pairs += 1;
        }
        if plan.any_sanitized {
            sanitized_pairs += 1;
        }
        if plan.any_requires_limiter {
            limiter_warning_pairs += 1;
        }
        plans.insert(pair.pair_id.clone(), plan);
    }

    let mut hasher = FnvHasher::new();
    hasher.write_u32(SCHEMA_VERSION);
    hasher.write_usize(plans.len());
    for (id, plan) in &plans {
        hasher.write_str(id);
        hasher.write_u64(plan.deterministic_digest);
    }
    let batch_digest = hasher.finish();
    let batch_digest_hex = format!("{batch_digest:016x}");
    let total_pairs = plans.len();
    let summary_text = format!(
        "批处理共{total_pairs}组 匹配完成{matched_pairs}组 限幅或钳位{clamped_pairs}组 清洗{sanitized_pairs}组 需限幅器{limiter_warning_pairs}组 摘要{batch_digest_hex}"
    );

    Ok(AbBatchReport {
        schema_version: SCHEMA_VERSION,
        plans,
        total_pairs,
        matched_pairs,
        clamped_pairs,
        sanitized_pairs,
        limiter_warning_pairs,
        batch_digest,
        batch_digest_hex,
        summary_text,
    })
}

pub fn validate_plan_invariants(
    plan: &AbMatchPlan,
    policy: &MatchPolicy,
) -> Result<(), MatcherError> {
    if plan.schema_version != SCHEMA_VERSION {
        return Err(MatcherError::InternalInvariant {
            detail: String::from("规划结果模式版本不匹配"),
        });
    }
    let values = [
        plan.raw_ab_diff_lu,
        plan.projected_ab_diff_lu,
        plan.effective_ceiling_dbtp,
        plan.slot_a.input_lufs,
        plan.slot_a.input_peak_dbtp,
        plan.slot_a.target_lufs,
        plan.slot_a.raw_delta_lufs,
        plan.slot_a.applied_gain_db,
        plan.slot_a.linear_gain,
        plan.slot_a.projected_lufs,
        plan.slot_a.projected_peak_dbtp,
        plan.slot_a.headroom_db,
        plan.slot_a.residual_delta_lu,
        plan.slot_a.limiter_reduction_db,
        plan.slot_b.input_lufs,
        plan.slot_b.input_peak_dbtp,
        plan.slot_b.target_lufs,
        plan.slot_b.raw_delta_lufs,
        plan.slot_b.applied_gain_db,
        plan.slot_b.linear_gain,
        plan.slot_b.projected_lufs,
        plan.slot_b.projected_peak_dbtp,
        plan.slot_b.headroom_db,
        plan.slot_b.residual_delta_lu,
        plan.slot_b.limiter_reduction_db,
    ];
    for value in values {
        if !value.is_finite() {
            return Err(MatcherError::InternalInvariant {
                detail: String::from("规划结果包含非有限数值"),
            });
        }
    }
    for slot in [&plan.slot_a, &plan.slot_b] {
        if slot.applied_gain_db > policy.max_boost_db + EPSILON_DB {
            return Err(MatcherError::InternalInvariant {
                detail: String::from("应用增益超过允许提升上限"),
            });
        }
        if slot.applied_gain_db < -policy.max_cut_db - EPSILON_DB {
            return Err(MatcherError::InternalInvariant {
                detail: String::from("应用增益低于允许衰减下限"),
            });
        }
        if slot.linear_gain < 0.0 {
            return Err(MatcherError::InternalInvariant {
                detail: String::from("线性增益不能为负数"),
            });
        }
        if slot.limiter_reduction_db < 0.0 {
            return Err(MatcherError::InternalInvariant {
                detail: String::from("限幅器衰减量不能为负数"),
            });
        }
    }
    Ok(())
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), MatcherError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(MatcherError::EmptyIdentifier { field });
    }
    let char_count = value.chars().count();
    if char_count > MAX_PAIR_ID_LEN {
        return Err(MatcherError::IdentifierTooLong {
            field,
            len: char_count,
            max: MAX_PAIR_ID_LEN,
        });
    }
    Ok(())
}

fn ensure_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MatcherError> {
    if !value.is_finite() {
        return Err(MatcherError::NonFiniteInput { field });
    }
    if value < min || value > max {
        return Err(MatcherError::OutOfRange {
            field,
            detail: format!("数值 {value:.3} 不在 [{min:.1}, {max:.1}] 范围内"),
        });
    }
    Ok(())
}

fn normalize_profile(
    slot: LoudnessSlot,
    profile: &LoudnessProfile,
    policy: &MatchPolicy,
) -> Result<NormalizedProfile, MatcherError> {
    let label_field = match slot {
        LoudnessSlot::A => "profile_a.label",
        LoudnessSlot::B => "profile_b.label",
    };
    validate_identifier(label_field, &profile.label)?;

    let mut sanitized_fields = BTreeSet::new();

    let integrated_lufs = handle_scalar(
        match slot {
            LoudnessSlot::A => "profile_a.integrated_lufs",
            LoudnessSlot::B => "profile_b.integrated_lufs",
        },
        profile.integrated_lufs,
        policy.silence_floor_lufs,
        MIN_VALID_LUFS,
        MAX_VALID_LUFS,
        policy.non_finite_policy,
        SanitizedField::IntegratedLufs,
        &mut sanitized_fields,
    )?;

    let true_peak_dbtp = handle_scalar(
        match slot {
            LoudnessSlot::A => "profile_a.true_peak_dbtp",
            LoudnessSlot::B => "profile_b.true_peak_dbtp",
        },
        profile.true_peak_dbtp,
        0.0,
        MIN_TRUE_PEAK_DBTP,
        MAX_TRUE_PEAK_DBTP,
        policy.non_finite_policy,
        SanitizedField::TruePeakDbtp,
        &mut sanitized_fields,
    )?;

    let sample_peak_dbfs = match profile.sample_peak_dbfs {
        Some(value) => Some(handle_scalar(
            match slot {
                LoudnessSlot::A => "profile_a.sample_peak_dbfs",
                LoudnessSlot::B => "profile_b.sample_peak_dbfs",
            },
            value,
            0.0,
            MIN_TRUE_PEAK_DBTP,
            MAX_TRUE_PEAK_DBTP,
            policy.non_finite_policy,
            SanitizedField::SamplePeakDbfs,
            &mut sanitized_fields,
        )?),
        None => None,
    };

    let loudness_range_lu = match profile.loudness_range_lu {
        Some(value) => Some(handle_scalar(
            match slot {
                LoudnessSlot::A => "profile_a.loudness_range_lu",
                LoudnessSlot::B => "profile_b.loudness_range_lu",
            },
            value,
            0.0,
            0.0,
            60.0,
            policy.non_finite_policy,
            SanitizedField::LoudnessRangeLu,
            &mut sanitized_fields,
        )?),
        None => None,
    };

    let short_term_lufs = match profile.short_term_lufs {
        Some(value) => Some(handle_scalar(
            match slot {
                LoudnessSlot::A => "profile_a.short_term_lufs",
                LoudnessSlot::B => "profile_b.short_term_lufs",
            },
            value,
            policy.silence_floor_lufs,
            MIN_VALID_LUFS,
            MAX_VALID_LUFS,
            policy.non_finite_policy,
            SanitizedField::ShortTermLufs,
            &mut sanitized_fields,
        )?),
        None => None,
    };

    let effective_peak_dbtp = match sample_peak_dbfs {
        Some(sample_peak) => true_peak_dbtp.max(sample_peak),
        None => true_peak_dbtp,
    };

    Ok(NormalizedProfile {
        label: profile.label.clone(),
        integrated_lufs: normalize_zero(integrated_lufs),
        effective_peak_dbtp: normalize_zero(effective_peak_dbtp),
        loudness_range_lu: loudness_range_lu.map(normalize_zero),
        short_term_lufs: short_term_lufs.map(normalize_zero),
        sanitized_fields,
    })
}

fn handle_scalar(
    field: &'static str,
    raw_value: f64,
    fallback: f64,
    min: f64,
    max: f64,
    non_finite_policy: NonFinitePolicy,
    tag: SanitizedField,
    sanitized_fields: &mut BTreeSet<SanitizedField>,
) -> Result<f64, MatcherError> {
    if !raw_value.is_finite() {
        return match non_finite_policy {
            NonFinitePolicy::Reject => Err(MatcherError::NonFiniteInput { field }),
            NonFinitePolicy::SanitizeToSafe => {
                sanitized_fields.insert(tag);
                Ok(normalize_zero(fallback.clamp(min, max)))
            }
        };
    }
    if raw_value < min || raw_value > max {
        return match non_finite_policy {
            NonFinitePolicy::Reject => Err(MatcherError::OutOfRange {
                field,
                detail: format!("数值 {raw_value:.3} 不在 [{min:.1}, {max:.1}] 范围内"),
            }),
            NonFinitePolicy::SanitizeToSafe => {
                sanitized_fields.insert(tag);
                Ok(normalize_zero(raw_value.clamp(min, max)))
            }
        };
    }
    Ok(normalize_zero(raw_value))
}

fn resolve_targets(
    norm_a: &NormalizedProfile,
    norm_b: &NormalizedProfile,
    mode: MatchMode,
    policy: &MatchPolicy,
) -> Result<(f64, f64), MatcherError> {
    match mode {
        MatchMode::MatchAToB => Ok((norm_b.integrated_lufs, norm_b.integrated_lufs)),
        MatchMode::MatchBToA => Ok((norm_a.integrated_lufs, norm_a.integrated_lufs)),
        MatchMode::MatchBothToLower => {
            let lower = norm_a.integrated_lufs.min(norm_b.integrated_lufs);
            Ok((normalize_zero(lower), normalize_zero(lower)))
        }
        MatchMode::MatchBothToTarget { target_lufs } => {
            if !target_lufs.is_finite() {
                return match policy.non_finite_policy {
                    NonFinitePolicy::Reject => Err(MatcherError::NonFiniteInput {
                        field: "mode.target_lufs",
                    }),
                    NonFinitePolicy::SanitizeToSafe => {
                        let safe = norm_a
                            .integrated_lufs
                            .min(norm_b.integrated_lufs)
                            .clamp(policy.silence_floor_lufs, MAX_VALID_LUFS);
                        Ok((normalize_zero(safe), normalize_zero(safe)))
                    }
                };
            }
            ensure_finite_range(
                "mode.target_lufs",
                target_lufs,
                MIN_VALID_LUFS,
                MAX_VALID_LUFS,
            )?;
            let normalized = normalize_zero(target_lufs);
            Ok((normalized, normalized))
        }
    }
}

fn build_slot_plan(
    slot: LoudnessSlot,
    profile: &NormalizedProfile,
    target_lufs: f64,
    effective_ceiling_dbtp: f64,
    policy: &MatchPolicy,
) -> Result<SlotGainPlan, MatcherError> {
    let raw_delta_lufs = compute_lufs_delta(profile.integrated_lufs, target_lufs)?;
    let mut clamp_reasons = BTreeSet::new();

    if !profile.sanitized_fields.is_empty() {
        clamp_reasons.insert(GainClampReason::NonFiniteSanitized);
    }

    let mut applied_gain_db = raw_delta_lufs;
    let is_silent = profile.integrated_lufs <= policy.silence_floor_lufs + EPSILON_DB;

    if is_silent && applied_gain_db > 0.0 {
        applied_gain_db = 0.0;
        clamp_reasons.insert(GainClampReason::SilenceFloor);
    } else if raw_delta_lufs.abs() <= policy.deadband_lu + EPSILON_DB {
        applied_gain_db = 0.0;
        if raw_delta_lufs.abs() > EPSILON_DB {
            clamp_reasons.insert(GainClampReason::DeadbandBypass);
        }
    } else {
        if applied_gain_db > policy.max_boost_db + EPSILON_DB {
            applied_gain_db = policy.max_boost_db;
            clamp_reasons.insert(GainClampReason::BoostLimit);
        } else if applied_gain_db < -policy.max_cut_db - EPSILON_DB {
            applied_gain_db = -policy.max_cut_db;
            clamp_reasons.insert(GainClampReason::CutLimit);
        }
    }

    let allowed_headroom_gain = effective_ceiling_dbtp - profile.effective_peak_dbtp;
    if applied_gain_db > allowed_headroom_gain + EPSILON_DB {
        if allowed_headroom_gain < -policy.max_cut_db {
            applied_gain_db = -policy.max_cut_db;
            clamp_reasons.insert(GainClampReason::CutLimit);
        } else {
            applied_gain_db = allowed_headroom_gain;
        }
        clamp_reasons.insert(GainClampReason::TruePeakHeadroom);
    }

    applied_gain_db = normalize_zero(applied_gain_db);
    let linear_gain = db_to_linear_gain(applied_gain_db)?;
    let projected_lufs = normalize_zero(profile.integrated_lufs + applied_gain_db);
    let projected_peak_dbtp = normalize_zero(profile.effective_peak_dbtp + applied_gain_db);
    let headroom_db = normalize_zero(effective_ceiling_dbtp - projected_peak_dbtp);
    let residual_delta_lu = normalize_zero(target_lufs - projected_lufs);

    let limiter_reduction_db = if projected_peak_dbtp > effective_ceiling_dbtp + EPSILON_DB {
        normalize_zero(projected_peak_dbtp - effective_ceiling_dbtp)
    } else {
        0.0
    };
    let requires_limiter = limiter_reduction_db > EPSILON_DB;
    let is_matched = residual_delta_lu.abs() <= policy.deadband_lu + EPSILON_DB;

    Ok(SlotGainPlan {
        slot,
        label: profile.label.clone(),
        input_lufs: profile.integrated_lufs,
        input_peak_dbtp: profile.effective_peak_dbtp,
        target_lufs,
        raw_delta_lufs,
        applied_gain_db,
        linear_gain,
        projected_lufs,
        projected_peak_dbtp,
        headroom_db,
        residual_delta_lu,
        limiter_reduction_db,
        requires_limiter,
        is_matched,
        clamp_reasons,
        sanitized_fields: profile.sanitized_fields.clone(),
    })
}

fn has_limiting_clamp(slot: &SlotGainPlan) -> bool {
    slot.clamp_reasons.iter().any(|reason| {
        matches!(
            reason,
            GainClampReason::SilenceFloor
                | GainClampReason::BoostLimit
                | GainClampReason::CutLimit
                | GainClampReason::TruePeakHeadroom
        )
    })
}

fn build_warnings(
    slot_a: &SlotGainPlan,
    slot_b: &SlotGainPlan,
    effective_ceiling_dbtp: f64,
) -> Vec<String> {
    let mut warnings = Vec::new();
    for slot in [slot_a, slot_b] {
        if !slot.sanitized_fields.is_empty() {
            let names: Vec<&'static str> = slot
                .sanitized_fields
                .iter()
                .map(|field| field.label_zh())
                .collect();
            warnings.push(format!(
                "{}存在异常数值已清洗：{}",
                slot.slot.label_zh(),
                names.join("、")
            ));
        }
        if slot.clamp_reasons.contains(&GainClampReason::SilenceFloor) {
            warnings.push(format!(
                "{}低于静音下限，已禁止自动提升增益",
                slot.slot.label_zh()
            ));
        }
        if slot
            .clamp_reasons
            .contains(&GainClampReason::TruePeakHeadroom)
        {
            warnings.push(format!(
                "{}受安全限幅裕量约束（天花板 {effective_ceiling_dbtp:.2} dBTP），实际增益已回调",
                slot.slot.label_zh()
            ));
        }
        if slot.requires_limiter {
            warnings.push(format!(
                "{}仍超出安全天花板 {:.2} dB，建议挂载真峰值限幅器",
                slot.slot.label_zh(),
                slot.limiter_reduction_db
            ));
        }
    }
    warnings
}

fn compute_plan_digest(
    pair_id: &str,
    mode: MatchMode,
    policy: &MatchPolicy,
    raw_ab_diff_lu: f64,
    projected_ab_diff_lu: f64,
    norm_a: &NormalizedProfile,
    norm_b: &NormalizedProfile,
    slot_a: &SlotGainPlan,
    slot_b: &SlotGainPlan,
    warnings: &[String],
) -> u64 {
    let mut hasher = FnvHasher::new();
    hasher.write_u32(SCHEMA_VERSION);
    hasher.write_str(pair_id);
    hasher.write_u8(mode.tag_byte());
    if let MatchMode::MatchBothToTarget { target_lufs } = mode {
        hasher.write_f64_canonical(target_lufs);
    }
    hasher.write_f64_canonical(policy.ceiling_dbtp);
    hasher.write_f64_canonical(policy.safety_margin_db);
    hasher.write_f64_canonical(policy.max_boost_db);
    hasher.write_f64_canonical(policy.max_cut_db);
    hasher.write_f64_canonical(policy.silence_floor_lufs);
    hasher.write_f64_canonical(policy.deadband_lu);
    hasher.write_u8(policy.non_finite_policy.tag_byte());
    hasher.write_f64_canonical(raw_ab_diff_lu);
    hasher.write_f64_canonical(projected_ab_diff_lu);
    hash_optional_f64(&mut hasher, norm_a.loudness_range_lu);
    hash_optional_f64(&mut hasher, norm_a.short_term_lufs);
    hash_optional_f64(&mut hasher, norm_b.loudness_range_lu);
    hash_optional_f64(&mut hasher, norm_b.short_term_lufs);
    hash_slot(&mut hasher, slot_a);
    hash_slot(&mut hasher, slot_b);
    hasher.write_usize(warnings.len());
    for warning in warnings {
        hasher.write_str(warning);
    }
    hasher.finish()
}

fn hash_optional_f64(hasher: &mut FnvHasher, value: Option<f64>) {
    match value {
        Some(v) => {
            hasher.write_u8(1);
            hasher.write_f64_canonical(v);
        }
        None => {
            hasher.write_u8(0);
        }
    }
}

fn hash_slot(hasher: &mut FnvHasher, slot: &SlotGainPlan) {
    hasher.write_u8(slot.slot.tag_byte());
    hasher.write_str(&slot.label);
    hasher.write_f64_canonical(slot.input_lufs);
    hasher.write_f64_canonical(slot.input_peak_dbtp);
    hasher.write_f64_canonical(slot.target_lufs);
    hasher.write_f64_canonical(slot.raw_delta_lufs);
    hasher.write_f64_canonical(slot.applied_gain_db);
    hasher.write_f64_canonical(slot.linear_gain);
    hasher.write_f64_canonical(slot.projected_lufs);
    hasher.write_f64_canonical(slot.projected_peak_dbtp);
    hasher.write_f64_canonical(slot.headroom_db);
    hasher.write_f64_canonical(slot.residual_delta_lu);
    hasher.write_f64_canonical(slot.limiter_reduction_db);
    hasher.write_u8(u8::from(slot.requires_limiter));
    hasher.write_u8(u8::from(slot.is_matched));
    hasher.write_usize(slot.clamp_reasons.len());
    for reason in &slot.clamp_reasons {
        hasher.write_u8(reason.tag_byte());
    }
    hasher.write_usize(slot.sanitized_fields.len());
    for field in &slot.sanitized_fields {
        hasher.write_u8(field.tag_byte());
    }
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    const fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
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

    fn write_f64_canonical(&mut self, value: f64) {
        let normalized = normalize_zero(value);
        self.write_bytes(&normalized.to_le_bytes());
    }

    const fn finish(&self) -> u64 {
        self.state
    }
}
