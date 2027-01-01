use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_SUBNORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30_f32;
const DEFAULT_CLAMP_ABS_LIMIT: f32 = 16.0_f32;
const DEFAULT_RECOVER_CLEAN_BLOCKS: u32 = 8;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FloatAnomalyKind {
    NaN,
    PositiveInf,
    NegativeInf,
    Subnormal,
}

impl FloatAnomalyKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NaN => "nan",
            Self::PositiveInf => "pos_inf",
            Self::NegativeInf => "neg_inf",
            Self::Subnormal => "subnormal",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NaN => "非数值（NaN）",
            Self::PositiveInf => "正无穷（+Inf）",
            Self::NegativeInf => "负无穷（-Inf）",
            Self::Subnormal => "非规格化数（Subnormal）",
        }
    }

    pub fn is_fatal(&self) -> bool {
        match self {
            Self::NaN | Self::PositiveInf | Self::NegativeInf => true,
            Self::Subnormal => false,
        }
    }

    pub fn severity_rank(&self) -> u8 {
        match self {
            Self::NaN => 4,
            Self::PositiveInf | Self::NegativeInf => 3,
            Self::Subnormal => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FtzDazMode {
    Disabled,
    FtzOnly,
    DazOnly,
    FtzAndDaz,
}

impl FtzDazMode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::FtzOnly => "ftz_only",
            Self::DazOnly => "daz_only",
            Self::FtzAndDaz => "ftz_and_daz",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Disabled => "未启用（Disabled）",
            Self::FtzOnly => "仅启用 FTZ",
            Self::DazOnly => "仅启用 DAZ",
            Self::FtzAndDaz => "已同时启用 FTZ/DAZ",
        }
    }

    pub fn is_hardened(&self) -> bool {
        matches!(self, Self::FtzAndDaz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SanitizeAction {
    PassThrough,
    FlushToZero,
    ClampToLimit,
    MuteBlock,
    TripCircuit,
}

impl SanitizeAction {
    pub fn code(&self) -> &'static str {
        match self {
            Self::PassThrough => "pass_through",
            Self::FlushToZero => "flush_to_zero",
            Self::ClampToLimit => "clamp_to_limit",
            Self::MuteBlock => "mute_block",
            Self::TripCircuit => "trip_circuit",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PassThrough => "直接放行",
            Self::FlushToZero => "清零冲洗（FTZ）",
            Self::ClampToLimit => "峰值限幅",
            Self::MuteBlock => "整块静音隔离",
            Self::TripCircuit => "触发熔断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CircuitState {
    Closed,
    Degraded,
    Open,
    HalfOpen,
}

impl CircuitState {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Degraded => "degraded",
            Self::Open => "open",
            Self::HalfOpen => "half_open",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Closed => "闭合（正常）",
            Self::Degraded => "降级（告警）",
            Self::Open => "断开（熔断）",
            Self::HalfOpen => "半开（恢复探测）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditVerdict {
    Pass,
    PassWithFlush,
    Degraded,
    Tripped,
}

impl AuditVerdict {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::PassWithFlush => "pass_with_flush",
            Self::Degraded => "degraded",
            Self::Tripped => "tripped",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::PassWithFlush => "经清零冲洗后通过",
            Self::Degraded => "降级告警",
            Self::Tripped => "熔断失败",
        }
    }

    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Pass | Self::PassWithFlush)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    EmptyRunId,
    EmptyStageId,
    InvalidSampleRate {
        value: u32,
    },
    InvalidBlockFrames {
        value: usize,
    },
    InvalidChannelCount {
        value: usize,
    },
    InvalidSubnormalThreshold {
        raw_bits: u32,
    },
    InvalidClampLimit {
        raw_bits: u32,
    },
    InvalidTripThreshold {
        value: u32,
    },
    InvalidRecoverThreshold {
        value: u32,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    BufferLengthOverflow,
    EmptyReport,
    InvalidCircuitTransition {
        from: CircuitState,
        to: CircuitState,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRunId => write!(f, "巡检批次标识不能为空"),
            Self::EmptyStageId => write!(f, "DSP 节点标识不能为空"),
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率必须为正整数，当前值：{value}")
            }
            Self::InvalidBlockFrames { value } => {
                write!(f, "缓冲帧数必须大于零，当前值：{value}")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数必须大于零，当前值：{value}")
            }
            Self::InvalidSubnormalThreshold { raw_bits } => {
                write!(
                    f,
                    "非规格化数冲洗阈值必须为有限非负数（位表示：0x{raw_bits:08x}）"
                )
            }
            Self::InvalidClampLimit { raw_bits } => {
                write!(f, "峰值限幅上限必须为有限正数（位表示：0x{raw_bits:08x}）")
            }
            Self::InvalidTripThreshold { value } => {
                write!(f, "连续故障熔断阈值必须大于零，当前值：{value}")
            }
            Self::InvalidRecoverThreshold { value } => {
                write!(f, "半开恢复所需洁净块数必须大于零，当前值：{value}")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "采样缓冲长度不匹配：预期 {expected} 个采样点，实际 {actual} 个"
                )
            }
            Self::BufferLengthOverflow => write!(f, "缓冲帧数与声道数乘积发生整数溢出"),
            Self::EmptyReport => write!(f, "巡检报告不包含任何 DSP 节点记录"),
            Self::InvalidCircuitTransition { from, to } => {
                write!(
                    f,
                    "熔断状态转换非法：无法从「{}」切换至「{}」",
                    from.label_zh(),
                    to.label_zh()
                )
            }
        }
    }
}

