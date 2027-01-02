use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const VPOT_DELTA_CC_BASE: u8 = 0x10;
const VPOT_DELTA_CC_END: u8 = 0x17;
const VPOT_LED_RING_CC_BASE: u8 = 0x30;
const VPOT_LED_RING_CC_END: u8 = 0x37;
const VPOT_STRIP_COUNT: u8 = 8;
const MIDI_CC_STATUS_BASE: u8 = 0xB0;
const MIDI_DATA_MAX: u8 = 0x7F;
const MIDI_CHANNEL_MAX: u8 = 0x0F;
const DIRECTION_BIT_MASK: u8 = 0x40;
const STEP_SPEED_MASK: u8 = 0x3F;
const CENTER_LED_BIT_MASK: u8 = 0x40;
const RING_MODE_MASK: u8 = 0x30;
const RING_VALUE_MASK: u8 = 0x0F;
const LED_SEGMENT_COUNT: u8 = 11;
const LED_CENTER_INDEX: u8 = 5;
const SPREAD_MAX_VALUE: u8 = 6;
const RING_MODE_SINGLE_DOT_BITS: u8 = 0x00;
const RING_MODE_BOOST_CUT_BITS: u8 = 0x10;
const RING_MODE_WRAP_BITS: u8 = 0x20;
const RING_MODE_SPREAD_BITS: u8 = 0x30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VPotSpecError {
    InvalidMidiChannel { channel: u8 },
    InvalidStripIndex { strip_index: u8 },
    InvalidDeltaCcNumber { cc_number: u8 },
    InvalidLedRingCcNumber { cc_number: u8 },
    MidiDataOutOfRange { value: u8 },
    ZeroStepSpeed { strip_index: u8 },
    InvalidLedModeBits { bits: u8 },
    LedValueOutOfRange { mode: VPotLedMode, value: u8 },
    InvalidNormalizedValue,
    InvalidRefreshInterval { interval_ms: u64 },
}

impl fmt::Display for VPotSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道索引越界：{channel}，允许范围为 0..=15")
            }
            Self::InvalidStripIndex { strip_index } => {
                write!(f, "V-Pot 通道条索引越界：{strip_index}，允许范围为 0..=7")
            }
            Self::InvalidDeltaCcNumber { cc_number } => {
                write!(
                    f,
                    "V-Pot 增量 CC 编号无效：0x{cc_number:02X}，允许范围为 0x10..=0x17"
                )
            }
            Self::InvalidLedRingCcNumber { cc_number } => {
                write!(
                    f,
                    "V-Pot 灯环 CC 编号无效：0x{cc_number:02X}，允许范围为 0x30..=0x37"
                )
            }
            Self::MidiDataOutOfRange { value } => {
                write!(
                    f,
                    "MIDI 数据字节越界：0x{value:02X}，允许范围为 0x00..=0x7F"
                )
            }
            Self::ZeroStepSpeed { strip_index } => {
                write!(
                    f,
                    "V-Pot 通道条 {strip_index} 增量步速为 0，允许范围为 1..=63"
                )
            }
            Self::InvalidLedModeBits { bits } => {
                write!(f, "V-Pot 灯环模式位无效：0x{bits:02X}")
            }
            Self::LedValueOutOfRange { mode, value } => {
                write!(f, "V-Pot 灯环模式 {:?} 的段位值越界：{value}", mode)
            }
            Self::InvalidNormalizedValue => {
                write!(f, "归一化参数值无效，必须为有限浮点且位于 0.0..=1.0")
            }
            Self::InvalidRefreshInterval { interval_ms } => {
                write!(
                    f,
                    "灯环刷新节流间隔无效：{interval_ms} 毫秒，必须小于或等于 60000"
                )
            }
        }
    }
}

impl Error for VPotSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiCcMessage {
    pub status: u8,
    pub cc_number: u8,
    pub data: u8,
}

impl MidiCcMessage {
    pub fn new(channel: u8, cc_number: u8, data: u8) -> Result<Self, VPotSpecError> {
        if channel > MIDI_CHANNEL_MAX {
            return Err(VPotSpecError::InvalidMidiChannel { channel });
        }
        if cc_number > MIDI_DATA_MAX {
            return Err(VPotSpecError::MidiDataOutOfRange { value: cc_number });
        }
        if data > MIDI_DATA_MAX {
            return Err(VPotSpecError::MidiDataOutOfRange { value: data });
        }
        Ok(Self {
            status: MIDI_CC_STATUS_BASE | channel,
            cc_number,
            data,
        })
    }

