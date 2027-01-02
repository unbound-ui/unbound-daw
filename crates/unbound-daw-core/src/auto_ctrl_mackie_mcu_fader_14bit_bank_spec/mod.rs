use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MCU_BANK_SIZE: usize = 8;
const MCU_MAX_STRIP_INDEX: u8 = 7;
const MCU_MASTER_CHANNEL: u8 = 8;
const MCU_PITCH_BEND_STATUS_BASE: u8 = 0xE0;
const MCU_NOTE_ON_STATUS: u8 = 0x90;
const MCU_NOTE_OFF_STATUS: u8 = 0x80;
const MCU_TOUCH_NOTE_BASE: u8 = 104;
const MCU_MASTER_TOUCH_NOTE: u8 = 112;
const MCU_FADER_MAX_RAW: u16 = 16383;
const MCU_FADER_UNITY_RAW: u16 = 12288;
const MCU_FADER_MIN_DB: f64 = -72.0;
const MCU_FADER_MAX_DB: f64 = 10.0;
const MCU_FADER_DEFAULT_DEADBAND: u16 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McuFaderError {
    InvalidChannel(u8),
    InvalidRawValue(u16),
    InvalidDataByte(u8),
    InvalidPitchBendStatus(u8),
    InvalidTouchStatus(u8),
    InvalidTouchNote(u8),
    NonFiniteValue,
    InvalidBankSize(usize),
    InvalidStripIndex(u8),
    TrackOutOfRange {
        strip: u8,
        track: usize,
        total_tracks: usize,
    },
    BankIndexOutOfRange {
        bank: usize,
        max_bank: usize,
    },
}

impl fmt::Display for McuFaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MCU 推子通道编号：{ch}，允许范围为 0..=8")
            }
            Self::InvalidRawValue(val) => {
                write!(f, "无效的 14 位推子原始值：{val}，允许范围为 0..=16383")
            }
            Self::InvalidDataByte(byte) => {
                write!(f, "无效的 MIDI 数据字节：{byte}，最高位必须为 0（0..=127）")
            }
            Self::InvalidPitchBendStatus(status) => {
                write!(
                    f,
                    "无效的弯音状态字节：0x{status:02X}，期望范围为 0xE0..=0xE8"
                )
            }
            Self::InvalidTouchStatus(status) => {
                write!(
                    f,
                    "无效的触摸消息状态字节：0x{status:02X}，仅支持 0x80 或 0x90"
                )
            }
            Self::InvalidTouchNote(note) => {
                write!(f, "无效的推子触摸音符编号：{note}，允许范围为 104..=112")
            }
            Self::NonFiniteValue => {
                write!(f, "输入数值不是有效的有限浮点数")
            }
            Self::InvalidBankSize(size) => {
                write!(f, "无效的通道翻页宽度：{size}，MCU 标准宽度必须为 8")
            }
            Self::InvalidStripIndex(strip) => {
                write!(f, "无效的通道条索引：{strip}，允许范围为 0..=7")
            }
            Self::TrackOutOfRange {
                strip,
                track,
                total_tracks,
            } => {
                write!(
                    f,
                    "通道条 {strip} 映射的目标轨号 {track} 超出总轨数 {total_tracks}"
                )
            }
            Self::BankIndexOutOfRange { bank, max_bank } => {
                write!(f, "翻页索引 {bank} 超出最大页号 {max_bank}")
            }
        }
    }
}

impl std::error::Error for McuFaderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuFaderTarget {
    Strip(u8),
    Master,
}

impl McuFaderTarget {
    pub fn from_channel(channel: u8) -> Result<Self, McuFaderError> {
        if channel <= MCU_MAX_STRIP_INDEX {
            Ok(Self::Strip(channel))
        } else if channel == MCU_MASTER_CHANNEL {
            Ok(Self::Master)
        } else {
            Err(McuFaderError::InvalidChannel(channel))
        }
    }

    pub fn channel_index(self) -> u8 {
        match self {
            Self::Strip(index) => index,
            Self::Master => MCU_MASTER_CHANNEL,
        }
    }

    pub fn touch_note(self) -> u8 {
        match self {
            Self::Strip(index) => MCU_TOUCH_NOTE_BASE + index,
            Self::Master => MCU_MASTER_TOUCH_NOTE,
        }
    }

