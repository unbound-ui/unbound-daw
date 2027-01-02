use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MCU_CC_STATUS_CH1: u8 = 0xB0;
const MCU_NOTE_ON_STATUS_CH1: u8 = 0x90;
const MCU_VPOT_ENCODER_CC_BASE: u8 = 0x10;
const MCU_VPOT_LED_CC_BASE: u8 = 0x30;
const MCU_VPOT_PUSH_NOTE_BASE: u8 = 0x20;
const MCU_STRIP_COUNT: u8 = 8;
const MCU_CENTER_LED_BIT: u8 = 0x40;
const MCU_MODE_MASK: u8 = 0x30;
const MCU_MODE_SHIFT: u8 = 4;
const MCU_VALUE_MASK: u8 = 0x0F;
const MCU_DATA_BYTE_MAX: u8 = 0x7F;
const MCU_RING_LED_COUNT: u8 = 11;
const MCU_RING_CENTER_POS: u8 = 6;
const MCU_SPREAD_MAX_RADIUS: u8 = 6;
const MCU_DELTA_DIR_CCW_BIT: u8 = 0x40;
const MCU_DELTA_MAG_MASK: u8 = 0x3F;
const FNV1A_OFFSET_BASIS: u64 = 0xCBF29CE484222325;
const FNV1A_PRIME: u64 = 0x00000100000001B3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpotSpecError {
    InvalidStripIndex { strip: u8 },
    InvalidLedCc { cc: u8 },
    InvalidEncoderCc { cc: u8 },
    InvalidPushNote { note: u8 },
    InvalidStatusByte { status: u8 },
    DataByteOverflow { value: u8 },
    InvalidRingModeCode { code: u8 },
    InvalidRingPosition { mode: VpotLedRingMode, position: u8 },
    InvalidNormalizedValue { value_bits: u64 },
    InvalidCenterTolerance { tolerance_bits: u64 },
    InvalidStepSize { step_bits: u64 },
    InvalidDeltaMagnitude { ticks: u8 },
    InvalidRange { min_bits: u64, max_bits: u64 },
    InvalidBankOffset { offset: usize, max_offset: usize },
    InvalidChannelIndex { channel: usize, total: usize },
    InvalidTotalChannels { total: usize },
    InvalidAccelerationCurve { reason: String },
    EmptySlotName,
    DuplicateSlotChannel { channel: usize },
    SlotNotFound { channel: usize },
    InvalidMidiPacketLength { length: usize },
    InvalidVelocity { velocity: u8 },
}

impl fmt::Display for VpotSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStripIndex { strip } => {
                write!(f, "物理通道条索引越界：{strip}，有效范围为 0..=7")
            }
            Self::InvalidLedCc { cc } => {
                write!(
                    f,
                    "V-Pot LED 环 CC 编号无效：0x{cc:02X}，有效范围为 0x30..=0x37"
                )
            }
            Self::InvalidEncoderCc { cc } => {
                write!(
                    f,
                    "V-Pot 编码器 CC 编号无效：0x{cc:02X}，有效范围为 0x10..=0x17"
                )
            }
            Self::InvalidPushNote { note } => {
                write!(
                    f,
                    "V-Pot 按下开关音符编号无效：0x{note:02X}，有效范围为 0x20..=0x27"
                )
            }
            Self::InvalidStatusByte { status } => {
                write!(
                    f,
                    "MIDI 状态字节无效：0x{status:02X}，不符合通道 1 协议规范"
                )
            }
            Self::DataByteOverflow { value } => {
                write!(
                    f,
                    "MIDI 数据字节越界：0x{value:02X}，最高位必须为 0（0x00..=0x7F）"
                )
            }
            Self::InvalidRingModeCode { code } => {
                write!(f, "LED 环形模式编码无效：{code}，有效范围为 0..=3")
            }
            Self::InvalidRingPosition { mode, position } => {
                write!(f, "LED 环模式 {:?} 的灯位值越界：{position}", mode)
            }
            Self::InvalidNormalizedValue { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(
                    f,
                    "归一化参数值非法：{value}，必须为有限数值且位于 0.0..=1.0"
                )
            }
            Self::InvalidCenterTolerance { tolerance_bits } => {
                let tol = f64::from_bits(*tolerance_bits);
                write!(f, "中心灯位容差非法：{tol}，必须为有限数值且位于 0.0..=0.5")
            }
            Self::InvalidStepSize { step_bits } => {
                let step = f64::from_bits(*step_bits);
                write!(
                    f,
                    "编码器步进分辨率非法：{step}，必须为大于 0 且不超过 1.0 的有限数值"
                )
            }
            Self::InvalidDeltaMagnitude { ticks } => {
                write!(f, "编码器相对增量格数越界：{ticks}，有效范围为 0..=63")
            }
            Self::InvalidRange { min_bits, max_bits } => {
                let min = f64::from_bits(*min_bits);
                let max = f64::from_bits(*max_bits);
                write!(
                    f,
                    "参数范围无效：最小值 {min} 必须小于最大值 {max} 且均为有限数值"
                )
            }
            Self::InvalidBankOffset { offset, max_offset } => {
                write!(
                    f,
                    "银行分页偏移越界：{offset}，当前最大允许偏移为 {max_offset}"
                )
            }
            Self::InvalidChannelIndex { channel, total } => {
                write!(f, "逻辑通道索引越界：{channel}，当前通道总数为 {total}")
            }
            Self::InvalidTotalChannels { total } => {
                write!(f, "逻辑通道总数无效：{total}，至少需要 1 个通道")
            }
            Self::InvalidAccelerationCurve { reason } => {
                write!(f, "编码器加速曲线配置无效：{reason}")
            }
            Self::EmptySlotName => write!(f, "通道槽位名称不能为空"),
            Self::DuplicateSlotChannel { channel } => {
                write!(f, "逻辑通道 {channel} 重复绑定")
            }
            Self::SlotNotFound { channel } => {
                write!(f, "未找到逻辑通道 {channel} 对应的参数槽位")
            }
            Self::InvalidMidiPacketLength { length } => {
                write!(f, "MIDI 短消息长度无效：{length}，必须为 3 字节")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "按下开关力度值越界：{velocity}，有效范围为 0..=127")
            }
        }
    }
}

