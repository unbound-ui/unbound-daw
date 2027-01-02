use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallScope {
    Volume,
    Pan,
    Mute,
    Solo,
    SendLevel,
    SendMute,
    Eq,
    Dynamics,
    InsertBypass,
    InsertParams,
    AutomationLane,
    Routing,
}

impl RecallScope {
    pub fn bit(self) -> u32 {
        match self {
            Self::Volume => 1 << 0,
            Self::Pan => 1 << 1,
            Self::Mute => 1 << 2,
            Self::Solo => 1 << 3,
            Self::SendLevel => 1 << 4,
            Self::SendMute => 1 << 5,
            Self::Eq => 1 << 6,
            Self::Dynamics => 1 << 7,
            Self::InsertBypass => 1 << 8,
            Self::InsertParams => 1 << 9,
            Self::AutomationLane => 1 << 10,
            Self::Routing => 1 << 11,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Mute => "静音",
            Self::Solo => "独奏",
            Self::SendLevel => "发送电平",
            Self::SendMute => "发送静音",
            Self::Eq => "均衡器",
            Self::Dynamics => "动态处理",
            Self::InsertBypass => "插入旁通",
            Self::InsertParams => "插入参数",
            Self::AutomationLane => "自动化包络",
            Self::Routing => "路由连接",
        }
    }

