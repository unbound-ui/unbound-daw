use std::collections::BTreeMap;
use std::fmt;

const MIN_AUDIO_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_AUDIO_SAMPLE_RATE_HZ: u32 = 768_000;
const LTC_FORWARD_SYNC_WORD: u16 = 0xBFFC;
const LTC_REVERSE_SYNC_WORD: u16 = 0x3FFD;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994Drop,
    Fps5994NonDrop,
    Fps60,
}

impl SmpteFrameRate {
    pub fn all() -> [Self; 10] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Drop,
            Self::Fps2997NonDrop,
            Self::Fps30,
            Self::Fps50,
            Self::Fps5994Drop,
            Self::Fps5994NonDrop,
            Self::Fps60,
        ]
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps5994NonDrop | Self::Fps60 => 60,
        }
    }

    pub fn exact_ratio(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Drop | Self::Fps5994NonDrop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn frames_per_day(self) -> u64 {
        let nominal_day = 86_400_u64 * u64::from(self.nominal_fps());
        let dropped_minutes_per_day = 24_u64 * 54_u64;
        nominal_day - dropped_minutes_per_day * u64::from(self.drop_frames_per_minute())
    }

    pub fn mtc_rate_code(self) -> Result<u8, TimecodeError> {
        match self {
            Self::Fps23976 | Self::Fps24 => Ok(0),
            Self::Fps25 => Ok(1),
            Self::Fps2997Drop => Ok(2),
            Self::Fps2997NonDrop | Self::Fps30 => Ok(3),
            Self::Fps50 | Self::Fps5994Drop | Self::Fps5994NonDrop | Self::Fps60 => {
                Err(TimecodeError::UnsupportedMtcFrameRate { rate: self })
            }
        }
    }

    pub fn from_mtc_rate_code(code: u8) -> Result<Self, TimecodeError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Drop),
            3 => Ok(Self::Fps30),
            _ => Err(TimecodeError::InvalidMtcRateCode { code }),
        }
    }

    pub fn supports_ltc_80bit(self) -> bool {
        matches!(
            self,
            Self::Fps23976
                | Self::Fps24
                | Self::Fps25
                | Self::Fps2997Drop
                | Self::Fps2997NonDrop
                | Self::Fps30
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimecodeError {
    HoursOutOfRange {
        hours: u8,
    },
    MinutesOutOfRange {
        minutes: u8,
    },
    SecondsOutOfRange {
        seconds: u8,
    },
    FramesOutOfRange {
        frames: u8,
        nominal_fps: u32,
    },
    InvalidDropFrameLabel {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        dropped_count: u32,
    },
    FrameNumberOutOfRange {
        frame_number: u64,
        max_exclusive: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ArithmeticOverflow,
    UnsupportedMtcFrameRate {
        rate: SmpteFrameRate,
    },
    InvalidMtcRateCode {
        code: u8,
    },
    InvalidMtcDataByte {
        byte: u8,
    },
    UnsupportedLtcFrameRate {
        rate: SmpteFrameRate,
    },
    InvalidLtcSyncWord {
        word: u16,
    },
    InvalidLtcBcdField {
        field: &'static str,
        value: u8,
    },
    InvalidBiphaseHalfCellCount {
        count: usize,
    },
    InvalidBiphaseMarkTransition {
        bit_index: usize,
    },
    InvalidChaseConfig {
        reason: &'static str,
    },
    ZeroElapsedFrames,
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HoursOutOfRange { hours } => {
                write!(f, "小时字段超出合法范围（0至23），实际值为 {}", hours)
            }
            Self::MinutesOutOfRange { minutes } => {
                write!(f, "分钟字段超出合法范围（0至59），实际值为 {}", minutes)
            }
            Self::SecondsOutOfRange { seconds } => {
                write!(f, "秒字段超出合法范围（0至59），实际值为 {}", seconds)
            }
            Self::FramesOutOfRange {
                frames,
                nominal_fps,
            } => {
                write!(
                    f,
                    "帧字段超出标称帧率上限（小于 {}），实际值为 {}",
                    nominal_fps, frames
                )
            }
            Self::InvalidDropFrameLabel {
                hours,
                minutes,
                seconds,
                frames,
                dropped_count,
            } => {
                write!(
                    f,
                    "非十分钟整点禁止出现丢帧编号（每分钟跳过前 {} 帧），非法时间码 {:02}:{:02}:{:02};{:02}",
                    dropped_count, hours, minutes, seconds, frames
                )
            }
            Self::FrameNumberOutOfRange {
                frame_number,
                max_exclusive,
            } => {
                write!(
                    f,
                    "绝对帧号超出24小时上限（须小于 {}），实际值为 {}",
                    max_exclusive, frame_number
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "音频采样率超出允许范围（{}至{}赫兹），实际值为 {}",
                    MIN_AUDIO_SAMPLE_RATE_HZ, MAX_AUDIO_SAMPLE_RATE_HZ, sample_rate_hz
                )
            }
            Self::ArithmeticOverflow => write!(f, "时间码与采样点换算发生整数溢出"),
            Self::UnsupportedMtcFrameRate { rate } => {
                write!(
                    f,
                    "该帧率不支持四分片时间码编码，标称帧率为 {}",
                    rate.nominal_fps()
                )
            }
            Self::InvalidMtcRateCode { code } => {
                write!(
                    f,
                    "四分片时间码帧率编码无效（仅允许0至3），实际值为 {}",
                    code
                )
            }
            Self::InvalidMtcDataByte { byte } => {
                write!(f, "四分片数据字节最高位必须为零，实际值为 {}", byte)
            }
            Self::UnsupportedLtcFrameRate { rate } => {
                write!(
                    f,
                    "该帧率不支持八十位线性时间码编码，标称帧率为 {}",
                    rate.nominal_fps()
                )
            }
            Self::InvalidLtcSyncWord { word } => {
                write!(f, "线性时间码同步字校验失败，实际值为 {:#06X}", word)
            }
            Self::InvalidLtcBcdField { field, value } => {
                write!(
                    f,
                    "线性时间码二进十进制字段{}非法，实际值为 {}",
                    field, value
                )
            }
            Self::InvalidBiphaseHalfCellCount { count } => {
                write!(f, "双相标记半码元序列长度必须为160，实际值为 {}", count)
            }
            Self::InvalidBiphaseMarkTransition { bit_index } => {
                write!(f, "双相标记第 {} 位缺少码元起始跳变", bit_index)
            }
            Self::InvalidChaseConfig { reason } => {
                write!(f, "追随同步配置无效：{}", reason)
            }
            Self::ZeroElapsedFrames => write!(f, "失锁推进帧数必须大于零"),
        }
    }
}

impl std::error::Error for TimecodeError {}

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
    ) -> Result<Self, TimecodeError> {
        if hours >= 24 {
            return Err(TimecodeError::HoursOutOfRange { hours });
        }
        if minutes >= 60 {
            return Err(TimecodeError::MinutesOutOfRange { minutes });
        }
        if seconds >= 60 {
            return Err(TimecodeError::SecondsOutOfRange { seconds });
        }
        let nominal_fps = rate.nominal_fps();
        if u32::from(frames) >= nominal_fps {
            return Err(TimecodeError::FramesOutOfRange {
                frames,
                nominal_fps,
            });
        }
        let dropped_count = rate.drop_frames_per_minute();
        if dropped_count > 0
            && seconds == 0
            && minutes % 10 != 0
            && u32::from(frames) < dropped_count
        {
            return Err(TimecodeError::InvalidDropFrameLabel {
                hours,
                minutes,
                seconds,
                frames,
                dropped_count,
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

    pub fn to_frame_number(self) -> u64 {
        let fps = u64::from(self.rate.nominal_fps());
        let total_seconds =
            u64::from(self.hours) * 3_600 + u64::from(self.minutes) * 60 + u64::from(self.seconds);
        let nominal_frames = total_seconds * fps + u64::from(self.frames);
        let drop_per_min = u64::from(self.rate.drop_frames_per_minute());
        if drop_per_min == 0 {
            return nominal_frames;
        }
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let dropped_frames = drop_per_min * (total_minutes - total_minutes / 10);
        nominal_frames - dropped_frames
    }

    pub fn from_frame_number(
        frame_number: u64,
        rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeError> {
        let max_exclusive = rate.frames_per_day();
        if frame_number >= max_exclusive {
            return Err(TimecodeError::FrameNumberOutOfRange {
                frame_number,
                max_exclusive,
            });
        }
        let fps = u64::from(rate.nominal_fps());
        let drop_per_min = u64::from(rate.drop_frames_per_minute());
        let adjusted = if drop_per_min == 0 {
            frame_number
        } else {
            let frames_per_min = fps * 60 - drop_per_min;
            let frames_per_ten_min = fps * 600 - 9 * drop_per_min;
            let ten_min_blocks = frame_number / frames_per_ten_min;
            let rem = frame_number % frames_per_ten_min;
            let extra_minutes = if rem < drop_per_min {
                0
            } else {
                (rem - drop_per_min) / frames_per_min
            };
            let total_minutes = ten_min_blocks * 10 + extra_minutes;
            frame_number + drop_per_min * (total_minutes - total_minutes / 10)
        };
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn format_label(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleTimecodeMapping {
    pub timecode: SmpteTimecode,
    pub frame_number: u64,
    pub frame_start_sample: u64,
    pub subframe_offset_samples: i64,
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TimecodeError> {
    if !(MIN_AUDIO_SAMPLE_RATE_HZ..=MAX_AUDIO_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TimecodeError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn frame_number_to_sample(
    frame_number: u64,
    rate: SmpteFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, TimecodeError> {
    validate_sample_rate(sample_rate_hz)?;
    let max_exclusive = rate.frames_per_day();
    if frame_number >= max_exclusive {
        return Err(TimecodeError::FrameNumberOutOfRange {
            frame_number,
            max_exclusive,
        });
    }
    let (num, den) = rate.exact_ratio();
    let numerator = u128::from(frame_number)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(u128::from(den)))
        .and_then(|v| v.checked_add(u128::from(num) / 2))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    let sample = numerator / u128::from(num);
    u64::try_from(sample).map_err(|_| TimecodeError::ArithmeticOverflow)
}

pub fn sample_to_frame_number(
    sample_pos: u64,
    rate: SmpteFrameRate,
    sample_rate_hz: u32,
) -> Result<u64, TimecodeError> {
    validate_sample_rate(sample_rate_hz)?;
    let (num, den) = rate.exact_ratio();
    let denom = u128::from(sample_rate_hz)
        .checked_mul(u128::from(den))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    let numerator = u128::from(sample_pos)
        .checked_mul(u128::from(num))
        .and_then(|v| v.checked_add(denom / 2))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    let frame = u64::try_from(numerator / denom).map_err(|_| TimecodeError::ArithmeticOverflow)?;
    let max_exclusive = rate.frames_per_day();
    if frame >= max_exclusive {
        return Err(TimecodeError::FrameNumberOutOfRange {
            frame_number: frame,
            max_exclusive,
        });
    }
    Ok(frame)
}

pub fn timecode_to_sample(
    timecode: SmpteTimecode,
    sample_rate_hz: u32,
) -> Result<u64, TimecodeError> {
    frame_number_to_sample(timecode.to_frame_number(), timecode.rate, sample_rate_hz)
}

pub fn sample_to_timecode(
    sample_pos: u64,
    rate: SmpteFrameRate,
    sample_rate_hz: u32,
) -> Result<SampleTimecodeMapping, TimecodeError> {
    let frame_number = sample_to_frame_number(sample_pos, rate, sample_rate_hz)?;
    let timecode = SmpteTimecode::from_frame_number(frame_number, rate)?;
    let frame_start_sample = frame_number_to_sample(frame_number, rate, sample_rate_hz)?;
    let subframe_offset_samples = i128::from(sample_pos)
        .checked_sub(i128::from(frame_start_sample))
        .and_then(|v| i64::try_from(v).ok())
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    Ok(SampleTimecodeMapping {
        timecode,
        frame_number,
        frame_start_sample,
        subframe_offset_samples,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    pub piece_index: u8,
    pub nibble: u8,
}

impl MtcQuarterFrame {
    pub fn from_data_byte(byte: u8) -> Result<Self, TimecodeError> {
        if byte > 0x7F {
            return Err(TimecodeError::InvalidMtcDataByte { byte });
        }
        Ok(Self {
            piece_index: (byte >> 4) & 0x07,
            nibble: byte & 0x0F,
        })
    }

    pub fn to_data_byte(self) -> u8 {
        ((self.piece_index & 0x07) << 4) | (self.nibble & 0x0F)
    }
}

pub fn encode_mtc_quarter_frames(
    timecode: SmpteTimecode,
    direction: TimecodeDirection,
) -> Result<[MtcQuarterFrame; 8], TimecodeError> {
    let rate_code = timecode.rate.mtc_rate_code()?;
    let forward = [
        MtcQuarterFrame {
            piece_index: 0,
            nibble: timecode.frames & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 1,
            nibble: (timecode.frames >> 4) & 0x01,
        },
        MtcQuarterFrame {
            piece_index: 2,
            nibble: timecode.seconds & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 3,
            nibble: (timecode.seconds >> 4) & 0x03,
        },
        MtcQuarterFrame {
            piece_index: 4,
            nibble: timecode.minutes & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 5,
            nibble: (timecode.minutes >> 4) & 0x03,
        },
        MtcQuarterFrame {
            piece_index: 6,
            nibble: timecode.hours & 0x0F,
        },
        MtcQuarterFrame {
            piece_index: 7,
            nibble: ((rate_code & 0x03) << 1) | ((timecode.hours >> 4) & 0x01),
        },
    ];
    match direction {
        TimecodeDirection::Forward => Ok(forward),
        TimecodeDirection::Reverse => Ok([
            forward[7], forward[6], forward[5], forward[4], forward[3], forward[2], forward[1],
            forward[0],
        ]),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcAssembledFrame {
    pub raw_timecode: SmpteTimecode,
    pub compensated_timecode: SmpteTimecode,
    pub direction: TimecodeDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtcAssemblyStatus {
    Collecting {
        received_mask: u8,
        next_piece: Option<u8>,
    },
    Completed(MtcAssembledFrame),
    DiscontinuityReset {
        out_of_order_piece: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtcQuarterFrameAssembler {
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece: Option<u8>,
    direction: Option<TimecodeDirection>,
    completed_count: u64,
    discontinuity_count: u64,
}

impl Default for MtcQuarterFrameAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl MtcQuarterFrameAssembler {
    pub fn new() -> Self {
        Self {
            nibbles: [0; 8],
            received_mask: 0,
            last_piece: None,
            direction: None,
            completed_count: 0,
            discontinuity_count: 0,
        }
    }

    pub fn completed_count(&self) -> u64 {
        self.completed_count
    }

    pub fn discontinuity_count(&self) -> u64 {
        self.discontinuity_count
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.last_piece = None;
        self.direction = None;
    }

    pub fn push_data_byte(&mut self, byte: u8) -> Result<MtcAssemblyStatus, TimecodeError> {
        let piece = MtcQuarterFrame::from_data_byte(byte)?;
        self.push_piece(piece)
    }

    pub fn push_piece(
        &mut self,
        piece: MtcQuarterFrame,
    ) -> Result<MtcAssemblyStatus, TimecodeError> {
        let idx = piece.piece_index;
        if let Some(prev) = self.last_piece {
            let next_forward = prev.checked_add(1).filter(|&v| v < 8);
            let next_reverse = prev.checked_sub(1);
            let matched_direction = match self.direction {
                Some(TimecodeDirection::Forward) => {
                    if next_forward == Some(idx) {
                        Some(TimecodeDirection::Forward)
                    } else {
                        None
                    }
                }
                Some(TimecodeDirection::Reverse) => {
                    if next_reverse == Some(idx) {
                        Some(TimecodeDirection::Reverse)
                    } else {
                        None
                    }
                }
                None => {
                    if next_forward == Some(idx) {
                        Some(TimecodeDirection::Forward)
                    } else if next_reverse == Some(idx) {
                        Some(TimecodeDirection::Reverse)
                    } else {
                        None
                    }
                }
            };
            if let Some(dir) = matched_direction {
                self.direction = Some(dir);
            } else {
                self.discontinuity_count = self.discontinuity_count.saturating_add(1);
                self.reset();
                if idx == 0 || idx == 7 {
                    self.nibbles[usize::from(idx)] = piece.nibble;
                    self.received_mask = 1 << idx;
                    self.last_piece = Some(idx);
                    self.direction = Some(if idx == 0 {
                        TimecodeDirection::Forward
                    } else {
                        TimecodeDirection::Reverse
                    });
                }
                return Ok(MtcAssemblyStatus::DiscontinuityReset {
                    out_of_order_piece: idx,
                });
            }
        } else {
            if idx != 0 && idx != 7 {
                self.discontinuity_count = self.discontinuity_count.saturating_add(1);
                return Ok(MtcAssemblyStatus::DiscontinuityReset {
                    out_of_order_piece: idx,
                });
            }
            self.direction = Some(if idx == 0 {
                TimecodeDirection::Forward
            } else {
                TimecodeDirection::Reverse
            });
        }

        self.nibbles[usize::from(idx)] = piece.nibble;
        self.received_mask |= 1 << idx;
        self.last_piece = Some(idx);

        if self.received_mask == 0xFF {
            let dir = match self.direction {
                Some(d) => d,
                None => TimecodeDirection::Forward,
            };
            let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate_code = (self.nibbles[7] >> 1) & 0x03;
            let rate = SmpteFrameRate::from_mtc_rate_code(rate_code)?;
            let raw_timecode = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
            let day_frames = rate.frames_per_day();
            let raw_frame_num = raw_timecode.to_frame_number();
            let comp_frame_num = match dir {
                TimecodeDirection::Forward => (raw_frame_num + 2) % day_frames,
                TimecodeDirection::Reverse => raw_frame_num,
            };
            let compensated_timecode = SmpteTimecode::from_frame_number(comp_frame_num, rate)?;
            self.completed_count = self.completed_count.saturating_add(1);
            self.reset();
            return Ok(MtcAssemblyStatus::Completed(MtcAssembledFrame {
                raw_timecode,
                compensated_timecode,
                direction: dir,
            }));
        }

        let next_piece = match self.direction {
            Some(TimecodeDirection::Forward) => idx.checked_add(1).filter(|&v| v < 8),
            Some(TimecodeDirection::Reverse) => idx.checked_sub(1),
            None => None,
        };
        Ok(MtcAssemblyStatus::Collecting {
            received_mask: self.received_mask,
            next_piece,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LtcPolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrame {
    pub timecode: SmpteTimecode,
    pub user_bits: u32,
    pub color_frame_flag: bool,
    pub bgf0: bool,
    pub bgf1: bool,
    pub bgf2: bool,
    pub direction: TimecodeDirection,
    pub phase_correction_bit: bool,
}

impl LtcFrame {
    pub fn encode_bits(self) -> Result<[u8; 10], TimecodeError> {
        if !self.timecode.rate.supports_ltc_80bit() {
            return Err(TimecodeError::UnsupportedLtcFrameRate {
                rate: self.timecode.rate,
            });
        }
        let mut word: u128 = 0;
        let put_bits = |w: &mut u128, start: u32, width: u32, value: u32| {
            let mask = (1_u128 << width) - 1;
            *w |= (u128::from(value) & mask) << start;
        };

        let f_units = u32::from(self.timecode.frames % 10);
        let f_tens = u32::from(self.timecode.frames / 10);
        let s_units = u32::from(self.timecode.seconds % 10);
        let s_tens = u32::from(self.timecode.seconds / 10);
        let m_units = u32::from(self.timecode.minutes % 10);
        let m_tens = u32::from(self.timecode.minutes / 10);
        let h_units = u32::from(self.timecode.hours % 10);
        let h_tens = u32::from(self.timecode.hours / 10);

        put_bits(&mut word, 0, 4, f_units);
        put_bits(&mut word, 4, 4, self.user_bits & 0x0F);
        put_bits(&mut word, 8, 2, f_tens);
        put_bits(
            &mut word,
            10,
            1,
            u32::from(self.timecode.rate.is_drop_frame()),
        );
        put_bits(&mut word, 11, 1, u32::from(self.color_frame_flag));
        put_bits(&mut word, 12, 4, (self.user_bits >> 4) & 0x0F);

        put_bits(&mut word, 16, 4, s_units);
        put_bits(&mut word, 20, 4, (self.user_bits >> 8) & 0x0F);
        put_bits(&mut word, 24, 3, s_tens);
        put_bits(&mut word, 28, 4, (self.user_bits >> 12) & 0x0F);

        put_bits(&mut word, 32, 4, m_units);
        put_bits(&mut word, 36, 4, (self.user_bits >> 16) & 0x0F);
        put_bits(&mut word, 40, 3, m_tens);
        put_bits(&mut word, 43, 1, u32::from(self.bgf0));
        put_bits(&mut word, 44, 4, (self.user_bits >> 20) & 0x0F);

        put_bits(&mut word, 48, 4, h_units);
        put_bits(&mut word, 52, 4, (self.user_bits >> 24) & 0x0F);
        put_bits(&mut word, 56, 2, h_tens);
        put_bits(&mut word, 58, 1, u32::from(self.bgf1));
        put_bits(&mut word, 59, 1, u32::from(self.bgf2));
        put_bits(&mut word, 60, 4, (self.user_bits >> 28) & 0x0F);

        put_bits(&mut word, 64, 16, u32::from(LTC_FORWARD_SYNC_WORD));

        let phase_bit_pos = if self.timecode.rate == SmpteFrameRate::Fps25 {
            59_u32
        } else {
            27_u32
        };
        word &= !(1_u128 << phase_bit_pos);
        if word.count_ones() % 2 != 0 {
            word |= 1_u128 << phase_bit_pos;
        }

        if self.direction == TimecodeDirection::Reverse {
            let mut reversed: u128 = 0;
            for bit_idx in 0..80_u32 {
                if ((word >> bit_idx) & 1) != 0 {
                    reversed |= 1_u128 << (79 - bit_idx);
                }
            }
            word = reversed;
        }

        let mut bytes = [0_u8; 10];
        for (i, slot) in bytes.iter_mut().enumerate() {
            *slot = ((word >> (i * 8)) & 0xFF) as u8;
        }
        Ok(bytes)
    }

    pub fn decode_bits(
        bytes: &[u8; 10],
        nominal_rate: SmpteFrameRate,
    ) -> Result<Self, TimecodeError> {
        if !nominal_rate.supports_ltc_80bit() {
            return Err(TimecodeError::UnsupportedLtcFrameRate { rate: nominal_rate });
        }
        let mut raw_word: u128 = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            raw_word |= u128::from(byte) << (i * 8);
        }

        let tail_sync = ((raw_word >> 64) & 0xFFFF) as u16;
        let head_sync = (raw_word & 0xFFFF) as u16;
        let (word, direction) = if tail_sync == LTC_FORWARD_SYNC_WORD {
            (raw_word, TimecodeDirection::Forward)
        } else if head_sync == LTC_REVERSE_SYNC_WORD {
            let mut unreversed: u128 = 0;
            for bit_idx in 0..80_u32 {
                if ((raw_word >> bit_idx) & 1) != 0 {
                    unreversed |= 1_u128 << (79 - bit_idx);
                }
            }
            (unreversed, TimecodeDirection::Reverse)
        } else {
            return Err(TimecodeError::InvalidLtcSyncWord { word: tail_sync });
        };

        let get_bits = |start: u32, width: u32| -> u32 {
            let mask = (1_u128 << width) - 1;
            ((word >> start) & mask) as u32
        };

        let f_units = get_bits(0, 4) as u8;
        let f_tens = get_bits(8, 2) as u8;
        let s_units = get_bits(16, 4) as u8;
        let s_tens = get_bits(24, 3) as u8;
        let m_units = get_bits(32, 4) as u8;
        let m_tens = get_bits(40, 3) as u8;
        let h_units = get_bits(48, 4) as u8;
        let h_tens = get_bits(56, 2) as u8;

        if f_units > 9 {
            return Err(TimecodeError::InvalidLtcBcdField {
                field: "帧个位",
                value: f_units,
            });
        }
        if s_units > 9 {
            return Err(TimecodeError::InvalidLtcBcdField {
                field: "秒个位",
                value: s_units,
            });
        }
        if m_units > 9 {
            return Err(TimecodeError::InvalidLtcBcdField {
                field: "分个位",
                value: m_units,
            });
        }
        if h_units > 9 {
            return Err(TimecodeError::InvalidLtcBcdField {
                field: "时个位",
                value: h_units,
            });
        }

        let frames = f_tens * 10 + f_units;
        let seconds = s_tens * 10 + s_units;
        let minutes = m_tens * 10 + m_units;
        let hours = h_tens * 10 + h_units;

        let drop_flag = get_bits(10, 1) == 1;
        let resolved_rate = match nominal_rate {
            SmpteFrameRate::Fps2997Drop
            | SmpteFrameRate::Fps2997NonDrop
            | SmpteFrameRate::Fps30 => {
                if drop_flag {
                    SmpteFrameRate::Fps2997Drop
                } else {
                    nominal_rate
                }
            }
            other => other,
        };

        let timecode = SmpteTimecode::new(hours, minutes, seconds, frames, resolved_rate)?;
        let user_bits = get_bits(4, 4)
            | (get_bits(12, 4) << 4)
            | (get_bits(20, 4) << 8)
            | (get_bits(28, 4) << 12)
            | (get_bits(36, 4) << 16)
            | (get_bits(44, 4) << 20)
            | (get_bits(52, 4) << 24)
            | (get_bits(60, 4) << 28);

        let phase_bit_pos = if resolved_rate == SmpteFrameRate::Fps25 {
            59_u32
        } else {
            27_u32
        };

        Ok(Self {
            timecode,
            user_bits,
            color_frame_flag: get_bits(11, 1) == 1,
            bgf0: get_bits(43, 1) == 1,
            bgf1: get_bits(58, 1) == 1,
            bgf2: get_bits(59, 1) == 1,
            direction,
            phase_correction_bit: get_bits(phase_bit_pos, 1) == 1,
        })
    }

    pub fn is_biphase_balanced(bytes: &[u8; 10]) -> bool {
        let mut ones = 0_u32;
        for &b in bytes {
            ones += b.count_ones();
        }
        ones % 2 == 0
    }
}

pub fn encode_biphase_mark(bytes: &[u8; 10], polarity: LtcPolarity) -> [i8; 160] {
    let mut half_cells = [0_i8; 160];
    let mut level: i8 = match polarity {
        LtcPolarity::Normal => -1,
        LtcPolarity::Inverted => 1,
    };
    for bit_idx in 0..80_usize {
        let bit = ((bytes[bit_idx / 8] >> (bit_idx % 8)) & 1) == 1;
        level = -level;
        half_cells[bit_idx * 2] = level;
        if bit {
            level = -level;
        }
        half_cells[bit_idx * 2 + 1] = level;
    }
    half_cells
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedBiphaseLtc {
    pub raw_bytes: [u8; 10],
    pub polarity: LtcPolarity,
}

pub fn decode_biphase_mark(half_cells: &[i8]) -> Result<DecodedBiphaseLtc, TimecodeError> {
    if half_cells.len() != 160 {
        return Err(TimecodeError::InvalidBiphaseHalfCellCount {
            count: half_cells.len(),
        });
    }
    let first = half_cells[0];
    if first == 0 {
        return Err(TimecodeError::InvalidBiphaseMarkTransition { bit_index: 0 });
    }
    let polarity = if first > 0 {
        LtcPolarity::Normal
    } else {
        LtcPolarity::Inverted
    };
    let mut raw_bytes = [0_u8; 10];
    let mut prev_end = -first;
    for bit_idx in 0..80_usize {
        let h0 = half_cells[bit_idx * 2];
        let h1 = half_cells[bit_idx * 2 + 1];
        if h0 == 0 || h1 == 0 || (h0 > 0) == (prev_end > 0) {
            return Err(TimecodeError::InvalidBiphaseMarkTransition { bit_index: bit_idx });
        }
        let bit_is_one = (h0 > 0) != (h1 > 0);
        if bit_is_one {
            raw_bytes[bit_idx / 8] |= 1_u8 << (bit_idx % 8);
        }
        prev_end = h1;
    }
    Ok(DecodedBiphaseLtc {
        raw_bytes,
        polarity,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChaseLockState {
    FreeRunning,
    PreLock,
    Locked,
    Flywheel,
    HoldOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseSyncConfig {
    pub frame_rate: SmpteFrameRate,
    pub sample_rate_hz: u32,
    pub prelock_confirm_frames: u32,
    pub lock_enter_window_samples: u64,
    pub lock_exit_window_samples: u64,
    pub max_varispeed_ppm: u32,
    pub flywheel_max_frames: u32,
    pub holdover_max_frames: u32,
    pub jam_sync_enabled: bool,
}

impl ChaseSyncConfig {
    pub fn validate(&self) -> Result<(), TimecodeError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.prelock_confirm_frames == 0 {
            return Err(TimecodeError::InvalidChaseConfig {
                reason: "预锁定确认帧数必须大于零",
            });
        }
        if self.lock_enter_window_samples == 0 {
            return Err(TimecodeError::InvalidChaseConfig {
                reason: "进入锁定漂移窗口必须大于零",
            });
        }
        if self.lock_exit_window_samples < self.lock_enter_window_samples {
            return Err(TimecodeError::InvalidChaseConfig {
                reason: "脱锁迟滞窗口不得小于进入锁定窗口",
            });
        }
        if self.max_varispeed_ppm == 0 || self.max_varispeed_ppm > 200_000 {
            return Err(TimecodeError::InvalidChaseConfig {
                reason: "最大变速牵引百万分比必须在1至200000之间",
            });
        }
        if self.jam_sync_enabled && self.flywheel_max_frames == 0 {
            return Err(TimecodeError::InvalidChaseConfig {
                reason: "启用飞轮保同步时飞轮最大帧数必须大于零",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JamSyncAuditKind {
    PreLockStarted,
    LockAcquired,
    DriftExceededHysteresis,
    SignalLostToFlywheel,
    SignalLostToFreeRunning,
    FlywheelToHoldOver,
    HoldOverExpiredToFreeRunning,
    RelockedFromFlywheel,
    RelockedFromHoldOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JamSyncAuditRecord {
    pub sequence: u64,
    pub from_state: ChaseLockState,
    pub to_state: ChaseLockState,
    pub kind: JamSyncAuditKind,
    pub reference_frame: u64,
    pub drift_samples: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseStepReport {
    pub state: ChaseLockState,
    pub estimated_frame: u64,
    pub drift_samples: i64,
    pub varispeed_ppm: i32,
    pub consecutive_valid_frames: u32,
    pub dropout_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseSyncEngine {
    config: ChaseSyncConfig,
    state: ChaseLockState,
    last_frame: Option<u64>,
    consecutive_valid_frames: u32,
    dropout_frames: u32,
    holdover_frames: u32,
    last_varispeed_ppm: i32,
    audit_sequence: u64,
    audit_log: Vec<JamSyncAuditRecord>,
    state_visit_counts: BTreeMap<ChaseLockState, u64>,
}

impl ChaseSyncEngine {
    pub fn new(config: ChaseSyncConfig) -> Result<Self, TimecodeError> {
        config.validate()?;
        let mut state_visit_counts = BTreeMap::new();
        state_visit_counts.insert(ChaseLockState::FreeRunning, 1);
        Ok(Self {
            config,
            state: ChaseLockState::FreeRunning,
            last_frame: None,
            consecutive_valid_frames: 0,
            dropout_frames: 0,
            holdover_frames: 0,
            last_varispeed_ppm: 0,
            audit_sequence: 0,
            audit_log: Vec::new(),
            state_visit_counts,
        })
    }

    pub fn state(&self) -> ChaseLockState {
        self.state
    }

    pub fn config(&self) -> ChaseSyncConfig {
        self.config
    }

    pub fn audit_log(&self) -> &[JamSyncAuditRecord] {
        &self.audit_log
    }

    pub fn state_visit_counts(&self) -> &BTreeMap<ChaseLockState, u64> {
        &self.state_visit_counts
    }

    fn transition(
        &mut self,
        next_state: ChaseLockState,
        kind: JamSyncAuditKind,
        reference_frame: u64,
        drift_samples: i64,
    ) {
        let prev = self.state;
        self.state = next_state;
        self.audit_sequence = self.audit_sequence.saturating_add(1);
        self.audit_log.push(JamSyncAuditRecord {
            sequence: self.audit_sequence,
            from_state: prev,
            to_state: next_state,
            kind,
            reference_frame,
            drift_samples,
        });
        let entry = self.state_visit_counts.entry(next_state).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn compute_varispeed_ppm(&self, drift_samples: i64) -> i32 {
        let exit_window = self.config.lock_exit_window_samples.max(1);
        let max_ppm = i128::from(self.config.max_varispeed_ppm);
        let scaled = i128::from(drift_samples) * max_ppm / i128::from(exit_window);
        let clamped = scaled.clamp(-max_ppm, max_ppm);
        clamped as i32
    }

    pub fn on_incoming_frame(
        &mut self,
        incoming_frame: u64,
        local_sample_pos: u64,
    ) -> Result<ChaseStepReport, TimecodeError> {
        let target_sample = frame_number_to_sample(
            incoming_frame,
            self.config.frame_rate,
            self.config.sample_rate_hz,
        )?;
        let drift_samples = i128::from(target_sample)
            .checked_sub(i128::from(local_sample_pos))
            .and_then(|v| i64::try_from(v).ok())
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let abs_drift = drift_samples.unsigned_abs();
        let day_frames = self.config.frame_rate.frames_per_day();
        let is_contiguous = match self.last_frame {
            Some(prev) => (prev + 1) % day_frames == incoming_frame,
            None => true,
        };

        match self.state {
            ChaseLockState::FreeRunning => {
                self.consecutive_valid_frames = 1;
                self.dropout_frames = 0;
                self.holdover_frames = 0;
                self.last_frame = Some(incoming_frame);
                self.transition(
                    ChaseLockState::PreLock,
                    JamSyncAuditKind::PreLockStarted,
                    incoming_frame,
                    drift_samples,
                );
                if self.config.prelock_confirm_frames == 1
                    && abs_drift <= self.config.lock_enter_window_samples
                {
                    self.last_varispeed_ppm = self.compute_varispeed_ppm(drift_samples);
                    self.transition(
                        ChaseLockState::Locked,
                        JamSyncAuditKind::LockAcquired,
                        incoming_frame,
                        drift_samples,
                    );
                } else {
                    self.last_varispeed_ppm = 0;
                }
            }
            ChaseLockState::PreLock => {
                if is_contiguous && abs_drift <= self.config.lock_enter_window_samples {
                    self.consecutive_valid_frames = self.consecutive_valid_frames.saturating_add(1);
                } else {
                    self.consecutive_valid_frames = 1;
                }
                self.last_frame = Some(incoming_frame);
                if self.consecutive_valid_frames >= self.config.prelock_confirm_frames
                    && abs_drift <= self.config.lock_enter_window_samples
                {
                    self.last_varispeed_ppm = self.compute_varispeed_ppm(drift_samples);
                    self.transition(
                        ChaseLockState::Locked,
                        JamSyncAuditKind::LockAcquired,
                        incoming_frame,
                        drift_samples,
                    );
                } else {
                    self.last_varispeed_ppm = 0;
                }
            }
            ChaseLockState::Locked => {
                self.last_frame = Some(incoming_frame);
                if is_contiguous && abs_drift <= self.config.lock_exit_window_samples {
                    self.consecutive_valid_frames = self.consecutive_valid_frames.saturating_add(1);
                    self.last_varispeed_ppm = self.compute_varispeed_ppm(drift_samples);
                } else {
                    self.consecutive_valid_frames = 1;
                    self.last_varispeed_ppm = 0;
                    self.transition(
                        ChaseLockState::PreLock,
                        JamSyncAuditKind::DriftExceededHysteresis,
                        incoming_frame,
                        drift_samples,
                    );
                }
            }
            ChaseLockState::Flywheel | ChaseLockState::HoldOver => {
                let was_flywheel = self.state == ChaseLockState::Flywheel;
                self.dropout_frames = 0;
                self.holdover_frames = 0;
                self.last_frame = Some(incoming_frame);
                if abs_drift <= self.config.lock_enter_window_samples {
                    self.consecutive_valid_frames = self.config.prelock_confirm_frames;
                    self.last_varispeed_ppm = self.compute_varispeed_ppm(drift_samples);
                    let kind = if was_flywheel {
                        JamSyncAuditKind::RelockedFromFlywheel
                    } else {
                        JamSyncAuditKind::RelockedFromHoldOver
                    };
                    self.transition(ChaseLockState::Locked, kind, incoming_frame, drift_samples);
                } else {
                    self.consecutive_valid_frames = 1;
                    self.last_varispeed_ppm = 0;
                    self.transition(
                        ChaseLockState::PreLock,
                        JamSyncAuditKind::DriftExceededHysteresis,
                        incoming_frame,
                        drift_samples,
                    );
                }
            }
        }

        Ok(ChaseStepReport {
            state: self.state,
            estimated_frame: incoming_frame,
            drift_samples,
            varispeed_ppm: self.last_varispeed_ppm,
            consecutive_valid_frames: self.consecutive_valid_frames,
            dropout_frames: self.dropout_frames,
        })
    }

    pub fn on_signal_dropout(
        &mut self,
        elapsed_frames: u32,
    ) -> Result<ChaseStepReport, TimecodeError> {
        if elapsed_frames == 0 {
            return Err(TimecodeError::ZeroElapsedFrames);
        }
        let day_frames = self.config.frame_rate.frames_per_day();
        let next_estimated = match self.last_frame {
            Some(prev) => (prev + u64::from(elapsed_frames)) % day_frames,
            None => u64::from(elapsed_frames) % day_frames,
        };
        self.last_frame = Some(next_estimated);

        match self.state {
            ChaseLockState::FreeRunning => {
                self.dropout_frames = self.dropout_frames.saturating_add(elapsed_frames);
                self.last_varispeed_ppm = 0;
            }
            ChaseLockState::PreLock => {
                self.consecutive_valid_frames = 0;
                self.dropout_frames = self.dropout_frames.saturating_add(elapsed_frames);
                self.last_varispeed_ppm = 0;
                self.transition(
                    ChaseLockState::FreeRunning,
                    JamSyncAuditKind::SignalLostToFreeRunning,
                    next_estimated,
                    0,
                );
            }
            ChaseLockState::Locked => {
                self.consecutive_valid_frames = 0;
                if self.config.jam_sync_enabled {
                    self.dropout_frames = elapsed_frames;
                    self.transition(
                        ChaseLockState::Flywheel,
                        JamSyncAuditKind::SignalLostToFlywheel,
                        next_estimated,
                        0,
                    );
                    if self.dropout_frames > self.config.flywheel_max_frames {
                        self.holdover_frames =
                            self.dropout_frames - self.config.flywheel_max_frames;
                        self.last_varispeed_ppm = 0;
                        self.transition(
                            ChaseLockState::HoldOver,
                            JamSyncAuditKind::FlywheelToHoldOver,
                            next_estimated,
                            0,
                        );
                        if self.config.holdover_max_frames > 0
                            && self.holdover_frames > self.config.holdover_max_frames
                        {
                            self.transition(
                                ChaseLockState::FreeRunning,
                                JamSyncAuditKind::HoldOverExpiredToFreeRunning,
                                next_estimated,
                                0,
                            );
                        }
                    }
                } else {
                    self.dropout_frames = elapsed_frames;
                    self.last_varispeed_ppm = 0;
                    self.transition(
                        ChaseLockState::FreeRunning,
                        JamSyncAuditKind::SignalLostToFreeRunning,
                        next_estimated,
                        0,
                    );
                }
            }
            ChaseLockState::Flywheel => {
                self.dropout_frames = self.dropout_frames.saturating_add(elapsed_frames);
                if self.dropout_frames > self.config.flywheel_max_frames {
                    self.holdover_frames = self.dropout_frames - self.config.flywheel_max_frames;
                    self.last_varispeed_ppm = 0;
                    self.transition(
                        ChaseLockState::HoldOver,
                        JamSyncAuditKind::FlywheelToHoldOver,
                        next_estimated,
                        0,
                    );
                    if self.config.holdover_max_frames > 0
                        && self.holdover_frames > self.config.holdover_max_frames
                    {
                        self.transition(
                            ChaseLockState::FreeRunning,
                            JamSyncAuditKind::HoldOverExpiredToFreeRunning,
                            next_estimated,
                            0,
                        );
                    }
                }
            }
            ChaseLockState::HoldOver => {
                self.dropout_frames = self.dropout_frames.saturating_add(elapsed_frames);
                self.holdover_frames = self.holdover_frames.saturating_add(elapsed_frames);
                self.last_varispeed_ppm = 0;
                if self.config.holdover_max_frames > 0
                    && self.holdover_frames > self.config.holdover_max_frames
                {
                    self.transition(
                        ChaseLockState::FreeRunning,
                        JamSyncAuditKind::HoldOverExpiredToFreeRunning,
                        next_estimated,
                        0,
                    );
                }
            }
        }

        Ok(ChaseStepReport {
            state: self.state,
            estimated_frame: next_estimated,
            drift_samples: 0,
            varispeed_ppm: self.last_varispeed_ppm,
            consecutive_valid_frames: self.consecutive_valid_frames,
            dropout_frames: self.dropout_frames,
        })
    }
}

#[cfg(test)]
mod tests;
