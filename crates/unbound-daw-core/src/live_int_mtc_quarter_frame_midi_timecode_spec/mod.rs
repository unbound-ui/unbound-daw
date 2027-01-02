use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MtcError {
    InvalidQuarterFrameStatus {
        status: u8,
    },
    InvalidQuarterFrameData {
        data: u8,
    },
    InvalidMessageType {
        piece: u8,
    },
    InvalidFullFrameLength {
        len: usize,
    },
    InvalidFullFrameHeader,
    InvalidFrameRateCode {
        code: u8,
    },
    InvalidTimecodeComponent {
        field: &'static str,
        value: u8,
        max: u8,
    },
    DropFrameInvalidTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidConfig {
        reason: &'static str,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    SessionNotFound {
        session_id: String,
    },
    DuplicateSession {
        session_id: String,
    },
    EmptySessionId,
}

impl fmt::Display for MtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuarterFrameStatus { status } => {
                write!(
                    f,
                    "非法的 MTC 四分之一帧状态字节：0x{status:02X}（期望 0xF1）"
                )
            }
            Self::InvalidQuarterFrameData { data } => {
                write!(
                    f,
                    "非法的 MTC 四分之一帧数据字节：0x{data:02X}（最高位必须为 0）"
                )
            }
            Self::InvalidMessageType { piece } => {
                write!(f, "非法的 MTC 分片编号：{piece}（合法范围为 0..=7）")
            }
            Self::InvalidFullFrameLength { len } => {
                write!(f, "非法的 MTC 全帧 SysEx 长度：{len}（期望 10 字节）")
            }
            Self::InvalidFullFrameHeader => {
                write!(f, "非法的 MTC 全帧 SysEx 帧头或帧尾字节")
            }
            Self::InvalidFrameRateCode { code } => {
                write!(f, "非法的 MTC 帧率编码：{code}（合法范围为 0..=3）")
            }
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(f, "时间码字段“{field}”越界：当前值 {value}，上限 {max}")
            }
            Self::DropFrameInvalidTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "29.97 丢帧模式下的非法时间码：{hours:02}:{minutes:02}:{seconds:02};{frames:02}"
                )
            }
            Self::InvalidConfig { reason } => {
                write!(f, "MTC 追随配置无效：{reason}")
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "时间戳非单调递增：上一次 {previous_us} us，当前 {current_us} us"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "非法的音频采样率：{sample_rate_hz} Hz")
            }
            Self::SessionNotFound { session_id } => {
                write!(f, "未找到指定的 MTC 追随会话：{session_id}")
            }
            Self::DuplicateSession { session_id } => {
                write!(f, "MTC 追随会话已存在：{session_id}")
            }
            Self::EmptySessionId => {
                write!(f, "MTC 追随会话标识不能为空")
            }
        }
    }
}

impl std::error::Error for MtcError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MtcFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30NonDrop,
}

