use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const CHANNEL_COUNT: usize = 8;
const MASTER_SLOT_INDEX: usize = 8;
const TOTAL_FADER_SLOTS: usize = 9;
const FADER_RAW_MIN: u16 = 0;
const FADER_RAW_MAX: u16 = 16_383;
const DEFAULT_RAW_UNITY_0DB: u16 = 12_288;
const DEFAULT_DEADBAND_RAW: u16 = 8;
const DEFAULT_TAPER_EXPONENT: f64 = 1.0;

const PITCH_BEND_STATUS_BASE: u8 = 0xE0;
const NOTE_ON_STATUS: u8 = 0x90;
const NOTE_OFF_STATUS: u8 = 0x80;
const CONTROL_CHANGE_STATUS: u8 = 0xB0;

const TOUCH_NOTE_BASE: u8 = 0x68;
const TOUCH_NOTE_MASTER: u8 = 0x70;

const REC_ARM_NOTE_BASE: u8 = 0x00;
const SOLO_NOTE_BASE: u8 = 0x08;
const MUTE_NOTE_BASE: u8 = 0x10;
const SELECT_NOTE_BASE: u8 = 0x18;

const BANK_LEFT_NOTE: u8 = 0x2E;
const BANK_RIGHT_NOTE: u8 = 0x2F;
const CYCLE_NOTE: u8 = 0x56;
const STOP_NOTE: u8 = 0x5D;
const PLAY_NOTE: u8 = 0x5E;
const RECORD_NOTE: u8 = 0x5F;

const VPOT_CC_BASE: u8 = 0x10;
const VPOT_LED_CC_BASE: u8 = 0x30;
const VPOT_RING_MAX_LEVEL: u8 = 11;
const TIMECODE_CC_BASE: u8 = 0x40;
const TIMECODE_DIGIT_COUNT: usize = 10;

const LCD_ROWS: usize = 2;
const LCD_ROW_CHARS: usize = 56;
const LCD_CELL_WIDTH: usize = 7;
const LCD_TOTAL_CHARS: usize = LCD_ROWS * LCD_ROW_CHARS;
const SYSEX_HEADER: [u8; 6] = [0xF0, 0x00, 0x00, 0x66, 0x14, 0x12];
const SYSEX_END: u8 = 0xF7;

const LED_OFF_VALUE: u8 = 0x00;
const LED_BLINK_VALUE: u8 = 0x01;
const LED_ON_VALUE: u8 = 0x7F;

const DEFAULT_ECHO_SUPPRESSION_MS: u64 = 120;
const DEFAULT_FADER_FEEDBACK_INTERVAL_MS: u64 = 8;
const DEFAULT_LCD_FEEDBACK_INTERVAL_MS: u64 = 33;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MackieSpecError {
    InvalidChannel { channel: u8 },
    InvalidFaderSlot { slot: u8 },
    FaderRawOutOfRange { raw: u16 },
    NonFiniteValue { field: &'static str },
    InvalidCalibration(&'static str),
    InvalidMidiByte { byte: u8 },
    InvalidFrameLength { expected: usize, actual: usize },
    InvalidSysExHeader,
    InvalidSysExOffset { offset: u8 },
    InvalidSysExLength { offset: u8, data_len: usize },
    InvalidVpotStep { value: u8 },
    InvalidLedValue { value: u8 },
    InvalidLedLevel { level: u8 },
    InvalidLcdRow { row: usize },
    InvalidTimecodeLength { actual: usize },
    UnsupportedMessage { status: u8, data1: u8 },
    InvalidPolicy(&'static str),
}

impl fmt::Display for MackieSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号超出范围: {}（合法范围 0..=7）", channel)
            }
            Self::InvalidFaderSlot { slot } => {
                write!(f, "推子槽位超出范围: {}（合法范围 0..=8）", slot)
            }
            Self::FaderRawOutOfRange { raw } => {
                write!(f, "推子原始值超出 14 位范围: {}（合法范围 0..=16383）", raw)
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {} 存在非有限数值", field)
            }
            Self::InvalidCalibration(reason) => {
                write!(f, "推子校准参数无效: {}", reason)
            }
            Self::InvalidMidiByte { byte } => {
                write!(f, "MIDI 数据字节非法: 0x{:02X}（必须小于 0x80）", byte)
            }
            Self::InvalidFrameLength { expected, actual } => {
                write!(
                    f,
                    "MIDI 帧长度无效: 期望 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::InvalidSysExHeader => {
                write!(f, "Mackie Control LCD SysEx 帧头或帧尾校验失败")
            }
            Self::InvalidSysExOffset { offset } => {
                write!(
                    f,
                    "LCD SysEx 偏移量超出范围: {}（合法范围 0..=111）",
                    offset
                )
            }
            Self::InvalidSysExLength { offset, data_len } => {
                write!(
                    f,
                    "LCD SysEx 数据越界: 偏移 {} 长度 {} 超过 112 字符",
                    offset, data_len
                )
            }
            Self::InvalidVpotStep { value } => {
                write!(f, "V-Pot 编码器相对步长无效: {}", value)
            }
            Self::InvalidLedValue { value } => {
                write!(
                    f,
                    "LED 状态值无效: 0x{:02X}（仅支持 0x00/0x01/0x7F）",
                    value
                )
            }
            Self::InvalidLedLevel { level } => {
                write!(f, "V-Pot LED 环段数超出范围: {}（合法范围 0..=11）", level)
            }
            Self::InvalidLcdRow { row } => {
                write!(f, "LCD 行索引超出范围: {}（合法范围 0..=1）", row)
            }
            Self::InvalidTimecodeLength { actual } => {
                write!(f, "时间码显示长度无效: 实际 {} 字节，期望 10 字节", actual)
            }
            Self::UnsupportedMessage { status, data1 } => {
                write!(
                    f,
                    "不支持的 Mackie Control 消息: status=0x{:02X}, data1=0x{:02X}",
                    status, data1
                )
            }
            Self::InvalidPolicy(reason) => {
                write!(f, "控制面反馈策略无效: {}", reason)
            }
        }
    }
}