    pub fn all() -> [Self; 12] {
        [
            Self::Volume,
            Self::Pan,
            Self::Mute,
            Self::Solo,
            Self::SendLevel,
            Self::SendMute,
            Self::Eq,
            Self::Dynamics,
            Self::InsertBypass,
            Self::InsertParams,
            Self::AutomationLane,
            Self::Routing,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecallFilterMask {
    bits: u32,
}

impl RecallFilterMask {
    fn valid_bits_mask() -> u32 {
        (1_u32 << 12) - 1
    }

    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn all() -> Self {
        Self {
            bits: Self::valid_bits_mask(),
        }
    }

    pub fn from_scopes(scopes: &[RecallScope]) -> Self {
        let mut bits = 0_u32;
        for scope in scopes {
            bits |= scope.bit();
        }
        Self { bits }
    }

    pub fn from_raw(raw: u32) -> Result<Self, SnapshotRecallSpecError> {
        let invalid = raw & !Self::valid_bits_mask();
        if invalid != 0 {
            return Err(SnapshotRecallSpecError::new(
                "MASK_INVALID_BITS",
                format!("召回过滤掩码包含未知位：0x{invalid:08x}"),
            ));
        }
        Ok(Self { bits: raw })
    }

    pub fn bits(self) -> u32 {
        self.bits
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn contains(self, scope: RecallScope) -> bool {
        (self.bits & scope.bit()) != 0
    }

    pub fn with_scope(self, scope: RecallScope) -> Self {
        Self {
            bits: self.bits | scope.bit(),
        }
    }

    pub fn without_scope(self, scope: RecallScope) -> Self {
        Self {
            bits: self.bits & !scope.bit(),
        }
    }

    pub fn intersection(self, other: Self) -> Self {
        Self {
            bits: self.bits & other.bits,
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    pub fn count(self) -> u32 {
        self.bits.count_ones()
    }

    pub fn scopes(self) -> Vec<RecallScope> {
        let mut out = Vec::new();
        for scope in RecallScope::all() {
            if self.contains(scope) {
                out.push(scope);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    StepInstant,
}

impl CrossfadeCurve {
    pub fn gain_pair(self, progress: f64) -> Result<(f64, f64), SnapshotRecallSpecError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SnapshotRecallSpecError::new(
                "CROSSFADE_PROGRESS_RANGE",
                format!("交叉渐变进度必须在 0.0 到 1.0 之间，当前值：{progress}"),
            ));
        }
        let pair = match self {
            Self::Linear => (1.0 - progress, progress),
            Self::EqualPower => {
                let angle = progress * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = progress * progress * (3.0 - 2.0 * progress);
                (1.0 - smooth, smooth)
            }
            Self::Exponential => {
                let curved = progress * progress;
                (1.0 - curved, curved)
            }
            Self::StepInstant => {
                if progress < 1.0 {
                    (1.0, 0.0)
                } else {
                    (0.0, 1.0)
                }
            }
        };
        Ok(pair)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeConfig {
    pub duration_ms: u32,
    pub curve: CrossfadeCurve,
    pub pre_delay_ms: u32,
    pub sample_rate_hz: u32,
    pub min_samples_guard: u32,
}

impl CrossfadeConfig {
    pub fn validate(&self) -> Result<(), SnapshotRecallSpecError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(SnapshotRecallSpecError::new(
                "SAMPLE_RATE_RANGE",
                format!(
                    "采样率超出允许范围（8000..=384000 Hz），当前值：{}",
                    self.sample_rate_hz
                ),
            ));
        }
        if self.duration_ms > 60_000 {
            return Err(SnapshotRecallSpecError::new(
                "CROSSFADE_DURATION_MAX",
                format!(
                    "交叉渐变时长超出上限（60000 ms），当前值：{} ms",
                    self.duration_ms
                ),
            ));
        }
        if self.pre_delay_ms > 10_000 {
            return Err(SnapshotRecallSpecError::new(
                "CROSSFADE_PREDELAY_MAX",
                format!(
                    "预延迟超出上限（10000 ms），当前值：{} ms",
                    self.pre_delay_ms
                ),
            ));
        }
        if self.curve == CrossfadeCurve::StepInstant {
            if self.duration_ms != 0 {
                return Err(SnapshotRecallSpecError::new(
                    "STEP_CURVE_NONZERO_DURATION",
                    format!(
                        "瞬时切换曲线要求交叉渐变时长为 0 ms，当前值：{} ms",
                        self.duration_ms
                    ),
                ));
            }
            return Ok(());
        }
        if self.duration_ms == 0 {
            return Err(SnapshotRecallSpecError::new(
                "FADE_CURVE_ZERO_DURATION",
                "平滑交叉渐变曲线的时长必须大于 0 ms".to_string(),
            ));
        }
        let samples = self.duration_samples()?;
        if samples < u64::from(self.min_samples_guard) {
            return Err(SnapshotRecallSpecError::new(
                "CROSSFADE_BELOW_MIN_SAMPLES",
                format!(
                    "交叉渐变采样数（{samples}）低于最小防爆音保护阈值（{}）",
                    self.min_samples_guard
                ),
            ));
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> Result<u64, SnapshotRecallSpecError> {
        let num = u64::from(self.duration_ms).checked_mul(u64::from(self.sample_rate_hz));
        match num {
            Some(v) => Ok((v + 500) / 1_000),
            None => Err(SnapshotRecallSpecError::new(
                "SAMPLE_CALC_OVERFLOW",
                "交叉渐变采样数计算溢出".to_string(),
            )),
        }
    }

    pub fn pre_delay_samples(&self) -> Result<u64, SnapshotRecallSpecError> {
        let num = u64::from(self.pre_delay_ms).checked_mul(u64::from(self.sample_rate_hz));
        match num {
            Some(v) => Ok((v + 500) / 1_000),
            None => Err(SnapshotRecallSpecError::new(
                "SAMPLE_CALC_OVERFLOW",
                "预延迟采样数计算溢出".to_string(),
            )),
        }
    }

    pub fn total_samples(&self) -> Result<u64, SnapshotRecallSpecError> {
        let fade = self.duration_samples()?;
        let pre = self.pre_delay_samples()?;
        fade.checked_add(pre).ok_or_else(|| {
            SnapshotRecallSpecError::new("SAMPLE_CALC_OVERFLOW", "总时长采样数计算溢出".to_string())
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamValueKind {
    Continuous,
    Stepped,
    Boolean,
    EnumIndex,
}

impl ParamValueKind {
    pub fn supports_smooth_crossfade(self) -> bool {
        matches!(self, Self::Continuous)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotParamEntry {
    pub param_id: String,
    pub track_id: u32,
    pub scope: RecallScope,
    pub kind: ParamValueKind,
    pub value: f64,
    pub safe_locked: bool,
    pub automation_active: bool,
    pub min_value: f64,
    pub max_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    KeepCurrent,
    OverwriteWithSnapshot,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    SafeLocked,
    ActiveAutomation,
    DuplicateParamId,
    OutOfRange,
    NonFiniteValue,
    DiscreteCrossfadeIncompatible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallConflict {
    pub param_id: String,
    pub track_id: u32,
    pub kind: ConflictKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallPolicy {
    pub global_mask: RecallFilterMask,
    pub track_mask_overrides: BTreeMap<u32, RecallFilterMask>,
    pub safe_locked_tracks: BTreeSet<u32>,
    pub safe_locked_params: BTreeSet<String>,
    pub conflict_policy: ConflictResolution,
    pub allow_discrete_instant_fallback: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallRequest {
    pub snapshot_id: String,
    pub crossfade: CrossfadeConfig,
    pub policy: RecallPolicy,
    pub entries: Vec<SnapshotParamEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallPlan {
    pub snapshot_id: String,
    pub effective_duration_samples: u64,
    pub effective_pre_delay_samples: u64,
    pub applied_params: BTreeMap<String, f64>,
    pub instant_params: BTreeSet<String>,
    pub skipped_by_mask: BTreeSet<String>,
    pub skipped_by_policy: BTreeSet<String>,
    pub conflicts: Vec<RecallConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRecallSpecError {
    pub code: &'static str,
    pub message: String,
}

impl SnapshotRecallSpecError {
    pub fn new(code: &'static str, message: String) -> Self {
        Self { code, message }
    }
}

impl fmt::Display for SnapshotRecallSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl Error for SnapshotRecallSpecError {}

fn validate_snapshot_id(id: &str) -> Result<(), SnapshotRecallSpecError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(SnapshotRecallSpecError::new(
            "SNAPSHOT_ID_EMPTY",
            "快照标识不能为空".to_string(),
        ));
    }
    if trimmed != id {
        return Err(SnapshotRecallSpecError::new(
            "SNAPSHOT_ID_WHITESPACE",
            "快照标识首尾不允许包含空白字符".to_string(),
        ));
    }
    if id.chars().count() > 128 {
        return Err(SnapshotRecallSpecError::new(
            "SNAPSHOT_ID_TOO_LONG",
            "快照标识长度不能超过 128 个字符".to_string(),
        ));
    }
    if id.chars().any(char::is_control) {
        return Err(SnapshotRecallSpecError::new(
            "SNAPSHOT_ID_CONTROL_CHAR",
            "快照标识不允许包含控制字符".to_string(),
        ));
    }
    Ok(())
}

fn validate_param_id(param_id: &str) -> Result<(), SnapshotRecallSpecError> {
    if param_id.trim().is_empty() || param_id.chars().any(char::is_control) {
        return Err(SnapshotRecallSpecError::new(
            "PARAM_ID_INVALID",
            format!("参数标识非法：{param_id:?}"),
        ));
    }
    Ok(())
}

pub fn effective_mask_for_track(policy: &RecallPolicy, track_id: u32) -> RecallFilterMask {
    policy
        .track_mask_overrides
        .get(&track_id)
        .copied()
        .unwrap_or(policy.global_mask)
}

pub fn validate_and_plan_recall(
    req: &RecallRequest,
) -> Result<RecallPlan, SnapshotRecallSpecError> {
    validate_snapshot_id(&req.snapshot_id)?;
    req.crossfade.validate()?;
    if req.policy.global_mask.is_empty() && req.policy.track_mask_overrides.is_empty() {
        return Err(SnapshotRecallSpecError::new(
            "MASK_EMPTY",
            "全局召回过滤掩码与轨道覆盖掩码不能同时为空".to_string(),
        ));
    }

    let duration_samples = req.crossfade.duration_samples()?;
    let pre_delay_samples = req.crossfade.pre_delay_samples()?;
    let is_smooth_fade = req.crossfade.curve != CrossfadeCurve::StepInstant;

    let mut seen_ids = BTreeSet::new();
    let mut applied_params = BTreeMap::new();
    let mut instant_params = BTreeSet::new();
    let mut skipped_by_mask = BTreeSet::new();
    let mut skipped_by_policy = BTreeSet::new();
    let mut conflicts = Vec::new();

    for entry in &req.entries {
        validate_param_id(&entry.param_id)?;

        if !seen_ids.insert(entry.param_id.clone()) {
            let detail = format!("参数标识重复：{}", entry.param_id);
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::DuplicateParamId,
                detail: detail.clone(),
            });
            return Err(SnapshotRecallSpecError::new("DUPLICATE_PARAM_ID", detail));
        }

        if !entry.value.is_finite() || !entry.min_value.is_finite() || !entry.max_value.is_finite()
        {
            let detail = format!("参数 {} 包含非有限数值（NaN 或 Inf）", entry.param_id);
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::NonFiniteValue,
                detail: detail.clone(),
            });
            return Err(SnapshotRecallSpecError::new("PARAM_NON_FINITE", detail));
        }

        if entry.min_value > entry.max_value {
            let detail = format!(
                "参数 {} 的数值范围无效：最小值 {} 大于最大值 {}",
                entry.param_id, entry.min_value, entry.max_value
            );
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::OutOfRange,
                detail: detail.clone(),
            });
            return Err(SnapshotRecallSpecError::new("PARAM_INVALID_BOUNDS", detail));
        }

        if entry.value < entry.min_value || entry.value > entry.max_value {
            let detail = format!(
                "参数 {} 数值 {} 超出范围 [{}..={}]",
                entry.param_id, entry.value, entry.min_value, entry.max_value
            );
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::OutOfRange,
                detail: detail.clone(),
            });
            return Err(SnapshotRecallSpecError::new("PARAM_OUT_OF_RANGE", detail));
        }

        let mask = effective_mask_for_track(&req.policy, entry.track_id);
        if !mask.contains(entry.scope) {
            skipped_by_mask.insert(entry.param_id.clone());
            continue;
        }

        let is_safe_locked = entry.safe_locked
            || req.policy.safe_locked_tracks.contains(&entry.track_id)
            || req.policy.safe_locked_params.contains(&entry.param_id);

        if is_safe_locked {
            let detail = format!(
                "参数 {}（轨道 {}）处于召回安全锁定状态",
                entry.param_id, entry.track_id
            );
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::SafeLocked,
                detail: detail.clone(),
            });
            match req.policy.conflict_policy {
                ConflictResolution::Reject => {
                    return Err(SnapshotRecallSpecError::new("CONFLICT_SAFE_LOCKED", detail));
                }
                ConflictResolution::KeepCurrent => {
                    skipped_by_policy.insert(entry.param_id.clone());
                    continue;
                }
                ConflictResolution::OverwriteWithSnapshot => {}
            }
        }

        if entry.automation_active {
            let detail = format!(
                "参数 {}（轨道 {}）存在激活中的自动化写入",
                entry.param_id, entry.track_id
            );
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::ActiveAutomation,
                detail: detail.clone(),
            });
            match req.policy.conflict_policy {
                ConflictResolution::Reject => {
                    return Err(SnapshotRecallSpecError::new(
                        "CONFLICT_ACTIVE_AUTOMATION",
                        detail,
                    ));
                }
                ConflictResolution::KeepCurrent => {
                    skipped_by_policy.insert(entry.param_id.clone());
                    continue;
                }
                ConflictResolution::OverwriteWithSnapshot => {}
            }
        }

        if is_smooth_fade && !entry.kind.supports_smooth_crossfade() {
            let detail = format!("离散参数 {} 不支持平滑交叉渐变曲线", entry.param_id);
            conflicts.push(RecallConflict {
                param_id: entry.param_id.clone(),
                track_id: entry.track_id,
                kind: ConflictKind::DiscreteCrossfadeIncompatible,
                detail: detail.clone(),
            });
            if req.policy.allow_discrete_instant_fallback {
                instant_params.insert(entry.param_id.clone());
            } else {
                match req.policy.conflict_policy {
                    ConflictResolution::Reject => {
                        return Err(SnapshotRecallSpecError::new(
                            "CONFLICT_DISCRETE_CROSSFADE",
                            detail,
                        ));
                    }
                    ConflictResolution::KeepCurrent => {
                        skipped_by_policy.insert(entry.param_id.clone());
                        continue;
                    }
                    ConflictResolution::OverwriteWithSnapshot => {
                        instant_params.insert(entry.param_id.clone());
                    }
                }
            }
        }

        if !is_smooth_fade {
            instant_params.insert(entry.param_id.clone());
        }
        applied_params.insert(entry.param_id.clone(), entry.value);
    }

    Ok(RecallPlan {
        snapshot_id: req.snapshot_id.clone(),
        effective_duration_samples: duration_samples,
        effective_pre_delay_samples: pre_delay_samples,
        applied_params,
        instant_params,
        skipped_by_mask,
        skipped_by_policy,
        conflicts,
    })
}

#[cfg(test)]
mod tests;
