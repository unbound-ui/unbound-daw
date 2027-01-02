use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StemLoudnessError {
    EmptyStemBatch,
    EmptyStemId,
    DuplicateStemId(String),
    EmptyGroupId(String),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidTargetLufs(String),
    InvalidCeilingDbtp(String),
    InvalidToleranceLu(String),
    InvalidGainRange(String),
    InvalidSilenceThreshold(String),
    InvalidLimiterSpec(String),
    InvalidStemMetric {
        stem_id: String,
        field: &'static str,
    },
    MissingGroupDefinition(String),
    StrictCeilingConflict {
        subject: String,
        projected_peak_dbtp: String,
        ceiling_dbtp: String,
    },
}

impl StemLoudnessError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EmptyStemBatch => "批量分轨列表为空，无法执行归一化规划",
            Self::EmptyStemId => "分轨标识不能为空",
            Self::DuplicateStemId(_) => "存在重复的分轨标识",
            Self::EmptyGroupId(_) => "联动编组标识不能为空",
            Self::InvalidSampleRate(_) => "分轨采样率必须大于 0 Hz 且为合理范围",
            Self::InvalidChannelCount(_) => "分轨声道数必须介于 1 至 64 之间",
            Self::InvalidTargetLufs(_) => "目标响度 LUFS 必须为有限数值且位于 -70.0 至 0.0 之间",
            Self::InvalidCeilingDbtp(_) => "峰值天花板 dBTP 必须为有限数值且位于 -24.0 至 0.0 之间",
            Self::InvalidToleranceLu(_) => "响度容差 LU 必须为有限非负数且不超过 12.0",
            Self::InvalidGainRange(_) => "最大提升或衰减增益配置非法",
            Self::InvalidSilenceThreshold(_) => "静音跳过阈值必须为有限数值且不高于 -20.0",
            Self::InvalidLimiterSpec(_) => "砖墙限幅器参数配置非法",
            Self::InvalidStemMetric { .. } => "分轨测量指标包含非有限数值或非法值",
            Self::MissingGroupDefinition(_) => "分轨引用了未定义的联动编组",
            Self::StrictCeilingConflict { .. } => "目标响度与峰值天花板发生严格冲突，已拒绝处理",
        }
    }
}

impl fmt::Display for StemLoudnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyStemBatch => f.write_str("批量分轨列表为空，无法执行归一化规划"),
            Self::EmptyStemId => f.write_str("分轨标识不能为空"),
            Self::DuplicateStemId(id) => write!(f, "存在重复的分轨标识：{id}"),
            Self::EmptyGroupId(id) => write!(f, "分轨 {id} 的联动编组标识不能为空"),
            Self::InvalidSampleRate(sr) => {
                write!(f, "分轨采样率非法：{sr} Hz，允许范围为 8000 至 768000 Hz")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "分轨声道数非法：{ch}，允许范围为 1 至 64")
            }
            Self::InvalidTargetLufs(val) => {
                write!(
                    f,
                    "目标响度 LUFS 非法：{val}，要求为 -70.0 至 0.0 之间的有限数值"
                )
            }
            Self::InvalidCeilingDbtp(val) => {
                write!(
                    f,
                    "峰值天花板 dBTP 非法：{val}，要求为 -24.0 至 0.0 之间的有限数值"
                )
            }
            Self::InvalidToleranceLu(val) => {
                write!(
                    f,
                    "响度容差 LU 非法：{val}，要求为 0.0 至 12.0 之间的有限数值"
                )
            }
            Self::InvalidGainRange(detail) => {
                write!(f, "增益限制范围非法：{detail}")
            }
            Self::InvalidSilenceThreshold(detail) => {
                write!(f, "静音跳过阈值非法：{detail}")
            }
            Self::InvalidLimiterSpec(detail) => {
                write!(f, "砖墙限幅器参数非法：{detail}")
            }
            Self::InvalidStemMetric { stem_id, field } => {
                write!(f, "分轨 {stem_id} 的测量指标 {field} 包含非有限或非法数值")
            }
            Self::MissingGroupDefinition(group_id) => {
                write!(f, "引用了未定义的联动编组：{group_id}")
            }
            Self::StrictCeilingConflict {
                subject,
                projected_peak_dbtp,
                ceiling_dbtp,
            } => write!(
                f,
                "对象 {subject} 触发严格峰值天花板冲突：预测峰值 {projected_peak_dbtp} dBTP 超过天花板 {ceiling_dbtp} dBTP"
            ),
        }
    }
}

impl Error for StemLoudnessError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemNormalizeScope {
    Disabled,
    IndependentPerStem,
    LinkedGroupCommonGain,
    HybridIndependentAndGrouped,
}

impl StemNormalizeScope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭归一化",
            Self::IndependentPerStem => "独立分轨归一化",
            Self::LinkedGroupCommonGain => "联动编组共增益归一化",
            Self::HybridIndependentAndGrouped => "混合模式（编组联动+散轨独立）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkedGroupMeasureMode {
    EnergySumEquivalent,
    LoudestStemAnchor,
    AverageActiveLoudness,
}

impl LinkedGroupMeasureMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EnergySumEquivalent => "能量求和等效响度",
            Self::LoudestStemAnchor => "最响分轨锚点",
            Self::AverageActiveLoudness => "活跃分轨能量均值",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeakCeilingStrategy {
    AttenuateGainOnly,
    EngageBrickwallLimiter,
    HybridAttenuateThenLimit,
    StrictReject,
}

