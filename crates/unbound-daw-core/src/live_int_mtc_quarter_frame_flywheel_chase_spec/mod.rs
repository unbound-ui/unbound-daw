use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const SPEC_MAGIC: &str = "LIVE_INT_MTC_FLYWHEEL_CHASE_SPEC_V1";
const SPEC_VERSION: u32 = 1;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MTC_QF_STATUS: u8 = 0xF1;
const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const SYSEX_UNIVERSAL_RT: u8 = 0x7F;
const SYSEX_MTC_SUB_ID1: u8 = 0x01;
const SYSEX_MTC_FULL_FRAME_SUB_ID2: u8 = 0x01;
const SECONDS_PER_DAY_24H: i64 = 86_400;
const MICROSECONDS_PER_SECOND: f64 = 1_000_000.0;
const MAX_TRANSITION_LOG: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcError {
    InvalidStatusByte {
        found: u8,
    },
    InvalidDataByte {
        found: u8,
    },
    InvalidPieceIndex {
        found: u8,
    },
    InvalidNibbleValue {
        found: u8,
    },
    InvalidFrameRateCode {
        code: u8,
    },
    InvalidTimecodeField {
        field: &'static str,
        value: u8,
        max: u8,
    },
    InvalidDropFrameTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidSysexLength {
        found: usize,
    },
    InvalidSysexHeader {
        reason: &'static str,
    },
    InvalidSysexTerminator {
        found: u8,
    },
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    ClockRegressed {
        previous_us: u64,
        current_us: u64,
    },
    NumericOverflow {
        context: &'static str,
    },
    ReverseChaseDisabled,
    EmptyInput {
        context: &'static str,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for MtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStatusByte { found } => {
                write!(
                    f,
                    "非法 MIDI 时间码四分之一帧状态字节：期望 0xF1，实际 0x{found:02X}"
                )
            }
            Self::InvalidDataByte { found } => {
                write!(f, "非法 MIDI 数据字节：最高位必须为 0，实际 0x{found:02X}")
            }
            Self::InvalidPieceIndex { found } => {
                write!(f, "非法四分之一帧片索引：允许范围 0..=7，实际 {found}")
            }
            Self::InvalidNibbleValue { found } => {
                write!(f, "非法半字节数值：允许范围 0..=15，实际 {found}")
            }
            Self::InvalidFrameRateCode { code } => {
                write!(f, "非法 MTC 帧率编码：允许范围 0..=3，实际 {code}")
            }
            Self::InvalidTimecodeField { field, value, max } => {
                write!(
                    f,
                    "时间码字段「{field}」越界：允许范围 0..={max}，实际 {value}"
                )
            }
            Self::InvalidDropFrameTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "非法 29.97 丢帧时间码：{hours:02}:{minutes:02}:{seconds:02};{frames:02}（非整十分钟的 00/01 帧必须跳过）"
                )
            }
            Self::InvalidSysexLength { found } => {
                write!(
                    f,
                    "完整帧 SysEx 报文长度错误：期望 10 字节，实际 {found} 字节"
                )
            }
            Self::InvalidSysexHeader { reason } => {
                write!(f, "完整帧 SysEx 报文头非法：{reason}")
            }
            Self::InvalidSysexTerminator { found } => {
                write!(
                    f,
                    "完整帧 SysEx 结束字节错误：期望 0xF7，实际 0x{found:02X}"
                )
            }
            Self::InvalidConfig { field, detail } => {
                write!(f, "追随锁定配置项「{field}」无效：{detail}")
            }
            Self::ClockRegressed {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "单调时钟发生回退：上一时刻 {previous_us} 微秒，当前时刻 {current_us} 微秒"
                )
            }
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::ReverseChaseDisabled => {
                write!(f, "当前配置禁止反向 MTC 追随锁定")
            }
            Self::EmptyInput { context } => {
                write!(f, "输入数据为空：{context}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 0x{expected:016X}，实际 0x{actual:016X}"
                )
            }
        }
    }
}

impl Error for MtcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MtcFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30NonDrop,
}

