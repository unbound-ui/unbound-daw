use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BEXT_FIXED_HEADER_LEN: usize = 602;
const DESC_OFFSET: usize = 0;
const DESC_LEN: usize = 256;
const ORIG_OFFSET: usize = 256;
const ORIG_LEN: usize = 32;
const ORIG_REF_OFFSET: usize = 288;
const ORIG_REF_LEN: usize = 32;
const DATE_OFFSET: usize = 320;
const DATE_LEN: usize = 10;
const TIME_OFFSET: usize = 330;
const TIME_LEN: usize = 8;
const TIME_REF_LOW_OFFSET: usize = 338;
const TIME_REF_HIGH_OFFSET: usize = 342;
const VERSION_OFFSET: usize = 346;
const UMID_OFFSET: usize = 348;
const UMID_LEN: usize = 64;
const LOUDNESS_VALUE_OFFSET: usize = 412;
const LOUDNESS_RANGE_OFFSET: usize = 414;
const MAX_TRUE_PEAK_OFFSET: usize = 416;
const MAX_MOMENTARY_OFFSET: usize = 418;
const MAX_SHORT_TERM_OFFSET: usize = 420;
const RESERVED_OFFSET: usize = 422;
const RESERVED_LEN: usize = 180;
const LOUDNESS_UNSET: i16 = 0x7FFF;
const BEXT_FOURCC: [u8; 4] = *b"bext";
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextTimeRefError {
    PayloadTooShort {
        actual: usize,
        expected_min: usize,
    },
    InvalidChunkFourCc {
        found: [u8; 4],
    },
    ChunkSizeMismatch {
        declared: u32,
        available: usize,
    },
    NonZeroPadByte {
        value: u8,
    },
    InvalidAsciiField {
        field: &'static str,
        byte_index: usize,
        byte_value: u8,
    },
    FieldTooLong {
        field: &'static str,
        actual: usize,
        max_len: usize,
    },
    InvalidOriginationDate {
        raw: String,
        reason: String,
    },
    InvalidOriginationTime {
        raw: String,
        reason: String,
    },
    UnsupportedVersion {
        version: u16,
    },
    UmidDisallowedInV0,
    InvalidUmidLength {
        actual: usize,
    },
    LoudnessDisallowedInLegacyVersion {
        version: u16,
    },
    LoudnessOutOfRange {
        field: &'static str,
        raw_value: i16,
        min_value: i16,
        max_value: i16,
    },
    NonZeroReservedByte {
        offset: usize,
        value: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimecode {
        reason: String,
    },
    TimecodeOverflow {
        time_reference: u64,
    },
    InvalidCodingHistory {
        line_index: usize,
        reason: String,
    },
}

impl BextTimeRefError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::PayloadTooShort {
                actual,
                expected_min,
            } => format!("bext 载荷长度不足：实际 {actual} 字节，至少需要 {expected_min} 字节"),
            Self::InvalidChunkFourCc { found } => {
                format!(
                    "RIFF 块标识无效：期望 bext，实际字节为 [{:02X}, {:02X}, {:02X}, {:02X}]",
                    found[0], found[1], found[2], found[3]
                )
            }
            Self::ChunkSizeMismatch {
                declared,
                available,
            } => format!("bext 块声明长度 {declared} 字节与实际可用载荷 {available} 字节不匹配"),
            Self::NonZeroPadByte { value } => {
                format!("bext 块末尾奇数字节对齐填充必须为 0x00，实际为 0x{value:02X}")
            }
            Self::InvalidAsciiField {
                field,
                byte_index,
                byte_value,
            } => {
                format!("字段 {field} 在偏移 {byte_index} 处包含非法 ASCII 字节 0x{byte_value:02X}")
            }
            Self::FieldTooLong {
                field,
                actual,
                max_len,
            } => format!("字段 {field} 长度超限：实际 {actual} 字节，最大允许 {max_len} 字节"),
            Self::InvalidOriginationDate { raw, reason } => {
                format!("创建日期 OriginationDate 无效（{raw}）：{reason}")
            }
            Self::InvalidOriginationTime { raw, reason } => {
                format!("创建时间 OriginationTime 无效（{raw}）：{reason}")
            }
            Self::UnsupportedVersion { version } => {
                format!("不支持的 bext 版本号：{version}（仅支持 0、1、2）")
            }
            Self::UmidDisallowedInV0 => "bext 版本 0 不允许写入非零 UMID 字段".to_string(),
            Self::InvalidUmidLength { actual } => {
                format!("UMID 长度无效：实际 {actual} 字节，期望 64 字节")
            }
            Self::LoudnessDisallowedInLegacyVersion { version } => {
                format!("bext 版本 {version} 不允许写入响度元数据字段")
            }
            Self::LoudnessOutOfRange {
                field,
                raw_value,
                min_value,
                max_value,
            } => format!(
                "响度字段 {field} 超出合法范围：实际原始值 {raw_value}，允许范围 {min_value}..={max_value}"
            ),
            Self::NonZeroReservedByte { offset, value } => {
                format!("Reserved 保留区在相对偏移 {offset} 处出现非零字节 0x{value:02X}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率无效：{sample_rate_hz} Hz（必须大于 0）")
            }
            Self::InvalidTimecode { reason } => {
                format!("SMPTE 时间码无效：{reason}")
            }
            Self::TimecodeOverflow { time_reference } => {
                format!("64 位采样时间参考值 {time_reference} 换算时间码时发生溢出")
            }
            Self::InvalidCodingHistory { line_index, reason } => {
                format!("CodingHistory 第 {line_index} 行无效：{reason}")
            }
        }
    }
}