    pub fn channel(&self) -> u8 {
        self.status & MIDI_CHANNEL_MAX
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VPotDirection {
    Clockwise,
    CounterClockwise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VPotDelta {
    pub strip_index: u8,
    pub direction: VPotDirection,
    pub speed: u8,
}

impl VPotDelta {
    pub fn signed_raw(&self) -> i16 {
        match self.direction {
            VPotDirection::Clockwise => i16::from(self.speed),
            VPotDirection::CounterClockwise => -i16::from(self.speed),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VPotAccelerationCurve {
    Linear,
    Standard,
    Aggressive,
    FineTouch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VPotAccelerationConfig {
    pub curve: VPotAccelerationCurve,
    pub base_step: f64,
    pub touch_precision_factor: f64,
    pub fast_turn_window_ms: u32,
}

impl VPotAccelerationConfig {
    pub fn standard() -> Self {
        Self {
            curve: VPotAccelerationCurve::Standard,
            base_step: 1.0 / 127.0,
            touch_precision_factor: 0.35,
            fast_turn_window_ms: 45,
        }
    }
}

pub fn decode_vpot_delta(cc_number: u8, data: u8) -> Result<VPotDelta, VPotSpecError> {
    if !(VPOT_DELTA_CC_BASE..=VPOT_DELTA_CC_END).contains(&cc_number) {
        return Err(VPotSpecError::InvalidDeltaCcNumber { cc_number });
    }
    if data > MIDI_DATA_MAX {
        return Err(VPotSpecError::MidiDataOutOfRange { value: data });
    }
    let strip_index = cc_number - VPOT_DELTA_CC_BASE;
    let speed = data & STEP_SPEED_MASK;
    if speed == 0 {
        return Err(VPotSpecError::ZeroStepSpeed { strip_index });
    }
    let direction = if (data & DIRECTION_BIT_MASK) == 0 {
        VPotDirection::Clockwise
    } else {
        VPotDirection::CounterClockwise
    };
    Ok(VPotDelta {
        strip_index,
        direction,
        speed,
    })
}

pub fn encode_vpot_delta(delta: &VPotDelta) -> Result<MidiCcMessage, VPotSpecError> {
    if delta.strip_index >= VPOT_STRIP_COUNT {
        return Err(VPotSpecError::InvalidStripIndex {
            strip_index: delta.strip_index,
        });
    }
    if delta.speed == 0 || delta.speed > STEP_SPEED_MASK {
        return Err(VPotSpecError::ZeroStepSpeed {
            strip_index: delta.strip_index,
        });
    }
    let dir_bit = match delta.direction {
        VPotDirection::Clockwise => 0,
        VPotDirection::CounterClockwise => DIRECTION_BIT_MASK,
    };
    let cc_number = VPOT_DELTA_CC_BASE + delta.strip_index;
    let data = dir_bit | delta.speed;
    MidiCcMessage::new(0, cc_number, data)
}

pub fn apply_acceleration_curve(
    delta: &VPotDelta,
    config: &VPotAccelerationConfig,
    touched: bool,
    elapsed_ms: Option<u32>,
) -> f64 {
    let raw_speed = f64::from(delta.speed);
    let curved_speed = match config.curve {
        VPotAccelerationCurve::Linear => raw_speed,
        VPotAccelerationCurve::Standard => raw_speed.powf(1.35),
        VPotAccelerationCurve::Aggressive => raw_speed.powf(1.75),
        VPotAccelerationCurve::FineTouch => {
            if touched {
                raw_speed * config.touch_precision_factor
            } else {
                raw_speed.powf(1.45)
            }
        }
    };
    let cadence_boost = match elapsed_ms {
        Some(ms) if ms <= config.fast_turn_window_ms && config.fast_turn_window_ms > 0 => {
            let ratio = 1.0 - (f64::from(ms) / f64::from(config.fast_turn_window_ms));
            1.0 + ratio * 0.5
        }
        _ => 1.0,
    };
    let touch_scale = if touched && config.curve != VPotAccelerationCurve::FineTouch {
        config.touch_precision_factor
    } else {
        1.0
    };
    let sign = match delta.direction {
        VPotDirection::Clockwise => 1.0,
        VPotDirection::CounterClockwise => -1.0,
    };
    sign * curved_speed * config.base_step * cadence_boost * touch_scale
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VPotLedMode {
    SingleDot,
    BoostCut,
    Wrap,
    Spread,
}

impl VPotLedMode {
    pub fn to_mode_bits(self) -> u8 {
        match self {
            Self::SingleDot => RING_MODE_SINGLE_DOT_BITS,
            Self::BoostCut => RING_MODE_BOOST_CUT_BITS,
            Self::Wrap => RING_MODE_WRAP_BITS,
            Self::Spread => RING_MODE_SPREAD_BITS,
        }
    }

    pub fn from_mode_bits(bits: u8) -> Result<Self, VPotSpecError> {
        match bits & RING_MODE_MASK {
            RING_MODE_SINGLE_DOT_BITS => Ok(Self::SingleDot),
            RING_MODE_BOOST_CUT_BITS => Ok(Self::BoostCut),
            RING_MODE_WRAP_BITS => Ok(Self::Wrap),
            RING_MODE_SPREAD_BITS => Ok(Self::Spread),
            other => Err(VPotSpecError::InvalidLedModeBits { bits: other }),
        }
    }

    pub fn max_value(self) -> u8 {
        match self {
            Self::Spread => SPREAD_MAX_VALUE,
            Self::SingleDot | Self::BoostCut | Self::Wrap => LED_SEGMENT_COUNT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VPotLedRingState {
    pub strip_index: u8,
    pub mode: VPotLedMode,
    pub value: u8,
    pub center_led: bool,
}

impl VPotLedRingState {
    pub fn new(
        strip_index: u8,
        mode: VPotLedMode,
        value: u8,
        center_led: bool,
    ) -> Result<Self, VPotSpecError> {
        if strip_index >= VPOT_STRIP_COUNT {
            return Err(VPotSpecError::InvalidStripIndex { strip_index });
        }
        if value > mode.max_value() {
            return Err(VPotSpecError::LedValueOutOfRange { mode, value });
        }
        Ok(Self {
            strip_index,
            mode,
            value,
            center_led,
        })
    }

    pub fn encode_data_byte(&self) -> Result<u8, VPotSpecError> {
        if self.value > self.mode.max_value() {
            return Err(VPotSpecError::LedValueOutOfRange {
                mode: self.mode,
                value: self.value,
            });
        }
        let center_bit = if self.center_led {
            CENTER_LED_BIT_MASK
        } else {
            0
        };
        Ok(center_bit | self.mode.to_mode_bits() | (self.value & RING_VALUE_MASK))
    }

    pub fn ring_segment_mask(&self) -> u16 {
        if self.value == 0 {
            return 0;
        }
        match self.mode {
            VPotLedMode::SingleDot => 1_u16 << (self.value - 1),
            VPotLedMode::BoostCut => {
                let target = self.value - 1;
                let (start, end) = if target <= LED_CENTER_INDEX {
                    (target, LED_CENTER_INDEX)
                } else {
                    (LED_CENTER_INDEX, target)
                };
                let mut mask = 0_u16;
                let mut idx = start;
                while idx <= end {
                    mask |= 1_u16 << idx;
                    idx += 1;
                }
                mask
            }
            VPotLedMode::Wrap => {
                let mut mask = 0_u16;
                let mut idx = 0_u8;
                while idx < self.value {
                    mask |= 1_u16 << idx;
                    idx += 1;
                }
                mask
            }
            VPotLedMode::Spread => {
                let radius = self.value - 1;
                let start = LED_CENTER_INDEX.saturating_sub(radius);
                let end = LED_CENTER_INDEX
                    .saturating_add(radius)
                    .min(LED_SEGMENT_COUNT - 1);
                let mut mask = 0_u16;
                let mut idx = start;
                while idx <= end {
                    mask |= 1_u16 << idx;
                    idx += 1;
                }
                mask
            }
        }
    }
}

pub fn normalized_to_ring_value(mode: VPotLedMode, normalized: f64) -> Result<u8, VPotSpecError> {
    if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
        return Err(VPotSpecError::InvalidNormalizedValue);
    }
    let max_val = mode.max_value();
    let scaled = 1.0 + normalized * f64::from(max_val - 1);
    let rounded = scaled.round();
    Ok(rounded.clamp(1.0, f64::from(max_val)) as u8)
}

pub fn encode_vpot_led_ring(state: &VPotLedRingState) -> Result<MidiCcMessage, VPotSpecError> {
    if state.strip_index >= VPOT_STRIP_COUNT {
        return Err(VPotSpecError::InvalidStripIndex {
            strip_index: state.strip_index,
        });
    }
    let data = state.encode_data_byte()?;
    let cc_number = VPOT_LED_RING_CC_BASE + state.strip_index;
    MidiCcMessage::new(0, cc_number, data)
}

pub fn decode_vpot_led_ring(msg: MidiCcMessage) -> Result<VPotLedRingState, VPotSpecError> {
    if !(VPOT_LED_RING_CC_BASE..=VPOT_LED_RING_CC_END).contains(&msg.cc_number) {
        return Err(VPotSpecError::InvalidLedRingCcNumber {
            cc_number: msg.cc_number,
        });
    }
    if msg.data > MIDI_DATA_MAX {
        return Err(VPotSpecError::MidiDataOutOfRange { value: msg.data });
    }
    let strip_index = msg.cc_number - VPOT_LED_RING_CC_BASE;
    let center_led = (msg.data & CENTER_LED_BIT_MASK) != 0;
    let mode = VPotLedMode::from_mode_bits(msg.data)?;
    let value = msg.data & RING_VALUE_MASK;
    VPotLedRingState::new(strip_index, mode, value, center_led)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StripSyncRecord {
    last_sent_data: Option<u8>,
    last_sent_ms: Option<u64>,
    pending_data: Option<u8>,
}

impl StripSyncRecord {
    fn empty() -> Self {
        Self {
            last_sent_data: None,
            last_sent_ms: None,
            pending_data: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VPotLedRingCache {
    min_refresh_interval_ms: u64,
    strips: BTreeMap<u8, StripSyncRecord>,
    dirty_strips: BTreeSet<u8>,
}

impl VPotLedRingCache {
    pub fn new(min_refresh_interval_ms: u64) -> Result<Self, VPotSpecError> {
        if min_refresh_interval_ms > 60_000 {
            return Err(VPotSpecError::InvalidRefreshInterval {
                interval_ms: min_refresh_interval_ms,
            });
        }
        Ok(Self {
            min_refresh_interval_ms,
            strips: BTreeMap::new(),
            dirty_strips: BTreeSet::new(),
        })
    }

    pub fn plan_updates(
        &mut self,
        desired: &BTreeMap<u8, VPotLedRingState>,
        now_ms: u64,
    ) -> Result<Vec<MidiCcMessage>, VPotSpecError> {
        let mut messages = Vec::new();
        for (&strip_key, state) in desired {
            if strip_key >= VPOT_STRIP_COUNT || strip_key != state.strip_index {
                return Err(VPotSpecError::InvalidStripIndex {
                    strip_index: state.strip_index,
                });
            }
            let encoded_data = state.encode_data_byte()?;
            let entry = self
                .strips
                .entry(strip_key)
                .or_insert_with(StripSyncRecord::empty);
            if entry.last_sent_data == Some(encoded_data) {
                entry.pending_data = None;
                self.dirty_strips.remove(&strip_key);
                continue;
            }
            let throttled = match entry.last_sent_ms {
                Some(last_ms) => now_ms.saturating_sub(last_ms) < self.min_refresh_interval_ms,
                None => false,
            };
            if throttled {
                entry.pending_data = Some(encoded_data);
                self.dirty_strips.insert(strip_key);
                continue;
            }
            let msg = MidiCcMessage::new(0, VPOT_LED_RING_CC_BASE + strip_key, encoded_data)?;
            entry.last_sent_data = Some(encoded_data);
            entry.last_sent_ms = Some(now_ms);
            entry.pending_data = None;
            self.dirty_strips.remove(&strip_key);
            messages.push(msg);
        }
        Ok(messages)
    }

    pub fn flush_dirty_due(&mut self, now_ms: u64) -> Result<Vec<MidiCcMessage>, VPotSpecError> {
        let candidates: Vec<u8> = self.dirty_strips.iter().copied().collect();
        let mut messages = Vec::new();
        for strip_key in candidates {
            let Some(entry) = self.strips.get_mut(&strip_key) else {
                self.dirty_strips.remove(&strip_key);
                continue;
            };
            let Some(pending_data) = entry.pending_data else {
                self.dirty_strips.remove(&strip_key);
                continue;
            };
            let ready = match entry.last_sent_ms {
                Some(last_ms) => now_ms.saturating_sub(last_ms) >= self.min_refresh_interval_ms,
                None => true,
            };
            if !ready {
                continue;
            }
            let msg = MidiCcMessage::new(0, VPOT_LED_RING_CC_BASE + strip_key, pending_data)?;
            entry.last_sent_data = Some(pending_data);
            entry.last_sent_ms = Some(now_ms);
            entry.pending_data = None;
            self.dirty_strips.remove(&strip_key);
            messages.push(msg);
        }
        Ok(messages)
    }

    pub fn dirty_strip_count(&self) -> usize {
        self.dirty_strips.len()
    }

    pub fn invalidate_strip(&mut self, strip_index: u8) -> Result<(), VPotSpecError> {
        if strip_index >= VPOT_STRIP_COUNT {
            return Err(VPotSpecError::InvalidStripIndex { strip_index });
        }
        self.strips.remove(&strip_index);
        self.dirty_strips.remove(&strip_index);
        Ok(())
    }

    pub fn invalidate_all(&mut self) {
        self.strips.clear();
        self.dirty_strips.clear();
    }
}

#[cfg(test)]
mod tests;
