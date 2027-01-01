use std::fmt;

const BEXT_FIXED_SIZE: usize = 602;
const BEXT_CHUNK_ID: [u8; 4] = *b"bext";
const DESC_START: usize = 0;
const DESC_END: usize = 256;
const ORIG_START: usize = 256;
const ORIG_END: usize = 288;
const ORIG_REF_START: usize = 288;
const ORIG_REF_END: usize = 320;
const DATE_START: usize = 320;
const DATE_END: usize = 330;
const TIME_START: usize = 330;
const TIME_END: usize = 338;
const TIME_REF_LOW_START: usize = 338;
const TIME_REF_HIGH_START: usize = 342;
const VERSION_START: usize = 346;
const UMID_START: usize = 348;
const UMID_END: usize = 412;
const LOUDNESS_START: usize = 412;
const LOUDNESS_END: usize = 422;
const RESERVED_START: usize = 422;
const RESERVED_END: usize = 602;
const LOUDNESS_UNDEFINED: i16 = 0x7FFF;
const LOUDNESS_VALUE_MIN: i16 = -9900;
const LOUDNESS_VALUE_MAX: i16 = 0;
const LOUDNESS_RANGE_MIN: i16 = 0;
const LOUDNESS_RANGE_MAX: i16 = 9900;
const TRUE_PEAK_MIN: i16 = -9900;
const TRUE_PEAK_MAX: i16 = 3000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextSpecError {
    BufferTooShort {
        actual: usize,
        required: usize,
    },
    InvalidChunkId {
        actual: [u8; 4],
    },
    ChunkSizeMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidVersion {
        version: u16,
    },
    InvalidDate {
        raw: String,
    },
    InvalidTime {
        raw: String,
    },
    NonAsciiField {
        field: &'static str,
        byte: u8,
    },
    InvalidUtf8Field {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    TimeReferenceOverflow,
    TimecodeOutOfRange {
        hours: u32,
        minutes: u8,
        seconds: u8,
        frames: u32,
    },
    InvalidDropFrameRate {
        numerator: u32,
        denominator: u32,
    },
    UmidNotAllowedInVersionZero,
    ReservedNotZeroed {
        offset: usize,
        byte: u8,
    },
    LoudnessNotAllowedInVersion {
        version: u16,
    },
    LoudnessOutOfRange {
        field: &'static str,
        value: i16,
        min: i16,
        max: i16,
    },
    InvalidCodingHistoryByte {
        index: usize,
        byte: u8,
    },
    NonFiniteSeconds,
}

impl fmt::Display for BextSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { actual, required } => {
                write!(
                    f,
                    "缓冲区长度不足：实际 {actual} 字节，至少需要 {required} 字节"
                )
            }
            Self::InvalidChunkId { actual } => {
                write!(f, "元数据块标识非法：期望 bext，实际字节 {actual:?}")
            }
            Self::ChunkSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "元数据块大小不匹配：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidVersion { version } => {
                write!(f, "不支持的广播波形版本号：{version}，仅允许 0、1 或 2")
            }
            Self::InvalidDate { raw } => {
                write!(f, "创建日期格式或日历值非法：{raw}")
            }
            Self::InvalidTime { raw } => {
                write!(f, "创建时间格式或取值非法：{raw}")
            }
            Self::NonAsciiField { field, byte } => {
                write!(f, "字段 {field} 包含非 ASCII 字节：0x{byte:02X}")
            }
            Self::InvalidUtf8Field { field } => {
                write!(f, "字段 {field} 不是有效的 UTF-8 编码")
            }
            Self::FieldTooLong {
                field,
                max_bytes,
                actual_bytes,
            } => {
                write!(
                    f,
                    "字段 {field} 超出定长上限：实际 {actual_bytes} 字节，上限 {max_bytes} 字节"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "帧率非法：{numerator}/{denominator}，分子与分母均必须大于 0"
                )
            }
            Self::TimeReferenceOverflow => {
                write!(f, "采样时间引用换算结果超出 64 位无符号整数范围")
            }
            Self::TimecodeOutOfRange {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "时间码字段越界：{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"
                )
            }
            Self::InvalidDropFrameRate {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "丢帧时间码仅支持 29.97 或 59.94 帧率，当前为 {numerator}/{denominator}"
                )
            }
            Self::UmidNotAllowedInVersionZero => {
                write!(f, "版本 0 不允许写入非零的通用物料标识符")
            }
            Self::ReservedNotZeroed { offset, byte } => {
                write!(f, "保留区域偏移 {offset} 处未清零：0x{byte:02X}")
            }
            Self::LoudnessNotAllowedInVersion { version } => {
                write!(f, "版本 {version} 不允许写入非未定义的响度参数")
            }
            Self::LoudnessOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "响度字段 {field} 数值 {value} 超出允许范围 [{min}, {max}]"
                )
            }
            Self::InvalidCodingHistoryByte { index, byte } => {
                write!(f, "编码历史在偏移 {index} 处包含非法字节：0x{byte:02X}")
            }
            Self::NonFiniteSeconds => {
                write!(f, "秒数必须为有限且非负的浮点数")
            }
        }
    }
}