impl fmt::Display for BextTimeRefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BextTimeRefError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    pub fn from_u16(version: u16) -> Result<Self, BextTimeRefError> {
        match version {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BextTimeRefError::UnsupportedVersion { version: other }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::V0 => "BWF 版本 0（基础元数据）",
            Self::V1 => "BWF 版本 1（含 SMPTE UMID）",
            Self::V2 => "BWF 版本 2（含 UMID 与响度元数据）",
        }
    }
}

impl fmt::Display for BextVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OriginationDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl OriginationDate {
    pub fn is_leap_year(year: u16) -> bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    pub fn days_in_month(year: u16, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if Self::is_leap_year(year) {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        }
    }

    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BextTimeRefError> {
        let raw = format!("{year:04}-{month:02}-{day:02}");
        if year == 0 || year > 9999 {
            return Err(BextTimeRefError::InvalidOriginationDate {
                raw,
                reason: "年份必须在 0001..=9999 之间".to_string(),
            });
        }
        if !(1..=12).contains(&month) {
            return Err(BextTimeRefError::InvalidOriginationDate {
                raw,
                reason: "月份必须在 01..=12 之间".to_string(),
            });
        }
        let max_day = Self::days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(BextTimeRefError::InvalidOriginationDate {
                raw,
                reason: format!("日期必须在 01..={max_day:02} 之间"),
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Option<Self>, BextTimeRefError> {
        if bytes.len() != DATE_LEN {
            return Err(BextTimeRefError::InvalidOriginationDate {
                raw: String::from_utf8_lossy(bytes).into_owned(),
                reason: format!("固定长度应为 {DATE_LEN} 字节"),
            });
        }
        if bytes.iter().all(|b| *b == 0 || *b == b' ') {
            return Ok(None);
        }
        let raw = String::from_utf8_lossy(bytes).into_owned();
        if bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BextTimeRefError::InvalidOriginationDate {
                raw,
                reason: "必须采用 YYYY-MM-DD 分隔格式".to_string(),
            });
        }
        let year = parse_ascii_digits(&bytes[0..4]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationDate {
                raw: raw.clone(),
                reason: "年份必须为 4 位 ASCII 数字".to_string(),
            }
        })?;
        let month = parse_ascii_digits(&bytes[5..7]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationDate {
                raw: raw.clone(),
                reason: "月份必须为 2 位 ASCII 数字".to_string(),
            }
        })?;
        let day = parse_ascii_digits(&bytes[8..10]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationDate {
                raw,
                reason: "日期必须为 2 位 ASCII 数字".to_string(),
            }
        })?;
        Self::new(year as u16, month as u8, day as u8).map(Some)
    }

    pub fn to_bytes(self) -> [u8; DATE_LEN] {
        let text = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let mut out = [0u8; DATE_LEN];
        out.copy_from_slice(text.as_bytes());
        out
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OriginationTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl OriginationTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, BextTimeRefError> {
        let raw = format!("{hour:02}:{minute:02}:{second:02}");
        if hour > 23 {
            return Err(BextTimeRefError::InvalidOriginationTime {
                raw,
                reason: "小时必须在 00..=23 之间".to_string(),
            });
        }
        if minute > 59 {
            return Err(BextTimeRefError::InvalidOriginationTime {
                raw,
                reason: "分钟必须在 00..=59 之间".to_string(),
            });
        }
        if second > 59 {
            return Err(BextTimeRefError::InvalidOriginationTime {
                raw,
                reason: "秒数必须在 00..=59 之间".to_string(),
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Option<Self>, BextTimeRefError> {
        if bytes.len() != TIME_LEN {
            return Err(BextTimeRefError::InvalidOriginationTime {
                raw: String::from_utf8_lossy(bytes).into_owned(),
                reason: format!("固定长度应为 {TIME_LEN} 字节"),
            });
        }
        if bytes.iter().all(|b| *b == 0 || *b == b' ') {
            return Ok(None);
        }
        let raw = String::from_utf8_lossy(bytes).into_owned();
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(BextTimeRefError::InvalidOriginationTime {
                raw,
                reason: "必须采用 HH:MM:SS 分隔格式".to_string(),
            });
        }
        let hour = parse_ascii_digits(&bytes[0..2]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationTime {
                raw: raw.clone(),
                reason: "小时必须为 2 位 ASCII 数字".to_string(),
            }
        })?;
        let minute = parse_ascii_digits(&bytes[3..5]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationTime {
                raw: raw.clone(),
                reason: "分钟必须为 2 位 ASCII 数字".to_string(),
            }
        })?;
        let second = parse_ascii_digits(&bytes[6..8]).ok_or_else(|| {
            BextTimeRefError::InvalidOriginationTime {
                raw,
                reason: "秒数必须为 2 位 ASCII 数字".to_string(),
            }
        })?;
        Self::new(hour as u8, minute as u8, second as u8).map(Some)
    }

    pub fn to_bytes(self) -> [u8; TIME_LEN] {
        let text = format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second);
        let mut out = [0u8; TIME_LEN];
        out.copy_from_slice(text.as_bytes());
        out
    }

    pub fn seconds_since_midnight(self) -> u32 {
        u32::from(self.hour) * 3600 + u32::from(self.minute) * 60 + u32::from(self.second)
    }

    pub fn format_hms(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TimeReference64 {
    pub samples: u64,
}

impl TimeReference64 {
    pub fn from_parts(low: u32, high: u32) -> Self {
        Self {
            samples: (u64::from(high) << 32) | u64::from(low),
        }
    }

    pub fn low(self) -> u32 {
        (self.samples & 0xFFFF_FFFF) as u32
    }

    pub fn high(self) -> u32 {
        (self.samples >> 32) as u32
    }

    pub fn from_le_bytes(bytes: [u8; 8]) -> Self {
        Self {
            samples: u64::from_le_bytes(bytes),
        }
    }

    pub fn to_le_bytes(self) -> [u8; 8] {
        self.samples.to_le_bytes()
    }

    pub fn to_seconds(self, sample_rate_hz: u32) -> Result<f64, BextTimeRefError> {
        if sample_rate_hz == 0 {
            return Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz });
        }
        Ok((self.samples as f64) / f64::from(sample_rate_hz))
    }

    pub fn to_nanos(self, sample_rate_hz: u32) -> Result<u128, BextTimeRefError> {
        if sample_rate_hz == 0 {
            return Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz });
        }
        Ok((u128::from(self.samples) * 1_000_000_000u128) / u128::from(sample_rate_hz))
    }

    pub fn from_seconds(seconds: f64, sample_rate_hz: u32) -> Result<Self, BextTimeRefError> {
        if sample_rate_hz == 0 {
            return Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz });
        }
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: "秒数必须为非负有限数值".to_string(),
            });
        }
        let scaled = (seconds * f64::from(sample_rate_hz)).round();
        if scaled > (u64::MAX as f64) {
            return Err(BextTimeRefError::TimecodeOverflow {
                time_reference: u64::MAX,
            });
        }
        Ok(Self {
            samples: scaled as u64,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
    Fps50,
    Fps5994Ndf,
    Fps5994Df,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Ndf | Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            _ => 0,
        }
    }

    pub fn exact_rate_num_den(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24000, 1001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30000, 1001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Ndf | Self::Fps5994Df => (60000, 1001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒",
            Self::Fps24 => "24 帧/秒",
            Self::Fps25 => "25 帧/秒",
            Self::Fps2997Ndf => "29.97 非丢帧",
            Self::Fps2997Df => "29.97 丢帧",
            Self::Fps30 => "30 帧/秒",
            Self::Fps50 => "50 帧/秒",
            Self::Fps5994Ndf => "59.94 非丢帧",
            Self::Fps5994Df => "59.94 丢帧",
            Self::Fps60 => "60 帧/秒",
        }
    }
}