impl PeakCeilingStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AttenuateGainOnly => "仅衰减增益保护天花板",
            Self::EngageBrickwallLimiter => "启用砖墙限幅器",
            Self::HybridAttenuateThenLimit => "混合策略（先轻度限幅后衰减增益）",
            Self::StrictReject => "严格拒绝冲突",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictResolutionOutcome {
    NoConflict,
    AttenuatedToCeiling,
    LimitedAtCeiling,
    HybridAttenuatedAndLimited,
    RejectedConflict,
    Skipped,
}

impl ConflictResolutionOutcome {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoConflict => "无冲突",
            Self::AttenuatedToCeiling => "已衰减至峰值天花板",
            Self::LimitedAtCeiling => "已启用砖墙限幅保护",
            Self::HybridAttenuatedAndLimited => "混合衰减与砖墙限幅",
            Self::RejectedConflict => "严格冲突已拒绝",
            Self::Skipped => "已跳过",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SilenceSkipDecision {
    Active,
    SkippedBelowLoudnessThreshold,
    SkippedBelowPeakThreshold,
    SkippedZeroDuration,
    SkippedExplicitBypass,
    SkippedNormalizationDisabled,
}

impl SilenceSkipDecision {
    pub fn is_skipped(self) -> bool {
        !matches!(self, Self::Active)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "参与归一化",
            Self::SkippedBelowLoudnessThreshold => "低于静音响度阈值已跳过",
            Self::SkippedBelowPeakThreshold => "低于静音峰值阈值已跳过",
            Self::SkippedZeroDuration => "时长为零帧已跳过",
            Self::SkippedExplicitBypass => "显式旁通已跳过",
            Self::SkippedNormalizationDisabled => "归一化已关闭",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallLimiterSpec {
    pub ceiling_dbtp: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub lookahead_ms: f64,
    pub oversampling_factor: u8,
    pub max_allowed_gr_db: f64,
    pub soft_knee_db: f64,
}

impl BrickwallLimiterSpec {
    pub fn default_true_peak(ceiling_dbtp: f64) -> Self {
        Self {
            ceiling_dbtp,
            attack_ms: 0.5,
            release_ms: 45.0,
            lookahead_ms: 2.0,
            oversampling_factor: 4,
            max_allowed_gr_db: 3.0,
            soft_knee_db: 0.5,
        }
    }

    pub fn validate(&self) -> Result<(), StemLoudnessError> {
        if !self.ceiling_dbtp.is_finite() || self.ceiling_dbtp < -24.0 || self.ceiling_dbtp > 0.0 {
            return Err(StemLoudnessError::InvalidCeilingDbtp(format!(
                "{:.2}",
                self.ceiling_dbtp
            )));
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > 20.0 {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "启动时间必须位于 0.0 至 20.0 ms".to_string(),
            ));
        }
        if !self.release_ms.is_finite() || self.release_ms < 1.0 || self.release_ms > 1000.0 {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "释放时间必须位于 1.0 至 1000.0 ms".to_string(),
            ));
        }
        if !self.lookahead_ms.is_finite() || self.lookahead_ms < 0.0 || self.lookahead_ms > 20.0 {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "前瞻缓冲时间必须位于 0.0 至 20.0 ms".to_string(),
            ));
        }
        let os_valid = matches!(self.oversampling_factor, 1 | 2 | 4 | 8);
        if !os_valid {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "过采样倍率仅支持 1、2、4 或 8".to_string(),
            ));
        }
        if !self.max_allowed_gr_db.is_finite()
            || self.max_allowed_gr_db < 0.0
            || self.max_allowed_gr_db > 18.0
        {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "最大允许增益衰减必须位于 0.0 至 18.0 dB".to_string(),
            ));
        }
        if !self.soft_knee_db.is_finite() || self.soft_knee_db < 0.0 || self.soft_knee_db > 6.0 {
            return Err(StemLoudnessError::InvalidLimiterSpec(
                "软拐点宽度必须位于 0.0 至 6.0 dB".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemNormalizePolicy {
    pub scope: StemNormalizeScope,
    pub group_measure_mode: LinkedGroupMeasureMode,
    pub target_lufs: f64,
    pub ceiling_dbtp: f64,
    pub loudness_tolerance_lu: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub silence_lufs_threshold: f64,
    pub silence_peak_threshold_dbtp: f64,
    pub ceiling_strategy: PeakCeilingStrategy,
    pub limiter_spec: BrickwallLimiterSpec,
    pub enforce_group_balance_under_conflict: bool,
}

impl StemNormalizePolicy {
    pub fn default_streaming_policy() -> Self {
        let ceiling = -1.0;
        Self {
            scope: StemNormalizeScope::HybridIndependentAndGrouped,
            group_measure_mode: LinkedGroupMeasureMode::EnergySumEquivalent,
            target_lufs: -14.0,
            ceiling_dbtp: ceiling,
            loudness_tolerance_lu: 1.0,
            max_boost_db: 18.0,
            max_cut_db: 24.0,
            silence_lufs_threshold: -60.0,
            silence_peak_threshold_dbtp: -54.0,
            ceiling_strategy: PeakCeilingStrategy::HybridAttenuateThenLimit,
            limiter_spec: BrickwallLimiterSpec::default_true_peak(ceiling),
            enforce_group_balance_under_conflict: true,
        }
    }

    pub fn default_broadcast_ebu_r128_policy() -> Self {
        let ceiling = -1.0;
        Self {
            scope: StemNormalizeScope::LinkedGroupCommonGain,
            group_measure_mode: LinkedGroupMeasureMode::EnergySumEquivalent,
            target_lufs: -23.0,
            ceiling_dbtp: ceiling,
            loudness_tolerance_lu: 0.5,
            max_boost_db: 20.0,
            max_cut_db: 24.0,
            silence_lufs_threshold: -65.0,
            silence_peak_threshold_dbtp: -60.0,
            ceiling_strategy: PeakCeilingStrategy::AttenuateGainOnly,
            limiter_spec: BrickwallLimiterSpec::default_true_peak(ceiling),
            enforce_group_balance_under_conflict: true,
        }
    }

    pub fn default_film_archive_policy() -> Self {
        let ceiling = -2.0;
        Self {
            scope: StemNormalizeScope::LinkedGroupCommonGain,
            group_measure_mode: LinkedGroupMeasureMode::LoudestStemAnchor,
            target_lufs: -24.0,
            ceiling_dbtp: ceiling,
            loudness_tolerance_lu: 1.0,
            max_boost_db: 16.0,
            max_cut_db: 24.0,
            silence_lufs_threshold: -68.0,
            silence_peak_threshold_dbtp: -60.0,
            ceiling_strategy: PeakCeilingStrategy::StrictReject,
            limiter_spec: BrickwallLimiterSpec::default_true_peak(ceiling),
            enforce_group_balance_under_conflict: true,
        }
    }

    pub fn validate(&self) -> Result<(), StemLoudnessError> {
        if !self.target_lufs.is_finite() || self.target_lufs < -70.0 || self.target_lufs > 0.0 {
            return Err(StemLoudnessError::InvalidTargetLufs(format!(
                "{:.2}",
                self.target_lufs
            )));
        }
        if !self.ceiling_dbtp.is_finite() || self.ceiling_dbtp < -24.0 || self.ceiling_dbtp > 0.0 {
            return Err(StemLoudnessError::InvalidCeilingDbtp(format!(
                "{:.2}",
                self.ceiling_dbtp
            )));
        }
        if !self.loudness_tolerance_lu.is_finite()
            || self.loudness_tolerance_lu < 0.0
            || self.loudness_tolerance_lu > 12.0
        {
            return Err(StemLoudnessError::InvalidToleranceLu(format!(
                "{:.2}",
                self.loudness_tolerance_lu
            )));
        }
        if !self.max_boost_db.is_finite() || self.max_boost_db < 0.0 || self.max_boost_db > 48.0 {
            return Err(StemLoudnessError::InvalidGainRange(
                "最大提升增益必须位于 0.0 至 48.0 dB".to_string(),
            ));
        }
        if !self.max_cut_db.is_finite() || self.max_cut_db < 0.0 || self.max_cut_db > 72.0 {
            return Err(StemLoudnessError::InvalidGainRange(
                "最大衰减增益必须位于 0.0 至 72.0 dB".to_string(),
            ));
        }
        if !self.silence_lufs_threshold.is_finite()
            || self.silence_lufs_threshold < -120.0
            || self.silence_lufs_threshold > -20.0
        {
            return Err(StemLoudnessError::InvalidSilenceThreshold(
                "静音响度阈值必须位于 -120.0 至 -20.0 LUFS".to_string(),
            ));
        }
        if !self.silence_peak_threshold_dbtp.is_finite()
            || self.silence_peak_threshold_dbtp < -120.0
            || self.silence_peak_threshold_dbtp > -20.0
        {
            return Err(StemLoudnessError::InvalidSilenceThreshold(
                "静音峰值阈值必须位于 -120.0 至 -20.0 dBTP".to_string(),
            ));
        }
        self.limiter_spec.validate()?;
        Ok(())
    }

    pub fn fingerprint(&self) -> String {
        let mut h = FnvHasher::new();
        h.write_u8(self.scope as u8);
        h.write_u8(self.group_measure_mode as u8);
        h.write_f64(self.target_lufs);
        h.write_f64(self.ceiling_dbtp);
        h.write_f64(self.loudness_tolerance_lu);
        h.write_f64(self.max_boost_db);
        h.write_f64(self.max_cut_db);
        h.write_f64(self.silence_lufs_threshold);
        h.write_f64(self.silence_peak_threshold_dbtp);
        h.write_u8(self.ceiling_strategy as u8);
        h.write_f64(self.limiter_spec.ceiling_dbtp);
        h.write_f64(self.limiter_spec.max_allowed_gr_db);
        h.write_u8(self.limiter_spec.oversampling_factor);
        h.write_u8(u8::from(self.enforce_group_balance_under_conflict));
        format!("stem-pol-v1:{:016x}", h.finish())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemRenderInput {
    pub stem_id: String,
    pub display_name: String,
    pub group_id: Option<String>,
    pub channel_count: u16,
    pub sample_rate_hz: u32,
    pub duration_frames: u64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
    pub explicit_bypass: bool,
}

impl StemRenderInput {
    pub fn validate(&self) -> Result<(), StemLoudnessError> {
        if self.stem_id.trim().is_empty() {
            return Err(StemLoudnessError::EmptyStemId);
        }
        if let Some(group_id) = &self.group_id
            && group_id.trim().is_empty()
        {
            return Err(StemLoudnessError::EmptyGroupId(self.stem_id.clone()));
        }
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 768_000 {
            return Err(StemLoudnessError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channel_count == 0 || self.channel_count > 64 {
            return Err(StemLoudnessError::InvalidChannelCount(self.channel_count));
        }
        if !self.integrated_lufs.is_finite() {
            return Err(StemLoudnessError::InvalidStemMetric {
                stem_id: self.stem_id.clone(),
                field: "integrated_lufs",
            });
        }
        if !self.true_peak_dbtp.is_finite() {
            return Err(StemLoudnessError::InvalidStemMetric {
                stem_id: self.stem_id.clone(),
                field: "true_peak_dbtp",
            });
        }
        if !self.loudness_range_lu.is_finite() || self.loudness_range_lu < 0.0 {
            return Err(StemLoudnessError::InvalidStemMetric {
                stem_id: self.stem_id.clone(),
                field: "loudness_range_lu",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemAuditEntry {
    pub stem_id: String,
    pub display_name: String,
    pub group_id: Option<String>,
    pub channel_count: u16,
    pub sample_rate_hz: u32,
    pub duration_frames: u64,
    pub input_lufs: f64,
    pub input_true_peak_dbtp: f64,
    pub input_lra_lu: f64,
    pub skip_decision: SilenceSkipDecision,
    pub scope_applied: StemNormalizeScope,
    pub requested_gain_db: f64,
    pub applied_gain_db: f64,
    pub applied_linear_gain: f64,
    pub conflict_outcome: ConflictResolutionOutcome,
    pub limiter_engaged: bool,
    pub estimated_max_gr_db: f64,
    pub output_estimated_lufs: f64,
    pub output_estimated_true_peak_dbtp: f64,
    pub within_loudness_tolerance: bool,
    pub within_ceiling: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupAuditSummary {
    pub group_id: String,
    pub member_count: usize,
    pub active_count: usize,
    pub skipped_count: usize,
    pub measure_mode: LinkedGroupMeasureMode,
    pub group_reference_lufs: Option<f64>,
    pub group_max_input_peak_dbtp: Option<f64>,
    pub requested_common_gain_db: f64,
    pub applied_common_gain_db: f64,
    pub conflict_outcome: ConflictResolutionOutcome,
    pub limiter_engaged: bool,
    pub estimated_max_gr_db: f64,
    pub balance_preserved: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchAuditManifest {
    pub policy_fingerprint: String,
    pub manifest_fingerprint: String,
    pub total_stems: usize,
    pub processed_count: usize,
    pub skipped_count: usize,
    pub attenuated_count: usize,
    pub limited_count: usize,
    pub hybrid_count: usize,
    pub rejected_count: usize,
    pub peak_violation_count: usize,
    pub loudness_shortfall_count: usize,
    pub groups: BTreeMap<String, GroupAuditSummary>,
    pub entries: BTreeMap<String, StemAuditEntry>,
    pub global_warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
struct ResolvedGainPlan {
    applied_gain_db: f64,
    conflict_outcome: ConflictResolutionOutcome,
    limiter_engaged: bool,
    estimated_max_gr_db: f64,
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: 0xcbf29ce484222325,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(0x100000001b3);
        }
    }

    fn write_u8(&mut self, val: u8) {
        self.write_bytes(&[val]);
    }

    fn write_u64(&mut self, val: u64) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_f64(&mut self, val: f64) {
        let normalized = if val == 0.0 { 0.0 } else { val };
        self.write_bytes(&normalized.to_bits().to_le_bytes());
    }

    fn write_str(&mut self, text: &str) {
        self.write_u64(text.len() as u64);
        self.write_bytes(text.as_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -150.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return -150.0;
    }
    20.0 * linear.log10()
}

pub fn sum_energy_lufs(levels_lufs: &[f64]) -> Option<f64> {
    let mut total_power = 0.0;
    let mut valid_count = 0usize;
    for &lvl in levels_lufs {
        if lvl.is_finite() && lvl > -140.0 {
            total_power += 10.0_f64.powf(lvl / 10.0);
            valid_count += 1;
        }
    }
    if valid_count == 0 || total_power <= 0.0 {
        return None;
    }
    Some(10.0 * total_power.log10())
}

pub fn average_energy_lufs(levels_lufs: &[f64]) -> Option<f64> {
    let mut total_power = 0.0;
    let mut valid_count = 0usize;
    for &lvl in levels_lufs {
        if lvl.is_finite() && lvl > -140.0 {
            total_power += 10.0_f64.powf(lvl / 10.0);
            valid_count += 1;
        }
    }
    if valid_count == 0 || total_power <= 0.0 {
        return None;
    }
    Some(10.0 * (total_power / valid_count as f64).log10())
}

pub fn classify_silence(
    stem: &StemRenderInput,
    policy: &StemNormalizePolicy,
) -> SilenceSkipDecision {
    if matches!(policy.scope, StemNormalizeScope::Disabled) {
        return SilenceSkipDecision::SkippedNormalizationDisabled;
    }
    if stem.explicit_bypass {
        return SilenceSkipDecision::SkippedExplicitBypass;
    }
    if stem.duration_frames == 0 {
        return SilenceSkipDecision::SkippedZeroDuration;
    }
    if stem.integrated_lufs <= policy.silence_lufs_threshold {
        return SilenceSkipDecision::SkippedBelowLoudnessThreshold;
    }
    if stem.true_peak_dbtp <= policy.silence_peak_threshold_dbtp {
        return SilenceSkipDecision::SkippedBelowPeakThreshold;
    }
    SilenceSkipDecision::Active
}

fn clamp_requested_gain(raw_gain_db: f64, policy: &StemNormalizePolicy) -> f64 {
    if raw_gain_db > policy.max_boost_db {
        policy.max_boost_db
    } else if raw_gain_db < -policy.max_cut_db {
        -policy.max_cut_db
    } else {
        raw_gain_db
    }
}

fn resolve_ceiling_conflict(
    subject: &str,
    max_input_peak_dbtp: f64,
    requested_gain_db: f64,
    policy: &StemNormalizePolicy,
) -> Result<(ResolvedGainPlan, Vec<String>), StemLoudnessError> {
    let mut warnings = Vec::new();
    let effective_ceiling = policy.ceiling_dbtp.min(policy.limiter_spec.ceiling_dbtp);
    let projected_peak = max_input_peak_dbtp + requested_gain_db;
    let overshoot = projected_peak - effective_ceiling;

    if overshoot <= 1e-9 {
        return Ok((
            ResolvedGainPlan {
                applied_gain_db: requested_gain_db,
                conflict_outcome: ConflictResolutionOutcome::NoConflict,
                limiter_engaged: false,
                estimated_max_gr_db: 0.0,
            },
            warnings,
        ));
    }

    match policy.ceiling_strategy {
        PeakCeilingStrategy::AttenuateGainOnly => {
            let safe_gain = (effective_ceiling - max_input_peak_dbtp).min(requested_gain_db);
            warnings.push(format!(
                "对象 {subject} 预测峰值 {projected_peak:.2} dBTP 超过天花板 {effective_ceiling:.2} dBTP，已衰减增益 {overshoot:.2} dB 以保护峰值"
            ));
            Ok((
                ResolvedGainPlan {
                    applied_gain_db: safe_gain,
                    conflict_outcome: ConflictResolutionOutcome::AttenuatedToCeiling,
                    limiter_engaged: false,
                    estimated_max_gr_db: 0.0,
                },
                warnings,
            ))
        }
        PeakCeilingStrategy::EngageBrickwallLimiter => {
            if overshoot > policy.limiter_spec.max_allowed_gr_db {
                warnings.push(format!(
                    "对象 {subject} 砖墙限幅预计衰减 {overshoot:.2} dB，已超出建议上限 {:.2} dB，建议检查瞬态",
                    policy.limiter_spec.max_allowed_gr_db
                ));
            } else {
                warnings.push(format!(
                    "对象 {subject} 已启用 {}x 过采样砖墙限幅器，预计最大衰减 {overshoot:.2} dB",
                    policy.limiter_spec.oversampling_factor
                ));
            }
            Ok((
                ResolvedGainPlan {
                    applied_gain_db: requested_gain_db,
                    conflict_outcome: ConflictResolutionOutcome::LimitedAtCeiling,
                    limiter_engaged: true,
                    estimated_max_gr_db: overshoot,
                },
                warnings,
            ))
        }
        PeakCeilingStrategy::HybridAttenuateThenLimit => {
            let budget = policy.limiter_spec.max_allowed_gr_db;
            if overshoot <= budget {
                warnings.push(format!(
                    "对象 {subject} 处于混合限幅预算内（{overshoot:.2} <= {budget:.2} dB），已启用砖墙限幅器"
                ));
                Ok((
                    ResolvedGainPlan {
                        applied_gain_db: requested_gain_db,
                        conflict_outcome: ConflictResolutionOutcome::LimitedAtCeiling,
                        limiter_engaged: true,
                        estimated_max_gr_db: overshoot,
                    },
                    warnings,
                ))
            } else {
                let extra_cut = overshoot - budget;
                let adjusted_gain = requested_gain_db - extra_cut;
                warnings.push(format!(
                    "对象 {subject} 超限 {overshoot:.2} dB 超过限幅预算 {budget:.2} dB，已前置衰减 {extra_cut:.2} dB 并保留 {budget:.2} dB 砖墙限幅"
                ));
                Ok((
                    ResolvedGainPlan {
                        applied_gain_db: adjusted_gain,
                        conflict_outcome: ConflictResolutionOutcome::HybridAttenuatedAndLimited,
                        limiter_engaged: budget > 0.0,
                        estimated_max_gr_db: budget,
                    },
                    warnings,
                ))
            }
        }
        PeakCeilingStrategy::StrictReject => Err(StemLoudnessError::StrictCeilingConflict {
            subject: subject.to_string(),
            projected_peak_dbtp: format!("{projected_peak:.2}"),
            ceiling_dbtp: format!("{effective_ceiling:.2}"),
        }),
    }
}

fn measure_group_reference(
    members: &[&StemRenderInput],
    mode: LinkedGroupMeasureMode,
) -> (Option<f64>, Option<f64>) {
    let mut levels = Vec::with_capacity(members.len());
    let mut max_peak: Option<f64> = None;
    for stem in members {
        levels.push(stem.integrated_lufs);
        max_peak = match max_peak {
            Some(prev) => Some(prev.max(stem.true_peak_dbtp)),
            None => Some(stem.true_peak_dbtp),
        };
    }
    let ref_lufs = match mode {
        LinkedGroupMeasureMode::EnergySumEquivalent => sum_energy_lufs(&levels),
        LinkedGroupMeasureMode::AverageActiveLoudness => average_energy_lufs(&levels),
        LinkedGroupMeasureMode::LoudestStemAnchor => {
            let mut loudest: Option<f64> = None;
            for &lvl in &levels {
                loudest = match loudest {
                    Some(prev) => Some(prev.max(lvl)),
                    None => Some(lvl),
                };
            }
            loudest
        }
    };
    (ref_lufs, max_peak)
}

fn compute_effective_scope(
    stem: &StemRenderInput,
    policy: &StemNormalizePolicy,
) -> StemNormalizeScope {
    match policy.scope {
        StemNormalizeScope::Disabled => StemNormalizeScope::Disabled,
        StemNormalizeScope::IndependentPerStem => StemNormalizeScope::IndependentPerStem,
        StemNormalizeScope::LinkedGroupCommonGain => {
            if stem.group_id.is_some() {
                StemNormalizeScope::LinkedGroupCommonGain
            } else {
                StemNormalizeScope::IndependentPerStem
            }
        }
        StemNormalizeScope::HybridIndependentAndGrouped => {
            if stem.group_id.is_some() {
                StemNormalizeScope::LinkedGroupCommonGain
            } else {
                StemNormalizeScope::IndependentPerStem
            }
        }
    }
}

fn make_skipped_entry(
    stem: &StemRenderInput,
    decision: SilenceSkipDecision,
    policy: &StemNormalizePolicy,
) -> StemAuditEntry {
    let mut warnings = Vec::new();
    if matches!(
        decision,
        SilenceSkipDecision::SkippedBelowLoudnessThreshold
            | SilenceSkipDecision::SkippedBelowPeakThreshold
            | SilenceSkipDecision::SkippedZeroDuration
    ) {
        warnings.push(format!("分轨 {}：{}", stem.stem_id, decision.label_zh()));
    }
    StemAuditEntry {
        stem_id: stem.stem_id.clone(),
        display_name: stem.display_name.clone(),
        group_id: stem.group_id.clone(),
        channel_count: stem.channel_count,
        sample_rate_hz: stem.sample_rate_hz,
        duration_frames: stem.duration_frames,
        input_lufs: stem.integrated_lufs,
        input_true_peak_dbtp: stem.true_peak_dbtp,
        input_lra_lu: stem.loudness_range_lu,
        skip_decision: decision,
        scope_applied: compute_effective_scope(stem, policy),
        requested_gain_db: 0.0,
        applied_gain_db: 0.0,
        applied_linear_gain: 1.0,
        conflict_outcome: ConflictResolutionOutcome::Skipped,
        limiter_engaged: false,
        estimated_max_gr_db: 0.0,
        output_estimated_lufs: stem.integrated_lufs,
        output_estimated_true_peak_dbtp: stem.true_peak_dbtp,
        within_loudness_tolerance: true,
        within_ceiling: stem.true_peak_dbtp <= policy.ceiling_dbtp + 1e-6,
        warnings,
    }
}

pub fn plan_batch_stem_normalization(
    stems: &[StemRenderInput],
    policy: &StemNormalizePolicy,
) -> Result<BatchAuditManifest, StemLoudnessError> {
    policy.validate()?;
    if stems.is_empty() {
        return Err(StemLoudnessError::EmptyStemBatch);
    }

    let mut seen_ids = BTreeSet::new();
    for stem in stems {
        stem.validate()?;
        if !seen_ids.insert(stem.stem_id.clone()) {
            return Err(StemLoudnessError::DuplicateStemId(stem.stem_id.clone()));
        }
    }

    let mut global_warnings = Vec::new();
    let mut sample_rates = BTreeSet::new();
    for stem in stems {
        sample_rates.insert(stem.sample_rate_hz);
    }
    if sample_rates.len() > 1 {
        global_warnings
            .push("批次内存在多种采样率，请确保过采样真峰值检测器按分轨独立初始化".to_string());
    }

    let effective_ceiling = policy.ceiling_dbtp.min(policy.limiter_spec.ceiling_dbtp);
    let mut entries = BTreeMap::new();
    let mut groups = BTreeMap::new();

    let mut grouped_active: BTreeMap<String, Vec<&StemRenderInput>> = BTreeMap::new();
    let mut grouped_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut independent_active: Vec<&StemRenderInput> = Vec::new();

    for stem in stems {
        let decision = classify_silence(stem, policy);
        let eff_scope = compute_effective_scope(stem, policy);
        if let Some(gid) = &stem.group_id
            && matches!(eff_scope, StemNormalizeScope::LinkedGroupCommonGain)
        {
            let counts = grouped_counts.entry(gid.clone()).or_insert((0, 0));
            counts.0 += 1;
            if decision.is_skipped() {
                counts.1 += 1;
                entries.insert(
                    stem.stem_id.clone(),
                    make_skipped_entry(stem, decision, policy),
                );
            } else {
                grouped_active.entry(gid.clone()).or_default().push(stem);
            }
            continue;
        }

        if decision.is_skipped() {
            entries.insert(
                stem.stem_id.clone(),
                make_skipped_entry(stem, decision, policy),
            );
        } else {
            independent_active.push(stem);
        }
    }

    for (gid, (member_count, skipped_count)) in grouped_counts {
        let active_members = match grouped_active.get(&gid) {
            Some(list) => list.as_slice(),
            None => &[],
        };
        if active_members.is_empty() {
            groups.insert(
                gid.clone(),
                GroupAuditSummary {
                    group_id: gid,
                    member_count,
                    active_count: 0,
                    skipped_count,
                    measure_mode: policy.group_measure_mode,
                    group_reference_lufs: None,
                    group_max_input_peak_dbtp: None,
                    requested_common_gain_db: 0.0,
                    applied_common_gain_db: 0.0,
                    conflict_outcome: ConflictResolutionOutcome::Skipped,
                    limiter_engaged: false,
                    estimated_max_gr_db: 0.0,
                    balance_preserved: true,
                    warnings: vec!["编组内无活跃分轨，已整体跳过".to_string()],
                },
            );
            continue;
        }

        let (ref_lufs_opt, max_peak_opt) =
            measure_group_reference(active_members, policy.group_measure_mode);
        let ref_lufs = match ref_lufs_opt {
            Some(v) => v,
            None => policy.target_lufs,
        };
        let max_peak = match max_peak_opt {
            Some(v) => v,
            None => -150.0,
        };

        let raw_gain = policy.target_lufs - ref_lufs;
        let requested_gain = clamp_requested_gain(raw_gain, policy);
        let mut group_warnings = Vec::new();
        if (requested_gain - raw_gain).abs() > 1e-6 {
            group_warnings.push(format!(
                "编组 {gid} 需求增益 {raw_gain:.2} dB 被限制为 {requested_gain:.2} dB"
            ));
        }

        let (group_plan, conflict_warnings) =
            resolve_ceiling_conflict(&format!("编组:{gid}"), max_peak, requested_gain, policy)?;
        group_warnings.extend(conflict_warnings);

        let balance_preserved =
            policy.enforce_group_balance_under_conflict || !group_plan.limiter_engaged;

        for stem in active_members {
            let mut stem_warnings = Vec::new();
            let (stem_plan, indiv_warn) = if policy.enforce_group_balance_under_conflict {
                let stem_projected = stem.true_peak_dbtp + group_plan.applied_gain_db;
                let stem_overshoot = (stem_projected - effective_ceiling).max(0.0);
                let stem_gr = if group_plan.limiter_engaged {
                    stem_overshoot
                } else {
                    0.0
                };
                (
                    ResolvedGainPlan {
                        applied_gain_db: group_plan.applied_gain_db,
                        conflict_outcome: group_plan.conflict_outcome,
                        limiter_engaged: group_plan.limiter_engaged,
                        estimated_max_gr_db: stem_gr,
                    },
                    Vec::new(),
                )
            } else {
                resolve_ceiling_conflict(
                    &stem.stem_id,
                    stem.true_peak_dbtp,
                    requested_gain,
                    policy,
                )?
            };
            stem_warnings.extend(indiv_warn);

            let out_lufs = stem.integrated_lufs + stem_plan.applied_gain_db
                - stem_plan.estimated_max_gr_db * 0.25;
            let raw_out_peak = stem.true_peak_dbtp + stem_plan.applied_gain_db;
            let out_peak = if stem_plan.limiter_engaged {
                raw_out_peak.min(effective_ceiling)
            } else {
                raw_out_peak
            };
            let within_ceiling = out_peak <= effective_ceiling + 1e-6;
            let group_out_lufs = ref_lufs + group_plan.applied_gain_db;
            let within_tol =
                (group_out_lufs - policy.target_lufs).abs() <= policy.loudness_tolerance_lu + 1e-6;

            entries.insert(
                stem.stem_id.clone(),
                StemAuditEntry {
                    stem_id: stem.stem_id.clone(),
                    display_name: stem.display_name.clone(),
                    group_id: stem.group_id.clone(),
                    channel_count: stem.channel_count,
                    sample_rate_hz: stem.sample_rate_hz,
                    duration_frames: stem.duration_frames,
                    input_lufs: stem.integrated_lufs,
                    input_true_peak_dbtp: stem.true_peak_dbtp,
                    input_lra_lu: stem.loudness_range_lu,
                    skip_decision: SilenceSkipDecision::Active,
                    scope_applied: StemNormalizeScope::LinkedGroupCommonGain,
                    requested_gain_db: requested_gain,
                    applied_gain_db: stem_plan.applied_gain_db,
                    applied_linear_gain: db_to_linear(stem_plan.applied_gain_db),
                    conflict_outcome: stem_plan.conflict_outcome,
                    limiter_engaged: stem_plan.limiter_engaged,
                    estimated_max_gr_db: stem_plan.estimated_max_gr_db,
                    output_estimated_lufs: out_lufs,
                    output_estimated_true_peak_dbtp: out_peak,
                    within_loudness_tolerance: within_tol,
                    within_ceiling,
                    warnings: stem_warnings,
                },
            );
        }

        groups.insert(
            gid.clone(),
            GroupAuditSummary {
                group_id: gid,
                member_count,
                active_count: active_members.len(),
                skipped_count,
                measure_mode: policy.group_measure_mode,
                group_reference_lufs: Some(ref_lufs),
                group_max_input_peak_dbtp: Some(max_peak),
                requested_common_gain_db: requested_gain,
                applied_common_gain_db: group_plan.applied_gain_db,
                conflict_outcome: group_plan.conflict_outcome,
                limiter_engaged: group_plan.limiter_engaged,
                estimated_max_gr_db: group_plan.estimated_max_gr_db,
                balance_preserved,
                warnings: group_warnings,
            },
        );
    }

    for stem in independent_active {
        let raw_gain = policy.target_lufs - stem.integrated_lufs;
        let requested_gain = clamp_requested_gain(raw_gain, policy);
        let mut stem_warnings = Vec::new();
        if (requested_gain - raw_gain).abs() > 1e-6 {
            stem_warnings.push(format!(
                "分轨 {} 需求增益 {raw_gain:.2} dB 被限制为 {requested_gain:.2} dB",
                stem.stem_id
            ));
        }

        let (plan, conflict_warnings) =
            resolve_ceiling_conflict(&stem.stem_id, stem.true_peak_dbtp, requested_gain, policy)?;
        stem_warnings.extend(conflict_warnings);

        let out_lufs =
            stem.integrated_lufs + plan.applied_gain_db - plan.estimated_max_gr_db * 0.25;
        let raw_out_peak = stem.true_peak_dbtp + plan.applied_gain_db;
        let out_peak = if plan.limiter_engaged {
            raw_out_peak.min(effective_ceiling)
        } else {
            raw_out_peak
        };
        let within_ceiling = out_peak <= effective_ceiling + 1e-6;
        let within_tol =
            (out_lufs - policy.target_lufs).abs() <= policy.loudness_tolerance_lu + 1e-6;

        entries.insert(
            stem.stem_id.clone(),
            StemAuditEntry {
                stem_id: stem.stem_id.clone(),
                display_name: stem.display_name.clone(),
                group_id: stem.group_id.clone(),
                channel_count: stem.channel_count,
                sample_rate_hz: stem.sample_rate_hz,
                duration_frames: stem.duration_frames,
                input_lufs: stem.integrated_lufs,
                input_true_peak_dbtp: stem.true_peak_dbtp,
                input_lra_lu: stem.loudness_range_lu,
                skip_decision: SilenceSkipDecision::Active,
                scope_applied: StemNormalizeScope::IndependentPerStem,
                requested_gain_db: requested_gain,
                applied_gain_db: plan.applied_gain_db,
                applied_linear_gain: db_to_linear(plan.applied_gain_db),
                conflict_outcome: plan.conflict_outcome,
                limiter_engaged: plan.limiter_engaged,
                estimated_max_gr_db: plan.estimated_max_gr_db,
                output_estimated_lufs: out_lufs,
                output_estimated_true_peak_dbtp: out_peak,
                within_loudness_tolerance: within_tol,
                within_ceiling,
                warnings: stem_warnings,
            },
        );
    }

    let mut processed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut attenuated_count = 0usize;
    let mut limited_count = 0usize;
    let mut hybrid_count = 0usize;
    let mut rejected_count = 0usize;
    let mut peak_violation_count = 0usize;
    let mut loudness_shortfall_count = 0usize;

    for entry in entries.values() {
        if entry.skip_decision.is_skipped() {
            skipped_count += 1;
        } else {
            processed_count += 1;
        }
        match entry.conflict_outcome {
            ConflictResolutionOutcome::AttenuatedToCeiling => attenuated_count += 1,
            ConflictResolutionOutcome::LimitedAtCeiling => limited_count += 1,
            ConflictResolutionOutcome::HybridAttenuatedAndLimited => hybrid_count += 1,
            ConflictResolutionOutcome::RejectedConflict => rejected_count += 1,
            ConflictResolutionOutcome::NoConflict | ConflictResolutionOutcome::Skipped => {}
        }
        if !entry.within_ceiling {
            peak_violation_count += 1;
        }
        if !entry.skip_decision.is_skipped() && !entry.within_loudness_tolerance {
            loudness_shortfall_count += 1;
        }
    }

    let policy_fingerprint = policy.fingerprint();
    let manifest_fingerprint = compute_manifest_fingerprint(&policy_fingerprint, &groups, &entries);

    Ok(BatchAuditManifest {
        policy_fingerprint,
        manifest_fingerprint,
        total_stems: entries.len(),
        processed_count,
        skipped_count,
        attenuated_count,
        limited_count,
        hybrid_count,
        rejected_count,
        peak_violation_count,
        loudness_shortfall_count,
        groups,
        entries,
        global_warnings,
    })
}

fn compute_manifest_fingerprint(
    policy_fingerprint: &str,
    groups: &BTreeMap<String, GroupAuditSummary>,
    entries: &BTreeMap<String, StemAuditEntry>,
) -> String {
    let mut h = FnvHasher::new();
    h.write_str(policy_fingerprint);
    for (gid, g) in groups {
        h.write_str(gid);
        h.write_u64(g.active_count as u64);
        h.write_f64(g.applied_common_gain_db);
        h.write_u8(g.conflict_outcome as u8);
    }
    for (sid, e) in entries {
        h.write_str(sid);
        h.write_u8(e.skip_decision as u8);
        h.write_f64(e.applied_gain_db);
        h.write_u8(e.conflict_outcome as u8);
        h.write_u8(u8::from(e.limiter_engaged));
        h.write_f64(e.estimated_max_gr_db);
    }
    format!("stem-norm-v1:{:016x}", h.finish())
}

pub fn export_audit_report(manifest: &BatchAuditManifest) -> String {
    let mut out = String::new();
    out.push_str("=== 批量分轨离线渲染响度归一化审计清单 ===\n");
    out.push_str(&format!("策略指纹：{}\n", manifest.policy_fingerprint));
    out.push_str(&format!("清单指纹：{}\n", manifest.manifest_fingerprint));
    out.push_str(&format!(
        "总分轨：{} | 已处理：{} | 已跳过：{} | 衰减：{} | 限幅：{} | 混合：{} | 越界：{} | 响度欠标：{}\n",
        manifest.total_stems,
        manifest.processed_count,
        manifest.skipped_count,
        manifest.attenuated_count,
        manifest.limited_count,
        manifest.hybrid_count,
        manifest.peak_violation_count,
        manifest.loudness_shortfall_count
    ));
    for w in &manifest.global_warnings {
        out.push_str(&format!("[全局告警] {w}\n"));
    }
    for g in manifest.groups.values() {
        let ref_txt = match g.group_reference_lufs {
            Some(v) => format!("{v:.2} LUFS"),
            None => "无".to_string(),
        };
        out.push_str(&format!(
            "[编组] {} | 成员:{}/活跃:{}/跳过:{} | 参考:{} | 共增益:{:+.2} dB | {}\n",
            g.group_id,
            g.member_count,
            g.active_count,
            g.skipped_count,
            ref_txt,
            g.applied_common_gain_db,
            g.conflict_outcome.label_zh()
        ));
    }
    for e in manifest.entries.values() {
        out.push_str(&format!(
            "[分轨] {} ({}) | 输入:{:.2} LUFS/{:.2} dBTP | 增益:{:+.2} dB | 限幅:{}({:.2} dB) | {}\n",
            e.stem_id,
            e.scope_applied.label_zh(),
            e.input_lufs,
            e.input_true_peak_dbtp,
            e.applied_gain_db,
            if e.limiter_engaged { "开" } else { "关" },
            e.estimated_max_gr_db,
            e.conflict_outcome.label_zh()
        ));
    }
    out
}

#[cfg(test)]
mod tests;
