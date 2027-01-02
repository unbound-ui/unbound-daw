use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PICKUP_TOLERANCE: f64 = 0.015;
const DEFAULT_DEADBAND_NORM: f64 = 0.008;
const DEFAULT_HYSTERESIS_NORM: f64 = 0.004;
const DEFAULT_RELATIVE_STEP_NORM: f64 = 1.0 / 127.0;
const EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiLearnError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    Invalid7BitValue(u8),
    Invalid14BitValue(u16),
    Invalid14BitPair {
        msb_cc: u8,
        lsb_cc: u8,
    },
    InvalidRange {
        min_bps: i64,
        max_bps: i64,
    },
    InvalidCurveTension,
    InvalidTolerance,
    InvalidStepSize,
    InvalidParamId,
    InvalidParamValue,
    BindingAlreadyExists(String),
    SourceConflict {
        source_desc: String,
        existing_binding: String,
    },
    BindingNotFound(String),
    LearnNotArmed,
}

impl fmt::Display for MidiLearnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道号 {}，有效范围为 0 至 15", ch)
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "无效的 CC 控制器编号 {}，有效范围为 0 至 127", cc)
            }
            Self::Invalid7BitValue(val) => {
                write!(f, "无效的 7-bit MIDI 数值 {}，有效范围为 0 至 127", val)
            }
            Self::Invalid14BitValue(val) => {
                write!(f, "无效的 14-bit MIDI 数值 {}，有效范围为 0 至 16383", val)
            }
            Self::Invalid14BitPair { msb_cc, lsb_cc } => {
                write!(
                    f,
                    "无效的 14-bit CC 配对：MSB {} 须在 0 至 31 之间且 LSB {} 须等于 MSB + 32",
                    msb_cc, lsb_cc
                )
            }
            Self::InvalidRange { min_bps, max_bps } => {
                write!(
                    f,
                    "无效的映射范围：最小值({}万分比)与最大值({}万分比)须在 0.0 至 1.0 之间且最小值严格小于最大值",
                    min_bps, max_bps
                )
            }
            Self::InvalidCurveTension => {
                write!(f, "无效的响应曲线张力参数，必须为大于 0 的有限浮点数")
            }
            Self::InvalidTolerance => {
                write!(
                    f,
                    "无效的容差或死区阈值，必须位于 0.0 至 0.5 之间的有限浮点数"
                )
            }
            Self::InvalidStepSize => {
                write!(f, "无效的相对编码器步长或加速度参数，必须为正有限浮点数")
            }
            Self::InvalidParamId => {
                write!(f, "目标参数标识不能为空白字符串")
            }
            Self::InvalidParamValue => {
                write!(
                    f,
                    "参数归一化数值无效，必须位于 0.0 至 1.0 之间的有限浮点数"
                )
            }
            Self::BindingAlreadyExists(id) => {
                write!(f, "映射绑定标识「{}」已存在，无法重复注册", id)
            }
            Self::SourceConflict {
                source_desc,
                existing_binding,
            } => {
                write!(
                    f,
                    "控制器来源「{}」已被绑定「{}」占用，当前冲突策略禁止重复绑定",
                    source_desc, existing_binding
                )
            }
            Self::BindingNotFound(id) => {
                write!(f, "未找到指定的映射绑定「{}」", id)
            }
            Self::LearnNotArmed => {
                write!(f, "MIDI Learn 监听会话尚未武装，无法捕获控制器输入")
            }
        }
    }
}

impl Error for MidiLearnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelativeEncoding {
    TwosComplement,
    BinaryOffset,
}

