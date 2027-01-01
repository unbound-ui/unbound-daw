use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MAX_MIDI_CHANNEL: u8 = 16;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_7BIT_VALUE: u8 = 127;
const MAX_14BIT_VALUE: u16 = 16383;
const MAX_HIGH_RES_MSB_CC: u8 = 31;
const HIGH_RES_LSB_OFFSET: u8 = 32;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const HOST_DETACH_EPSILON: f64 = 1e-4;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiMappingError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidHighResCcPair {
        msb: u8,
        lsb: u8,
    },
    InvalidNrpnParameter(u16),
    InvalidRawValue {
        value: u16,
        max: u16,
    },
    InvalidNormalizedValue(f64),
    InvalidOutputRange {
        min: f64,
        max: f64,
    },
    InvalidLogSlope(f64),
    InvalidQuantizeSteps(u16),
    InvalidDeadband {
        deadband: f64,
        hysteresis: f64,
    },
    InvalidSoftUnlockDelta(f64),
    InvalidTakeoverTolerance(f64),
    InvalidRelativeStep {
        base_step: f64,
        acceleration: f64,
        max_step: f64,
    },
    InvalidLearnConfig(String),
    BindingNotFound(u64),
    DuplicateBindingId(u64),
    BindingConflict {
        existing_ids: Vec<u64>,
    },
    LearnNotArmed,
    LearnNoCaptureReady,
    EmptyTargetLabel,
}

impl Display for MidiMappingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "通道编号无效：{}，有效范围为 1 至 16", ch)
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "控制器编号无效：{}，有效范围为 0 至 127", cc)
            }
            Self::InvalidHighResCcPair { msb, lsb } => {
                write!(
                    f,
                    "高精度控制器高低字节配对无效：高字节 {} 与低字节 {} 不满足高字节 0 至 31 且低字节等于高字节加 32",
                    msb, lsb
                )
            }
            Self::InvalidNrpnParameter(param) => {
                write!(f, "非注册参数编号无效：{}，有效范围为 0 至 16383", param)
            }
            Self::InvalidRawValue { value, max } => {
                write!(f, "硬件原始数值超出范围：{}，允许上限为 {}", value, max)
            }
            Self::InvalidNormalizedValue(v) => {
                write!(f, "归一化数值无效：{}，必须为 0.0 至 1.0 之间的有限实数", v)
            }
            Self::InvalidOutputRange { min, max } => {
                write!(
                    f,
                    "映射输出区间无效：下限 {} 至上限 {}，必须位于 0.0 至 1.0 之间且下限不大于上限",
                    min, max
                )
            }
            Self::InvalidLogSlope(slope) => {
                write!(f, "对数曲线斜率无效：{}，必须为大于 0 的有限实数", slope)
            }
            Self::InvalidQuantizeSteps(steps) => {
                write!(f, "离散量化步数无效：{}，至少需要 2 档", steps)
            }
            Self::InvalidDeadband {
                deadband,
                hysteresis,
            } => {
                write!(
                    f,
                    "死区与滞回参数无效：死区 {}、滞回 {}，需满足非负、小于 0.5 且滞回不大于死区",
                    deadband, hysteresis
                )
            }
            Self::InvalidSoftUnlockDelta(delta) => {
                write!(
                    f,
                    "软接管解锁累计位移阈值无效：{}，必须位于 0.0 至 1.0 之间",
                    delta
                )
            }
            Self::InvalidTakeoverTolerance(tol) => {
                write!(
                    f,
                    "拾取或收敛容差无效：{}，必须为大于等于 0.0 且小于 0.5 的有限实数",
                    tol
                )
            }
            Self::InvalidRelativeStep {
                base_step,
                acceleration,
                max_step,
            } => {
                write!(
                    f,
                    "相对编码器步进参数无效：基础步长 {}、加速系数 {}、最大步长 {}",
                    base_step, acceleration, max_step
                )
            }
            Self::InvalidLearnConfig(detail) => {
                write!(f, "学习状态机配置无效：{}", detail)
            }
            Self::BindingNotFound(id) => {
                write!(f, "未找到编号为 {} 的控制器绑定", id)
            }
            Self::DuplicateBindingId(id) => {
                write!(f, "控制器绑定编号 {} 已存在，无法重复注册", id)
            }
            Self::BindingConflict { existing_ids } => {
                write!(
                    f,
                    "硬件控制器地址存在冲突，已占用的绑定编号：{:?}",
                    existing_ids
                )
            }
            Self::LearnNotArmed => write!(f, "当前未处于控制器学习武装状态"),
            Self::LearnNoCaptureReady => write!(f, "当前尚无已确认的学习捕获结果可供绑定"),
            Self::EmptyTargetLabel => write!(f, "自动化目标参数名称不能为空"),
        }
    }
}

impl Error for MidiMappingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelFilter {
    Omni,
    Single(u8),
}

impl ChannelFilter {
    pub fn single(channel: u8) -> Result<Self, MidiMappingError> {
        validate_channel(channel)?;
        Ok(Self::Single(channel))
    }

    pub fn matches(&self, channel: u8) -> bool {
        match self {
            Self::Omni => (MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&channel),
            Self::Single(target) => *target == channel,
        }
    }