impl Error for AuditError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditPolicy {
    pub required_ftz_daz_mode: FtzDazMode,
    pub enforce_ftz_daz_in_rt: bool,
    pub max_nan_count: u64,
    pub max_inf_count: u64,
    pub max_subnormal_count: u64,
    pub subnormal_flush_threshold: f32,
    pub clamp_abs_limit: f32,
    pub mute_block_on_fatal: bool,
    pub trip_after_consecutive_fault_blocks: u32,
    pub recover_after_clean_blocks: u32,
}

impl AuditPolicy {
    pub fn strict_realtime() -> Self {
        Self {
            required_ftz_daz_mode: FtzDazMode::FtzAndDaz,
            enforce_ftz_daz_in_rt: true,
            max_nan_count: 0,
            max_inf_count: 0,
            max_subnormal_count: 0,
            subnormal_flush_threshold: DEFAULT_SUBNORMAL_FLUSH_THRESHOLD,
            clamp_abs_limit: DEFAULT_CLAMP_ABS_LIMIT,
            mute_block_on_fatal: true,
            trip_after_consecutive_fault_blocks: 1,
            recover_after_clean_blocks: DEFAULT_RECOVER_CLEAN_BLOCKS,
        }
    }

    pub fn offline_analysis() -> Self {
        Self {
            required_ftz_daz_mode: FtzDazMode::FtzOnly,
            enforce_ftz_daz_in_rt: false,
            max_nan_count: 0,
            max_inf_count: 0,
            max_subnormal_count: 64,
            subnormal_flush_threshold: DEFAULT_SUBNORMAL_FLUSH_THRESHOLD,
            clamp_abs_limit: DEFAULT_CLAMP_ABS_LIMIT,
            mute_block_on_fatal: true,
            trip_after_consecutive_fault_blocks: 2,
            recover_after_clean_blocks: 4,
        }
    }

