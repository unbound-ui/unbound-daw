use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DROP_FRAME_FRAMES_PER_TEN_MINUTES: u64 = 17_982;
const DROP_FRAME_FRAMES_PER_MINUTE_AFTER_ZERO: u64 = 1_798;
const DROP_FRAME_FRAMES_PER_DAY: u64 = 2_589_408;
const LTC_FORWARD_SYNC_WORD: u16 = 0xBFFC;
const LTC_REVERSE_SYNC_WORD: u16 = 0x3FFD;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_AUDIT_LOG_ENTRIES: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum TimecodeSyncError {
    InvalidTimecodeComponent {
        field: String,
        value: u32,
        max: u32,
    },
    DropFrameIllegalTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidConfig {
        detail: String,
    },
    InvalidMtcQuarterFrame {
        piece_index: u8,
        detail: String,
    },
    InvalidMtcFullFrame {
        detail: String,
    },
    InvalidLtcWord {
        detail: String,
    },
    SamplePositionOutOfRange {
        sample_position: f64,
    },
    FrameNumberOutOfRange {
        frame_number: u64,
        max_frames_per_day: u64,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    SourceMismatch {
        expected: TimecodeSourceKind,
        actual: TimecodeSourceKind,
    },
    FrameRateMismatch {
        expected: SmpteFrameRate,
        actual: SmpteFrameRate,
    },
    PresetNotFound {
        preset_id: String,
    },
}

impl fmt::Display for TimecodeSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(
                    f,
                    "时间码字段「{}」取值 {} 超出允许上限 {}",
                    field, value, max
                )
            }
            Self::DropFrameIllegalTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "非法的 29.97 丢帧时间码 {:02}:{:02}:{:02};{:02}：非整十分钟边界必须跳过第 0、1 帧",
                hours, minutes, seconds, frames
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "不支持的音频采样率 {} Hz，允许范围为 8000 至 384000 Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidConfig { detail } => write!(f, "时间码同步规范配置无效：{}", detail),
            Self::InvalidMtcQuarterFrame {
                piece_index,
                detail,
            } => {
                write!(
                    f,
                    "MTC 四分之一帧（片索引 {}）非法：{}",
                    piece_index, detail
                )
            }
            Self::InvalidMtcFullFrame { detail } => {
                write!(f, "MTC 完整帧系统独占消息非法：{}", detail)
            }
            Self::InvalidLtcWord { detail } => write!(f, "LTC 80 位双相帧校验失败：{}", detail),
            Self::SamplePositionOutOfRange { sample_position } => {
                write!(
                    f,
                    "采样点位置 {:.3} 非法或超出有限数值范围",
                    sample_position
                )
            }
            Self::FrameNumberOutOfRange {
                frame_number,
                max_frames_per_day,
            } => {
                write!(
                    f,
                    "绝对帧号 {} 超出 24 小时总帧数上限 {}",
                    frame_number, max_frames_per_day
                )
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "宿主单调时间戳倒退：上次 {} 微秒，本次 {} 微秒",
                    previous_us, current_us
                )
            }
            Self::SourceMismatch { expected, actual } => write!(
                f,
                "时间码输入源不匹配：当前配置为「{}」，实际收到「{}」",
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::FrameRateMismatch { expected, actual } => write!(
                f,
                "时间码帧率不匹配：期望「{}」，实际收到「{}」",
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到编号为「{}」的时间码同步预设", preset_id)
            }
        }
    }
}

impl Error for TimecodeSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997DropFrame,
    Fps30,
}