impl Error for MackieSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaderSlot {
    Channel(u8),
    Master,
}

impl FaderSlot {
    pub fn from_index(index: usize) -> Result<Self, MackieSpecError> {
        if index < CHANNEL_COUNT {
            Ok(Self::Channel(index as u8))
        } else if index == MASTER_SLOT_INDEX {
            Ok(Self::Master)
        } else {
            Err(MackieSpecError::InvalidFaderSlot { slot: index as u8 })
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Channel(ch) => ch as usize,
            Self::Master => MASTER_SLOT_INDEX,
        }
    }

    pub fn midi_channel(self) -> Result<u8, MackieSpecError> {
        match self {
            Self::Channel(ch) if (ch as usize) < CHANNEL_COUNT => Ok(ch),
            Self::Channel(ch) => Err(MackieSpecError::InvalidChannel { channel: ch }),
            Self::Master => Ok(MASTER_SLOT_INDEX as u8),
        }
    }

    pub fn touch_note(self) -> Result<u8, MackieSpecError> {
        match self {
            Self::Channel(ch) if (ch as usize) < CHANNEL_COUNT => Ok(TOUCH_NOTE_BASE + ch),
            Self::Channel(ch) => Err(MackieSpecError::InvalidChannel { channel: ch }),
            Self::Master => Ok(TOUCH_NOTE_MASTER),
        }
    }

