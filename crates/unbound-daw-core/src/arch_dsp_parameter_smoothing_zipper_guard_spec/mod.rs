use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_SMOOTHING_TIME_MS: f64 = 60_000.0;
const DEFAULT_ABS_EPSILON: f64 = 1.0e-6;
const DEFAULT_REL_EPSILON: f64 = 1.0e-6;
const DEFAULT_SUBNORMAL_FLUSH: f64 = 1.0e-18;
const MIN_LOG_HZ_DOMAIN: f64 = 1.0e-3;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterSlotId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmoothingMode {
    Linear,
    OnePoleExponential,
    LogFrequencyHz,
    CosineSCurve,
}

impl SmoothingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性斜坡",
            Self::OnePoleExponential => "指数一阶滞后",
            Self::LogFrequencyHz => "对数频率域",
            Self::CosineSCurve => "余弦S曲线",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::OnePoleExponential => 2,
            Self::LogFrequencyHz => 3,
            Self::CosineSCurve => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeConstantBasis {
    Tau632Percent,
    Settling99Percent,
    Decay60Db,
}

impl TimeConstantBasis {
    fn divisor(self) -> f64 {
        match self {
            Self::Tau632Percent => 1.0,
            Self::Settling99Percent => 100.0_f64.ln(),
            Self::Decay60Db => 1000.0_f64.ln(),
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Tau632Percent => 1,
            Self::Settling99Percent => 2,
            Self::Decay60Db => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ZeroCrossingPolarity {
    Any,
    RisingOnly,
    FallingOnly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZeroCrossingGuardPolicy {
    Disabled,
    DeferUntilZeroCrossing {
        max_wait_samples: u64,
        polarity: ZeroCrossingPolarity,
        crossing_epsilon: f64,
    },
    CrossfadeOnLargeStep {
        min_ramp_samples: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateChangePolicy {
    PreserveRemainingTime,
    PreserveProgressRatio,
    SnapToTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmoothingState {
    Settled,
    WaitingZeroCrossing,
    Ramping,
}

impl SmoothingState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Settled => "已收敛",
            Self::WaitingZeroCrossing => "等待零交叉",
            Self::Ramping => "斜坡平滑中",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Settled => 0,
            Self::WaitingZeroCrossing => 1,
            Self::Ramping => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettleCriteria {
    pub abs_epsilon: f64,
    pub rel_epsilon: f64,
}

impl Default for SettleCriteria {
    fn default() -> Self {
        Self {
            abs_epsilon: DEFAULT_ABS_EPSILON,
            rel_epsilon: DEFAULT_REL_EPSILON,
        }
    }
}

impl SettleCriteria {
    pub fn validate(self) -> Result<(), ZipperGuardError> {
        if !self.abs_epsilon.is_finite() || self.abs_epsilon <= 0.0 {
            return Err(ZipperGuardError::InvalidSettleCriteria {
                abs_epsilon: self.abs_epsilon,
                rel_epsilon: self.rel_epsilon,
            });
        }
        if !self.rel_epsilon.is_finite() || self.rel_epsilon < 0.0 {
            return Err(ZipperGuardError::InvalidSettleCriteria {
                abs_epsilon: self.abs_epsilon,
                rel_epsilon: self.rel_epsilon,
            });
        }
        Ok(())
    }

    pub fn effective_tolerance(self, target_value: f64) -> f64 {
        let rel = self.rel_epsilon * target_value.abs();
        if rel > self.abs_epsilon {
            rel
        } else {
            self.abs_epsilon
        }
    }

    pub fn is_settled(self, current_value: f64, target_value: f64) -> bool {
        (target_value - current_value).abs() <= self.effective_tolerance(target_value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepJumpGuardConfig {
    pub max_step_per_sample: Option<f64>,
    pub max_slew_rate_per_sec: Option<f64>,
    pub large_jump_threshold: Option<f64>,
    pub min_large_jump_ramp_ms: f64,
    pub flush_subnormal_threshold: f64,
}

impl Default for StepJumpGuardConfig {
    fn default() -> Self {
        Self {
            max_step_per_sample: None,
            max_slew_rate_per_sec: None,
            large_jump_threshold: None,
            min_large_jump_ramp_ms: 0.0,
            flush_subnormal_threshold: DEFAULT_SUBNORMAL_FLUSH,
        }
    }
}

impl StepJumpGuardConfig {
    pub fn validate(self) -> Result<(), ZipperGuardError> {
        if let Some(limit) = self.max_step_per_sample {
            if !limit.is_finite() || limit <= 0.0 {
                return Err(ZipperGuardError::InvalidStepGuardConfig(
                    "单样本最大步长限制必须为正有限值".to_string(),
                ));
            }
        }
        if let Some(slew) = self.max_slew_rate_per_sec {
            if !slew.is_finite() || slew <= 0.0 {
                return Err(ZipperGuardError::InvalidStepGuardConfig(
                    "每秒最大变化率限制必须为正有限值".to_string(),
                ));
            }
        }
        if let Some(threshold) = self.large_jump_threshold {
            if !threshold.is_finite() || threshold <= 0.0 {
                return Err(ZipperGuardError::InvalidStepGuardConfig(
                    "大步长突变阈值必须为正有限值".to_string(),
                ));
            }
        }
        if !self.min_large_jump_ramp_ms.is_finite()
            || self.min_large_jump_ramp_ms < 0.0
            || self.min_large_jump_ramp_ms > MAX_SMOOTHING_TIME_MS
        {
            return Err(ZipperGuardError::InvalidStepGuardConfig(
                "大步长最小斜坡保护时长超出合法范围".to_string(),
            ));
        }
        if !self.flush_subnormal_threshold.is_finite() || self.flush_subnormal_threshold < 0.0 {
            return Err(ZipperGuardError::InvalidStepGuardConfig(
                "次正规数归零阈值必须为非负有限值".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_max_step_per_sample(self, sample_rate_hz: f64) -> Option<f64> {
        let from_slew = self.max_slew_rate_per_sec.map(|rate| rate / sample_rate_hz);
        match (self.max_step_per_sample, from_slew) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmootherConfig {
    pub mode: SmoothingMode,
    pub time_ms: f64,
    pub time_constant_basis: TimeConstantBasis,
    pub min_value: f64,
    pub max_value: f64,
    pub settle_criteria: SettleCriteria,
    pub zero_crossing_policy: ZeroCrossingGuardPolicy,
    pub step_guard: StepJumpGuardConfig,
    pub sample_rate_change_policy: SampleRateChangePolicy,
}

impl SmootherConfig {
    pub fn linear_gain(time_ms: f64) -> Self {
        Self {
            mode: SmoothingMode::Linear,
            time_ms,
            time_constant_basis: TimeConstantBasis::Tau632Percent,
            min_value: 0.0,
            max_value: 4.0,
            settle_criteria: SettleCriteria::default(),
            zero_crossing_policy: ZeroCrossingGuardPolicy::Disabled,
            step_guard: StepJumpGuardConfig::default(),
            sample_rate_change_policy: SampleRateChangePolicy::PreserveRemainingTime,
        }
    }

    pub fn one_pole_default(time_ms: f64, min_value: f64, max_value: f64) -> Self {
        Self {
            mode: SmoothingMode::OnePoleExponential,
            time_ms,
            time_constant_basis: TimeConstantBasis::Tau632Percent,
            min_value,
            max_value,
            settle_criteria: SettleCriteria::default(),
            zero_crossing_policy: ZeroCrossingGuardPolicy::Disabled,
            step_guard: StepJumpGuardConfig::default(),
            sample_rate_change_policy: SampleRateChangePolicy::PreserveRemainingTime,
        }
    }

    pub fn log_frequency_hz(time_ms: f64, min_hz: f64, max_hz: f64) -> Self {
        Self {
            mode: SmoothingMode::LogFrequencyHz,
            time_ms,
            time_constant_basis: TimeConstantBasis::Tau632Percent,
            min_value: min_hz,
            max_value: max_hz,
            settle_criteria: SettleCriteria {
                abs_epsilon: 1.0e-3,
                rel_epsilon: 1.0e-5,
            },
            zero_crossing_policy: ZeroCrossingGuardPolicy::Disabled,
            step_guard: StepJumpGuardConfig::default(),
            sample_rate_change_policy: SampleRateChangePolicy::PreserveRemainingTime,
        }
    }

    pub fn cosine_s_curve(time_ms: f64, min_value: f64, max_value: f64) -> Self {
        Self {
            mode: SmoothingMode::CosineSCurve,
            time_ms,
            time_constant_basis: TimeConstantBasis::Tau632Percent,
            min_value,
            max_value,
            settle_criteria: SettleCriteria::default(),
            zero_crossing_policy: ZeroCrossingGuardPolicy::Disabled,
            step_guard: StepJumpGuardConfig::default(),
            sample_rate_change_policy: SampleRateChangePolicy::PreserveRemainingTime,
        }
    }

    pub fn validate(self) -> Result<(), ZipperGuardError> {
        validate_smoothing_time_ms(self.time_ms)?;
        if !self.min_value.is_finite() {
            return Err(ZipperGuardError::NonFiniteValue {
                field: "最小参数值",
                value: self.min_value,
            });
        }
        if !self.max_value.is_finite() {
            return Err(ZipperGuardError::NonFiniteValue {
                field: "最大参数值",
                value: self.max_value,
            });
        }
        if self.min_value > self.max_value {
            return Err(ZipperGuardError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if self.mode == SmoothingMode::LogFrequencyHz && self.min_value < MIN_LOG_HZ_DOMAIN {
            return Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain {
                value: self.min_value,
            });
        }
        self.settle_criteria.validate()?;
        validate_zero_crossing_policy(self.zero_crossing_policy)?;
        self.step_guard.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ZipperGuardError {
    InvalidSampleRate(f64),
    NonFiniteValue { field: &'static str, value: f64 },
    InvalidRange { min: f64, max: f64 },
    ValueOutOfRange { value: f64, min: f64, max: f64 },
    LogFrequencyRequiresPositiveDomain { value: f64 },
    InvalidSmoothingTimeMs(f64),
    InvalidSettleCriteria { abs_epsilon: f64, rel_epsilon: f64 },
    InvalidZeroCrossingConfig(String),
    InvalidStepGuardConfig(String),
    DuplicateSlotId(u32),
    UnknownSlotId(u32),
    InvalidBlockLength(usize),
    SampleOffsetOutOfBlock { offset: usize, block_len: usize },
    ReferenceSignalLengthMismatch { expected: usize, actual: usize },
    OutputBufferLengthMismatch { expected: usize, actual: usize },
}

impl fmt::Display for ZipperGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(
                f,
                "采样率 {sr} Hz 非法，必须在 {MIN_SAMPLE_RATE_HZ} Hz 至 {MAX_SAMPLE_RATE_HZ} Hz 范围内"
            ),
            Self::NonFiniteValue { field, value } => {
                write!(f, "参数字段「{field}」包含非有限数值：{value}")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "参数范围非法：下限 {min} 大于上限 {max}")
            }
            Self::ValueOutOfRange { value, min, max } => {
                write!(f, "参数目标值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::LogFrequencyRequiresPositiveDomain { value } => {
                write!(
                    f,
                    "对数频率域平滑要求正数频域且不小于 {MIN_LOG_HZ_DOMAIN} Hz，当前值为 {value}"
                )
            }
            Self::InvalidSmoothingTimeMs(ms) => {
                write!(
                    f,
                    "平滑时长 {ms} 毫秒非法，必须处于 0.0 至 {MAX_SMOOTHING_TIME_MS} 毫秒范围内"
                )
            }
            Self::InvalidSettleCriteria {
                abs_epsilon,
                rel_epsilon,
            } => write!(
                f,
                "收敛阈值配置非法：绝对阈值 {abs_epsilon} 必须为正有限值，相对阈值 {rel_epsilon} 必须为非负有限值"
            ),
            Self::InvalidZeroCrossingConfig(msg) => {
                write!(f, "零交叉防护配置非法：{msg}")
            }
            Self::InvalidStepGuardConfig(msg) => {
                write!(f, "步长突变防护配置非法：{msg}")
            }
            Self::DuplicateSlotId(id) => {
                write!(f, "参数槽位标识 {id} 重复注册")
            }
            Self::UnknownSlotId(id) => {
                write!(f, "未找到参数槽位标识 {id}")
            }
            Self::InvalidBlockLength(len) => {
                write!(f, "音频块长度 {len} 非法，必须大于 0")
            }
            Self::SampleOffsetOutOfBlock { offset, block_len } => {
                write!(f, "调度事件的样本偏移 {offset} 超出当前块长度 {block_len}")
            }
            Self::ReferenceSignalLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "参考音频缓冲长度不匹配：期望 {expected} 样本，实际 {actual} 样本"
                )
            }
            Self::OutputBufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "输出缓冲长度不匹配：期望 {expected} 样本，实际 {actual} 样本"
                )
            }
        }
    }
}

impl Error for ZipperGuardError {}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), ZipperGuardError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(ZipperGuardError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn validate_smoothing_time_ms(time_ms: f64) -> Result<(), ZipperGuardError> {
    if !time_ms.is_finite() || time_ms < 0.0 || time_ms > MAX_SMOOTHING_TIME_MS {
        return Err(ZipperGuardError::InvalidSmoothingTimeMs(time_ms));
    }
    Ok(())
}

fn validate_zero_crossing_policy(policy: ZeroCrossingGuardPolicy) -> Result<(), ZipperGuardError> {
    match policy {
        ZeroCrossingGuardPolicy::Disabled => Ok(()),
        ZeroCrossingGuardPolicy::DeferUntilZeroCrossing {
            max_wait_samples,
            crossing_epsilon,
            ..
        } => {
            if max_wait_samples == 0 {
                return Err(ZipperGuardError::InvalidZeroCrossingConfig(
                    "零交叉最大等待样本数必须大于 0".to_string(),
                ));
            }
            if !crossing_epsilon.is_finite() || crossing_epsilon < 0.0 {
                return Err(ZipperGuardError::InvalidZeroCrossingConfig(
                    "零交叉判定容差必须为非负有限值".to_string(),
                ));
            }
            Ok(())
        }
        ZeroCrossingGuardPolicy::CrossfadeOnLargeStep { min_ramp_samples } => {
            if min_ramp_samples == 0 {
                return Err(ZipperGuardError::InvalidZeroCrossingConfig(
                    "大步长交叉淡变最小斜坡样本数必须大于 0".to_string(),
                ));
            }
            Ok(())
        }
    }
}

pub fn flush_subnormal(value: f64, threshold: f64) -> f64 {
    if value.abs() < threshold { 0.0 } else { value }
}

pub fn effective_tau_seconds(time_ms: f64, basis: TimeConstantBasis) -> f64 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    (time_ms / 1000.0) / basis.divisor()
}

pub fn compute_one_pole_coeff(
    time_ms: f64,
    sample_rate_hz: f64,
    basis: TimeConstantBasis,
) -> Result<f64, ZipperGuardError> {
    validate_smoothing_time_ms(time_ms)?;
    validate_sample_rate(sample_rate_hz)?;
    if time_ms == 0.0 {
        return Ok(1.0);
    }
    let tau_sec = effective_tau_seconds(time_ms, basis);
    let coeff = 1.0 - (-1.0 / (tau_sec * sample_rate_hz)).exp();
    Ok(coeff.clamp(0.0, 1.0))
}

pub fn compute_ramp_samples(time_ms: f64, sample_rate_hz: f64) -> Result<u64, ZipperGuardError> {
    validate_smoothing_time_ms(time_ms)?;
    validate_sample_rate(sample_rate_hz)?;
    if time_ms == 0.0 {
        return Ok(0);
    }
    let raw = (time_ms * 0.001 * sample_rate_hz).round();
    let count = if raw < 1.0 { 1.0 } else { raw };
    Ok(count as u64)
}

pub fn cosine_s_curve_weight(progress: f64) -> f64 {
    let t = progress.clamp(0.0, 1.0);
    0.5 * (1.0 - (PI * t).cos())
}

pub fn log_frequency_interpolate(
    start_hz: f64,
    target_hz: f64,
    weight: f64,
) -> Result<f64, ZipperGuardError> {
    if !start_hz.is_finite() || start_hz < MIN_LOG_HZ_DOMAIN {
        return Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain { value: start_hz });
    }
    if !target_hz.is_finite() || target_hz < MIN_LOG_HZ_DOMAIN {
        return Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain { value: target_hz });
    }
    let t = weight.clamp(0.0, 1.0);
    let ln_start = start_hz.ln();
    let ln_target = target_hz.ln();
    Ok((ln_start + (ln_target - ln_start) * t).exp())
}

pub fn detect_zero_crossing(
    prev_sample: f64,
    curr_sample: f64,
    polarity: ZeroCrossingPolarity,
    crossing_epsilon: f64,
) -> bool {
    if !prev_sample.is_finite() || !curr_sample.is_finite() {
        return false;
    }
    if curr_sample.abs() <= crossing_epsilon {
        return match polarity {
            ZeroCrossingPolarity::Any => true,
            ZeroCrossingPolarity::RisingOnly => curr_sample >= prev_sample,
            ZeroCrossingPolarity::FallingOnly => curr_sample <= prev_sample,
        };
    }
    let rising = prev_sample <= 0.0 && curr_sample > 0.0;
    let falling = prev_sample >= 0.0 && curr_sample < 0.0;
    match polarity {
        ZeroCrossingPolarity::Any => rising || falling,
        ZeroCrossingPolarity::RisingOnly => rising,
        ZeroCrossingPolarity::FallingOnly => falling,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetUpdateOutcome {
    AlreadySettledSkipped,
    SnappedImmediately,
    DeferredForZeroCrossing,
    RampStarted {
        total_samples: u64,
        large_step_extended: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleRateRecalcReport {
    pub old_sample_rate_hz: f64,
    pub new_sample_rate_hz: f64,
    pub old_one_pole_coeff: f64,
    pub new_one_pole_coeff: f64,
    pub old_remaining_samples: u64,
    pub new_remaining_samples: u64,
    pub state_after: SmoothingState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockProcessReport {
    pub block_len: usize,
    pub fast_path_skipped: bool,
    pub samples_computed: usize,
    pub samples_skipped: usize,
    pub state_after: SmoothingState,
    pub final_value: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmootherMetrics {
    pub total_samples_processed: u64,
    pub ramping_samples_processed: u64,
    pub settled_samples_skipped: u64,
    pub settled_blocks_skipped: u64,
    pub zero_crossing_deferrals: u64,
    pub zero_crossing_triggers: u64,
    pub zero_crossing_timeouts: u64,
    pub large_step_extensions: u64,
    pub slew_clamps: u64,
    pub sample_rate_recalcs: u64,
    pub set_target_count: u64,
    pub snap_count: u64,
    pub max_observed_step_delta: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterSmoother {
    config: SmootherConfig,
    sample_rate_hz: f64,
    current_value: f64,
    start_value: f64,
    target_value: f64,
    pending_target: Option<f64>,
    state: SmoothingState,
    active_mode: SmoothingMode,
    active_time_ms: f64,
    elapsed_samples: u64,
    total_samples: u64,
    one_pole_coeff: f64,
    wait_samples_elapsed: u64,
    last_ref_sample: Option<f64>,
    metrics: SmootherMetrics,
}

impl ParameterSmoother {
    pub fn new(
        config: SmootherConfig,
        sample_rate_hz: f64,
        initial_value: f64,
    ) -> Result<Self, ZipperGuardError> {
        config.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        validate_value_in_config(&config, config.mode, initial_value)?;
        let coeff =
            compute_one_pole_coeff(config.time_ms, sample_rate_hz, config.time_constant_basis)?;
        let clean_initial =
            flush_subnormal(initial_value, config.step_guard.flush_subnormal_threshold);
        Ok(Self {
            config,
            sample_rate_hz,
            current_value: clean_initial,
            start_value: clean_initial,
            target_value: clean_initial,
            pending_target: None,
            state: SmoothingState::Settled,
            active_mode: config.mode,
            active_time_ms: config.time_ms,
            elapsed_samples: 0,
            total_samples: 0,
            one_pole_coeff: coeff,
            wait_samples_elapsed: 0,
            last_ref_sample: None,
            metrics: SmootherMetrics::default(),
        })
    }

    pub fn config(&self) -> &SmootherConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn state(&self) -> SmoothingState {
        self.state
    }

    pub fn is_settled(&self) -> bool {
        self.state == SmoothingState::Settled
    }

    pub fn current_value(&self) -> f64 {
        self.current_value
    }

    pub fn target_value(&self) -> f64 {
        self.pending_target.unwrap_or(self.target_value)
    }

    pub fn active_mode(&self) -> SmoothingMode {
        self.active_mode
    }

    pub fn one_pole_coeff(&self) -> f64 {
        self.one_pole_coeff
    }

    pub fn remaining_samples(&self) -> u64 {
        match self.state {
            SmoothingState::Settled => 0,
            SmoothingState::WaitingZeroCrossing => self.total_samples,
            SmoothingState::Ramping => self.total_samples.saturating_sub(self.elapsed_samples),
        }
    }

    pub fn remaining_time_ms(&self) -> f64 {
        let rem = self.remaining_samples();
        if rem == 0 {
            0.0
        } else {
            (rem as f64 / self.sample_rate_hz) * 1000.0
        }
    }

    pub fn metrics(&self) -> &SmootherMetrics {
        &self.metrics
    }

    pub fn snap_to(&mut self, value: f64) -> Result<(), ZipperGuardError> {
        validate_value_in_config(&self.config, self.config.mode, value)?;
        let clean = flush_subnormal(value, self.config.step_guard.flush_subnormal_threshold);
        self.current_value = clean;
        self.start_value = clean;
        self.target_value = clean;
        self.pending_target = None;
        self.state = SmoothingState::Settled;
        self.elapsed_samples = 0;
        self.total_samples = 0;
        self.wait_samples_elapsed = 0;
        self.metrics.snap_count += 1;
        Ok(())
    }

    pub fn set_target(
        &mut self,
        target_value: f64,
    ) -> Result<TargetUpdateOutcome, ZipperGuardError> {
        self.set_target_with_override(target_value, None, None)
    }

    pub fn set_target_with_override(
        &mut self,
        target_value: f64,
        override_mode: Option<SmoothingMode>,
        override_time_ms: Option<f64>,
    ) -> Result<TargetUpdateOutcome, ZipperGuardError> {
        let mode = override_mode.unwrap_or(self.config.mode);
        let base_time_ms = override_time_ms.unwrap_or(self.config.time_ms);
        validate_smoothing_time_ms(base_time_ms)?;
        validate_value_in_config(&self.config, mode, target_value)?;
        if mode == SmoothingMode::LogFrequencyHz && self.current_value < MIN_LOG_HZ_DOMAIN {
            return Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain {
                value: self.current_value,
            });
        }
        self.metrics.set_target_count += 1;
        let clean_target = flush_subnormal(
            target_value,
            self.config.step_guard.flush_subnormal_threshold,
        );
        if self
            .config
            .settle_criteria
            .is_settled(self.current_value, clean_target)
        {
            self.current_value = clean_target;
            self.start_value = clean_target;
            self.target_value = clean_target;
            self.pending_target = None;
            self.state = SmoothingState::Settled;
            self.elapsed_samples = 0;
            self.total_samples = 0;
            self.wait_samples_elapsed = 0;
            return Ok(TargetUpdateOutcome::AlreadySettledSkipped);
        }

        let delta_abs = (clean_target - self.current_value).abs();
        let mut effective_time_ms = base_time_ms;
        let mut large_step_extended = false;
        if let Some(threshold) = self.config.step_guard.large_jump_threshold {
            if delta_abs >= threshold
                && self.config.step_guard.min_large_jump_ramp_ms > effective_time_ms
            {
                effective_time_ms = self.config.step_guard.min_large_jump_ramp_ms;
                large_step_extended = true;
                self.metrics.large_step_extensions += 1;
            }
        }

        let mut ramp_samples = compute_ramp_samples(effective_time_ms, self.sample_rate_hz)?;
        if let ZeroCrossingGuardPolicy::CrossfadeOnLargeStep { min_ramp_samples } =
            self.config.zero_crossing_policy
        {
            let is_large = self
                .config
                .step_guard
                .large_jump_threshold
                .map(|t| delta_abs >= t)
                .unwrap_or(true);
            if is_large && ramp_samples < min_ramp_samples {
                ramp_samples = min_ramp_samples;
                effective_time_ms = (ramp_samples as f64 / self.sample_rate_hz) * 1000.0;
                if !large_step_extended {
                    large_step_extended = true;
                    self.metrics.large_step_extensions += 1;
                }
            }
        }

        self.active_mode = mode;
        self.active_time_ms = effective_time_ms;
        self.one_pole_coeff = compute_one_pole_coeff(
            effective_time_ms,
            self.sample_rate_hz,
            self.config.time_constant_basis,
        )?;

        if let ZeroCrossingGuardPolicy::DeferUntilZeroCrossing { .. } =
            self.config.zero_crossing_policy
        {
            self.pending_target = Some(clean_target);
            self.target_value = clean_target;
            self.start_value = self.current_value;
            self.total_samples = ramp_samples;
            self.elapsed_samples = 0;
            self.wait_samples_elapsed = 0;
            self.state = SmoothingState::WaitingZeroCrossing;
            self.metrics.zero_crossing_deferrals += 1;
            return Ok(TargetUpdateOutcome::DeferredForZeroCrossing);
        }

        if ramp_samples == 0 {
            let max_step = self
                .config
                .step_guard
                .effective_max_step_per_sample(self.sample_rate_hz);
            if let Some(limit) = max_step {
                if delta_abs > limit {
                    let needed = (delta_abs / limit).ceil() as u64;
                    self.start_value = self.current_value;
                    self.target_value = clean_target;
                    self.pending_target = None;
                    self.elapsed_samples = 0;
                    self.total_samples = needed.max(1);
                    self.state = SmoothingState::Ramping;
                    return Ok(TargetUpdateOutcome::RampStarted {
                        total_samples: self.total_samples,
                        large_step_extended,
                    });
                }
            }
            self.record_step_delta(delta_abs);
            self.current_value = clean_target;
            self.start_value = clean_target;
            self.target_value = clean_target;
            self.pending_target = None;
            self.elapsed_samples = 0;
            self.total_samples = 0;
            self.state = SmoothingState::Settled;
            return Ok(TargetUpdateOutcome::SnappedImmediately);
        }

        self.start_value = self.current_value;
        self.target_value = clean_target;
        self.pending_target = None;
        self.elapsed_samples = 0;
        self.total_samples = ramp_samples;
        self.state = SmoothingState::Ramping;
        Ok(TargetUpdateOutcome::RampStarted {
            total_samples: ramp_samples,
            large_step_extended,
        })
    }

    pub fn set_sample_rate(
        &mut self,
        new_sample_rate_hz: f64,
    ) -> Result<SampleRateRecalcReport, ZipperGuardError> {
        validate_sample_rate(new_sample_rate_hz)?;
        let old_sr = self.sample_rate_hz;
        let old_coeff = self.one_pole_coeff;
        let old_rem = self.remaining_samples();

        self.sample_rate_hz = new_sample_rate_hz;
        self.one_pole_coeff = compute_one_pole_coeff(
            self.active_time_ms,
            new_sample_rate_hz,
            self.config.time_constant_basis,
        )?;
        self.metrics.sample_rate_recalcs += 1;

        if self.state != SmoothingState::Settled {
            match self.config.sample_rate_change_policy {
                SampleRateChangePolicy::SnapToTarget => {
                    let final_t = self.pending_target.unwrap_or(self.target_value);
                    self.current_value = final_t;
                    self.start_value = final_t;
                    self.target_value = final_t;
                    self.pending_target = None;
                    self.elapsed_samples = 0;
                    self.total_samples = 0;
                    self.wait_samples_elapsed = 0;
                    self.state = SmoothingState::Settled;
                }
                SampleRateChangePolicy::PreserveRemainingTime => {
                    if self.state == SmoothingState::Ramping {
                        let rem_sec = old_rem as f64 / old_sr;
                        let new_rem = (rem_sec * new_sample_rate_hz).round().max(1.0) as u64;
                        self.start_value = self.current_value;
                        self.elapsed_samples = 0;
                        self.total_samples = new_rem;
                    } else if self.state == SmoothingState::WaitingZeroCrossing {
                        let total_sec = self.total_samples as f64 / old_sr;
                        let new_total = if total_sec <= 0.0 {
                            0
                        } else {
                            (total_sec * new_sample_rate_hz).round().max(1.0) as u64
                        };
                        self.total_samples = new_total;
                    }
                }
                SampleRateChangePolicy::PreserveProgressRatio => {
                    let ratio = if self.total_samples > 0 {
                        (self.elapsed_samples as f64 / self.total_samples as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let new_total = compute_ramp_samples(self.active_time_ms, new_sample_rate_hz)?;
                    let new_elapsed = ((new_total as f64) * ratio).round() as u64;
                    self.total_samples = new_total;
                    self.elapsed_samples = new_elapsed.min(new_total);
                }
            }
        }

        let new_rem = self.remaining_samples();
        Ok(SampleRateRecalcReport {
            old_sample_rate_hz: old_sr,
            new_sample_rate_hz,
            old_one_pole_coeff: old_coeff,
            new_one_pole_coeff: self.one_pole_coeff,
            old_remaining_samples: old_rem,
            new_remaining_samples: new_rem,
            state_after: self.state,
        })
    }

    pub fn next_sample(&mut self, reference_audio_sample: Option<f64>) -> f64 {
        self.metrics.total_samples_processed += 1;

        if self.state == SmoothingState::Settled {
            if let Some(s) = reference_audio_sample {
                self.last_ref_sample = Some(s);
            }
            self.metrics.settled_samples_skipped += 1;
            return self.current_value;
        }

        if self.state == SmoothingState::WaitingZeroCrossing {
            let triggered = self.evaluate_zero_crossing_wait(reference_audio_sample);
            if !triggered {
                return self.current_value;
            }
            self.pending_target = None;
            if self.total_samples == 0 {
                let target = self.target_value;
                let stepped = self.apply_slew_limit(self.current_value, target);
                self.current_value = stepped;
                if self
                    .config
                    .settle_criteria
                    .is_settled(self.current_value, target)
                {
                    self.current_value = target;
                    self.state = SmoothingState::Settled;
                } else {
                    self.state = SmoothingState::Ramping;
                }
                self.metrics.ramping_samples_processed += 1;
                return self.current_value;
            }
            self.state = SmoothingState::Ramping;
        } else if let Some(s) = reference_audio_sample {
            self.last_ref_sample = Some(s);
        }

        self.metrics.ramping_samples_processed += 1;
        let prev = self.current_value;
        let raw_next = self.compute_next_raw_value();
        let bounded = self.apply_slew_limit(prev, raw_next);
        let clamped = bounded.clamp(self.config.min_value, self.config.max_value);
        let clean = flush_subnormal(clamped, self.config.step_guard.flush_subnormal_threshold);
        self.record_step_delta((clean - prev).abs());
        self.current_value = clean;

        let ramp_finished = match self.active_mode {
            SmoothingMode::OnePoleExponential => self
                .config
                .settle_criteria
                .is_settled(self.current_value, self.target_value),
            SmoothingMode::Linear | SmoothingMode::LogFrequencyHz | SmoothingMode::CosineSCurve => {
                let time_done =
                    self.total_samples > 0 && self.elapsed_samples >= self.total_samples;
                let eps_done = self
                    .config
                    .settle_criteria
                    .is_settled(self.current_value, self.target_value);
                (time_done && eps_done) || eps_done
            }
        };

        if ramp_finished {
            self.current_value = self.target_value;
            self.start_value = self.target_value;
            self.state = SmoothingState::Settled;
            self.elapsed_samples = 0;
            self.total_samples = 0;
        }

        self.current_value
    }

    pub fn process_block(
        &mut self,
        output: &mut [f64],
        reference_audio: Option<&[f64]>,
    ) -> Result<BlockProcessReport, ZipperGuardError> {
        let block_len = output.len();
        if block_len == 0 {
            return Err(ZipperGuardError::InvalidBlockLength(0));
        }
        if let Some(ref_buf) = reference_audio {
            if ref_buf.len() != block_len {
                return Err(ZipperGuardError::ReferenceSignalLengthMismatch {
                    expected: block_len,
                    actual: ref_buf.len(),
                });
            }
        }

        if self.state == SmoothingState::Settled {
            output.fill(self.current_value);
            if let Some(ref_buf) = reference_audio {
                if let Some(&last) = ref_buf.last() {
                    self.last_ref_sample = Some(last);
                }
            }
            self.metrics.total_samples_processed += block_len as u64;
            self.metrics.settled_samples_skipped += block_len as u64;
            self.metrics.settled_blocks_skipped += 1;
            return Ok(BlockProcessReport {
                block_len,
                fast_path_skipped: true,
                samples_computed: 0,
                samples_skipped: block_len,
                state_after: self.state,
                final_value: self.current_value,
            });
        }

        let mut computed = 0usize;
        let mut skipped = 0usize;
        for (idx, slot) in output.iter_mut().enumerate() {
            let ref_sample = reference_audio.map(|buf| buf[idx]);
            if self.state == SmoothingState::Settled {
                *slot = self.current_value;
                if let Some(s) = ref_sample {
                    self.last_ref_sample = Some(s);
                }
                self.metrics.total_samples_processed += 1;
                self.metrics.settled_samples_skipped += 1;
                skipped += 1;
            } else {
                *slot = self.next_sample(ref_sample);
                computed += 1;
            }
        }

        Ok(BlockProcessReport {
            block_len,
            fast_path_skipped: false,
            samples_computed: computed,
            samples_skipped: skipped,
            state_after: self.state,
            final_value: self.current_value,
        })
    }

    pub fn advance_block(
        &mut self,
        block_len: usize,
        reference_audio: Option<&[f64]>,
    ) -> Result<BlockProcessReport, ZipperGuardError> {
        if block_len == 0 {
            return Err(ZipperGuardError::InvalidBlockLength(0));
        }
        if let Some(ref_buf) = reference_audio {
            if ref_buf.len() != block_len {
                return Err(ZipperGuardError::ReferenceSignalLengthMismatch {
                    expected: block_len,
                    actual: ref_buf.len(),
                });
            }
        }
        if self.state == SmoothingState::Settled {
            if let Some(ref_buf) = reference_audio {
                if let Some(&last) = ref_buf.last() {
                    self.last_ref_sample = Some(last);
                }
            }
            self.metrics.total_samples_processed += block_len as u64;
            self.metrics.settled_samples_skipped += block_len as u64;
            self.metrics.settled_blocks_skipped += 1;
            return Ok(BlockProcessReport {
                block_len,
                fast_path_skipped: true,
                samples_computed: 0,
                samples_skipped: block_len,
                state_after: self.state,
                final_value: self.current_value,
            });
        }

        let mut computed = 0usize;
        let mut skipped = 0usize;
        for idx in 0..block_len {
            let ref_sample = reference_audio.map(|buf| buf[idx]);
            if self.state == SmoothingState::Settled {
                if let Some(s) = ref_sample {
                    self.last_ref_sample = Some(s);
                }
                self.metrics.total_samples_processed += 1;
                self.metrics.settled_samples_skipped += 1;
                skipped += 1;
            } else {
                let _ = self.next_sample(ref_sample);
                computed += 1;
            }
        }

        Ok(BlockProcessReport {
            block_len,
            fast_path_skipped: false,
            samples_computed: computed,
            samples_skipped: skipped,
            state_after: self.state,
            final_value: self.current_value,
        })
    }

    fn evaluate_zero_crossing_wait(&mut self, reference_audio_sample: Option<f64>) -> bool {
        let (max_wait, polarity, eps) = match self.config.zero_crossing_policy {
            ZeroCrossingGuardPolicy::DeferUntilZeroCrossing {
                max_wait_samples,
                polarity,
                crossing_epsilon,
            } => (max_wait_samples, polarity, crossing_epsilon),
            _ => return true,
        };

        self.wait_samples_elapsed += 1;
        let crossed = match (self.last_ref_sample, reference_audio_sample) {
            (Some(prev), Some(curr)) => detect_zero_crossing(prev, curr, polarity, eps),
            (None, Some(curr)) => curr.abs() <= eps,
            _ => false,
        };
        if let Some(curr) = reference_audio_sample {
            self.last_ref_sample = Some(curr);
        }

        if crossed {
            self.metrics.zero_crossing_triggers += 1;
            self.wait_samples_elapsed = 0;
            return true;
        }
        if self.wait_samples_elapsed >= max_wait {
            self.metrics.zero_crossing_timeouts += 1;
            self.wait_samples_elapsed = 0;
            return true;
        }
        false
    }

    fn compute_next_raw_value(&mut self) -> f64 {
        match self.active_mode {
            SmoothingMode::OnePoleExponential => {
                self.elapsed_samples = self.elapsed_samples.saturating_add(1);
                self.current_value + self.one_pole_coeff * (self.target_value - self.current_value)
            }
            SmoothingMode::Linear => {
                if self.total_samples == 0 {
                    return self.target_value;
                }
                self.elapsed_samples = self
                    .elapsed_samples
                    .saturating_add(1)
                    .min(self.total_samples);
                let progress = self.elapsed_samples as f64 / self.total_samples as f64;
                self.start_value + (self.target_value - self.start_value) * progress
            }
            SmoothingMode::LogFrequencyHz => {
                if self.total_samples == 0 {
                    return self.target_value;
                }
                self.elapsed_samples = self
                    .elapsed_samples
                    .saturating_add(1)
                    .min(self.total_samples);
                let progress = self.elapsed_samples as f64 / self.total_samples as f64;
                match log_frequency_interpolate(self.start_value, self.target_value, progress) {
                    Ok(v) => v,
                    Err(_) => self.target_value,
                }
            }
            SmoothingMode::CosineSCurve => {
                if self.total_samples == 0 {
                    return self.target_value;
                }
                self.elapsed_samples = self
                    .elapsed_samples
                    .saturating_add(1)
                    .min(self.total_samples);
                let progress = self.elapsed_samples as f64 / self.total_samples as f64;
                let weight = cosine_s_curve_weight(progress);
                self.start_value + (self.target_value - self.start_value) * weight
            }
        }
    }

    fn apply_slew_limit(&mut self, prev: f64, proposed: f64) -> f64 {
        let Some(max_step) = self
            .config
            .step_guard
            .effective_max_step_per_sample(self.sample_rate_hz)
        else {
            return proposed;
        };
        let diff = proposed - prev;
        if diff.abs() > max_step {
            self.metrics.slew_clamps += 1;
            prev + diff.signum() * max_step
        } else {
            proposed
        }
    }

    fn record_step_delta(&mut self, delta: f64) {
        if delta > self.metrics.max_observed_step_delta {
            self.metrics.max_observed_step_delta = delta;
        }
    }
}

fn validate_value_in_config(
    config: &SmootherConfig,
    mode: SmoothingMode,
    value: f64,
) -> Result<(), ZipperGuardError> {
    if !value.is_finite() {
        return Err(ZipperGuardError::NonFiniteValue {
            field: "参数目标值",
            value,
        });
    }
    if value < config.min_value || value > config.max_value {
        return Err(ZipperGuardError::ValueOutOfRange {
            value,
            min: config.min_value,
            max: config.max_value,
        });
    }
    if mode == SmoothingMode::LogFrequencyHz && value < MIN_LOG_HZ_DOMAIN {
        return Err(ZipperGuardError::LogFrequencyRequiresPositiveDomain { value });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScheduledParamChange {
    pub sequence_id: u64,
    pub slot_id: ParameterSlotId,
    pub sample_offset: usize,
    pub target_value: f64,
    pub override_mode: Option<SmoothingMode>,
    pub override_time_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SchedulerBlockSummary {
    pub block_len: usize,
    pub active_slots_at_start: usize,
    pub active_slots_at_end: usize,
    pub skipped_settled_slots: usize,
    pub applied_events: usize,
    pub total_samples_computed: usize,
    pub total_samples_skipped: usize,
    pub sample_rate_hz: f64,
    pub final_values: BTreeMap<ParameterSlotId, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SampleRateChangeAudit {
    pub old_sample_rate_hz: f64,
    pub new_sample_rate_hz: f64,
    pub recalculated_slots: usize,
    pub per_slot_reports: BTreeMap<ParameterSlotId, SampleRateRecalcReport>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotSnapshot {
    pub slot_id: ParameterSlotId,
    pub mode: SmoothingMode,
    pub state: SmoothingState,
    pub current_value: f64,
    pub target_value: f64,
    pub remaining_samples: u64,
    pub one_pole_coeff: f64,
    pub settled_blocks_skipped: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZipperGuardSnapshot {
    pub sample_rate_hz: f64,
    pub slot_count: usize,
    pub active_slot_count: usize,
    pub settled_slot_count: usize,
    pub total_blocks_processed: u64,
    pub slot_states: BTreeMap<ParameterSlotId, SlotSnapshot>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipperGuardDiagnosticReport {
    pub summary_zh: String,
    pub slot_lines_zh: Vec<String>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug)]
pub struct ZipperGuardScheduler {
    sample_rate_hz: f64,
    slots: BTreeMap<ParameterSlotId, ParameterSmoother>,
    active_slots: BTreeSet<ParameterSlotId>,
    pending_events: BTreeMap<(usize, u64), ScheduledParamChange>,
    next_sequence_id: u64,
    total_blocks_processed: u64,
}

impl ZipperGuardScheduler {
    pub fn new(sample_rate_hz: f64) -> Result<Self, ZipperGuardError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            slots: BTreeMap::new(),
            active_slots: BTreeSet::new(),
            pending_events: BTreeMap::new(),
            next_sequence_id: 1,
            total_blocks_processed: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn active_slots(&self) -> &BTreeSet<ParameterSlotId> {
        &self.active_slots
    }

    pub fn slot(&self, slot_id: ParameterSlotId) -> Option<&ParameterSmoother> {
        self.slots.get(&slot_id)
    }

    pub fn slot_mut(&mut self, slot_id: ParameterSlotId) -> Option<&mut ParameterSmoother> {
        self.slots.get_mut(&slot_id)
    }

    pub fn register_slot(
        &mut self,
        slot_id: ParameterSlotId,
        config: SmootherConfig,
        initial_value: f64,
    ) -> Result<(), ZipperGuardError> {
        if self.slots.contains_key(&slot_id) {
            return Err(ZipperGuardError::DuplicateSlotId(slot_id.0));
        }
        let smoother = ParameterSmoother::new(config, self.sample_rate_hz, initial_value)?;
        self.slots.insert(slot_id, smoother);
        Ok(())
    }

    pub fn unregister_slot(&mut self, slot_id: ParameterSlotId) -> Result<(), ZipperGuardError> {
        if self.slots.remove(&slot_id).is_none() {
            return Err(ZipperGuardError::UnknownSlotId(slot_id.0));
        }
        self.active_slots.remove(&slot_id);
        self.pending_events.retain(|_, ev| ev.slot_id != slot_id);
        Ok(())
    }

    pub fn schedule_change(
        &mut self,
        slot_id: ParameterSlotId,
        sample_offset: usize,
        target_value: f64,
        override_mode: Option<SmoothingMode>,
        override_time_ms: Option<f64>,
    ) -> Result<u64, ZipperGuardError> {
        let Some(smoother) = self.slots.get(&slot_id) else {
            return Err(ZipperGuardError::UnknownSlotId(slot_id.0));
        };
        let mode = override_mode.unwrap_or(smoother.config().mode);
        let time_ms = override_time_ms.unwrap_or(smoother.config().time_ms);
        validate_smoothing_time_ms(time_ms)?;
        validate_value_in_config(smoother.config(), mode, target_value)?;

        let seq = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        let event = ScheduledParamChange {
            sequence_id: seq,
            slot_id,
            sample_offset,
            target_value,
            override_mode,
            override_time_ms,
        };
        self.pending_events.insert((sample_offset, seq), event);
        Ok(seq)
    }

    pub fn set_sample_rate(
        &mut self,
        new_sample_rate_hz: f64,
    ) -> Result<SampleRateChangeAudit, ZipperGuardError> {
        validate_sample_rate(new_sample_rate_hz)?;
        let old_sr = self.sample_rate_hz;
        self.sample_rate_hz = new_sample_rate_hz;
        let mut per_slot_reports = BTreeMap::new();
        let mut settled_now = Vec::new();
        for (&slot_id, smoother) in &mut self.slots {
            let report = smoother.set_sample_rate(new_sample_rate_hz)?;
            if smoother.is_settled() {
                settled_now.push(slot_id);
            }
            per_slot_reports.insert(slot_id, report);
        }
        for slot_id in settled_now {
            self.active_slots.remove(&slot_id);
        }
        Ok(SampleRateChangeAudit {
            old_sample_rate_hz: old_sr,
            new_sample_rate_hz,
            recalculated_slots: per_slot_reports.len(),
            per_slot_reports,
        })
    }

    pub fn process_block_into(
        &mut self,
        block_len: usize,
        reference_audio: Option<&[f64]>,
        outputs: &mut BTreeMap<ParameterSlotId, Vec<f64>>,
    ) -> Result<SchedulerBlockSummary, ZipperGuardError> {
        if block_len == 0 {
            return Err(ZipperGuardError::InvalidBlockLength(0));
        }
        if let Some(ref_buf) = reference_audio {
            if ref_buf.len() != block_len {
                return Err(ZipperGuardError::ReferenceSignalLengthMismatch {
                    expected: block_len,
                    actual: ref_buf.len(),
                });
            }
        }
        for (&(offset, _), _) in &self.pending_events {
            if offset >= block_len {
                return Err(ZipperGuardError::SampleOffsetOutOfBlock { offset, block_len });
            }
        }

        for &slot_id in self.slots.keys() {
            let buf = outputs
                .entry(slot_id)
                .or_insert_with(|| vec![0.0; block_len]);
            if buf.len() != block_len {
                return Err(ZipperGuardError::OutputBufferLengthMismatch {
                    expected: block_len,
                    actual: buf.len(),
                });
            }
        }

        let events_by_slot = self.drain_events_by_slot();
        let active_slots_at_start = self.active_slots.len();
        let mut skipped_settled_slots = 0usize;
        let mut applied_events = 0usize;
        let mut total_samples_computed = 0usize;
        let mut total_samples_skipped = 0usize;
        let mut final_values = BTreeMap::new();

        for (&slot_id, smoother) in &mut self.slots {
            let Some(out_buf) = outputs.get_mut(&slot_id) else {
                continue;
            };
            let slot_events = events_by_slot.get(&slot_id);
            let has_events = slot_events.map(|v| !v.is_empty()).unwrap_or(false);

            if !has_events && smoother.is_settled() {
                let rep = smoother.process_block(out_buf, reference_audio)?;
                skipped_settled_slots += 1;
                total_samples_skipped += rep.samples_skipped;
                final_values.insert(slot_id, rep.final_value);
                self.active_slots.remove(&slot_id);
                continue;
            }

            if !has_events {
                let rep = smoother.process_block(out_buf, reference_audio)?;
                total_samples_computed += rep.samples_computed;
                total_samples_skipped += rep.samples_skipped;
                final_values.insert(slot_id, rep.final_value);
                if smoother.is_settled() {
                    self.active_slots.remove(&slot_id);
                } else {
                    self.active_slots.insert(slot_id);
                }
                continue;
            }

            let mut cursor = 0usize;
            if let Some(ev_list) = slot_events {
                for ev in ev_list {
                    if ev.sample_offset > cursor {
                        let ref_slice = reference_audio.map(|r| &r[cursor..ev.sample_offset]);
                        let rep = smoother
                            .process_block(&mut out_buf[cursor..ev.sample_offset], ref_slice)?;
                        total_samples_computed += rep.samples_computed;
                        total_samples_skipped += rep.samples_skipped;
                        cursor = ev.sample_offset;
                    }
                    let _ = smoother.set_target_with_override(
                        ev.target_value,
                        ev.override_mode,
                        ev.override_time_ms,
                    )?;
                    applied_events += 1;
                }
            }

            if cursor < block_len {
                let ref_slice = reference_audio.map(|r| &r[cursor..block_len]);
                let rep = smoother.process_block(&mut out_buf[cursor..block_len], ref_slice)?;
                total_samples_computed += rep.samples_computed;
                total_samples_skipped += rep.samples_skipped;
            }

            final_values.insert(slot_id, smoother.current_value());
            if smoother.is_settled() {
                self.active_slots.remove(&slot_id);
            } else {
                self.active_slots.insert(slot_id);
            }
        }

        self.total_blocks_processed = self.total_blocks_processed.saturating_add(1);
        Ok(SchedulerBlockSummary {
            block_len,
            active_slots_at_start,
            active_slots_at_end: self.active_slots.len(),
            skipped_settled_slots,
            applied_events,
            total_samples_computed,
            total_samples_skipped,
            sample_rate_hz: self.sample_rate_hz,
            final_values,
        })
    }

    pub fn snapshot(&self) -> ZipperGuardSnapshot {
        let mut slot_states = BTreeMap::new();
        let mut settled_count = 0usize;
        for (&slot_id, smoother) in &self.slots {
            if smoother.is_settled() {
                settled_count += 1;
            }
            slot_states.insert(
                slot_id,
                SlotSnapshot {
                    slot_id,
                    mode: smoother.active_mode(),
                    state: smoother.state(),
                    current_value: smoother.current_value(),
                    target_value: smoother.target_value(),
                    remaining_samples: smoother.remaining_samples(),
                    one_pole_coeff: smoother.one_pole_coeff(),
                    settled_blocks_skipped: smoother.metrics().settled_blocks_skipped,
                },
            );
        }
        let fingerprint = compute_snapshot_fingerprint(
            self.sample_rate_hz,
            self.total_blocks_processed,
            &slot_states,
        );
        ZipperGuardSnapshot {
            sample_rate_hz: self.sample_rate_hz,
            slot_count: self.slots.len(),
            active_slot_count: self.active_slots.len(),
            settled_slot_count: settled_count,
            total_blocks_processed: self.total_blocks_processed,
            slot_states,
            fingerprint_fnv1a64: fingerprint,
        }
    }

    pub fn diagnostic_report(&self) -> ZipperGuardDiagnosticReport {
        let snap = self.snapshot();
        let summary_zh = format!(
            "拉链噪声防护调度器运行于 {:.1} Hz：共 {} 个参数槽位，活跃 {} 个，已收敛跳过 {} 个，累计处理 {} 个音频块",
            snap.sample_rate_hz,
            snap.slot_count,
            snap.active_slot_count,
            snap.settled_slot_count,
            snap.total_blocks_processed
        );
        let mut slot_lines_zh = Vec::with_capacity(snap.slot_states.len());
        for (slot_id, st) in &snap.slot_states {
            slot_lines_zh.push(format!(
                "槽位 {} [{} / {}]：当前值 {:.6}，目标值 {:.6}，剩余 {} 样本，已跳过 {} 块",
                slot_id.0,
                st.mode.label_zh(),
                st.state.label_zh(),
                st.current_value,
                st.target_value,
                st.remaining_samples,
                st.settled_blocks_skipped
            ));
        }
        ZipperGuardDiagnosticReport {
            summary_zh,
            slot_lines_zh,
            fingerprint_fnv1a64: snap.fingerprint_fnv1a64,
        }
    }

    fn drain_events_by_slot(&mut self) -> BTreeMap<ParameterSlotId, Vec<ScheduledParamChange>> {
        let mut grouped: BTreeMap<ParameterSlotId, Vec<ScheduledParamChange>> = BTreeMap::new();
        let drained = std::mem::take(&mut self.pending_events);
        for (_, ev) in drained {
            grouped.entry(ev.slot_id).or_default().push(ev);
        }
        grouped
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_snapshot_fingerprint(
    sample_rate_hz: f64,
    total_blocks_processed: u64,
    slot_states: &BTreeMap<ParameterSlotId, SlotSnapshot>,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut h, &sample_rate_hz.to_bits().to_le_bytes());
    fnv1a_update(&mut h, &total_blocks_processed.to_le_bytes());
    for (slot_id, st) in slot_states {
        fnv1a_update(&mut h, &slot_id.0.to_le_bytes());
        fnv1a_update(&mut h, &[st.mode.code(), st.state.code()]);
        fnv1a_update(&mut h, &st.current_value.to_bits().to_le_bytes());
        fnv1a_update(&mut h, &st.target_value.to_bits().to_le_bytes());
        fnv1a_update(&mut h, &st.remaining_samples.to_le_bytes());
        fnv1a_update(&mut h, &st.one_pole_coeff.to_bits().to_le_bytes());
    }
    h
}

pub fn default_time_constant_basis_code(basis: TimeConstantBasis) -> u8 {
    basis.code()
}

#[cfg(test)]
mod tests;