impl RelativeEncoding {
    pub fn decode_delta(self, raw_byte: u8) -> Result<i16, MidiLearnError> {
        if raw_byte > 127 {
            return Err(MidiLearnError::Invalid7BitValue(raw_byte));
        }
        let delta = match self {
            Self::TwosComplement => {
                if raw_byte == 0 || raw_byte == 64 {
                    0
                } else if raw_byte < 64 {
                    i16::from(raw_byte)
                } else {
                    i16::from(raw_byte) - 128
                }
            }
            Self::BinaryOffset => i16::from(raw_byte) - 64,
        };
        Ok(delta)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TwosComplement => "二补码相对编码",
            Self::BinaryOffset => "二进制偏移相对编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerSource {
    Cc7Bit {
        channel: u8,
        cc: u8,
    },
    Cc14Bit {
        channel: u8,
        msb_cc: u8,
        lsb_cc: u8,
    },
    Nrpn14Bit {
        channel: u8,
        param_msb: u8,
        param_lsb: u8,
    },
    RelativeEncoder {
        channel: u8,
        cc: u8,
        encoding: RelativeEncoding,
    },
}

impl ControllerSource {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Cc7Bit { channel, cc } => {
                validate_channel(channel)?;
                validate_cc(cc)?;
            }
            Self::Cc14Bit {
                channel,
                msb_cc,
                lsb_cc,
            } => {
                validate_channel(channel)?;
                if msb_cc > 31 || lsb_cc != msb_cc + 32 {
                    return Err(MidiLearnError::Invalid14BitPair { msb_cc, lsb_cc });
                }
            }
            Self::Nrpn14Bit {
                channel,
                param_msb,
                param_lsb,
            } => {
                validate_channel(channel)?;
                validate_cc(param_msb)?;
                validate_cc(param_lsb)?;
            }
            Self::RelativeEncoder { channel, cc, .. } => {
                validate_channel(channel)?;
                validate_cc(cc)?;
            }
        }
        Ok(())
    }

    pub fn is_relative(self) -> bool {
        matches!(self, Self::RelativeEncoder { .. })
    }

    pub fn describe_zh(self) -> String {
        match self {
            Self::Cc7Bit { channel, cc } => {
                format!("通道{} 7-bit CC#{}", channel + 1, cc)
            }
            Self::Cc14Bit {
                channel,
                msb_cc,
                lsb_cc,
            } => {
                format!("通道{} 14-bit CC#{}/{}", channel + 1, msb_cc, lsb_cc)
            }
            Self::Nrpn14Bit {
                channel,
                param_msb,
                param_lsb,
            } => {
                let param_num = (u16::from(param_msb) << 7) | u16::from(param_lsb);
                format!(
                    "通道{} 14-bit NRPN#{} (MSB:{}/LSB:{})",
                    channel + 1,
                    param_num,
                    param_msb,
                    param_lsb
                )
            }
            Self::RelativeEncoder {
                channel,
                cc,
                encoding,
            } => {
                format!(
                    "通道{} 相对编码器 CC#{} ({})",
                    channel + 1,
                    cc,
                    encoding.label_zh()
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMidiCcEvent {
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
    pub timestamp_ms: u64,
}

impl RawMidiCcEvent {
    pub fn new(channel: u8, cc: u8, value: u8, timestamp_ms: u64) -> Result<Self, MidiLearnError> {
        validate_channel(channel)?;
        validate_cc(cc)?;
        validate_7bit(value)?;
        Ok(Self {
            channel,
            cc,
            value,
            timestamp_ms,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecodedControllerEvent {
    Absolute7Bit {
        channel: u8,
        cc: u8,
        raw: u8,
        norm: f64,
        timestamp_ms: u64,
    },
    Absolute14Bit {
        channel: u8,
        msb_cc: u8,
        lsb_cc: u8,
        raw: u16,
        norm: f64,
        timestamp_ms: u64,
    },
    Nrpn14Bit {
        channel: u8,
        param_msb: u8,
        param_lsb: u8,
        raw: u16,
        norm: f64,
        timestamp_ms: u64,
    },
    RelativeStep {
        channel: u8,
        cc: u8,
        encoding: RelativeEncoding,
        delta: i16,
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic { tension: f64 },
    Exponential { tension: f64 },
    SCurve { steepness: f64 },
}

impl ResponseCurve {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { tension }
            | Self::Exponential { tension }
            | Self::SCurve { steepness: tension } => {
                if !tension.is_finite() || tension <= 0.0 || tension > 16.0 {
                    Err(MidiLearnError::InvalidCurveTension)
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn apply(self, x: f64) -> f64 {
        let clamped = clamp01(x);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic { tension } => 1.0 - (1.0 - clamped).powf(tension),
            Self::Exponential { tension } => clamped.powf(tension),
            Self::SCurve { steepness } => {
                if clamped <= 0.5 {
                    0.5 * (2.0 * clamped).powf(steepness)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - clamped)).powf(steepness)
                }
            }
        }
    }

    pub fn invert(self, y: f64) -> f64 {
        let clamped = clamp01(y);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic { tension } => 1.0 - (1.0 - clamped).powf(1.0 / tension),
            Self::Exponential { tension } => clamped.powf(1.0 / tension),
            Self::SCurve { steepness } => {
                let inv = 1.0 / steepness;
                if clamped <= 0.5 {
                    0.5 * (2.0 * clamped).powf(inv)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - clamped)).powf(inv)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MappingRange {
    pub min_norm: f64,
    pub max_norm: f64,
    pub inverted: bool,
    pub curve: ResponseCurve,
}

impl Default for MappingRange {
    fn default() -> Self {
        Self {
            min_norm: 0.0,
            max_norm: 1.0,
            inverted: false,
            curve: ResponseCurve::Linear,
        }
    }
}

impl MappingRange {
    pub fn new(
        min_norm: f64,
        max_norm: f64,
        inverted: bool,
        curve: ResponseCurve,
    ) -> Result<Self, MidiLearnError> {
        let range = Self {
            min_norm,
            max_norm,
            inverted,
            curve,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(self) -> Result<(), MidiLearnError> {
        if !self.min_norm.is_finite()
            || !self.max_norm.is_finite()
            || self.min_norm < 0.0
            || self.max_norm > 1.0
            || self.min_norm >= self.max_norm
        {
            let min_bps = if self.min_norm.is_finite() {
                (self.min_norm * 10000.0).round() as i64
            } else {
                -1
            };
            let max_bps = if self.max_norm.is_finite() {
                (self.max_norm * 10000.0).round() as i64
            } else {
                -1
            };
            return Err(MidiLearnError::InvalidRange { min_bps, max_bps });
        }
        self.curve.validate()?;
        Ok(())
    }

    pub fn map_hardware_to_param(self, hw_norm: f64) -> f64 {
        let shaped = self.curve.apply(clamp01(hw_norm));
        let oriented = if self.inverted { 1.0 - shaped } else { shaped };
        clamp01(self.min_norm + oriented * (self.max_norm - self.min_norm))
    }

    pub fn unmap_param_to_hardware(self, param_norm: f64) -> f64 {
        let span = self.max_norm - self.min_norm;
        if span <= EPSILON {
            return 0.0;
        }
        let oriented = clamp01((clamp01(param_norm) - self.min_norm) / span);
        let shaped = if self.inverted {
            1.0 - oriented
        } else {
            oriented
        };
        clamp01(self.curve.invert(shaped))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeEncoderConfig {
    pub step_norm: f64,
    pub acceleration: f64,
}

impl Default for RelativeEncoderConfig {
    fn default() -> Self {
        Self {
            step_norm: DEFAULT_RELATIVE_STEP_NORM,
            acceleration: 1.0,
        }
    }
}

impl RelativeEncoderConfig {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        if !self.step_norm.is_finite()
            || self.step_norm <= 0.0
            || self.step_norm > 0.5
            || !self.acceleration.is_finite()
            || self.acceleration < 1.0
            || self.acceleration > 4.0
        {
            return Err(MidiLearnError::InvalidStepSize);
        }
        Ok(())
    }

    pub fn delta_to_norm_offset(self, delta: i16) -> f64 {
        if delta == 0 {
            return 0.0;
        }
        let sign = if delta > 0 { 1.0 } else { -1.0 };
        let mag = f64::from(delta.unsigned_abs());
        sign * self.step_norm * mag.powf(self.acceleration)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterFilterConfig {
    pub deadband_norm: f64,
    pub hysteresis_norm: f64,
    pub min_interval_ms: u64,
    pub max_single_step_jump_norm: Option<f64>,
}

impl Default for JitterFilterConfig {
    fn default() -> Self {
        Self {
            deadband_norm: DEFAULT_DEADBAND_NORM,
            hysteresis_norm: DEFAULT_HYSTERESIS_NORM,
            min_interval_ms: 0,
            max_single_step_jump_norm: None,
        }
    }
}

impl JitterFilterConfig {
    pub fn validate(self) -> Result<(), MidiLearnError> {
        if !self.deadband_norm.is_finite()
            || self.deadband_norm < 0.0
            || self.deadband_norm > 0.5
            || !self.hysteresis_norm.is_finite()
            || self.hysteresis_norm < 0.0
            || self.hysteresis_norm > 0.5
        {
            return Err(MidiLearnError::InvalidTolerance);
        }
        if let Some(jump) = self.max_single_step_jump_norm
            && (!jump.is_finite() || jump <= 0.0 || jump > 1.0)
        {
            return Err(MidiLearnError::InvalidTolerance);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JitterFilterOutcome {
    Accepted { filtered_norm: f64 },
    SuppressedDeadband,
    SuppressedHysteresis,
    SuppressedMinInterval,
    PendingSpikeConfirmation,
}

#[derive(Debug, Clone)]
pub struct PotentiometerJitterFilter {
    config: JitterFilterConfig,
    last_accepted_norm: Option<f64>,
    last_accepted_ts_ms: Option<u64>,
    last_direction: i8,
    pending_spike_norm: Option<f64>,
    suppressed_count: u64,
}

impl PotentiometerJitterFilter {
    pub fn new(config: JitterFilterConfig) -> Result<Self, MidiLearnError> {
        config.validate()?;
        Ok(Self {
            config,
            last_accepted_norm: None,
            last_accepted_ts_ms: None,
            last_direction: 0,
            pending_spike_norm: None,
            suppressed_count: 0,
        })
    }

    pub fn process(&mut self, raw_norm: f64, timestamp_ms: u64) -> JitterFilterOutcome {
        let clamped = clamp01(raw_norm);
        let Some(prev) = self.last_accepted_norm else {
            self.last_accepted_norm = Some(clamped);
            self.last_accepted_ts_ms = Some(timestamp_ms);
            return JitterFilterOutcome::Accepted {
                filtered_norm: clamped,
            };
        };

        if let Some(last_ts) = self.last_accepted_ts_ms
            && self.config.min_interval_ms > 0
            && timestamp_ms.saturating_sub(last_ts) < self.config.min_interval_ms
            && (clamped - prev).abs() < 0.25
        {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
            return JitterFilterOutcome::SuppressedMinInterval;
        }

        let diff = clamped - prev;
        let abs_diff = diff.abs();

        if let Some(max_jump) = self.config.max_single_step_jump_norm
            && abs_diff > max_jump
        {
            if let Some(pending) = self.pending_spike_norm {
                if (clamped - pending).abs() <= self.config.deadband_norm.max(0.05) {
                    self.pending_spike_norm = None;
                } else {
                    self.pending_spike_norm = Some(clamped);
                    self.suppressed_count = self.suppressed_count.saturating_add(1);
                    return JitterFilterOutcome::PendingSpikeConfirmation;
                }
            } else {
                self.pending_spike_norm = Some(clamped);
                self.suppressed_count = self.suppressed_count.saturating_add(1);
                return JitterFilterOutcome::PendingSpikeConfirmation;
            }
        } else {
            self.pending_spike_norm = None;
        }

        let is_boundary = clamped <= EPSILON || (1.0 - clamped) <= EPSILON;
        if !is_boundary && abs_diff <= self.config.deadband_norm {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
            return JitterFilterOutcome::SuppressedDeadband;
        }

        let new_dir = if diff > 0.0 {
            1
        } else if diff < 0.0 {
            -1
        } else {
            0
        };

        if !is_boundary
            && self.last_direction != 0
            && new_dir != 0
            && new_dir != self.last_direction
            && abs_diff <= self.config.deadband_norm + self.config.hysteresis_norm
        {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
            return JitterFilterOutcome::SuppressedHysteresis;
        }

        self.last_accepted_norm = Some(clamped);
        self.last_accepted_ts_ms = Some(timestamp_ms);
        if new_dir != 0 {
            self.last_direction = new_dir;
        }
        JitterFilterOutcome::Accepted {
            filtered_norm: clamped,
        }
    }

    pub fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }

    pub fn reset(&mut self) {
        self.last_accepted_norm = None;
        self.last_accepted_ts_ms = None;
        self.last_direction = 0;
        self.pending_spike_norm = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeoverStrategy {
    InstantJump,
    PickupCatch,
    ValueScaling,
}

impl TakeoverStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InstantJump => "立即跳变",
            Self::PickupCatch => "穿越捕获（Pickup）",
            Self::ValueScaling => "比例平滑追赶（Value Scaling）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockReason {
    InitialMismatch,
    AutomationWrite,
    PresetSwitch,
    HostManualEdit,
    BankOrPageSwitch,
}

impl UnlockReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InitialMismatch => "初始位置偏差",
            Self::AutomationWrite => "自动化写入接管",
            Self::PresetSwitch => "预设切换刷新",
            Self::HostManualEdit => "宿主界面手动调整",
            Self::BankOrPageSwitch => "控制器页库切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverLockState {
    Uninitialized,
    Locked,
    Unlocked {
        reason: UnlockReason,
        last_hw_norm: f64,
        target_param_norm: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupDirectionHint {
    TurnUp,
    TurnDown,
    Aligned,
}

impl PickupDirectionHint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TurnUp => "硬件值偏低，请向上转动以捕获",
            Self::TurnDown => "硬件值偏高，请向下转动以捕获",
            Self::Aligned => "硬件与参数已对齐锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeoverUpdateResult {
    pub param_id: String,
    pub binding_id: String,
    pub emitted_param_norm: Option<f64>,
    pub lock_state: TakeoverLockState,
    pub direction_hint: PickupDirectionHint,
    pub filter_outcome: JitterFilterOutcome,
    pub note_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    AllowMacroFanOut,
    RejectDuplicateSource,
    ReplaceExistingBinding,
}

#[derive(Debug, Clone)]
pub struct MappingBindingConfig {
    pub binding_id: String,
    pub param_id: String,
    pub source: ControllerSource,
    pub range: MappingRange,
    pub strategy: TakeoverStrategy,
    pub pickup_tolerance_norm: f64,
    pub jitter_filter: JitterFilterConfig,
    pub relative_config: RelativeEncoderConfig,
}

impl MappingBindingConfig {
    pub fn new(
        binding_id: impl Into<String>,
        param_id: impl Into<String>,
        source: ControllerSource,
        strategy: TakeoverStrategy,
    ) -> Result<Self, MidiLearnError> {
        let cfg = Self {
            binding_id: binding_id.into(),
            param_id: param_id.into(),
            source,
            range: MappingRange::default(),
            strategy,
            pickup_tolerance_norm: DEFAULT_PICKUP_TOLERANCE,
            jitter_filter: JitterFilterConfig::default(),
            relative_config: RelativeEncoderConfig::default(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.binding_id.trim().is_empty() || self.param_id.trim().is_empty() {
            return Err(MidiLearnError::InvalidParamId);
        }
        self.source.validate()?;
        self.range.validate()?;
        if !self.pickup_tolerance_norm.is_finite()
            || self.pickup_tolerance_norm < 0.0
            || self.pickup_tolerance_norm > 0.5
        {
            return Err(MidiLearnError::InvalidTolerance);
        }
        self.jitter_filter.validate()?;
        self.relative_config.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct BindingRuntime {
    config: MappingBindingConfig,
    lock_state: TakeoverLockState,
    last_hw_norm: Option<f64>,
    current_param_norm: f64,
    jitter_filter: PotentiometerJitterFilter,
    unlock_count: u64,
    catch_count: u64,
}

impl BindingRuntime {
    fn new(config: MappingBindingConfig, initial_param_norm: f64) -> Result<Self, MidiLearnError> {
        validate_param_norm(initial_param_norm)?;
        let jitter_filter = PotentiometerJitterFilter::new(config.jitter_filter)?;
        let lock_state =
            if config.source.is_relative() || config.strategy == TakeoverStrategy::InstantJump {
                TakeoverLockState::Locked
            } else {
                TakeoverLockState::Uninitialized
            };
        Ok(Self {
            config,
            lock_state,
            last_hw_norm: None,
            current_param_norm: initial_param_norm,
            jitter_filter,
            unlock_count: 0,
            catch_count: 0,
        })
    }

    fn direction_hint(&self) -> PickupDirectionHint {
        match self.lock_state {
            TakeoverLockState::Locked | TakeoverLockState::Uninitialized => {
                PickupDirectionHint::Aligned
            }
            TakeoverLockState::Unlocked {
                last_hw_norm,
                target_param_norm,
                ..
            } => {
                let expected_hw = self.config.range.unmap_param_to_hardware(target_param_norm);
                if (last_hw_norm - expected_hw).abs() <= self.config.pickup_tolerance_norm {
                    PickupDirectionHint::Aligned
                } else if last_hw_norm < expected_hw {
                    PickupDirectionHint::TurnUp
                } else {
                    PickupDirectionHint::TurnDown
                }
            }
        }
    }

    fn on_host_param_change(&mut self, new_param_norm: f64, reason: UnlockReason) {
        let clamped = clamp01(new_param_norm);
        self.current_param_norm = clamped;
        if self.config.source.is_relative() || self.config.strategy == TakeoverStrategy::InstantJump
        {
            self.lock_state = TakeoverLockState::Locked;
            return;
        }
        if let Some(last_hw) = self.last_hw_norm {
            let mapped_hw = self.config.range.map_hardware_to_param(last_hw);
            if (mapped_hw - clamped).abs() > self.config.pickup_tolerance_norm {
                self.lock_state = TakeoverLockState::Unlocked {
                    reason,
                    last_hw_norm: last_hw,
                    target_param_norm: clamped,
                };
                self.unlock_count = self.unlock_count.saturating_add(1);
            } else {
                self.lock_state = TakeoverLockState::Locked;
            }
        } else {
            self.lock_state = TakeoverLockState::Uninitialized;
        }
    }

    fn process_absolute(&mut self, raw_hw_norm: f64, timestamp_ms: u64) -> TakeoverUpdateResult {
        let filter_outcome = self.jitter_filter.process(raw_hw_norm, timestamp_ms);
        let filtered_hw = match filter_outcome {
            JitterFilterOutcome::Accepted { filtered_norm } => filtered_norm,
            JitterFilterOutcome::SuppressedDeadband => {
                return TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: None,
                    lock_state: self.lock_state,
                    direction_hint: self.direction_hint(),
                    filter_outcome,
                    note_zh: String::from("电位器微小抖动已被死区滤波器拦截"),
                };
            }
            JitterFilterOutcome::SuppressedHysteresis => {
                return TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: None,
                    lock_state: self.lock_state,
                    direction_hint: self.direction_hint(),
                    filter_outcome,
                    note_zh: String::from("反向回差抖动已被滞回滤波器拦截"),
                };
            }
            JitterFilterOutcome::SuppressedMinInterval => {
                return TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: None,
                    lock_state: self.lock_state,
                    direction_hint: self.direction_hint(),
                    filter_outcome,
                    note_zh: String::from("高频防抖时间窗内报文已抑制"),
                };
            }
            JitterFilterOutcome::PendingSpikeConfirmation => {
                return TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: None,
                    lock_state: self.lock_state,
                    direction_hint: self.direction_hint(),
                    filter_outcome,
                    note_zh: String::from("检测到电位器异常跳变尖峰，等待二次确认"),
                };
            }
        };

        let mapped_param = self.config.range.map_hardware_to_param(filtered_hw);
        let prev_hw = self.last_hw_norm;
        self.last_hw_norm = Some(filtered_hw);

        match self.config.strategy {
            TakeoverStrategy::InstantJump => {
                self.current_param_norm = mapped_param;
                self.lock_state = TakeoverLockState::Locked;
                TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: Some(mapped_param),
                    lock_state: self.lock_state,
                    direction_hint: PickupDirectionHint::Aligned,
                    filter_outcome,
                    note_zh: String::from("立即跳变模式：参数已直接同步至硬件位置"),
                }
            }
            TakeoverStrategy::PickupCatch => {
                self.process_pickup_catch(prev_hw, filtered_hw, mapped_param, filter_outcome)
            }
            TakeoverStrategy::ValueScaling => {
                self.process_value_scaling(prev_hw, filtered_hw, mapped_param, filter_outcome)
            }
        }
    }

    fn process_pickup_catch(
        &mut self,
        prev_hw: Option<f64>,
        filtered_hw: f64,
        mapped_param: f64,
        filter_outcome: JitterFilterOutcome,
    ) -> TakeoverUpdateResult {
        match self.lock_state {
            TakeoverLockState::Locked => {
                self.current_param_norm = mapped_param;
                TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: Some(mapped_param),
                    lock_state: TakeoverLockState::Locked,
                    direction_hint: PickupDirectionHint::Aligned,
                    filter_outcome,
                    note_zh: String::from("穿越捕获模式：已锁定并实时跟随硬件"),
                }
            }
            TakeoverLockState::Uninitialized => {
                if (mapped_param - self.current_param_norm).abs()
                    <= self.config.pickup_tolerance_norm
                {
                    self.lock_state = TakeoverLockState::Locked;
                    self.current_param_norm = mapped_param;
                    self.catch_count = self.catch_count.saturating_add(1);
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: Some(mapped_param),
                        lock_state: TakeoverLockState::Locked,
                        direction_hint: PickupDirectionHint::Aligned,
                        filter_outcome,
                        note_zh: String::from("穿越捕获模式：首次采样即对齐目标并锁定"),
                    }
                } else {
                    self.lock_state = TakeoverLockState::Unlocked {
                        reason: UnlockReason::InitialMismatch,
                        last_hw_norm: filtered_hw,
                        target_param_norm: self.current_param_norm,
                    };
                    self.unlock_count = self.unlock_count.saturating_add(1);
                    let hint = self.direction_hint();
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: None,
                        lock_state: self.lock_state,
                        direction_hint: hint,
                        filter_outcome,
                        note_zh: format!("穿越捕获模式未锁定：{}", hint.label_zh()),
                    }
                }
            }
            TakeoverLockState::Unlocked {
                reason,
                last_hw_norm,
                target_param_norm,
            } => {
                let prev_mapped = self
                    .config
                    .range
                    .map_hardware_to_param(prev_hw.unwrap_or(last_hw_norm));
                let within_tol =
                    (mapped_param - target_param_norm).abs() <= self.config.pickup_tolerance_norm;
                let crossed = (prev_mapped <= target_param_norm
                    && mapped_param >= target_param_norm)
                    || (prev_mapped >= target_param_norm && mapped_param <= target_param_norm);

                if within_tol || crossed {
                    self.lock_state = TakeoverLockState::Locked;
                    self.current_param_norm = mapped_param;
                    self.catch_count = self.catch_count.saturating_add(1);
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: Some(mapped_param),
                        lock_state: TakeoverLockState::Locked,
                        direction_hint: PickupDirectionHint::Aligned,
                        filter_outcome,
                        note_zh: String::from("穿越捕获模式：硬件已穿越目标值并完成无跳变锁定"),
                    }
                } else {
                    self.lock_state = TakeoverLockState::Unlocked {
                        reason,
                        last_hw_norm: filtered_hw,
                        target_param_norm,
                    };
                    let hint = self.direction_hint();
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: None,
                        lock_state: self.lock_state,
                        direction_hint: hint,
                        filter_outcome,
                        note_zh: format!("穿越捕获模式等待捕获：{}", hint.label_zh()),
                    }
                }
            }
        }
    }

    fn process_value_scaling(
        &mut self,
        prev_hw: Option<f64>,
        filtered_hw: f64,
        mapped_param: f64,
        filter_outcome: JitterFilterOutcome,
    ) -> TakeoverUpdateResult {
        match self.lock_state {
            TakeoverLockState::Locked => {
                self.current_param_norm = mapped_param;
                TakeoverUpdateResult {
                    param_id: self.config.param_id.clone(),
                    binding_id: self.config.binding_id.clone(),
                    emitted_param_norm: Some(mapped_param),
                    lock_state: TakeoverLockState::Locked,
                    direction_hint: PickupDirectionHint::Aligned,
                    filter_outcome,
                    note_zh: String::from("比例平滑追赶模式：已锁定并实时跟随硬件"),
                }
            }
            TakeoverLockState::Uninitialized => {
                if (mapped_param - self.current_param_norm).abs()
                    <= self.config.pickup_tolerance_norm
                {
                    self.lock_state = TakeoverLockState::Locked;
                    self.current_param_norm = mapped_param;
                    self.catch_count = self.catch_count.saturating_add(1);
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: Some(mapped_param),
                        lock_state: TakeoverLockState::Locked,
                        direction_hint: PickupDirectionHint::Aligned,
                        filter_outcome,
                        note_zh: String::from("比例平滑追赶模式：首次采样已对齐并锁定"),
                    }
                } else {
                    self.lock_state = TakeoverLockState::Unlocked {
                        reason: UnlockReason::InitialMismatch,
                        last_hw_norm: filtered_hw,
                        target_param_norm: self.current_param_norm,
                    };
                    self.unlock_count = self.unlock_count.saturating_add(1);
                    let hint = self.direction_hint();
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: None,
                        lock_state: self.lock_state,
                        direction_hint: hint,
                        filter_outcome,
                        note_zh: String::from(
                            "比例平滑追赶模式：已记录硬件锚点，下次转动将按比例平滑追赶",
                        ),
                    }
                }
            }
            TakeoverLockState::Unlocked {
                reason,
                last_hw_norm,
                ..
            } => {
                let anchor_hw = prev_hw.unwrap_or(last_hw_norm);
                let hw_delta = filtered_hw - anchor_hw;
                let current_virtual_hw = self
                    .config
                    .range
                    .unmap_param_to_hardware(self.current_param_norm);

                let next_virtual_hw = if hw_delta > 0.0 {
                    let hw_rem = (1.0 - anchor_hw).max(EPSILON);
                    let param_rem = (1.0 - current_virtual_hw).max(0.0);
                    let ratio = (hw_delta / hw_rem).clamp(0.0, 1.0);
                    clamp01(current_virtual_hw + ratio * param_rem)
                } else if hw_delta < 0.0 {
                    let hw_rem = anchor_hw.max(EPSILON);
                    let param_rem = current_virtual_hw.max(0.0);
                    let ratio = ((-hw_delta) / hw_rem).clamp(0.0, 1.0);
                    clamp01(current_virtual_hw - ratio * param_rem)
                } else {
                    current_virtual_hw
                };

                let scaled_param = self.config.range.map_hardware_to_param(next_virtual_hw);
                let prev_gap = anchor_hw - current_virtual_hw;
                let next_gap = filtered_hw - next_virtual_hw;
                let converged = (scaled_param - mapped_param).abs()
                    <= self.config.pickup_tolerance_norm
                    || (prev_gap * next_gap <= 0.0);

                if converged {
                    self.lock_state = TakeoverLockState::Locked;
                    self.current_param_norm = mapped_param;
                    self.catch_count = self.catch_count.saturating_add(1);
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: Some(mapped_param),
                        lock_state: TakeoverLockState::Locked,
                        direction_hint: PickupDirectionHint::Aligned,
                        filter_outcome,
                        note_zh: String::from("比例平滑追赶模式：已平滑收敛至硬件位置并完成锁定"),
                    }
                } else {
                    self.current_param_norm = scaled_param;
                    self.lock_state = TakeoverLockState::Unlocked {
                        reason,
                        last_hw_norm: filtered_hw,
                        target_param_norm: scaled_param,
                    };
                    let hint = self.direction_hint();
                    TakeoverUpdateResult {
                        param_id: self.config.param_id.clone(),
                        binding_id: self.config.binding_id.clone(),
                        emitted_param_norm: Some(scaled_param),
                        lock_state: self.lock_state,
                        direction_hint: hint,
                        filter_outcome,
                        note_zh: String::from("比例平滑追赶模式：参数正按剩余行程比例平滑追赶"),
                    }
                }
            }
        }
    }

    fn process_relative(&mut self, delta: i16) -> TakeoverUpdateResult {
        if delta == 0 {
            return TakeoverUpdateResult {
                param_id: self.config.param_id.clone(),
                binding_id: self.config.binding_id.clone(),
                emitted_param_norm: None,
                lock_state: TakeoverLockState::Locked,
                direction_hint: PickupDirectionHint::Aligned,
                filter_outcome: JitterFilterOutcome::SuppressedDeadband,
                note_zh: String::from("相对编码器零增量报文已忽略"),
            };
        }
        let raw_step = self.config.relative_config.delta_to_norm_offset(delta);
        let oriented_step = if self.config.range.inverted {
            -raw_step
        } else {
            raw_step
        };
        let span = self.config.range.max_norm - self.config.range.min_norm;
        let next_param = (self.current_param_norm + oriented_step * span)
            .clamp(self.config.range.min_norm, self.config.range.max_norm);
        self.current_param_norm = next_param;
        self.lock_state = TakeoverLockState::Locked;
        TakeoverUpdateResult {
            param_id: self.config.param_id.clone(),
            binding_id: self.config.binding_id.clone(),
            emitted_param_norm: Some(next_param),
            lock_state: TakeoverLockState::Locked,
            direction_hint: PickupDirectionHint::Aligned,
            filter_outcome: JitterFilterOutcome::Accepted {
                filtered_norm: next_param,
            },
            note_zh: String::from("相对编码器增量已直接平滑叠加，无需软接管锁定"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingDiagnostic {
    pub binding_id: String,
    pub param_id: String,
    pub source_desc_zh: String,
    pub strategy_zh: String,
    pub lock_state_zh: String,
    pub direction_hint_zh: String,
    pub current_param_norm: f64,
    pub last_hw_norm: Option<f64>,
    pub suppressed_jitter_count: u64,
    pub unlock_count: u64,
    pub catch_count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct MidiStreamDecoder {
    nrpn_param_msb: BTreeMap<u8, u8>,
    nrpn_param_lsb: BTreeMap<u8, u8>,
    nrpn_data_msb: BTreeMap<u8, u8>,
    cc14_msb_cache: BTreeMap<(u8, u8), (u8, u64)>,
    enabled_14bit_msb: BTreeSet<(u8, u8)>,
    relative_sources: BTreeMap<(u8, u8), RelativeEncoding>,
}

impl MidiStreamDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_14bit_cc(&mut self, channel: u8, msb_cc: u8) -> Result<(), MidiLearnError> {
        validate_channel(channel)?;
        if msb_cc > 31 {
            return Err(MidiLearnError::Invalid14BitPair {
                msb_cc,
                lsb_cc: msb_cc.saturating_add(32),
            });
        }
        self.enabled_14bit_msb.insert((channel, msb_cc));
        Ok(())
    }

    pub fn register_relative_cc(
        &mut self,
        channel: u8,
        cc: u8,
        encoding: RelativeEncoding,
    ) -> Result<(), MidiLearnError> {
        validate_channel(channel)?;
        validate_cc(cc)?;
        self.relative_sources.insert((channel, cc), encoding);
        Ok(())
    }

    pub fn decode(
        &mut self,
        event: RawMidiCcEvent,
    ) -> Result<Option<DecodedControllerEvent>, MidiLearnError> {
        validate_channel(event.channel)?;
        validate_cc(event.cc)?;
        validate_7bit(event.value)?;

        match event.cc {
            99 => {
                self.nrpn_param_msb.insert(event.channel, event.value);
                self.nrpn_data_msb.remove(&event.channel);
                return Ok(None);
            }
            98 => {
                self.nrpn_param_lsb.insert(event.channel, event.value);
                self.nrpn_data_msb.remove(&event.channel);
                return Ok(None);
            }
            6 => {
                if self.nrpn_param_msb.contains_key(&event.channel)
                    && self.nrpn_param_lsb.contains_key(&event.channel)
                {
                    self.nrpn_data_msb.insert(event.channel, event.value);
                    return Ok(None);
                }
            }
            38 => {
                if let (Some(&param_msb), Some(&param_lsb), Some(&data_msb)) = (
                    self.nrpn_param_msb.get(&event.channel),
                    self.nrpn_param_lsb.get(&event.channel),
                    self.nrpn_data_msb.get(&event.channel),
                ) {
                    let raw = (u16::from(data_msb) << 7) | u16::from(event.value);
                    return Ok(Some(DecodedControllerEvent::Nrpn14Bit {
                        channel: event.channel,
                        param_msb,
                        param_lsb,
                        raw,
                        norm: f64::from(raw) / 16383.0,
                        timestamp_ms: event.timestamp_ms,
                    }));
                }
            }
            _ => {}
        }

        if let Some(&encoding) = self.relative_sources.get(&(event.channel, event.cc)) {
            let delta = encoding.decode_delta(event.value)?;
            return Ok(Some(DecodedControllerEvent::RelativeStep {
                channel: event.channel,
                cc: event.cc,
                encoding,
                delta,
                timestamp_ms: event.timestamp_ms,
            }));
        }

        if event.cc <= 31 && self.enabled_14bit_msb.contains(&(event.channel, event.cc)) {
            self.cc14_msb_cache
                .insert((event.channel, event.cc), (event.value, event.timestamp_ms));
            return Ok(None);
        }

        if (32..=63).contains(&event.cc) {
            let msb_cc = event.cc - 32;
            if self.enabled_14bit_msb.contains(&(event.channel, msb_cc))
                && let Some(&(msb_val, _)) = self.cc14_msb_cache.get(&(event.channel, msb_cc))
            {
                let raw = (u16::from(msb_val) << 7) | u16::from(event.value);
                return Ok(Some(DecodedControllerEvent::Absolute14Bit {
                    channel: event.channel,
                    msb_cc,
                    lsb_cc: event.cc,
                    raw,
                    norm: f64::from(raw) / 16383.0,
                    timestamp_ms: event.timestamp_ms,
                }));
            }
        }

        Ok(Some(DecodedControllerEvent::Absolute7Bit {
            channel: event.channel,
            cc: event.cc,
            raw: event.value,
            norm: f64::from(event.value) / 127.0,
            timestamp_ms: event.timestamp_ms,
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LearnCaptureOutcome {
    Collecting {
        sample_count: usize,
        hint_zh: String,
    },
    Detected {
        target_param_id: String,
        source: ControllerSource,
        summary_zh: String,
    },
}

#[derive(Debug, Clone)]
pub struct MidiLearnDetector {
    armed_param_id: Option<String>,
    min_samples_for_classification: usize,
    samples: Vec<RawMidiCcEvent>,
    nrpn_msb: BTreeMap<u8, u8>,
    nrpn_lsb: BTreeMap<u8, u8>,
    nrpn_data_msb: BTreeMap<u8, u8>,
}

impl Default for MidiLearnDetector {
    fn default() -> Self {
        Self::new(3)
    }
}

impl MidiLearnDetector {
    pub fn new(min_samples_for_classification: usize) -> Self {
        Self {
            armed_param_id: None,
            min_samples_for_classification: min_samples_for_classification.max(2),
            samples: Vec::new(),
            nrpn_msb: BTreeMap::new(),
            nrpn_lsb: BTreeMap::new(),
            nrpn_data_msb: BTreeMap::new(),
        }
    }

    pub fn arm(&mut self, target_param_id: impl Into<String>) -> Result<(), MidiLearnError> {
        let id = target_param_id.into();
        if id.trim().is_empty() {
            return Err(MidiLearnError::InvalidParamId);
        }
        self.armed_param_id = Some(id);
        self.samples.clear();
        self.nrpn_msb.clear();
        self.nrpn_lsb.clear();
        self.nrpn_data_msb.clear();
        Ok(())
    }

    pub fn disarm(&mut self) {
        self.armed_param_id = None;
        self.samples.clear();
        self.nrpn_msb.clear();
        self.nrpn_lsb.clear();
        self.nrpn_data_msb.clear();
    }

    pub fn is_armed(&self) -> bool {
        self.armed_param_id.is_some()
    }

    pub fn feed(&mut self, event: RawMidiCcEvent) -> Result<LearnCaptureOutcome, MidiLearnError> {
        let Some(target_param_id) = self.armed_param_id.clone() else {
            return Err(MidiLearnError::LearnNotArmed);
        };
        validate_channel(event.channel)?;
        validate_cc(event.cc)?;
        validate_7bit(event.value)?;

        match event.cc {
            99 => {
                self.nrpn_msb.insert(event.channel, event.value);
                return Ok(LearnCaptureOutcome::Collecting {
                    sample_count: self.samples.len(),
                    hint_zh: String::from("已检测到 NRPN 参数高位，继续采集低位与数据报文"),
                });
            }
            98 => {
                self.nrpn_lsb.insert(event.channel, event.value);
                return Ok(LearnCaptureOutcome::Collecting {
                    sample_count: self.samples.len(),
                    hint_zh: String::from("已检测到 NRPN 参数低位，等待数据入口报文"),
                });
            }
            6 => {
                if self.nrpn_msb.contains_key(&event.channel)
                    && self.nrpn_lsb.contains_key(&event.channel)
                {
                    self.nrpn_data_msb.insert(event.channel, event.value);
                    return Ok(LearnCaptureOutcome::Collecting {
                        sample_count: self.samples.len(),
                        hint_zh: String::from("已检测到 NRPN 数据高位，等待低位确认"),
                    });
                }
            }
            38 => {
                if let (Some(&param_msb), Some(&param_lsb), Some(_)) = (
                    self.nrpn_msb.get(&event.channel),
                    self.nrpn_lsb.get(&event.channel),
                    self.nrpn_data_msb.get(&event.channel),
                ) {
                    let source = ControllerSource::Nrpn14Bit {
                        channel: event.channel,
                        param_msb,
                        param_lsb,
                    };
                    self.disarm();
                    return Ok(LearnCaptureOutcome::Detected {
                        target_param_id,
                        source,
                        summary_zh: format!("自动识别成功：{}", source.describe_zh()),
                    });
                }
            }
            _ => {}
        }

        self.samples.push(event);

        if let Some(pair) = self.detect_14bit_pair() {
            self.disarm();
            return Ok(LearnCaptureOutcome::Detected {
                target_param_id,
                source: pair,
                summary_zh: format!("自动识别成功：{}", pair.describe_zh()),
            });
        }

        if self.samples.len() < self.min_samples_for_classification {
            return Ok(LearnCaptureOutcome::Collecting {
                sample_count: self.samples.len(),
                hint_zh: format!(
                    "正在采集控制器特征样本（{}/{}），请继续转动旋钮或编码器",
                    self.samples.len(),
                    self.min_samples_for_classification
                ),
            });
        }

        let source = self.classify_samples();
        self.disarm();
        Ok(LearnCaptureOutcome::Detected {
            target_param_id,
            source,
            summary_zh: format!("自动识别成功：{}", source.describe_zh()),
        })
    }

    fn detect_14bit_pair(&self) -> Option<ControllerSource> {
        let mut seen_by_ch: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        for s in &self.samples {
            seen_by_ch.entry(s.channel).or_default().insert(s.cc);
        }
        for (channel, ccs) in seen_by_ch {
            for &cc in &ccs {
                if cc <= 31 && ccs.contains(&(cc + 32)) {
                    return Some(ControllerSource::Cc14Bit {
                        channel,
                        msb_cc: cc,
                        lsb_cc: cc + 32,
                    });
                }
            }
        }
        None
    }

    fn classify_samples(&self) -> ControllerSource {
        let mut counts: BTreeMap<(u8, u8), usize> = BTreeMap::new();
        for s in &self.samples {
            *counts.entry((s.channel, s.cc)).or_insert(0) += 1;
        }
        let mut best_key = (0u8, 0u8);
        let mut best_count = 0usize;
        for (k, c) in counts {
            if c > best_count {
                best_count = c;
                best_key = k;
            }
        }

        let vals: Vec<u8> = self
            .samples
            .iter()
            .filter(|s| (s.channel, s.cc) == best_key)
            .map(|s| s.value)
            .collect();

        let all_twos_comp = !vals.is_empty()
            && vals
                .iter()
                .all(|&v| (1..=6).contains(&v) || (122..=127).contains(&v));
        let has_twos_repeat_or_wrap = vals
            .windows(2)
            .any(|w| w[0] == w[1] || (w[0] <= 6 && w[1] >= 122) || (w[0] >= 122 && w[1] <= 6));
        if all_twos_comp && has_twos_repeat_or_wrap {
            return ControllerSource::RelativeEncoder {
                channel: best_key.0,
                cc: best_key.1,
                encoding: RelativeEncoding::TwosComplement,
            };
        }

        let all_bin_offset = !vals.is_empty()
            && vals
                .iter()
                .all(|&v| (58..=63).contains(&v) || (65..=70).contains(&v));
        let has_bin_repeat_or_flip = vals
            .windows(2)
            .any(|w| w[0] == w[1] || (w[0] < 64 && w[1] > 64) || (w[0] > 64 && w[1] < 64));
        if all_bin_offset && has_bin_repeat_or_flip {
            return ControllerSource::RelativeEncoder {
                channel: best_key.0,
                cc: best_key.1,
                encoding: RelativeEncoding::BinaryOffset,
            };
        }

        ControllerSource::Cc7Bit {
            channel: best_key.0,
            cc: best_key.1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidiLearnControllerMatrix {
    conflict_policy: ConflictPolicy,
    bindings: BTreeMap<String, BindingRuntime>,
    decoder: MidiStreamDecoder,
    detector: MidiLearnDetector,
}

impl MidiLearnControllerMatrix {
    pub fn new(conflict_policy: ConflictPolicy) -> Self {
        Self {
            conflict_policy,
            bindings: BTreeMap::new(),
            decoder: MidiStreamDecoder::new(),
            detector: MidiLearnDetector::default(),
        }
    }

    pub fn arm_learn(&mut self, target_param_id: impl Into<String>) -> Result<(), MidiLearnError> {
        self.detector.arm(target_param_id)
    }

    pub fn disarm_learn(&mut self) {
        self.detector.disarm();
    }

    pub fn is_learn_armed(&self) -> bool {
        self.detector.is_armed()
    }

    pub fn feed_learn_event(
        &mut self,
        event: RawMidiCcEvent,
    ) -> Result<LearnCaptureOutcome, MidiLearnError> {
        self.detector.feed(event)
    }

    pub fn register_binding(
        &mut self,
        config: MappingBindingConfig,
        initial_param_norm: f64,
    ) -> Result<(), MidiLearnError> {
        config.validate()?;
        validate_param_norm(initial_param_norm)?;

        if self.bindings.contains_key(&config.binding_id) {
            return Err(MidiLearnError::BindingAlreadyExists(config.binding_id));
        }

        let conflicting_ids: Vec<String> = self
            .bindings
            .iter()
            .filter(|(_, rt)| rt.config.source == config.source)
            .map(|(id, _)| id.clone())
            .collect();

        if !conflicting_ids.is_empty() {
            match self.conflict_policy {
                ConflictPolicy::AllowMacroFanOut => {}
                ConflictPolicy::RejectDuplicateSource => {
                    return Err(MidiLearnError::SourceConflict {
                        source_desc: config.source.describe_zh(),
                        existing_binding: conflicting_ids[0].clone(),
                    });
                }
                ConflictPolicy::ReplaceExistingBinding => {
                    for old_id in conflicting_ids {
                        self.bindings.remove(&old_id);
                    }
                }
            }
        }

        match config.source {
            ControllerSource::Cc14Bit {
                channel, msb_cc, ..
            } => {
                self.decoder.register_14bit_cc(channel, msb_cc)?;
            }
            ControllerSource::RelativeEncoder {
                channel,
                cc,
                encoding,
            } => {
                self.decoder.register_relative_cc(channel, cc, encoding)?;
            }
            ControllerSource::Cc7Bit { .. } | ControllerSource::Nrpn14Bit { .. } => {}
        }

        let runtime = BindingRuntime::new(config.clone(), initial_param_norm)?;
        self.bindings.insert(config.binding_id, runtime);
        Ok(())
    }

    pub fn remove_binding(&mut self, binding_id: &str) -> Result<(), MidiLearnError> {
        if self.bindings.remove(binding_id).is_none() {
            return Err(MidiLearnError::BindingNotFound(binding_id.to_string()));
        }
        Ok(())
    }

    pub fn process_raw_midi(
        &mut self,
        event: RawMidiCcEvent,
    ) -> Result<Vec<TakeoverUpdateResult>, MidiLearnError> {
        let Some(decoded) = self.decoder.decode(event)? else {
            return Ok(Vec::new());
        };
        Ok(self.dispatch_decoded(decoded))
    }

    pub fn dispatch_decoded(
        &mut self,
        decoded: DecodedControllerEvent,
    ) -> Vec<TakeoverUpdateResult> {
        let mut results = Vec::new();
        for rt in self.bindings.values_mut() {
            match (rt.config.source, decoded) {
                (
                    ControllerSource::Cc7Bit { channel, cc },
                    DecodedControllerEvent::Absolute7Bit {
                        channel: ev_ch,
                        cc: ev_cc,
                        norm,
                        timestamp_ms,
                        ..
                    },
                ) if channel == ev_ch && cc == ev_cc => {
                    results.push(rt.process_absolute(norm, timestamp_ms));
                }
                (
                    ControllerSource::Cc14Bit {
                        channel,
                        msb_cc,
                        lsb_cc,
                    },
                    DecodedControllerEvent::Absolute14Bit {
                        channel: ev_ch,
                        msb_cc: ev_msb,
                        lsb_cc: ev_lsb,
                        norm,
                        timestamp_ms,
                        ..
                    },
                ) if channel == ev_ch && msb_cc == ev_msb && lsb_cc == ev_lsb => {
                    results.push(rt.process_absolute(norm, timestamp_ms));
                }
                (
                    ControllerSource::Nrpn14Bit {
                        channel,
                        param_msb,
                        param_lsb,
                    },
                    DecodedControllerEvent::Nrpn14Bit {
                        channel: ev_ch,
                        param_msb: ev_msb,
                        param_lsb: ev_lsb,
                        norm,
                        timestamp_ms,
                        ..
                    },
                ) if channel == ev_ch && param_msb == ev_msb && param_lsb == ev_lsb => {
                    results.push(rt.process_absolute(norm, timestamp_ms));
                }
                (
                    ControllerSource::RelativeEncoder {
                        channel,
                        cc,
                        encoding,
                    },
                    DecodedControllerEvent::RelativeStep {
                        channel: ev_ch,
                        cc: ev_cc,
                        encoding: ev_enc,
                        delta,
                        ..
                    },
                ) if channel == ev_ch && cc == ev_cc && encoding == ev_enc => {
                    results.push(rt.process_relative(delta));
                }
                _ => {}
            }
        }
        results
    }

    pub fn notify_host_param_change(
        &mut self,
        param_id: &str,
        new_param_norm: f64,
        reason: UnlockReason,
    ) -> Result<usize, MidiLearnError> {
        validate_param_norm(new_param_norm)?;
        let mut affected = 0usize;
        for rt in self.bindings.values_mut() {
            if rt.config.param_id == param_id {
                rt.on_host_param_change(new_param_norm, reason);
                affected += 1;
            }
        }
        Ok(affected)
    }

    pub fn notify_automation_frame(
        &mut self,
        updated_params: &BTreeMap<String, f64>,
    ) -> Result<usize, MidiLearnError> {
        let mut affected = 0usize;
        for (param_id, &value) in updated_params {
            affected +=
                self.notify_host_param_change(param_id, value, UnlockReason::AutomationWrite)?;
        }
        Ok(affected)
    }

    pub fn notify_preset_switched(
        &mut self,
        preset_params: &BTreeMap<String, f64>,
    ) -> Result<usize, MidiLearnError> {
        let mut affected = 0usize;
        for (param_id, &value) in preset_params {
            affected +=
                self.notify_host_param_change(param_id, value, UnlockReason::PresetSwitch)?;
        }
        Ok(affected)
    }

    pub fn notify_bank_switch(&mut self) {
        for rt in self.bindings.values_mut() {
            if !rt.config.source.is_relative()
                && rt.config.strategy != TakeoverStrategy::InstantJump
            {
                rt.jitter_filter.reset();
                if let Some(last_hw) = rt.last_hw_norm {
                    rt.lock_state = TakeoverLockState::Unlocked {
                        reason: UnlockReason::BankOrPageSwitch,
                        last_hw_norm: last_hw,
                        target_param_norm: rt.current_param_norm,
                    };
                    rt.unlock_count = rt.unlock_count.saturating_add(1);
                } else {
                    rt.lock_state = TakeoverLockState::Uninitialized;
                }
            }
        }
    }

    pub fn binding_diagnostics(&self) -> Vec<BindingDiagnostic> {
        self.bindings
            .values()
            .map(|rt| {
                let lock_state_zh = match rt.lock_state {
                    TakeoverLockState::Uninitialized => String::from("待采样初始化"),
                    TakeoverLockState::Locked => String::from("已锁定跟随"),
                    TakeoverLockState::Unlocked { reason, .. } => {
                        format!("未锁定（原因：{}）", reason.label_zh())
                    }
                };
                BindingDiagnostic {
                    binding_id: rt.config.binding_id.clone(),
                    param_id: rt.config.param_id.clone(),
                    source_desc_zh: rt.config.source.describe_zh(),
                    strategy_zh: String::from(rt.config.strategy.label_zh()),
                    lock_state_zh,
                    direction_hint_zh: String::from(rt.direction_hint().label_zh()),
                    current_param_norm: rt.current_param_norm,
                    last_hw_norm: rt.last_hw_norm,
                    suppressed_jitter_count: rt.jitter_filter.suppressed_count(),
                    unlock_count: rt.unlock_count,
                    catch_count: rt.catch_count,
                }
            })
            .collect()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }
}

fn validate_channel(channel: u8) -> Result<(), MidiLearnError> {
    if channel > 15 {
        Err(MidiLearnError::InvalidChannel(channel))
    } else {
        Ok(())
    }
}

fn validate_cc(cc: u8) -> Result<(), MidiLearnError> {
    if cc > 127 {
        Err(MidiLearnError::InvalidCcNumber(cc))
    } else {
        Ok(())
    }
}

fn validate_7bit(value: u8) -> Result<(), MidiLearnError> {
    if value > 127 {
        Err(MidiLearnError::Invalid7BitValue(value))
    } else {
        Ok(())
    }
}

fn validate_param_norm(value: f64) -> Result<(), MidiLearnError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        Err(MidiLearnError::InvalidParamValue)
    } else {
        Ok(())
    }
}

fn clamp01(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests;