    pub fn validate(&self) -> Result<(), AuditError> {
        if !self.subnormal_flush_threshold.is_finite() || self.subnormal_flush_threshold < 0.0_f32 {
            return Err(AuditError::InvalidSubnormalThreshold {
                raw_bits: self.subnormal_flush_threshold.to_bits(),
            });
        }
        if !self.clamp_abs_limit.is_finite() || self.clamp_abs_limit <= 0.0_f32 {
            return Err(AuditError::InvalidClampLimit {
                raw_bits: self.clamp_abs_limit.to_bits(),
            });
        }
        if self.trip_after_consecutive_fault_blocks == 0 {
            return Err(AuditError::InvalidTripThreshold { value: 0 });
        }
        if self.recover_after_clean_blocks == 0 {
            return Err(AuditError::InvalidRecoverThreshold { value: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageDescriptor {
    pub stage_id: String,
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub channels: usize,
    pub is_realtime: bool,
    pub ftz_daz_mode: FtzDazMode,
}

impl StageDescriptor {
    pub fn validate(&self) -> Result<usize, AuditError> {
        if self.stage_id.trim().is_empty() {
            return Err(AuditError::EmptyStageId);
        }
        if self.sample_rate_hz == 0 {
            return Err(AuditError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.block_frames == 0 {
            return Err(AuditError::InvalidBlockFrames {
                value: self.block_frames,
            });
        }
        if self.channels == 0 {
            return Err(AuditError::InvalidChannelCount {
                value: self.channels,
            });
        }
        self.block_frames
            .checked_mul(self.channels)
            .ok_or(AuditError::BufferLengthOverflow)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockAnomalyCounts {
    pub total_samples: u64,
    pub nan_count: u64,
    pub pos_inf_count: u64,
    pub neg_inf_count: u64,
    pub subnormal_count: u64,
    pub flushed_count: u64,
    pub clamped_count: u64,
    pub peak_abs: f32,
    pub first_fault_index: Option<usize>,
    pub first_fault_kind: Option<FloatAnomalyKind>,
}

impl BlockAnomalyCounts {
    pub fn empty(total_samples: u64) -> Self {
        Self {
            total_samples,
            nan_count: 0,
            pos_inf_count: 0,
            neg_inf_count: 0,
            subnormal_count: 0,
            flushed_count: 0,
            clamped_count: 0,
            peak_abs: 0.0_f32,
            first_fault_index: None,
            first_fault_kind: None,
        }
    }

    pub fn inf_count(&self) -> u64 {
        self.pos_inf_count.saturating_add(self.neg_inf_count)
    }

    pub fn fatal_count(&self) -> u64 {
        self.nan_count.saturating_add(self.inf_count())
    }

    pub fn has_fatal(&self) -> bool {
        self.fatal_count() > 0
    }

    pub fn is_clean(&self) -> bool {
        self.fatal_count() == 0 && self.subnormal_count == 0 && self.clamped_count == 0
    }

    fn record_fault(&mut self, index: usize, kind: FloatAnomalyKind) {
        if let Some(current) = self.first_fault_kind {
            if kind.severity_rank() > current.severity_rank() {
                self.first_fault_index = Some(index);
                self.first_fault_kind = Some(kind);
            }
        } else {
            self.first_fault_index = Some(index);
            self.first_fault_kind = Some(kind);
        }
    }
}

pub fn is_effective_subnormal(value: f32, threshold: f32) -> bool {
    if value == 0.0_f32 || !value.is_finite() {
        return false;
    }
    value.is_subnormal() || value.abs() < threshold
}

pub fn classify_sample(value: f32, threshold: f32) -> Option<FloatAnomalyKind> {
    if value.is_nan() {
        Some(FloatAnomalyKind::NaN)
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            Some(FloatAnomalyKind::PositiveInf)
        } else {
            Some(FloatAnomalyKind::NegativeInf)
        }
    } else if is_effective_subnormal(value, threshold) {
        Some(FloatAnomalyKind::Subnormal)
    } else {
        None
    }
}

pub fn inspect_block_readonly(
    descriptor: &StageDescriptor,
    policy: &AuditPolicy,
    samples: &[f32],
) -> Result<BlockAnomalyCounts, AuditError> {
    policy.validate()?;
    let expected = descriptor.validate()?;
    if samples.len() != expected {
        return Err(AuditError::BufferLengthMismatch {
            expected,
            actual: samples.len(),
        });
    }
    let mut counts = BlockAnomalyCounts::empty(samples.len() as u64);
    for (idx, &sample) in samples.iter().enumerate() {
        match classify_sample(sample, policy.subnormal_flush_threshold) {
            Some(FloatAnomalyKind::NaN) => {
                counts.nan_count = counts.nan_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::NaN);
            }
            Some(FloatAnomalyKind::PositiveInf) => {
                counts.pos_inf_count = counts.pos_inf_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::PositiveInf);
            }
            Some(FloatAnomalyKind::NegativeInf) => {
                counts.neg_inf_count = counts.neg_inf_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::NegativeInf);
            }
            Some(FloatAnomalyKind::Subnormal) => {
                counts.subnormal_count = counts.subnormal_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::Subnormal);
            }
            None => {
                let abs_val = sample.abs();
                if abs_val > counts.peak_abs {
                    counts.peak_abs = abs_val;
                }
            }
        }
    }
    Ok(counts)
}

pub fn inspect_and_sanitize_block(
    descriptor: &StageDescriptor,
    policy: &AuditPolicy,
    samples: &mut [f32],
) -> Result<(BlockAnomalyCounts, SanitizeAction), AuditError> {
    policy.validate()?;
    let expected = descriptor.validate()?;
    if samples.len() != expected {
        return Err(AuditError::BufferLengthMismatch {
            expected,
            actual: samples.len(),
        });
    }
    let mut counts = BlockAnomalyCounts::empty(samples.len() as u64);
    for (idx, sample) in samples.iter_mut().enumerate() {
        match classify_sample(*sample, policy.subnormal_flush_threshold) {
            Some(FloatAnomalyKind::NaN) => {
                counts.nan_count = counts.nan_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::NaN);
                *sample = 0.0_f32;
                counts.flushed_count = counts.flushed_count.saturating_add(1);
            }
            Some(FloatAnomalyKind::PositiveInf) => {
                counts.pos_inf_count = counts.pos_inf_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::PositiveInf);
                *sample = 0.0_f32;
                counts.flushed_count = counts.flushed_count.saturating_add(1);
            }
            Some(FloatAnomalyKind::NegativeInf) => {
                counts.neg_inf_count = counts.neg_inf_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::NegativeInf);
                *sample = 0.0_f32;
                counts.flushed_count = counts.flushed_count.saturating_add(1);
            }
            Some(FloatAnomalyKind::Subnormal) => {
                counts.subnormal_count = counts.subnormal_count.saturating_add(1);
                counts.record_fault(idx, FloatAnomalyKind::Subnormal);
                *sample = 0.0_f32;
                counts.flushed_count = counts.flushed_count.saturating_add(1);
            }
            None => {
                let abs_val = sample.abs();
                if abs_val > policy.clamp_abs_limit {
                    *sample = if sample.is_sign_negative() {
                        -policy.clamp_abs_limit
                    } else {
                        policy.clamp_abs_limit
                    };
                    counts.clamped_count = counts.clamped_count.saturating_add(1);
                    if policy.clamp_abs_limit > counts.peak_abs {
                        counts.peak_abs = policy.clamp_abs_limit;
                    }
                } else if abs_val > counts.peak_abs {
                    counts.peak_abs = abs_val;
                }
            }
        }
    }

    let action = if counts.has_fatal() {
        if policy.mute_block_on_fatal {
            for sample in samples.iter_mut() {
                *sample = 0.0_f32;
            }
            SanitizeAction::MuteBlock
        } else {
            SanitizeAction::TripCircuit
        }
    } else if counts.clamped_count > 0 {
        SanitizeAction::ClampToLimit
    } else if counts.flushed_count > 0 {
        SanitizeAction::FlushToZero
    } else {
        SanitizeAction::PassThrough
    };

    Ok((counts, action))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitTransition {
    pub from: CircuitState,
    pub to: CircuitState,
    pub reason_zh: String,
}

#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    policy: AuditPolicy,
    state: CircuitState,
    consecutive_fault_blocks: u32,
    consecutive_clean_blocks: u32,
    total_trips: u64,
    last_reason_zh: Option<String>,
}

impl CircuitBreaker {
    pub fn new(policy: AuditPolicy) -> Result<Self, AuditError> {
        policy.validate()?;
        Ok(Self {
            policy,
            state: CircuitState::Closed,
            consecutive_fault_blocks: 0,
            consecutive_clean_blocks: 0,
            total_trips: 0,
            last_reason_zh: None,
        })
    }