impl fmt::Display for TimecodeFrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: TimecodeFrameRate,
    ) -> Result<Self, BextTimeRefError> {
        let nominal = frame_rate.nominal_fps() as u8;
        if minutes >= 60 {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: "分钟必须小于 60".to_string(),
            });
        }
        if seconds >= 60 {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: "秒数必须小于 60".to_string(),
            });
        }
        if frames >= nominal {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: format!("帧号必须小于标称帧率 {nominal}"),
            });
        }
        let drop_frames = frame_rate.drop_frames_per_minute() as u8;
        if drop_frames > 0 && seconds == 0 && (minutes % 10 != 0) && frames < drop_frames {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: "丢帧时间码在非整十分钟的 00 秒处不能使用被丢弃的帧号".to_string(),
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: frame_rate.is_drop_frame(),
        })
    }

    pub fn to_frame_count(self, frame_rate: TimecodeFrameRate) -> Result<u64, BextTimeRefError> {
        let validated = Self::new(
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            frame_rate,
        )?;
        let nominal = u64::from(frame_rate.nominal_fps());
        let total_minutes = u64::from(validated.hours) * 60 + u64::from(validated.minutes);
        let linear_frames = total_minutes * 60 * nominal
            + u64::from(validated.seconds) * nominal
            + u64::from(validated.frames);
        let drop_per_min = u64::from(frame_rate.drop_frames_per_minute());
        if drop_per_min == 0 {
            Ok(linear_frames)
        } else {
            let dropped = drop_per_min * (total_minutes - total_minutes / 10);
            Ok(linear_frames - dropped)
        }
    }

    pub fn from_frame_count(
        frame_count: u64,
        frame_rate: TimecodeFrameRate,
    ) -> Result<Self, BextTimeRefError> {
        let nominal = u64::from(frame_rate.nominal_fps());
        let drop_per_min = u64::from(frame_rate.drop_frames_per_minute());
        let adjusted = if drop_per_min == 0 {
            frame_count
        } else {
            let frames_per_min = nominal * 60 - drop_per_min;
            let frames_per_10min = frames_per_min * 10 + drop_per_min;
            let ten_min_blocks = frame_count / frames_per_10min;
            let rem = frame_count % frames_per_10min;
            let extra_dropped = if rem < drop_per_min {
                0
            } else {
                drop_per_min * ((rem - drop_per_min) / frames_per_min)
            };
            frame_count + drop_per_min * 9 * ten_min_blocks + extra_dropped
        };
        let frames = adjusted % nominal;
        let total_seconds = adjusted / nominal;
        let seconds = total_seconds % 60;
        let total_minutes = total_seconds / 60;
        let minutes = total_minutes % 60;
        let hours = total_minutes / 60;
        if hours > u64::from(u8::MAX) {
            return Err(BextTimeRefError::InvalidTimecode {
                reason: "小时字段超出 0..=255 范围".to_string(),
            });
        }
        Ok(Self {
            hours: hours as u8,
            minutes: minutes as u8,
            seconds: seconds as u8,
            frames: frames as u8,
            drop_frame: frame_rate.is_drop_frame(),
        })
    }

    pub fn format_tc(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignedTimecode {
    pub timecode: SmpteTimecode,
    pub sample_residual: i64,
    pub frame_start_sample: u64,
    pub is_exact_frame_boundary: bool,
}

pub fn time_reference_to_timecode(
    time_reference: TimeReference64,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
) -> Result<AlignedTimecode, BextTimeRefError> {
    if sample_rate_hz == 0 {
        return Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz });
    }
    let (num, den) = frame_rate.exact_rate_num_den();
    let sr = u128::from(sample_rate_hz);
    let samples = u128::from(time_reference.samples);
    let frame_count_u128 = (samples * u128::from(num)) / (sr * u128::from(den));
    let frame_count =
        u64::try_from(frame_count_u128).map_err(|_| BextTimeRefError::TimecodeOverflow {
            time_reference: time_reference.samples,
        })?;
    let timecode = SmpteTimecode::from_frame_count(frame_count, frame_rate)?;
    let frame_start_u128 = (u128::from(frame_count) * sr * u128::from(den)) / u128::from(num);
    let frame_start_sample =
        u64::try_from(frame_start_u128).map_err(|_| BextTimeRefError::TimecodeOverflow {
            time_reference: time_reference.samples,
        })?;
    let residual_i128 = (samples as i128) - (frame_start_sample as i128);
    let sample_residual =
        i64::try_from(residual_i128).map_err(|_| BextTimeRefError::TimecodeOverflow {
            time_reference: time_reference.samples,
        })?;
    Ok(AlignedTimecode {
        timecode,
        sample_residual,
        frame_start_sample,
        is_exact_frame_boundary: sample_residual == 0,
    })
}