impl SmpteFrameRate {
    pub fn all() -> [Self; 5] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997DropFrame,
            Self::Fps30,
        ]
    }

    pub fn nominal_fps(&self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997DropFrame | Self::Fps30 => 30,
        }
    }

    pub fn exact_fps_rational(&self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997DropFrame => (30_000, 1_001),
            Self::Fps30 => (30, 1),
        }
    }

    pub fn exact_fps(&self) -> f64 {
        let (num, den) = self.exact_fps_rational();
        (num as f64) / (den as f64)
    }

    pub fn is_drop_frame(&self) -> bool {
        matches!(self, Self::Fps2997DropFrame)
    }

    pub fn is_pull_down(&self) -> bool {
        matches!(self, Self::Fps23976 | Self::Fps2997DropFrame)
    }

    pub fn mtc_rate_code(&self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997DropFrame => 2,
            Self::Fps30 => 3,
        }
    }

    pub fn from_mtc_rate_code(
        code: u8,
        prefer_pulldown_24: bool,
    ) -> Result<Self, TimecodeSyncError> {
        match code {
            0 => Ok(if prefer_pulldown_24 {
                Self::Fps23976
            } else {
                Self::Fps24
            }),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997DropFrame),
            3 => Ok(Self::Fps30),
            other => Err(TimecodeSyncError::InvalidMtcQuarterFrame {
                piece_index: 7,
                detail: format!("未知的 MTC 帧率编码 {}", other),
            }),
        }
    }

    pub fn frames_per_day(&self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps24 => 2_073_600,
            Self::Fps25 => 2_160_000,
            Self::Fps2997DropFrame => DROP_FRAME_FRAMES_PER_DAY,
            Self::Fps30 => 2_592_000,
        }
    }

    pub fn frame_duration_us(&self) -> f64 {
        let (num, den) = self.exact_fps_rational();
        1_000_000.0 * (den as f64) / (num as f64)
    }

    pub fn samples_per_frame(&self, sample_rate_hz: u32) -> Result<f64, TimecodeSyncError> {
        validate_sample_rate(sample_rate_hz)?;
        let (num, den) = self.exact_fps_rational();
        Ok((sample_rate_hz as f64) * (den as f64) / (num as f64))
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（影视下拉非丢帧）",
            Self::Fps24 => "24 帧/秒（标准电影非丢帧）",
            Self::Fps25 => "25 帧/秒（PAL/EBU 非丢帧）",
            Self::Fps2997DropFrame => "29.97 帧/秒（NTSC 丢帧 DF）",
            Self::Fps30 => "30 帧/秒（标准非丢帧）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    ) -> Result<Self, TimecodeSyncError> {
        if hours >= 24 {
            return Err(TimecodeSyncError::InvalidTimecodeComponent {
                field: "小时".to_string(),
                value: u32::from(hours),
                max: 23,
            });
        }
        if minutes >= 60 {
            return Err(TimecodeSyncError::InvalidTimecodeComponent {
                field: "分钟".to_string(),
                value: u32::from(minutes),
                max: 59,
            });
        }
        if seconds >= 60 {
            return Err(TimecodeSyncError::InvalidTimecodeComponent {
                field: "秒".to_string(),
                value: u32::from(seconds),
                max: 59,
            });
        }
        let max_frame = rate.nominal_fps() - 1;
        if u32::from(frames) > max_frame {
            return Err(TimecodeSyncError::InvalidTimecodeComponent {
                field: "帧".to_string(),
                value: u32::from(frames),
                max: max_frame,
            });
        }
        if rate.is_drop_frame() && seconds == 0 && (minutes % 10) != 0 && frames < 2 {
            return Err(TimecodeSyncError::DropFrameIllegalTimecode {
                hours,
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn zero(rate: SmpteFrameRate) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            rate,
        }
    }

    pub fn is_drop_minute_boundary(&self) -> bool {
        self.rate.is_drop_frame() && self.seconds == 0 && (self.minutes % 10) != 0
    }

    pub fn to_frame_number(&self) -> u64 {
        let (h, m, s, f) = (
            u64::from(self.hours),
            u64::from(self.minutes),
            u64::from(self.seconds),
            u64::from(self.frames),
        );
        if self.rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            ((h * 3_600) + (m * 60) + s) * 30 + f - dropped
        } else {
            ((h * 3_600) + (m * 60) + s) * u64::from(self.rate.nominal_fps()) + f
        }
    }

    pub fn from_frame_number(
        frame_number: u64,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeSyncError> {
        let max_day = rate.frames_per_day();
        if frame_number >= max_day {
            return Err(TimecodeSyncError::FrameNumberOutOfRange {
                frame_number,
                max_frames_per_day: max_day,
            });
        }
        let adjusted = if rate.is_drop_frame() {
            let ten_min_blocks = frame_number / DROP_FRAME_FRAMES_PER_TEN_MINUTES;
            let rem = frame_number % DROP_FRAME_FRAMES_PER_TEN_MINUTES;
            let extra = if rem < 2 {
                0
            } else {
                2 * ((rem - 2) / DROP_FRAME_FRAMES_PER_MINUTE_AFTER_ZERO)
            };
            frame_number + 18 * ten_min_blocks + extra
        } else {
            frame_number
        };
        let fps = u64::from(rate.nominal_fps());
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn advance_frames(&self, delta: i64) -> Self {
        let day = self.rate.frames_per_day() as i128;
        let wrapped = (self.to_frame_number() as i128 + i128::from(delta)).rem_euclid(day) as u64;
        match Self::from_frame_number(wrapped, self.rate) {
            Ok(tc) => tc,
            Err(_) => Self::zero(self.rate),
        }
    }

    pub fn signed_frame_delta(&self, target: &Self) -> Result<i64, TimecodeSyncError> {
        if self.rate != target.rate {
            return Err(TimecodeSyncError::FrameRateMismatch {
                expected: self.rate,
                actual: target.rate,
            });
        }
        let day = self.rate.frames_per_day() as i64;
        let half_day = day / 2;
        let mut diff = (target.to_frame_number() as i64) - (self.to_frame_number() as i64);
        if diff > half_day {
            diff -= day;
        } else if diff < -half_day {
            diff += day;
        }
        Ok(diff)
    }

    pub fn to_seconds(&self) -> f64 {
        (self.to_frame_number() as f64) / self.rate.exact_fps()
    }

    pub fn to_sample_position(&self, sample_rate_hz: u32) -> Result<f64, TimecodeSyncError> {
        Ok((self.to_frame_number() as f64) * self.rate.samples_per_frame(sample_rate_hz)?)
    }

    pub fn from_sample_position(
        sample_position: f64,
        sample_rate_hz: u32,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeSyncError> {
        if !sample_position.is_finite() || sample_position < 0.0 {
            return Err(TimecodeSyncError::SamplePositionOutOfRange { sample_position });
        }
        let spf = rate.samples_per_frame(sample_rate_hz)?;
        let raw_frames = (sample_position / spf).floor() as u64;
        Self::from_frame_number(raw_frames % rate.frames_per_day(), rate)
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeSourceKind {
    LtcAudio,
    MtcMidi,
    InternalMaster,
}

impl TimecodeSourceKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LtcAudio => "外部 LTC 音频时间码",
            Self::MtcMidi => "外部 MTC 四分之一帧时间码",
            Self::InternalMaster => "内部主时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MtcDirection {
    Unknown,
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrameMessage {
    pub piece_index: u8,
    pub nibble: u8,
    pub timestamp_us: u64,
}

impl MtcQuarterFrameMessage {
    pub fn from_midi_data_byte(
        data_byte: u8,
        timestamp_us: u64,
    ) -> Result<Self, TimecodeSyncError> {
        if (data_byte & 0x80) != 0 {
            return Err(TimecodeSyncError::InvalidMtcQuarterFrame {
                piece_index: (data_byte >> 4) & 0x07,
                detail: "MIDI 数据字节最高位必须为 0".to_string(),
            });
        }
        Ok(Self {
            piece_index: (data_byte >> 4) & 0x07,
            nibble: data_byte & 0x0F,
            timestamp_us,
        })
    }

    pub fn to_midi_data_byte(&self) -> u8 {
        ((self.piece_index & 0x07) << 4) | (self.nibble & 0x0F)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcFullFrameMessage {
    pub timecode: SmpteTimecode,
    pub timestamp_us: u64,
    pub device_channel: u8,
}

impl MtcFullFrameMessage {
    pub fn from_sysex(
        bytes: &[u8],
        timestamp_us: u64,
        prefer_pulldown_24: bool,
    ) -> Result<Self, TimecodeSyncError> {
        if bytes.len() != 10 {
            return Err(TimecodeSyncError::InvalidMtcFullFrame {
                detail: format!("长度必须为 10 字节，实际收到 {} 字节", bytes.len()),
            });
        }
        if bytes[0] != 0xF0
            || bytes[1] != 0x7F
            || bytes[3] != 0x01
            || bytes[4] != 0x01
            || bytes[9] != 0xF7
        {
            return Err(TimecodeSyncError::InvalidMtcFullFrame {
                detail: "系统独占头尾或子标识字节不符合 SMPTE MTC 完整帧规范".to_string(),
            });
        }
        let rate = SmpteFrameRate::from_mtc_rate_code((bytes[5] >> 5) & 0x03, prefer_pulldown_24)?;
        let timecode = SmpteTimecode::new(
            bytes[5] & 0x1F,
            bytes[6] & 0x3F,
            bytes[7] & 0x3F,
            bytes[8] & 0x1F,
            rate,
        )?;
        Ok(Self {
            timecode,
            timestamp_us,
            device_channel: bytes[2],
        })
    }

    pub fn to_sysex(&self) -> [u8; 10] {
        let hr_byte =
            ((self.timecode.rate.mtc_rate_code() & 0x03) << 5) | (self.timecode.hours & 0x1F);
        [
            0xF0,
            0x7F,
            self.device_channel & 0x7F,
            0x01,
            0x01,
            hr_byte,
            self.timecode.minutes & 0x3F,
            self.timecode.seconds & 0x3F,
            self.timecode.frames & 0x1F,
            0xF7,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcDecodedEvent {
    QuarterFrameAssembled {
        raw_timecode: SmpteTimecode,
        compensated_timecode: SmpteTimecode,
        direction: MtcDirection,
        timestamp_us: u64,
        span_us: u64,
    },
    FullFrameLocate {
        timecode: SmpteTimecode,
        timestamp_us: u64,
        device_channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MtcReassemblerConfig {
    pub prefer_pulldown_24: bool,
    pub max_quarter_frame_gap_us: u64,
    pub apply_two_frame_compensation: bool,
}

impl Default for MtcReassemblerConfig {
    fn default() -> Self {
        Self {
            prefer_pulldown_24: false,
            max_quarter_frame_gap_us: 60_000,
            apply_two_frame_compensation: true,
        }
    }
}

impl MtcReassemblerConfig {
    pub fn validate(&self) -> Result<(), TimecodeSyncError> {
        if !(2_000..=500_000).contains(&self.max_quarter_frame_gap_us) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "MTC 四分之一帧最大允许间隔必须在 2000 至 500000 微秒之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MtcReassembler {
    config: MtcReassemblerConfig,
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece_index: Option<u8>,
    last_timestamp_us: Option<u64>,
    cycle_start_timestamp_us: Option<u64>,
    direction: MtcDirection,
    assembled_frames: u64,
    full_frame_locates: u64,
    out_of_order_resets: u64,
    timeout_resets: u64,
}

impl MtcReassembler {
    pub fn new(config: MtcReassemblerConfig) -> Result<Self, TimecodeSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            nibbles: [0; 8],
            received_mask: 0,
            last_piece_index: None,
            last_timestamp_us: None,
            cycle_start_timestamp_us: None,
            direction: MtcDirection::Unknown,
            assembled_frames: 0,
            full_frame_locates: 0,
            out_of_order_resets: 0,
            timeout_resets: 0,
        })
    }

    pub fn encode_timecode_to_quarter_frames(
        tc: SmpteTimecode,
        base_timestamp_us: u64,
        direction: MtcDirection,
    ) -> [MtcQuarterFrameMessage; 8] {
        let qf_us = (tc.rate.frame_duration_us() / 4.0).round() as u64;
        let hr_msn = ((tc.rate.mtc_rate_code() & 0x03) << 1) | ((tc.hours >> 4) & 0x01);
        let raw_nibbles = [
            tc.frames & 0x0F,
            (tc.frames >> 4) & 0x01,
            tc.seconds & 0x0F,
            (tc.seconds >> 4) & 0x03,
            tc.minutes & 0x0F,
            (tc.minutes >> 4) & 0x03,
            tc.hours & 0x0F,
            hr_msn,
        ];
        let mut out = [MtcQuarterFrameMessage {
            piece_index: 0,
            nibble: 0,
            timestamp_us: 0,
        }; 8];
        for (slot, item) in out.iter_mut().enumerate() {
            let piece = match direction {
                MtcDirection::Reverse => (7 - slot) as u8,
                MtcDirection::Forward | MtcDirection::Unknown => slot as u8,
            };
            *item = MtcQuarterFrameMessage {
                piece_index: piece,
                nibble: raw_nibbles[usize::from(piece)],
                timestamp_us: base_timestamp_us + (slot as u64) * qf_us,
            };
        }
        out
    }

    pub fn reset_partial(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.last_piece_index = None;
        self.cycle_start_timestamp_us = None;
        self.direction = MtcDirection::Unknown;
    }

    pub fn direction(&self) -> MtcDirection {
        self.direction
    }

    pub fn assembled_frames(&self) -> u64 {
        self.assembled_frames
    }

    pub fn out_of_order_resets(&self) -> u64 {
        self.out_of_order_resets
    }

    pub fn timeout_resets(&self) -> u64 {
        self.timeout_resets
    }

    pub fn full_frame_locates(&self) -> u64 {
        self.full_frame_locates
    }

    pub fn received_mask(&self) -> u8 {
        self.received_mask
    }

    pub fn apply_full_frame(
        &mut self,
        full: MtcFullFrameMessage,
    ) -> Result<MtcDecodedEvent, TimecodeSyncError> {
        if let Some(prev_us) = self.last_timestamp_us {
            if full.timestamp_us < prev_us {
                return Err(TimecodeSyncError::NonMonotonicTimestamp {
                    previous_us: prev_us,
                    current_us: full.timestamp_us,
                });
            }
        }
        self.reset_partial();
        self.last_timestamp_us = Some(full.timestamp_us);
        self.full_frame_locates += 1;
        Ok(MtcDecodedEvent::FullFrameLocate {
            timecode: full.timecode,
            timestamp_us: full.timestamp_us,
            device_channel: full.device_channel,
        })
    }

    pub fn push_quarter_frame(
        &mut self,
        msg: MtcQuarterFrameMessage,
    ) -> Result<Option<MtcDecodedEvent>, TimecodeSyncError> {
        if msg.piece_index > 7 {
            return Err(TimecodeSyncError::InvalidMtcQuarterFrame {
                piece_index: msg.piece_index,
                detail: "片索引必须位于 0 至 7 之间".to_string(),
            });
        }
        if msg.nibble > 0x0F {
            return Err(TimecodeSyncError::InvalidMtcQuarterFrame {
                piece_index: msg.piece_index,
                detail: "四位半字节载荷不能大于 15".to_string(),
            });
        }
        if let Some(prev_us) = self.last_timestamp_us {
            if msg.timestamp_us < prev_us {
                return Err(TimecodeSyncError::NonMonotonicTimestamp {
                    previous_us: prev_us,
                    current_us: msg.timestamp_us,
                });
            }
            if self.received_mask != 0
                && (msg.timestamp_us - prev_us) > self.config.max_quarter_frame_gap_us
            {
                self.reset_partial();
                self.timeout_resets += 1;
            }
        }

        if let Some(prev_piece) = self.last_piece_index {
            if msg.piece_index == (prev_piece + 1) % 8 {
                if self.direction == MtcDirection::Reverse {
                    self.reset_partial();
                    self.out_of_order_resets += 1;
                }
                self.direction = MtcDirection::Forward;
            } else if msg.piece_index == (prev_piece + 7) % 8 {
                if self.direction == MtcDirection::Forward {
                    self.reset_partial();
                    self.out_of_order_resets += 1;
                }
                self.direction = MtcDirection::Reverse;
            } else {
                self.reset_partial();
                self.out_of_order_resets += 1;
            }
        }

        if self.received_mask == 0 {
            self.cycle_start_timestamp_us = Some(msg.timestamp_us);
        }
        self.nibbles[usize::from(msg.piece_index)] = msg.nibble;
        self.received_mask |= 1u8 << msg.piece_index;
        self.last_piece_index = Some(msg.piece_index);
        self.last_timestamp_us = Some(msg.timestamp_us);

        let complete = match self.direction {
            MtcDirection::Forward => self.received_mask == 0xFF && msg.piece_index == 7,
            MtcDirection::Reverse => self.received_mask == 0xFF && msg.piece_index == 0,
            MtcDirection::Unknown => false,
        };
        if !complete {
            return Ok(None);
        }

        let frames = ((self.nibbles[1] & 0x01) << 4) | (self.nibbles[0] & 0x0F);
        let seconds = ((self.nibbles[3] & 0x03) << 4) | (self.nibbles[2] & 0x0F);
        let minutes = ((self.nibbles[5] & 0x03) << 4) | (self.nibbles[4] & 0x0F);
        let hours = ((self.nibbles[7] & 0x01) << 4) | (self.nibbles[6] & 0x0F);
        let rate = SmpteFrameRate::from_mtc_rate_code(
            (self.nibbles[7] >> 1) & 0x03,
            self.config.prefer_pulldown_24,
        )?;
        let raw_timecode = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
        let compensated_timecode = if self.config.apply_two_frame_compensation {
            match self.direction {
                MtcDirection::Forward => raw_timecode.advance_frames(2),
                MtcDirection::Reverse => raw_timecode.advance_frames(-2),
                MtcDirection::Unknown => raw_timecode,
            }
        } else {
            raw_timecode
        };
        let start_us = match self.cycle_start_timestamp_us {
            Some(ts) => ts,
            None => msg.timestamp_us,
        };
        let span_us = msg.timestamp_us.saturating_sub(start_us);
        let direction = self.direction;

        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.cycle_start_timestamp_us = None;
        self.assembled_frames += 1;

        Ok(Some(MtcDecodedEvent::QuarterFrameAssembled {
            raw_timecode,
            compensated_timecode,
            direction,
            timestamp_us: msg.timestamp_us,
            span_us,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LtcDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LtcBitStreamFrame {
    pub bytes: [u8; 10],
    pub timestamp_us: u64,
    pub measured_bit_period_us: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LtcDecodedFrame {
    pub timecode: SmpteTimecode,
    pub user_bits: [u8; 4],
    pub drop_frame_flag: bool,
    pub color_frame_flag: bool,
    pub direction: LtcDirection,
    pub parity_valid: bool,
    pub timestamp_us: u64,
    pub measured_bit_period_us: f64,
}

impl LtcBitStreamFrame {
    pub fn encode(
        tc: SmpteTimecode,
        user_bits: [u8; 4],
        color_frame_flag: bool,
        timestamp_us: u64,
    ) -> Self {
        let mut bytes = [0u8; 10];
        write_ltc_bits(&mut bytes, 0, tc.frames % 10, 4);
        write_ltc_bits(&mut bytes, 4, user_bits[0] & 0x0F, 4);
        write_ltc_bits(&mut bytes, 8, tc.frames / 10, 2);
        set_ltc_bit(&mut bytes, 10, tc.rate.is_drop_frame());
        set_ltc_bit(&mut bytes, 11, color_frame_flag);
        write_ltc_bits(&mut bytes, 12, (user_bits[0] >> 4) & 0x0F, 4);

        write_ltc_bits(&mut bytes, 16, tc.seconds % 10, 4);
        write_ltc_bits(&mut bytes, 20, user_bits[1] & 0x0F, 4);
        write_ltc_bits(&mut bytes, 24, tc.seconds / 10, 3);
        write_ltc_bits(&mut bytes, 28, (user_bits[1] >> 4) & 0x0F, 4);

        write_ltc_bits(&mut bytes, 32, tc.minutes % 10, 4);
        write_ltc_bits(&mut bytes, 36, user_bits[2] & 0x0F, 4);
        write_ltc_bits(&mut bytes, 40, tc.minutes / 10, 3);
        write_ltc_bits(&mut bytes, 44, (user_bits[2] >> 4) & 0x0F, 4);

        write_ltc_bits(&mut bytes, 48, tc.hours % 10, 4);
        write_ltc_bits(&mut bytes, 52, user_bits[3] & 0x0F, 4);
        write_ltc_bits(&mut bytes, 56, tc.hours / 10, 2);
        write_ltc_bits(&mut bytes, 60, (user_bits[3] >> 4) & 0x0F, 4);

        for bit_idx in 0..16 {
            set_ltc_bit(
                &mut bytes,
                64 + bit_idx,
                ((LTC_FORWARD_SYNC_WORD >> bit_idx) & 1) != 0,
            );
        }

        let parity_bit_pos = if tc.rate == SmpteFrameRate::Fps25 {
            59
        } else {
            27
        };
        if (count_ltc_ones(&bytes) % 2) != 0 {
            set_ltc_bit(&mut bytes, parity_bit_pos, true);
        }

        Self {
            bytes,
            timestamp_us,
            measured_bit_period_us: tc.rate.frame_duration_us() / 80.0,
        }
    }

    pub fn reversed_bit_order(&self) -> Self {
        let mut rev = [0u8; 10];
        for idx in 0..80 {
            set_ltc_bit(&mut rev, 79 - idx, get_ltc_bit(&self.bytes, idx));
        }
        Self {
            bytes: rev,
            timestamp_us: self.timestamp_us,
            measured_bit_period_us: self.measured_bit_period_us,
        }
    }

    pub fn decode(
        &self,
        expected_rate: SmpteFrameRate,
    ) -> Result<LtcDecodedFrame, TimecodeSyncError> {
        if !self.measured_bit_period_us.is_finite() || self.measured_bit_period_us <= 0.0 {
            return Err(TimecodeSyncError::InvalidLtcWord {
                detail: "实测 LTC 比特周期必须为正有限值".to_string(),
            });
        }
        let tail_sync = read_ltc_u16(&self.bytes, 64);
        let head_sync = read_ltc_u16(&self.bytes, 0);
        let (canonical, direction) = if tail_sync == LTC_FORWARD_SYNC_WORD {
            (self.bytes, LtcDirection::Forward)
        } else if head_sync == LTC_REVERSE_SYNC_WORD {
            (self.reversed_bit_order().bytes, LtcDirection::Reverse)
        } else {
            return Err(TimecodeSyncError::InvalidLtcWord {
                detail: format!(
                    "同步字不匹配：尾部 0x{:04X}、头部 0x{:04X}，未命中正向 0xBFFC 或反向 0x3FFD",
                    tail_sync, head_sync
                ),
            });
        };

        let (f_u, f_t) = (
            read_ltc_bits(&canonical, 0, 4),
            read_ltc_bits(&canonical, 8, 2),
        );
        let (s_u, s_t) = (
            read_ltc_bits(&canonical, 16, 4),
            read_ltc_bits(&canonical, 24, 3),
        );
        let (m_u, m_t) = (
            read_ltc_bits(&canonical, 32, 4),
            read_ltc_bits(&canonical, 40, 3),
        );
        let (h_u, h_t) = (
            read_ltc_bits(&canonical, 48, 4),
            read_ltc_bits(&canonical, 56, 2),
        );
        if f_u > 9 || s_u > 9 || m_u > 9 || h_u > 9 {
            return Err(TimecodeSyncError::InvalidLtcWord {
                detail: "LTC 二进制编码十进制个位数字超出 0 至 9 合法范围".to_string(),
            });
        }

        let drop_frame_flag = get_ltc_bit(&canonical, 10);
        let color_frame_flag = get_ltc_bit(&canonical, 11);
        if drop_frame_flag != expected_rate.is_drop_frame() {
            return Err(TimecodeSyncError::InvalidLtcWord {
                detail: format!(
                    "LTC 丢帧标志位（{}）与目标帧率「{}」不一致",
                    drop_frame_flag,
                    expected_rate.label_zh()
                ),
            });
        }
        let timecode = SmpteTimecode::new(
            h_t * 10 + h_u,
            m_t * 10 + m_u,
            s_t * 10 + s_u,
            f_t * 10 + f_u,
            expected_rate,
        )?;
        let user_bits = [
            read_ltc_bits(&canonical, 4, 4) | (read_ltc_bits(&canonical, 12, 4) << 4),
            read_ltc_bits(&canonical, 20, 4) | (read_ltc_bits(&canonical, 28, 4) << 4),
            read_ltc_bits(&canonical, 36, 4) | (read_ltc_bits(&canonical, 44, 4) << 4),
            read_ltc_bits(&canonical, 52, 4) | (read_ltc_bits(&canonical, 60, 4) << 4),
        ];

        Ok(LtcDecodedFrame {
            timecode,
            user_bits,
            drop_frame_flag,
            color_frame_flag,
            direction,
            parity_valid: (count_ltc_ones(&canonical) % 2) == 0,
            timestamp_us: self.timestamp_us,
            measured_bit_period_us: self.measured_bit_period_us,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PullRateLimiterConfig {
    pub max_pull_ppm: f64,
    pub max_slew_ppm_per_sec: f64,
    pub phase_deadband_us: f64,
    pub proportional_gain_ppm_per_ms: f64,
    pub integral_gain_ppm_per_ms_sec: f64,
    pub hard_jam_threshold_frames: f64,
}

impl Default for PullRateLimiterConfig {
    fn default() -> Self {
        Self {
            max_pull_ppm: 150.0,
            max_slew_ppm_per_sec: 300.0,
            phase_deadband_us: 150.0,
            proportional_gain_ppm_per_ms: 45.0,
            integral_gain_ppm_per_ms_sec: 12.0,
            hard_jam_threshold_frames: 2.0,
        }
    }
}

impl PullRateLimiterConfig {
    pub fn validate(&self) -> Result<(), TimecodeSyncError> {
        if !self.max_pull_ppm.is_finite() || self.max_pull_ppm <= 0.0 || self.max_pull_ppm > 5_000.0
        {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "采样时钟牵引速率上限必须在 (0, 5000] ppm 范围内".to_string(),
            });
        }
        if !self.max_slew_ppm_per_sec.is_finite()
            || self.max_slew_ppm_per_sec <= 0.0
            || self.max_slew_ppm_per_sec > 20_000.0
        {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "牵引速率变化斜率上限必须在 (0, 20000] ppm/秒 范围内".to_string(),
            });
        }
        if !self.phase_deadband_us.is_finite() || self.phase_deadband_us < 0.0 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "锁相相位死区必须为非负有限值".to_string(),
            });
        }
        if !self.proportional_gain_ppm_per_ms.is_finite()
            || self.proportional_gain_ppm_per_ms <= 0.0
            || !self.integral_gain_ppm_per_ms_sec.is_finite()
            || self.integral_gain_ppm_per_ms_sec < 0.0
        {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "锁相环比例增益必须为正且积分增益必须为非负".to_string(),
            });
        }
        if !self.hard_jam_threshold_frames.is_finite() || self.hard_jam_threshold_frames < 0.5 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "硬跳变重锁阈值不得低于 0.5 帧".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PullUpdateResult {
    pub effective_pull_ppm: f64,
    pub sample_rate_ratio: f64,
    pub requested_pull_ppm: f64,
    pub was_clamped: bool,
    pub was_slew_limited: bool,
    pub in_deadband: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockPullController {
    config: PullRateLimiterConfig,
    current_pull_ppm: f64,
    integral_ppm: f64,
    peak_observed_pull_ppm: f64,
    clamp_hit_count: u64,
    slew_limit_hit_count: u64,
    deadband_suppressed_count: u64,
}

impl ClockPullController {
    pub fn new(config: PullRateLimiterConfig) -> Result<Self, TimecodeSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            current_pull_ppm: 0.0,
            integral_ppm: 0.0,
            peak_observed_pull_ppm: 0.0,
            clamp_hit_count: 0,
            slew_limit_hit_count: 0,
            deadband_suppressed_count: 0,
        })
    }

    pub fn current_pull_ppm(&self) -> f64 {
        self.current_pull_ppm
    }

    pub fn sample_rate_ratio(&self) -> f64 {
        1.0 + self.current_pull_ppm * 1.0e-6
    }

    pub fn peak_observed_pull_ppm(&self) -> f64 {
        self.peak_observed_pull_ppm
    }

    pub fn clamp_hit_count(&self) -> u64 {
        self.clamp_hit_count
    }

    pub fn slew_limit_hit_count(&self) -> u64 {
        self.slew_limit_hit_count
    }

    pub fn deadband_suppressed_count(&self) -> u64 {
        self.deadband_suppressed_count
    }

    pub fn reset(&mut self) {
        self.current_pull_ppm = 0.0;
        self.integral_ppm = 0.0;
    }

    pub fn update(
        &mut self,
        phase_error_us: f64,
        dt_sec: f64,
    ) -> Result<PullUpdateResult, TimecodeSyncError> {
        if !phase_error_us.is_finite() || !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "锁相环更新输入包含非有限值或负时间步长".to_string(),
            });
        }
        if phase_error_us.abs() <= self.config.phase_deadband_us {
            self.deadband_suppressed_count += 1;
            return Ok(self.apply_slew_and_record(self.integral_ppm, dt_sec, false, true));
        }

        let err_ms = phase_error_us / 1_000.0;
        let next_integral = (self.integral_ppm
            + err_ms * self.config.integral_gain_ppm_per_ms_sec * dt_sec)
            .clamp(-self.config.max_pull_ppm, self.config.max_pull_ppm);
        let raw = err_ms * self.config.proportional_gain_ppm_per_ms + next_integral;
        let clamped = raw.clamp(-self.config.max_pull_ppm, self.config.max_pull_ppm);
        let was_clamped = (raw - clamped).abs() > 1.0e-9;
        if was_clamped {
            self.clamp_hit_count += 1;
        }
        self.integral_ppm = next_integral;
        Ok(self.apply_slew_and_record(clamped, dt_sec, was_clamped, false))
    }

    pub fn decay_toward_zero(&mut self, decay_ppm_per_sec: f64, dt_sec: f64) -> f64 {
        if !decay_ppm_per_sec.is_finite() || decay_ppm_per_sec <= 0.0 || dt_sec <= 0.0 {
            return self.current_pull_ppm;
        }
        let max_step = decay_ppm_per_sec * dt_sec;
        if self.current_pull_ppm.abs() <= max_step {
            self.current_pull_ppm = 0.0;
            self.integral_ppm = 0.0;
        } else if self.current_pull_ppm > 0.0 {
            self.current_pull_ppm -= max_step;
            self.integral_ppm = self.integral_ppm.min(self.current_pull_ppm);
        } else {
            self.current_pull_ppm += max_step;
            self.integral_ppm = self.integral_ppm.max(self.current_pull_ppm);
        }
        self.current_pull_ppm
    }

    fn apply_slew_and_record(
        &mut self,
        target_ppm: f64,
        dt_sec: f64,
        was_clamped: bool,
        in_deadband: bool,
    ) -> PullUpdateResult {
        let max_delta = self.config.max_slew_ppm_per_sec * dt_sec.max(1.0e-6);
        let diff = target_ppm - self.current_pull_ppm;
        let (next_ppm, was_slew_limited) = if diff.abs() > max_delta {
            self.slew_limit_hit_count += 1;
            (self.current_pull_ppm + diff.signum() * max_delta, true)
        } else {
            (target_ppm, false)
        };
        self.current_pull_ppm = next_ppm.clamp(-self.config.max_pull_ppm, self.config.max_pull_ppm);
        let abs_ppm = self.current_pull_ppm.abs();
        if abs_ppm > self.peak_observed_pull_ppm {
            self.peak_observed_pull_ppm = abs_ppm;
        }
        PullUpdateResult {
            effective_pull_ppm: self.current_pull_ppm,
            sample_rate_ratio: self.sample_rate_ratio(),
            requested_pull_ppm: target_ppm,
            was_clamped,
            was_slew_limited,
            in_deadband,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JamSyncMode {
    ContinuousLock,
    JamSyncOnce,
    JamSyncWindowed,
    FreewheelHold,
}

impl JamSyncMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ContinuousLock => "连续锁相跟随",
            Self::JamSyncOnce => "单次对齐脱离（Jam-Sync Once）",
            Self::JamSyncWindowed => "窗口漂移容错对齐（Jam-Sync Windowed）",
            Self::FreewheelHold => "高容错飞轮保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncLockState {
    Unlocked,
    Acquiring {
        consecutive_valid_frames: u32,
    },
    Locked,
    JamFreeRunning,
    Flywheel {
        elapsed_frames: u32,
        elapsed_us: u64,
    },
    Lost,
}

impl SyncLockState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring { .. } => "锁相捕获中",
            Self::Locked => "已稳定锁相",
            Self::JamFreeRunning => "Jam-Sync 内部自由运行",
            Self::Flywheel { .. } => "飞轮续走保持中",
            Self::Lost => "信号超时脱锁",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlywheelConfig {
    pub lock_acquire_frames: u32,
    pub signal_loss_timeout_frames: u32,
    pub max_flywheel_frames: u32,
    pub max_flywheel_duration_ms: u64,
    pub relock_confirm_frames: u32,
    pub freeze_pull_ppm_in_flywheel: bool,
    pub flywheel_pull_decay_ppm_per_sec: f64,
}

impl Default for FlywheelConfig {
    fn default() -> Self {
        Self {
            lock_acquire_frames: 4,
            signal_loss_timeout_frames: 3,
            max_flywheel_frames: 48,
            max_flywheel_duration_ms: 2_000,
            relock_confirm_frames: 2,
            freeze_pull_ppm_in_flywheel: true,
            flywheel_pull_decay_ppm_per_sec: 25.0,
        }
    }
}

impl FlywheelConfig {
    pub fn validate(&self) -> Result<(), TimecodeSyncError> {
        if !(2..=120).contains(&self.lock_acquire_frames) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "初次锁相所需连续有效帧数必须在 2 至 120 帧之间".to_string(),
            });
        }
        if !(1..=60).contains(&self.signal_loss_timeout_frames) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "判定信号丢失的缺帧阈值必须在 1 至 60 帧之间".to_string(),
            });
        }
        if !(2..=1_800).contains(&self.max_flywheel_frames) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "飞轮最大续走帧数必须在 2 至 1800 帧之间".to_string(),
            });
        }
        if !(100..=60_000).contains(&self.max_flywheel_duration_ms) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "飞轮最大续走时长必须在 100 至 60000 毫秒之间".to_string(),
            });
        }
        if !(1..=30).contains(&self.relock_confirm_frames) {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "飞轮恢复再锁相确认帧数必须在 1 至 30 帧之间".to_string(),
            });
        }
        if !self.flywheel_pull_decay_ppm_per_sec.is_finite()
            || self.flywheel_pull_decay_ppm_per_sec < 0.0
        {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "飞轮牵引衰减斜率必须为非负有限值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimecodeSyncSpecConfig {
    pub spec_id: String,
    pub source: TimecodeSourceKind,
    pub frame_rate: SmpteFrameRate,
    pub sample_rate_hz: u32,
    pub jam_mode: JamSyncMode,
    pub jam_reacquire_drift_ms: f64,
    pub max_jitter_us: f64,
    pub flywheel: FlywheelConfig,
    pub pull_limiter: PullRateLimiterConfig,
    pub mtc_config: MtcReassemblerConfig,
}