    pub fn state(&self) -> CircuitState {
        self.state
    }

    pub fn total_trips(&self) -> u64 {
        self.total_trips
    }

    pub fn consecutive_fault_blocks(&self) -> u32 {
        self.consecutive_fault_blocks
    }

    pub fn consecutive_clean_blocks(&self) -> u32 {
        self.consecutive_clean_blocks
    }

    pub fn last_reason_zh(&self) -> Option<&str> {
        self.last_reason_zh.as_deref()
    }

    pub fn enter_half_open(&mut self) -> Result<CircuitTransition, AuditError> {
        if self.state != CircuitState::Open {
            return Err(AuditError::InvalidCircuitTransition {
                from: self.state,
                to: CircuitState::HalfOpen,
            });
        }
        let reason = "熔断冷却完成，进入半开恢复探测".to_string();
        self.state = CircuitState::HalfOpen;
        self.consecutive_clean_blocks = 0;
        self.last_reason_zh = Some(reason.clone());
        Ok(CircuitTransition {
            from: CircuitState::Open,
            to: CircuitState::HalfOpen,
            reason_zh: reason,
        })
    }

    pub fn force_reset(&mut self) {
        self.state = CircuitState::Closed;
        self.consecutive_fault_blocks = 0;
        self.consecutive_clean_blocks = 0;
        self.last_reason_zh = Some("人工确认复位，恢复正常通行".to_string());
    }