    pub fn from_touch_note(note: u8) -> Option<Self> {
        if (TOUCH_NOTE_BASE..TOUCH_NOTE_MASTER).contains(&note) {
            Some(Self::Channel(note - TOUCH_NOTE_BASE))
        } else if note == TOUCH_NOTE_MASTER {
            Some(Self::Master)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaderCalibrationCurve {
    pub raw_min: u16,
    pub raw_unity_0db: u16,
    pub raw_max: u16,
    pub deadband_raw: u16,
    pub taper_exponent: f64,
}

impl FaderCalibrationCurve {
    pub fn default_mcu() -> Self {
        Self {
            raw_min: FADER_RAW_MIN,
            raw_unity_0db: DEFAULT_RAW_UNITY_0DB,
            raw_max: FADER_RAW_MAX,
            deadband_raw: DEFAULT_DEADBAND_RAW,
            taper_exponent: DEFAULT_TAPER_EXPONENT,
        }
    }

    pub fn validate(&self) -> Result<(), MackieSpecError> {
        if self.raw_max > FADER_RAW_MAX {
            return Err(MackieSpecError::FaderRawOutOfRange { raw: self.raw_max });
        }
        if self.raw_min >= self.raw_max {
            return Err(MackieSpecError::InvalidCalibration(
                "raw_min 必须严格小于 raw_max",
            ));
        }
        if self.raw_unity_0db < self.raw_min || self.raw_unity_0db > self.raw_max {
            return Err(MackieSpecError::InvalidCalibration(
                "raw_unity_0db 必须落在 [raw_min, raw_max] 范围内",
            ));
        }
        let span = self.raw_max - self.raw_min;
        if self.deadband_raw >= span / 2 {
            return Err(MackieSpecError::InvalidCalibration(
                "deadband_raw 必须小于推子有效行程的一半",
            ));
        }
        if !self.taper_exponent.is_finite() {
            return Err(MackieSpecError::NonFiniteValue {
                field: "taper_exponent",
            });
        }
        if self.taper_exponent <= 0.0 || self.taper_exponent > 8.0 {
            return Err(MackieSpecError::InvalidCalibration(
                "taper_exponent 必须落在 (0.0, 8.0] 范围内",
            ));
        }
        Ok(())
    }

    pub fn raw_to_norm(&self, raw: u16) -> Result<f64, MackieSpecError> {
        self.validate()?;
        if raw > FADER_RAW_MAX {
            return Err(MackieSpecError::FaderRawOutOfRange { raw });
        }
        let low_edge = self.raw_min.saturating_add(self.deadband_raw);
        let high_edge = self.raw_max.saturating_sub(self.deadband_raw);
        if raw <= low_edge {
            return Ok(0.0);
        }
        if raw >= high_edge {
            return Ok(1.0);
        }
        let linear = f64::from(raw - low_edge) / f64::from(high_edge - low_edge);
        Ok(linear.powf(self.taper_exponent).clamp(0.0, 1.0))
    }

    pub fn norm_to_raw(&self, norm: f64) -> Result<u16, MackieSpecError> {
        self.validate()?;
        if !norm.is_finite() {
            return Err(MackieSpecError::NonFiniteValue { field: "norm" });
        }
        let clamped = norm.clamp(0.0, 1.0);
        let low_edge = self.raw_min.saturating_add(self.deadband_raw);
        let high_edge = self.raw_max.saturating_sub(self.deadband_raw);
        if clamped <= 0.0 {
            return Ok(low_edge);
        }
        if clamped >= 1.0 {
            return Ok(high_edge);
        }
        let linear = clamped.powf(1.0 / self.taper_exponent).clamp(0.0, 1.0);
        let raw = f64::from(low_edge) + linear * f64::from(high_edge - low_edge);
        Ok(raw.round().clamp(f64::from(low_edge), f64::from(high_edge)) as u16)
    }

    pub fn unity_norm(&self) -> Result<f64, MackieSpecError> {
        self.raw_to_norm(self.raw_unity_0db)
    }
}

pub fn raw_to_pitch_bend_bytes(raw: u16) -> Result<[u8; 2], MackieSpecError> {
    if raw > FADER_RAW_MAX {
        return Err(MackieSpecError::FaderRawOutOfRange { raw });
    }
    let lsb = (raw & 0x7F) as u8;
    let msb = ((raw >> 7) & 0x7F) as u8;
    Ok([lsb, msb])
}

pub fn pitch_bend_bytes_to_raw(lsb: u8, msb: u8) -> Result<u16, MackieSpecError> {
    if lsb >= 0x80 {
        return Err(MackieSpecError::InvalidMidiByte { byte: lsb });
    }
    if msb >= 0x80 {
        return Err(MackieSpecError::InvalidMidiByte { byte: msb });
    }
    Ok(((msb as u16) << 7) | (lsb as u16))
}

pub fn encode_fader_message(slot: FaderSlot, raw: u16) -> Result<[u8; 3], MackieSpecError> {
    let ch = slot.midi_channel()?;
    let [lsb, msb] = raw_to_pitch_bend_bytes(raw)?;
    Ok([PITCH_BEND_STATUS_BASE + ch, lsb, msb])
}

pub fn decode_fader_message(bytes: &[u8]) -> Result<(FaderSlot, u16), MackieSpecError> {
    if bytes.len() != 3 {
        return Err(MackieSpecError::InvalidFrameLength {
            expected: 3,
            actual: bytes.len(),
        });
    }
    let status = bytes[0];
    if (status & 0xF0) != PITCH_BEND_STATUS_BASE {
        return Err(MackieSpecError::UnsupportedMessage {
            status,
            data1: bytes[1],
        });
    }
    let ch = status & 0x0F;
    let slot = FaderSlot::from_index(ch as usize)?;
    let raw = pitch_bend_bytes_to_raw(bytes[1], bytes[2])?;
    Ok((slot, raw))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VpotLedMode {
    Single,
    BoostCut,
    Wrap,
    Spread,
}

impl VpotLedMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Single => 0,
            Self::BoostCut => 1,
            Self::Wrap => 2,
            Self::Spread => 3,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Single),
            1 => Some(Self::BoostCut),
            2 => Some(Self::Wrap),
            3 => Some(Self::Spread),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VpotLedRing {
    pub mode: VpotLedMode,
    pub level: u8,
    pub center_dot: bool,
}

impl VpotLedRing {
    pub fn validate(&self) -> Result<(), MackieSpecError> {
        if self.level > VPOT_RING_MAX_LEVEL {
            return Err(MackieSpecError::InvalidLedLevel { level: self.level });
        }
        Ok(())
    }

    pub fn encode_data_byte(&self) -> Result<u8, MackieSpecError> {
        self.validate()?;
        let dot_bit = if self.center_dot { 0x40 } else { 0x00 };
        let mode_bits = (self.mode.code() & 0x03) << 4;
        Ok(dot_bit | mode_bits | (self.level & 0x0F))
    }

    pub fn decode_data_byte(byte: u8) -> Result<Self, MackieSpecError> {
        if byte >= 0x80 {
            return Err(MackieSpecError::InvalidMidiByte { byte });
        }
        let center_dot = (byte & 0x40) != 0;
        let mode_code = (byte >> 4) & 0x03;
        let level = byte & 0x0F;
        let mode = VpotLedMode::from_code(mode_code)
            .ok_or(MackieSpecError::InvalidLedValue { value: byte })?;
        let ring = Self {
            mode,
            level,
            center_dot,
        };
        ring.validate()?;
        Ok(ring)
    }

    pub fn encode_cc_message(&self, channel: u8) -> Result<[u8; 3], MackieSpecError> {
        if (channel as usize) >= CHANNEL_COUNT {
            return Err(MackieSpecError::InvalidChannel { channel });
        }
        let data = self.encode_data_byte()?;
        Ok([CONTROL_CHANGE_STATUS, VPOT_LED_CC_BASE + channel, data])
    }

    pub fn decode_cc_message(bytes: &[u8]) -> Result<(u8, Self), MackieSpecError> {
        if bytes.len() != 3 {
            return Err(MackieSpecError::InvalidFrameLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != CONTROL_CHANGE_STATUS {
            return Err(MackieSpecError::UnsupportedMessage {
                status: bytes[0],
                data1: bytes[1],
            });
        }
        let cc = bytes[1];
        if !(VPOT_LED_CC_BASE..VPOT_LED_CC_BASE + CHANNEL_COUNT as u8).contains(&cc) {
            return Err(MackieSpecError::UnsupportedMessage {
                status: bytes[0],
                data1: cc,
            });
        }
        let ring = Self::decode_data_byte(bytes[2])?;
        Ok((cc - VPOT_LED_CC_BASE, ring))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VpotDelta {
    pub channel: u8,
    pub delta: i8,
}

impl VpotDelta {
    pub fn decode_cc_message(bytes: &[u8]) -> Result<Self, MackieSpecError> {
        if bytes.len() != 3 {
            return Err(MackieSpecError::InvalidFrameLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        if bytes[0] != CONTROL_CHANGE_STATUS {
            return Err(MackieSpecError::UnsupportedMessage {
                status: bytes[0],
                data1: bytes[1],
            });
        }
        let cc = bytes[1];
        if !(VPOT_CC_BASE..VPOT_CC_BASE + CHANNEL_COUNT as u8).contains(&cc) {
            return Err(MackieSpecError::UnsupportedMessage {
                status: bytes[0],
                data1: cc,
            });
        }
        let value = bytes[2];
        if value >= 0x80 {
            return Err(MackieSpecError::InvalidMidiByte { byte: value });
        }
        let magnitude = value & 0x3F;
        if magnitude == 0 {
            return Err(MackieSpecError::InvalidVpotStep { value });
        }
        let delta = if (value & 0x40) != 0 {
            -(magnitude as i8)
        } else {
            magnitude as i8
        };
        Ok(Self {
            channel: cc - VPOT_CC_BASE,
            delta,
        })
    }

    pub fn encode_cc_message(&self) -> Result<[u8; 3], MackieSpecError> {
        if (self.channel as usize) >= CHANNEL_COUNT {
            return Err(MackieSpecError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.delta == 0 || self.delta < -63 || self.delta > 63 {
            return Err(MackieSpecError::InvalidVpotStep {
                value: self.delta.unsigned_abs(),
            });
        }
        let value = if self.delta < 0 {
            0x40 | ((-self.delta) as u8)
        } else {
            self.delta as u8
        };
        Ok([CONTROL_CHANGE_STATUS, VPOT_CC_BASE + self.channel, value])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedState {
    Off,
    Blink,
    On,
}

impl LedState {
    pub fn to_velocity(self) -> u8 {
        match self {
            Self::Off => LED_OFF_VALUE,
            Self::Blink => LED_BLINK_VALUE,
            Self::On => LED_ON_VALUE,
        }
    }

    pub fn from_velocity(velocity: u8) -> Result<Self, MackieSpecError> {
        match velocity {
            LED_OFF_VALUE => Ok(Self::Off),
            LED_BLINK_VALUE => Ok(Self::Blink),
            LED_ON_VALUE => Ok(Self::On),
            _ => Err(MackieSpecError::InvalidLedValue { value: velocity }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelLedKind {
    RecArm,
    Solo,
    Mute,
    Select,
}

impl ChannelLedKind {
    pub fn note_for_channel(self, channel: u8) -> Result<u8, MackieSpecError> {
        if (channel as usize) >= CHANNEL_COUNT {
            return Err(MackieSpecError::InvalidChannel { channel });
        }
        let base = match self {
            Self::RecArm => REC_ARM_NOTE_BASE,
            Self::Solo => SOLO_NOTE_BASE,
            Self::Mute => MUTE_NOTE_BASE,
            Self::Select => SELECT_NOTE_BASE,
        };
        Ok(base + channel)
    }

    pub fn from_note(note: u8) -> Option<(Self, u8)> {
        if note < CHANNEL_COUNT as u8 {
            Some((Self::RecArm, note - REC_ARM_NOTE_BASE))
        } else if (SOLO_NOTE_BASE..SOLO_NOTE_BASE + CHANNEL_COUNT as u8).contains(&note) {
            Some((Self::Solo, note - SOLO_NOTE_BASE))
        } else if (MUTE_NOTE_BASE..MUTE_NOTE_BASE + CHANNEL_COUNT as u8).contains(&note) {
            Some((Self::Mute, note - MUTE_NOTE_BASE))
        } else if (SELECT_NOTE_BASE..SELECT_NOTE_BASE + CHANNEL_COUNT as u8).contains(&note) {
            Some((Self::Select, note - SELECT_NOTE_BASE))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportButton {
    BankLeft,
    BankRight,
    Cycle,
    Stop,
    Play,
    Record,
}

impl TransportButton {
    pub fn note(self) -> u8 {
        match self {
            Self::BankLeft => BANK_LEFT_NOTE,
            Self::BankRight => BANK_RIGHT_NOTE,
            Self::Cycle => CYCLE_NOTE,
            Self::Stop => STOP_NOTE,
            Self::Play => PLAY_NOTE,
            Self::Record => RECORD_NOTE,
        }
    }

    pub fn from_note(note: u8) -> Option<Self> {
        match note {
            BANK_LEFT_NOTE => Some(Self::BankLeft),
            BANK_RIGHT_NOTE => Some(Self::BankRight),
            CYCLE_NOTE => Some(Self::Cycle),
            STOP_NOTE => Some(Self::Stop),
            PLAY_NOTE => Some(Self::Play),
            RECORD_NOTE => Some(Self::Record),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McuButtonTarget {
    ChannelLed { kind: ChannelLedKind, channel: u8 },
    Transport(TransportButton),
    TouchSense(FaderSlot),
}

impl McuButtonTarget {
    pub fn note(self) -> Result<u8, MackieSpecError> {
        match self {
            Self::ChannelLed { kind, channel } => kind.note_for_channel(channel),
            Self::Transport(button) => Ok(button.note()),
            Self::TouchSense(slot) => slot.touch_note(),
        }
    }

    pub fn from_note(note: u8) -> Option<Self> {
        if let Some((kind, channel)) = ChannelLedKind::from_note(note) {
            return Some(Self::ChannelLed { kind, channel });
        }
        if let Some(button) = TransportButton::from_note(note) {
            return Some(Self::Transport(button));
        }
        if let Some(slot) = FaderSlot::from_touch_note(note) {
            return Some(Self::TouchSense(slot));
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McuLedFeedback {
    pub target: McuButtonTarget,
    pub state: LedState,
}

impl McuLedFeedback {
    pub fn encode_note_on(&self) -> Result<[u8; 3], MackieSpecError> {
        let note = self.target.note()?;
        Ok([NOTE_ON_STATUS, note, self.state.to_velocity()])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McuInboundEvent {
    Fader {
        slot: FaderSlot,
        raw: u16,
    },
    Touch {
        slot: FaderSlot,
        touched: bool,
    },
    Vpot(VpotDelta),
    Button {
        target: McuButtonTarget,
        pressed: bool,
    },
}

impl McuInboundEvent {
    pub fn decode_midi_message(bytes: &[u8]) -> Result<Self, MackieSpecError> {
        if bytes.len() != 3 {
            return Err(MackieSpecError::InvalidFrameLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let status = bytes[0];
        let data1 = bytes[1];
        let data2 = bytes[2];
        if (status & 0xF0) == PITCH_BEND_STATUS_BASE {
            let (slot, raw) = decode_fader_message(bytes)?;
            return Ok(Self::Fader { slot, raw });
        }
        if status == CONTROL_CHANGE_STATUS {
            let vpot = VpotDelta::decode_cc_message(bytes)?;
            return Ok(Self::Vpot(vpot));
        }
        if status == NOTE_ON_STATUS || status == NOTE_OFF_STATUS {
            if data1 >= 0x80 {
                return Err(MackieSpecError::InvalidMidiByte { byte: data1 });
            }
            if data2 >= 0x80 {
                return Err(MackieSpecError::InvalidMidiByte { byte: data2 });
            }
            let pressed = status == NOTE_ON_STATUS && data2 > 0;
            if let Some(slot) = FaderSlot::from_touch_note(data1) {
                return Ok(Self::Touch {
                    slot,
                    touched: pressed,
                });
            }
            if let Some(target) = McuButtonTarget::from_note(data1) {
                return Ok(Self::Button { target, pressed });
            }
        }
        Err(MackieSpecError::UnsupportedMessage { status, data1 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimecodeDisplay {
    digits: [u8; TIMECODE_DIGIT_COUNT],
}

impl TimecodeDisplay {
    pub fn from_ascii_bytes(bytes: &[u8]) -> Result<Self, MackieSpecError> {
        if bytes.len() != TIMECODE_DIGIT_COUNT {
            return Err(MackieSpecError::InvalidTimecodeLength {
                actual: bytes.len(),
            });
        }
        let mut digits = [b' '; TIMECODE_DIGIT_COUNT];
        for (slot, byte) in digits.iter_mut().zip(bytes.iter()) {
            *slot = sanitize_ascii_byte(*byte);
        }
        Ok(Self { digits })
    }

    pub fn digits(&self) -> &[u8; TIMECODE_DIGIT_COUNT] {
        &self.digits
    }

    pub fn diff_cc_messages(&self, previous: &Self) -> Vec<[u8; 3]> {
        let mut out = Vec::new();
        for idx in 0..TIMECODE_DIGIT_COUNT {
            if self.digits[idx] != previous.digits[idx] {
                out.push([
                    CONTROL_CHANGE_STATUS,
                    TIMECODE_CC_BASE + idx as u8,
                    self.digits[idx] & 0x7F,
                ]);
            }
        }
        out
    }
}

pub fn sanitize_ascii_byte(byte: u8) -> u8 {
    if (0x20..=0x7E).contains(&byte) {
        byte
    } else {
        b' '
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScribbleStrip {
    rows: [[u8; LCD_ROW_CHARS]; LCD_ROWS],
}

impl ScribbleStrip {
    pub fn blank() -> Self {
        Self {
            rows: [[b' '; LCD_ROW_CHARS]; LCD_ROWS],
        }
    }

    pub fn row_bytes(&self, row: usize) -> Result<&[u8; LCD_ROW_CHARS], MackieSpecError> {
        self.rows
            .get(row)
            .ok_or(MackieSpecError::InvalidLcdRow { row })
    }

    pub fn set_channel_label(
        &mut self,
        row: usize,
        channel: u8,
        text: &str,
    ) -> Result<(), MackieSpecError> {
        if row >= LCD_ROWS {
            return Err(MackieSpecError::InvalidLcdRow { row });
        }
        if (channel as usize) >= CHANNEL_COUNT {
            return Err(MackieSpecError::InvalidChannel { channel });
        }
        let start = channel as usize * LCD_CELL_WIDTH;
        let end = start + LCD_CELL_WIDTH;
        let target = &mut self.rows[row][start..end];
        target.fill(b' ');
        for (dst, byte) in target.iter_mut().zip(text.bytes()) {
            *dst = sanitize_ascii_byte(byte);
        }
        Ok(())
    }

    pub fn flatten(&self) -> [u8; LCD_TOTAL_CHARS] {
        let mut flat = [b' '; LCD_TOTAL_CHARS];
        flat[..LCD_ROW_CHARS].copy_from_slice(&self.rows[0]);
        flat[LCD_ROW_CHARS..LCD_TOTAL_CHARS].copy_from_slice(&self.rows[1]);
        flat
    }

    pub fn encode_diff_sysex(&self, previous: &Self) -> Vec<Vec<u8>> {
        let next_flat = self.flatten();
        let prev_flat = previous.flatten();
        let mut frames = Vec::new();
        let mut idx = 0;
        while idx < LCD_TOTAL_CHARS {
            if next_flat[idx] == prev_flat[idx] {
                idx += 1;
                continue;
            }
            let start = idx;
            while idx < LCD_TOTAL_CHARS && next_flat[idx] != prev_flat[idx] {
                idx += 1;
            }
            let mut frame = Vec::with_capacity(SYSEX_HEADER.len() + 2 + (idx - start));
            frame.extend_from_slice(&SYSEX_HEADER);
            frame.push(start as u8);
            frame.extend_from_slice(&next_flat[start..idx]);
            frame.push(SYSEX_END);
            frames.push(frame);
        }
        frames
    }

    pub fn apply_sysex(&mut self, frame: &[u8]) -> Result<(), MackieSpecError> {
        let min_len = SYSEX_HEADER.len() + 2;
        if frame.len() < min_len {
            return Err(MackieSpecError::InvalidSysExHeader);
        }
        if !frame.starts_with(&SYSEX_HEADER) || frame[frame.len() - 1] != SYSEX_END {
            return Err(MackieSpecError::InvalidSysExHeader);
        }
        let offset = frame[SYSEX_HEADER.len()];
        if (offset as usize) >= LCD_TOTAL_CHARS {
            return Err(MackieSpecError::InvalidSysExOffset { offset });
        }
        let payload = &frame[SYSEX_HEADER.len() + 1..frame.len() - 1];
        if (offset as usize) + payload.len() > LCD_TOTAL_CHARS {
            return Err(MackieSpecError::InvalidSysExLength {
                offset,
                data_len: payload.len(),
            });
        }
        let mut flat = self.flatten();
        for (i, byte) in payload.iter().enumerate() {
            if *byte >= 0x80 {
                return Err(MackieSpecError::InvalidMidiByte { byte: *byte });
            }
            flat[offset as usize + i] = sanitize_ascii_byte(*byte);
        }
        self.rows[0].copy_from_slice(&flat[..LCD_ROW_CHARS]);
        self.rows[1].copy_from_slice(&flat[LCD_ROW_CHARS..LCD_TOTAL_CHARS]);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedbackPolicy {
    pub echo_suppression_ms: u64,
    pub fader_feedback_interval_ms: u64,
    pub lcd_feedback_interval_ms: u64,
}

impl FeedbackPolicy {
    pub fn default_mcu() -> Self {
        Self {
            echo_suppression_ms: DEFAULT_ECHO_SUPPRESSION_MS,
            fader_feedback_interval_ms: DEFAULT_FADER_FEEDBACK_INTERVAL_MS,
            lcd_feedback_interval_ms: DEFAULT_LCD_FEEDBACK_INTERVAL_MS,
        }
    }

    pub fn validate(&self) -> Result<(), MackieSpecError> {
        if self.fader_feedback_interval_ms == 0 {
            return Err(MackieSpecError::InvalidPolicy(
                "fader_feedback_interval_ms 必须大于 0",
            ));
        }
        if self.lcd_feedback_interval_ms == 0 {
            return Err(MackieSpecError::InvalidPolicy(
                "lcd_feedback_interval_ms 必须大于 0",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotFeedbackState {
    pub is_touched: bool,
    pub last_inbound_ms: Option<u64>,
    pub last_fader_sent_ms: Option<u64>,
    pub last_fader_raw: Option<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct McuSurfaceTracker {
    policy: FeedbackPolicy,
    calibration: FaderCalibrationCurve,
    slots: [SlotFeedbackState; TOTAL_FADER_SLOTS],
    current_lcd: ScribbleStrip,
    last_lcd_sent_ms: Option<u64>,
    last_vpot_rings: [Option<VpotLedRing>; CHANNEL_COUNT],
    last_leds: BTreeMap<u8, LedState>,
}

impl McuSurfaceTracker {
    pub fn new(
        policy: FeedbackPolicy,
        calibration: FaderCalibrationCurve,
    ) -> Result<Self, MackieSpecError> {
        policy.validate()?;
        calibration.validate()?;
        Ok(Self {
            policy,
            calibration,
            slots: [SlotFeedbackState::default(); TOTAL_FADER_SLOTS],
            current_lcd: ScribbleStrip::blank(),
            last_lcd_sent_ms: None,
            last_vpot_rings: [None; CHANNEL_COUNT],
            last_leds: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> FeedbackPolicy {
        self.policy
    }

    pub fn calibration(&self) -> FaderCalibrationCurve {
        self.calibration
    }

    pub fn slot_state(&self, slot: FaderSlot) -> Result<&SlotFeedbackState, MackieSpecError> {
        let _ = slot.midi_channel()?;
        Ok(&self.slots[slot.index()])
    }

    pub fn on_inbound_event(
        &mut self,
        event: McuInboundEvent,
        now_ms: u64,
    ) -> Result<(), MackieSpecError> {
        match event {
            McuInboundEvent::Fader { slot, raw } => {
                let _ = slot.midi_channel()?;
                if raw > FADER_RAW_MAX {
                    return Err(MackieSpecError::FaderRawOutOfRange { raw });
                }
                let state = &mut self.slots[slot.index()];
                state.last_inbound_ms = Some(now_ms);
                state.last_fader_raw = Some(raw);
                Ok(())
            }
            McuInboundEvent::Touch { slot, touched } => {
                let _ = slot.midi_channel()?;
                let state = &mut self.slots[slot.index()];
                state.is_touched = touched;
                state.last_inbound_ms = Some(now_ms);
                Ok(())
            }
            McuInboundEvent::Vpot(vpot) => {
                if (vpot.channel as usize) >= CHANNEL_COUNT {
                    return Err(MackieSpecError::InvalidChannel {
                        channel: vpot.channel,
                    });
                }
                Ok(())
            }
            McuInboundEvent::Button { target, .. } => {
                let _ = target.note()?;
                Ok(())
            }
        }
    }

    pub fn can_send_fader(&self, slot: FaderSlot, now_ms: u64) -> bool {
        if slot.midi_channel().is_err() {
            return false;
        }
        let state = &self.slots[slot.index()];
        if state.is_touched {
            return false;
        }
        if let Some(last_in) = state.last_inbound_ms
            && now_ms.saturating_sub(last_in) < self.policy.echo_suppression_ms
        {
            return false;
        }
        if let Some(last_out) = state.last_fader_sent_ms
            && now_ms.saturating_sub(last_out) < self.policy.fader_feedback_interval_ms
        {
            return false;
        }
        true
    }

    pub fn queue_fader_feedback(
        &mut self,
        slot: FaderSlot,
        target_raw: u16,
        now_ms: u64,
    ) -> Result<Option<[u8; 3]>, MackieSpecError> {
        let _ = slot.midi_channel()?;
        if target_raw > FADER_RAW_MAX {
            return Err(MackieSpecError::FaderRawOutOfRange { raw: target_raw });
        }
        if !self.can_send_fader(slot, now_ms) {
            return Ok(None);
        }
        let state = &mut self.slots[slot.index()];
        if state.last_fader_raw == Some(target_raw) {
            return Ok(None);
        }
        let frame = encode_fader_message(slot, target_raw)?;
        state.last_fader_raw = Some(target_raw);
        state.last_fader_sent_ms = Some(now_ms);
        Ok(Some(frame))
    }

    pub fn queue_fader_feedback_norm(
        &mut self,
        slot: FaderSlot,
        norm: f64,
        now_ms: u64,
    ) -> Result<Option<[u8; 3]>, MackieSpecError> {
        let target_raw = self.calibration.norm_to_raw(norm)?;
        self.queue_fader_feedback(slot, target_raw, now_ms)
    }

    pub fn queue_vpot_ring_feedback(
        &mut self,
        channel: u8,
        ring: VpotLedRing,
    ) -> Result<Option<[u8; 3]>, MackieSpecError> {
        if (channel as usize) >= CHANNEL_COUNT {
            return Err(MackieSpecError::InvalidChannel { channel });
        }
        ring.validate()?;
        if self.last_vpot_rings[channel as usize] == Some(ring) {
            return Ok(None);
        }
        let frame = ring.encode_cc_message(channel)?;
        self.last_vpot_rings[channel as usize] = Some(ring);
        Ok(Some(frame))
    }

    pub fn queue_led_feedback(
        &mut self,
        feedback: McuLedFeedback,
    ) -> Result<Option<[u8; 3]>, MackieSpecError> {
        let note = feedback.target.note()?;
        if self.last_leds.get(&note) == Some(&feedback.state) {
            return Ok(None);
        }
        let frame = feedback.encode_note_on()?;
        self.last_leds.insert(note, feedback.state);
        Ok(Some(frame))
    }

    pub fn queue_lcd_feedback(&mut self, next: &ScribbleStrip, now_ms: u64) -> Vec<Vec<u8>> {
        if let Some(last_out) = self.last_lcd_sent_ms
            && now_ms.saturating_sub(last_out) < self.policy.lcd_feedback_interval_ms
        {
            return Vec::new();
        }
        let frames = next.encode_diff_sysex(&self.current_lcd);
        if !frames.is_empty() {
            self.current_lcd = next.clone();
            self.last_lcd_sent_ms = Some(now_ms);
        }
        frames
    }
}

#[cfg(test)]
mod tests;