impl MtcFrameRate {
    pub fn from_code(code: u8) -> Result<Self, MtcError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Drop),
            3 => Ok(Self::Fps30NonDrop),
            other => Err(MtcError::InvalidFrameRateCode { code: other }),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Drop => 2,
            Self::Fps30NonDrop => 3,
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30NonDrop => 30,
        }
    }

    pub fn exact_fps_f64(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop => 30_000.0 / 1_001.0,
            Self::Fps30NonDrop => 30.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn frame_duration_us(self) -> f64 {
        MICROSECONDS_PER_SECOND / self.exact_fps_f64()
    }

    pub fn quarter_frame_duration_us(self) -> f64 {
        self.frame_duration_us() / 4.0
    }

    pub fn total_frames_per_day(self) -> i64 {
        match self {
            Self::Fps24 => SECONDS_PER_DAY_24H * 24,
            Self::Fps25 => SECONDS_PER_DAY_24H * 25,
            Self::Fps2997Drop => 24 * (60 * 30 * 60 - 2 * 54),
            Self::Fps30NonDrop => SECONDS_PER_DAY_24H * 30,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps（电影）",
            Self::Fps25 => "25 fps（PAL 广播）",
            Self::Fps2997Drop => "29.97 fps 丢帧（NTSC DF）",
            Self::Fps30NonDrop => "30 fps 非丢帧（NDF）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: MtcFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: MtcFrameRate,
    ) -> Result<Self, MtcError> {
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

    pub fn zero(rate: MtcFrameRate) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            rate,
        }
    }

    pub fn validate(self) -> Result<(), MtcError> {
        if self.hours > 23 {
            return Err(MtcError::InvalidTimecodeField {
                field: "小时",
                value: self.hours,
                max: 23,
            });
        }
        if self.minutes > 59 {
            return Err(MtcError::InvalidTimecodeField {
                field: "分钟",
                value: self.minutes,
                max: 59,
            });
        }
        if self.seconds > 59 {
            return Err(MtcError::InvalidTimecodeField {
                field: "秒",
                value: self.seconds,
                max: 59,
            });
        }
        let max_frame = self.rate.nominal_fps().saturating_sub(1);
        if self.frames > max_frame {
            return Err(MtcError::InvalidTimecodeField {
                field: "帧",
                value: self.frames,
                max: max_frame,
            });
        }
        if self.rate.is_drop_frame()
            && self.minutes % 10 != 0
            && self.seconds == 0
            && (self.frames == 0 || self.frames == 1)
        {
            return Err(MtcError::InvalidDropFrameTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(self) -> Result<i64, MtcError> {
        self.validate()?;
        let fps = i64::from(self.rate.nominal_fps());
        let h = i64::from(self.hours);
        let m = i64::from(self.minutes);
        let s = i64::from(self.seconds);
        let f = i64::from(self.frames);
        let total_minutes = h * 60 + m;
        let base = ((h * 3600) + (m * 60) + s) * fps + f;
        if self.rate.is_drop_frame() {
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(base - dropped)
        } else {
            Ok(base)
        }
    }

    pub fn from_total_frames(total_frames: i64, rate: MtcFrameRate) -> Result<Self, MtcError> {
        let day_frames = rate.total_frames_per_day();
        let wrapped = total_frames.rem_euclid(day_frames);
        if !rate.is_drop_frame() {
            let fps = i64::from(rate.nominal_fps());
            let frames = (wrapped % fps) as u8;
            let total_seconds = wrapped / fps;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = ((total_minutes / 60) % 24) as u8;
            return Self::new(hours, minutes, seconds, frames, rate);
        }
        let frames_per_10_min: i64 = 17_982;
        let frames_per_min_after_zero: i64 = 1_798;
        let d = wrapped / frames_per_10_min;
        let m = wrapped % frames_per_10_min;
        let adjusted = if m < 2 {
            wrapped + 18 * d
        } else {
            wrapped + 18 * d + 2 * ((m - 2) / frames_per_min_after_zero)
        };
        let fps: i64 = 30;
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn to_microseconds(self) -> Result<i64, MtcError> {
        let frames = self.to_total_frames()?;
        let us = (frames as f64) * self.rate.frame_duration_us();
        if !us.is_finite() {
            return Err(MtcError::NumericOverflow {
                context: "时间码转换为微秒",
            });
        }
        Ok(us.round() as i64)
    }

    pub fn from_microseconds(us: i64, rate: MtcFrameRate) -> Result<Self, MtcError> {
        let frames = ((us as f64) / rate.frame_duration_us()).round();
        if !frames.is_finite() {
            return Err(MtcError::NumericOverflow {
                context: "微秒转换为时间码",
            });
        }
        Self::from_total_frames(frames as i64, rate)
    }

    pub fn advance_frames(self, delta: i64) -> Result<Self, MtcError> {
        let current = self.to_total_frames()?;
        let next = current
            .checked_add(delta)
            .ok_or(MtcError::NumericOverflow {
                context: "时间码帧偏移计算",
            })?;
        Self::from_total_frames(next, self.rate)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuarterFrameMessage {
    pub piece_index: u8,
    pub nibble: u8,
    pub timestamp_us: u64,
}

impl QuarterFrameMessage {
    pub fn new(piece_index: u8, nibble: u8, timestamp_us: u64) -> Result<Self, MtcError> {
        if piece_index > 7 {
            return Err(MtcError::InvalidPieceIndex { found: piece_index });
        }
        if nibble > 0x0F {
            return Err(MtcError::InvalidNibbleValue { found: nibble });
        }
        Ok(Self {
            piece_index,
            nibble,
            timestamp_us,
        })
    }

    pub fn to_data_byte(self) -> Result<u8, MtcError> {
        if self.piece_index > 7 {
            return Err(MtcError::InvalidPieceIndex {
                found: self.piece_index,
            });
        }
        if self.nibble > 0x0F {
            return Err(MtcError::InvalidNibbleValue { found: self.nibble });
        }
        Ok((self.piece_index << 4) | (self.nibble & 0x0F))
    }
}

pub fn parse_quarter_frame_bytes(
    status: u8,
    data: u8,
    timestamp_us: u64,
) -> Result<QuarterFrameMessage, MtcError> {
    if status != MTC_QF_STATUS {
        return Err(MtcError::InvalidStatusByte { found: status });
    }
    if data & 0x80 != 0 {
        return Err(MtcError::InvalidDataByte { found: data });
    }
    let piece_index = (data >> 4) & 0x07;
    let nibble = data & 0x0F;
    QuarterFrameMessage::new(piece_index, nibble, timestamp_us)
}

pub fn encode_quarter_frame_bytes(msg: QuarterFrameMessage) -> Result<[u8; 2], MtcError> {
    Ok([MTC_QF_STATUS, msg.to_data_byte()?])
}

pub fn encode_timecode_to_quarter_frames(
    tc: SmpteTimecode,
    base_timestamp_us: u64,
    direction: ChaseDirection,
) -> Result<[QuarterFrameMessage; 8], MtcError> {
    tc.validate()?;
    let rate_code = tc.rate.code();
    let nibbles: [u8; 8] = [
        tc.frames & 0x0F,
        (tc.frames >> 4) & 0x01,
        tc.seconds & 0x0F,
        (tc.seconds >> 4) & 0x03,
        tc.minutes & 0x0F,
        (tc.minutes >> 4) & 0x03,
        tc.hours & 0x0F,
        ((rate_code & 0x03) << 1) | ((tc.hours >> 4) & 0x01),
    ];
    let step_us = tc.rate.quarter_frame_duration_us().round() as u64;
    let mut out = [QuarterFrameMessage {
        piece_index: 0,
        nibble: 0,
        timestamp_us: 0,
    }; 8];
    if matches!(direction, ChaseDirection::Reverse) {
        for (slot, piece) in (0u8..8).rev().enumerate() {
            let ts = base_timestamp_us.saturating_add((slot as u64).saturating_mul(step_us));
            out[slot] = QuarterFrameMessage::new(piece, nibbles[piece as usize], ts)?;
        }
    } else {
        for piece in 0u8..8 {
            let ts = base_timestamp_us.saturating_add((piece as u64).saturating_mul(step_us));
            out[piece as usize] = QuarterFrameMessage::new(piece, nibbles[piece as usize], ts)?;
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullFrameSysex {
    pub device_id: u8,
    pub timecode: SmpteTimecode,
    pub timestamp_us: u64,
}

pub fn parse_full_frame_sysex(bytes: &[u8], timestamp_us: u64) -> Result<FullFrameSysex, MtcError> {
    if bytes.len() != 10 {
        return Err(MtcError::InvalidSysexLength { found: bytes.len() });
    }
    if bytes[0] != SYSEX_START {
        return Err(MtcError::InvalidSysexHeader {
            reason: "起始字节不是 0xF0",
        });
    }
    if bytes[1] != SYSEX_UNIVERSAL_RT {
        return Err(MtcError::InvalidSysexHeader {
            reason: "非实时通用 SysEx 标识（期望 0x7F）",
        });
    }
    if bytes[3] != SYSEX_MTC_SUB_ID1 || bytes[4] != SYSEX_MTC_FULL_FRAME_SUB_ID2 {
        return Err(MtcError::InvalidSysexHeader {
            reason: "子标识不是 MTC 完整帧（期望 0x01 0x01）",
        });
    }
    if bytes[9] != SYSEX_END {
        return Err(MtcError::InvalidSysexTerminator { found: bytes[9] });
    }
    let hr_byte = bytes[5];
    let rate = MtcFrameRate::from_code((hr_byte >> 5) & 0x03)?;
    let hours = hr_byte & 0x1F;
    let minutes = bytes[6] & 0x3F;
    let seconds = bytes[7] & 0x3F;
    let frames = bytes[8] & 0x1F;
    let timecode = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
    Ok(FullFrameSysex {
        device_id: bytes[2],
        timecode,
        timestamp_us,
    })
}

pub fn encode_full_frame_sysex(ff: FullFrameSysex) -> Result<[u8; 10], MtcError> {
    ff.timecode.validate()?;
    let hr_byte = ((ff.timecode.rate.code() & 0x03) << 5) | (ff.timecode.hours & 0x1F);
    Ok([
        SYSEX_START,
        SYSEX_UNIVERSAL_RT,
        ff.device_id & 0x7F,
        SYSEX_MTC_SUB_ID1,
        SYSEX_MTC_FULL_FRAME_SUB_ID2,
        hr_byte,
        ff.timecode.minutes & 0x3F,
        ff.timecode.seconds & 0x3F,
        ff.timecode.frames & 0x1F,
        SYSEX_END,
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChaseDirection {
    Forward,
    Reverse,
    Unknown,
}

impl ChaseDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向播放",
            Self::Reverse => "反向倒放",
            Self::Unknown => "未知方向",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReassembledFrame {
    pub timecode: SmpteTimecode,
    pub direction: ChaseDirection,
    pub timestamp_us: u64,
    pub window_span_us: u64,
    pub measured_rate_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssemblerStats {
    pub total_pieces_received: u64,
    pub completed_frames: u64,
    pub dropped_pieces: u64,
    pub out_of_order_pieces: u64,
    pub duplicate_pieces: u64,
    pub invalid_frames_rejected: u64,
    pub rate_changes: u64,
    pub full_frame_resyncs: u64,
}

#[derive(Debug, Clone)]
pub struct QuarterFrameAssembler {
    nibbles: [Option<u8>; 8],
    received_mask: u8,
    window_start_us: Option<u64>,
    last_piece_index: Option<u8>,
    last_piece_timestamp_us: Option<u64>,
    direction: ChaseDirection,
    last_rate: Option<MtcFrameRate>,
    compensate_two_frame_window: bool,
    stats: AssemblerStats,
}

impl QuarterFrameAssembler {
    pub fn new(compensate_two_frame_window: bool) -> Self {
        Self {
            nibbles: [None; 8],
            received_mask: 0,
            window_start_us: None,
            last_piece_index: None,
            last_piece_timestamp_us: None,
            direction: ChaseDirection::Unknown,
            last_rate: None,
            compensate_two_frame_window,
            stats: AssemblerStats {
                total_pieces_received: 0,
                completed_frames: 0,
                dropped_pieces: 0,
                out_of_order_pieces: 0,
                duplicate_pieces: 0,
                invalid_frames_rejected: 0,
                rate_changes: 0,
                full_frame_resyncs: 0,
            },
        }
    }

    pub fn stats(&self) -> AssemblerStats {
        self.stats
    }

    pub fn direction(&self) -> ChaseDirection {
        self.direction
    }

    pub fn received_mask(&self) -> u8 {
        self.received_mask
    }

    pub fn reset_window(&mut self) {
        self.nibbles = [None; 8];
        self.received_mask = 0;
        self.window_start_us = None;
    }

    pub fn reset(&mut self) {
        self.reset_window();
        self.last_piece_index = None;
        self.last_piece_timestamp_us = None;
        self.direction = ChaseDirection::Unknown;
        self.last_rate = None;
        self.stats = AssemblerStats {
            total_pieces_received: 0,
            completed_frames: 0,
            dropped_pieces: 0,
            out_of_order_pieces: 0,
            duplicate_pieces: 0,
            invalid_frames_rejected: 0,
            rate_changes: 0,
            full_frame_resyncs: 0,
        };
    }

    pub fn apply_full_frame(&mut self, ff: FullFrameSysex) {
        self.reset_window();
        if let Some(prev_rate) = self.last_rate
            && prev_rate != ff.timecode.rate
        {
            self.stats.rate_changes = self.stats.rate_changes.saturating_add(1);
        }
        self.last_rate = Some(ff.timecode.rate);
        self.last_piece_timestamp_us = Some(ff.timestamp_us);
        self.last_piece_index = None;
        self.stats.full_frame_resyncs = self.stats.full_frame_resyncs.saturating_add(1);
    }

    pub fn push(&mut self, msg: QuarterFrameMessage) -> Result<Option<ReassembledFrame>, MtcError> {
        if msg.piece_index > 7 {
            return Err(MtcError::InvalidPieceIndex {
                found: msg.piece_index,
            });
        }
        if msg.nibble > 0x0F {
            return Err(MtcError::InvalidNibbleValue { found: msg.nibble });
        }
        if let Some(prev_ts) = self.last_piece_timestamp_us
            && msg.timestamp_us < prev_ts
        {
            return Err(MtcError::ClockRegressed {
                previous_us: prev_ts,
                current_us: msg.timestamp_us,
            });
        }

        self.stats.total_pieces_received = self.stats.total_pieces_received.saturating_add(1);

        if let Some(prev) = self.last_piece_index {
            if msg.piece_index == prev {
                self.stats.duplicate_pieces = self.stats.duplicate_pieces.saturating_add(1);
                self.last_piece_timestamp_us = Some(msg.timestamp_us);
                return Ok(None);
            } else if msg.piece_index == (prev + 1) % 8 {
                self.direction = ChaseDirection::Forward;
            } else if prev == (msg.piece_index + 1) % 8 {
                self.direction = ChaseDirection::Reverse;
            } else {
                let fwd_gap = (msg.piece_index + 8 - prev) % 8;
                let rev_gap = (prev + 8 - msg.piece_index) % 8;
                if matches!(self.direction, ChaseDirection::Reverse) {
                    self.stats.dropped_pieces = self
                        .stats
                        .dropped_pieces
                        .saturating_add(u64::from(rev_gap.saturating_sub(1)));
                } else {
                    self.stats.dropped_pieces = self
                        .stats
                        .dropped_pieces
                        .saturating_add(u64::from(fwd_gap.saturating_sub(1)));
                }
                self.stats.out_of_order_pieces = self.stats.out_of_order_pieces.saturating_add(1);
                self.reset_window();
            }
        }

        if self.received_mask == 0 {
            self.window_start_us = Some(msg.timestamp_us);
        }

        self.nibbles[msg.piece_index as usize] = Some(msg.nibble);
        self.received_mask |= 1 << msg.piece_index;
        self.last_piece_index = Some(msg.piece_index);
        self.last_piece_timestamp_us = Some(msg.timestamp_us);

        let is_window_end = match self.direction {
            ChaseDirection::Forward | ChaseDirection::Unknown => msg.piece_index == 7,
            ChaseDirection::Reverse => msg.piece_index == 0,
        };

        if !is_window_end || self.received_mask != 0xFF {
            return Ok(None);
        }

        let mut vals = [0u8; 8];
        for (i, slot) in self.nibbles.iter().enumerate() {
            vals[i] = (*slot).unwrap_or(0);
        }

        let frames = (vals[0] & 0x0F) | ((vals[1] & 0x01) << 4);
        let seconds = (vals[2] & 0x0F) | ((vals[3] & 0x03) << 4);
        let minutes = (vals[4] & 0x0F) | ((vals[5] & 0x03) << 4);
        let hours = (vals[6] & 0x0F) | ((vals[7] & 0x01) << 4);
        let rate_code = (vals[7] >> 1) & 0x03;
        let rate = MtcFrameRate::from_code(rate_code)?;

        let span_us = msg
            .timestamp_us
            .saturating_sub(self.window_start_us.unwrap_or(msg.timestamp_us));
        self.reset_window();

        let base_tc = match SmpteTimecode::new(hours, minutes, seconds, frames, rate) {
            Ok(tc) => tc,
            Err(err) => {
                self.stats.invalid_frames_rejected =
                    self.stats.invalid_frames_rejected.saturating_add(1);
                return Err(err);
            }
        };

        if let Some(prev_rate) = self.last_rate
            && prev_rate != rate
        {
            self.stats.rate_changes = self.stats.rate_changes.saturating_add(1);
        }
        self.last_rate = Some(rate);

        let effective_tc = if self.compensate_two_frame_window {
            match self.direction {
                ChaseDirection::Forward | ChaseDirection::Unknown => base_tc.advance_frames(2)?,
                ChaseDirection::Reverse => base_tc.advance_frames(-2)?,
            }
        } else {
            base_tc
        };

        let expected_span_us = rate.quarter_frame_duration_us() * 7.0;
        let measured_rate_ratio = if span_us > 0 {
            (expected_span_us / (span_us as f64)).clamp(0.1, 10.0)
        } else {
            1.0
        };

        self.stats.completed_frames = self.stats.completed_frames.saturating_add(1);

        Ok(Some(ReassembledFrame {
            timecode: effective_tc,
            direction: self.direction,
            timestamp_us: msg.timestamp_us,
            window_span_us: span_us,
            measured_rate_ratio,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChaseLockState {
    Unlocked,
    Acquiring,
    Locked,
    FlywheelHold,
    DropoutLost,
    Resyncing,
    Halted,
}

impl ChaseLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获同步中",
            Self::Locked => "已锁定追随",
            Self::FlywheelHold => "飞轮惯性保持",
            Self::DropoutLost => "丢帧失锁",
            Self::Resyncing => "重新同步中",
            Self::Halted => "已强制停机",
        }
    }

    pub fn is_transport_following(self) -> bool {
        matches!(self, Self::Locked | Self::FlywheelHold)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaseLockConfig {
    pub lock_confirm_frames: u32,
    pub flywheel_grace_us: u64,
    pub flywheel_max_frames: u32,
    pub max_phase_error_us: f64,
    pub hard_resync_threshold_frames: i64,
    pub slew_alpha: f64,
    pub drift_decay_per_sec: f64,
    pub compensate_two_frame_window: bool,
    pub allow_reverse_chase: bool,
    pub min_rate_ratio: f64,
    pub max_rate_ratio: f64,
    pub default_rate: MtcFrameRate,
    pub dropout_hold_timeout_us: u64,
}

impl ChaseLockConfig {
    pub fn studio_tight() -> Self {
        Self {
            lock_confirm_frames: 3,
            flywheel_grace_us: 250_000,
            flywheel_max_frames: 8,
            max_phase_error_us: 1_500.0,
            hard_resync_threshold_frames: 2,
            slew_alpha: 0.25,
            drift_decay_per_sec: 0.20,
            compensate_two_frame_window: true,
            allow_reverse_chase: true,
            min_rate_ratio: 0.50,
            max_rate_ratio: 2.00,
            default_rate: MtcFrameRate::Fps25,
            dropout_hold_timeout_us: 500_000,
        }
    }

    pub fn live_resilient() -> Self {
        Self {
            lock_confirm_frames: 2,
            flywheel_grace_us: 750_000,
            flywheel_max_frames: 24,
            max_phase_error_us: 4_000.0,
            hard_resync_threshold_frames: 4,
            slew_alpha: 0.15,
            drift_decay_per_sec: 0.10,
            compensate_two_frame_window: true,
            allow_reverse_chase: false,
            min_rate_ratio: 0.80,
            max_rate_ratio: 1.25,
            default_rate: MtcFrameRate::Fps30NonDrop,
            dropout_hold_timeout_us: 1_500_000,
        }
    }

    pub fn broadcast_strict() -> Self {
        Self {
            lock_confirm_frames: 4,
            flywheel_grace_us: 160_000,
            flywheel_max_frames: 5,
            max_phase_error_us: 800.0,
            hard_resync_threshold_frames: 1,
            slew_alpha: 0.30,
            drift_decay_per_sec: 0.35,
            compensate_two_frame_window: true,
            allow_reverse_chase: true,
            min_rate_ratio: 0.90,
            max_rate_ratio: 1.10,
            default_rate: MtcFrameRate::Fps2997Drop,
            dropout_hold_timeout_us: 320_000,
        }
    }

    pub fn validate(&self) -> Result<(), MtcError> {
        if self.lock_confirm_frames == 0 {
            return Err(MtcError::InvalidConfig {
                field: "lock_confirm_frames",
                detail: "锁定确认帧数必须大于 0".to_string(),
            });
        }
        if self.flywheel_grace_us == 0 {
            return Err(MtcError::InvalidConfig {
                field: "flywheel_grace_us",
                detail: "飞轮惯性保持宽限时间必须大于 0 微秒".to_string(),
            });
        }
        if self.flywheel_max_frames == 0 {
            return Err(MtcError::InvalidConfig {
                field: "flywheel_max_frames",
                detail: "飞轮最大外推帧数必须大于 0".to_string(),
            });
        }
        if !self.max_phase_error_us.is_finite() || self.max_phase_error_us <= 0.0 {
            return Err(MtcError::InvalidConfig {
                field: "max_phase_error_us",
                detail: "最大相位容差必须为正有限数值".to_string(),
            });
        }
        if self.hard_resync_threshold_frames < 1 {
            return Err(MtcError::InvalidConfig {
                field: "hard_resync_threshold_frames",
                detail: "硬重同步跳变阈值必须至少为 1 帧".to_string(),
            });
        }
        if !self.slew_alpha.is_finite() || !(0.0..=1.0).contains(&self.slew_alpha) {
            return Err(MtcError::InvalidConfig {
                field: "slew_alpha",
                detail: "速率平滑增益必须位于 0.0..=1.0 范围内".to_string(),
            });
        }
        if !self.drift_decay_per_sec.is_finite() || self.drift_decay_per_sec < 0.0 {
            return Err(MtcError::InvalidConfig {
                field: "drift_decay_per_sec",
                detail: "飞轮漂移衰减系数必须为非负有限数值".to_string(),
            });
        }
        if !self.min_rate_ratio.is_finite()
            || !self.max_rate_ratio.is_finite()
            || self.min_rate_ratio <= 0.0
            || self.min_rate_ratio > self.max_rate_ratio
        {
            return Err(MtcError::InvalidConfig {
                field: "rate_ratio_bounds",
                detail: "速率比上下限非法（需满足 0 < min_rate_ratio <= max_rate_ratio）"
                    .to_string(),
            });
        }
        if self.dropout_hold_timeout_us < self.flywheel_grace_us {
            return Err(MtcError::InvalidConfig {
                field: "dropout_hold_timeout_us",
                detail: "丢帧超时阈值不能小于飞轮宽限时间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaseTransitionEvent {
    pub seq: u64,
    pub timestamp_us: u64,
    pub from: ChaseLockState,
    pub to: ChaseLockState,
    pub reason_zh: String,
    pub phase_error_us: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseTickOutput {
    pub state: ChaseLockState,
    pub position_us: i64,
    pub timecode: SmpteTimecode,
    pub rate_ratio: f64,
    pub phase_error_us: f64,
    pub in_flywheel: bool,
    pub hard_resync_applied: bool,
    pub elapsed_hold_us: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaseAuditReport {
    pub state: ChaseLockState,
    pub healthy: bool,
    pub score_bps: u32,
    pub warnings_zh: Vec<String>,
    pub assembler_stats: AssemblerStats,
    pub lock_acquisitions: u64,
    pub flywheel_entries: u64,
    pub dropout_events: u64,
    pub hard_resyncs: u64,
    pub max_abs_phase_error_us: f64,
    pub state_dwell_us: BTreeMap<ChaseLockState, u64>,
    pub visited_states: BTreeSet<ChaseLockState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaseEngineSnapshot {
    pub magic: String,
    pub version: u32,
    pub state: ChaseLockState,
    pub position_us: i64,
    pub timecode: SmpteTimecode,
    pub rate_ratio: f64,
    pub last_clock_us: Option<u64>,
    pub last_sync_us: Option<u64>,
    pub lock_acquisitions: u64,
    pub flywheel_entries: u64,
    pub dropout_events: u64,
    pub hard_resyncs: u64,
    pub checksum_fnv1a64: u64,
}

impl ChaseEngineSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_bytes(h, self.magic.as_bytes());
        h = fnv1a_bytes(h, &self.version.to_le_bytes());
        h = fnv1a_bytes(h, &[state_tag(self.state)]);
        h = fnv1a_bytes(h, &self.position_us.to_le_bytes());
        h = fnv1a_bytes(
            h,
            &[
                self.timecode.hours,
                self.timecode.minutes,
                self.timecode.seconds,
                self.timecode.frames,
                self.timecode.rate.code(),
            ],
        );
        h = fnv1a_bytes(h, &self.rate_ratio.to_bits().to_le_bytes());
        h = fnv1a_bytes(h, &self.last_clock_us.unwrap_or(0).to_le_bytes());
        h = fnv1a_bytes(h, &self.last_sync_us.unwrap_or(0).to_le_bytes());
        h = fnv1a_bytes(h, &self.lock_acquisitions.to_le_bytes());
        h = fnv1a_bytes(h, &self.flywheel_entries.to_le_bytes());
        h = fnv1a_bytes(h, &self.dropout_events.to_le_bytes());
        h = fnv1a_bytes(h, &self.hard_resyncs.to_le_bytes());
        h
    }

    pub fn verify(&self) -> Result<(), MtcError> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(MtcError::ChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn state_tag(state: ChaseLockState) -> u8 {
    match state {
        ChaseLockState::Unlocked => 0,
        ChaseLockState::Acquiring => 1,
        ChaseLockState::Locked => 2,
        ChaseLockState::FlywheelHold => 3,
        ChaseLockState::DropoutLost => 4,
        ChaseLockState::Resyncing => 5,
        ChaseLockState::Halted => 6,
    }
}

#[derive(Debug, Clone)]
pub struct MtcFlywheelChaseEngine {
    config: ChaseLockConfig,
    assembler: QuarterFrameAssembler,
    state: ChaseLockState,
    active_rate: MtcFrameRate,
    position_us: i64,
    rate_ratio: f64,
    last_phase_error_us: f64,
    max_abs_phase_error_us: f64,
    consecutive_good_frames: u32,
    last_clock_us: Option<u64>,
    last_sync_us: Option<u64>,
    flywheel_start_us: Option<u64>,
    flywheel_start_position_us: i64,
    lock_acquisitions: u64,
    flywheel_entries: u64,
    dropout_events: u64,
    hard_resyncs: u64,
    transition_seq: u64,
    transitions: VecDeque<ChaseTransitionEvent>,
    state_dwell_us: BTreeMap<ChaseLockState, u64>,
    visited_states: BTreeSet<ChaseLockState>,
}

impl MtcFlywheelChaseEngine {
    pub fn new(config: ChaseLockConfig) -> Result<Self, MtcError> {
        config.validate()?;
        let mut visited_states = BTreeSet::new();
        visited_states.insert(ChaseLockState::Unlocked);
        let active_rate = config.default_rate;
        let compensate = config.compensate_two_frame_window;
        Ok(Self {
            config,
            assembler: QuarterFrameAssembler::new(compensate),
            state: ChaseLockState::Unlocked,
            active_rate,
            position_us: 0,
            rate_ratio: 1.0,
            last_phase_error_us: 0.0,
            max_abs_phase_error_us: 0.0,
            consecutive_good_frames: 0,
            last_clock_us: None,
            last_sync_us: None,
            flywheel_start_us: None,
            flywheel_start_position_us: 0,
            lock_acquisitions: 0,
            flywheel_entries: 0,
            dropout_events: 0,
            hard_resyncs: 0,
            transition_seq: 0,
            transitions: VecDeque::new(),
            state_dwell_us: BTreeMap::new(),
            visited_states,
        })
    }

    pub fn config(&self) -> &ChaseLockConfig {
        &self.config
    }

    pub fn state(&self) -> ChaseLockState {
        self.state
    }

    pub fn active_rate(&self) -> MtcFrameRate {
        self.active_rate
    }

    pub fn position_us(&self) -> i64 {
        self.position_us
    }

    pub fn rate_ratio(&self) -> f64 {
        self.rate_ratio
    }

    pub fn assembler_stats(&self) -> AssemblerStats {
        self.assembler.stats()
    }

    pub fn transitions(&self) -> Vec<ChaseTransitionEvent> {
        self.transitions.iter().cloned().collect()
    }

    pub fn reset(&mut self) {
        self.assembler.reset();
        self.state = ChaseLockState::Unlocked;
        self.active_rate = self.config.default_rate;
        self.position_us = 0;
        self.rate_ratio = 1.0;
        self.last_phase_error_us = 0.0;
        self.max_abs_phase_error_us = 0.0;
        self.consecutive_good_frames = 0;
        self.last_clock_us = None;
        self.last_sync_us = None;
        self.flywheel_start_us = None;
        self.flywheel_start_position_us = 0;
        self.lock_acquisitions = 0;
        self.flywheel_entries = 0;
        self.dropout_events = 0;
        self.hard_resyncs = 0;
        self.transition_seq = 0;
        self.transitions.clear();
        self.state_dwell_us.clear();
        self.visited_states.clear();
        self.visited_states.insert(ChaseLockState::Unlocked);
    }

    pub fn force_halt(&mut self, now_us: u64, reason_zh: &str) {
        self.record_dwell(now_us);
        self.last_clock_us = Some(now_us);
        self.consecutive_good_frames = 0;
        self.flywheel_start_us = None;
        self.rate_ratio = 0.0;
        self.transition_to(ChaseLockState::Halted, now_us, reason_zh.to_string(), 0.0);
    }

    pub fn ingest_quarter_frame_bytes(
        &mut self,
        status: u8,
        data: u8,
        now_us: u64,
    ) -> Result<Option<ChaseTickOutput>, MtcError> {
        let msg = parse_quarter_frame_bytes(status, data, now_us)?;
        self.ingest_quarter_frame(msg)
    }

    pub fn ingest_quarter_frame(
        &mut self,
        msg: QuarterFrameMessage,
    ) -> Result<Option<ChaseTickOutput>, MtcError> {
        self.check_monotonic_clock(msg.timestamp_us)?;
        self.record_dwell(msg.timestamp_us);
        self.last_clock_us = Some(msg.timestamp_us);

        let maybe_frame = self.assembler.push(msg)?;
        let Some(frame) = maybe_frame else {
            return Ok(None);
        };

        if matches!(frame.direction, ChaseDirection::Reverse) && !self.config.allow_reverse_chase {
            return Err(MtcError::ReverseChaseDisabled);
        }

        let out = self.apply_reassembled_frame(frame)?;
        Ok(Some(out))
    }

    pub fn ingest_full_frame_sysex(
        &mut self,
        bytes: &[u8],
        now_us: u64,
    ) -> Result<ChaseTickOutput, MtcError> {
        self.check_monotonic_clock(now_us)?;
        self.record_dwell(now_us);
        self.last_clock_us = Some(now_us);

        let ff = parse_full_frame_sysex(bytes, now_us)?;
        self.assembler.apply_full_frame(ff);
        self.active_rate = ff.timecode.rate;
        self.position_us = ff.timecode.to_microseconds()?;
        self.last_sync_us = Some(now_us);
        self.flywheel_start_us = None;
        self.rate_ratio = 1.0;
        self.consecutive_good_frames = 1;
        self.last_phase_error_us = 0.0;
        self.hard_resyncs = self.hard_resyncs.saturating_add(1);
        self.transition_to(
            ChaseLockState::Resyncing,
            now_us,
            format!("收到完整帧 SysEx 重同步至 {}", ff.timecode.format_smpte()),
            0.0,
        );
        self.build_tick_output(false, true, 0)
    }

    pub fn advance_clock(&mut self, now_us: u64) -> Result<ChaseTickOutput, MtcError> {
        self.check_monotonic_clock(now_us)?;
        let dt_us = match self.last_clock_us {
            Some(prev) => now_us.saturating_sub(prev),
            None => {
                self.last_clock_us = Some(now_us);
                return self.build_tick_output(false, false, 0);
            }
        };
        self.record_dwell(now_us);
        self.last_clock_us = Some(now_us);

        if matches!(
            self.state,
            ChaseLockState::Halted | ChaseLockState::Unlocked
        ) {
            return self.build_tick_output(false, false, 0);
        }

        let Some(last_sync) = self.last_sync_us else {
            return self.build_tick_output(false, false, 0);
        };

        let silence_us = now_us.saturating_sub(last_sync);
        let two_frame_us = (self.active_rate.frame_duration_us() * 2.5).round() as u64;
        let max_frame_hold_us = (f64::from(self.config.flywheel_max_frames)
            * self.active_rate.frame_duration_us())
        .round() as u64;
        let effective_grace_us = self.config.flywheel_grace_us.min(max_frame_hold_us);

        if matches!(self.state, ChaseLockState::Locked) && silence_us >= two_frame_us {
            self.flywheel_start_us = Some(now_us);
            self.flywheel_start_position_us = self.position_us;
            self.flywheel_entries = self.flywheel_entries.saturating_add(1);
            self.transition_to(
                ChaseLockState::FlywheelHold,
                now_us,
                format!("连续 {silence_us} 微秒未收到新帧，切入飞轮惯性保持"),
                self.last_phase_error_us,
            );
        }

        if matches!(self.state, ChaseLockState::FlywheelHold) {
            let hold_us = now_us.saturating_sub(self.flywheel_start_us.unwrap_or(now_us));
            let dt_sec = (dt_us as f64) / MICROSECONDS_PER_SECOND;
            let decay = (self.config.drift_decay_per_sec * dt_sec).clamp(0.0, 1.0);
            self.rate_ratio += (1.0 - self.rate_ratio) * decay;
            let delta_pos = ((dt_us as f64) * self.rate_ratio).round() as i64;
            self.position_us = self.position_us.saturating_add(delta_pos);

            if hold_us >= effective_grace_us || silence_us >= self.config.dropout_hold_timeout_us {
                self.dropout_events = self.dropout_events.saturating_add(1);
                self.consecutive_good_frames = 0;
                self.flywheel_start_us = None;
                self.transition_to(
                    ChaseLockState::DropoutLost,
                    now_us,
                    format!("飞轮惯性保持已达 {hold_us} 微秒上限，判定丢帧失锁"),
                    self.last_phase_error_us,
                );
                return self.build_tick_output(false, false, hold_us);
            }
            return self.build_tick_output(true, false, hold_us);
        }

        if matches!(
            self.state,
            ChaseLockState::Acquiring | ChaseLockState::Resyncing
        ) && silence_us >= self.config.dropout_hold_timeout_us
        {
            self.dropout_events = self.dropout_events.saturating_add(1);
            self.consecutive_good_frames = 0;
            self.transition_to(
                ChaseLockState::DropoutLost,
                now_us,
                format!("捕获/重同步阶段超时 {silence_us} 微秒"),
                self.last_phase_error_us,
            );
        }

        self.build_tick_output(false, false, 0)
    }

    pub fn snapshot(&self) -> Result<ChaseEngineSnapshot, MtcError> {
        let tc = SmpteTimecode::from_microseconds(self.position_us, self.active_rate)?;
        let mut snap = ChaseEngineSnapshot {
            magic: SPEC_MAGIC.to_string(),
            version: SPEC_VERSION,
            state: self.state,
            position_us: self.position_us,
            timecode: tc,
            rate_ratio: self.rate_ratio,
            last_clock_us: self.last_clock_us,
            last_sync_us: self.last_sync_us,
            lock_acquisitions: self.lock_acquisitions,
            flywheel_entries: self.flywheel_entries,
            dropout_events: self.dropout_events,
            hard_resyncs: self.hard_resyncs,
            checksum_fnv1a64: 0,
        };
        snap.checksum_fnv1a64 = snap.compute_checksum();
        Ok(snap)
    }

    pub fn audit(&self) -> ChaseAuditReport {
        let stats = self.assembler.stats();
        let mut warnings = Vec::new();
        let mut penalty: u32 = 0;

        if self.dropout_events > 0 {
            warnings.push(format!("检测到 {} 次丢帧失锁事件", self.dropout_events));
            penalty = penalty.saturating_add((self.dropout_events.min(5) as u32) * 800);
        }
        if stats.dropped_pieces > 0 {
            warnings.push(format!(
                "四分之一帧重组累计丢失 {} 片",
                stats.dropped_pieces
            ));
            penalty = penalty.saturating_add((stats.dropped_pieces.min(20) as u32) * 100);
        }
        if stats.out_of_order_pieces > 0 {
            warnings.push(format!(
                "四分之一帧重组出现 {} 次乱序",
                stats.out_of_order_pieces
            ));
            penalty = penalty.saturating_add((stats.out_of_order_pieces.min(10) as u32) * 150);
        }
        if self.max_abs_phase_error_us > self.config.max_phase_error_us {
            warnings.push(format!(
                "历史最大相位误差 {:.1} 微秒超过容差 {:.1} 微秒",
                self.max_abs_phase_error_us, self.config.max_phase_error_us
            ));
            penalty = penalty.saturating_add(1_000);
        }
        if matches!(self.state, ChaseLockState::Halted) {
            warnings.push("引擎当前处于强制停机状态".to_string());
            penalty = penalty.saturating_add(2_000);
        }

        let score_bps = 10_000u32.saturating_sub(penalty);
        let healthy = warnings.is_empty()
            && !matches!(
                self.state,
                ChaseLockState::DropoutLost | ChaseLockState::Halted
            );

        ChaseAuditReport {
            state: self.state,
            healthy,
            score_bps,
            warnings_zh: warnings,
            assembler_stats: stats,
            lock_acquisitions: self.lock_acquisitions,
            flywheel_entries: self.flywheel_entries,
            dropout_events: self.dropout_events,
            hard_resyncs: self.hard_resyncs,
            max_abs_phase_error_us: self.max_abs_phase_error_us,
            state_dwell_us: self.state_dwell_us.clone(),
            visited_states: self.visited_states.clone(),
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let tc_str = SmpteTimecode::from_microseconds(self.position_us, self.active_rate)
            .map(|tc| tc.format_smpte())
            .unwrap_or_else(|_| "无效时间码".to_string());
        let report = self.audit();
        format!(
            "MTC 飞轮追随引擎｜状态：{}｜时间码：{}｜帧率：{}｜速率比：{:.4}x｜相位误差：{:.1}μs｜锁频次数：{}｜飞轮保持：{}｜丢帧失锁：{}｜健康评分：{}bps",
            self.state.label_zh(),
            tc_str,
            self.active_rate.label_zh(),
            self.rate_ratio,
            self.last_phase_error_us,
            report.lock_acquisitions,
            report.flywheel_entries,
            report.dropout_events,
            report.score_bps
        )
    }

    fn apply_reassembled_frame(
        &mut self,
        frame: ReassembledFrame,
    ) -> Result<ChaseTickOutput, MtcError> {
        let target_us = frame.timecode.to_microseconds()?;
        let rate_changed = self.active_rate != frame.timecode.rate;
        self.active_rate = frame.timecode.rate;

        let dt_sync_us = self
            .last_sync_us
            .map(|prev| frame.timestamp_us.saturating_sub(prev))
            .unwrap_or(0);
        let predicted_us = if self.last_sync_us.is_some() && self.state.is_transport_following() {
            let signed_dir = match frame.direction {
                ChaseDirection::Reverse => -1.0,
                ChaseDirection::Forward | ChaseDirection::Unknown => 1.0,
            };
            self.position_us
                .saturating_add(((dt_sync_us as f64) * self.rate_ratio * signed_dir).round() as i64)
        } else {
            target_us
        };

        let phase_error_us = (target_us - predicted_us) as f64;
        let abs_err = phase_error_us.abs();
        if abs_err > self.max_abs_phase_error_us {
            self.max_abs_phase_error_us = abs_err;
        }
        self.last_phase_error_us = phase_error_us;
        self.last_sync_us = Some(frame.timestamp_us);

        let hard_threshold_us = (self.config.hard_resync_threshold_frames as f64)
            * self.active_rate.frame_duration_us();
        if rate_changed || abs_err > hard_threshold_us {
            if self.state.is_transport_following() {
                self.hard_resyncs = self.hard_resyncs.saturating_add(1);
                self.position_us = target_us;
                self.rate_ratio = 1.0;
                self.consecutive_good_frames = 1;
                self.flywheel_start_us = None;
                self.transition_to(
                    ChaseLockState::Resyncing,
                    frame.timestamp_us,
                    format!(
                        "检测到大幅跳变或帧率切换（相位误差 {:.1} 微秒），执行硬重同步",
                        phase_error_us
                    ),
                    phase_error_us,
                );
                return self.build_tick_output(false, true, 0);
            }
            self.position_us = target_us;
        } else {
            let correction = phase_error_us * self.config.slew_alpha;
            self.position_us =
                target_us.saturating_sub((phase_error_us - correction).round() as i64);
            let target_ratio = frame
                .measured_rate_ratio
                .clamp(self.config.min_rate_ratio, self.config.max_rate_ratio);
            self.rate_ratio = (self.rate_ratio
                + (target_ratio - self.rate_ratio) * self.config.slew_alpha)
                .clamp(self.config.min_rate_ratio, self.config.max_rate_ratio);
        }

        match self.state {
            ChaseLockState::Unlocked | ChaseLockState::DropoutLost | ChaseLockState::Halted => {
                self.consecutive_good_frames = 1;
                self.position_us = target_us;
                self.flywheel_start_us = None;
                self.transition_to(
                    ChaseLockState::Acquiring,
                    frame.timestamp_us,
                    format!("收到首帧 {}，开始捕获同步", frame.timecode.format_smpte()),
                    phase_error_us,
                );
            }
            ChaseLockState::Acquiring | ChaseLockState::Resyncing => {
                self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
                if self.consecutive_good_frames >= self.config.lock_confirm_frames {
                    self.lock_acquisitions = self.lock_acquisitions.saturating_add(1);
                    self.flywheel_start_us = None;
                    self.transition_to(
                        ChaseLockState::Locked,
                        frame.timestamp_us,
                        format!(
                            "连续 {} 帧稳定，进入锁定追随状态",
                            self.consecutive_good_frames
                        ),
                        phase_error_us,
                    );
                }
            }
            ChaseLockState::FlywheelHold => {
                let hold_us = frame
                    .timestamp_us
                    .saturating_sub(self.flywheel_start_us.unwrap_or(frame.timestamp_us));
                self.flywheel_start_us = None;
                self.consecutive_good_frames = self.config.lock_confirm_frames;
                self.transition_to(
                    ChaseLockState::Locked,
                    frame.timestamp_us,
                    format!("在飞轮保持 {hold_us} 微秒后恢复外部 MTC，无缝回归锁定"),
                    phase_error_us,
                );
            }
            ChaseLockState::Locked => {
                self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
            }
        }

        self.build_tick_output(false, false, 0)
    }

    fn check_monotonic_clock(&self, now_us: u64) -> Result<(), MtcError> {
        if let Some(prev) = self.last_clock_us
            && now_us < prev
        {
            return Err(MtcError::ClockRegressed {
                previous_us: prev,
                current_us: now_us,
            });
        }
        Ok(())
    }

    fn record_dwell(&mut self, now_us: u64) {
        if let Some(prev) = self.last_clock_us {
            let dt = now_us.saturating_sub(prev);
            if dt > 0 {
                let entry = self.state_dwell_us.entry(self.state).or_insert(0);
                *entry = entry.saturating_add(dt);
            }
        }
    }

    fn transition_to(
        &mut self,
        next: ChaseLockState,
        timestamp_us: u64,
        reason_zh: String,
        phase_error_us: f64,
    ) {
        if self.state == next {
            return;
        }
        let prev = self.state;
        self.state = next;
        self.visited_states.insert(next);
        self.transition_seq = self.transition_seq.saturating_add(1);
        let ev = ChaseTransitionEvent {
            seq: self.transition_seq,
            timestamp_us,
            from: prev,
            to: next,
            reason_zh,
            phase_error_us,
        };
        if self.transitions.len() >= MAX_TRANSITION_LOG {
            self.transitions.pop_front();
        }
        self.transitions.push_back(ev);
    }

    fn build_tick_output(
        &self,
        in_flywheel: bool,
        hard_resync_applied: bool,
        elapsed_hold_us: u64,
    ) -> Result<ChaseTickOutput, MtcError> {
        let timecode = SmpteTimecode::from_microseconds(self.position_us, self.active_rate)?;
        Ok(ChaseTickOutput {
            state: self.state,
            position_us: self.position_us,
            timecode,
            rate_ratio: self.rate_ratio,
            phase_error_us: self.last_phase_error_us,
            in_flywheel,
            hard_resync_applied,
            elapsed_hold_us,
        })
    }
}

pub fn build_quarter_frame_stream(
    start_tc: SmpteTimecode,
    frame_count: usize,
    start_timestamp_us: u64,
    direction: ChaseDirection,
) -> Result<Vec<QuarterFrameMessage>, MtcError> {
    if frame_count == 0 {
        return Err(MtcError::EmptyInput {
            context: "四分之一帧序列帧数不能为 0",
        });
    }
    let step_per_frame_us = start_tc.rate.frame_duration_us();
    let mut stream = Vec::with_capacity(frame_count * 8);
    let step_dir: i64 = if matches!(direction, ChaseDirection::Reverse) {
        -2
    } else {
        2
    };
    for idx in 0..frame_count {
        let tc = start_tc.advance_frames((idx as i64) * step_dir)?;
        let base_ts = start_timestamp_us
            .saturating_add(((idx as f64) * 2.0 * step_per_frame_us).round() as u64);
        let group = encode_timecode_to_quarter_frames(tc, base_ts, direction)?;
        stream.extend_from_slice(&group);
    }
    Ok(stream)
}

#[cfg(test)]
mod tests;
