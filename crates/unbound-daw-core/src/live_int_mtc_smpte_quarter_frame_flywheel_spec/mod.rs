use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MTC_QF_STATUS: u8 = 0xF1;
const SYSEX_START: u8 = 0xF0;
const SYSEX_UNIVERSAL_REALTIME: u8 = 0x7F;
const SYSEX_SUB_ID1_MTC: u8 = 0x01;
const SYSEX_SUB_ID2_FULL_FRAME: u8 = 0x01;
const SYSEX_END: u8 = 0xF7;
const SYSEX_FULL_FRAME_LEN: usize = 10;
const ALL_QF_PIECES_MASK: u8 = 0xFF;
const FRAMES_PER_10_MIN_DF: u64 = 17_982;
const FRAMES_PER_MIN_DF: u64 = 1_798;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;
const SECONDS_PER_HOUR: u64 = 3_600;
const DEFAULT_MAX_FLYWHEEL_FRAMES: u32 = 30;
const DEFAULT_LOCK_CONFIRM_CYCLES: u32 = 2;
const DEFAULT_MISMATCH_ALERT_THRESHOLD: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30NonDrop,
}

impl SmpteFrameRate {
    pub fn from_rate_bits(bits: u8) -> Result<Self, MtcSpecError> {
        match bits {
            0b00 => Ok(Self::Fps24),
            0b01 => Ok(Self::Fps25),
            0b10 => Ok(Self::Fps2997Drop),
            0b11 => Ok(Self::Fps30NonDrop),
            _ => Err(MtcSpecError::InvalidRateBits { bits }),
        }
    }

    pub fn rate_bits(self) -> u8 {
        match self {
            Self::Fps24 => 0b00,
            Self::Fps25 => 0b01,
            Self::Fps2997Drop => 0b10,
            Self::Fps30NonDrop => 0b11,
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop => 30,
            Self::Fps30NonDrop => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps24 => HOURS_PER_DAY * SECONDS_PER_HOUR * 24,
            Self::Fps25 => HOURS_PER_DAY * SECONDS_PER_HOUR * 25,
            Self::Fps2997Drop => HOURS_PER_DAY * 6 * FRAMES_PER_10_MIN_DF,
            Self::Fps30NonDrop => HOURS_PER_DAY * SECONDS_PER_HOUR * 30,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps（电影）",
            Self::Fps25 => "25 fps（PAL）",
            Self::Fps2997Drop => "29.97 fps（NTSC 丢帧）",
            Self::Fps30NonDrop => "30 fps（非丢帧）",
        }
    }
}

impl fmt::Display for SmpteFrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcSpecError {
    InvalidQuarterFrameStatus {
        status: u8,
    },
    InvalidQuarterFrameData {
        data: u8,
    },
    InvalidSysExLength {
        actual: usize,
    },
    InvalidSysExHeader,
    InvalidSysExTerminator {
        actual: u8,
    },
    InvalidRateBits {
        bits: u8,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
        max: u8,
    },
    DroppedFrameViolation {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidFlywheelBudget {
        budget: u32,
    },
    InvalidLockConfirmCycles {
        cycles: u32,
    },
    InvalidMismatchThreshold {
        threshold: u32,
    },
    FrameRateMismatch {
        expected: SmpteFrameRate,
        received: SmpteFrameRate,
    },
    FrameIndexOverflow {
        index: u64,
        max: u64,
    },
}

impl MtcSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidQuarterFrameStatus { status } => {
                format!("无效的八分帧状态字节：0x{status:02X}，预期 0xF1")
            }
            Self::InvalidQuarterFrameData { data } => {
                format!("无效的八分帧数据字节：0x{data:02X}，高比特位必须为 0")
            }
            Self::InvalidSysExLength { actual } => {
                format!("无效的全帧 SysEx 长度：{actual}，预期 10 字节")
            }
            Self::InvalidSysExHeader => {
                "无效的全帧 SysEx 头部，预期 F0 7F <device_id> 01 01".to_string()
            }
            Self::InvalidSysExTerminator { actual } => {
                format!("无效的全帧 SysEx 结束字节：0x{actual:02X}，预期 0xF7")
            }
            Self::InvalidRateBits { bits } => {
                format!("无效的 MTC 帧率编码位：{bits}，合法范围为 0..=3")
            }
            Self::InvalidTimecodeField { field, value, max } => {
                format!("时间码字段 {field} 越界：当前值 {value}，上限 {max}")
            }
            Self::DroppedFrameViolation {
                minutes,
                seconds,
                frames,
            } => {
                format!(
                    "29.97DF 丢帧校验失败：非整十分钟时刻 {minutes:02}:{seconds:02};{frames:02} 必须跳过第 0、1 帧"
                )
            }
            Self::InvalidFlywheelBudget { budget } => {
                format!("无效的飞轮续跑帧预算：{budget}，必须大于 0")
            }
            Self::InvalidLockConfirmCycles { cycles } => {
                format!("无效的锁相确认周期数：{cycles}，必须大于 0")
            }
            Self::InvalidMismatchThreshold { threshold } => {
                format!("无效的帧率失配告警阈值：{threshold}，必须大于 0")
            }
            Self::FrameRateMismatch { expected, received } => {
                format!(
                    "帧率失配：预期 {}，收到 {}",
                    expected.label_zh(),
                    received.label_zh()
                )
            }
            Self::FrameIndexOverflow { index, max } => {
                format!("帧索引越界：当前值 {index}，24 小时上限 {max}")
            }
        }
    }
}