    pub fn record_block(
        &mut self,
        counts: &BlockAnomalyCounts,
        ftz_daz_mode: FtzDazMode,
        is_realtime: bool,
    ) -> CircuitTransition {
        let from = self.state;
        let fatal_breach = counts.nan_count > self.policy.max_nan_count
            || counts.inf_count() > self.policy.max_inf_count;
        let subnormal_breach = counts.subnormal_count > self.policy.max_subnormal_count;
        let ftz_daz_missing = is_realtime
            && self.policy.enforce_ftz_daz_in_rt
            && !is_mode_compliant(ftz_daz_mode, self.policy.required_ftz_daz_mode);

        if fatal_breach {
            self.consecutive_fault_blocks = self.consecutive_fault_blocks.saturating_add(1);
            self.consecutive_clean_blocks = 0;
            let should_trip = from == CircuitState::HalfOpen
                || self.consecutive_fault_blocks >= self.policy.trip_after_consecutive_fault_blocks;
            let (to, reason) = if should_trip {
                if from != CircuitState::Open {
                    self.total_trips = self.total_trips.saturating_add(1);
                }
                (
                    CircuitState::Open,
                    format!(
                        "检测到致命浮点异常（NaN={}，Inf={}），已触发熔断",
                        counts.nan_count,
                        counts.inf_count()
                    ),
                )
            } else {
                (
                    CircuitState::Degraded,
                    format!(
                        "检测到致命浮点异常（NaN={}，Inf={}），连续故障计数 {}/{}",
                        counts.nan_count,
                        counts.inf_count(),
                        self.consecutive_fault_blocks,
                        self.policy.trip_after_consecutive_fault_blocks
                    ),
                )
            };
            self.state = to;
            self.last_reason_zh = Some(reason.clone());
            return CircuitTransition {
                from,
                to,
                reason_zh: reason,
            };
        }

        if subnormal_breach || ftz_daz_missing {
            self.consecutive_clean_blocks = 0;
            let reason = if ftz_daz_missing {
                format!(
                    "实时线程 FTZ/DAZ 未达标（当前：{}，要求：{}）",
                    ftz_daz_mode.label_zh(),
                    self.policy.required_ftz_daz_mode.label_zh()
                )
            } else {
                format!(
                    "非规格化数超限（实际：{}，阈值：{}）",
                    counts.subnormal_count, self.policy.max_subnormal_count
                )
            };
            let to = match from {
                CircuitState::Open => CircuitState::Open,
                CircuitState::HalfOpen => CircuitState::Open,
                CircuitState::Closed | CircuitState::Degraded => CircuitState::Degraded,
            };
            if to == CircuitState::Open && from != CircuitState::Open {
                self.total_trips = self.total_trips.saturating_add(1);
            }
            self.state = to;
            self.last_reason_zh = Some(reason.clone());
            return CircuitTransition {
                from,
                to,
                reason_zh: reason,
            };
        }

        self.consecutive_fault_blocks = 0;
        self.consecutive_clean_blocks = self.consecutive_clean_blocks.saturating_add(1);
        let (to, reason) = match from {
            CircuitState::Closed => (CircuitState::Closed, "采样块洁净，保持正常通行".to_string()),
            CircuitState::Degraded => (
                CircuitState::Closed,
                "采样块已恢复洁净，解除降级".to_string(),
            ),
            CircuitState::Open => (
                CircuitState::Open,
                "处于熔断锁定态，等待显式进入半开".to_string(),
            ),
            CircuitState::HalfOpen => {
                if self.consecutive_clean_blocks >= self.policy.recover_after_clean_blocks {
                    (
                        CircuitState::Closed,
                        format!(
                            "连续 {} 个洁净块验证通过，恢复正常通行",
                            self.consecutive_clean_blocks
                        ),
                    )
                } else {
                    (
                        CircuitState::HalfOpen,
                        format!(
                            "半开探测洁净块 {}/{}",
                            self.consecutive_clean_blocks, self.policy.recover_after_clean_blocks
                        ),
                    )
                }
            }
        };
        self.state = to;
        self.last_reason_zh = Some(reason.clone());
        CircuitTransition {
            from,
            to,
            reason_zh: reason,
        }
    }
}

pub fn is_mode_compliant(actual: FtzDazMode, required: FtzDazMode) -> bool {
    match required {
        FtzDazMode::Disabled => true,
        FtzDazMode::FtzOnly => matches!(actual, FtzDazMode::FtzOnly | FtzDazMode::FtzAndDaz),
        FtzDazMode::DazOnly => matches!(actual, FtzDazMode::DazOnly | FtzDazMode::FtzAndDaz),
        FtzDazMode::FtzAndDaz => matches!(actual, FtzDazMode::FtzAndDaz),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageAuditSummary {
    pub stage_id: String,
    pub sample_rate_hz: u32,
    pub is_realtime: bool,
    pub ftz_daz_mode: FtzDazMode,
    pub ftz_daz_compliant: bool,
    pub blocks_inspected: u64,
    pub total_samples: u64,
    pub nan_count: u64,
    pub inf_count: u64,
    pub subnormal_count: u64,
    pub flushed_count: u64,
    pub clamped_count: u64,
    pub max_peak_abs: f32,
    pub last_action: SanitizeAction,
    pub circuit_state: CircuitState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditReportDigest {
    pub run_id: String,
    pub verdict: AuditVerdict,
    pub total_stages: usize,
    pub total_blocks: u64,
    pub total_samples: u64,
    pub total_nan: u64,
    pub total_inf: u64,
    pub total_subnormal: u64,
    pub total_flushed: u64,
    pub total_clamped: u64,
    pub tripped_stages: Vec<String>,
    pub degraded_stages: Vec<String>,
    pub ftz_daz_non_compliant_stages: Vec<String>,
    pub manifest_checksum: u64,
}

impl AuditReportDigest {
    pub fn render_markdown_zh(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "# DSP 浮点异常巡检与熔断报告（{}）\n\n",
            self.run_id
        ));
        out.push_str(&format!("- 结论：{}\n", self.verdict.label_zh()));
        out.push_str(&format!("- 巡检节点数：{}\n", self.total_stages));
        out.push_str(&format!("- 巡检采样块数：{}\n", self.total_blocks));
        out.push_str(&format!("- 总采样点数：{}\n", self.total_samples));
        out.push_str(&format!(
            "- 异常统计：NaN={}，Inf={}，非规格化数={}\n",
            self.total_nan, self.total_inf, self.total_subnormal
        ));
        out.push_str(&format!(
            "- 清洗统计：清零冲洗={}，峰值限幅={}\n",
            self.total_flushed, self.total_clamped
        ));
        out.push_str(&format!(
            "- 熔断节点：{}\n",
            format_stage_list_zh(&self.tripped_stages)
        ));
        out.push_str(&format!(
            "- 降级节点：{}\n",
            format_stage_list_zh(&self.degraded_stages)
        ));
        out.push_str(&format!(
            "- FTZ/DAZ 未达标节点：{}\n",
            format_stage_list_zh(&self.ftz_daz_non_compliant_stages)
        ));
        out.push_str(&format!(
            "- 清单校验和：0x{:016x}\n",
            self.manifest_checksum
        ));
        out
    }
}

fn format_stage_list_zh(stages: &[String]) -> String {
    if stages.is_empty() {
        "无".to_string()
    } else {
        stages.join("、")
    }
}

#[derive(Debug, Clone)]
pub struct PipelineAuditReport {
    run_id: String,
    policy: AuditPolicy,
    stages: BTreeMap<String, StageAuditSummary>,
}

impl PipelineAuditReport {
    pub fn new(run_id: &str, policy: AuditPolicy) -> Result<Self, AuditError> {
        if run_id.trim().is_empty() {
            return Err(AuditError::EmptyRunId);
        }
        policy.validate()?;
        Ok(Self {
            run_id: run_id.trim().to_string(),
            policy,
            stages: BTreeMap::new(),
        })
    }

    pub fn stage_summaries(&self) -> &BTreeMap<String, StageAuditSummary> {
        &self.stages
    }

    pub fn record_stage_block(
        &mut self,
        descriptor: &StageDescriptor,
        counts: &BlockAnomalyCounts,
        action: SanitizeAction,
        circuit_state: CircuitState,
    ) -> Result<(), AuditError> {
        descriptor.validate()?;
        let compliant = !descriptor.is_realtime
            || !self.policy.enforce_ftz_daz_in_rt
            || is_mode_compliant(descriptor.ftz_daz_mode, self.policy.required_ftz_daz_mode);

        let entry = self
            .stages
            .entry(descriptor.stage_id.clone())
            .or_insert_with(|| StageAuditSummary {
                stage_id: descriptor.stage_id.clone(),
                sample_rate_hz: descriptor.sample_rate_hz,
                is_realtime: descriptor.is_realtime,
                ftz_daz_mode: descriptor.ftz_daz_mode,
                ftz_daz_compliant: compliant,
                blocks_inspected: 0,
                total_samples: 0,
                nan_count: 0,
                inf_count: 0,
                subnormal_count: 0,
                flushed_count: 0,
                clamped_count: 0,
                max_peak_abs: 0.0_f32,
                last_action: SanitizeAction::PassThrough,
                circuit_state: CircuitState::Closed,
            });

        entry.sample_rate_hz = descriptor.sample_rate_hz;
        entry.is_realtime = descriptor.is_realtime;
        entry.ftz_daz_mode = descriptor.ftz_daz_mode;
        entry.ftz_daz_compliant = entry.ftz_daz_compliant && compliant;
        entry.blocks_inspected = entry.blocks_inspected.saturating_add(1);
        entry.total_samples = entry.total_samples.saturating_add(counts.total_samples);
        entry.nan_count = entry.nan_count.saturating_add(counts.nan_count);
        entry.inf_count = entry.inf_count.saturating_add(counts.inf_count());
        entry.subnormal_count = entry.subnormal_count.saturating_add(counts.subnormal_count);
        entry.flushed_count = entry.flushed_count.saturating_add(counts.flushed_count);
        entry.clamped_count = entry.clamped_count.saturating_add(counts.clamped_count);
        if counts.peak_abs > entry.max_peak_abs {
            entry.max_peak_abs = counts.peak_abs;
        }
        entry.last_action = action;
        entry.circuit_state = circuit_state;
        Ok(())
    }

    pub fn to_kv_manifest(&self) -> Result<String, AuditError> {
        if self.stages.is_empty() {
            return Err(AuditError::EmptyReport);
        }
        let mut out = String::new();
        out.push_str(&format!("run_id={}\n", self.run_id));
        out.push_str(&format!(
            "required_ftz_daz={}\n",
            self.policy.required_ftz_daz_mode.code()
        ));
        for summary in self.stages.values() {
            out.push_str(&format!(
                "stage={} sr={} rt={} ftz_daz={} compliant={} blocks={} samples={} nan={} inf={} subnormal={} flushed={} clamped={} state={} action={}\n",
                summary.stage_id,
                summary.sample_rate_hz,
                summary.is_realtime,
                summary.ftz_daz_mode.code(),
                summary.ftz_daz_compliant,
                summary.blocks_inspected,
                summary.total_samples,
                summary.nan_count,
                summary.inf_count,
                summary.subnormal_count,
                summary.flushed_count,
                summary.clamped_count,
                summary.circuit_state.code(),
                summary.last_action.code(),
            ));
        }
        Ok(out)
    }

    pub fn finalize(&self) -> Result<AuditReportDigest, AuditError> {
        let manifest = self.to_kv_manifest()?;
        let checksum = compute_report_checksum(&manifest);

        let mut total_blocks = 0_u64;
        let mut total_samples = 0_u64;
        let mut total_nan = 0_u64;
        let mut total_inf = 0_u64;
        let mut total_subnormal = 0_u64;
        let mut total_flushed = 0_u64;
        let mut total_clamped = 0_u64;
        let mut tripped_stages = Vec::new();
        let mut degraded_stages = Vec::new();
        let mut ftz_daz_non_compliant_stages = Vec::new();

        for summary in self.stages.values() {
            total_blocks = total_blocks.saturating_add(summary.blocks_inspected);
            total_samples = total_samples.saturating_add(summary.total_samples);
            total_nan = total_nan.saturating_add(summary.nan_count);
            total_inf = total_inf.saturating_add(summary.inf_count);
            total_subnormal = total_subnormal.saturating_add(summary.subnormal_count);
            total_flushed = total_flushed.saturating_add(summary.flushed_count);
            total_clamped = total_clamped.saturating_add(summary.clamped_count);
            if summary.circuit_state == CircuitState::Open {
                tripped_stages.push(summary.stage_id.clone());
            } else if summary.circuit_state == CircuitState::Degraded {
                degraded_stages.push(summary.stage_id.clone());
            }
            if !summary.ftz_daz_compliant {
                ftz_daz_non_compliant_stages.push(summary.stage_id.clone());
            }
        }

        let verdict = if !tripped_stages.is_empty()
            || total_nan > self.policy.max_nan_count
            || total_inf > self.policy.max_inf_count
        {
            AuditVerdict::Tripped
        } else if !degraded_stages.is_empty()
            || !ftz_daz_non_compliant_stages.is_empty()
            || total_subnormal > self.policy.max_subnormal_count
        {
            AuditVerdict::Degraded
        } else if total_flushed > 0 || total_clamped > 0 {
            AuditVerdict::PassWithFlush
        } else {
            AuditVerdict::Pass
        };

        Ok(AuditReportDigest {
            run_id: self.run_id.clone(),
            verdict,
            total_stages: self.stages.len(),
            total_blocks,
            total_samples,
            total_nan,
            total_inf,
            total_subnormal,
            total_flushed,
            total_clamped,
            tripped_stages,
            degraded_stages,
            ftz_daz_non_compliant_stages,
            manifest_checksum: checksum,
        })
    }
}

pub fn compute_report_checksum(manifest: &str) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in manifest.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
