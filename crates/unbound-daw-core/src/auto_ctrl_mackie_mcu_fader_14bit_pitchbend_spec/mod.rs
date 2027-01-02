use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PITCH_BEND_STATUS_BASE: u8 = 0xE0;
const NOTE_OFF_STATUS_CH0: u8 = 0x80;
const NOTE_ON_STATUS_CH0: u8 = 0x90;
const FADER_CHANNEL_COUNT: u8 = 9;
const MASTER_FADER_INDEX: u8 = 8;
const PITCH_BEND_MIN: u16 = 0;
const PITCH_BEND_MAX: u16 = 16383;
const MCU_UNITY_0DB_RAW: u16 = 12288;
const TOUCH_NOTE_BASE: u8 = 0x68;
const TOUCH_NOTE_MASTER: u8 = 0x70;
const TOUCH_PRESSED_VELOCITY: u8 = 0x7F;
const TOUCH_RELEASED_VELOCITY: u8 = 0x00;
const MIN_FINITE_MILLIDB: i32 = -60_000;
const MAX_FINITE_MILLIDB: i32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuFaderError {
    InvalidFaderIndex(u8),
    InvalidMidiDataByte { label: &'static str, value: u8 },
    InvalidRawValue(u16),
    InvalidStatusByte(u8),
    InvalidMessageLength { expected: usize, actual: usize },
    InvalidTouchChannel(u8),
    InvalidTouchNote(u8),
    NonFiniteDb,
    InvalidDbRange { millidb: i32, min: i32, max: i32 },
    InvalidDeadzone(u16),
    InvalidTolerance(u16),
    InvalidTimestampOrder { previous: u64, current: u64 },
    InvalidMotorTimeout(u64),
    DuplicateFaderInSnapshot(u8),
}

impl fmt::Display for McuFaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFaderIndex(idx) => {
                write!(f, "推子通道编号越界: {}，允许范围为 0..=8", idx)
            }
            Self::InvalidMidiDataByte { label, value } => {
                write!(
                    f,
                    "MIDI 数据字节 {} 非法: 0x{:02X}，允许范围为 0x00..=0x7F",
                    label, value
                )
            }
            Self::InvalidRawValue(raw) => {
                write!(f, "14 位弯音原始值越界: {}，允许范围为 0..=16383", raw)
            }
            Self::InvalidStatusByte(status) => {
                write!(f, "MIDI 状态字节非法: 0x{:02X}", status)
            }
            Self::InvalidMessageLength { expected, actual } => {
                write!(
                    f,
                    "MIDI 消息长度错误: 期望 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::InvalidTouchChannel(ch) => {
                write!(f, "触摸感应音符消息通道非法: {}，MCU 固定要求通道 0", ch)
            }
            Self::InvalidTouchNote(note) => {
                write!(
                    f,
                    "触摸感应音符编号越界: 0x{:02X}，允许范围为 0x68..=0x70",
                    note
                )
            }
            Self::NonFiniteDb => write!(f, "分贝值不能为 NaN 或正无穷大"),
            Self::InvalidDbRange { millidb, min, max } => {
                write!(f, "分贝毫值越界: {}，允许范围为 {}..={}", millidb, min, max)
            }
            Self::InvalidDeadzone(dz) => {
                write!(f, "推子死区阈值越界: {}，允许范围为 0..=1024", dz)
            }
            Self::InvalidTolerance(tol) => {
                write!(f, "0dB 吸附容差越界: {}，允许范围为 0..=1024", tol)
            }
            Self::InvalidTimestampOrder { previous, current } => {
                write!(
                    f,
                    "事件时间戳倒退: 上次 {} 微秒，本次 {} 微秒",
                    previous, current
                )
            }
            Self::InvalidMotorTimeout(timeout) => {
                write!(
                    f,
                    "电机回声抑制超时非法: {} 微秒，允许范围为 1..=5000000",
                    timeout
                )
            }
            Self::DuplicateFaderInSnapshot(idx) => {
                write!(f, "推子组快照存在重复通道编号: {}", idx)
            }
        }
    }
}

impl std::error::Error for McuFaderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaderChannel {
    index: u8,
}

impl FaderChannel {
    pub fn new(index: u8) -> Result<Self, McuFaderError> {
        if index >= FADER_CHANNEL_COUNT {
            return Err(McuFaderError::InvalidFaderIndex(index));
        }
        Ok(Self { index })
    }