impl fmt::Display for MtcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MtcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, MtcSpecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), MtcSpecError> {
        if self.hours >= HOURS_PER_DAY as u8 {
            return Err(MtcSpecError::InvalidTimecodeField {
                field: "小时",
                value: self.hours,
                max: (HOURS_PER_DAY - 1) as u8,
            });
        }
        if self.minutes >= MINUTES_PER_HOUR as u8 {
            return Err(MtcSpecError::InvalidTimecodeField {
                field: "分钟",
                value: self.minutes,
                max: (MINUTES_PER_HOUR - 1) as u8,
            });
        }
        if self.seconds >= SECONDS_PER_MINUTE as u8 {
            return Err(MtcSpecError::InvalidTimecodeField {
                field: "秒",
                value: self.seconds,
                max: (SECONDS_PER_MINUTE - 1) as u8,
            });
        }
        let nominal = self.rate.nominal_fps();
        if self.frames >= nominal {
            return Err(MtcSpecError::InvalidTimecodeField {
                field: "帧",
                value: self.frames,
                max: nominal.saturating_sub(1),
            });
        }
        if self.rate.is_drop_frame()
            && self.minutes % 10 != 0
            && self.seconds == 0
            && self.frames < 2
        {
            return Err(MtcSpecError::DroppedFrameViolation {
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, MtcSpecError> {
        self.validate()?;
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let nominal = u64::from(self.rate.nominal_fps());
        let raw = (h * SECONDS_PER_HOUR + m * SECONDS_PER_MINUTE + s) * nominal + f;
        if self.rate.is_drop_frame() {
            let total_minutes = h * MINUTES_PER_HOUR + m;
            let dropped = 2 * (total_minutes - total_minutes / 10);
            Ok(raw.saturating_sub(dropped))
        } else {
            Ok(raw)
        }
    }

    pub fn from_frame_index(index: u64, rate: SmpteFrameRate) -> Result<Self, MtcSpecError> {
        let day_frames = rate.frames_per_day();
        if index >= day_frames {
            return Err(MtcSpecError::FrameIndexOverflow {
                index,
                max: day_frames.saturating_sub(1),
            });
        }
        let adjusted = if rate.is_drop_frame() {
            let d = index / FRAMES_PER_10_MIN_DF;
            let m = index % FRAMES_PER_10_MIN_DF;
            let extra = if m >= 2 {
                18 * d + 2 * ((m - 2) / FRAMES_PER_MIN_DF)
            } else {
                18 * d
            };
            index.saturating_add(extra)
        } else {
            index
        };
        let nominal = u64::from(rate.nominal_fps());
        let frames = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hours = ((total_minutes / MINUTES_PER_HOUR) % HOURS_PER_DAY) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn advance_frames(&self, delta_frames: u64) -> Result<Self, MtcSpecError> {
        let current = self.to_frame_index()?;
        let day_frames = self.rate.frames_per_day();
        let next = (current + (delta_frames % day_frames)) % day_frames;
        Self::from_frame_index(next, self.rate)
    }

    pub fn format_display(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarterFrameDirection {
    Unknown,
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuarterFrameMessage {
    pub piece_index: u8,
    pub nibble: u8,
}

impl QuarterFrameMessage {
    pub fn parse(status: u8, data: u8) -> Result<Self, MtcSpecError> {
        if status != MTC_QF_STATUS {
            return Err(MtcSpecError::InvalidQuarterFrameStatus { status });
        }
        if (data & 0x80) != 0 {
            return Err(MtcSpecError::InvalidQuarterFrameData { data });
        }
        Ok(Self {
            piece_index: (data >> 4) & 0x07,
            nibble: data & 0x0F,
        })
    }

    pub fn to_bytes(self) -> Result<(u8, u8), MtcSpecError> {
        if self.piece_index > 7 || self.nibble > 0x0F {
            return Err(MtcSpecError::InvalidQuarterFrameData {
                data: ((self.piece_index & 0x0F) << 4) | (self.nibble & 0x0F),
            });
        }
        Ok((MTC_QF_STATUS, (self.piece_index << 4) | self.nibble))
    }
}

pub fn encode_quarter_frame_sequence(tc: &SmpteTimecode) -> Result<[(u8, u8); 8], MtcSpecError> {
    tc.validate()?;
    let pieces = [
        tc.frames & 0x0F,
        (tc.frames >> 4) & 0x01,
        tc.seconds & 0x0F,
        (tc.seconds >> 4) & 0x03,
        tc.minutes & 0x0F,
        (tc.minutes >> 4) & 0x03,
        tc.hours & 0x0F,
        ((tc.rate.rate_bits() & 0x03) << 1) | ((tc.hours >> 4) & 0x01),
    ];
    let mut out = [(MTC_QF_STATUS, 0u8); 8];
    for (idx, nibble) in pieces.iter().enumerate() {
        out[idx] = (MTC_QF_STATUS, ((idx as u8) << 4) | (nibble & 0x0F));
    }
    Ok(out)
}

pub fn parse_full_frame_sysex(bytes: &[u8]) -> Result<(u8, SmpteTimecode), MtcSpecError> {
    if bytes.len() != SYSEX_FULL_FRAME_LEN {
        return Err(MtcSpecError::InvalidSysExLength {
            actual: bytes.len(),
        });
    }
    if bytes[0] != SYSEX_START
        || bytes[1] != SYSEX_UNIVERSAL_REALTIME
        || bytes[3] != SYSEX_SUB_ID1_MTC
        || bytes[4] != SYSEX_SUB_ID2_FULL_FRAME
    {
        return Err(MtcSpecError::InvalidSysExHeader);
    }
    if bytes[9] != SYSEX_END {
        return Err(MtcSpecError::InvalidSysExTerminator { actual: bytes[9] });
    }
    let device_id = bytes[2];
    let hr_rate = bytes[5];
    let rate_bits = (hr_rate >> 5) & 0x03;
    let hours = hr_rate & 0x1F;
    let minutes = bytes[6] & 0x3F;
    let seconds = bytes[7] & 0x3F;
    let frames = bytes[8] & 0x1F;
    let rate = SmpteFrameRate::from_rate_bits(rate_bits)?;
    let tc = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
    Ok((device_id, tc))
}

pub fn encode_full_frame_sysex(
    device_id: u8,
    tc: &SmpteTimecode,
) -> Result<[u8; SYSEX_FULL_FRAME_LEN], MtcSpecError> {
    tc.validate()?;
    let hr_rate = ((tc.rate.rate_bits() & 0x03) << 5) | (tc.hours & 0x1F);
    Ok([
        SYSEX_START,
        SYSEX_UNIVERSAL_REALTIME,
        device_id & 0x7F,
        SYSEX_SUB_ID1_MTC,
        SYSEX_SUB_ID2_FULL_FRAME,
        hr_rate,
        tc.minutes & 0x3F,
        tc.seconds & 0x3F,
        tc.frames & 0x1F,
        SYSEX_END,
    ])
}

#[derive(Debug, Clone)]
pub struct QuarterFrameReassembler {
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece: Option<u8>,
    direction: QuarterFrameDirection,
    out_of_order_count: u64,
    completed_cycles: u64,
}

impl Default for QuarterFrameReassembler {
    fn default() -> Self {
        Self::new()
    }
}

impl QuarterFrameReassembler {
    pub fn new() -> Self {
        Self {
            nibbles: [0u8; 8],
            received_mask: 0,
            last_piece: None,
            direction: QuarterFrameDirection::Unknown,
            out_of_order_count: 0,
            completed_cycles: 0,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0u8; 8];
        self.received_mask = 0;
        self.last_piece = None;
        self.direction = QuarterFrameDirection::Unknown;
    }

    pub fn direction(&self) -> QuarterFrameDirection {
        self.direction
    }

    pub fn out_of_order_count(&self) -> u64 {
        self.out_of_order_count
    }

    pub fn completed_cycles(&self) -> u64 {
        self.completed_cycles
    }

    pub fn push_bytes(
        &mut self,
        status: u8,
        data: u8,
    ) -> Result<Option<SmpteTimecode>, MtcSpecError> {
        let msg = QuarterFrameMessage::parse(status, data)?;
        self.push_message(msg)
    }

    pub fn push_message(
        &mut self,
        msg: QuarterFrameMessage,
    ) -> Result<Option<SmpteTimecode>, MtcSpecError> {
        let idx = msg.piece_index;
        if let Some(prev) = self.last_piece {
            if idx == (prev + 1) % 8 {
                self.direction = QuarterFrameDirection::Forward;
            } else if prev == (idx + 1) % 8 {
                self.direction = QuarterFrameDirection::Reverse;
            } else {
                self.out_of_order_count = self.out_of_order_count.saturating_add(1);
                self.received_mask = 0;
                self.direction = QuarterFrameDirection::Unknown;
            }
        }
        self.nibbles[usize::from(idx)] = msg.nibble & 0x0F;
        self.received_mask |= 1u8 << idx;
        self.last_piece = Some(idx);

        let is_cycle_end = match self.direction {
            QuarterFrameDirection::Forward => idx == 7,
            QuarterFrameDirection::Reverse => idx == 0,
            QuarterFrameDirection::Unknown => false,
        };

        if self.received_mask == ALL_QF_PIECES_MASK && is_cycle_end {
            let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate_bits = (self.nibbles[7] >> 1) & 0x03;
            let rate = SmpteFrameRate::from_rate_bits(rate_bits)?;
            let tc = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
            self.received_mask = 0;
            self.completed_cycles = self.completed_cycles.saturating_add(1);
            return Ok(Some(tc));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncLockState {
    Unlocked,
    Acquiring,
    Locked,
    Flywheeling,
    HoldoverExpired,
}

impl SyncLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获锁相中",
            Self::Locked => "已锁相",
            Self::Flywheeling => "飞轮续跑中",
            Self::HoldoverExpired => "飞轮超时失锁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSeverity {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameRateMismatchAlert {
    pub expected: SmpteFrameRate,
    pub received: SmpteFrameRate,
    pub consecutive_mismatches: u32,
    pub total_mismatches: u64,
    pub severity: AlertSeverity,
}

impl FrameRateMismatchAlert {
    pub fn description_zh(&self) -> String {
        let level = match self.severity {
            AlertSeverity::Warning => "告警",
            AlertSeverity::Critical => "严重告警",
        };
        format!(
            "{level}：预期帧率 {}，收到 {}（连续 {} 次，累计 {} 次）",
            self.expected.label_zh(),
            self.received.label_zh(),
            self.consecutive_mismatches,
            self.total_mismatches
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlywheelConfig {
    pub expected_rate: SmpteFrameRate,
    pub max_flywheel_frames: u32,
    pub lock_confirm_cycles: u32,
    pub mismatch_alert_threshold: u32,
    pub reject_on_rate_mismatch: bool,
}

impl Default for FlywheelConfig {
    fn default() -> Self {
        Self {
            expected_rate: SmpteFrameRate::Fps2997Drop,
            max_flywheel_frames: DEFAULT_MAX_FLYWHEEL_FRAMES,
            lock_confirm_cycles: DEFAULT_LOCK_CONFIRM_CYCLES,
            mismatch_alert_threshold: DEFAULT_MISMATCH_ALERT_THRESHOLD,
            reject_on_rate_mismatch: true,
        }
    }
}

impl FlywheelConfig {
    pub fn validate(&self) -> Result<(), MtcSpecError> {
        if self.max_flywheel_frames == 0 {
            return Err(MtcSpecError::InvalidFlywheelBudget {
                budget: self.max_flywheel_frames,
            });
        }
        if self.lock_confirm_cycles == 0 {
            return Err(MtcSpecError::InvalidLockConfirmCycles {
                cycles: self.lock_confirm_cycles,
            });
        }
        if self.mismatch_alert_threshold == 0 {
            return Err(MtcSpecError::InvalidMismatchThreshold {
                threshold: self.mismatch_alert_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlywheelDiagnostics {
    pub state: SyncLockState,
    pub current_timecode: Option<SmpteTimecode>,
    pub flywheel_frames_used: u32,
    pub flywheel_frames_remaining: u32,
    pub metrics: BTreeMap<String, u64>,
    pub active_alerts: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct MtcFlywheelEngine {
    config: FlywheelConfig,
    reassembler: QuarterFrameReassembler,
    state: SyncLockState,
    current_timecode: Option<SmpteTimecode>,
    confirm_count: u32,
    flywheel_frames_used: u32,
    consecutive_mismatches: u32,
    total_mismatches: u64,
    total_full_frames: u64,
    total_flywheel_events: u64,
    last_mismatch_alert: Option<FrameRateMismatchAlert>,
    active_alerts: BTreeSet<String>,
}

impl MtcFlywheelEngine {
    pub fn new(config: FlywheelConfig) -> Result<Self, MtcSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            reassembler: QuarterFrameReassembler::new(),
            state: SyncLockState::Unlocked,
            current_timecode: None,
            confirm_count: 0,
            flywheel_frames_used: 0,
            consecutive_mismatches: 0,
            total_mismatches: 0,
            total_full_frames: 0,
            total_flywheel_events: 0,
            last_mismatch_alert: None,
            active_alerts: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &FlywheelConfig {
        &self.config
    }

    pub fn state(&self) -> SyncLockState {
        self.state
    }

    pub fn current_timecode(&self) -> Option<SmpteTimecode> {
        self.current_timecode
    }

    pub fn last_mismatch_alert(&self) -> Option<&FrameRateMismatchAlert> {
        self.last_mismatch_alert.as_ref()
    }

    pub fn reset(&mut self) {
        self.reassembler.reset();
        self.state = SyncLockState::Unlocked;
        self.current_timecode = None;
        self.confirm_count = 0;
        self.flywheel_frames_used = 0;
        self.consecutive_mismatches = 0;
        self.total_mismatches = 0;
        self.total_full_frames = 0;
        self.total_flywheel_events = 0;
        self.last_mismatch_alert = None;
        self.active_alerts.clear();
    }

    pub fn ingest_quarter_frame(
        &mut self,
        status: u8,
        data: u8,
    ) -> Result<Option<SmpteTimecode>, MtcSpecError> {
        if let Some(tc) = self.reassembler.push_bytes(status, data)? {
            self.apply_received_timecode(tc)?;
            return Ok(Some(tc));
        }
        Ok(None)
    }

    pub fn ingest_full_frame_sysex(
        &mut self,
        bytes: &[u8],
    ) -> Result<(u8, SmpteTimecode), MtcSpecError> {
        let (device_id, tc) = parse_full_frame_sysex(bytes)?;
        self.total_full_frames = self.total_full_frames.saturating_add(1);
        self.reassembler.reset();
        self.apply_received_timecode(tc)?;
        Ok((device_id, tc))
    }

    pub fn on_tick_missing_signal(
        &mut self,
        elapsed_frames: u32,
    ) -> Result<SyncLockState, MtcSpecError> {
        if elapsed_frames == 0 {
            return Ok(self.state);
        }
        match self.state {
            SyncLockState::Locked | SyncLockState::Flywheeling => {
                let next_used = self.flywheel_frames_used.saturating_add(elapsed_frames);
                if next_used > self.config.max_flywheel_frames {
                    self.flywheel_frames_used = self.config.max_flywheel_frames;
                    self.state = SyncLockState::HoldoverExpired;
                    self.confirm_count = 0;
                    self.active_alerts.insert("FLYWHEEL_EXPIRED".to_string());
                    return Ok(self.state);
                }
                if self.state == SyncLockState::Locked {
                    self.total_flywheel_events = self.total_flywheel_events.saturating_add(1);
                }
                self.flywheel_frames_used = next_used;
                self.state = SyncLockState::Flywheeling;
                self.active_alerts.insert("FLYWHEEL_ACTIVE".to_string());
                if let Some(tc) = self.current_timecode {
                    self.current_timecode = Some(tc.advance_frames(u64::from(elapsed_frames))?);
                }
                Ok(self.state)
            }
            other => Ok(other),
        }
    }

    pub fn diagnostics_snapshot(&self) -> FlywheelDiagnostics {
        let mut metrics = BTreeMap::new();
        metrics.insert(
            "qf_completed_cycles".to_string(),
            self.reassembler.completed_cycles(),
        );
        metrics.insert(
            "qf_out_of_order".to_string(),
            self.reassembler.out_of_order_count(),
        );
        metrics.insert("full_frame_sysex".to_string(), self.total_full_frames);
        metrics.insert("rate_mismatches".to_string(), self.total_mismatches);
        metrics.insert("flywheel_events".to_string(), self.total_flywheel_events);
        FlywheelDiagnostics {
            state: self.state,
            current_timecode: self.current_timecode,
            flywheel_frames_used: self.flywheel_frames_used,
            flywheel_frames_remaining: self
                .config
                .max_flywheel_frames
                .saturating_sub(self.flywheel_frames_used),
            metrics,
            active_alerts: self.active_alerts.clone(),
        }
    }

    fn apply_received_timecode(&mut self, tc: SmpteTimecode) -> Result<(), MtcSpecError> {
        if tc.rate != self.config.expected_rate {
            self.consecutive_mismatches = self.consecutive_mismatches.saturating_add(1);
            self.total_mismatches = self.total_mismatches.saturating_add(1);
            let severity = if self.consecutive_mismatches >= self.config.mismatch_alert_threshold {
                self.active_alerts.insert("FRAME_RATE_MISMATCH".to_string());
                AlertSeverity::Critical
            } else {
                AlertSeverity::Warning
            };
            self.last_mismatch_alert = Some(FrameRateMismatchAlert {
                expected: self.config.expected_rate,
                received: tc.rate,
                consecutive_mismatches: self.consecutive_mismatches,
                total_mismatches: self.total_mismatches,
                severity,
            });
            if self.config.reject_on_rate_mismatch {
                return Err(MtcSpecError::FrameRateMismatch {
                    expected: self.config.expected_rate,
                    received: tc.rate,
                });
            }
        } else {
            self.consecutive_mismatches = 0;
            self.active_alerts.remove("FRAME_RATE_MISMATCH");
        }

        self.current_timecode = Some(tc);
        self.flywheel_frames_used = 0;
        self.active_alerts.remove("FLYWHEEL_ACTIVE");
        self.active_alerts.remove("FLYWHEEL_EXPIRED");
        self.confirm_count = self.confirm_count.saturating_add(1);
        if self.confirm_count >= self.config.lock_confirm_cycles {
            self.state = SyncLockState::Locked;
        } else {
            self.state = SyncLockState::Acquiring;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