impl MtcFrameRate {
    pub fn from_rate_code(code: u8) -> Result<Self, MtcError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Drop),
            3 => Ok(Self::Fps30NonDrop),
            _ => Err(MtcError::InvalidFrameRateCode { code }),
        }
    }

    pub fn to_rate_code(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Drop => 2,
            Self::Fps30NonDrop => 3,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30NonDrop => 30,
        }
    }

    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop => 30_000.0 / 1001.0,
            Self::Fps30NonDrop => 30.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn frame_period_us(self) -> u64 {
        let period = 1_000_000.0 / self.exact_fps();
        period.round() as u64
    }

    pub fn quarter_frame_period_us(self) -> u64 {
        let period = 250_000.0 / self.exact_fps();
        period.round() as u64
    }

    pub fn full_cycle_period_us(self) -> u64 {
        let period = 2_000_000.0 / self.exact_fps();
        period.round() as u64
    }

    pub fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps24 => 24 * 3600 * 24,
            Self::Fps25 => 25 * 3600 * 24,
            Self::Fps2997Drop => 24 * 3600 * 30 - 24 * 6 * 9 * 2,
            Self::Fps30NonDrop => 30 * 3600 * 24,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps（电影）",
            Self::Fps25 => "25 fps（PAL）",
            Self::Fps2997Drop => "29.97 fps 丢帧（NTSC DF）",
            Self::Fps30NonDrop => "30 fps 非丢帧（NTSC NDF）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn validate(&self) -> Result<(), MtcError> {
        if self.hours > 23 {
            return Err(MtcError::InvalidTimecodeComponent {
                field: "小时",
                value: self.hours,
                max: 23,
            });
        }
        if self.minutes > 59 {
            return Err(MtcError::InvalidTimecodeComponent {
                field: "分钟",
                value: self.minutes,
                max: 59,
            });
        }
        if self.seconds > 59 {
            return Err(MtcError::InvalidTimecodeComponent {
                field: "秒",
                value: self.seconds,
                max: 59,
            });
        }
        let max_frame = self.rate.nominal_fps().saturating_sub(1) as u8;
        if self.frames > max_frame {
            return Err(MtcError::InvalidTimecodeComponent {
                field: "帧",
                value: self.frames,
                max: max_frame,
            });
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(MtcError::DropFrameInvalidTimecode {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, MtcError> {
        self.validate()?;
        let fps = u64::from(self.rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let fr = u64::from(self.frames);
        let base = ((h * 3600) + (m * 60) + s) * fps + fr;
        if self.rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(base.saturating_sub(dropped))
        } else {
            Ok(base)
        }
    }

    pub fn from_total_frames(total_frames: u64, rate: MtcFrameRate) -> Self {
        let day = rate.frames_per_day();
        let mut rem = total_frames % day;
        if rate.is_drop_frame() {
            let frames_per_10_min = 17_982u64;
            let frames_per_min = 1_798u64;
            let d = rem / frames_per_10_min;
            let m = rem % frames_per_10_min;
            let extra = if m < 2 {
                0
            } else {
                2 * ((m - 2) / frames_per_min)
            };
            rem = rem + 18 * d + extra;
        }
        let fps = u64::from(rate.nominal_fps());
        let frames = (rem % fps) as u8;
        let total_seconds = rem / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        }
    }

    pub fn to_microseconds(&self) -> Result<u64, MtcError> {
        let frames = self.to_total_frames()?;
        let us = (frames as f64) * 1_000_000.0 / self.rate.exact_fps();
        Ok(us.round() as u64)
    }

    pub fn from_microseconds(us: u64, rate: MtcFrameRate) -> Self {
        let frames = ((us as f64) * rate.exact_fps() / 1_000_000.0).round() as u64;
        Self::from_total_frames(frames, rate)
    }

    pub fn to_samples(&self, sample_rate_hz: u32) -> Result<u64, MtcError> {
        if sample_rate_hz == 0 {
            return Err(MtcError::InvalidSampleRate { sample_rate_hz });
        }
        let frames = self.to_total_frames()?;
        let samples = (frames as f64) * (sample_rate_hz as f64) / self.rate.exact_fps();
        Ok(samples.round() as u64)
    }

    pub fn from_samples(
        samples: u64,
        sample_rate_hz: u32,
        rate: MtcFrameRate,
    ) -> Result<Self, MtcError> {
        if sample_rate_hz == 0 {
            return Err(MtcError::InvalidSampleRate { sample_rate_hz });
        }
        let frames = ((samples as f64) * rate.exact_fps() / (sample_rate_hz as f64)).round() as u64;
        Ok(Self::from_total_frames(frames, rate))
    }

    pub fn advance_frames(&self, delta: i64) -> Result<Self, MtcError> {
        let current = self.to_total_frames()? as i128;
        let day = self.rate.frames_per_day() as i128;
        let next = (current + i128::from(delta)).rem_euclid(day) as u64;
        Ok(Self::from_total_frames(next, self.rate))
    }

    pub fn signed_delta_us(&self, other: &SmpteTimecode) -> Result<i64, MtcError> {
        let a = self.to_microseconds()? as i128;
        let b = other.to_microseconds()? as i128;
        Ok((a - b).clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
    }

    pub fn format_display(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportDirection {
    Unknown,
    Forward,
    Reverse,
}

impl TransportDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unknown => "未知",
            Self::Forward => "正向播放",
            Self::Reverse => "反向倒放",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuarterFramePiece {
    FramesLs,
    FramesMs,
    SecondsLs,
    SecondsMs,
    MinutesLs,
    MinutesMs,
    HoursLs,
    HoursMsRate,
}

impl QuarterFramePiece {
    pub fn from_index(piece: u8) -> Result<Self, MtcError> {
        match piece {
            0 => Ok(Self::FramesLs),
            1 => Ok(Self::FramesMs),
            2 => Ok(Self::SecondsLs),
            3 => Ok(Self::SecondsMs),
            4 => Ok(Self::MinutesLs),
            5 => Ok(Self::MinutesMs),
            6 => Ok(Self::HoursLs),
            7 => Ok(Self::HoursMsRate),
            _ => Err(MtcError::InvalidMessageType { piece }),
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Self::FramesLs => 0,
            Self::FramesMs => 1,
            Self::SecondsLs => 2,
            Self::SecondsMs => 3,
            Self::MinutesLs => 4,
            Self::MinutesMs => 5,
            Self::HoursLs => 6,
            Self::HoursMsRate => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuarterFrameMessage {
    pub piece: QuarterFramePiece,
    pub nibble: u8,
}

impl QuarterFrameMessage {
    pub fn new(piece: QuarterFramePiece, nibble: u8) -> Result<Self, MtcError> {
        if nibble > 0x0F {
            return Err(MtcError::InvalidQuarterFrameData { data: nibble });
        }
        Ok(Self { piece, nibble })
    }

    pub fn encode_bytes(self) -> [u8; 2] {
        let data = ((self.piece.index() & 0x07) << 4) | (self.nibble & 0x0F);
        [0xF1, data]
    }

    pub fn decode_bytes(bytes: [u8; 2]) -> Result<Self, MtcError> {
        if bytes[0] != 0xF1 {
            return Err(MtcError::InvalidQuarterFrameStatus { status: bytes[0] });
        }
        if bytes[1] & 0x80 != 0 {
            return Err(MtcError::InvalidQuarterFrameData { data: bytes[1] });
        }
        let piece_idx = (bytes[1] >> 4) & 0x07;
        let nibble = bytes[1] & 0x0F;
        let piece = QuarterFramePiece::from_index(piece_idx)?;
        Ok(Self { piece, nibble })
    }

    pub fn encode_sequence(
        tc: &SmpteTimecode,
        direction: TransportDirection,
    ) -> Result<[Self; 8], MtcError> {
        tc.validate()?;
        let rate_code = tc.rate.to_rate_code();
        let pieces = [
            Self {
                piece: QuarterFramePiece::FramesLs,
                nibble: tc.frames & 0x0F,
            },
            Self {
                piece: QuarterFramePiece::FramesMs,
                nibble: (tc.frames >> 4) & 0x01,
            },
            Self {
                piece: QuarterFramePiece::SecondsLs,
                nibble: tc.seconds & 0x0F,
            },
            Self {
                piece: QuarterFramePiece::SecondsMs,
                nibble: (tc.seconds >> 4) & 0x03,
            },
            Self {
                piece: QuarterFramePiece::MinutesLs,
                nibble: tc.minutes & 0x0F,
            },
            Self {
                piece: QuarterFramePiece::MinutesMs,
                nibble: (tc.minutes >> 4) & 0x03,
            },
            Self {
                piece: QuarterFramePiece::HoursLs,
                nibble: tc.hours & 0x0F,
            },
            Self {
                piece: QuarterFramePiece::HoursMsRate,
                nibble: ((rate_code & 0x03) << 1) | ((tc.hours >> 4) & 0x01),
            },
        ];
        if matches!(direction, TransportDirection::Reverse) {
            Ok([
                pieces[7], pieces[6], pieces[5], pieces[4], pieces[3], pieces[2], pieces[1],
                pieces[0],
            ])
        } else {
            Ok(pieces)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullFrameMessage {
    pub device_id: u8,
    pub timecode: SmpteTimecode,
}

impl FullFrameMessage {
    pub fn new(device_id: u8, timecode: SmpteTimecode) -> Result<Self, MtcError> {
        if device_id > 0x7F {
            return Err(MtcError::InvalidQuarterFrameData { data: device_id });
        }
        timecode.validate()?;
        Ok(Self {
            device_id,
            timecode,
        })
    }

    pub fn encode(&self) -> [u8; 10] {
        let rate_bits = (self.timecode.rate.to_rate_code() & 0x03) << 5;
        let hr = rate_bits | (self.timecode.hours & 0x1F);
        [
            0xF0,
            0x7F,
            self.device_id & 0x7F,
            0x01,
            0x01,
            hr,
            self.timecode.minutes & 0x3F,
            self.timecode.seconds & 0x3F,
            self.timecode.frames & 0x1F,
            0xF7,
        ]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MtcError> {
        if bytes.len() != 10 {
            return Err(MtcError::InvalidFullFrameLength { len: bytes.len() });
        }
        if bytes[0] != 0xF0
            || bytes[1] != 0x7F
            || bytes[3] != 0x01
            || bytes[4] != 0x01
            || bytes[9] != 0xF7
        {
            return Err(MtcError::InvalidFullFrameHeader);
        }
        let device_id = bytes[2];
        if device_id > 0x7F {
            return Err(MtcError::InvalidQuarterFrameData { data: device_id });
        }
        let rate_code = (bytes[5] >> 5) & 0x03;
        let hours = bytes[5] & 0x1F;
        let minutes = bytes[6];
        let seconds = bytes[7];
        let frames = bytes[8];
        if minutes > 0x7F || seconds > 0x7F || frames > 0x7F {
            return Err(MtcError::InvalidFullFrameHeader);
        }
        let rate = MtcFrameRate::from_rate_code(rate_code)?;
        let timecode = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
        Ok(Self {
            device_id,
            timecode,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssembledFrame {
    pub timecode: SmpteTimecode,
    pub direction: TransportDirection,
    pub completed_at_us: u64,
    pub cycle_duration_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuarterFrameAssembler {
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece: Option<u8>,
    direction: TransportDirection,
    cycle_start_us: Option<u64>,
    last_timestamp_us: Option<u64>,
    completed_cycles: u64,
    discontinuities: u64,
    direction_flips: u64,
    total_messages: u64,
}

impl Default for QuarterFrameAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl QuarterFrameAssembler {
    pub fn new() -> Self {
        Self {
            nibbles: [0; 8],
            received_mask: 0,
            last_piece: None,
            direction: TransportDirection::Unknown,
            cycle_start_us: None,
            last_timestamp_us: None,
            completed_cycles: 0,
            discontinuities: 0,
            direction_flips: 0,
            total_messages: 0,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.last_piece = None;
        self.direction = TransportDirection::Unknown;
        self.cycle_start_us = None;
    }

    pub fn direction(&self) -> TransportDirection {
        self.direction
    }

    pub fn completed_cycles(&self) -> u64 {
        self.completed_cycles
    }

    pub fn discontinuities(&self) -> u64 {
        self.discontinuities
    }

    pub fn direction_flips(&self) -> u64 {
        self.direction_flips
    }

    pub fn total_messages(&self) -> u64 {
        self.total_messages
    }

    pub fn push_message(
        &mut self,
        msg: QuarterFrameMessage,
        timestamp_us: u64,
    ) -> Result<Option<AssembledFrame>, MtcError> {
        if let Some(prev_us) = self.last_timestamp_us
            && timestamp_us < prev_us
        {
            return Err(MtcError::NonMonotonicTimestamp {
                previous_us: prev_us,
                current_us: timestamp_us,
            });
        }
        self.last_timestamp_us = Some(timestamp_us);
        self.total_messages = self.total_messages.saturating_add(1);

        let idx = msg.piece.index();
        if let Some(prev) = self.last_piece {
            let step = i8::try_from(idx).unwrap_or(0) - i8::try_from(prev).unwrap_or(0);
            match step {
                1 | -7 => {
                    if self.direction == TransportDirection::Reverse {
                        let prev_val = self.nibbles[usize::from(prev)];
                        self.direction_flips = self.direction_flips.saturating_add(1);
                        self.nibbles = [0; 8];
                        self.received_mask = 0;
                        if prev == 0 && idx == 1 {
                            self.nibbles[0] = prev_val;
                            self.received_mask = 1u8;
                        } else {
                            self.cycle_start_us = Some(timestamp_us);
                        }
                    }
                    self.direction = TransportDirection::Forward;
                    if idx == 0 {
                        self.received_mask = 0;
                        self.cycle_start_us = Some(timestamp_us);
                    }
                }
                -1 | 7 => {
                    if self.direction == TransportDirection::Forward {
                        let prev_val = self.nibbles[usize::from(prev)];
                        self.direction_flips = self.direction_flips.saturating_add(1);
                        self.nibbles = [0; 8];
                        self.received_mask = 0;
                        if prev == 7 && idx == 6 {
                            self.nibbles[7] = prev_val;
                            self.received_mask = 1u8 << 7;
                        } else {
                            self.cycle_start_us = Some(timestamp_us);
                        }
                    }
                    self.direction = TransportDirection::Reverse;
                    if idx == 7 {
                        self.received_mask = 0;
                        self.cycle_start_us = Some(timestamp_us);
                    }
                }
                0 if self.received_mask == 0 && (idx == 0 || idx == 7) => {
                    self.cycle_start_us = Some(timestamp_us);
                }
                _ => {
                    self.discontinuities = self.discontinuities.saturating_add(1);
                    self.nibbles = [0; 8];
                    self.received_mask = 0;
                    self.cycle_start_us = Some(timestamp_us);
                }
            }
        } else {
            self.cycle_start_us = Some(timestamp_us);
        }

        self.nibbles[usize::from(idx)] = msg.nibble & 0x0F;
        self.received_mask |= 1u8 << idx;
        self.last_piece = Some(idx);

        let cycle_complete = match self.direction {
            TransportDirection::Forward => self.received_mask == 0xFF && idx == 7,
            TransportDirection::Reverse => self.received_mask == 0xFF && idx == 0,
            TransportDirection::Unknown => false,
        };

        if !cycle_complete {
            return Ok(None);
        }

        let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
        let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
        let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
        let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
        let rate_code = (self.nibbles[7] >> 1) & 0x03;
        let rate = MtcFrameRate::from_rate_code(rate_code)?;
        let base_tc = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
        let offset = if self.direction == TransportDirection::Reverse {
            -2
        } else {
            2
        };
        let adjusted_tc = base_tc.advance_frames(offset)?;
        let start_us = self.cycle_start_us.unwrap_or(timestamp_us);
        let cycle_duration_us = timestamp_us.saturating_sub(start_us);

        self.completed_cycles = self.completed_cycles.saturating_add(1);
        self.received_mask = 0;
        self.cycle_start_us = None;

        Ok(Some(AssembledFrame {
            timecode: adjusted_tc,
            direction: self.direction,
            completed_at_us: timestamp_us,
            cycle_duration_us,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChaseState {
    Unlocked,
    Acquiring,
    Locked,
    Freewheeling,
    Faulted,
}

impl ChaseState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "正在同步",
            Self::Locked => "已锁定追随",
            Self::Freewheeling => "自由滑行",
            Self::Faulted => "故障保护",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseConfig {
    pub sample_rate_hz: u32,
    pub lock_acquire_frames: u32,
    pub debounce_threshold_us: i64,
    pub soft_slew_threshold_us: i64,
    pub hard_relocate_threshold_us: i64,
    pub max_slew_ppm: i32,
    pub debounce_consecutive_jumps: u32,
    pub freewheel_enter_us: u64,
    pub unlock_timeout_us: u64,
    pub ema_alpha_permille: u16,
    pub max_audit_events: usize,
    pub expected_device_id: Option<u8>,
}

impl ChaseConfig {
    pub fn studio_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            lock_acquire_frames: 4,
            debounce_threshold_us: 2_000,
            soft_slew_threshold_us: 40_000,
            hard_relocate_threshold_us: 120_000,
            max_slew_ppm: 500,
            debounce_consecutive_jumps: 3,
            freewheel_enter_us: 250_000,
            unlock_timeout_us: 2_000_000,
            ema_alpha_permille: 200,
            max_audit_events: 128,
            expected_device_id: None,
        }
    }

    pub fn live_stage() -> Self {
        Self {
            sample_rate_hz: 48_000,
            lock_acquire_frames: 3,
            debounce_threshold_us: 3_500,
            soft_slew_threshold_us: 60_000,
            hard_relocate_threshold_us: 150_000,
            max_slew_ppm: 800,
            debounce_consecutive_jumps: 4,
            freewheel_enter_us: 400_000,
            unlock_timeout_us: 3_000_000,
            ema_alpha_permille: 150,
            max_audit_events: 128,
            expected_device_id: None,
        }
    }

    pub fn broadcast_strict() -> Self {
        Self {
            sample_rate_hz: 48_000,
            lock_acquire_frames: 6,
            debounce_threshold_us: 1_000,
            soft_slew_threshold_us: 20_000,
            hard_relocate_threshold_us: 60_000,
            max_slew_ppm: 250,
            debounce_consecutive_jumps: 2,
            freewheel_enter_us: 150_000,
            unlock_timeout_us: 1_000_000,
            ema_alpha_permille: 250,
            max_audit_events: 256,
            expected_device_id: None,
        }
    }

    pub fn validate(&self) -> Result<(), MtcError> {
        if self.sample_rate_hz == 0 {
            return Err(MtcError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.lock_acquire_frames == 0 {
            return Err(MtcError::InvalidConfig {
                reason: "锁定确认帧数必须大于 0",
            });
        }
        if self.debounce_threshold_us < 0
            || self.soft_slew_threshold_us <= self.debounce_threshold_us
            || self.hard_relocate_threshold_us < self.soft_slew_threshold_us
        {
            return Err(MtcError::InvalidConfig {
                reason: "防抖/微调/重定位阈值必须满足 0 <= 防抖 < 微调 <= 重定位",
            });
        }
        if self.max_slew_ppm <= 0 {
            return Err(MtcError::InvalidConfig {
                reason: "最大变速微调 ppm 必须大于 0",
            });
        }
        if self.debounce_consecutive_jumps == 0 {
            return Err(MtcError::InvalidConfig {
                reason: "防抖连续跳变确认次数必须大于 0",
            });
        }
        if self.freewheel_enter_us == 0 || self.unlock_timeout_us <= self.freewheel_enter_us {
            return Err(MtcError::InvalidConfig {
                reason: "失锁超时必须大于自由滑行进入时间且均为正数",
            });
        }
        if self.ema_alpha_permille == 0 || self.ema_alpha_permille > 1000 {
            return Err(MtcError::InvalidConfig {
                reason: "抖动平滑系数必须在 1..=1000 之间",
            });
        }
        if let Some(dev_id) = self.expected_device_id
            && dev_id > 0x7F
        {
            return Err(MtcError::InvalidConfig {
                reason: "期望设备编号不能超过 0x7F",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChaseAction {
    WaitForLock,
    HoldPhase,
    DebouncedGlitch {
        error_us: i64,
        consecutive_count: u32,
    },
    SlewAdjust {
        ppm: i32,
        error_us: i64,
    },
    HardRelocate {
        target: SmpteTimecode,
        error_us: i64,
    },
    FreewheelAdvance {
        estimated: SmpteTimecode,
    },
    IgnoredDevice {
        device_id: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseDecision {
    pub state: ChaseState,
    pub action: ChaseAction,
    pub active_timecode: Option<SmpteTimecode>,
    pub jitter_ema_us: u64,
    pub state_changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseAuditEvent {
    pub timestamp_us: u64,
    pub from_state: ChaseState,
    pub to_state: ChaseState,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseTelemetry {
    pub state: ChaseState,
    pub direction: TransportDirection,
    pub active_timecode: Option<SmpteTimecode>,
    pub total_quarter_frames: u64,
    pub total_full_frames: u64,
    pub completed_cycles: u64,
    pub discontinuities: u64,
    pub direction_flips: u64,
    pub debounced_glitches: u64,
    pub soft_slew_events: u64,
    pub hard_relocates: u64,
    pub ignored_full_frames: u64,
    pub jitter_ema_us: u64,
    pub peak_jitter_us: u64,
    pub max_abs_phase_error_us: u64,
    pub state_entry_counts: BTreeMap<ChaseState, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChaseEngine {
    config: ChaseConfig,
    assembler: QuarterFrameAssembler,
    state: ChaseState,
    active_timecode: Option<SmpteTimecode>,
    last_sync_us: Option<u64>,
    last_tick_us: Option<u64>,
    consecutive_good_frames: u32,
    consecutive_jump_frames: u32,
    last_period_us: Option<u64>,
    jitter_ema_us: u64,
    peak_jitter_us: u64,
    max_abs_phase_error_us: u64,
    total_full_frames: u64,
    debounced_glitches: u64,
    soft_slew_events: u64,
    hard_relocates: u64,
    ignored_full_frames: u64,
    state_entry_counts: BTreeMap<ChaseState, u64>,
    audit_log: VecDeque<ChaseAuditEvent>,
}

impl ChaseEngine {
    pub fn new(config: ChaseConfig) -> Result<Self, MtcError> {
        config.validate()?;
        let mut counts = BTreeMap::new();
        counts.insert(ChaseState::Unlocked, 1);
        Ok(Self {
            config,
            assembler: QuarterFrameAssembler::new(),
            state: ChaseState::Unlocked,
            active_timecode: None,
            last_sync_us: None,
            last_tick_us: None,
            consecutive_good_frames: 0,
            consecutive_jump_frames: 0,
            last_period_us: None,
            jitter_ema_us: 0,
            peak_jitter_us: 0,
            max_abs_phase_error_us: 0,
            total_full_frames: 0,
            debounced_glitches: 0,
            soft_slew_events: 0,
            hard_relocates: 0,
            ignored_full_frames: 0,
            state_entry_counts: counts,
            audit_log: VecDeque::new(),
        })
    }

    pub fn config(&self) -> &ChaseConfig {
        &self.config
    }

    pub fn state(&self) -> ChaseState {
        self.state
    }

    pub fn active_timecode(&self) -> Option<SmpteTimecode> {
        self.active_timecode
    }

    pub fn audit_log(&self) -> &VecDeque<ChaseAuditEvent> {
        &self.audit_log
    }

    pub fn reset(&mut self) {
        self.assembler.reset();
        self.state = ChaseState::Unlocked;
        self.active_timecode = None;
        self.last_sync_us = None;
        self.last_tick_us = None;
        self.consecutive_good_frames = 0;
        self.consecutive_jump_frames = 0;
        self.last_period_us = None;
        self.jitter_ema_us = 0;
        self.peak_jitter_us = 0;
        self.max_abs_phase_error_us = 0;
        self.total_full_frames = 0;
        self.debounced_glitches = 0;
        self.soft_slew_events = 0;
        self.hard_relocates = 0;
        self.ignored_full_frames = 0;
        self.state_entry_counts.clear();
        self.state_entry_counts.insert(ChaseState::Unlocked, 1);
        self.audit_log.clear();
    }

    fn record_transition(&mut self, next: ChaseState, timestamp_us: u64, reason_zh: &str) -> bool {
        if self.state == next {
            return false;
        }
        let from = self.state;
        self.state = next;
        let entry = self.state_entry_counts.entry(next).or_insert(0);
        *entry = entry.saturating_add(1);
        if self.config.max_audit_events > 0 {
            if self.audit_log.len() >= self.config.max_audit_events {
                self.audit_log.pop_front();
            }
            self.audit_log.push_back(ChaseAuditEvent {
                timestamp_us,
                from_state: from,
                to_state: next,
                reason_zh: String::from(reason_zh),
            });
        }
        true
    }

    fn update_jitter(&mut self, actual_period_us: u64, expected_period_us: u64) {
        let jitter = actual_period_us.abs_diff(expected_period_us);
        if jitter > self.peak_jitter_us {
            self.peak_jitter_us = jitter;
        }
        let alpha = u64::from(self.config.ema_alpha_permille);
        self.jitter_ema_us = (alpha * jitter + (1000 - alpha) * self.jitter_ema_us) / 1000;
    }

    fn estimate_expected_timecode(&self, now_us: u64) -> Option<SmpteTimecode> {
        let base_tc = self.active_timecode?;
        let last_us = self.last_sync_us?;
        let elapsed_us = now_us.saturating_sub(last_us);
        let dir_sign = if self.assembler.direction() == TransportDirection::Reverse {
            -1i64
        } else {
            1i64
        };
        let elapsed_frames =
            ((elapsed_us as f64) * base_tc.rate.exact_fps() / 1_000_000.0).round() as i64;
        base_tc
            .advance_frames(dir_sign.saturating_mul(elapsed_frames))
            .ok()
    }

    fn process_assembled_timecode(
        &mut self,
        incoming_tc: SmpteTimecode,
        now_us: u64,
        measured_period_us: Option<u64>,
    ) -> Result<ChaseDecision, MtcError> {
        let expected_tc = self.estimate_expected_timecode(now_us);
        if let Some(actual_period) = measured_period_us {
            self.update_jitter(actual_period, incoming_tc.rate.full_cycle_period_us());
            self.last_period_us = Some(actual_period);
        }

        let mut state_changed = false;
        let action = match self.state {
            ChaseState::Unlocked | ChaseState::Faulted => {
                self.active_timecode = Some(incoming_tc);
                self.last_sync_us = Some(now_us);
                self.consecutive_good_frames = 1;
                self.consecutive_jump_frames = 0;
                if self.config.lock_acquire_frames <= 1 {
                    state_changed =
                        self.record_transition(ChaseState::Locked, now_us, "单帧确认即刻锁定追随");
                    ChaseAction::HoldPhase
                } else {
                    state_changed =
                        self.record_transition(ChaseState::Acquiring, now_us, "检测到有效时间码");
                    ChaseAction::WaitForLock
                }
            }
            ChaseState::Acquiring => {
                self.active_timecode = Some(incoming_tc);
                self.last_sync_us = Some(now_us);
                self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
                self.consecutive_jump_frames = 0;
                if self.consecutive_good_frames >= self.config.lock_acquire_frames {
                    state_changed =
                        self.record_transition(ChaseState::Locked, now_us, "连续帧稳定，完成锁定");
                    ChaseAction::HoldPhase
                } else {
                    ChaseAction::WaitForLock
                }
            }
            ChaseState::Locked | ChaseState::Freewheeling => {
                let error_us = match expected_tc {
                    Some(exp) => incoming_tc.signed_delta_us(&exp)?,
                    None => 0,
                };
                let abs_err = error_us.unsigned_abs();
                if abs_err > self.max_abs_phase_error_us {
                    self.max_abs_phase_error_us = abs_err;
                }

                if self.state == ChaseState::Freewheeling {
                    state_changed = self.record_transition(
                        ChaseState::Locked,
                        now_us,
                        "信号恢复，退出自由滑行",
                    );
                }

                if abs_err <= self.config.debounce_threshold_us as u64 {
                    self.consecutive_jump_frames = 0;
                    self.active_timecode = Some(incoming_tc);
                    self.last_sync_us = Some(now_us);
                    ChaseAction::HoldPhase
                } else if abs_err <= self.config.soft_slew_threshold_us as u64 {
                    self.consecutive_jump_frames = 0;
                    self.soft_slew_events = self.soft_slew_events.saturating_add(1);
                    let denom = self.config.soft_slew_threshold_us.max(1);
                    let scaled = (i128::from(error_us) * i128::from(self.config.max_slew_ppm))
                        / i128::from(denom);
                    let ppm = scaled.clamp(
                        i128::from(-self.config.max_slew_ppm),
                        i128::from(self.config.max_slew_ppm),
                    ) as i32;
                    self.active_timecode = Some(incoming_tc);
                    self.last_sync_us = Some(now_us);
                    ChaseAction::SlewAdjust { ppm, error_us }
                } else if abs_err >= self.config.hard_relocate_threshold_us as u64 {
                    self.consecutive_jump_frames = self.consecutive_jump_frames.saturating_add(1);
                    if self.consecutive_jump_frames >= self.config.debounce_consecutive_jumps {
                        self.hard_relocates = self.hard_relocates.saturating_add(1);
                        self.consecutive_jump_frames = 0;
                        self.consecutive_good_frames = 1;
                        self.active_timecode = Some(incoming_tc);
                        self.last_sync_us = Some(now_us);
                        state_changed |= self.record_transition(
                            ChaseState::Acquiring,
                            now_us,
                            "确认大跨度跳变，执行硬重定位并重新锁定",
                        );
                        ChaseAction::HardRelocate {
                            target: incoming_tc,
                            error_us,
                        }
                    } else {
                        self.debounced_glitches = self.debounced_glitches.saturating_add(1);
                        ChaseAction::DebouncedGlitch {
                            error_us,
                            consecutive_count: self.consecutive_jump_frames,
                        }
                    }
                } else {
                    self.consecutive_jump_frames = self.consecutive_jump_frames.saturating_add(1);
                    if self.consecutive_jump_frames >= self.config.debounce_consecutive_jumps {
                        self.hard_relocates = self.hard_relocates.saturating_add(1);
                        self.consecutive_jump_frames = 0;
                        self.active_timecode = Some(incoming_tc);
                        self.last_sync_us = Some(now_us);
                        ChaseAction::HardRelocate {
                            target: incoming_tc,
                            error_us,
                        }
                    } else {
                        self.debounced_glitches = self.debounced_glitches.saturating_add(1);
                        ChaseAction::DebouncedGlitch {
                            error_us,
                            consecutive_count: self.consecutive_jump_frames,
                        }
                    }
                }
            }
        };

        Ok(ChaseDecision {
            state: self.state,
            action,
            active_timecode: self.active_timecode,
            jitter_ema_us: self.jitter_ema_us,
            state_changed,
        })
    }

    pub fn ingest_quarter_frame(
        &mut self,
        bytes: [u8; 2],
        now_us: u64,
    ) -> Result<ChaseDecision, MtcError> {
        let msg = QuarterFrameMessage::decode_bytes(bytes)?;
        let assembled = self.assembler.push_message(msg, now_us)?;
        if let Some(frame) = assembled {
            self.process_assembled_timecode(frame.timecode, now_us, Some(frame.cycle_duration_us))
        } else {
            Ok(ChaseDecision {
                state: self.state,
                action: match self.state {
                    ChaseState::Locked => ChaseAction::HoldPhase,
                    _ => ChaseAction::WaitForLock,
                },
                active_timecode: self.active_timecode,
                jitter_ema_us: self.jitter_ema_us,
                state_changed: false,
            })
        }
    }

    pub fn ingest_full_frame(
        &mut self,
        sysex: &[u8],
        now_us: u64,
    ) -> Result<ChaseDecision, MtcError> {
        if let Some(prev_us) = self.last_tick_us
            && now_us < prev_us
        {
            return Err(MtcError::NonMonotonicTimestamp {
                previous_us: prev_us,
                current_us: now_us,
            });
        }
        self.last_tick_us = Some(now_us);
        let msg = FullFrameMessage::decode(sysex)?;
        if let Some(expected) = self.config.expected_device_id
            && expected != 0x7F
            && msg.device_id != 0x7F
            && msg.device_id != expected
        {
            self.ignored_full_frames = self.ignored_full_frames.saturating_add(1);
            return Ok(ChaseDecision {
                state: self.state,
                action: ChaseAction::IgnoredDevice {
                    device_id: msg.device_id,
                },
                active_timecode: self.active_timecode,
                jitter_ema_us: self.jitter_ema_us,
                state_changed: false,
            });
        }
        self.total_full_frames = self.total_full_frames.saturating_add(1);
        self.assembler.reset();
        self.active_timecode = Some(msg.timecode);
        self.last_sync_us = Some(now_us);
        self.consecutive_jump_frames = 0;
        self.consecutive_good_frames = 1;
        let state_changed =
            self.record_transition(ChaseState::Acquiring, now_us, "收到全帧 SysEx 定位指令");
        self.hard_relocates = self.hard_relocates.saturating_add(1);
        Ok(ChaseDecision {
            state: self.state,
            action: ChaseAction::HardRelocate {
                target: msg.timecode,
                error_us: 0,
            },
            active_timecode: self.active_timecode,
            jitter_ema_us: self.jitter_ema_us,
            state_changed,
        })
    }

    pub fn tick(&mut self, now_us: u64) -> Result<ChaseDecision, MtcError> {
        if let Some(prev_us) = self.last_tick_us
            && now_us < prev_us
        {
            return Err(MtcError::NonMonotonicTimestamp {
                previous_us: prev_us,
                current_us: now_us,
            });
        }
        self.last_tick_us = Some(now_us);

        let Some(last_sync) = self.last_sync_us else {
            return Ok(ChaseDecision {
                state: self.state,
                action: ChaseAction::WaitForLock,
                active_timecode: self.active_timecode,
                jitter_ema_us: self.jitter_ema_us,
                state_changed: false,
            });
        };

        let silence_us = now_us.saturating_sub(last_sync);
        if silence_us >= self.config.unlock_timeout_us {
            let changed = self.record_transition(
                ChaseState::Unlocked,
                now_us,
                "MTC 信号超时丢失，已解除锁定",
            );
            self.consecutive_good_frames = 0;
            self.consecutive_jump_frames = 0;
            return Ok(ChaseDecision {
                state: self.state,
                action: ChaseAction::WaitForLock,
                active_timecode: self.active_timecode,
                jitter_ema_us: self.jitter_ema_us,
                state_changed: changed,
            });
        }

        if silence_us >= self.config.freewheel_enter_us
            && (self.state == ChaseState::Locked || self.state == ChaseState::Freewheeling)
        {
            let changed = self.record_transition(
                ChaseState::Freewheeling,
                now_us,
                "MTC 短暂中断，进入自由滑行保持",
            );
            let estimated = self
                .estimate_expected_timecode(now_us)
                .unwrap_or_else(|| SmpteTimecode::zero(MtcFrameRate::Fps30NonDrop));
            return Ok(ChaseDecision {
                state: self.state,
                action: ChaseAction::FreewheelAdvance { estimated },
                active_timecode: Some(estimated),
                jitter_ema_us: self.jitter_ema_us,
                state_changed: changed,
            });
        }

        Ok(ChaseDecision {
            state: self.state,
            action: match self.state {
                ChaseState::Locked => ChaseAction::HoldPhase,
                _ => ChaseAction::WaitForLock,
            },
            active_timecode: self.active_timecode,
            jitter_ema_us: self.jitter_ema_us,
            state_changed: false,
        })
    }

    pub fn telemetry(&self) -> ChaseTelemetry {
        ChaseTelemetry {
            state: self.state,
            direction: self.assembler.direction(),
            active_timecode: self.active_timecode,
            total_quarter_frames: self.assembler.total_messages(),
            total_full_frames: self.total_full_frames,
            completed_cycles: self.assembler.completed_cycles(),
            discontinuities: self.assembler.discontinuities(),
            direction_flips: self.assembler.direction_flips(),
            debounced_glitches: self.debounced_glitches,
            soft_slew_events: self.soft_slew_events,
            hard_relocates: self.hard_relocates,
            ignored_full_frames: self.ignored_full_frames,
            jitter_ema_us: self.jitter_ema_us,
            peak_jitter_us: self.peak_jitter_us,
            max_abs_phase_error_us: self.max_abs_phase_error_us,
            state_entry_counts: self.state_entry_counts.clone(),
        }
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let feed_u64 = |state: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                *state ^= u64::from(b);
                *state = state.wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed_u64(&mut h, u64::from(self.config.sample_rate_hz));
        feed_u64(&mut h, u64::from(self.config.lock_acquire_frames));
        feed_u64(&mut h, self.config.debounce_threshold_us as u64);
        feed_u64(&mut h, self.config.soft_slew_threshold_us as u64);
        feed_u64(&mut h, self.config.hard_relocate_threshold_us as u64);
        feed_u64(&mut h, self.config.max_slew_ppm as u64);
        feed_u64(&mut h, self.assembler.total_messages());
        feed_u64(&mut h, self.assembler.completed_cycles());
        feed_u64(&mut h, self.debounced_glitches);
        feed_u64(&mut h, self.soft_slew_events);
        feed_u64(&mut h, self.hard_relocates);
        feed_u64(&mut h, self.jitter_ema_us);
        h
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MtcChaseHub {
    sessions: BTreeMap<String, ChaseEngine>,
    muted_sessions: BTreeSet<String>,
}

impl MtcChaseHub {
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
            muted_sessions: BTreeSet::new(),
        }
    }

    pub fn register_session(
        &mut self,
        session_id: &str,
        config: ChaseConfig,
    ) -> Result<(), MtcError> {
        if session_id.trim().is_empty() {
            return Err(MtcError::EmptySessionId);
        }
        if self.sessions.contains_key(session_id) {
            return Err(MtcError::DuplicateSession {
                session_id: String::from(session_id),
            });
        }
        let engine = ChaseEngine::new(config)?;
        self.sessions.insert(String::from(session_id), engine);
        Ok(())
    }

    pub fn unregister_session(&mut self, session_id: &str) -> Result<(), MtcError> {
        if self.sessions.remove(session_id).is_none() {
            return Err(MtcError::SessionNotFound {
                session_id: String::from(session_id),
            });
        }
        self.muted_sessions.remove(session_id);
        Ok(())
    }

    pub fn set_session_muted(&mut self, session_id: &str, muted: bool) -> Result<(), MtcError> {
        if !self.sessions.contains_key(session_id) {
            return Err(MtcError::SessionNotFound {
                session_id: String::from(session_id),
            });
        }
        if muted {
            self.muted_sessions.insert(String::from(session_id));
        } else {
            self.muted_sessions.remove(session_id);
        }
        Ok(())
    }

    pub fn is_session_muted(&self, session_id: &str) -> bool {
        self.muted_sessions.contains(session_id)
    }

    pub fn ingest_quarter_frame_for(
        &mut self,
        session_id: &str,
        bytes: [u8; 2],
        now_us: u64,
    ) -> Result<Option<ChaseDecision>, MtcError> {
        if !self.sessions.contains_key(session_id) {
            return Err(MtcError::SessionNotFound {
                session_id: String::from(session_id),
            });
        }
        if self.muted_sessions.contains(session_id) {
            return Ok(None);
        }
        let engine = match self.sessions.get_mut(session_id) {
            Some(e) => e,
            None => {
                return Err(MtcError::SessionNotFound {
                    session_id: String::from(session_id),
                });
            }
        };
        engine.ingest_quarter_frame(bytes, now_us).map(Some)
    }

    pub fn ingest_full_frame_for(
        &mut self,
        session_id: &str,
        sysex: &[u8],
        now_us: u64,
    ) -> Result<Option<ChaseDecision>, MtcError> {
        if !self.sessions.contains_key(session_id) {
            return Err(MtcError::SessionNotFound {
                session_id: String::from(session_id),
            });
        }
        if self.muted_sessions.contains(session_id) {
            return Ok(None);
        }
        let engine = match self.sessions.get_mut(session_id) {
            Some(e) => e,
            None => {
                return Err(MtcError::SessionNotFound {
                    session_id: String::from(session_id),
                });
            }
        };
        engine.ingest_full_frame(sysex, now_us).map(Some)
    }

    pub fn tick_all(&mut self, now_us: u64) -> Result<BTreeMap<String, ChaseDecision>, MtcError> {
        let mut out = BTreeMap::new();
        for (id, engine) in &mut self.sessions {
            let decision = engine.tick(now_us)?;
            out.insert(id.clone(), decision);
        }
        Ok(out)
    }

    pub fn session_telemetry(&self, session_id: &str) -> Result<ChaseTelemetry, MtcError> {
        let engine = self
            .sessions
            .get(session_id)
            .ok_or_else(|| MtcError::SessionNotFound {
                session_id: String::from(session_id),
            })?;
        Ok(engine.telemetry())
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn hub_checksum(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (id, engine) in &self.sessions {
            for b in id.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            for b in engine.checksum_fnv1a64().to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            let muted_flag = u64::from(self.muted_sessions.contains(id));
            h ^= muted_flag;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    pub fn summary_report_zh(&self) -> String {
        let mut lines = Vec::with_capacity(self.sessions.len() + 1);
        lines.push(format!(
            "MTC 追随中心概览：共 {} 个会话，已静音 {} 个会话",
            self.sessions.len(),
            self.muted_sessions.len()
        ));
        for (id, engine) in &self.sessions {
            let tc_text = engine
                .active_timecode()
                .map(|tc| tc.format_display())
                .unwrap_or_else(|| String::from("--:--:--:--"));
            let mute_tag = if self.muted_sessions.contains(id) {
                "静音"
            } else {
                "激活"
            };
            let t = engine.telemetry();
            lines.push(format!(
                "- [{id}] ({mute_tag}) 状态={} 方向={} 时间码={tc_text} 抖动EMA={}us 防抖拦截={} 硬重定位={}",
                t.state.label_zh(),
                t.direction.label_zh(),
                t.jitter_ema_us,
                t.debounced_glitches,
                t.hard_relocates
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