impl std::error::Error for VpotSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VpotLedRingMode {
    SingleDot,
    BoostCut,
    Wrap,
    Spread,
}

impl VpotLedRingMode {
    pub fn to_code(self) -> u8 {
        match self {
            Self::SingleDot => 0,
            Self::BoostCut => 1,
            Self::Wrap => 2,
            Self::Spread => 3,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, VpotSpecError> {
        match code {
            0 => Ok(Self::SingleDot),
            1 => Ok(Self::BoostCut),
            2 => Ok(Self::Wrap),
            3 => Ok(Self::Spread),
            _ => Err(VpotSpecError::InvalidRingModeCode { code }),
        }
    }

    pub fn max_ring_position(self) -> u8 {
        match self {
            Self::SingleDot | Self::BoostCut | Self::Wrap => MCU_RING_LED_COUNT,
            Self::Spread => MCU_SPREAD_MAX_RADIUS,
        }
    }

    pub fn is_bipolar(self) -> bool {
        matches!(self, Self::BoostCut)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SingleDot => "单点模式",
            Self::BoostCut => "中心双极模式",
            Self::Wrap => "包裹模式",
            Self::Spread => "扩散模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterLedPolicy {
    AlwaysOff,
    AlwaysOn,
    AtCenterOnly,
    WhenBipolarMode,
    Explicit(bool),
}

impl CenterLedPolicy {
    pub fn resolve(self, mode: VpotLedRingMode, normalized: f64, tolerance: f64) -> bool {
        match self {
            Self::AlwaysOff => false,
            Self::AlwaysOn => true,
            Self::AtCenterOnly => (normalized - 0.5).abs() <= tolerance,
            Self::WhenBipolarMode => mode.is_bipolar(),
            Self::Explicit(enabled) => enabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpotAssignPage {
    Track,
    Send,
    Pan,
    Plugin,
    Eq,
    Instrument,
}

impl VpotAssignPage {
    pub fn default_ring_mode(self) -> VpotLedRingMode {
        match self {
            Self::Track | Self::Pan => VpotLedRingMode::BoostCut,
            Self::Send => VpotLedRingMode::Wrap,
            Self::Plugin => VpotLedRingMode::SingleDot,
            Self::Eq => VpotLedRingMode::Spread,
            Self::Instrument => VpotLedRingMode::Wrap,
        }
    }

    pub fn default_center_policy(self) -> CenterLedPolicy {
        match self {
            Self::Track | Self::Pan => CenterLedPolicy::AtCenterOnly,
            Self::Send | Self::Instrument => CenterLedPolicy::AlwaysOff,
            Self::Plugin => CenterLedPolicy::AlwaysOff,
            Self::Eq => CenterLedPolicy::WhenBipolarMode,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道页",
            Self::Send => "发送页",
            Self::Pan => "声像页",
            Self::Plugin => "插件页",
            Self::Eq => "均衡页",
            Self::Instrument => "乐器页",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VpotLedFrame {
    pub strip_index: u8,
    pub mode: VpotLedRingMode,
    pub position: u8,
    pub center_led: bool,
}

impl VpotLedFrame {
    pub fn new(
        strip_index: u8,
        mode: VpotLedRingMode,
        position: u8,
        center_led: bool,
    ) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        if position > mode.max_ring_position() {
            return Err(VpotSpecError::InvalidRingPosition { mode, position });
        }
        Ok(Self {
            strip_index,
            mode,
            position,
            center_led,
        })
    }

    pub fn blank(strip_index: u8) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        Ok(Self {
            strip_index,
            mode: VpotLedRingMode::SingleDot,
            position: 0,
            center_led: false,
        })
    }

    pub fn from_normalized(
        strip_index: u8,
        mode: VpotLedRingMode,
        normalized: f64,
        center_policy: CenterLedPolicy,
        center_tolerance: f64,
    ) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        validate_normalized(normalized)?;
        validate_tolerance(center_tolerance)?;
        let position = normalized_to_ring_position(mode, normalized);
        let center_led = center_policy.resolve(mode, normalized, center_tolerance);
        Ok(Self {
            strip_index,
            mode,
            position,
            center_led,
        })
    }

    pub fn cc_number(self) -> u8 {
        MCU_VPOT_LED_CC_BASE + self.strip_index
    }

    pub fn encode_value_byte(self) -> u8 {
        let mut byte = (self.mode.to_code() << MCU_MODE_SHIFT) & MCU_MODE_MASK;
        byte |= self.position & MCU_VALUE_MASK;
        if self.center_led {
            byte |= MCU_CENTER_LED_BIT;
        }
        byte
    }

    pub fn to_midi_packet(self) -> [u8; 3] {
        [
            MCU_CC_STATUS_CH1,
            self.cc_number(),
            self.encode_value_byte(),
        ]
    }

    pub fn decode_value_byte(strip_index: u8, value_byte: u8) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        validate_data_byte(value_byte)?;
        let center_led = (value_byte & MCU_CENTER_LED_BIT) != 0;
        let mode_code = (value_byte & MCU_MODE_MASK) >> MCU_MODE_SHIFT;
        let mode = VpotLedRingMode::from_code(mode_code)?;
        let position = value_byte & MCU_VALUE_MASK;
        Self::new(strip_index, mode, position, center_led)
    }

    pub fn from_midi_packet(packet: &[u8]) -> Result<Self, VpotSpecError> {
        if packet.len() != 3 {
            return Err(VpotSpecError::InvalidMidiPacketLength {
                length: packet.len(),
            });
        }
        let status = packet[0];
        if status != MCU_CC_STATUS_CH1 {
            return Err(VpotSpecError::InvalidStatusByte { status });
        }
        let cc = packet[1];
        let strip_index = led_cc_to_strip(cc)?;
        Self::decode_value_byte(strip_index, packet[2])
    }

    pub fn illumination_mask(self) -> u16 {
        compute_ring_illumination_mask(self.mode, self.position)
    }

    pub fn lit_led_positions(self) -> Vec<u8> {
        let mask = self.illumination_mask();
        let mut positions = Vec::new();
        for idx in 0..MCU_RING_LED_COUNT {
            if (mask & (1u16 << idx)) != 0 {
                positions.push(idx + 1);
            }
        }
        positions
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncoderDirection {
    Clockwise,
    CounterClockwise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VpotRelativeDelta {
    pub strip_index: u8,
    pub direction: EncoderDirection,
    pub ticks: u8,
}

impl VpotRelativeDelta {
    pub fn new(
        strip_index: u8,
        direction: EncoderDirection,
        ticks: u8,
    ) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        if ticks > MCU_DELTA_MAG_MASK {
            return Err(VpotSpecError::InvalidDeltaMagnitude { ticks });
        }
        Ok(Self {
            strip_index,
            direction,
            ticks,
        })
    }

    pub fn signed_ticks(self) -> i16 {
        match self.direction {
            EncoderDirection::Clockwise => i16::from(self.ticks),
            EncoderDirection::CounterClockwise => -i16::from(self.ticks),
        }
    }

    pub fn cc_number(self) -> u8 {
        MCU_VPOT_ENCODER_CC_BASE + self.strip_index
    }

    pub fn encode_value_byte(self) -> u8 {
        let mag = self.ticks & MCU_DELTA_MAG_MASK;
        match self.direction {
            EncoderDirection::Clockwise => mag,
            EncoderDirection::CounterClockwise => MCU_DELTA_DIR_CCW_BIT | mag,
        }
    }

    pub fn to_midi_packet(self) -> [u8; 3] {
        [
            MCU_CC_STATUS_CH1,
            self.cc_number(),
            self.encode_value_byte(),
        ]
    }

    pub fn from_midi_packet(packet: &[u8]) -> Result<Self, VpotSpecError> {
        if packet.len() != 3 {
            return Err(VpotSpecError::InvalidMidiPacketLength {
                length: packet.len(),
            });
        }
        if packet[0] != MCU_CC_STATUS_CH1 {
            return Err(VpotSpecError::InvalidStatusByte { status: packet[0] });
        }
        let strip_index = encoder_cc_to_strip(packet[1])?;
        let value = packet[2];
        validate_data_byte(value)?;
        let direction = if (value & MCU_DELTA_DIR_CCW_BIT) != 0 {
            EncoderDirection::CounterClockwise
        } else {
            EncoderDirection::Clockwise
        };
        let ticks = value & MCU_DELTA_MAG_MASK;
        Self::new(strip_index, direction, ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VpotPushEvent {
    pub strip_index: u8,
    pub pressed: bool,
}

impl VpotPushEvent {
    pub fn new(strip_index: u8, pressed: bool) -> Result<Self, VpotSpecError> {
        validate_strip_index(strip_index)?;
        Ok(Self {
            strip_index,
            pressed,
        })
    }

    pub fn note_number(self) -> u8 {
        MCU_VPOT_PUSH_NOTE_BASE + self.strip_index
    }

    pub fn to_midi_packet(self) -> [u8; 3] {
        let velocity = if self.pressed { 0x7F } else { 0x00 };
        [MCU_NOTE_ON_STATUS_CH1, self.note_number(), velocity]
    }

    pub fn from_midi_packet(packet: &[u8]) -> Result<Self, VpotSpecError> {
        if packet.len() != 3 {
            return Err(VpotSpecError::InvalidMidiPacketLength {
                length: packet.len(),
            });
        }
        if packet[0] != MCU_NOTE_ON_STATUS_CH1 {
            return Err(VpotSpecError::InvalidStatusByte { status: packet[0] });
        }
        let strip_index = push_note_to_strip(packet[1])?;
        let velocity = packet[2];
        if velocity > MCU_DATA_BYTE_MAX {
            return Err(VpotSpecError::InvalidVelocity { velocity });
        }
        Ok(Self {
            strip_index,
            pressed: velocity > 0,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AccelerationCurve {
    Linear,
    Quadratic { gain: f64 },
    StepTable { multipliers: BTreeMap<u8, f64> },
}

impl AccelerationCurve {
    pub fn validate(&self) -> Result<(), VpotSpecError> {
        match self {
            Self::Linear => Ok(()),
            Self::Quadratic { gain } => {
                if !gain.is_finite() || *gain <= 0.0 || *gain > 16.0 {
                    return Err(VpotSpecError::InvalidAccelerationCurve {
                        reason: format!("二次加速系数 {gain} 必须位于 (0.0, 16.0]"),
                    });
                }
                Ok(())
            }
            Self::StepTable { multipliers } => {
                if multipliers.is_empty() {
                    return Err(VpotSpecError::InvalidAccelerationCurve {
                        reason: "阶梯加速表不能为空".to_string(),
                    });
                }
                for (ticks, factor) in multipliers {
                    if *ticks == 0 || *ticks > MCU_DELTA_MAG_MASK {
                        return Err(VpotSpecError::InvalidAccelerationCurve {
                            reason: format!("阶梯键 {ticks} 越界，必须位于 1..=63"),
                        });
                    }
                    if !factor.is_finite() || *factor <= 0.0 || *factor > 32.0 {
                        return Err(VpotSpecError::InvalidAccelerationCurve {
                            reason: format!("阶梯倍率 {factor} 必须位于 (0.0, 32.0]"),
                        });
                    }
                }
                Ok(())
            }
        }
    }

    pub fn effective_ticks(&self, ticks: u8) -> f64 {
        if ticks == 0 {
            return 0.0;
        }
        let raw = f64::from(ticks);
        match self {
            Self::Linear => raw,
            Self::Quadratic { gain } => raw + gain * (raw - 1.0) * (raw - 1.0),
            Self::StepTable { multipliers } => {
                let mut selected = 1.0;
                for (threshold, factor) in multipliers {
                    if ticks >= *threshold {
                        selected = *factor;
                    }
                }
                raw * selected
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EncoderStepConfig {
    pub coarse_step: f64,
    pub fine_step: f64,
    pub invert_polarity: bool,
    pub wrap_around: bool,
    pub acceleration: AccelerationCurve,
}

impl Default for EncoderStepConfig {
    fn default() -> Self {
        Self {
            coarse_step: 1.0 / 64.0,
            fine_step: 1.0 / 256.0,
            invert_polarity: false,
            wrap_around: false,
            acceleration: AccelerationCurve::Linear,
        }
    }
}

impl EncoderStepConfig {
    pub fn validate(&self) -> Result<(), VpotSpecError> {
        validate_step_size(self.coarse_step)?;
        validate_step_size(self.fine_step)?;
        self.acceleration.validate()
    }

    pub fn apply_delta(
        &self,
        current_normalized: f64,
        delta: VpotRelativeDelta,
        fine_modifier: bool,
    ) -> Result<f64, VpotSpecError> {
        validate_normalized(current_normalized)?;
        self.validate()?;
        if delta.ticks == 0 {
            return Ok(current_normalized);
        }
        let base_step = if fine_modifier {
            self.fine_step
        } else {
            self.coarse_step
        };
        let eff_ticks = self.acceleration.effective_ticks(delta.ticks);
        let dir_sign = match delta.direction {
            EncoderDirection::Clockwise => 1.0,
            EncoderDirection::CounterClockwise => -1.0,
        };
        let polarity_sign = if self.invert_polarity { -1.0 } else { 1.0 };
        let candidate = current_normalized + base_step * eff_ticks * dir_sign * polarity_sign;
        if self.wrap_around {
            let wrapped = candidate.rem_euclid(1.0);
            if candidate > 0.0 && wrapped == 0.0 && candidate >= 1.0 {
                Ok(1.0)
            } else {
                Ok(wrapped)
            }
        } else {
            Ok(candidate.clamp(0.0, 1.0))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VpotChannelSlot {
    pub channel_index: usize,
    pub name: String,
    pub mode: VpotLedRingMode,
    pub center_policy: CenterLedPolicy,
    pub normalized_value: f64,
    pub default_normalized: f64,
    pub min_physical: f64,
    pub max_physical: f64,
    pub step_config: EncoderStepConfig,
}

impl VpotChannelSlot {
    pub fn new(
        channel_index: usize,
        name: String,
        mode: VpotLedRingMode,
        center_policy: CenterLedPolicy,
        normalized_value: f64,
        default_normalized: f64,
    ) -> Result<Self, VpotSpecError> {
        if name.trim().is_empty() {
            return Err(VpotSpecError::EmptySlotName);
        }
        validate_normalized(normalized_value)?;
        validate_normalized(default_normalized)?;
        Ok(Self {
            channel_index,
            name,
            mode,
            center_policy,
            normalized_value,
            default_normalized,
            min_physical: 0.0,
            max_physical: 1.0,
            step_config: EncoderStepConfig::default(),
        })
    }

    pub fn with_physical_range(
        mut self,
        min_physical: f64,
        max_physical: f64,
    ) -> Result<Self, VpotSpecError> {
        if !min_physical.is_finite() || !max_physical.is_finite() || min_physical >= max_physical {
            return Err(VpotSpecError::InvalidRange {
                min_bits: min_physical.to_bits(),
                max_bits: max_physical.to_bits(),
            });
        }
        self.min_physical = min_physical;
        self.max_physical = max_physical;
        Ok(self)
    }

    pub fn with_step_config(
        mut self,
        step_config: EncoderStepConfig,
    ) -> Result<Self, VpotSpecError> {
        step_config.validate()?;
        self.step_config = step_config;
        Ok(self)
    }

    pub fn physical_value(&self) -> f64 {
        self.min_physical + (self.max_physical - self.min_physical) * self.normalized_value
    }

    pub fn reset_to_default(&mut self) {
        self.normalized_value = self.default_normalized;
    }

    pub fn render_frame(
        &self,
        strip_index: u8,
        center_tolerance: f64,
    ) -> Result<VpotLedFrame, VpotSpecError> {
        VpotLedFrame::from_normalized(
            strip_index,
            self.mode,
            self.normalized_value,
            self.center_policy,
            center_tolerance,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSyncReport {
    pub page: VpotAssignPage,
    pub bank_offset: usize,
    pub active_strips: u8,
    pub blank_strips: u8,
    pub packets_emitted: Vec<[u8; 3]>,
    pub updated_strip_indices: BTreeSet<u8>,
    pub state_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VpotBankController {
    total_channels: usize,
    bank_offset: usize,
    active_page: VpotAssignPage,
    center_tolerance: f64,
    slots: BTreeMap<usize, VpotChannelSlot>,
    last_sent_frames: BTreeMap<u8, VpotLedFrame>,
    page_mode_overrides: BTreeMap<u8, VpotLedRingMode>,
}

impl VpotBankController {
    pub fn new(
        total_channels: usize,
        initial_page: VpotAssignPage,
        center_tolerance: f64,
    ) -> Result<Self, VpotSpecError> {
        if total_channels == 0 {
            return Err(VpotSpecError::InvalidTotalChannels { total: 0 });
        }
        validate_tolerance(center_tolerance)?;
        Ok(Self {
            total_channels,
            bank_offset: 0,
            active_page: initial_page,
            center_tolerance,
            slots: BTreeMap::new(),
            last_sent_frames: BTreeMap::new(),
            page_mode_overrides: BTreeMap::new(),
        })
    }

    pub fn total_channels(&self) -> usize {
        self.total_channels
    }

    pub fn bank_offset(&self) -> usize {
        self.bank_offset
    }

    pub fn active_page(&self) -> VpotAssignPage {
        self.active_page
    }

    pub fn max_bank_offset(&self) -> usize {
        self.total_channels
            .saturating_sub(usize::from(MCU_STRIP_COUNT))
    }

    pub fn register_slot(&mut self, slot: VpotChannelSlot) -> Result<(), VpotSpecError> {
        if slot.channel_index >= self.total_channels {
            return Err(VpotSpecError::InvalidChannelIndex {
                channel: slot.channel_index,
                total: self.total_channels,
            });
        }
        if self.slots.contains_key(&slot.channel_index) {
            return Err(VpotSpecError::DuplicateSlotChannel {
                channel: slot.channel_index,
            });
        }
        self.slots.insert(slot.channel_index, slot);
        Ok(())
    }

    pub fn upsert_slot(&mut self, slot: VpotChannelSlot) -> Result<(), VpotSpecError> {
        if slot.channel_index >= self.total_channels {
            return Err(VpotSpecError::InvalidChannelIndex {
                channel: slot.channel_index,
                total: self.total_channels,
            });
        }
        self.slots.insert(slot.channel_index, slot);
        Ok(())
    }

    pub fn slot(&self, channel_index: usize) -> Option<&VpotChannelSlot> {
        self.slots.get(&channel_index)
    }

    pub fn visible_channel_for_strip(
        &self,
        strip_index: u8,
    ) -> Result<Option<usize>, VpotSpecError> {
        validate_strip_index(strip_index)?;
        let logical = self.bank_offset + usize::from(strip_index);
        if logical < self.total_channels {
            Ok(Some(logical))
        } else {
            Ok(None)
        }
    }

    pub fn set_strip_mode_override(
        &mut self,
        strip_index: u8,
        mode: Option<VpotLedRingMode>,
    ) -> Result<(), VpotSpecError> {
        validate_strip_index(strip_index)?;
        match mode {
            Some(m) => {
                self.page_mode_overrides.insert(strip_index, m);
            }
            None => {
                self.page_mode_overrides.remove(&strip_index);
            }
        }
        Ok(())
    }

    pub fn switch_page(&mut self, page: VpotAssignPage) -> Result<BankSyncReport, VpotSpecError> {
        self.active_page = page;
        self.page_mode_overrides.clear();
        self.sync_bank(true)
    }

    pub fn bank_right(&mut self) -> Result<BankSyncReport, VpotSpecError> {
        let step = usize::from(MCU_STRIP_COUNT);
        let next = self
            .bank_offset
            .saturating_add(step)
            .min(self.max_bank_offset());
        self.bank_offset = next;
        self.sync_bank(true)
    }

    pub fn bank_left(&mut self) -> Result<BankSyncReport, VpotSpecError> {
        let step = usize::from(MCU_STRIP_COUNT);
        self.bank_offset = self.bank_offset.saturating_sub(step);
        self.sync_bank(true)
    }

    pub fn channel_right(&mut self) -> Result<BankSyncReport, VpotSpecError> {
        let next = self
            .bank_offset
            .saturating_add(1)
            .min(self.max_bank_offset());
        self.bank_offset = next;
        self.sync_bank(true)
    }

    pub fn channel_left(&mut self) -> Result<BankSyncReport, VpotSpecError> {
        self.bank_offset = self.bank_offset.saturating_sub(1);
        self.sync_bank(true)
    }

    pub fn jump_to_offset(&mut self, offset: usize) -> Result<BankSyncReport, VpotSpecError> {
        let max_offset = self.max_bank_offset();
        if offset > max_offset {
            return Err(VpotSpecError::InvalidBankOffset { offset, max_offset });
        }
        self.bank_offset = offset;
        self.sync_bank(true)
    }

    pub fn jump_to_bank(&mut self, bank_index: usize) -> Result<BankSyncReport, VpotSpecError> {
        let target = bank_index.saturating_mul(usize::from(MCU_STRIP_COUNT));
        let clamped = target.min(self.max_bank_offset());
        self.bank_offset = clamped;
        self.sync_bank(true)
    }

    pub fn focus_channel(&mut self, channel_index: usize) -> Result<BankSyncReport, VpotSpecError> {
        if channel_index >= self.total_channels {
            return Err(VpotSpecError::InvalidChannelIndex {
                channel: channel_index,
                total: self.total_channels,
            });
        }
        let window_end = self.bank_offset + usize::from(MCU_STRIP_COUNT);
        if channel_index < self.bank_offset {
            self.bank_offset = channel_index.min(self.max_bank_offset());
        } else if channel_index >= window_end {
            let aligned = channel_index.saturating_sub(usize::from(MCU_STRIP_COUNT) - 1);
            self.bank_offset = aligned.min(self.max_bank_offset());
        }
        self.sync_bank(true)
    }

    pub fn handle_encoder_packet(
        &mut self,
        packet: &[u8],
        fine_modifier: bool,
    ) -> Result<Option<VpotLedFrame>, VpotSpecError> {
        let delta = VpotRelativeDelta::from_midi_packet(packet)?;
        let Some(channel_index) = self.visible_channel_for_strip(delta.strip_index)? else {
            return Ok(None);
        };
        let frame = {
            let Some(slot) = self.slots.get_mut(&channel_index) else {
                return Err(VpotSpecError::SlotNotFound {
                    channel: channel_index,
                });
            };
            let next_value =
                slot.step_config
                    .apply_delta(slot.normalized_value, delta, fine_modifier)?;
            slot.normalized_value = next_value;
            let effective_mode = match self.page_mode_overrides.get(&delta.strip_index) {
                Some(override_mode) => *override_mode,
                None => slot.mode,
            };
            VpotLedFrame::from_normalized(
                delta.strip_index,
                effective_mode,
                slot.normalized_value,
                slot.center_policy,
                self.center_tolerance,
            )?
        };
        self.last_sent_frames.insert(delta.strip_index, frame);
        Ok(Some(frame))
    }

    pub fn handle_push_packet(
        &mut self,
        packet: &[u8],
    ) -> Result<Option<VpotLedFrame>, VpotSpecError> {
        let event = VpotPushEvent::from_midi_packet(packet)?;
        if !event.pressed {
            return Ok(None);
        }
        let Some(channel_index) = self.visible_channel_for_strip(event.strip_index)? else {
            return Ok(None);
        };
        let frame = {
            let Some(slot) = self.slots.get_mut(&channel_index) else {
                return Err(VpotSpecError::SlotNotFound {
                    channel: channel_index,
                });
            };
            slot.reset_to_default();
            let effective_mode = match self.page_mode_overrides.get(&event.strip_index) {
                Some(override_mode) => *override_mode,
                None => slot.mode,
            };
            VpotLedFrame::from_normalized(
                event.strip_index,
                effective_mode,
                slot.normalized_value,
                slot.center_policy,
                self.center_tolerance,
            )?
        };
        self.last_sent_frames.insert(event.strip_index, frame);
        Ok(Some(frame))
    }

    pub fn set_channel_normalized(
        &mut self,
        channel_index: usize,
        normalized: f64,
    ) -> Result<(), VpotSpecError> {
        if channel_index >= self.total_channels {
            return Err(VpotSpecError::InvalidChannelIndex {
                channel: channel_index,
                total: self.total_channels,
            });
        }
        validate_normalized(normalized)?;
        let Some(slot) = self.slots.get_mut(&channel_index) else {
            return Err(VpotSpecError::SlotNotFound {
                channel: channel_index,
            });
        };
        slot.normalized_value = normalized;
        Ok(())
    }

    pub fn sync_bank(&mut self, force_full: bool) -> Result<BankSyncReport, VpotSpecError> {
        let mut packets_emitted = Vec::new();
        let mut updated_strip_indices = BTreeSet::new();
        let mut active_strips: u8 = 0;
        let mut blank_strips: u8 = 0;
        let mut current_frames = BTreeMap::new();

        for strip in 0..MCU_STRIP_COUNT {
            let logical = self.bank_offset + usize::from(strip);
            let frame = if logical < self.total_channels {
                match self.slots.get(&logical) {
                    Some(slot) => {
                        active_strips += 1;
                        let mode = match self.page_mode_overrides.get(&strip) {
                            Some(override_mode) => *override_mode,
                            None => slot.mode,
                        };
                        VpotLedFrame::from_normalized(
                            strip,
                            mode,
                            slot.normalized_value,
                            slot.center_policy,
                            self.center_tolerance,
                        )?
                    }
                    None => {
                        blank_strips += 1;
                        VpotLedFrame::blank(strip)?
                    }
                }
            } else {
                blank_strips += 1;
                VpotLedFrame::blank(strip)?
            };

            let changed = match self.last_sent_frames.get(&strip) {
                Some(prev) => prev.encode_value_byte() != frame.encode_value_byte(),
                None => true,
            };
            if force_full || changed {
                packets_emitted.push(frame.to_midi_packet());
                updated_strip_indices.insert(strip);
                self.last_sent_frames.insert(strip, frame);
            }
            current_frames.insert(strip, frame);
        }

        let state_fingerprint =
            compute_bank_fingerprint(self.active_page, self.bank_offset, &current_frames);

        Ok(BankSyncReport {
            page: self.active_page,
            bank_offset: self.bank_offset,
            active_strips,
            blank_strips,
            packets_emitted,
            updated_strip_indices,
            state_fingerprint,
        })
    }

    pub fn last_sent_frame(&self, strip_index: u8) -> Result<Option<VpotLedFrame>, VpotSpecError> {
        validate_strip_index(strip_index)?;
        Ok(self.last_sent_frames.get(&strip_index).copied())
    }
}

pub fn normalized_to_ring_position(mode: VpotLedRingMode, normalized: f64) -> u8 {
    let clamped = normalized.clamp(0.0, 1.0);
    match mode {
        VpotLedRingMode::SingleDot | VpotLedRingMode::BoostCut | VpotLedRingMode::Wrap => {
            let scaled = (clamped * f64::from(MCU_RING_LED_COUNT - 1)).round() as u8;
            (scaled + 1).clamp(1, MCU_RING_LED_COUNT)
        }
        VpotLedRingMode::Spread => {
            let scaled = (clamped * f64::from(MCU_SPREAD_MAX_RADIUS - 1)).round() as u8;
            (scaled + 1).clamp(1, MCU_SPREAD_MAX_RADIUS)
        }
    }
}

pub fn compute_ring_illumination_mask(mode: VpotLedRingMode, position: u8) -> u16 {
    if position == 0 {
        return 0;
    }
    match mode {
        VpotLedRingMode::SingleDot => {
            if position <= MCU_RING_LED_COUNT {
                1u16 << (position - 1)
            } else {
                0
            }
        }
        VpotLedRingMode::BoostCut => {
            if position > MCU_RING_LED_COUNT {
                return 0;
            }
            let start = position.min(MCU_RING_CENTER_POS);
            let end = position.max(MCU_RING_CENTER_POS);
            range_mask(start, end)
        }
        VpotLedRingMode::Wrap => {
            if position > MCU_RING_LED_COUNT {
                return 0;
            }
            range_mask(1, position)
        }
        VpotLedRingMode::Spread => {
            if position > MCU_SPREAD_MAX_RADIUS {
                return 0;
            }
            let radius = position - 1;
            let start = MCU_RING_CENTER_POS.saturating_sub(radius).max(1);
            let end = MCU_RING_CENTER_POS
                .saturating_add(radius)
                .min(MCU_RING_LED_COUNT);
            range_mask(start, end)
        }
    }
}

fn range_mask(start_led: u8, end_led: u8) -> u16 {
    let mut mask: u16 = 0;
    let mut led = start_led;
    while led <= end_led && led <= MCU_RING_LED_COUNT {
        mask |= 1u16 << (led - 1);
        led += 1;
    }
    mask
}

fn validate_strip_index(strip: u8) -> Result<(), VpotSpecError> {
    if strip >= MCU_STRIP_COUNT {
        return Err(VpotSpecError::InvalidStripIndex { strip });
    }
    Ok(())
}

fn validate_data_byte(value: u8) -> Result<(), VpotSpecError> {
    if value > MCU_DATA_BYTE_MAX {
        return Err(VpotSpecError::DataByteOverflow { value });
    }
    Ok(())
}

fn validate_normalized(value: f64) -> Result<(), VpotSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(VpotSpecError::InvalidNormalizedValue {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

fn validate_tolerance(tolerance: f64) -> Result<(), VpotSpecError> {
    if !tolerance.is_finite() || !(0.0..=0.5).contains(&tolerance) {
        return Err(VpotSpecError::InvalidCenterTolerance {
            tolerance_bits: tolerance.to_bits(),
        });
    }
    Ok(())
}

fn validate_step_size(step: f64) -> Result<(), VpotSpecError> {
    if !step.is_finite() || step <= 0.0 || step > 1.0 {
        return Err(VpotSpecError::InvalidStepSize {
            step_bits: step.to_bits(),
        });
    }
    Ok(())
}

fn led_cc_to_strip(cc: u8) -> Result<u8, VpotSpecError> {
    let end = MCU_VPOT_LED_CC_BASE + MCU_STRIP_COUNT - 1;
    if cc < MCU_VPOT_LED_CC_BASE || cc > end {
        return Err(VpotSpecError::InvalidLedCc { cc });
    }
    Ok(cc - MCU_VPOT_LED_CC_BASE)
}

fn encoder_cc_to_strip(cc: u8) -> Result<u8, VpotSpecError> {
    let end = MCU_VPOT_ENCODER_CC_BASE + MCU_STRIP_COUNT - 1;
    if cc < MCU_VPOT_ENCODER_CC_BASE || cc > end {
        return Err(VpotSpecError::InvalidEncoderCc { cc });
    }
    Ok(cc - MCU_VPOT_ENCODER_CC_BASE)
}

fn push_note_to_strip(note: u8) -> Result<u8, VpotSpecError> {
    let end = MCU_VPOT_PUSH_NOTE_BASE + MCU_STRIP_COUNT - 1;
    if note < MCU_VPOT_PUSH_NOTE_BASE || note > end {
        return Err(VpotSpecError::InvalidPushNote { note });
    }
    Ok(note - MCU_VPOT_PUSH_NOTE_BASE)
}

fn compute_bank_fingerprint(
    page: VpotAssignPage,
    bank_offset: usize,
    frames: &BTreeMap<u8, VpotLedFrame>,
) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    let page_byte = match page {
        VpotAssignPage::Track => 1u8,
        VpotAssignPage::Send => 2u8,
        VpotAssignPage::Pan => 3u8,
        VpotAssignPage::Plugin => 4u8,
        VpotAssignPage::Eq => 5u8,
        VpotAssignPage::Instrument => 6u8,
    };
    hash = fnv1a_byte(hash, page_byte);
    for b in (bank_offset as u64).to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    for (strip, frame) in frames {
        hash = fnv1a_byte(hash, *strip);
        hash = fnv1a_byte(hash, frame.encode_value_byte());
    }
    format!("vpot-bank-v1:{hash:016x}")
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

#[cfg(test)]
mod tests;