impl std::error::Error for BextSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextFieldOffset {
    pub name: &'static str,
    pub start: usize,
    pub end: usize,
}

impl BextFieldOffset {
    pub fn len(self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

pub fn bext_fixed_header_size() -> usize {
    BEXT_FIXED_SIZE
}

pub fn bext_loudness_undefined() -> i16 {
    LOUDNESS_UNDEFINED
}

pub fn bext_field_layout() -> [BextFieldOffset; 15] {
    [
        BextFieldOffset {
            name: "Description",
            start: DESC_START,
            end: DESC_END,
        },
        BextFieldOffset {
            name: "Originator",
            start: ORIG_START,
            end: ORIG_END,
        },
        BextFieldOffset {
            name: "OriginatorReference",
            start: ORIG_REF_START,
            end: ORIG_REF_END,
        },
        BextFieldOffset {
            name: "OriginationDate",
            start: DATE_START,
            end: DATE_END,
        },
        BextFieldOffset {
            name: "OriginationTime",
            start: TIME_START,
            end: TIME_END,
        },
        BextFieldOffset {
            name: "TimeReferenceLow",
            start: TIME_REF_LOW_START,
            end: TIME_REF_HIGH_START,
        },
        BextFieldOffset {
            name: "TimeReferenceHigh",
            start: TIME_REF_HIGH_START,
            end: VERSION_START,
        },
        BextFieldOffset {
            name: "Version",
            start: VERSION_START,
            end: UMID_START,
        },
        BextFieldOffset {
            name: "UMID",
            start: UMID_START,
            end: UMID_END,
        },
        BextFieldOffset {
            name: "LoudnessValue",
            start: 412,
            end: 414,
        },
        BextFieldOffset {
            name: "LoudnessRange",
            start: 414,
            end: 416,
        },
        BextFieldOffset {
            name: "MaxTruePeakLevel",
            start: 416,
            end: 418,
        },
        BextFieldOffset {
            name: "MaxMomentaryLoudness",
            start: 418,
            end: 420,
        },
        BextFieldOffset {
            name: "MaxShortTermLoudness",
            start: 420,
            end: 422,
        },
        BextFieldOffset {
            name: "Reserved",
            start: RESERVED_START,
            end: RESERVED_END,
        },
    ]
}

pub fn truncate_utf8_safe(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut boundary = max_bytes;
    while boundary > 0 && !input.is_char_boundary(boundary) {
        boundary -= 1;
    }
    &input[..boundary]
}

pub fn truncate_ascii_safe(input: &str, max_bytes: usize) -> &str {
    let mut count = 0usize;
    for byte in input.bytes() {
        if count == max_bytes || byte > 0x7F {
            break;
        }
        count += 1;
    }
    &input[..count]
}

pub fn validate_ascii_text(field: &'static str, raw: &[u8]) -> Result<(), BextSpecError> {
    for &byte in raw {
        if byte > 0x7F {
            return Err(BextSpecError::NonAsciiField { field, byte });
        }
    }
    Ok(())
}

pub fn encode_fixed_utf8_field(input: &str, slot_len: usize) -> Vec<u8> {
    let truncated = truncate_utf8_safe(input, slot_len);
    let mut out = vec![0u8; slot_len];
    out[..truncated.len()].copy_from_slice(truncated.as_bytes());
    out
}

pub fn decode_fixed_utf8_field(field: &'static str, raw: &[u8]) -> Result<String, BextSpecError> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let text =
        std::str::from_utf8(&raw[..end]).map_err(|_| BextSpecError::InvalidUtf8Field { field })?;
    Ok(text.to_string())
}

pub fn decode_fixed_ascii_field(field: &'static str, raw: &[u8]) -> Result<String, BextSpecError> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    validate_ascii_text(field, &raw[..end])?;
    let text =
        std::str::from_utf8(&raw[..end]).map_err(|_| BextSpecError::InvalidUtf8Field { field })?;
    Ok(text.to_string())
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl BextDate {
    pub fn validate(self) -> Result<(), BextSpecError> {
        let max_day = days_in_month(self.year, self.month);
        if self.year == 0 || self.year > 9999 || max_day == 0 || self.day == 0 || self.day > max_day
        {
            return Err(BextSpecError::InvalidDate {
                raw: self.format_iso(),
            });
        }
        Ok(())
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn parse_iso(raw: &str) -> Result<Self, BextSpecError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BextSpecError::InvalidDate {
                raw: raw.to_string(),
            });
        }
        let year = parse_digits(&bytes[0..4]).ok_or_else(|| BextSpecError::InvalidDate {
            raw: raw.to_string(),
        })?;
        let month = parse_digits(&bytes[5..7]).ok_or_else(|| BextSpecError::InvalidDate {
            raw: raw.to_string(),
        })?;
        let day = parse_digits(&bytes[8..10]).ok_or_else(|| BextSpecError::InvalidDate {
            raw: raw.to_string(),
        })?;
        let date = Self {
            year: year as u16,
            month: month as u8,
            day: day as u8,
        };
        date.validate()?;
        Ok(date)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl BextTime {
    pub fn validate(self) -> Result<(), BextSpecError> {
        if self.hour > 23 || self.minute > 59 || self.second > 59 {
            return Err(BextSpecError::InvalidTime {
                raw: self.format_hms(),
            });
        }
        Ok(())
    }

    pub fn format_hms(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    pub fn parse_hms(raw: &str) -> Result<Self, BextSpecError> {
        let bytes = raw.as_bytes();
        if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(BextSpecError::InvalidTime {
                raw: raw.to_string(),
            });
        }
        let hour = parse_digits(&bytes[0..2]).ok_or_else(|| BextSpecError::InvalidTime {
            raw: raw.to_string(),
        })?;
        let minute = parse_digits(&bytes[3..5]).ok_or_else(|| BextSpecError::InvalidTime {
            raw: raw.to_string(),
        })?;
        let second = parse_digits(&bytes[6..8]).ok_or_else(|| BextSpecError::InvalidTime {
            raw: raw.to_string(),
        })?;
        let time = Self {
            hour: hour as u8,
            minute: minute as u8,
            second: second as u8,
        };
        time.validate()?;
        Ok(time)
    }
}

fn parse_digits(bytes: &[u8]) -> Option<u32> {
    let mut acc = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(acc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRate {
    pub numerator: u32,
    pub denominator: u32,
    pub drop_frame: bool,
}

impl FrameRate {
    pub fn validate(self) -> Result<(), BextSpecError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(BextSpecError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.drop_frame && !self.is_drop_frame_capable() {
            return Err(BextSpecError::InvalidDropFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn is_drop_frame_capable(self) -> bool {
        (self.numerator == 30000 && self.denominator == 1001)
            || (self.numerator == 60000 && self.denominator == 1001)
    }

    fn nominal_fps(self) -> u32 {
        (self.numerator + self.denominator / 2) / self.denominator
    }

    fn drop_count(self) -> u64 {
        if !self.drop_frame {
            0
        } else if self.numerator == 60000 {
            4
        } else {
            2
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn validate(self, frame_rate: FrameRate) -> Result<(), BextSpecError> {
        frame_rate.validate()?;
        let nominal = frame_rate.nominal_fps();
        if self.minutes >= 60 || self.seconds >= 60 || self.frames >= nominal {
            return Err(BextSpecError::TimecodeOutOfRange {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        if self.drop_frame != frame_rate.drop_frame {
            return Err(BextSpecError::InvalidDropFrameRate {
                numerator: frame_rate.numerator,
                denominator: frame_rate.denominator,
            });
        }
        if self.drop_frame
            && !self.minutes.is_multiple_of(10)
            && self.seconds == 0
            && u64::from(self.frames) < frame_rate.drop_count()
        {
            return Err(BextSpecError::TimecodeOutOfRange {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn format_tc(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BwfTimeReference(pub u64);

impl BwfTimeReference {
    pub fn from_parts(low: u32, high: u32) -> Self {
        Self(u64::from(low) | (u64::from(high) << 32))
    }

    pub fn split_parts(self) -> (u32, u32) {
        ((self.0 & 0xFFFF_FFFF) as u32, (self.0 >> 32) as u32)
    }

    pub fn to_seconds(self, sample_rate_hz: u32) -> Result<f64, BextSpecError> {
        if sample_rate_hz == 0 {
            return Err(BextSpecError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(self.0 as f64 / f64::from(sample_rate_hz))
    }

    pub fn from_seconds(seconds: f64, sample_rate_hz: u32) -> Result<Self, BextSpecError> {
        if sample_rate_hz == 0 {
            return Err(BextSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(BextSpecError::NonFiniteSeconds);
        }
        let samples = (seconds * f64::from(sample_rate_hz)).round();
        if !samples.is_finite() || samples < 0.0 || samples > u64::MAX as f64 {
            return Err(BextSpecError::TimeReferenceOverflow);
        }
        Ok(Self(samples as u64))
    }

    pub fn to_smpte(
        self,
        sample_rate_hz: u32,
        frame_rate: FrameRate,
    ) -> Result<SmpteTimecode, BextSpecError> {
        if sample_rate_hz == 0 {
            return Err(BextSpecError::InvalidSampleRate { sample_rate_hz });
        }
        frame_rate.validate()?;
        let num = u128::from(self.0) * u128::from(frame_rate.numerator);
        let den = u128::from(sample_rate_hz) * u128::from(frame_rate.denominator);
        let total_frames = ((num + den / 2) / den) as u64;
        let nominal = u64::from(frame_rate.nominal_fps());
        if frame_rate.drop_frame {
            let drop = frame_rate.drop_count();
            let frames_per_hour = nominal * 3600 - drop * 54;
            let frames_per_10min = nominal * 600 - drop * 9;
            let frames_per_min = nominal * 60 - drop;
            let hours = total_frames / frames_per_hour;
            let rem_hour = total_frames % frames_per_hour;
            let d = rem_hour / frames_per_10min;
            let m = rem_hour % frames_per_10min;
            let adjusted = if m < drop {
                rem_hour + drop * 9 * d
            } else {
                rem_hour + drop * 9 * d + drop * ((m - drop) / frames_per_min)
            };
            let minutes = (adjusted / (nominal * 60)) as u8;
            let seconds = ((adjusted / nominal) % 60) as u8;
            let frames = (adjusted % nominal) as u32;
            Ok(SmpteTimecode {
                hours: hours as u32,
                minutes,
                seconds,
                frames,
                drop_frame: true,
            })
        } else {
            let frames = (total_frames % nominal) as u32;
            let total_seconds = total_frames / nominal;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = (total_minutes / 60) as u32;
            Ok(SmpteTimecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame: false,
            })
        }
    }

    pub fn from_smpte(
        tc: SmpteTimecode,
        sample_rate_hz: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, BextSpecError> {
        if sample_rate_hz == 0 {
            return Err(BextSpecError::InvalidSampleRate { sample_rate_hz });
        }
        tc.validate(frame_rate)?;
        let nominal = u64::from(frame_rate.nominal_fps());
        let total_minutes = u64::from(tc.hours)
            .checked_mul(60)
            .and_then(|v| v.checked_add(u64::from(tc.minutes)))
            .ok_or(BextSpecError::TimeReferenceOverflow)?;
        let base_frames = total_minutes
            .checked_mul(60)
            .and_then(|v| v.checked_add(u64::from(tc.seconds)))
            .and_then(|v| v.checked_mul(nominal))
            .and_then(|v| v.checked_add(u64::from(tc.frames)))
            .ok_or(BextSpecError::TimeReferenceOverflow)?;
        let total_frames = if frame_rate.drop_frame {
            let drop = frame_rate.drop_count();
            let dropped = drop * (total_minutes - total_minutes / 10);
            base_frames - dropped
        } else {
            base_frames
        };
        let num = u128::from(total_frames)
            * u128::from(sample_rate_hz)
            * u128::from(frame_rate.denominator);
        let den = u128::from(frame_rate.numerator);
        let samples = (num + den / 2) / den;
        if samples > u128::from(u64::MAX) {
            return Err(BextSpecError::TimeReferenceOverflow);
        }
        Ok(Self(samples as u64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextLoudness {
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
}

impl Default for BextLoudness {
    fn default() -> Self {
        Self::undefined()
    }
}

impl BextLoudness {
    pub fn undefined() -> Self {
        Self {
            loudness_value: LOUDNESS_UNDEFINED,
            loudness_range: LOUDNESS_UNDEFINED,
            max_true_peak_level: LOUDNESS_UNDEFINED,
            max_momentary_loudness: LOUDNESS_UNDEFINED,
            max_short_term_loudness: LOUDNESS_UNDEFINED,
        }
    }

    pub fn is_all_undefined(self) -> bool {
        self.loudness_value == LOUDNESS_UNDEFINED
            && self.loudness_range == LOUDNESS_UNDEFINED
            && self.max_true_peak_level == LOUDNESS_UNDEFINED
            && self.max_momentary_loudness == LOUDNESS_UNDEFINED
            && self.max_short_term_loudness == LOUDNESS_UNDEFINED
    }

    pub fn validate(self, version: u16) -> Result<(), BextSpecError> {
        if version < 2 {
            if !self.is_all_undefined() {
                return Err(BextSpecError::LoudnessNotAllowedInVersion { version });
            }
            return Ok(());
        }
        check_loudness_bound(
            "LoudnessValue",
            self.loudness_value,
            LOUDNESS_VALUE_MIN,
            LOUDNESS_VALUE_MAX,
        )?;
        check_loudness_bound(
            "LoudnessRange",
            self.loudness_range,
            LOUDNESS_RANGE_MIN,
            LOUDNESS_RANGE_MAX,
        )?;
        check_loudness_bound(
            "MaxTruePeakLevel",
            self.max_true_peak_level,
            TRUE_PEAK_MIN,
            TRUE_PEAK_MAX,
        )?;
        check_loudness_bound(
            "MaxMomentaryLoudness",
            self.max_momentary_loudness,
            LOUDNESS_VALUE_MIN,
            LOUDNESS_VALUE_MAX,
        )?;
        check_loudness_bound(
            "MaxShortTermLoudness",
            self.max_short_term_loudness,
            LOUDNESS_VALUE_MIN,
            LOUDNESS_VALUE_MAX,
        )?;
        Ok(())
    }

    pub fn encode_bytes(self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[0..2].copy_from_slice(&self.loudness_value.to_le_bytes());
        out[2..4].copy_from_slice(&self.loudness_range.to_le_bytes());
        out[4..6].copy_from_slice(&self.max_true_peak_level.to_le_bytes());
        out[6..8].copy_from_slice(&self.max_momentary_loudness.to_le_bytes());
        out[8..10].copy_from_slice(&self.max_short_term_loudness.to_le_bytes());
        out
    }

    pub fn decode_bytes(raw: &[u8]) -> Result<Self, BextSpecError> {
        if raw.len() < 10 {
            return Err(BextSpecError::BufferTooShort {
                actual: raw.len(),
                required: 10,
            });
        }
        Ok(Self {
            loudness_value: i16::from_le_bytes([raw[0], raw[1]]),
            loudness_range: i16::from_le_bytes([raw[2], raw[3]]),
            max_true_peak_level: i16::from_le_bytes([raw[4], raw[5]]),
            max_momentary_loudness: i16::from_le_bytes([raw[6], raw[7]]),
            max_short_term_loudness: i16::from_le_bytes([raw[8], raw[9]]),
        })
    }
}

fn check_loudness_bound(
    field: &'static str,
    value: i16,
    min: i16,
    max: i16,
) -> Result<(), BextSpecError> {
    if value == LOUDNESS_UNDEFINED {
        return Ok(());
    }
    if value < min || value > max {
        return Err(BextSpecError::LoudnessOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: BextDate,
    pub origination_time: BextTime,
    pub time_reference: BwfTimeReference,
    pub version: u16,
    pub umid: [u8; 64],
    pub loudness: BextLoudness,
    pub coding_history: String,
}

impl BextChunk {
    pub fn validate(&self) -> Result<(), BextSpecError> {
        if self.version > 2 {
            return Err(BextSpecError::InvalidVersion {
                version: self.version,
            });
        }
        if self.description.len() > 256 {
            return Err(BextSpecError::FieldTooLong {
                field: "Description",
                max_bytes: 256,
                actual_bytes: self.description.len(),
            });
        }
        if self.originator.len() > 32 {
            return Err(BextSpecError::FieldTooLong {
                field: "Originator",
                max_bytes: 32,
                actual_bytes: self.originator.len(),
            });
        }
        if self.originator_reference.len() > 32 {
            return Err(BextSpecError::FieldTooLong {
                field: "OriginatorReference",
                max_bytes: 32,
                actual_bytes: self.originator_reference.len(),
            });
        }
        validate_ascii_text("OriginatorReference", self.originator_reference.as_bytes())?;
        self.origination_date.validate()?;
        self.origination_time.validate()?;
        if self.version == 0 && self.umid.iter().any(|&b| b != 0) {
            return Err(BextSpecError::UmidNotAllowedInVersionZero);
        }
        self.loudness.validate(self.version)?;
        for (index, &byte) in self.coding_history.as_bytes().iter().enumerate() {
            if byte == 0 || byte > 0x7F {
                return Err(BextSpecError::InvalidCodingHistoryByte { index, byte });
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, BextSpecError> {
        self.validate()?;
        let total = BEXT_FIXED_SIZE + self.coding_history.len();
        let mut out = vec![0u8; total];
        out[DESC_START..DESC_START + self.description.len()]
            .copy_from_slice(self.description.as_bytes());
        out[ORIG_START..ORIG_START + self.originator.len()]
            .copy_from_slice(self.originator.as_bytes());
        out[ORIG_REF_START..ORIG_REF_START + self.originator_reference.len()]
            .copy_from_slice(self.originator_reference.as_bytes());
        let date_str = self.origination_date.format_iso();
        out[DATE_START..DATE_END].copy_from_slice(date_str.as_bytes());
        let time_str = self.origination_time.format_hms();
        out[TIME_START..TIME_END].copy_from_slice(time_str.as_bytes());
        let (low, high) = self.time_reference.split_parts();
        out[TIME_REF_LOW_START..TIME_REF_LOW_START + 4].copy_from_slice(&low.to_le_bytes());
        out[TIME_REF_HIGH_START..TIME_REF_HIGH_START + 4].copy_from_slice(&high.to_le_bytes());
        out[VERSION_START..VERSION_START + 2].copy_from_slice(&self.version.to_le_bytes());
        out[UMID_START..UMID_END].copy_from_slice(&self.umid);
        out[LOUDNESS_START..LOUDNESS_END].copy_from_slice(&self.loudness.encode_bytes());
        if !self.coding_history.is_empty() {
            out[BEXT_FIXED_SIZE..].copy_from_slice(self.coding_history.as_bytes());
        }
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, BextSpecError> {
        if payload.len() < BEXT_FIXED_SIZE {
            return Err(BextSpecError::BufferTooShort {
                actual: payload.len(),
                required: BEXT_FIXED_SIZE,
            });
        }
        let version = u16::from_le_bytes([payload[VERSION_START], payload[VERSION_START + 1]]);
        if version > 2 {
            return Err(BextSpecError::InvalidVersion { version });
        }
        for (idx, &byte) in payload[RESERVED_START..RESERVED_END].iter().enumerate() {
            if byte != 0 {
                return Err(BextSpecError::ReservedNotZeroed {
                    offset: RESERVED_START + idx,
                    byte,
                });
            }
        }
        let description = decode_fixed_utf8_field("Description", &payload[DESC_START..DESC_END])?;
        let originator = decode_fixed_utf8_field("Originator", &payload[ORIG_START..ORIG_END])?;
        let originator_reference = decode_fixed_ascii_field(
            "OriginatorReference",
            &payload[ORIG_REF_START..ORIG_REF_END],
        )?;
        let date_raw = decode_fixed_ascii_field("OriginationDate", &payload[DATE_START..DATE_END])?;
        let origination_date = BextDate::parse_iso(&date_raw)?;
        let time_raw = decode_fixed_ascii_field("OriginationTime", &payload[TIME_START..TIME_END])?;
        let origination_time = BextTime::parse_hms(&time_raw)?;
        let low = u32::from_le_bytes([
            payload[TIME_REF_LOW_START],
            payload[TIME_REF_LOW_START + 1],
            payload[TIME_REF_LOW_START + 2],
            payload[TIME_REF_LOW_START + 3],
        ]);
        let high = u32::from_le_bytes([
            payload[TIME_REF_HIGH_START],
            payload[TIME_REF_HIGH_START + 1],
            payload[TIME_REF_HIGH_START + 2],
            payload[TIME_REF_HIGH_START + 3],
        ]);
        let time_reference = BwfTimeReference::from_parts(low, high);
        let mut umid = [0u8; 64];
        umid.copy_from_slice(&payload[UMID_START..UMID_END]);
        if version == 0 && umid.iter().any(|&b| b != 0) {
            return Err(BextSpecError::UmidNotAllowedInVersionZero);
        }
        let loudness = BextLoudness::decode_bytes(&payload[LOUDNESS_START..LOUDNESS_END])?;
        loudness.validate(version)?;
        let history_slice = &payload[BEXT_FIXED_SIZE..];
        let history_end = history_slice
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(history_slice.len());
        let coding_history = if history_end == 0 {
            String::new()
        } else {
            for (index, &byte) in history_slice[..history_end].iter().enumerate() {
                if byte > 0x7F {
                    return Err(BextSpecError::InvalidCodingHistoryByte { index, byte });
                }
            }
            std::str::from_utf8(&history_slice[..history_end])
                .map_err(|_| BextSpecError::InvalidUtf8Field {
                    field: "CodingHistory",
                })?
                .to_string()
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

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BextSpecError> {
        let payload = self.encode_payload()?;
        let pad = payload.len() % 2;
        let mut out = Vec::with_capacity(8 + payload.len() + pad);
        out.extend_from_slice(&BEXT_CHUNK_ID);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&payload);
        if pad == 1 {
            out.push(0);
        }
        Ok(out)
    }

    pub fn decode_riff_chunk(chunk: &[u8]) -> Result<Self, BextSpecError> {
        if chunk.len() < 8 {
            return Err(BextSpecError::BufferTooShort {
                actual: chunk.len(),
                required: 8,
            });
        }
        let id = [chunk[0], chunk[1], chunk[2], chunk[3]];
        if id != BEXT_CHUNK_ID {
            return Err(BextSpecError::InvalidChunkId { actual: id });
        }
        let declared = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as usize;
        let available = chunk.len() - 8;
        let expected_padded = declared + (declared % 2);
        if available != declared && available != expected_padded {
            return Err(BextSpecError::ChunkSizeMismatch {
                declared,
                actual: available,
            });
        }
        Self::decode_payload(&chunk[8..8 + declared])
    }
}