    pub fn validate(&self) -> Result<(), MidiMappingError> {
        match self {
            Self::Omni => Ok(()),
            Self::Single(ch) => validate_channel(*ch),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelativeEncoding {
    TwosComplement,
    SignBit,
    BinaryOffset,
}

impl RelativeEncoding {
    pub fn decode_delta(&self, raw_value: u8) -> Result<i8, MidiMappingError> {
        if raw_value > MAX_7BIT_VALUE {
            return Err(MidiMappingError::InvalidRawValue {
                value: u16::from(raw_value),
                max: u16::from(MAX_7BIT_VALUE),
            });
        }
        let delta = match self {
            Self::TwosComplement => {
                if raw_value == 0 || raw_value == 64 {
                    0
                } else if raw_value < 64 {
                    raw_value as i8
                } else {
                    (i16::from(raw_value) - 128) as i8
                }
            }
            Self::SignBit => {
                if raw_value == 0 || raw_value == 64 {
                    0
                } else if raw_value < 64 {
                    raw_value as i8
                } else {
                    -((raw_value - 64) as i8)
                }
            }
            Self::BinaryOffset => (i16::from(raw_value) - 64) as i8,
        };
        Ok(delta)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControllerKind {
    Cc7Bit { cc: u8 },
    Cc14Bit { msb_cc: u8, lsb_cc: u8 },
    Nrpn14Bit { parameter: u16 },
    RelativeCc { cc: u8, encoding: RelativeEncoding },
}

impl ControllerKind {
    pub fn cc_7bit(cc: u8) -> Result<Self, MidiMappingError> {
        validate_cc(cc)?;
        Ok(Self::Cc7Bit { cc })
    }

    pub fn cc_14bit(msb_cc: u8) -> Result<Self, MidiMappingError> {
        if msb_cc > MAX_HIGH_RES_MSB_CC {
            return Err(MidiMappingError::InvalidHighResCcPair {
                msb: msb_cc,
                lsb: msb_cc.saturating_add(HIGH_RES_LSB_OFFSET),
            });
        }
        Ok(Self::Cc14Bit {
            msb_cc,
            lsb_cc: msb_cc + HIGH_RES_LSB_OFFSET,
        })
    }

    pub fn nrpn_14bit(parameter: u16) -> Result<Self, MidiMappingError> {
        if parameter > MAX_14BIT_VALUE {
            return Err(MidiMappingError::InvalidNrpnParameter(parameter));
        }
        Ok(Self::Nrpn14Bit { parameter })
    }

    pub fn relative_cc(cc: u8, encoding: RelativeEncoding) -> Result<Self, MidiMappingError> {
        validate_cc(cc)?;
        Ok(Self::RelativeCc { cc, encoding })
    }

    pub fn validate(&self) -> Result<(), MidiMappingError> {
        match *self {
            Self::Cc7Bit { cc } => validate_cc(cc),
            Self::Cc14Bit { msb_cc, lsb_cc } => {
                if msb_cc > MAX_HIGH_RES_MSB_CC || lsb_cc != msb_cc + HIGH_RES_LSB_OFFSET {
                    return Err(MidiMappingError::InvalidHighResCcPair {
                        msb: msb_cc,
                        lsb: lsb_cc,
                    });
                }
                Ok(())
            }
            Self::Nrpn14Bit { parameter } => {
                if parameter > MAX_14BIT_VALUE {
                    return Err(MidiMappingError::InvalidNrpnParameter(parameter));
                }
                Ok(())
            }
            Self::RelativeCc { cc, .. } => validate_cc(cc),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ControllerAddress {
    pub port_id: u16,
    pub channel: ChannelFilter,
    pub kind: ControllerKind,
}

impl ControllerAddress {
    pub fn new(
        port_id: u16,
        channel: ChannelFilter,
        kind: ControllerKind,
    ) -> Result<Self, MidiMappingError> {
        channel.validate()?;
        kind.validate()?;
        Ok(Self {
            port_id,
            channel,
            kind,
        })
    }

    pub fn validate(&self) -> Result<(), MidiMappingError> {
        self.channel.validate()?;
        self.kind.validate()
    }

    pub fn conflicts_with(&self, other: &Self) -> bool {
        if self.port_id != other.port_id {
            return false;
        }
        let channels_overlap = match (self.channel, other.channel) {
            (ChannelFilter::Omni, _) | (_, ChannelFilter::Omni) => true,
            (ChannelFilter::Single(a), ChannelFilter::Single(b)) => a == b,
        };
        if !channels_overlap {
            return false;
        }
        kinds_overlap(self.kind, other.kind)
    }
}

fn kinds_overlap(a: ControllerKind, b: ControllerKind) -> bool {
    match (a, b) {
        (
            ControllerKind::Nrpn14Bit { parameter: p1 },
            ControllerKind::Nrpn14Bit { parameter: p2 },
        ) => p1 == p2,
        (ControllerKind::Nrpn14Bit { .. }, _) | (_, ControllerKind::Nrpn14Bit { .. }) => false,
        _ => {
            let a_ccs = controller_cc_set(a);
            let b_ccs = controller_cc_set(b);
            a_ccs.iter().any(|cc| b_ccs.contains(cc))
        }
    }
}

fn controller_cc_set(kind: ControllerKind) -> BTreeSet<u8> {
    let mut set = BTreeSet::new();
    match kind {
        ControllerKind::Cc7Bit { cc } | ControllerKind::RelativeCc { cc, .. } => {
            set.insert(cc);
        }
        ControllerKind::Cc14Bit { msb_cc, lsb_cc } => {
            set.insert(msb_cc);
            set.insert(lsb_cc);
        }
        ControllerKind::Nrpn14Bit { .. } => {}
    }
    set
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareMidiEvent {
    Cc {
        port_id: u16,
        channel: u8,
        cc: u8,
        value: u8,
        timestamp_ms: u64,
    },
    NrpnFrame {
        port_id: u16,
        channel: u8,
        parameter: u16,
        value_14bit: u16,
        timestamp_ms: u64,
    },
}

impl HardwareMidiEvent {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        match *self {
            Self::Cc {
                channel, cc, value, ..
            } => {
                validate_channel(channel)?;
                validate_cc(cc)?;
                if value > MAX_7BIT_VALUE {
                    return Err(MidiMappingError::InvalidRawValue {
                        value: u16::from(value),
                        max: u16::from(MAX_7BIT_VALUE),
                    });
                }
                Ok(())
            }
            Self::NrpnFrame {
                channel,
                parameter,
                value_14bit,
                ..
            } => {
                validate_channel(channel)?;
                if parameter > MAX_14BIT_VALUE {
                    return Err(MidiMappingError::InvalidNrpnParameter(parameter));
                }
                if value_14bit > MAX_14BIT_VALUE {
                    return Err(MidiMappingError::InvalidRawValue {
                        value: value_14bit,
                        max: MAX_14BIT_VALUE,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Cc14BitAssembler {
    msb_cache: BTreeMap<(u16, u8, u8), u8>,
}

impl Cc14BitAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_cc(
        &mut self,
        port_id: u16,
        channel: u8,
        cc: u8,
        value: u8,
    ) -> Result<Option<(u8, u16)>, MidiMappingError> {
        validate_channel(channel)?;
        validate_cc(cc)?;
        if value > MAX_7BIT_VALUE {
            return Err(MidiMappingError::InvalidRawValue {
                value: u16::from(value),
                max: u16::from(MAX_7BIT_VALUE),
            });
        }
        if cc <= MAX_HIGH_RES_MSB_CC {
            self.msb_cache.insert((port_id, channel, cc), value);
            return Ok(None);
        }
        if (HIGH_RES_LSB_OFFSET..=MAX_HIGH_RES_MSB_CC + HIGH_RES_LSB_OFFSET).contains(&cc) {
            let msb_cc = cc - HIGH_RES_LSB_OFFSET;
            if let Some(&msb_val) = self.msb_cache.get(&(port_id, channel, msb_cc)) {
                let combined = (u16::from(msb_val) << 7) | u16::from(value);
                return Ok(Some((msb_cc, combined)));
            }
        }
        Ok(None)
    }

    pub fn clear(&mut self) {
        self.msb_cache.clear();
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct NrpnChannelState {
    param_msb: Option<u8>,
    param_lsb: Option<u8>,
    data_msb: Option<u8>,
}

#[derive(Debug, Default, Clone)]
pub struct NrpnAssembler {
    states: BTreeMap<(u16, u8), NrpnChannelState>,
}

impl NrpnAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_cc(
        &mut self,
        port_id: u16,
        channel: u8,
        cc: u8,
        value: u8,
        timestamp_ms: u64,
    ) -> Result<Option<HardwareMidiEvent>, MidiMappingError> {
        validate_channel(channel)?;
        validate_cc(cc)?;
        if value > MAX_7BIT_VALUE {
            return Err(MidiMappingError::InvalidRawValue {
                value: u16::from(value),
                max: u16::from(MAX_7BIT_VALUE),
            });
        }
        let entry = self.states.entry((port_id, channel)).or_default();
        match cc {
            CC_NRPN_MSB => {
                entry.param_msb = Some(value);
                entry.data_msb = None;
                Ok(None)
            }
            CC_NRPN_LSB => {
                entry.param_lsb = Some(value);
                entry.data_msb = None;
                Ok(None)
            }
            CC_DATA_ENTRY_MSB => {
                entry.data_msb = Some(value);
                Ok(None)
            }
            CC_DATA_ENTRY_LSB => {
                if let (Some(p_msb), Some(p_lsb), Some(d_msb)) =
                    (entry.param_msb, entry.param_lsb, entry.data_msb)
                {
                    let parameter = (u16::from(p_msb) << 7) | u16::from(p_lsb);
                    let value_14bit = (u16::from(d_msb) << 7) | u16::from(value);
                    return Ok(Some(HardwareMidiEvent::NrpnFrame {
                        port_id,
                        channel,
                        parameter,
                        value_14bit,
                        timestamp_ms,
                    }));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Linear,
    Logarithmic { slope: f64 },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Logarithmic { slope } => {
                if !slope.is_finite() || slope <= 0.0 {
                    return Err(MidiMappingError::InvalidLogSlope(slope));
                }
                Ok(())
            }
        }
    }

    pub fn apply(&self, x: f64) -> Result<f64, MidiMappingError> {
        validate_normalized(x)?;
        self.validate()?;
        let y = match *self {
            Self::Linear => x,
            Self::Logarithmic { slope } => ((1.0 + slope * x).ln()) / ((1.0 + slope).ln()),
        };
        Ok(y.clamp(0.0, 1.0))
    }

    pub fn invert_apply(&self, y: f64) -> Result<f64, MidiMappingError> {
        validate_normalized(y)?;
        self.validate()?;
        let x = match *self {
            Self::Linear => y,
            Self::Logarithmic { slope } => ((1.0 + slope).powf(y) - 1.0) / slope,
        };
        Ok(x.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterMapSpec {
    pub curve: CurveShape,
    pub invert: bool,
    pub output_min: f64,
    pub output_max: f64,
    pub quantize_steps: Option<u16>,
}

impl Default for ParameterMapSpec {
    fn default() -> Self {
        Self {
            curve: CurveShape::Linear,
            invert: false,
            output_min: 0.0,
            output_max: 1.0,
            quantize_steps: None,
        }
    }
}

impl ParameterMapSpec {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        self.curve.validate()?;
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || self.output_min < 0.0
            || self.output_max > 1.0
            || self.output_min > self.output_max
        {
            return Err(MidiMappingError::InvalidOutputRange {
                min: self.output_min,
                max: self.output_max,
            });
        }
        if let Some(steps) = self.quantize_steps
            && steps < 2
        {
            return Err(MidiMappingError::InvalidQuantizeSteps(steps));
        }
        Ok(())
    }

    pub fn map_normalized(&self, raw_norm: f64) -> Result<f64, MidiMappingError> {
        validate_normalized(raw_norm)?;
        self.validate()?;
        let oriented = if self.invert {
            1.0 - raw_norm
        } else {
            raw_norm
        };
        let shaped = self.curve.apply(oriented)?;
        let quantized = match self.quantize_steps {
            Some(steps) => {
                let denom = f64::from(steps - 1);
                (shaped * denom).round() / denom
            }
            None => shaped,
        };
        let scaled = self.output_min + quantized * (self.output_max - self.output_min);
        Ok(scaled.clamp(self.output_min, self.output_max))
    }

    pub fn inverse_normalized(&self, mapped_value: f64) -> Result<f64, MidiMappingError> {
        validate_normalized(mapped_value)?;
        self.validate()?;
        let span = self.output_max - self.output_min;
        let in_span = if span <= f64::EPSILON {
            0.0
        } else {
            ((mapped_value - self.output_min) / span).clamp(0.0, 1.0)
        };
        let unshaped = self.curve.invert_apply(in_span)?;
        let raw = if self.invert {
            1.0 - unshaped
        } else {
            unshaped
        };
        Ok(raw.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadbandHysteresisConfig {
    pub deadband: f64,
    pub hysteresis: f64,
    pub soft_unlock_delta: f64,
}

impl Default for DeadbandHysteresisConfig {
    fn default() -> Self {
        Self {
            deadband: 0.0,
            hysteresis: 0.0,
            soft_unlock_delta: 0.0,
        }
    }
}

impl DeadbandHysteresisConfig {
    pub fn new(
        deadband: f64,
        hysteresis: f64,
        soft_unlock_delta: f64,
    ) -> Result<Self, MidiMappingError> {
        let cfg = Self {
            deadband,
            hysteresis,
            soft_unlock_delta,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MidiMappingError> {
        if !self.deadband.is_finite()
            || !self.hysteresis.is_finite()
            || self.deadband < 0.0
            || self.hysteresis < 0.0
            || self.deadband >= 0.5
            || self.hysteresis > self.deadband
        {
            return Err(MidiMappingError::InvalidDeadband {
                deadband: self.deadband,
                hysteresis: self.hysteresis,
            });
        }
        if !self.soft_unlock_delta.is_finite()
            || self.soft_unlock_delta < 0.0
            || self.soft_unlock_delta > 1.0
        {
            return Err(MidiMappingError::InvalidSoftUnlockDelta(
                self.soft_unlock_delta,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeadbandDecision {
    Suppressed,
    Passed { value: f64, soft_unlocked: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadbandFilter {
    config: DeadbandHysteresisConfig,
    locked: bool,
    anchor: Option<f64>,
    last_input: Option<f64>,
    accumulated_travel: f64,
    suppressed_count: u64,
    soft_unlock_count: u64,
}

impl DeadbandFilter {
    pub fn new(config: DeadbandHysteresisConfig) -> Result<Self, MidiMappingError> {
        config.validate()?;
        Ok(Self {
            config,
            locked: config.deadband > 0.0,
            anchor: None,
            last_input: None,
            accumulated_travel: 0.0,
            suppressed_count: 0,
            soft_unlock_count: 0,
        })
    }

    pub fn reset(&mut self, anchor_value: f64) -> Result<(), MidiMappingError> {
        validate_normalized(anchor_value)?;
        self.anchor = Some(anchor_value);
        self.last_input = Some(anchor_value);
        self.accumulated_travel = 0.0;
        self.locked = self.config.deadband > 0.0;
        Ok(())
    }

    pub fn evaluate(&mut self, value: f64) -> Result<DeadbandDecision, MidiMappingError> {
        validate_normalized(value)?;
        if self.config.deadband <= 0.0 {
            self.anchor = Some(value);
            self.last_input = Some(value);
            self.locked = false;
            return Ok(DeadbandDecision::Passed {
                value,
                soft_unlocked: false,
            });
        }
        let anchor = match self.anchor {
            Some(v) => v,
            None => {
                self.anchor = Some(value);
                self.last_input = Some(value);
                self.locked = true;
                return Ok(DeadbandDecision::Passed {
                    value,
                    soft_unlocked: false,
                });
            }
        };
        let step_travel = match self.last_input {
            Some(prev) => (value - prev).abs(),
            None => 0.0,
        };
        self.last_input = Some(value);
        let dist_from_anchor = (value - anchor).abs();

        if self.locked {
            self.accumulated_travel += step_travel;
            let hit_direct = dist_from_anchor >= self.config.deadband;
            let hit_soft_unlock = self.config.soft_unlock_delta > 0.0
                && self.accumulated_travel >= self.config.soft_unlock_delta;
            if hit_direct || hit_soft_unlock {
                self.locked = false;
                self.anchor = Some(value);
                self.accumulated_travel = 0.0;
                let soft_unlocked = hit_soft_unlock && !hit_direct;
                if soft_unlocked {
                    self.soft_unlock_count += 1;
                }
                Ok(DeadbandDecision::Passed {
                    value,
                    soft_unlocked,
                })
            } else {
                self.suppressed_count += 1;
                Ok(DeadbandDecision::Suppressed)
            }
        } else {
            let release_threshold = (self.config.deadband - self.config.hysteresis).max(0.0);
            if dist_from_anchor <= release_threshold {
                self.locked = true;
                self.accumulated_travel = 0.0;
                self.suppressed_count += 1;
                Ok(DeadbandDecision::Suppressed)
            } else {
                self.anchor = Some(value);
                Ok(DeadbandDecision::Passed {
                    value,
                    soft_unlocked: false,
                })
            }
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }

    pub fn soft_unlock_count(&self) -> u64 {
        self.soft_unlock_count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApproachSide {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverMode {
    Immediate,
    Pickup {
        tolerance: f64,
    },
    ValueScaling {
        convergence_epsilon: f64,
    },
    Relative {
        base_step: f64,
        acceleration: f64,
        max_step: f64,
    },
}

impl TakeoverMode {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        match *self {
            Self::Immediate => Ok(()),
            Self::Pickup { tolerance } => {
                if !tolerance.is_finite() || tolerance < 0.0 || tolerance >= 0.5 {
                    return Err(MidiMappingError::InvalidTakeoverTolerance(tolerance));
                }
                Ok(())
            }
            Self::ValueScaling {
                convergence_epsilon,
            } => {
                if !convergence_epsilon.is_finite()
                    || convergence_epsilon < 0.0
                    || convergence_epsilon >= 0.5
                {
                    return Err(MidiMappingError::InvalidTakeoverTolerance(
                        convergence_epsilon,
                    ));
                }
                Ok(())
            }
            Self::Relative {
                base_step,
                acceleration,
                max_step,
            } => {
                if !base_step.is_finite()
                    || !acceleration.is_finite()
                    || !max_step.is_finite()
                    || base_step <= 0.0
                    || base_step > 1.0
                    || acceleration < 0.0
                    || max_step < base_step
                    || max_step > 1.0
                {
                    return Err(MidiMappingError::InvalidRelativeStep {
                        base_step,
                        acceleration,
                        max_step,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverPhase {
    Disengaged,
    Approaching { distance: f64, side: ApproachSide },
    Scaling { ratio: f64, distance: f64 },
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverStepOutcome {
    Ignored {
        phase: TakeoverPhase,
    },
    Updated {
        value: f64,
        phase: TakeoverPhase,
        just_locked: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverStateMachine {
    mode: TakeoverMode,
    phase: TakeoverPhase,
    last_hw_mapped: Option<f64>,
    last_side: Option<ApproachSide>,
}

impl TakeoverStateMachine {
    pub fn new(mode: TakeoverMode) -> Result<Self, MidiMappingError> {
        mode.validate()?;
        let phase = match mode {
            TakeoverMode::Immediate | TakeoverMode::Relative { .. } => TakeoverPhase::Locked,
            TakeoverMode::Pickup { .. } | TakeoverMode::ValueScaling { .. } => {
                TakeoverPhase::Disengaged
            }
        };
        Ok(Self {
            mode,
            phase,
            last_hw_mapped: None,
            last_side: None,
        })
    }

    pub fn mode(&self) -> TakeoverMode {
        self.mode
    }

    pub fn phase(&self) -> TakeoverPhase {
        self.phase
    }

    pub fn last_hardware_value(&self) -> Option<f64> {
        self.last_hw_mapped
    }

    pub fn notify_host_changed(&mut self, new_host_value: f64) -> Result<(), MidiMappingError> {
        validate_normalized(new_host_value)?;
        match self.mode {
            TakeoverMode::Immediate | TakeoverMode::Relative { .. } => Ok(()),
            TakeoverMode::Pickup { tolerance } => {
                if let Some(hw) = self.last_hw_mapped {
                    let dist = (hw - new_host_value).abs();
                    if dist > tolerance.max(HOST_DETACH_EPSILON) {
                        let side = if hw < new_host_value {
                            ApproachSide::Below
                        } else {
                            ApproachSide::Above
                        };
                        self.phase = TakeoverPhase::Approaching {
                            distance: dist,
                            side,
                        };
                        self.last_side = Some(side);
                    }
                } else {
                    self.phase = TakeoverPhase::Disengaged;
                    self.last_side = None;
                }
                Ok(())
            }
            TakeoverMode::ValueScaling {
                convergence_epsilon,
            } => {
                if let Some(hw) = self.last_hw_mapped {
                    let dist = (hw - new_host_value).abs();
                    if dist > convergence_epsilon.max(HOST_DETACH_EPSILON) {
                        self.phase = TakeoverPhase::Scaling {
                            ratio: 1.0,
                            distance: dist,
                        };
                    }
                } else {
                    self.phase = TakeoverPhase::Disengaged;
                }
                Ok(())
            }
        }
    }

    pub fn apply_absolute(
        &mut self,
        mapped_hw_value: f64,
        current_host_value: f64,
    ) -> Result<TakeoverStepOutcome, MidiMappingError> {
        validate_normalized(mapped_hw_value)?;
        validate_normalized(current_host_value)?;
        match self.mode {
            TakeoverMode::Immediate => {
                self.last_hw_mapped = Some(mapped_hw_value);
                self.phase = TakeoverPhase::Locked;
                Ok(TakeoverStepOutcome::Updated {
                    value: mapped_hw_value,
                    phase: self.phase,
                    just_locked: false,
                })
            }
            TakeoverMode::Pickup { tolerance } => {
                if matches!(self.phase, TakeoverPhase::Locked) {
                    self.last_hw_mapped = Some(mapped_hw_value);
                    return Ok(TakeoverStepOutcome::Updated {
                        value: mapped_hw_value,
                        phase: TakeoverPhase::Locked,
                        just_locked: false,
                    });
                }
                let dist = (mapped_hw_value - current_host_value).abs();
                let current_side = if mapped_hw_value < current_host_value {
                    ApproachSide::Below
                } else {
                    ApproachSide::Above
                };
                let crossed = match self.last_side {
                    Some(prev_side) => prev_side != current_side,
                    None => false,
                };
                self.last_hw_mapped = Some(mapped_hw_value);
                if dist <= tolerance || crossed {
                    self.phase = TakeoverPhase::Locked;
                    self.last_side = None;
                    Ok(TakeoverStepOutcome::Updated {
                        value: mapped_hw_value,
                        phase: TakeoverPhase::Locked,
                        just_locked: true,
                    })
                } else {
                    self.last_side = Some(current_side);
                    self.phase = TakeoverPhase::Approaching {
                        distance: dist,
                        side: current_side,
                    };
                    Ok(TakeoverStepOutcome::Ignored { phase: self.phase })
                }
            }
            TakeoverMode::ValueScaling {
                convergence_epsilon,
            } => {
                if matches!(self.phase, TakeoverPhase::Locked) {
                    self.last_hw_mapped = Some(mapped_hw_value);
                    return Ok(TakeoverStepOutcome::Updated {
                        value: mapped_hw_value,
                        phase: TakeoverPhase::Locked,
                        just_locked: false,
                    });
                }
                let dist = (mapped_hw_value - current_host_value).abs();
                if dist <= convergence_epsilon {
                    self.last_hw_mapped = Some(mapped_hw_value);
                    self.phase = TakeoverPhase::Locked;
                    return Ok(TakeoverStepOutcome::Updated {
                        value: mapped_hw_value,
                        phase: TakeoverPhase::Locked,
                        just_locked: true,
                    });
                }
                let prev_hw = match self.last_hw_mapped {
                    Some(prev) => prev,
                    None => {
                        self.last_hw_mapped = Some(mapped_hw_value);
                        self.phase = TakeoverPhase::Scaling {
                            ratio: 1.0,
                            distance: dist,
                        };
                        return Ok(TakeoverStepOutcome::Ignored { phase: self.phase });
                    }
                };
                let hw_delta = mapped_hw_value - prev_hw;
                self.last_hw_mapped = Some(mapped_hw_value);
                if hw_delta.abs() <= f64::EPSILON {
                    self.phase = TakeoverPhase::Scaling {
                        ratio: 1.0,
                        distance: dist,
                    };
                    return Ok(TakeoverStepOutcome::Ignored { phase: self.phase });
                }
                let (hw_remaining, host_remaining) = if hw_delta > 0.0 {
                    (
                        (1.0 - prev_hw).max(1e-6),
                        (1.0 - current_host_value).max(0.0),
                    )
                } else {
                    (prev_hw.max(1e-6), current_host_value.max(0.0))
                };
                let ratio = (host_remaining / hw_remaining).clamp(0.0, 4.0);
                let next_host = (current_host_value + hw_delta * ratio).clamp(0.0, 1.0);
                let new_dist = (mapped_hw_value - next_host).abs();
                let hit_endpoint = (mapped_hw_value <= f64::EPSILON
                    && next_host <= convergence_epsilon)
                    || ((1.0 - mapped_hw_value) <= f64::EPSILON
                        && (1.0 - next_host) <= convergence_epsilon);
                if new_dist <= convergence_epsilon || hit_endpoint {
                    self.phase = TakeoverPhase::Locked;
                    Ok(TakeoverStepOutcome::Updated {
                        value: mapped_hw_value,
                        phase: TakeoverPhase::Locked,
                        just_locked: true,
                    })
                } else {
                    self.phase = TakeoverPhase::Scaling {
                        ratio,
                        distance: new_dist,
                    };
                    Ok(TakeoverStepOutcome::Updated {
                        value: next_host,
                        phase: self.phase,
                        just_locked: false,
                    })
                }
            }
            TakeoverMode::Relative { .. } => {
                self.last_hw_mapped = Some(mapped_hw_value);
                self.phase = TakeoverPhase::Locked;
                Ok(TakeoverStepOutcome::Updated {
                    value: mapped_hw_value,
                    phase: TakeoverPhase::Locked,
                    just_locked: false,
                })
            }
        }
    }

    pub fn apply_relative(
        &mut self,
        delta_ticks: i8,
        current_host_value: f64,
        invert: bool,
        output_min: f64,
        output_max: f64,
    ) -> Result<TakeoverStepOutcome, MidiMappingError> {
        validate_normalized(current_host_value)?;
        let (base_step, acceleration, max_step) = match self.mode {
            TakeoverMode::Relative {
                base_step,
                acceleration,
                max_step,
            } => (base_step, acceleration, max_step),
            _ => (1.0 / 127.0, 0.0, 1.0),
        };
        if delta_ticks == 0 {
            return Ok(TakeoverStepOutcome::Ignored { phase: self.phase });
        }
        let abs_ticks = f64::from(delta_ticks.unsigned_abs());
        let signed_dir = if delta_ticks > 0 { 1.0 } else { -1.0 };
        let oriented_dir = if invert { -signed_dir } else { signed_dir };
        let accel_factor = 1.0 + acceleration * (abs_ticks - 1.0);
        let step_magnitude = (base_step * abs_ticks * accel_factor).min(max_step);
        let span = output_max - output_min;
        let next_value = (current_host_value + oriented_dir * step_magnitude * span)
            .clamp(output_min, output_max);
        self.last_hw_mapped = Some(next_value);
        self.phase = TakeoverPhase::Locked;
        Ok(TakeoverStepOutcome::Updated {
            value: next_value,
            phase: TakeoverPhase::Locked,
            just_locked: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    AllowOneToMany,
    ExclusivePreempt,
    RejectOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub param_index: u32,
    pub label: String,
}

impl TargetParamId {
    pub fn new(
        track_id: u32,
        plugin_slot: u16,
        param_index: u32,
        label: impl Into<String>,
    ) -> Result<Self, MidiMappingError> {
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(MidiMappingError::EmptyTargetLabel);
        }
        Ok(Self {
            track_id,
            plugin_slot,
            param_index,
            label: label_str,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControllerBinding {
    pub id: u64,
    pub source: ControllerAddress,
    pub target: TargetParamId,
    pub map_spec: ParameterMapSpec,
    pub takeover_mode: TakeoverMode,
    pub deadband: DeadbandHysteresisConfig,
    pub enabled: bool,
}

impl ControllerBinding {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        self.source.validate()?;
        if self.target.label.trim().is_empty() {
            return Err(MidiMappingError::EmptyTargetLabel);
        }
        self.map_spec.validate()?;
        self.takeover_mode.validate()?;
        self.deadband.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOutcome {
    pub binding_id: u64,
    pub preempted_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationDispatch {
    pub binding_id: u64,
    pub target: TargetParamId,
    pub normalized_value: f64,
    pub takeover_phase: TakeoverPhase,
    pub soft_unlocked: bool,
    pub just_locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiLearnConfig {
    pub timeout_ms: u64,
    pub jitter_min_delta: u8,
    pub min_samples_to_confirm: u8,
    pub high_res_pair_window_ms: u64,
    pub nrpn_confirm_frames: u8,
}

impl Default for MidiLearnConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 15_000,
            jitter_min_delta: 2,
            min_samples_to_confirm: 3,
            high_res_pair_window_ms: 80,
            nrpn_confirm_frames: 1,
        }
    }
}

impl MidiLearnConfig {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        if self.timeout_ms == 0 {
            return Err(MidiMappingError::InvalidLearnConfig(
                "超时时间必须大于 0 毫秒".to_string(),
            ));
        }
        if self.min_samples_to_confirm == 0 {
            return Err(MidiMappingError::InvalidLearnConfig(
                "最小确认样本数必须大于 0".to_string(),
            ));
        }
        if self.nrpn_confirm_frames == 0 {
            return Err(MidiMappingError::InvalidLearnConfig(
                "非注册参数确认帧数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnCaptureResult {
    pub target: TargetParamId,
    pub detected_source: ControllerAddress,
    pub sample_count: u16,
    pub captured_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiLearnState {
    Idle,
    Armed {
        target: TargetParamId,
        armed_at_ms: u64,
        channel_filter: Option<ChannelFilter>,
    },
    Captured(LearnCaptureResult),
    TimedOut {
        target: TargetParamId,
    },
}

#[derive(Debug, Clone)]
struct CcCandidateHistory {
    last_value: u8,
    last_timestamp_ms: u64,
    values: Vec<u8>,
    valid_samples: u16,
}

#[derive(Debug, Clone)]
pub struct MidiLearnStateMachine {
    config: MidiLearnConfig,
    state: MidiLearnState,
    cc_candidates: BTreeMap<(u16, u8, u8), CcCandidateHistory>,
    nrpn_assembler: NrpnAssembler,
    nrpn_counts: BTreeMap<(u16, u8, u16), u8>,
    jitter_filtered_count: u64,
    capture_count: u64,
    timeout_count: u64,
}

impl MidiLearnStateMachine {
    pub fn new(config: MidiLearnConfig) -> Result<Self, MidiMappingError> {
        config.validate()?;
        Ok(Self {
            config,
            state: MidiLearnState::Idle,
            cc_candidates: BTreeMap::new(),
            nrpn_assembler: NrpnAssembler::new(),
            nrpn_counts: BTreeMap::new(),
            jitter_filtered_count: 0,
            capture_count: 0,
            timeout_count: 0,
        })
    }

    pub fn state(&self) -> &MidiLearnState {
        &self.state
    }

    pub fn jitter_filtered_count(&self) -> u64 {
        self.jitter_filtered_count
    }

    pub fn capture_count(&self) -> u64 {
        self.capture_count
    }

    pub fn timeout_count(&self) -> u64 {
        self.timeout_count
    }

    pub fn arm(
        &mut self,
        target: TargetParamId,
        now_ms: u64,
        channel_filter: Option<ChannelFilter>,
    ) -> Result<(), MidiMappingError> {
        if target.label.trim().is_empty() {
            return Err(MidiMappingError::EmptyTargetLabel);
        }
        if let Some(filter) = channel_filter {
            filter.validate()?;
        }
        self.cc_candidates.clear();
        self.nrpn_assembler.clear();
        self.nrpn_counts.clear();
        self.state = MidiLearnState::Armed {
            target,
            armed_at_ms: now_ms,
            channel_filter,
        };
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.cc_candidates.clear();
        self.nrpn_assembler.clear();
        self.nrpn_counts.clear();
        self.state = MidiLearnState::Idle;
    }

    pub fn poll_timeout(&mut self, now_ms: u64) -> bool {
        let should_timeout = match &self.state {
            MidiLearnState::Armed { armed_at_ms, .. } => {
                now_ms.saturating_sub(*armed_at_ms) >= self.config.timeout_ms
            }
            _ => false,
        };
        if should_timeout && let MidiLearnState::Armed { target, .. } = self.state.clone() {
            self.state = MidiLearnState::TimedOut { target };
            self.timeout_count += 1;
            self.cc_candidates.clear();
            self.nrpn_assembler.clear();
            self.nrpn_counts.clear();
            return true;
        }
        false
    }

    pub fn feed_event(
        &mut self,
        event: HardwareMidiEvent,
    ) -> Result<Option<LearnCaptureResult>, MidiMappingError> {
        event.validate()?;
        let (target, armed_at_ms, channel_filter) = match &self.state {
            MidiLearnState::Armed {
                target,
                armed_at_ms,
                channel_filter,
            } => (target.clone(), *armed_at_ms, *channel_filter),
            _ => return Err(MidiMappingError::LearnNotArmed),
        };
        let event_ts = match event {
            HardwareMidiEvent::Cc { timestamp_ms, .. }
            | HardwareMidiEvent::NrpnFrame { timestamp_ms, .. } => timestamp_ms,
        };
        if event_ts.saturating_sub(armed_at_ms) >= self.config.timeout_ms {
            self.state = MidiLearnState::TimedOut { target };
            self.timeout_count += 1;
            return Ok(None);
        }

        match event {
            HardwareMidiEvent::NrpnFrame {
                port_id,
                channel,
                parameter,
                timestamp_ms,
                ..
            } => {
                if let Some(filter) = channel_filter
                    && !filter.matches(channel)
                {
                    return Ok(None);
                }
                let counter = self
                    .nrpn_counts
                    .entry((port_id, channel, parameter))
                    .or_insert(0);
                *counter = counter.saturating_add(1);
                if *counter >= self.config.nrpn_confirm_frames {
                    let resolved_channel = match channel_filter {
                        Some(ChannelFilter::Omni) => ChannelFilter::Omni,
                        _ => ChannelFilter::Single(channel),
                    };
                    let capture = LearnCaptureResult {
                        target,
                        detected_source: ControllerAddress {
                            port_id,
                            channel: resolved_channel,
                            kind: ControllerKind::Nrpn14Bit { parameter },
                        },
                        sample_count: u16::from(*counter),
                        captured_at_ms: timestamp_ms,
                    };
                    self.state = MidiLearnState::Captured(capture.clone());
                    self.capture_count += 1;
                    return Ok(Some(capture));
                }
                Ok(None)
            }
            HardwareMidiEvent::Cc {
                port_id,
                channel,
                cc,
                value,
                timestamp_ms,
            } => {
                if let Some(filter) = channel_filter
                    && !filter.matches(channel)
                {
                    return Ok(None);
                }
                if let Some(nrpn_event) =
                    self.nrpn_assembler
                        .feed_cc(port_id, channel, cc, value, timestamp_ms)?
                {
                    return self.feed_event(nrpn_event);
                }
                if matches!(
                    cc,
                    CC_NRPN_MSB | CC_NRPN_LSB | CC_DATA_ENTRY_MSB | CC_DATA_ENTRY_LSB
                ) {
                    return Ok(None);
                }

                if (HIGH_RES_LSB_OFFSET..=MAX_HIGH_RES_MSB_CC + HIGH_RES_LSB_OFFSET).contains(&cc) {
                    let msb_cc = cc - HIGH_RES_LSB_OFFSET;
                    if let Some(msb_hist) = self.cc_candidates.get(&(port_id, channel, msb_cc))
                        && timestamp_ms.saturating_sub(msb_hist.last_timestamp_ms)
                            <= self.config.high_res_pair_window_ms
                    {
                        let resolved_channel = match channel_filter {
                            Some(ChannelFilter::Omni) => ChannelFilter::Omni,
                            _ => ChannelFilter::Single(channel),
                        };
                        let capture = LearnCaptureResult {
                            target,
                            detected_source: ControllerAddress {
                                port_id,
                                channel: resolved_channel,
                                kind: ControllerKind::Cc14Bit { msb_cc, lsb_cc: cc },
                            },
                            sample_count: msb_hist.valid_samples.saturating_add(1),
                            captured_at_ms: timestamp_ms,
                        };
                        self.state = MidiLearnState::Captured(capture.clone());
                        self.capture_count += 1;
                        return Ok(Some(capture));
                    }
                }

                let key = (port_id, channel, cc);
                let is_relative_pulse = is_plausible_relative_pulse(value);
                let entry = self.cc_candidates.entry(key).or_insert(CcCandidateHistory {
                    last_value: value,
                    last_timestamp_ms: timestamp_ms,
                    values: Vec::new(),
                    valid_samples: 0,
                });

                if entry.values.is_empty() {
                    entry.values.push(value);
                    entry.last_value = value;
                    entry.last_timestamp_ms = timestamp_ms;
                    entry.valid_samples = 1;
                } else {
                    let delta = value.abs_diff(entry.last_value);
                    if delta < self.config.jitter_min_delta && !is_relative_pulse {
                        self.jitter_filtered_count += 1;
                        return Ok(None);
                    }
                    entry.values.push(value);
                    entry.last_value = value;
                    entry.last_timestamp_ms = timestamp_ms;
                    entry.valid_samples = entry.valid_samples.saturating_add(1);
                }

                if entry.valid_samples >= u16::from(self.config.min_samples_to_confirm) {
                    let detected_kind = match infer_relative_encoding(&entry.values) {
                        Some(encoding) => ControllerKind::RelativeCc { cc, encoding },
                        None => ControllerKind::Cc7Bit { cc },
                    };
                    let resolved_channel = match channel_filter {
                        Some(ChannelFilter::Omni) => ChannelFilter::Omni,
                        _ => ChannelFilter::Single(channel),
                    };
                    let capture = LearnCaptureResult {
                        target,
                        detected_source: ControllerAddress {
                            port_id,
                            channel: resolved_channel,
                            kind: detected_kind,
                        },
                        sample_count: entry.valid_samples,
                        captured_at_ms: timestamp_ms,
                    };
                    self.state = MidiLearnState::Captured(capture.clone());
                    self.capture_count += 1;
                    return Ok(Some(capture));
                }
                Ok(None)
            }
        }
    }
}

fn is_plausible_relative_pulse(v: u8) -> bool {
    (1..=7).contains(&v)
        || (57..=63).contains(&v)
        || (65..=71).contains(&v)
        || (121..=127).contains(&v)
}

fn infer_relative_encoding(values: &[u8]) -> Option<RelativeEncoding> {
    if values.len() < 3 {
        return None;
    }
    let all_twos = values
        .iter()
        .all(|&v| (1..=7).contains(&v) || (121..=127).contains(&v));
    let has_twos_neg = values.iter().any(|&v| (121..=127).contains(&v));
    if all_twos && has_twos_neg {
        return Some(RelativeEncoding::TwosComplement);
    }

    let all_sign_bit = values
        .iter()
        .all(|&v| (1..=7).contains(&v) || (65..=71).contains(&v));
    let has_sign_pos = values.iter().any(|&v| (1..=7).contains(&v));
    let has_sign_neg = values.iter().any(|&v| (65..=71).contains(&v));
    if all_sign_bit && has_sign_pos && has_sign_neg {
        return Some(RelativeEncoding::SignBit);
    }

    let all_bin_offset = values
        .iter()
        .all(|&v| (57..=63).contains(&v) || (65..=71).contains(&v));
    let has_bin_neg = values.iter().any(|&v| (57..=63).contains(&v));
    let has_bin_pos = values.iter().any(|&v| (65..=71).contains(&v));
    if all_bin_offset && has_bin_neg && has_bin_pos {
        return Some(RelativeEncoding::BinaryOffset);
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingDiagnosticSnapshot {
    pub binding_id: u64,
    pub source: ControllerAddress,
    pub target: TargetParamId,
    pub enabled: bool,
    pub takeover_phase: TakeoverPhase,
    pub deadband_locked: bool,
    pub deadband_suppressed: u64,
    pub soft_unlocks: u64,
    pub last_hardware_value: Option<f64>,
    pub current_host_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappingDiagnostics {
    pub total_events_processed: u64,
    pub total_dispatches: u64,
    pub pickup_ignored_count: u64,
    pub deadband_suppressed_count: u64,
    pub soft_unlock_count: u64,
    pub conflict_preempt_count: u64,
    pub learn_jitter_filtered: u64,
    pub learn_captures: u64,
    pub learn_timeouts: u64,
    pub binding_snapshots: Vec<BindingDiagnosticSnapshot>,
}

#[derive(Debug, Clone)]
struct BindingRuntime {
    binding: ControllerBinding,
    takeover: TakeoverStateMachine,
    deadband: DeadbandFilter,
}

#[derive(Debug, Clone)]
pub struct AutomationControllerRouter {
    conflict_policy: ConflictPolicy,
    bindings: BTreeMap<u64, BindingRuntime>,
    host_values: BTreeMap<TargetParamId, f64>,
    cc14_assembler: Cc14BitAssembler,
    nrpn_assembler: NrpnAssembler,
    learn: MidiLearnStateMachine,
    next_auto_id: u64,
    total_events_processed: u64,
    total_dispatches: u64,
    pickup_ignored_count: u64,
    conflict_preempt_count: u64,
}

impl AutomationControllerRouter {
    pub fn new(
        conflict_policy: ConflictPolicy,
        learn_config: MidiLearnConfig,
    ) -> Result<Self, MidiMappingError> {
        let learn = MidiLearnStateMachine::new(learn_config)?;
        Ok(Self {
            conflict_policy,
            bindings: BTreeMap::new(),
            host_values: BTreeMap::new(),
            cc14_assembler: Cc14BitAssembler::new(),
            nrpn_assembler: NrpnAssembler::new(),
            learn,
            next_auto_id: 1,
            total_events_processed: 0,
            total_dispatches: 0,
            pickup_ignored_count: 0,
            conflict_preempt_count: 0,
        })
    }

    pub fn conflict_policy(&self) -> ConflictPolicy {
        self.conflict_policy
    }

    pub fn set_conflict_policy(&mut self, policy: ConflictPolicy) {
        self.conflict_policy = policy;
    }

    pub fn learn_state(&self) -> &MidiLearnState {
        self.learn.state()
    }

    pub fn arm_learn(
        &mut self,
        target: TargetParamId,
        now_ms: u64,
        channel_filter: Option<ChannelFilter>,
    ) -> Result<(), MidiMappingError> {
        self.learn.arm(target, now_ms, channel_filter)
    }

    pub fn cancel_learn(&mut self) {
        self.learn.cancel();
    }

    pub fn poll_learn_timeout(&mut self, now_ms: u64) -> bool {
        self.learn.poll_timeout(now_ms)
    }

    pub fn commit_learned_binding(
        &mut self,
        map_spec: ParameterMapSpec,
        takeover_mode: TakeoverMode,
        deadband: DeadbandHysteresisConfig,
    ) -> Result<RegisterOutcome, MidiMappingError> {
        let capture = match self.learn.state().clone() {
            MidiLearnState::Captured(result) => result,
            _ => return Err(MidiMappingError::LearnNoCaptureReady),
        };
        let mut id = self.next_auto_id;
        while self.bindings.contains_key(&id) {
            id = id.saturating_add(1);
        }
        self.next_auto_id = id.saturating_add(1);
        let binding = ControllerBinding {
            id,
            source: capture.detected_source,
            target: capture.target,
            map_spec,
            takeover_mode,
            deadband,
            enabled: true,
        };
        let outcome = self.register_binding(binding)?;
        self.learn.cancel();
        Ok(outcome)
    }

    pub fn register_binding(
        &mut self,
        binding: ControllerBinding,
    ) -> Result<RegisterOutcome, MidiMappingError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.id) {
            return Err(MidiMappingError::DuplicateBindingId(binding.id));
        }
        let conflicting_ids: Vec<u64> = self
            .bindings
            .values()
            .filter(|rt| rt.binding.source.conflicts_with(&binding.source))
            .map(|rt| rt.binding.id)
            .collect();

        let mut preempted_ids = Vec::new();
        if !conflicting_ids.is_empty() {
            match self.conflict_policy {
                ConflictPolicy::AllowOneToMany => {}
                ConflictPolicy::RejectOnConflict => {
                    return Err(MidiMappingError::BindingConflict {
                        existing_ids: conflicting_ids,
                    });
                }
                ConflictPolicy::ExclusivePreempt => {
                    for old_id in conflicting_ids {
                        self.bindings.remove(&old_id);
                        preempted_ids.push(old_id);
                        self.conflict_preempt_count += 1;
                    }
                }
            }
        }

        let initial_host = self
            .host_values
            .get(&binding.target)
            .copied()
            .map_or(0.0, |v| v);
        let takeover = TakeoverStateMachine::new(binding.takeover_mode)?;
        let mut deadband = DeadbandFilter::new(binding.deadband)?;
        deadband.reset(initial_host)?;
        let id = binding.id;
        self.bindings.insert(
            id,
            BindingRuntime {
                binding,
                takeover,
                deadband,
            },
        );
        if id >= self.next_auto_id {
            self.next_auto_id = id.saturating_add(1);
        }
        Ok(RegisterOutcome {
            binding_id: id,
            preempted_ids,
        })
    }

    pub fn remove_binding(
        &mut self,
        binding_id: u64,
    ) -> Result<ControllerBinding, MidiMappingError> {
        match self.bindings.remove(&binding_id) {
            Some(rt) => Ok(rt.binding),
            None => Err(MidiMappingError::BindingNotFound(binding_id)),
        }
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: u64,
        enabled: bool,
    ) -> Result<(), MidiMappingError> {
        match self.bindings.get_mut(&binding_id) {
            Some(rt) => {
                rt.binding.enabled = enabled;
                Ok(())
            }
            None => Err(MidiMappingError::BindingNotFound(binding_id)),
        }
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn bindings_for_target(&self, target: &TargetParamId) -> Vec<&ControllerBinding> {
        self.bindings
            .values()
            .filter(|rt| &rt.binding.target == target)
            .map(|rt| &rt.binding)
            .collect()
    }

    pub fn set_host_param_value(
        &mut self,
        target: &TargetParamId,
        new_value: f64,
    ) -> Result<(), MidiMappingError> {
        validate_normalized(new_value)?;
        self.host_values.insert(target.clone(), new_value);
        for rt in self.bindings.values_mut() {
            if &rt.binding.target == target {
                rt.takeover.notify_host_changed(new_value)?;
                rt.deadband.reset(new_value)?;
            }
        }
        Ok(())
    }

    pub fn host_param_value(&self, target: &TargetParamId) -> f64 {
        self.host_values.get(target).copied().map_or(0.0, |v| v)
    }

    pub fn process_event(
        &mut self,
        event: HardwareMidiEvent,
    ) -> Result<Vec<AutomationDispatch>, MidiMappingError> {
        event.validate()?;
        self.total_events_processed += 1;

        if matches!(self.learn.state(), MidiLearnState::Armed { .. }) {
            let _ = self.learn.feed_event(event)?;
            return Ok(Vec::new());
        }

        let mut dispatches = Vec::new();
        match event {
            HardwareMidiEvent::NrpnFrame {
                port_id,
                channel,
                parameter,
                value_14bit,
                ..
            } => {
                let raw_norm = f64::from(value_14bit) / f64::from(MAX_14BIT_VALUE);
                self.dispatch_matching(
                    port_id,
                    channel,
                    |kind| matches!(kind, ControllerKind::Nrpn14Bit { parameter: p } if p == parameter),
                    InputPayload::Absolute(raw_norm),
                    &mut dispatches,
                )?;
            }
            HardwareMidiEvent::Cc {
                port_id,
                channel,
                cc,
                value,
                timestamp_ms,
            } => {
                if let Some(nrpn_event) =
                    self.nrpn_assembler
                        .feed_cc(port_id, channel, cc, value, timestamp_ms)?
                {
                    if let HardwareMidiEvent::NrpnFrame {
                        port_id: n_port,
                        channel: n_ch,
                        parameter,
                        value_14bit,
                        ..
                    } = nrpn_event
                    {
                        let raw_norm = f64::from(value_14bit) / f64::from(MAX_14BIT_VALUE);
                        self.dispatch_matching(
                            n_port,
                            n_ch,
                            |kind| matches!(kind, ControllerKind::Nrpn14Bit { parameter: p } if p == parameter),
                            InputPayload::Absolute(raw_norm),
                            &mut dispatches,
                        )?;
                    }
                    return Ok(dispatches);
                }

                if let Some((msb_cc, value_14bit)) =
                    self.cc14_assembler.feed_cc(port_id, channel, cc, value)?
                {
                    let raw_norm = f64::from(value_14bit) / f64::from(MAX_14BIT_VALUE);
                    self.dispatch_matching(
                        port_id,
                        channel,
                        |kind| matches!(kind, ControllerKind::Cc14Bit { msb_cc: m, .. } if m == msb_cc),
                        InputPayload::Absolute(raw_norm),
                        &mut dispatches,
                    )?;
                }

                let raw_norm_7 = f64::from(value) / f64::from(MAX_7BIT_VALUE);
                self.dispatch_matching(
                    port_id,
                    channel,
                    |kind| {
                        matches!(
                            kind,
                            ControllerKind::Cc7Bit { cc: c } | ControllerKind::RelativeCc { cc: c, .. } if c == cc
                        )
                    },
                    InputPayload::Cc7OrRelative {
                        raw_norm: raw_norm_7,
                        raw_u8: value,
                    },
                    &mut dispatches,
                )?;
            }
        }
        Ok(dispatches)
    }

    fn dispatch_matching<F>(
        &mut self,
        port_id: u16,
        channel: u8,
        matcher: F,
        payload: InputPayload,
        out: &mut Vec<AutomationDispatch>,
    ) -> Result<(), MidiMappingError>
    where
        F: Fn(ControllerKind) -> bool,
    {
        let matched_ids: Vec<u64> = self
            .bindings
            .values()
            .filter(|rt| {
                rt.binding.enabled
                    && rt.binding.source.port_id == port_id
                    && rt.binding.source.channel.matches(channel)
                    && matcher(rt.binding.source.kind)
            })
            .map(|rt| rt.binding.id)
            .collect();

        for id in matched_ids {
            let target_key = match self.bindings.get(&id) {
                Some(rt) => rt.binding.target.clone(),
                None => continue,
            };
            let current_host = self
                .host_values
                .get(&target_key)
                .copied()
                .map_or(0.0, |v| v);
            let Some(rt) = self.bindings.get_mut(&id) else {
                continue;
            };
            let step_outcome = match (rt.binding.source.kind, payload) {
                (
                    ControllerKind::RelativeCc { encoding, .. },
                    InputPayload::Cc7OrRelative { raw_u8, .. },
                ) => {
                    let delta = encoding.decode_delta(raw_u8)?;
                    rt.takeover.apply_relative(
                        delta,
                        current_host,
                        rt.binding.map_spec.invert,
                        rt.binding.map_spec.output_min,
                        rt.binding.map_spec.output_max,
                    )?
                }
                (_, InputPayload::Absolute(raw_norm))
                | (_, InputPayload::Cc7OrRelative { raw_norm, .. }) => {
                    let mapped = rt.binding.map_spec.map_normalized(raw_norm)?;
                    rt.takeover.apply_absolute(mapped, current_host)?
                }
            };

            match step_outcome {
                TakeoverStepOutcome::Ignored { .. } => {
                    self.pickup_ignored_count += 1;
                }
                TakeoverStepOutcome::Updated {
                    value,
                    phase,
                    just_locked,
                } => {
                    let decision = if just_locked {
                        rt.deadband.reset(value)?;
                        DeadbandDecision::Passed {
                            value,
                            soft_unlocked: false,
                        }
                    } else {
                        rt.deadband.evaluate(value)?
                    };
                    if let DeadbandDecision::Passed {
                        value: emitted,
                        soft_unlocked,
                    } = decision
                    {
                        self.host_values.insert(target_key.clone(), emitted);
                        self.total_dispatches += 1;
                        out.push(AutomationDispatch {
                            binding_id: id,
                            target: target_key,
                            normalized_value: emitted,
                            takeover_phase: phase,
                            soft_unlocked,
                            just_locked,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn diagnostics(&self) -> MappingDiagnostics {
        let mut deadband_suppressed_count = 0u64;
        let mut soft_unlock_count = 0u64;
        let mut snapshots = Vec::with_capacity(self.bindings.len());
        for rt in self.bindings.values() {
            deadband_suppressed_count += rt.deadband.suppressed_count();
            soft_unlock_count += rt.deadband.soft_unlock_count();
            let current_host_value = self
                .host_values
                .get(&rt.binding.target)
                .copied()
                .map_or(0.0, |v| v);
            snapshots.push(BindingDiagnosticSnapshot {
                binding_id: rt.binding.id,
                source: rt.binding.source,
                target: rt.binding.target.clone(),
                enabled: rt.binding.enabled,
                takeover_phase: rt.takeover.phase(),
                deadband_locked: rt.deadband.is_locked(),
                deadband_suppressed: rt.deadband.suppressed_count(),
                soft_unlocks: rt.deadband.soft_unlock_count(),
                last_hardware_value: rt.takeover.last_hardware_value(),
                current_host_value,
            });
        }
        MappingDiagnostics {
            total_events_processed: self.total_events_processed,
            total_dispatches: self.total_dispatches,
            pickup_ignored_count: self.pickup_ignored_count,
            deadband_suppressed_count,
            soft_unlock_count,
            conflict_preempt_count: self.conflict_preempt_count,
            learn_jitter_filtered: self.learn.jitter_filtered_count(),
            learn_captures: self.learn.capture_count(),
            learn_timeouts: self.learn.timeout_count(),
            binding_snapshots: snapshots,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum InputPayload {
    Absolute(f64),
    Cc7OrRelative { raw_norm: f64, raw_u8: u8 },
}

fn validate_channel(channel: u8) -> Result<(), MidiMappingError> {
    if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&channel) {
        return Err(MidiMappingError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_cc(cc: u8) -> Result<(), MidiMappingError> {
    if cc > MAX_7BIT_VALUE {
        return Err(MidiMappingError::InvalidCcNumber(cc));
    }
    Ok(())
}

fn validate_normalized(v: f64) -> Result<(), MidiMappingError> {
    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
        return Err(MidiMappingError::InvalidNormalizedValue(v));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