    pub fn index(self) -> u8 {
        self.index
    }

    pub fn is_master(self) -> bool {
        self.index == MASTER_FADER_INDEX
    }

    pub fn pitch_bend_status(self) -> u8 {
        PITCH_BEND_STATUS_BASE | self.index
    }

    pub fn touch_note(self) -> u8 {
        TOUCH_NOTE_BASE + self.index
    }

    pub fn from_pitch_bend_status(status: u8) -> Result<Self, McuFaderError> {
        if status & 0xF0 != PITCH_BEND_STATUS_BASE {
            return Err(McuFaderError::InvalidStatusByte(status));
        }
        Self::new(status & 0x0F)
    }

    pub fn from_touch_note(note: u8) -> Result<Self, McuFaderError> {
        if !(TOUCH_NOTE_BASE..=TOUCH_NOTE_MASTER).contains(&note) {
            return Err(McuFaderError::InvalidTouchNote(note));
        }
        Self::new(note - TOUCH_NOTE_BASE)
    }

    pub fn all_channels() -> Vec<Self> {
        (0..FADER_CHANNEL_COUNT)
            .map(|index| Self { index })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBend14 {
    raw: u16,
}

impl PitchBend14 {
    pub fn new(raw: u16) -> Result<Self, McuFaderError> {
        if raw > PITCH_BEND_MAX {
            return Err(McuFaderError::InvalidRawValue(raw));
        }
        Ok(Self { raw })
    }

    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, McuFaderError> {
        if lsb > 0x7F {
            return Err(McuFaderError::InvalidMidiDataByte {
                label: "LSB",
                value: lsb,
            });
        }
        if msb > 0x7F {
            return Err(McuFaderError::InvalidMidiDataByte {
                label: "MSB",
                value: msb,
            });
        }
        let raw = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self { raw })
    }

    pub fn lsb(self) -> u8 {
        (self.raw & 0x7F) as u8
    }

    pub fn msb(self) -> u8 {
        ((self.raw >> 7) & 0x7F) as u8
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn as_normalized_f64(self) -> f64 {
        f64::from(self.raw) / f64::from(PITCH_BEND_MAX)
    }

    pub fn abs_diff(self, other: Self) -> u16 {
        self.raw.abs_diff(other.raw)
    }

    pub fn minimum() -> Self {
        Self {
            raw: PITCH_BEND_MIN,
        }
    }

    pub fn unity_0db() -> Self {
        Self {
            raw: MCU_UNITY_0DB_RAW,
        }
    }

    pub fn maximum() -> Self {
        Self {
            raw: PITCH_BEND_MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuFaderMessage {
    pub channel: FaderChannel,
    pub value: PitchBend14,
}

impl McuFaderMessage {
    pub fn encode(self) -> [u8; 3] {
        [
            self.channel.pitch_bend_status(),
            self.value.lsb(),
            self.value.msb(),
        ]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, McuFaderError> {
        if bytes.len() != 3 {
            return Err(McuFaderError::InvalidMessageLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let channel = FaderChannel::from_pitch_bend_status(bytes[0])?;
        let value = PitchBend14::from_lsb_msb(bytes[1], bytes[2])?;
        Ok(Self { channel, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleAnchor {
    pub raw: u16,
    pub millidb: Option<i32>,
    pub label: &'static str,
}

pub fn standard_anchors() -> Vec<ScaleAnchor> {
    vec![
        ScaleAnchor {
            raw: 0,
            millidb: None,
            label: "-inf dB",
        },
        ScaleAnchor {
            raw: 1600,
            millidb: Some(-60_000),
            label: "-60 dB",
        },
        ScaleAnchor {
            raw: 3072,
            millidb: Some(-40_000),
            label: "-40 dB",
        },
        ScaleAnchor {
            raw: 4608,
            millidb: Some(-30_000),
            label: "-30 dB",
        },
        ScaleAnchor {
            raw: 6656,
            millidb: Some(-20_000),
            label: "-20 dB",
        },
        ScaleAnchor {
            raw: 9216,
            millidb: Some(-10_000),
            label: "-10 dB",
        },
        ScaleAnchor {
            raw: 11008,
            millidb: Some(-5_000),
            label: "-5 dB",
        },
        ScaleAnchor {
            raw: MCU_UNITY_0DB_RAW,
            millidb: Some(0),
            label: "0 dB",
        },
        ScaleAnchor {
            raw: 13824,
            millidb: Some(5_000),
            label: "+5 dB",
        },
        ScaleAnchor {
            raw: PITCH_BEND_MAX,
            millidb: Some(10_000),
            label: "+10 dB",
        },
    ]
}

pub fn raw_to_millidb(value: PitchBend14) -> Option<i32> {
    let raw = value.raw();
    if raw == 0 {
        return None;
    }
    let anchors = standard_anchors();
    if raw <= anchors[1].raw {
        return Some(MIN_FINITE_MILLIDB);
    }
    for pair in anchors[1..].windows(2) {
        let low = pair[0];
        let high = pair[1];
        if let (Some(low_db), Some(high_db)) = (low.millidb, high.millidb)
            && raw <= high.raw
        {
            let span_raw = i64::from(high.raw - low.raw);
            let offset_raw = i64::from(raw - low.raw);
            let span_db = i64::from(high_db - low_db);
            let interp = i64::from(low_db) + (offset_raw * span_db + span_raw / 2) / span_raw;
            return Some(interp as i32);
        }
    }
    Some(MAX_FINITE_MILLIDB)
}

pub fn millidb_to_raw(millidb: Option<i32>) -> Result<PitchBend14, McuFaderError> {
    let target = match millidb {
        None => return Ok(PitchBend14::minimum()),
        Some(v) => v,
    };
    if !(MIN_FINITE_MILLIDB..=MAX_FINITE_MILLIDB).contains(&target) {
        return Err(McuFaderError::InvalidDbRange {
            millidb: target,
            min: MIN_FINITE_MILLIDB,
            max: MAX_FINITE_MILLIDB,
        });
    }
    let anchors = standard_anchors();
    for pair in anchors[1..].windows(2) {
        let low = pair[0];
        let high = pair[1];
        if let (Some(low_db), Some(high_db)) = (low.millidb, high.millidb)
            && target <= high_db
        {
            let span_db = i64::from(high_db - low_db);
            let offset_db = i64::from(target - low_db);
            let span_raw = i64::from(high.raw - low.raw);
            let raw = i64::from(low.raw) + (offset_db * span_raw + span_db / 2) / span_db;
            return PitchBend14::new(raw as u16);
        }
    }
    Ok(PitchBend14::maximum())
}

pub fn raw_to_db(value: PitchBend14) -> f64 {
    match raw_to_millidb(value) {
        None => f64::NEG_INFINITY,
        Some(mdb) => f64::from(mdb) / 1000.0,
    }
}

pub fn db_to_raw(db: f64) -> Result<PitchBend14, McuFaderError> {
    if db.is_nan() || (db.is_infinite() && db.is_sign_positive()) {
        return Err(McuFaderError::NonFiniteDb);
    }
    if db.is_infinite() && db.is_sign_negative() {
        return Ok(PitchBend14::minimum());
    }
    let scaled = (db * 1000.0).round();
    if scaled < f64::from(MIN_FINITE_MILLIDB) || scaled > f64::from(MAX_FINITE_MILLIDB) {
        let bounded = scaled.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        return Err(McuFaderError::InvalidDbRange {
            millidb: bounded,
            min: MIN_FINITE_MILLIDB,
            max: MAX_FINITE_MILLIDB,
        });
    }
    millidb_to_raw(Some(scaled as i32))
}

pub fn is_near_unity_0db(value: PitchBend14, tolerance: u16) -> Result<bool, McuFaderError> {
    if tolerance > 1024 {
        return Err(McuFaderError::InvalidTolerance(tolerance));
    }
    Ok(value.abs_diff(PitchBend14::unity_0db()) <= tolerance)
}

pub fn snap_to_unity_0db(value: PitchBend14, tolerance: u16) -> Result<PitchBend14, McuFaderError> {
    if is_near_unity_0db(value, tolerance)? {
        Ok(PitchBend14::unity_0db())
    } else {
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchState {
    Released,
    Touched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderTouchEvent {
    pub channel: FaderChannel,
    pub state: TouchState,
    pub velocity: u8,
    pub timestamp_us: u64,
}

impl FaderTouchEvent {
    pub fn pressed(channel: FaderChannel, timestamp_us: u64) -> Self {
        Self {
            channel,
            state: TouchState::Touched,
            velocity: TOUCH_PRESSED_VELOCITY,
            timestamp_us,
        }
    }

    pub fn released(channel: FaderChannel, timestamp_us: u64) -> Self {
        Self {
            channel,
            state: TouchState::Released,
            velocity: TOUCH_RELEASED_VELOCITY,
            timestamp_us,
        }
    }

    pub fn encode_note_on(self) -> [u8; 3] {
        let vel = match self.state {
            TouchState::Touched => {
                if self.velocity == 0 {
                    TOUCH_PRESSED_VELOCITY
                } else {
                    self.velocity & 0x7F
                }
            }
            TouchState::Released => TOUCH_RELEASED_VELOCITY,
        };
        [NOTE_ON_STATUS_CH0, self.channel.touch_note(), vel]
    }

    pub fn encode_note_off(self) -> [u8; 3] {
        [
            NOTE_OFF_STATUS_CH0,
            self.channel.touch_note(),
            TOUCH_RELEASED_VELOCITY,
        ]
    }

    pub fn decode_midi(bytes: &[u8], timestamp_us: u64) -> Result<Self, McuFaderError> {
        if bytes.len() != 3 {
            return Err(McuFaderError::InvalidMessageLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let status = bytes[0];
        let kind = status & 0xF0;
        let midi_channel = status & 0x0F;
        if kind != NOTE_ON_STATUS_CH0 && kind != NOTE_OFF_STATUS_CH0 {
            return Err(McuFaderError::InvalidStatusByte(status));
        }
        if midi_channel != 0 {
            return Err(McuFaderError::InvalidTouchChannel(midi_channel));
        }
        let note = bytes[1];
        if note > 0x7F {
            return Err(McuFaderError::InvalidMidiDataByte {
                label: "Note",
                value: note,
            });
        }
        let velocity = bytes[2];
        if velocity > 0x7F {
            return Err(McuFaderError::InvalidMidiDataByte {
                label: "Velocity",
                value: velocity,
            });
        }
        let channel = FaderChannel::from_touch_note(note)?;
        let state = if kind == NOTE_ON_STATUS_CH0 && velocity > 0 {
            TouchState::Touched
        } else {
            TouchState::Released
        };
        Ok(Self {
            channel,
            state,
            velocity,
            timestamp_us,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchFeedbackDecision {
    SendToMotor {
        channel: FaderChannel,
        target: PitchBend14,
    },
    SuppressWhileTouched {
        channel: FaderChannel,
        deferred_target: PitchBend14,
    },
    SkipWithinDeadzone {
        channel: FaderChannel,
        current: PitchBend14,
        target: PitchBend14,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderBankPolicy {
    pub deadzone_raw: u16,
    pub unity_snap_tolerance: u16,
    pub motor_echo_timeout_us: u64,
}

impl FaderBankPolicy {
    pub fn default_policy() -> Self {
        Self {
            deadzone_raw: 16,
            unity_snap_tolerance: 48,
            motor_echo_timeout_us: 150_000,
        }
    }

    pub fn validate(self) -> Result<(), McuFaderError> {
        if self.deadzone_raw > 1024 {
            return Err(McuFaderError::InvalidDeadzone(self.deadzone_raw));
        }
        if self.unity_snap_tolerance > 1024 {
            return Err(McuFaderError::InvalidTolerance(self.unity_snap_tolerance));
        }
        if self.motor_echo_timeout_us == 0 || self.motor_echo_timeout_us > 5_000_000 {
            return Err(McuFaderError::InvalidMotorTimeout(
                self.motor_echo_timeout_us,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderChannelSnapshot {
    pub channel: FaderChannel,
    pub position: PitchBend14,
    pub touch: TouchState,
    pub pending_automation: Option<PitchBend14>,
    pub last_event_us: u64,
    pub motor_update_count: u64,
    pub suppressed_count: u64,
}

#[derive(Debug, Clone)]
pub struct McuFaderBankState {
    policy: FaderBankPolicy,
    channels: BTreeMap<u8, FaderChannelSnapshot>,
    touched: BTreeSet<u8>,
}

impl McuFaderBankState {
    pub fn new(policy: FaderBankPolicy) -> Result<Self, McuFaderError> {
        policy.validate()?;
        let mut channels = BTreeMap::new();
        for ch in FaderChannel::all_channels() {
            channels.insert(
                ch.index(),
                FaderChannelSnapshot {
                    channel: ch,
                    position: PitchBend14::unity_0db(),
                    touch: TouchState::Released,
                    pending_automation: None,
                    last_event_us: 0,
                    motor_update_count: 0,
                    suppressed_count: 0,
                },
            );
        }
        Ok(Self {
            policy,
            channels,
            touched: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> FaderBankPolicy {
        self.policy
    }

    pub fn touched_channels(&self) -> &BTreeSet<u8> {
        &self.touched
    }

    pub fn snapshot(&self, channel: FaderChannel) -> Option<&FaderChannelSnapshot> {
        self.channels.get(&channel.index())
    }

    pub fn all_snapshots(&self) -> Vec<FaderChannelSnapshot> {
        self.channels.values().copied().collect()
    }

    pub fn apply_touch(
        &mut self,
        event: FaderTouchEvent,
    ) -> Result<Option<PitchBend14>, McuFaderError> {
        let idx = event.channel.index();
        let entry = self
            .channels
            .get_mut(&idx)
            .ok_or(McuFaderError::InvalidFaderIndex(idx))?;
        if event.timestamp_us < entry.last_event_us {
            return Err(McuFaderError::InvalidTimestampOrder {
                previous: entry.last_event_us,
                current: event.timestamp_us,
            });
        }
        entry.last_event_us = event.timestamp_us;
        entry.touch = event.state;
        match event.state {
            TouchState::Touched => {
                self.touched.insert(idx);
                Ok(None)
            }
            TouchState::Released => {
                self.touched.remove(&idx);
                Ok(entry.pending_automation.take())
            }
        }
    }

    pub fn apply_hardware_fader(
        &mut self,
        message: McuFaderMessage,
        timestamp_us: u64,
    ) -> Result<PitchBend14, McuFaderError> {
        let idx = message.channel.index();
        let entry = self
            .channels
            .get_mut(&idx)
            .ok_or(McuFaderError::InvalidFaderIndex(idx))?;
        if timestamp_us < entry.last_event_us {
            return Err(McuFaderError::InvalidTimestampOrder {
                previous: entry.last_event_us,
                current: timestamp_us,
            });
        }
        let snapped = snap_to_unity_0db(message.value, self.policy.unity_snap_tolerance)?;
        entry.last_event_us = timestamp_us;
        entry.position = snapped;
        if entry.touch == TouchState::Touched {
            entry.pending_automation = None;
        }
        Ok(snapped)
    }

    pub fn plan_automation_feedback(
        &mut self,
        channel: FaderChannel,
        target: PitchBend14,
        timestamp_us: u64,
    ) -> Result<TouchFeedbackDecision, McuFaderError> {
        let idx = channel.index();
        let entry = self
            .channels
            .get_mut(&idx)
            .ok_or(McuFaderError::InvalidFaderIndex(idx))?;
        if timestamp_us < entry.last_event_us {
            return Err(McuFaderError::InvalidTimestampOrder {
                previous: entry.last_event_us,
                current: timestamp_us,
            });
        }
        entry.last_event_us = timestamp_us;
        if entry.touch == TouchState::Touched {
            entry.pending_automation = Some(target);
            entry.suppressed_count += 1;
            return Ok(TouchFeedbackDecision::SuppressWhileTouched {
                channel,
                deferred_target: target,
            });
        }
        let current = entry.position;
        if current.abs_diff(target) <= self.policy.deadzone_raw {
            return Ok(TouchFeedbackDecision::SkipWithinDeadzone {
                channel,
                current,
                target,
            });
        }
        entry.position = target;
        entry.motor_update_count += 1;
        Ok(TouchFeedbackDecision::SendToMotor { channel, target })
    }
}

pub fn validate_snapshot_uniqueness(entries: &[FaderChannelSnapshot]) -> Result<(), McuFaderError> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let idx = entry.channel.index();
        if !seen.insert(idx) {
            return Err(McuFaderError::DuplicateFaderInSnapshot(idx));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