pub fn timecode_to_time_reference(
    timecode: SmpteTimecode,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
) -> Result<TimeReference64, BextTimeRefError> {
    if sample_rate_hz == 0 {
        return Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz });
    }
    let frame_count = timecode.to_frame_count(frame_rate)?;
    let (num, den) = frame_rate.exact_rate_num_den();
    let samples_u128 =
        (u128::from(frame_count) * u128::from(sample_rate_hz) * u128::from(den)) / u128::from(num);
    let samples = u64::try_from(samples_u128).map_err(|_| BextTimeRefError::TimecodeOverflow {
        time_reference: u64::MAX,
    })?;
    Ok(TimeReference64 { samples })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmidStatus {
    Empty,
    Basic,
    Extended,
    CustomNonZero,
}

impl UmidStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空 UMID（全零）",
            Self::Basic => "基础 UMID（32 字节）",
            Self::Extended => "扩展 UMID（64 字节）",
            Self::CustomNonZero => "自定义非零 UMID",
        }
    }
}

impl fmt::Display for UmidStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextUmid {
    pub bytes: [u8; UMID_LEN],
}

impl Default for BextUmid {
    fn default() -> Self {
        Self::empty()
    }
}

impl BextUmid {
    pub fn empty() -> Self {
        Self {
            bytes: [0u8; UMID_LEN],
        }
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, BextTimeRefError> {
        if slice.len() != UMID_LEN {
            return Err(BextTimeRefError::InvalidUmidLength {
                actual: slice.len(),
            });
        }
        let mut bytes = [0u8; UMID_LEN];
        bytes.copy_from_slice(slice);
        Ok(Self { bytes })
    }

    pub fn is_zero(self) -> bool {
        self.bytes.iter().all(|b| *b == 0)
    }

    pub fn status(self) -> UmidStatus {
        if self.is_zero() {
            UmidStatus::Empty
        } else if self.bytes[12] == 0x13 && self.bytes[32..].iter().all(|b| *b == 0) {
            UmidStatus::Basic
        } else if self.bytes[12] == 0x33 {
            UmidStatus::Extended
        } else {
            UmidStatus::CustomNonZero
        }
    }

    pub fn to_hex_string(self) -> String {
        let mut out = String::with_capacity(UMID_LEN * 2);
        for b in self.bytes {
            out.push_str(&format!("{b:02X}"));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BextLoudness {
    pub loudness_value: Option<i16>,
    pub loudness_range: Option<i16>,
    pub max_true_peak_level: Option<i16>,
    pub max_momentary_loudness: Option<i16>,
    pub max_short_term_loudness: Option<i16>,
}

impl BextLoudness {
    pub fn unset() -> Self {
        Self::default()
    }

    pub fn is_all_unset(self) -> bool {
        self.loudness_value.is_none()
            && self.loudness_range.is_none()
            && self.max_true_peak_level.is_none()
            && self.max_momentary_loudness.is_none()
            && self.max_short_term_loudness.is_none()
    }

    pub fn decode_from_slice(bytes: &[u8]) -> Result<Self, BextTimeRefError> {
        if bytes.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextTimeRefError::PayloadTooShort {
                actual: bytes.len(),
                expected_min: BEXT_FIXED_HEADER_LEN,
            });
        }
        Ok(Self {
            loudness_value: decode_loudness_i16(
                &bytes[LOUDNESS_VALUE_OFFSET..LOUDNESS_VALUE_OFFSET + 2],
            ),
            loudness_range: decode_loudness_i16(
                &bytes[LOUDNESS_RANGE_OFFSET..LOUDNESS_RANGE_OFFSET + 2],
            ),
            max_true_peak_level: decode_loudness_i16(
                &bytes[MAX_TRUE_PEAK_OFFSET..MAX_TRUE_PEAK_OFFSET + 2],
            ),
            max_momentary_loudness: decode_loudness_i16(
                &bytes[MAX_MOMENTARY_OFFSET..MAX_MOMENTARY_OFFSET + 2],
            ),
            max_short_term_loudness: decode_loudness_i16(
                &bytes[MAX_SHORT_TERM_OFFSET..MAX_SHORT_TERM_OFFSET + 2],
            ),
        })
    }

    pub fn encode_to_slice(self, out: &mut [u8]) -> Result<(), BextTimeRefError> {
        if out.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextTimeRefError::PayloadTooShort {
                actual: out.len(),
                expected_min: BEXT_FIXED_HEADER_LEN,
            });
        }
        write_i16_le(
            out,
            LOUDNESS_VALUE_OFFSET,
            self.loudness_value.unwrap_or(LOUDNESS_UNSET),
        );
        write_i16_le(
            out,
            LOUDNESS_RANGE_OFFSET,
            self.loudness_range.unwrap_or(LOUDNESS_UNSET),
        );
        write_i16_le(
            out,
            MAX_TRUE_PEAK_OFFSET,
            self.max_true_peak_level.unwrap_or(LOUDNESS_UNSET),
        );
        write_i16_le(
            out,
            MAX_MOMENTARY_OFFSET,
            self.max_momentary_loudness.unwrap_or(LOUDNESS_UNSET),
        );
        write_i16_le(
            out,
            MAX_SHORT_TERM_OFFSET,
            self.max_short_term_loudness.unwrap_or(LOUDNESS_UNSET),
        );
        Ok(())
    }