impl TimecodeSyncSpecConfig {
    pub fn validate(&self) -> Result<(), TimecodeSyncError> {
        if self.spec_id.trim().is_empty() {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "规范标识 spec_id 不能为空".to_string(),
            });
        }
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.jam_reacquire_drift_ms.is_finite() || self.jam_reacquire_drift_ms <= 0.0 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "Jam-Sync 漂移重锁窗口必须为正有限值（毫秒）".to_string(),
            });
        }
        if !self.max_jitter_us.is_finite() || self.max_jitter_us < 50.0 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "允许的最大输入抖动阈值不得低于 50 微秒".to_string(),
            });
        }
        self.flywheel.validate()?;
        self.pull_limiter.validate()?;
        self.mtc_config.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncActionKind {
    AcquiringProgress,
    LockedInitial,
    PhasePullAdjusted,
    HardJamSnapped,
    JamDecoupledIgnored,
    JamWindowDriftCorrected,
    EnteredFlywheel,
    FlywheelCoasting,
    RelockedFromFlywheel,
    FlywheelExpiredLost,
    ManualRejamApplied,
    InternalBlockAdvanced,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncStepDecision {
    pub state: SyncLockState,
    pub action: SyncActionKind,
    pub local_timecode: SmpteTimecode,
    pub local_sample_position: f64,
    pub phase_error_us: f64,
    pub effective_pull_ppm: f64,
    pub sample_rate_ratio: f64,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncAuditEntry {
    pub seq: u64,
    pub timestamp_us: u64,
    pub action: SyncActionKind,
    pub state: SyncLockState,
    pub phase_error_us: f64,
    pub pull_ppm: f64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncHealthSnapshot {
    pub spec_id: String,
    pub source: TimecodeSourceKind,
    pub frame_rate: SmpteFrameRate,
    pub jam_mode: JamSyncMode,
    pub state: SyncLockState,
    pub local_timecode: SmpteTimecode,
    pub local_sample_position: f64,
    pub effective_pull_ppm: f64,
    pub peak_pull_ppm: f64,
    pub last_phase_error_us: f64,
    pub max_abs_phase_error_us: f64,
    pub valid_external_frames: u64,
    pub flywheel_entries: u64,
    pub flywheel_relocks: u64,
    pub flywheel_timeouts: u64,
    pub hard_jam_snaps: u64,
    pub jam_window_corrections: u64,
    pub pull_clamp_hits: u64,
    pub pull_slew_hits: u64,
    pub mtc_assembled_frames: u64,
    pub mtc_out_of_order_resets: u64,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimecodeSyncEngine {
    config: TimecodeSyncSpecConfig,
    state: SyncLockState,
    local_sample_position: f64,
    local_timecode: SmpteTimecode,
    last_host_timestamp_us: Option<u64>,
    last_valid_external_us: Option<u64>,
    last_external_timecode: Option<SmpteTimecode>,
    flywheel_start_us: Option<u64>,
    flywheel_relock_streak: u32,
    pull_controller: ClockPullController,
    mtc_reassembler: MtcReassembler,
    last_phase_error_us: f64,
    max_abs_phase_error_us: f64,
    valid_external_frames: u64,
    flywheel_entries: u64,
    flywheel_relocks: u64,
    flywheel_timeouts: u64,
    hard_jam_snaps: u64,
    jam_window_corrections: u64,
    audit_seq: u64,
    audit_log: Vec<SyncAuditEntry>,
}

impl TimecodeSyncEngine {
    pub fn new(config: TimecodeSyncSpecConfig) -> Result<Self, TimecodeSyncError> {
        config.validate()?;
        let pull_controller = ClockPullController::new(config.pull_limiter.clone())?;
        let mtc_reassembler = MtcReassembler::new(config.mtc_config.clone())?;
        let local_timecode = SmpteTimecode::zero(config.frame_rate);
        Ok(Self {
            config,
            state: SyncLockState::Unlocked,
            local_sample_position: 0.0,
            local_timecode,
            last_host_timestamp_us: None,
            last_valid_external_us: None,
            last_external_timecode: None,
            flywheel_start_us: None,
            flywheel_relock_streak: 0,
            pull_controller,
            mtc_reassembler,
            last_phase_error_us: 0.0,
            max_abs_phase_error_us: 0.0,
            valid_external_frames: 0,
            flywheel_entries: 0,
            flywheel_relocks: 0,
            flywheel_timeouts: 0,
            hard_jam_snaps: 0,
            jam_window_corrections: 0,
            audit_seq: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &TimecodeSyncSpecConfig {
        &self.config
    }

    pub fn state(&self) -> SyncLockState {
        self.state
    }

    pub fn local_timecode(&self) -> SmpteTimecode {
        self.local_timecode
    }

    pub fn local_sample_position(&self) -> f64 {
        self.local_sample_position
    }

    pub fn audit_log(&self) -> &[SyncAuditEntry] {
        &self.audit_log
    }

    pub fn reset(&mut self) {
        self.state = SyncLockState::Unlocked;
        self.local_sample_position = 0.0;
        self.local_timecode = SmpteTimecode::zero(self.config.frame_rate);
        self.last_host_timestamp_us = None;
        self.last_valid_external_us = None;
        self.last_external_timecode = None;
        self.flywheel_start_us = None;
        self.flywheel_relock_streak = 0;
        self.pull_controller.reset();
        self.mtc_reassembler.reset_partial();
        self.last_phase_error_us = 0.0;
    }

    pub fn on_ltc_frame(
        &mut self,
        ltc: &LtcBitStreamFrame,
    ) -> Result<SyncStepDecision, TimecodeSyncError> {
        self.ensure_source(TimecodeSourceKind::LtcAudio)?;
        let decoded = ltc.decode(self.config.frame_rate)?;
        if !decoded.parity_valid {
            return Err(TimecodeSyncError::InvalidLtcWord {
                detail: "LTC 偶校验位未通过，已拒绝脏帧输入".to_string(),
            });
        }
        self.on_external_frame(decoded.timecode, decoded.timestamp_us)
    }

    pub fn on_mtc_quarter_frame(
        &mut self,
        msg: MtcQuarterFrameMessage,
    ) -> Result<Option<SyncStepDecision>, TimecodeSyncError> {
        self.ensure_source(TimecodeSourceKind::MtcMidi)?;
        match self.mtc_reassembler.push_quarter_frame(msg)? {
            Some(MtcDecodedEvent::QuarterFrameAssembled {
                compensated_timecode,
                timestamp_us,
                ..
            }) => Ok(Some(
                self.on_external_frame(compensated_timecode, timestamp_us)?,
            )),
            Some(MtcDecodedEvent::FullFrameLocate {
                timecode,
                timestamp_us,
                ..
            }) => Ok(Some(self.manual_rejam(timecode, timestamp_us)?)),
            None => Ok(None),
        }
    }

    pub fn on_mtc_full_frame(
        &mut self,
        full: MtcFullFrameMessage,
    ) -> Result<SyncStepDecision, TimecodeSyncError> {
        self.ensure_source(TimecodeSourceKind::MtcMidi)?;
        match self.mtc_reassembler.apply_full_frame(full)? {
            MtcDecodedEvent::FullFrameLocate {
                timecode,
                timestamp_us,
                ..
            } => self.manual_rejam(timecode, timestamp_us),
            MtcDecodedEvent::QuarterFrameAssembled {
                compensated_timecode,
                timestamp_us,
                ..
            } => self.on_external_frame(compensated_timecode, timestamp_us),
        }
    }

    pub fn manual_rejam(
        &mut self,
        anchor_tc: SmpteTimecode,
        host_timestamp_us: u64,
    ) -> Result<SyncStepDecision, TimecodeSyncError> {
        self.check_monotonic_timestamp(host_timestamp_us)?;
        self.ensure_rate(anchor_tc.rate)?;
        self.snap_local_to_timecode(anchor_tc)?;
        self.last_host_timestamp_us = Some(host_timestamp_us);
        self.last_valid_external_us = Some(host_timestamp_us);
        self.last_external_timecode = Some(anchor_tc);
        self.flywheel_start_us = None;
        self.flywheel_relock_streak = 0;
        self.pull_controller.reset();
        self.last_phase_error_us = 0.0;
        self.state = self.locked_state_for_mode();
        let msg = format!("已执行人工锚点重对齐至 {}", anchor_tc.format_smpte());
        Ok(self.audit_and_decide(
            host_timestamp_us,
            SyncActionKind::ManualRejamApplied,
            0.0,
            msg,
        ))
    }

    pub fn on_external_frame(
        &mut self,
        incoming_tc: SmpteTimecode,
        host_timestamp_us: u64,
    ) -> Result<SyncStepDecision, TimecodeSyncError> {
        self.check_monotonic_timestamp(host_timestamp_us)?;
        self.ensure_rate(incoming_tc.rate)?;

        let dt_sec = match self.last_host_timestamp_us {
            Some(prev) => ((host_timestamp_us - prev) as f64) * 1.0e-6,
            None => self.config.frame_rate.frame_duration_us() * 1.0e-6,
        };
        self.last_host_timestamp_us = Some(host_timestamp_us);
        self.last_valid_external_us = Some(host_timestamp_us);
        self.valid_external_frames += 1;

        match self.state {
            SyncLockState::Unlocked | SyncLockState::Lost => {
                self.snap_local_to_timecode(incoming_tc)?;
                self.last_external_timecode = Some(incoming_tc);
                self.flywheel_start_us = None;
                self.flywheel_relock_streak = 0;
                self.state = SyncLockState::Acquiring {
                    consecutive_valid_frames: 1,
                };
                let msg = format!(
                    "收到首帧外部时间码 {}，开始锁相捕获（1/{}）",
                    incoming_tc.format_smpte(),
                    self.config.flywheel.lock_acquire_frames
                );
                Ok(self.audit_and_decide(
                    host_timestamp_us,
                    SyncActionKind::AcquiringProgress,
                    0.0,
                    msg,
                ))
            }
            SyncLockState::Acquiring {
                consecutive_valid_frames,
            } => {
                let contiguous = match self.last_external_timecode {
                    Some(prev_tc) => {
                        let d = prev_tc.signed_frame_delta(&incoming_tc)?;
                        d == 1 || d == 2
                    }
                    None => false,
                };
                let next_count = if contiguous {
                    consecutive_valid_frames + 1
                } else {
                    1
                };
                self.snap_local_to_timecode(incoming_tc)?;
                self.last_external_timecode = Some(incoming_tc);
                if next_count >= self.config.flywheel.lock_acquire_frames {
                    self.state = self.locked_state_for_mode();
                    let msg = format!(
                        "连续 {} 帧校验连续，已在 {} 完成锁相（模式：{}）",
                        next_count,
                        incoming_tc.format_smpte(),
                        self.config.jam_mode.label_zh()
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::LockedInitial,
                        0.0,
                        msg,
                    ))
                } else {
                    self.state = SyncLockState::Acquiring {
                        consecutive_valid_frames: next_count,
                    };
                    let msg = format!(
                        "锁相捕获进度 {}/{}（当前帧 {}）",
                        next_count,
                        self.config.flywheel.lock_acquire_frames,
                        incoming_tc.format_smpte()
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::AcquiringProgress,
                        0.0,
                        msg,
                    ))
                }
            }
            SyncLockState::JamFreeRunning => {
                self.advance_local_by_dt(dt_sec)?;
                let phase_err_us = self.compute_phase_error_us(incoming_tc)?;
                self.record_phase_error(phase_err_us);
                self.last_external_timecode = Some(incoming_tc);
                let drift_ms = phase_err_us.abs() / 1_000.0;
                if self.config.jam_mode == JamSyncMode::JamSyncOnce
                    || drift_ms <= self.config.jam_reacquire_drift_ms
                {
                    let msg = format!("Jam-Sync 维持内部时钟运行（当前偏差 {:.3} 毫秒）", drift_ms);
                    return Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::JamDecoupledIgnored,
                        phase_err_us,
                        msg,
                    ));
                }
                self.jam_window_corrections += 1;
                if self.exceeds_hard_jam(phase_err_us) {
                    self.hard_jam_snaps += 1;
                    self.snap_local_to_timecode(incoming_tc)?;
                    self.pull_controller.reset();
                    let msg = format!(
                        "窗口 Jam-Sync 漂移 {:.3} 毫秒触发硬跳变重对齐至 {}",
                        drift_ms,
                        incoming_tc.format_smpte()
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::HardJamSnapped,
                        phase_err_us,
                        msg,
                    ))
                } else {
                    let pull = self.pull_controller.update(phase_err_us, dt_sec)?;
                    let msg = format!(
                        "窗口 Jam-Sync 漂移 {:.3} 毫秒超限，已按 {:.2} ppm 牵引纠偏",
                        drift_ms, pull.effective_pull_ppm
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::JamWindowDriftCorrected,
                        phase_err_us,
                        msg,
                    ))
                }
            }
            SyncLockState::Flywheel { .. } => {
                self.advance_local_by_dt(dt_sec)?;
                let phase_err_us = self.compute_phase_error_us(incoming_tc)?;
                self.record_phase_error(phase_err_us);
                self.last_external_timecode = Some(incoming_tc);
                self.flywheel_relock_streak += 1;
                if self.flywheel_relock_streak >= self.config.flywheel.relock_confirm_frames {
                    self.flywheel_relocks += 1;
                    self.flywheel_start_us = None;
                    self.flywheel_relock_streak = 0;
                    self.state = SyncLockState::Locked;
                    if self.exceeds_hard_jam(phase_err_us) {
                        self.hard_jam_snaps += 1;
                        self.snap_local_to_timecode(incoming_tc)?;
                        self.pull_controller.reset();
                    } else {
                        let _ = self.pull_controller.update(phase_err_us, dt_sec)?;
                    }
                    let msg = format!(
                        "外部信号恢复并连续确认，已从飞轮平滑重锁至 {}（相位差 {:.2} 微秒）",
                        incoming_tc.format_smpte(),
                        phase_err_us
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::RelockedFromFlywheel,
                        phase_err_us,
                        msg,
                    ))
                } else {
                    let msg = format!(
                        "飞轮恢复信号检测中（{}/{}，当前帧 {}）",
                        self.flywheel_relock_streak,
                        self.config.flywheel.relock_confirm_frames,
                        incoming_tc.format_smpte()
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::FlywheelCoasting,
                        phase_err_us,
                        msg,
                    ))
                }
            }
            SyncLockState::Locked => {
                self.advance_local_by_dt(dt_sec)?;
                let phase_err_us = self.compute_phase_error_us(incoming_tc)?;
                self.record_phase_error(phase_err_us);
                self.last_external_timecode = Some(incoming_tc);
                if self.exceeds_hard_jam(phase_err_us) {
                    self.hard_jam_snaps += 1;
                    self.snap_local_to_timecode(incoming_tc)?;
                    self.pull_controller.reset();
                    let msg = format!(
                        "外部时间码跳变 {:.2} 毫秒超过硬重锁阈值，已立即对齐至 {}",
                        phase_err_us / 1_000.0,
                        incoming_tc.format_smpte()
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::HardJamSnapped,
                        phase_err_us,
                        msg,
                    ))
                } else {
                    let pull = self.pull_controller.update(phase_err_us, dt_sec)?;
                    let msg = format!(
                        "锁相跟踪中：相位误差 {:.1} 微秒，采样时钟牵引 {:.2} ppm",
                        phase_err_us, pull.effective_pull_ppm
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::PhasePullAdjusted,
                        phase_err_us,
                        msg,
                    ))
                }
            }
        }
    }

    pub fn advance_audio_block(
        &mut self,
        block_samples: u32,
        host_timestamp_us: u64,
    ) -> Result<SyncStepDecision, TimecodeSyncError> {
        if block_samples == 0 {
            return Err(TimecodeSyncError::InvalidConfig {
                detail: "音频处理块采样点数必须大于 0".to_string(),
            });
        }
        self.check_monotonic_timestamp(host_timestamp_us)?;

        let dt_sec = f64::from(block_samples) / f64::from(self.config.sample_rate_hz);
        self.last_host_timestamp_us = Some(host_timestamp_us);
        self.advance_local_by_dt(dt_sec)?;

        if matches!(
            self.state,
            SyncLockState::JamFreeRunning | SyncLockState::Unlocked | SyncLockState::Lost
        ) {
            let msg = format!(
                "推进音频块 {} 采样，当前时间码 {}（状态：{}）",
                block_samples,
                self.local_timecode.format_smpte(),
                self.state.label_zh()
            );
            return Ok(self.build_decision(
                SyncActionKind::InternalBlockAdvanced,
                self.last_phase_error_us,
                msg,
            ));
        }

        let loss_timeout_us = (f64::from(self.config.flywheel.signal_loss_timeout_frames)
            * self.config.frame_rate.frame_duration_us())
        .round() as u64;
        let silence_us = self
            .last_valid_external_us
            .map_or(0, |last_ext| host_timestamp_us.saturating_sub(last_ext));

        if silence_us <= loss_timeout_us {
            let msg = format!(
                "外部信号正常窗口内推进音频块 {} 采样，时间码 {}",
                block_samples,
                self.local_timecode.format_smpte()
            );
            return Ok(self.build_decision(
                SyncActionKind::InternalBlockAdvanced,
                self.last_phase_error_us,
                msg,
            ));
        }

        match self.state {
            SyncLockState::Locked => {
                self.flywheel_entries += 1;
                self.flywheel_start_us = Some(host_timestamp_us);
                self.flywheel_relock_streak = 0;
                self.state = SyncLockState::Flywheel {
                    elapsed_frames: 0,
                    elapsed_us: 0,
                };
                let msg = format!(
                    "外部信号中断 {} 微秒超过门限，切入飞轮续走保持（时间码 {}）",
                    silence_us,
                    self.local_timecode.format_smpte()
                );
                Ok(self.audit_and_decide(
                    host_timestamp_us,
                    SyncActionKind::EnteredFlywheel,
                    self.last_phase_error_us,
                    msg,
                ))
            }
            SyncLockState::Flywheel { .. } => {
                if !self.config.flywheel.freeze_pull_ppm_in_flywheel {
                    let _ = self.pull_controller.decay_toward_zero(
                        self.config.flywheel.flywheel_pull_decay_ppm_per_sec,
                        dt_sec,
                    );
                }
                let start_us = match self.flywheel_start_us {
                    Some(ts) => ts,
                    None => host_timestamp_us,
                };
                let elapsed_us = host_timestamp_us.saturating_sub(start_us);
                let elapsed_frames = ((elapsed_us as f64)
                    / self.config.frame_rate.frame_duration_us())
                .floor() as u32;
                let elapsed_ms = elapsed_us / 1_000;
                if elapsed_frames > self.config.flywheel.max_flywheel_frames
                    || elapsed_ms > self.config.flywheel.max_flywheel_duration_ms
                {
                    self.flywheel_timeouts += 1;
                    self.state = SyncLockState::Lost;
                    self.flywheel_start_us = None;
                    self.pull_controller.reset();
                    let msg = format!(
                        "飞轮续走已持续 {} 帧（{} 毫秒），超过上限并转入脱锁状态",
                        elapsed_frames, elapsed_ms
                    );
                    Ok(self.audit_and_decide(
                        host_timestamp_us,
                        SyncActionKind::FlywheelExpiredLost,
                        self.last_phase_error_us,
                        msg,
                    ))
                } else {
                    self.state = SyncLockState::Flywheel {
                        elapsed_frames,
                        elapsed_us,
                    };
                    let msg = format!(
                        "飞轮续走保持中：已续走 {} 帧（{} 毫秒），时间码 {}",
                        elapsed_frames,
                        elapsed_ms,
                        self.local_timecode.format_smpte()
                    );
                    Ok(self.build_decision(
                        SyncActionKind::FlywheelCoasting,
                        self.last_phase_error_us,
                        msg,
                    ))
                }
            }
            SyncLockState::Acquiring { .. } => {
                self.state = SyncLockState::Unlocked;
                let msg = "锁相捕获阶段信号超时中断，已重置回未锁定状态".to_string();
                Ok(self.audit_and_decide(
                    host_timestamp_us,
                    SyncActionKind::FlywheelExpiredLost,
                    self.last_phase_error_us,
                    msg,
                ))
            }
            SyncLockState::Unlocked | SyncLockState::JamFreeRunning | SyncLockState::Lost => {
                let msg = format!(
                    "维持当前状态「{}」推进至 {}",
                    self.state.label_zh(),
                    self.local_timecode.format_smpte()
                );
                Ok(self.build_decision(
                    SyncActionKind::InternalBlockAdvanced,
                    self.last_phase_error_us,
                    msg,
                ))
            }
        }
    }

    pub fn health_snapshot(&self) -> SyncHealthSnapshot {
        SyncHealthSnapshot {
            spec_id: self.config.spec_id.clone(),
            source: self.config.source,
            frame_rate: self.config.frame_rate,
            jam_mode: self.config.jam_mode,
            state: self.state,
            local_timecode: self.local_timecode,
            local_sample_position: self.local_sample_position,
            effective_pull_ppm: self.pull_controller.current_pull_ppm(),
            peak_pull_ppm: self.pull_controller.peak_observed_pull_ppm(),
            last_phase_error_us: self.last_phase_error_us,
            max_abs_phase_error_us: self.max_abs_phase_error_us,
            valid_external_frames: self.valid_external_frames,
            flywheel_entries: self.flywheel_entries,
            flywheel_relocks: self.flywheel_relocks,
            flywheel_timeouts: self.flywheel_timeouts,
            hard_jam_snaps: self.hard_jam_snaps,
            jam_window_corrections: self.jam_window_corrections,
            pull_clamp_hits: self.pull_controller.clamp_hit_count(),
            pull_slew_hits: self.pull_controller.slew_limit_hit_count(),
            mtc_assembled_frames: self.mtc_reassembler.assembled_frames(),
            mtc_out_of_order_resets: self.mtc_reassembler.out_of_order_resets(),
            fingerprint_fnv1a: self.telemetry_fingerprint_fnv1a(),
        }
    }

    pub fn telemetry_fingerprint_fnv1a(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_mix_bytes(&mut h, self.config.spec_id.as_bytes());
        fnv_mix_u64(&mut h, u64::from(self.config.sample_rate_hz));
        fnv_mix_u64(&mut h, u64::from(self.config.frame_rate.mtc_rate_code()));
        fnv_mix_u64(&mut h, self.local_timecode.to_frame_number());
        fnv_mix_u64(&mut h, self.valid_external_frames);
        fnv_mix_u64(&mut h, self.flywheel_entries);
        fnv_mix_u64(&mut h, self.flywheel_relocks);
        fnv_mix_u64(&mut h, self.flywheel_timeouts);
        fnv_mix_u64(&mut h, self.hard_jam_snaps);
        fnv_mix_u64(&mut h, self.jam_window_corrections);
        let quantized = (self.pull_controller.current_pull_ppm() * 1_000.0).round() as i64;
        fnv_mix_u64(&mut h, quantized as u64);
        h
    }

    fn ensure_source(&self, actual: TimecodeSourceKind) -> Result<(), TimecodeSyncError> {
        if self.config.source != actual {
            return Err(TimecodeSyncError::SourceMismatch {
                expected: self.config.source,
                actual,
            });
        }
        Ok(())
    }

    fn ensure_rate(&self, actual: SmpteFrameRate) -> Result<(), TimecodeSyncError> {
        if self.config.frame_rate != actual {
            return Err(TimecodeSyncError::FrameRateMismatch {
                expected: self.config.frame_rate,
                actual,
            });
        }
        Ok(())
    }

    fn locked_state_for_mode(&self) -> SyncLockState {
        match self.config.jam_mode {
            JamSyncMode::JamSyncOnce | JamSyncMode::JamSyncWindowed => {
                SyncLockState::JamFreeRunning
            }
            JamSyncMode::ContinuousLock | JamSyncMode::FreewheelHold => SyncLockState::Locked,
        }
    }

    fn exceeds_hard_jam(&self, phase_err_us: f64) -> bool {
        let threshold = self.config.pull_limiter.hard_jam_threshold_frames
            * self.config.frame_rate.frame_duration_us();
        phase_err_us.abs() >= threshold
    }

    fn check_monotonic_timestamp(&self, current_us: u64) -> Result<(), TimecodeSyncError> {
        if let Some(prev_us) = self.last_host_timestamp_us {
            if current_us < prev_us {
                return Err(TimecodeSyncError::NonMonotonicTimestamp {
                    previous_us: prev_us,
                    current_us,
                });
            }
        }
        Ok(())
    }

    fn snap_local_to_timecode(&mut self, tc: SmpteTimecode) -> Result<(), TimecodeSyncError> {
        self.local_timecode = tc;
        self.local_sample_position = tc.to_sample_position(self.config.sample_rate_hz)?;
        Ok(())
    }

    fn advance_local_by_dt(&mut self, dt_sec: f64) -> Result<(), TimecodeSyncError> {
        if dt_sec <= 0.0 {
            return Ok(());
        }
        let delta_samples = dt_sec
            * f64::from(self.config.sample_rate_hz)
            * self.pull_controller.sample_rate_ratio();
        let day_samples = (self.config.frame_rate.frames_per_day() as f64)
            * self
                .config
                .frame_rate
                .samples_per_frame(self.config.sample_rate_hz)?;
        self.local_sample_position =
            (self.local_sample_position + delta_samples).rem_euclid(day_samples);
        self.local_timecode = SmpteTimecode::from_sample_position(
            self.local_sample_position,
            self.config.sample_rate_hz,
            self.config.frame_rate,
        )?;
        Ok(())
    }

    fn compute_phase_error_us(&self, incoming_tc: SmpteTimecode) -> Result<f64, TimecodeSyncError> {
        let target_sample = incoming_tc.to_sample_position(self.config.sample_rate_hz)?;
        let day_samples = (self.config.frame_rate.frames_per_day() as f64)
            * self
                .config
                .frame_rate
                .samples_per_frame(self.config.sample_rate_hz)?;
        let half_day = day_samples * 0.5;
        let mut diff_samples = target_sample - self.local_sample_position;
        if diff_samples > half_day {
            diff_samples -= day_samples;
        } else if diff_samples < -half_day {
            diff_samples += day_samples;
        }
        Ok((diff_samples / f64::from(self.config.sample_rate_hz)) * 1_000_000.0)
    }

    fn record_phase_error(&mut self, phase_err_us: f64) {
        self.last_phase_error_us = phase_err_us;
        if phase_err_us.abs() > self.max_abs_phase_error_us {
            self.max_abs_phase_error_us = phase_err_us.abs();
        }
    }

    fn audit_and_decide(
        &mut self,
        timestamp_us: u64,
        action: SyncActionKind,
        phase_error_us: f64,
        detail_zh: String,
    ) -> SyncStepDecision {
        self.audit_seq += 1;
        if self.audit_log.len() >= MAX_AUDIT_LOG_ENTRIES {
            let _ = self.audit_log.remove(0);
        }
        self.audit_log.push(SyncAuditEntry {
            seq: self.audit_seq,
            timestamp_us,
            action,
            state: self.state,
            phase_error_us,
            pull_ppm: self.pull_controller.current_pull_ppm(),
            detail_zh: detail_zh.clone(),
        });
        self.build_decision(action, phase_error_us, detail_zh)
    }

    fn build_decision(
        &self,
        action: SyncActionKind,
        phase_error_us: f64,
        diagnostic_zh: String,
    ) -> SyncStepDecision {
        SyncStepDecision {
            state: self.state,
            action,
            local_timecode: self.local_timecode,
            local_sample_position: self.local_sample_position,
            phase_error_us,
            effective_pull_ppm: self.pull_controller.current_pull_ppm(),
            sample_rate_ratio: self.pull_controller.sample_rate_ratio(),
            diagnostic_zh,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimecodeSyncPresetRegistry {
    presets: BTreeMap<String, TimecodeSyncSpecConfig>,
    supported_rates: BTreeSet<SmpteFrameRate>,
}

impl TimecodeSyncPresetRegistry {
    pub fn with_studio_defaults() -> Self {
        let mut presets = BTreeMap::new();
        let specs = [
            TimecodeSyncSpecConfig {
                spec_id: "film_post_23976_ltc".to_string(),
                source: TimecodeSourceKind::LtcAudio,
                frame_rate: SmpteFrameRate::Fps23976,
                sample_rate_hz: 48_000,
                jam_mode: JamSyncMode::ContinuousLock,
                jam_reacquire_drift_ms: 2.0,
                max_jitter_us: 300.0,
                flywheel: FlywheelConfig {
                    lock_acquire_frames: 4,
                    signal_loss_timeout_frames: 3,
                    max_flywheel_frames: 24,
                    max_flywheel_duration_ms: 1_200,
                    relock_confirm_frames: 2,
                    freeze_pull_ppm_in_flywheel: true,
                    flywheel_pull_decay_ppm_per_sec: 20.0,
                },
                pull_limiter: PullRateLimiterConfig {
                    max_pull_ppm: 150.0,
                    max_slew_ppm_per_sec: 250.0,
                    phase_deadband_us: 120.0,
                    proportional_gain_ppm_per_ms: 40.0,
                    integral_gain_ppm_per_ms_sec: 10.0,
                    hard_jam_threshold_frames: 2.0,
                },
                mtc_config: MtcReassemblerConfig {
                    prefer_pulldown_24: true,
                    max_quarter_frame_gap_us: 50_000,
                    apply_two_frame_compensation: true,
                },
            },
            TimecodeSyncSpecConfig {
                spec_id: "broadcast_ntsc_2997df_ltc".to_string(),
                source: TimecodeSourceKind::LtcAudio,
                frame_rate: SmpteFrameRate::Fps2997DropFrame,
                sample_rate_hz: 48_000,
                jam_mode: JamSyncMode::ContinuousLock,
                jam_reacquire_drift_ms: 1.5,
                max_jitter_us: 250.0,
                flywheel: FlywheelConfig {
                    lock_acquire_frames: 6,
                    signal_loss_timeout_frames: 3,
                    max_flywheel_frames: 60,
                    max_flywheel_duration_ms: 2_500,
                    relock_confirm_frames: 3,
                    freeze_pull_ppm_in_flywheel: true,
                    flywheel_pull_decay_ppm_per_sec: 15.0,
                },
                pull_limiter: PullRateLimiterConfig {
                    max_pull_ppm: 100.0,
                    max_slew_ppm_per_sec: 180.0,
                    phase_deadband_us: 100.0,
                    proportional_gain_ppm_per_ms: 35.0,
                    integral_gain_ppm_per_ms_sec: 8.0,
                    hard_jam_threshold_frames: 2.0,
                },
                mtc_config: MtcReassemblerConfig::default(),
            },
            TimecodeSyncSpecConfig {
                spec_id: "broadcast_pal_25_jam_windowed".to_string(),
                source: TimecodeSourceKind::LtcAudio,
                frame_rate: SmpteFrameRate::Fps25,
                sample_rate_hz: 48_000,
                jam_mode: JamSyncMode::JamSyncWindowed,
                jam_reacquire_drift_ms: 2.5,
                max_jitter_us: 350.0,
                flywheel: FlywheelConfig {
                    lock_acquire_frames: 4,
                    signal_loss_timeout_frames: 4,
                    max_flywheel_frames: 50,
                    max_flywheel_duration_ms: 2_500,
                    relock_confirm_frames: 2,
                    freeze_pull_ppm_in_flywheel: false,
                    flywheel_pull_decay_ppm_per_sec: 30.0,
                },
                pull_limiter: PullRateLimiterConfig {
                    max_pull_ppm: 80.0,
                    max_slew_ppm_per_sec: 120.0,
                    phase_deadband_us: 150.0,
                    proportional_gain_ppm_per_ms: 30.0,
                    integral_gain_ppm_per_ms_sec: 6.0,
                    hard_jam_threshold_frames: 3.0,
                },
                mtc_config: MtcReassemblerConfig::default(),
            },
            TimecodeSyncSpecConfig {
                spec_id: "live_stage_30_mtc_flywheel".to_string(),
                source: TimecodeSourceKind::MtcMidi,
                frame_rate: SmpteFrameRate::Fps30,
                sample_rate_hz: 48_000,
                jam_mode: JamSyncMode::FreewheelHold,
                jam_reacquire_drift_ms: 4.0,
                max_jitter_us: 600.0,
                flywheel: FlywheelConfig {
                    lock_acquire_frames: 3,
                    signal_loss_timeout_frames: 4,
                    max_flywheel_frames: 120,
                    max_flywheel_duration_ms: 4_500,
                    relock_confirm_frames: 2,
                    freeze_pull_ppm_in_flywheel: false,
                    flywheel_pull_decay_ppm_per_sec: 40.0,
                },
                pull_limiter: PullRateLimiterConfig {
                    max_pull_ppm: 250.0,
                    max_slew_ppm_per_sec: 400.0,
                    phase_deadband_us: 250.0,
                    proportional_gain_ppm_per_ms: 50.0,
                    integral_gain_ppm_per_ms_sec: 14.0,
                    hard_jam_threshold_frames: 3.0,
                },
                mtc_config: MtcReassemblerConfig {
                    prefer_pulldown_24: false,
                    max_quarter_frame_gap_us: 80_000,
                    apply_two_frame_compensation: true,
                },
            },
        ];
        for spec in specs {
            presets.insert(spec.spec_id.clone(), spec);
        }
        let mut supported_rates = BTreeSet::new();
        for rate in SmpteFrameRate::all() {
            supported_rates.insert(rate);
        }
        Self {
            presets,
            supported_rates,
        }
    }

    pub fn preset_ids(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn supported_rates(&self) -> &BTreeSet<SmpteFrameRate> {
        &self.supported_rates
    }

    pub fn get(&self, preset_id: &str) -> Result<&TimecodeSyncSpecConfig, TimecodeSyncError> {
        self.presets
            .get(preset_id)
            .ok_or_else(|| TimecodeSyncError::PresetNotFound {
                preset_id: preset_id.to_string(),
            })
    }

    pub fn register(&mut self, config: TimecodeSyncSpecConfig) -> Result<(), TimecodeSyncError> {
        config.validate()?;
        self.supported_rates.insert(config.frame_rate);
        self.presets.insert(config.spec_id.clone(), config);
        Ok(())
    }

    pub fn instantiate_engine(
        &self,
        preset_id: &str,
    ) -> Result<TimecodeSyncEngine, TimecodeSyncError> {
        TimecodeSyncEngine::new(self.get(preset_id)?.clone())
    }

    pub fn audit_all_presets(&self) -> Result<BTreeMap<String, u64>, TimecodeSyncError> {
        let mut digests = BTreeMap::new();
        for (id, cfg) in &self.presets {
            cfg.validate()?;
            let engine = TimecodeSyncEngine::new(cfg.clone())?;
            digests.insert(id.clone(), engine.telemetry_fingerprint_fnv1a());
        }
        Ok(digests)
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TimecodeSyncError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(TimecodeSyncError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn set_ltc_bit(bytes: &mut [u8; 10], bit_index: usize, value: bool) {
    let byte_idx = bit_index / 8;
    let bit_pos = bit_index % 8;
    if value {
        bytes[byte_idx] |= 1u8 << bit_pos;
    } else {
        bytes[byte_idx] &= !(1u8 << bit_pos);
    }
}

fn write_ltc_bits(bytes: &mut [u8; 10], start_bit: usize, value: u8, width: usize) {
    for idx in 0..width {
        set_ltc_bit(bytes, start_bit + idx, ((value >> idx) & 1) != 0);
    }
}

fn get_ltc_bit(bytes: &[u8; 10], bit_index: usize) -> bool {
    ((bytes[bit_index / 8] >> (bit_index % 8)) & 1) != 0
}

fn read_ltc_bits(bytes: &[u8; 10], start_bit: usize, width: usize) -> u8 {
    let mut out = 0u8;
    for idx in 0..width {
        if get_ltc_bit(bytes, start_bit + idx) {
            out |= 1u8 << idx;
        }
    }
    out
}

fn read_ltc_u16(bytes: &[u8; 10], start_bit: usize) -> u16 {
    let mut out = 0u16;
    for idx in 0..16 {
        if get_ltc_bit(bytes, start_bit + idx) {
            out |= 1u16 << idx;
        }
    }
    out
}

fn count_ltc_ones(bytes: &[u8; 10]) -> u32 {
    bytes.iter().map(|b| b.count_ones()).sum()
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

#[cfg(test)]
mod tests;