    pub fn from_touch_note(note: u8) -> Result<Self, McuFaderError> {
        if (MCU_TOUCH_NOTE_BASE..=MCU_TOUCH_NOTE_BASE + MCU_MAX_STRIP_INDEX).contains(&note) {
            Ok(Self::Strip(note - MCU_TOUCH_NOTE_BASE))
        } else if note == MCU_MASTER_TOUCH_NOTE {
            Ok(Self::Master)
        } else {
            Err(McuFaderError::InvalidTouchNote(note))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuPitchBendFrame {
    pub target: McuFaderTarget,
    pub raw_value: u16,
}

impl McuPitchBendFrame {
    pub fn new(target: McuFaderTarget, raw_value: u16) -> Result<Self, McuFaderError> {
        if raw_value > MCU_FADER_MAX_RAW {
            return Err(McuFaderError::InvalidRawValue(raw_value));
        }
        Ok(Self { target, raw_value })
    }

    pub fn encode(self) -> [u8; 3] {
        let status = MCU_PITCH_BEND_STATUS_BASE | self.target.channel_index();
        let lsb = (self.raw_value & 0x7F) as u8;
        let msb = ((self.raw_value >> 7) & 0x7F) as u8;
        [status, lsb, msb]
    }

    pub fn decode(bytes: [u8; 3]) -> Result<Self, McuFaderError> {
        let status = bytes[0];
        let lsb = bytes[1];
        let msb = bytes[2];
        let high_nibble = status & 0xF0;
        let channel = status & 0x0F;
        if high_nibble != MCU_PITCH_BEND_STATUS_BASE || channel > MCU_MASTER_CHANNEL {
            return Err(McuFaderError::InvalidPitchBendStatus(status));
        }
        if lsb > 0x7F {
            return Err(McuFaderError::InvalidDataByte(lsb));
        }
        if msb > 0x7F {
            return Err(McuFaderError::InvalidDataByte(msb));
        }
        let target = McuFaderTarget::from_channel(channel)?;
        let raw_value = (u16::from(msb) << 7) | u16::from(lsb);
        Self::new(target, raw_value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McuTouchEvent {
    pub target: McuFaderTarget,
    pub touched: bool,
}

impl McuTouchEvent {
    pub fn encode(self) -> [u8; 3] {
        let note = self.target.touch_note();
        if self.touched {
            [MCU_NOTE_ON_STATUS, note, 127]
        } else {
            [MCU_NOTE_OFF_STATUS, note, 0]
        }
    }

    pub fn decode(bytes: [u8; 3]) -> Result<Self, McuFaderError> {
        let status = bytes[0];
        let note = bytes[1];
        let velocity = bytes[2];
        if note > 0x7F {
            return Err(McuFaderError::InvalidDataByte(note));
        }
        if velocity > 0x7F {
            return Err(McuFaderError::InvalidDataByte(velocity));
        }
        let target = McuFaderTarget::from_touch_note(note)?;
        let touched = match status {
            MCU_NOTE_ON_STATUS => velocity > 0,
            MCU_NOTE_OFF_STATUS => false,
            _ => return Err(McuFaderError::InvalidTouchStatus(status)),
        };
        Ok(Self { target, touched })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct McuFaderCurve;

impl McuFaderCurve {
    pub fn raw_to_normalized(raw: u16) -> Result<f64, McuFaderError> {
        if raw > MCU_FADER_MAX_RAW {
            return Err(McuFaderError::InvalidRawValue(raw));
        }
        Ok(f64::from(raw) / f64::from(MCU_FADER_MAX_RAW))
    }

    pub fn normalized_to_raw(norm: f64) -> Result<u16, McuFaderError> {
        if !norm.is_finite() {
            return Err(McuFaderError::NonFiniteValue);
        }
        let clamped = norm.clamp(0.0, 1.0);
        let scaled = (clamped * f64::from(MCU_FADER_MAX_RAW)).round();
        Ok(scaled as u16)
    }

    pub fn raw_to_db(raw: u16) -> Result<f64, McuFaderError> {
        if raw > MCU_FADER_MAX_RAW {
            return Err(McuFaderError::InvalidRawValue(raw));
        }
        if raw == 0 {
            return Ok(f64::NEG_INFINITY);
        }
        if raw <= 4096 {
            let t = f64::from(raw - 1) / 4095.0;
            return Ok(MCU_FADER_MIN_DB + t * (-24.0 - MCU_FADER_MIN_DB));
        }
        if raw <= 8192 {
            let t = f64::from(raw - 4096) / 4096.0;
            return Ok(-24.0 + t * (-10.0 - (-24.0)));
        }
        if raw <= MCU_FADER_UNITY_RAW {
            let t = f64::from(raw - 8192) / 4096.0;
            return Ok(-10.0 + t * (0.0 - (-10.0)));
        }
        let t = f64::from(raw - MCU_FADER_UNITY_RAW)
            / f64::from(MCU_FADER_MAX_RAW - MCU_FADER_UNITY_RAW);
        Ok(t * MCU_FADER_MAX_DB)
    }

    pub fn db_to_raw(db: f64) -> Result<u16, McuFaderError> {
        if db.is_nan() || db == f64::INFINITY {
            return Err(McuFaderError::NonFiniteValue);
        }
        if db == f64::NEG_INFINITY || db < MCU_FADER_MIN_DB {
            return Ok(0);
        }
        if db >= MCU_FADER_MAX_DB {
            return Ok(MCU_FADER_MAX_RAW);
        }
        let raw_f = if db <= -24.0 {
            let t = (db - MCU_FADER_MIN_DB) / (-24.0 - MCU_FADER_MIN_DB);
            1.0 + t * 4095.0
        } else if db <= -10.0 {
            let t = (db - (-24.0)) / (-10.0 - (-24.0));
            4096.0 + t * 4096.0
        } else if db <= 0.0 {
            let t = (db - (-10.0)) / 10.0;
            8192.0 + t * 4096.0
        } else {
            let t = db / MCU_FADER_MAX_DB;
            f64::from(MCU_FADER_UNITY_RAW) + t * f64::from(MCU_FADER_MAX_RAW - MCU_FADER_UNITY_RAW)
        };
        Ok(raw_f.round().clamp(0.0, f64::from(MCU_FADER_MAX_RAW)) as u16)
    }

    pub fn unity_raw() -> u16 {
        MCU_FADER_UNITY_RAW
    }

    pub fn max_raw() -> u16 {
        MCU_FADER_MAX_RAW
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuBankState {
    bank_size: usize,
    total_tracks: usize,
    offset: usize,
}

impl McuBankState {
    pub fn new(total_tracks: usize) -> Self {
        Self {
            bank_size: MCU_BANK_SIZE,
            total_tracks,
            offset: 0,
        }
    }

    pub fn with_bank_size(total_tracks: usize, bank_size: usize) -> Result<Self, McuFaderError> {
        if bank_size != MCU_BANK_SIZE {
            return Err(McuFaderError::InvalidBankSize(bank_size));
        }
        Ok(Self {
            bank_size,
            total_tracks,
            offset: 0,
        })
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn total_tracks(&self) -> usize {
        self.total_tracks
    }

    pub fn bank_size(&self) -> usize {
        self.bank_size
    }

    pub fn max_offset(&self) -> usize {
        self.total_tracks.saturating_sub(self.bank_size)
    }

    pub fn max_bank_index(&self) -> usize {
        if self.total_tracks == 0 {
            0
        } else {
            (self.total_tracks - 1) / self.bank_size
        }
    }

    pub fn set_total_tracks(&mut self, total_tracks: usize) {
        self.total_tracks = total_tracks;
        let max_off = self.max_offset();
        if self.offset > max_off {
            self.offset = max_off;
        }
    }

    pub fn bank_left(&mut self) -> usize {
        self.offset = self.offset.saturating_sub(self.bank_size);
        self.offset
    }

    pub fn bank_right(&mut self) -> usize {
        let max_off = self.max_offset();
        self.offset = self.offset.saturating_add(self.bank_size).min(max_off);
        self.offset
    }

    pub fn channel_left(&mut self) -> usize {
        self.offset = self.offset.saturating_sub(1);
        self.offset
    }

    pub fn channel_right(&mut self) -> usize {
        let max_off = self.max_offset();
        self.offset = self.offset.saturating_add(1).min(max_off);
        self.offset
    }

    pub fn jump_to_bank(&mut self, bank_index: usize) -> Result<usize, McuFaderError> {
        let max_bank = self.max_bank_index();
        if bank_index > max_bank {
            return Err(McuFaderError::BankIndexOutOfRange {
                bank: bank_index,
                max_bank,
            });
        }
        let target_offset = bank_index
            .saturating_mul(self.bank_size)
            .min(self.max_offset());
        self.offset = target_offset;
        Ok(self.offset)
    }

    pub fn resolve_track(&self, strip: u8) -> Result<usize, McuFaderError> {
        if strip > MCU_MAX_STRIP_INDEX {
            return Err(McuFaderError::InvalidStripIndex(strip));
        }
        let track = self.offset + usize::from(strip);
        if track >= self.total_tracks {
            return Err(McuFaderError::TrackOutOfRange {
                strip,
                track,
                total_tracks: self.total_tracks,
            });
        }
        Ok(track)
    }

    pub fn resolve_strip(&self, track: usize) -> Option<u8> {
        if track < self.offset || track >= self.total_tracks {
            return None;
        }
        let rel = track - self.offset;
        if rel < self.bank_size {
            Some(rel as u8)
        } else {
            None
        }
    }

    pub fn visible_mappings(&self) -> BTreeMap<u8, usize> {
        let mut map = BTreeMap::new();
        for strip in 0..=MCU_MAX_STRIP_INDEX {
            let track = self.offset + usize::from(strip);
            if track < self.total_tracks {
                map.insert(strip, track);
            }
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McuMotorAction {
    Idle,
    SuppressedByTouch {
        pending_raw: u16,
    },
    DriveMotor {
        target: McuFaderTarget,
        raw_value: u16,
        frame: [u8; 3],
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuStripTouchState {
    pub touched: bool,
    pub physical_raw: u16,
    pub pending_motor_raw: Option<u16>,
}

impl McuStripTouchState {
    fn new() -> Self {
        Self {
            touched: false,
            physical_raw: 0,
            pending_motor_raw: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McuTouchFeedbackController {
    deadband: u16,
    strips: BTreeMap<u8, McuStripTouchState>,
    active_touched: BTreeSet<u8>,
}

impl McuTouchFeedbackController {
    pub fn new(deadband: u16) -> Self {
        let mut strips = BTreeMap::new();
        for channel in 0..=MCU_MASTER_CHANNEL {
            strips.insert(channel, McuStripTouchState::new());
        }
        Self {
            deadband,
            strips,
            active_touched: BTreeSet::new(),
        }
    }

    pub fn with_default_deadband() -> Self {
        Self::new(MCU_FADER_DEFAULT_DEADBAND)
    }

    pub fn deadband(&self) -> u16 {
        self.deadband
    }

    pub fn active_touched_channels(&self) -> &BTreeSet<u8> {
        &self.active_touched
    }

    pub fn strip_state(&self, target: McuFaderTarget) -> Option<&McuStripTouchState> {
        self.strips.get(&target.channel_index())
    }

    pub fn handle_touch_event(
        &mut self,
        event: McuTouchEvent,
    ) -> Result<McuMotorAction, McuFaderError> {
        let ch = event.target.channel_index();
        let state = self
            .strips
            .get_mut(&ch)
            .ok_or(McuFaderError::InvalidChannel(ch))?;
        state.touched = event.touched;
        if event.touched {
            self.active_touched.insert(ch);
            Ok(McuMotorAction::Idle)
        } else {
            self.active_touched.remove(&ch);
            if let Some(pending) = state.pending_motor_raw.take() {
                if pending.abs_diff(state.physical_raw) > self.deadband {
                    state.physical_raw = pending;
                    let frame = McuPitchBendFrame::new(event.target, pending)?.encode();
                    return Ok(McuMotorAction::DriveMotor {
                        target: event.target,
                        raw_value: pending,
                        frame,
                    });
                }
            }
            Ok(McuMotorAction::Idle)
        }
    }

    pub fn handle_hardware_fader(
        &mut self,
        frame: McuPitchBendFrame,
    ) -> Result<u16, McuFaderError> {
        let ch = frame.target.channel_index();
        let state = self
            .strips
            .get_mut(&ch)
            .ok_or(McuFaderError::InvalidChannel(ch))?;
        state.physical_raw = frame.raw_value;
        Ok(frame.raw_value)
    }

    pub fn apply_automation_target(
        &mut self,
        target: McuFaderTarget,
        target_raw: u16,
    ) -> Result<McuMotorAction, McuFaderError> {
        if target_raw > MCU_FADER_MAX_RAW {
            return Err(McuFaderError::InvalidRawValue(target_raw));
        }
        let ch = target.channel_index();
        let state = self
            .strips
            .get_mut(&ch)
            .ok_or(McuFaderError::InvalidChannel(ch))?;
        if state.touched {
            state.pending_motor_raw = Some(target_raw);
            return Ok(McuMotorAction::SuppressedByTouch {
                pending_raw: target_raw,
            });
        }
        if target_raw.abs_diff(state.physical_raw) <= self.deadband {
            return Ok(McuMotorAction::Idle);
        }
        state.physical_raw = target_raw;
        let frame = McuPitchBendFrame::new(target, target_raw)?.encode();
        Ok(McuMotorAction::DriveMotor {
            target,
            raw_value: target_raw,
            frame,
        })
    }
}

#[cfg(test)]
mod tests;