    pub fn validate(self, version: BextVersion) -> Result<(), BextTimeRefError> {
        if version != BextVersion::V2 {
            if !self.is_all_unset() {
                return Err(BextTimeRefError::LoudnessDisallowedInLegacyVersion {
                    version: version.as_u16(),
                });
            }
            return Ok(());
        }
        validate_loudness_range("LoudnessValue", self.loudness_value, -9900, 0)?;
        validate_loudness_range("LoudnessRange", self.loudness_range, 0, 9900)?;
        validate_loudness_range("MaxTruePeakLevel", self.max_true_peak_level, -9900, 2000)?;
        validate_loudness_range(
            "MaxMomentaryLoudness",
            self.max_momentary_loudness,
            -9900,
            0,
        )?;
        validate_loudness_range(
            "MaxShortTermLoudness",
            self.max_short_term_loudness,
            -9900,
            0,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextValidationOptions {
    pub strict_reserved_zero: bool,
    pub strict_ascii_strings: bool,
    pub validate_coding_history: bool,
}

impl Default for BextValidationOptions {
    fn default() -> Self {
        Self {
            strict_reserved_zero: true,
            strict_ascii_strings: true,
            validate_coding_history: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextMetadata {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: Option<OriginationDate>,
    pub origination_time: Option<OriginationTime>,
    pub time_reference: TimeReference64,
    pub version: BextVersion,
    pub umid: BextUmid,
    pub loudness: BextLoudness,
    pub coding_history: String,
}

impl BextMetadata {
    pub fn decode_payload(bytes: &[u8]) -> Result<Self, BextTimeRefError> {
        Self::decode_payload_with_options(bytes, BextValidationOptions::default())
    }

    pub fn decode_payload_with_options(
        bytes: &[u8],
        options: BextValidationOptions,
    ) -> Result<Self, BextTimeRefError> {
        if bytes.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextTimeRefError::PayloadTooShort {
                actual: bytes.len(),
                expected_min: BEXT_FIXED_HEADER_LEN,
            });
        }
        let version_raw = u16::from_le_bytes([bytes[VERSION_OFFSET], bytes[VERSION_OFFSET + 1]]);
        let version = BextVersion::from_u16(version_raw)?;
        let description = decode_fixed_string(
            &bytes[DESC_OFFSET..DESC_OFFSET + DESC_LEN],
            "Description",
            options.strict_ascii_strings,
        )?;
        let originator = decode_fixed_string(
            &bytes[ORIG_OFFSET..ORIG_OFFSET + ORIG_LEN],
            "Originator",
            options.strict_ascii_strings,
        )?;
        let originator_reference = decode_fixed_string(
            &bytes[ORIG_REF_OFFSET..ORIG_REF_OFFSET + ORIG_REF_LEN],
            "OriginatorReference",
            options.strict_ascii_strings,
        )?;
        let origination_date =
            OriginationDate::parse_bytes(&bytes[DATE_OFFSET..DATE_OFFSET + DATE_LEN])?;
        let origination_time =
            OriginationTime::parse_bytes(&bytes[TIME_OFFSET..TIME_OFFSET + TIME_LEN])?;
        let time_ref_low = u32::from_le_bytes([
            bytes[TIME_REF_LOW_OFFSET],
            bytes[TIME_REF_LOW_OFFSET + 1],
            bytes[TIME_REF_LOW_OFFSET + 2],
            bytes[TIME_REF_LOW_OFFSET + 3],
        ]);
        let time_ref_high = u32::from_le_bytes([
            bytes[TIME_REF_HIGH_OFFSET],
            bytes[TIME_REF_HIGH_OFFSET + 1],
            bytes[TIME_REF_HIGH_OFFSET + 2],
            bytes[TIME_REF_HIGH_OFFSET + 3],
        ]);
        let time_reference = TimeReference64::from_parts(time_ref_low, time_ref_high);
        let umid = BextUmid::from_slice(&bytes[UMID_OFFSET..UMID_OFFSET + UMID_LEN])?;
        if version == BextVersion::V0 && !umid.is_zero() {
            return Err(BextTimeRefError::UmidDisallowedInV0);
        }
        let loudness = if version == BextVersion::V2 {
            let parsed = BextLoudness::decode_from_slice(bytes)?;
            parsed.validate(version)?;
            parsed
        } else {
            let raw_slice = &bytes[LOUDNESS_VALUE_OFFSET..RESERVED_OFFSET];
            if raw_slice.iter().any(|b| *b != 0) {
                return Err(BextTimeRefError::LoudnessDisallowedInLegacyVersion {
                    version: version.as_u16(),
                });
            }
            BextLoudness::unset()
        };
        if options.strict_reserved_zero {
            for (rel_idx, byte_val) in bytes[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN]
                .iter()
                .enumerate()
            {
                if *byte_val != 0 {
                    return Err(BextTimeRefError::NonZeroReservedByte {
                        offset: rel_idx,
                        value: *byte_val,
                    });
                }
            }
        }
        let history_bytes = &bytes[BEXT_FIXED_HEADER_LEN..];
        let trimmed_history = trim_trailing_nul(history_bytes);
        let coding_history = if trimmed_history.is_empty() {
            String::new()
        } else {
            if options.validate_coding_history {
                validate_coding_history_bytes(trimmed_history)?;
            }
            String::from_utf8_lossy(trimmed_history).into_owned()
        };
        Ok(Self {
            description,
            originator,
            originator_reference,
            origination_date,
            origination_time,
            time_reference,
            version,
            umid,
            loudness,
            coding_history,
        })
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, BextTimeRefError> {
        if self.version == BextVersion::V0 && !self.umid.is_zero() {
            return Err(BextTimeRefError::UmidDisallowedInV0);
        }
        self.loudness.validate(self.version)?;
        if !self.coding_history.is_empty() {
            validate_coding_history_bytes(self.coding_history.as_bytes())?;
        }
        let mut out = vec![0u8; BEXT_FIXED_HEADER_LEN + self.coding_history.len()];
        encode_fixed_string(
            &self.description,
            &mut out[DESC_OFFSET..DESC_OFFSET + DESC_LEN],
            "Description",
        )?;
        encode_fixed_string(
            &self.originator,
            &mut out[ORIG_OFFSET..ORIG_OFFSET + ORIG_LEN],
            "Originator",
        )?;
        encode_fixed_string(
            &self.originator_reference,
            &mut out[ORIG_REF_OFFSET..ORIG_REF_OFFSET + ORIG_REF_LEN],
            "OriginatorReference",
        )?;
        if let Some(date) = self.origination_date {
            out[DATE_OFFSET..DATE_OFFSET + DATE_LEN].copy_from_slice(&date.to_bytes());
        }
        if let Some(time) = self.origination_time {
            out[TIME_OFFSET..TIME_OFFSET + TIME_LEN].copy_from_slice(&time.to_bytes());
        }
        let low_bytes = self.time_reference.low().to_le_bytes();
        let high_bytes = self.time_reference.high().to_le_bytes();
        out[TIME_REF_LOW_OFFSET..TIME_REF_LOW_OFFSET + 4].copy_from_slice(&low_bytes);
        out[TIME_REF_HIGH_OFFSET..TIME_REF_HIGH_OFFSET + 4].copy_from_slice(&high_bytes);
        let ver_bytes = self.version.as_u16().to_le_bytes();
        out[VERSION_OFFSET..VERSION_OFFSET + 2].copy_from_slice(&ver_bytes);
        out[UMID_OFFSET..UMID_OFFSET + UMID_LEN].copy_from_slice(&self.umid.bytes);
        if self.version == BextVersion::V2 {
            self.loudness.encode_to_slice(&mut out)?;
        }
        if !self.coding_history.is_empty() {
            out[BEXT_FIXED_HEADER_LEN..].copy_from_slice(self.coding_history.as_bytes());
        }
        Ok(out)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BextTimeRefError> {
        let payload = self.encode_payload()?;
        let size = u32::try_from(payload.len()).map_err(|_| BextTimeRefError::FieldTooLong {
            field: "bext_chunk",
            actual: payload.len(),
            max_len: u32::MAX as usize,
        })?;
        let pad = payload.len() % 2;
        let mut chunk = Vec::with_capacity(8 + payload.len() + pad);
        chunk.extend_from_slice(&BEXT_FOURCC);
        chunk.extend_from_slice(&size.to_le_bytes());
        chunk.extend_from_slice(&payload);
        if pad == 1 {
            chunk.push(0);
        }
        Ok(chunk)
    }

    pub fn decode_riff_chunk(
        chunk: &[u8],
        options: BextValidationOptions,
    ) -> Result<Self, BextTimeRefError> {
        if chunk.len() < 8 {
            return Err(BextTimeRefError::PayloadTooShort {
                actual: chunk.len(),
                expected_min: 8 + BEXT_FIXED_HEADER_LEN,
            });
        }
        let fourcc = [chunk[0], chunk[1], chunk[2], chunk[3]];
        if fourcc != BEXT_FOURCC {
            return Err(BextTimeRefError::InvalidChunkFourCc { found: fourcc });
        }
        let declared = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let declared_usize = declared as usize;
        let available = chunk.len() - 8;
        let expected_pad = declared_usize % 2;
        if available < declared_usize + expected_pad {
            return Err(BextTimeRefError::ChunkSizeMismatch {
                declared,
                available,
            });
        }
        if expected_pad == 1 {
            let pad_byte = chunk[8 + declared_usize];
            if pad_byte != 0 {
                return Err(BextTimeRefError::NonZeroPadByte { value: pad_byte });
            }
        }
        Self::decode_payload_with_options(&chunk[8..8 + declared_usize], options)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextAuditReport {
    pub version: Option<BextVersion>,
    pub field_lengths: BTreeMap<String, usize>,
    pub warnings: BTreeSet<String>,
    pub errors: BTreeSet<String>,
    pub time_reference: Option<TimeReference64>,
    pub digest_fnv1a64: u64,
}

impl BextAuditReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn audit_bext_payload(bytes: &[u8], options: BextValidationOptions) -> BextAuditReport {
    let mut field_lengths = BTreeMap::new();
    let mut warnings = BTreeSet::new();
    let mut errors = BTreeSet::new();
    let digest_fnv1a64 = fnv1a_64(bytes);

    field_lengths.insert("payload_total".to_string(), bytes.len());

    match BextMetadata::decode_payload_with_options(bytes, options) {
        Ok(meta) => {
            field_lengths.insert("Description".to_string(), meta.description.len());
            field_lengths.insert("Originator".to_string(), meta.originator.len());
            field_lengths.insert(
                "OriginatorReference".to_string(),
                meta.originator_reference.len(),
            );
            field_lengths.insert("CodingHistory".to_string(), meta.coding_history.len());
            if meta.origination_date.is_none() {
                warnings.insert("缺少创建日期 OriginationDate".to_string());
            }
            if meta.origination_time.is_none() {
                warnings.insert("缺少创建时间 OriginationTime".to_string());
            }
            if meta.version == BextVersion::V2 && meta.loudness.is_all_unset() {
                warnings.insert("版本 2 响度字段全部为未定义哨兵值 0x7FFF".to_string());
            }
            BextAuditReport {
                version: Some(meta.version),
                field_lengths,
                warnings,
                errors,
                time_reference: Some(meta.time_reference),
                digest_fnv1a64,
            }
        }
        Err(err) => {
            errors.insert(err.message_zh());
            BextAuditReport {
                version: None,
                field_lengths,
                warnings,
                errors,
                time_reference: None,
                digest_fnv1a64,
            }
        }
    }
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn parse_ascii_digits(bytes: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    for b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u32::from(*b - b'0');
    }
    Some(value)
}

fn decode_fixed_string(
    slice: &[u8],
    field: &'static str,
    strict_ascii: bool,
) -> Result<String, BextTimeRefError> {
    let trimmed = trim_trailing_nul(slice);
    if strict_ascii {
        for (idx, b) in trimmed.iter().enumerate() {
            if !b.is_ascii() || (*b < 0x20 && *b != b'\t') {
                return Err(BextTimeRefError::InvalidAsciiField {
                    field,
                    byte_index: idx,
                    byte_value: *b,
                });
            }
        }
    }
    Ok(String::from_utf8_lossy(trimmed).into_owned())
}

fn encode_fixed_string(
    value: &str,
    dest: &mut [u8],
    field: &'static str,
) -> Result<(), BextTimeRefError> {
    let bytes = value.as_bytes();
    if bytes.len() > dest.len() {
        return Err(BextTimeRefError::FieldTooLong {
            field,
            actual: bytes.len(),
            max_len: dest.len(),
        });
    }
    for (idx, b) in bytes.iter().enumerate() {
        if !b.is_ascii() || (*b < 0x20 && *b != b'\t') {
            return Err(BextTimeRefError::InvalidAsciiField {
                field,
                byte_index: idx,
                byte_value: *b,
            });
        }
    }
    dest[..bytes.len()].copy_from_slice(bytes);
    Ok(())
}

fn trim_trailing_nul(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    &bytes[..end]
}

fn decode_loudness_i16(bytes: &[u8]) -> Option<i16> {
    let value = i16::from_le_bytes([bytes[0], bytes[1]]);
    if value == LOUDNESS_UNSET {
        None
    } else {
        Some(value)
    }
}

fn write_i16_le(dest: &mut [u8], offset: usize, value: i16) {
    let encoded = value.to_le_bytes();
    dest[offset..offset + 2].copy_from_slice(&encoded);
}

fn validate_loudness_range(
    field: &'static str,
    value: Option<i16>,
    min_value: i16,
    max_value: i16,
) -> Result<(), BextTimeRefError> {
    if let Some(raw_value) = value
        && (raw_value < min_value || raw_value > max_value)
    {
        return Err(BextTimeRefError::LoudnessOutOfRange {
            field,
            raw_value,
            min_value,
            max_value,
        });
    }
    Ok(())
}

fn validate_coding_history_bytes(bytes: &[u8]) -> Result<(), BextTimeRefError> {
    for (idx, b) in bytes.iter().enumerate() {
        if !b.is_ascii() || (*b < 0x20 && *b != b'\r' && *b != b'\n' && *b != b'\t') {
            return Err(BextTimeRefError::InvalidCodingHistory {
                line_index: idx,
                reason: format!("包含非法控制或非 ASCII 字节 0x{b:02X}"),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
