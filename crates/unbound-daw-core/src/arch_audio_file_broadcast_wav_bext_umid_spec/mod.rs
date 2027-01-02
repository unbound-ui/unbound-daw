use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BEXT_CHUNK_ID: [u8; 4] = *b"bext";
const RIFF_CHUNK_ID: [u8; 4] = *b"RIFF";
const WAVE_FORMAT_ID: [u8; 4] = *b"WAVE";
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_LEN: usize = 32;
const ORIGINATION_DATE_LEN: usize = 10;
const ORIGINATION_TIME_LEN: usize = 8;
const UMID_LEN: usize = 64;
const BASIC_UMID_LEN: usize = 32;
const RESERVED_LEN: usize = 180;
const FIXED_PAYLOAD_LEN: usize = 602;
const LOUDNESS_UNDEFINED: i16 = i16::MAX;
const SMPTE_UL_PREFIX: [u8; 4] = [0x06, 0x0A, 0x2B, 0x34];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextError {
    ChunkTooShort {
        expected: usize,
        actual: usize,
    },
    InvalidChunkId([u8; 4]),
    InvalidRiffHeader(String),
    ChunkSizeMismatch {
        declared: usize,
        available: usize,
    },
    FieldTooLong {
        field: String,
        max_len: usize,
        actual_len: usize,
    },
    NonAsciiField {
        field: String,
        byte: u8,
        offset: usize,
    },
    InvalidDateFormat(String),
    InvalidDateValue {
        year: u16,
        month: u8,
        day: u8,
    },
    InvalidTimeFormat(String),
    InvalidTimeValue {
        hour: u8,
        minute: u8,
        second: u8,
    },
    InvalidSampleRate(u32),
    InvalidFrameRate {
        num: u32,
        den: u32,
    },
    InvalidUmidHex(String),
    InvalidUmidLength(usize),
    InvalidLoudnessRange(i16),
    InvalidCodingHistory(String),
    ArithmeticOverflow(String),
    ReservedNotZero(usize),
    VersionUnsupported(u16),
}

impl fmt::Display for BextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort { expected, actual } => {
                write!(
                    f,
                    "bext 块长度不足：至少需要 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidChunkId(id) => {
                write!(f, "无效的块标识：期望 bext，实际 {:?}", id)
            }
            Self::InvalidRiffHeader(msg) => {
                write!(f, "无效的 RIFF/WAVE 头：{msg}")
            }
            Self::ChunkSizeMismatch {
                declared,
                available,
            } => {
                write!(
                    f,
                    "bext 块声明长度 {declared} 字节超出可用数据 {available} 字节"
                )
            }
            Self::FieldTooLong {
                field,
                max_len,
                actual_len,
            } => {
                write!(
                    f,
                    "字段 {field} 超长：最多 {max_len} 字节，实际 {actual_len} 字节"
                )
            }
            Self::NonAsciiField {
                field,
                byte,
                offset,
            } => {
                write!(
                    f,
                    "字段 {field} 在偏移 {offset} 处包含非 ASCII 或非法控制字节 0x{byte:02X}"
                )
            }
            Self::InvalidDateFormat(s) => {
                write!(f, "无效的日期格式：{s}，应为 YYYY-MM-DD")
            }
            Self::InvalidDateValue { year, month, day } => {
                write!(f, "无效的日历日期：{year:04}-{month:02}-{day:02}")
            }
            Self::InvalidTimeFormat(s) => {
                write!(f, "无效的时间格式：{s}，应为 HH:MM:SS")
            }
            Self::InvalidTimeValue {
                hour,
                minute,
                second,
            } => {
                write!(f, "无效的时钟时间：{hour:02}:{minute:02}:{second:02}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效的采样率：{rate} Hz，必须大于 0")
            }
            Self::InvalidFrameRate { num, den } => {
                write!(f, "无效的帧率：{num}/{den}，分子和分母必须大于 0")
            }
            Self::InvalidUmidHex(s) => {
                write!(f, "无效的 UMID 十六进制字符串：{s}")
            }
            Self::InvalidUmidLength(len) => {
                write!(f, "无效的 UMID 字节长度：{len}，仅支持 0、32 或 64 字节")
            }
            Self::InvalidLoudnessRange(val) => {
                write!(f, "无效的响度范围值：{val}（单位 0.01 LU），必须为非负数")
            }
            Self::InvalidCodingHistory(msg) => {
                write!(f, "无效的编码历史记录：{msg}")
            }
            Self::ArithmeticOverflow(msg) => {
                write!(f, "时间参考计算溢出：{msg}")
            }
            Self::ReservedNotZero(offset) => {
                write!(f, "保留区域在相对偏移 {offset} 处包含非零字节")
            }
            Self::VersionUnsupported(v) => {
                write!(f, "不支持的 BWF bext 版本号：{v}")
            }
        }
    }
}

impl Error for BextError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BwfVersion {
    V0,
    V1,
    V2,
    Unknown(u16),
}

impl BwfVersion {
    pub fn from_u16(value: u16) -> Self {
        match value {
            0 => Self::V0,
            1 => Self::V1,
            2 => Self::V2,
            other => Self::Unknown(other),
        }
    }

    pub fn to_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
            Self::Unknown(v) => v,
        }
    }

    pub fn supports_umid(self) -> bool {
        matches!(self, Self::V1 | Self::V2)
    }

    pub fn supports_loudness(self) -> bool {
        matches!(self, Self::V2)
    }

    pub fn is_known(self) -> bool {
        !matches!(self, Self::Unknown(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OriginationDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl OriginationDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BextError> {
        let max_day = days_in_month(year, month);
        if year > 9999 || max_day == 0 || day == 0 || day > max_day {
            return Err(BextError::InvalidDateValue { year, month, day });
        }
        Ok(Self { year, month, day })
    }

    pub fn is_leap_year(year: u16) -> bool {
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
    }

    pub fn from_ascii_bytes(raw: &[u8]) -> Result<Option<Self>, BextError> {
        let trimmed = trim_ascii_tail(raw);
        if trimmed.is_empty() {
            return Ok(None);
        }
        let text = std::str::from_utf8(trimmed)
            .map_err(|_| BextError::InvalidDateFormat(String::from("包含非 UTF-8 字节")))?;
        Self::parse(text).map(Some)
    }

    pub fn parse(text: &str) -> Result<Self, BextError> {
        let bytes = text.as_bytes();
        if bytes.len() != ORIGINATION_DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BextError::InvalidDateFormat(text.to_string()));
        }
        let year = parse_digits_u16(&bytes[0..4])
            .ok_or_else(|| BextError::InvalidDateFormat(text.to_string()))?;
        let month = parse_digits_u8(&bytes[5..7])
            .ok_or_else(|| BextError::InvalidDateFormat(text.to_string()))?;
        let day = parse_digits_u8(&bytes[8..10])
            .ok_or_else(|| BextError::InvalidDateFormat(text.to_string()))?;
        Self::new(year, month, day)
    }

    pub fn to_fixed_bytes(self) -> [u8; ORIGINATION_DATE_LEN] {
        let formatted = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let mut out = [0u8; ORIGINATION_DATE_LEN];
        let src = formatted.as_bytes();
        let copy_len = src.len().min(ORIGINATION_DATE_LEN);
        out[..copy_len].copy_from_slice(&src[..copy_len]);
        out
    }
}

impl fmt::Display for OriginationDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OriginationTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl OriginationTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, BextError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BextError::InvalidTimeValue {
                hour,
                minute,
                second,
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn from_ascii_bytes(raw: &[u8]) -> Result<Option<Self>, BextError> {
        let trimmed = trim_ascii_tail(raw);
        if trimmed.is_empty() {
            return Ok(None);
        }
        let text = std::str::from_utf8(trimmed)
            .map_err(|_| BextError::InvalidTimeFormat(String::from("包含非 UTF-8 字节")))?;
        Self::parse(text).map(Some)
    }

    pub fn parse(text: &str) -> Result<Self, BextError> {
        let bytes = text.as_bytes();
        if bytes.len() != ORIGINATION_TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
            return Err(BextError::InvalidTimeFormat(text.to_string()));
        }
        let hour = parse_digits_u8(&bytes[0..2])
            .ok_or_else(|| BextError::InvalidTimeFormat(text.to_string()))?;
        let minute = parse_digits_u8(&bytes[3..5])
            .ok_or_else(|| BextError::InvalidTimeFormat(text.to_string()))?;
        let second = parse_digits_u8(&bytes[6..8])
            .ok_or_else(|| BextError::InvalidTimeFormat(text.to_string()))?;
        Self::new(hour, minute, second)
    }

    pub fn to_fixed_bytes(self) -> [u8; ORIGINATION_TIME_LEN] {
        let formatted = format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second);
        let mut out = [0u8; ORIGINATION_TIME_LEN];
        let src = formatted.as_bytes();
        let copy_len = src.len().min(ORIGINATION_TIME_LEN);
        out[..copy_len].copy_from_slice(&src[..copy_len]);
        out
    }

    pub fn seconds_since_midnight(self) -> u32 {
        (self.hour as u32) * 3600 + (self.minute as u32) * 60 + (self.second as u32)
    }
}

impl fmt::Display for OriginationTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TimeReference {
    pub samples_since_midnight: u64,
}

impl TimeReference {
    pub fn from_parts(low: u32, high: u32) -> Self {
        Self {
            samples_since_midnight: ((high as u64) << 32) | (low as u64),
        }
    }

    pub fn low(self) -> u32 {
        (self.samples_since_midnight & 0xFFFF_FFFF) as u32
    }

    pub fn high(self) -> u32 {
        (self.samples_since_midnight >> 32) as u32
    }

    pub fn from_hms_ms(
        hours: u64,
        minutes: u8,
        seconds: u8,
        millis: u16,
        sample_rate: u32,
    ) -> Result<Self, BextError> {
        if sample_rate == 0 {
            return Err(BextError::InvalidSampleRate(sample_rate));
        }
        if minutes > 59 || seconds > 59 || millis > 999 {
            return Err(BextError::ArithmeticOverflow(String::from(
                "时分秒或毫秒分量超出范围",
            )));
        }
        let total_ms = hours
            .checked_mul(3_600_000)
            .and_then(|v| v.checked_add((minutes as u64) * 60_000))
            .and_then(|v| v.checked_add((seconds as u64) * 1_000))
            .and_then(|v| v.checked_add(millis as u64))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("总毫秒数溢出")))?;
        let numerator = (total_ms as u128)
            .checked_mul(sample_rate as u128)
            .and_then(|v| v.checked_add(500))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("采样位置计算溢出")))?;
        let samples = u64::try_from(numerator / 1_000)
            .map_err(|_| BextError::ArithmeticOverflow(String::from("采样位置超出 u64 上限")))?;
        Ok(Self {
            samples_since_midnight: samples,
        })
    }

    pub fn from_timecode(
        hours: u64,
        minutes: u8,
        seconds: u8,
        frames: u32,
        frame_rate_num: u32,
        frame_rate_den: u32,
        sample_rate: u32,
    ) -> Result<Self, BextError> {
        if sample_rate == 0 {
            return Err(BextError::InvalidSampleRate(sample_rate));
        }
        if frame_rate_num == 0 || frame_rate_den == 0 {
            return Err(BextError::InvalidFrameRate {
                num: frame_rate_num,
                den: frame_rate_den,
            });
        }
        if minutes > 59 || seconds > 59 {
            return Err(BextError::InvalidTimeValue {
                hour: (hours % 24) as u8,
                minute: minutes,
                second: seconds,
            });
        }
        let whole_seconds = hours
            .checked_mul(3600)
            .and_then(|v| v.checked_add((minutes as u64) * 60))
            .and_then(|v| v.checked_add(seconds as u64))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("整秒数溢出")))?;
        let base_samples = (whole_seconds as u128)
            .checked_mul(sample_rate as u128)
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("基础采样数溢出")))?;
        let frame_num = (frames as u128)
            .checked_mul(frame_rate_den as u128)
            .and_then(|v| v.checked_mul(sample_rate as u128))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("帧偏移采样数溢出")))?;
        let frame_den = frame_rate_num as u128;
        let frame_samples = frame_num
            .checked_add(frame_den / 2)
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("帧四舍五入溢出")))?
            / frame_den;
        let total = base_samples
            .checked_add(frame_samples)
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("总采样数溢出")))?;
        let samples = u64::try_from(total)
            .map_err(|_| BextError::ArithmeticOverflow(String::from("采样位置超出 u64 上限")))?;
        Ok(Self {
            samples_since_midnight: samples,
        })
    }

    pub fn to_seconds_f64(self, sample_rate: u32) -> Result<f64, BextError> {
        if sample_rate == 0 {
            return Err(BextError::InvalidSampleRate(sample_rate));
        }
        Ok((self.samples_since_midnight as f64) / (sample_rate as f64))
    }

    pub fn to_hms_ms(self, sample_rate: u32) -> Result<(u64, u8, u8, u16), BextError> {
        if sample_rate == 0 {
            return Err(BextError::InvalidSampleRate(sample_rate));
        }
        let numerator = (self.samples_since_midnight as u128)
            .checked_mul(1_000)
            .and_then(|v| v.checked_add((sample_rate as u128) / 2))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("毫秒换算溢出")))?;
        let total_ms = u64::try_from(numerator / (sample_rate as u128))
            .map_err(|_| BextError::ArithmeticOverflow(String::from("总毫秒数超出 u64 上限")))?;
        let millis = (total_ms % 1_000) as u16;
        let total_seconds = total_ms / 1_000;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = total_minutes / 60;
        Ok((hours, minutes, seconds, millis))
    }

    pub fn convert_sample_rate(self, from_rate: u32, to_rate: u32) -> Result<Self, BextError> {
        if from_rate == 0 {
            return Err(BextError::InvalidSampleRate(from_rate));
        }
        if to_rate == 0 {
            return Err(BextError::InvalidSampleRate(to_rate));
        }
        let numerator = (self.samples_since_midnight as u128)
            .checked_mul(to_rate as u128)
            .and_then(|v| v.checked_add((from_rate as u128) / 2))
            .ok_or_else(|| BextError::ArithmeticOverflow(String::from("重采样时间参考溢出")))?;
        let converted = u64::try_from(numerator / (from_rate as u128))
            .map_err(|_| BextError::ArithmeticOverflow(String::from("换算结果超出 u64 上限")))?;
        Ok(Self {
            samples_since_midnight: converted,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Umid {
    #[default]
    Empty,
    Basic([u8; BASIC_UMID_LEN]),
    Extended([u8; UMID_LEN]),
}

impl Umid {
    pub fn from_fixed_bytes(raw: &[u8; UMID_LEN]) -> Self {
        if raw.iter().all(|&b| b == 0) {
            return Self::Empty;
        }
        if raw[BASIC_UMID_LEN..].iter().all(|&b| b == 0) {
            let mut basic = [0u8; BASIC_UMID_LEN];
            basic.copy_from_slice(&raw[..BASIC_UMID_LEN]);
            return Self::Basic(basic);
        }
        Self::Extended(*raw)
    }

    pub fn from_slice(raw: &[u8]) -> Result<Self, BextError> {
        match raw.len() {
            0 => Ok(Self::Empty),
            BASIC_UMID_LEN => {
                if raw.iter().all(|&b| b == 0) {
                    Ok(Self::Empty)
                } else {
                    let mut basic = [0u8; BASIC_UMID_LEN];
                    basic.copy_from_slice(raw);
                    Ok(Self::Basic(basic))
                }
            }
            UMID_LEN => {
                let mut full = [0u8; UMID_LEN];
                full.copy_from_slice(raw);
                Ok(Self::from_fixed_bytes(&full))
            }
            other => Err(BextError::InvalidUmidLength(other)),
        }
    }

    pub fn to_fixed_bytes(&self) -> [u8; UMID_LEN] {
        let mut out = [0u8; UMID_LEN];
        match self {
            Self::Empty => {}
            Self::Basic(basic) => {
                out[..BASIC_UMID_LEN].copy_from_slice(basic);
            }
            Self::Extended(full) => {
                out.copy_from_slice(full);
            }
        }
        out
    }

    pub fn parse_hex(text: &str) -> Result<Self, BextError> {
        let cleaned: String = text
            .chars()
            .filter(|c| !c.is_ascii_whitespace() && *c != '-' && *c != ':')
            .collect();
        if cleaned.is_empty() {
            return Ok(Self::Empty);
        }
        if !cleaned.len().is_multiple_of(2) {
            return Err(BextError::InvalidUmidHex(text.to_string()));
        }
        let mut bytes = Vec::with_capacity(cleaned.len() / 2);
        let raw = cleaned.as_bytes();
        let mut idx = 0;
        while idx < raw.len() {
            let hi = decode_hex_nibble(raw[idx])
                .ok_or_else(|| BextError::InvalidUmidHex(text.to_string()))?;
            let lo = decode_hex_nibble(raw[idx + 1])
                .ok_or_else(|| BextError::InvalidUmidHex(text.to_string()))?;
            bytes.push((hi << 4) | lo);
            idx += 2;
        }
        Self::from_slice(&bytes)
    }

    pub fn to_hex_upper(&self) -> String {
        let slice = match self {
            Self::Empty => &[][..],
            Self::Basic(b) => &b[..],
            Self::Extended(e) => &e[..],
        };
        let mut out = String::with_capacity(slice.len() * 2);
        for &byte in slice {
            out.push_str(&format!("{byte:02X}"));
        }
        out
    }

    pub fn has_smpte_universal_label(&self) -> bool {
        match self {
            Self::Empty => false,
            Self::Basic(b) => b[0..4] == SMPTE_UL_PREFIX,
            Self::Extended(e) => e[0..4] == SMPTE_UL_PREFIX,
        }
    }

    pub fn length_indicator(&self) -> Option<u8> {
        match self {
            Self::Empty => None,
            Self::Basic(b) => Some(b[12]),
            Self::Extended(e) => Some(e[12]),
        }
    }

    pub fn instance_number(&self) -> Option<[u8; 3]> {
        let src = match self {
            Self::Empty => return None,
            Self::Basic(b) => &b[13..16],
            Self::Extended(e) => &e[13..16],
        };
        Some([src[0], src[1], src[2]])
    }

    pub fn material_number(&self) -> Option<[u8; 16]> {
        let src = match self {
            Self::Empty => return None,
            Self::Basic(b) => &b[16..32],
            Self::Extended(e) => &e[16..32],
        };
        let mut out = [0u8; 16];
        out.copy_from_slice(src);
        Some(out)
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoudnessMetadata {
    pub loudness_value_c_lufs: Option<i16>,
    pub loudness_range_c_lu: Option<i16>,
    pub max_true_peak_c_dbtp: Option<i16>,
    pub max_momentary_c_lufs: Option<i16>,
    pub max_short_term_c_lufs: Option<i16>,
}

impl LoudnessMetadata {
    pub fn undefined_sentinel() -> i16 {
        LOUDNESS_UNDEFINED
    }

    pub fn from_raw_fields(
        loudness_value: i16,
        loudness_range: i16,
        max_true_peak: i16,
        max_momentary: i16,
        max_short_term: i16,
        version: BwfVersion,
    ) -> Self {
        if !version.supports_loudness()
            && loudness_value == 0
            && loudness_range == 0
            && max_true_peak == 0
            && max_momentary == 0
            && max_short_term == 0
        {
            return Self::default();
        }
        Self {
            loudness_value_c_lufs: decode_loudness_field(loudness_value),
            loudness_range_c_lu: decode_loudness_field(loudness_range),
            max_true_peak_c_dbtp: decode_loudness_field(max_true_peak),
            max_momentary_c_lufs: decode_loudness_field(max_momentary),
            max_short_term_c_lufs: decode_loudness_field(max_short_term),
        }
    }

    pub fn to_raw_fields(self, version: BwfVersion) -> [i16; 5] {
        if !version.supports_loudness() && self.is_empty() {
            return [0; 5];
        }
        [
            encode_loudness_field(self.loudness_value_c_lufs),
            encode_loudness_field(self.loudness_range_c_lu),
            encode_loudness_field(self.max_true_peak_c_dbtp),
            encode_loudness_field(self.max_momentary_c_lufs),
            encode_loudness_field(self.max_short_term_c_lufs),
        ]
    }

    pub fn is_empty(self) -> bool {
        self.loudness_value_c_lufs.is_none()
            && self.loudness_range_c_lu.is_none()
            && self.max_true_peak_c_dbtp.is_none()
            && self.max_momentary_c_lufs.is_none()
            && self.max_short_term_c_lufs.is_none()
    }

    pub fn validate(self) -> Result<(), BextError> {
        if let Some(lra) = self.loudness_range_c_lu
            && lra < 0
        {
            return Err(BextError::InvalidLoudnessRange(lra));
        }
        Ok(())
    }

    pub fn ebu_r128_violations(
        self,
        target_c_lufs: i16,
        tolerance_c_lu: i16,
        ceiling_c_dbtp: i16,
    ) -> Result<BTreeSet<String>, BextError> {
        self.validate()?;
        let mut issues = BTreeSet::new();
        match self.loudness_value_c_lufs {
            None => {
                issues.insert(String::from("缺少综合响度（LoudnessValue）"));
            }
            Some(val) => {
                let diff = (val as i32 - target_c_lufs as i32).abs();
                if diff > tolerance_c_lu.max(0) as i32 {
                    issues.insert(format!(
                        "综合响度 {:.2} LUFS 超出目标 {:.2} ± {:.2} LU 容差",
                        (val as f64) / 100.0,
                        (target_c_lufs as f64) / 100.0,
                        (tolerance_c_lu.max(0) as f64) / 100.0
                    ));
                }
            }
        }
        match self.max_true_peak_c_dbtp {
            None => {
                issues.insert(String::from("缺少最大真峰值（MaxTruePeakLevel）"));
            }
            Some(peak) => {
                if peak > ceiling_c_dbtp {
                    issues.insert(format!(
                        "最大真峰值 {:.2} dBTP 超过上限 {:.2} dBTP",
                        (peak as f64) / 100.0,
                        (ceiling_c_dbtp as f64) / 100.0
                    ));
                }
            }
        }
        Ok(issues)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodingHistory {
    pub records: Vec<BTreeMap<String, String>>,
}

impl CodingHistory {
    pub fn decode_bytes(raw: &[u8]) -> Result<Self, BextError> {
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let slice = &raw[..end];
        if slice.is_empty() {
            return Ok(Self::default());
        }
        let text = std::str::from_utf8(slice)
            .map_err(|_| BextError::InvalidCodingHistory(String::from("包含非法 UTF-8 字节")))?;
        let mut records = Vec::new();
        for line in text.split(['\r', '\n']) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut map = BTreeMap::new();
            for pair in trimmed.split(',') {
                let entry = pair.trim();
                if entry.is_empty() {
                    continue;
                }
                let Some((k, v)) = entry.split_once('=') else {
                    return Err(BextError::InvalidCodingHistory(format!(
                        "缺少键值分隔符 =：{entry}"
                    )));
                };
                let key = k.trim();
                if key.is_empty() || !key.is_ascii() {
                    return Err(BextError::InvalidCodingHistory(format!("非法键名：{key}")));
                }
                map.insert(key.to_string(), v.trim().to_string());
            }
            if !map.is_empty() {
                records.push(map);
            }
        }
        Ok(Self { records })
    }

    pub fn encode_bytes(&self, null_terminate: bool) -> Result<Vec<u8>, BextError> {
        let mut out = Vec::new();
        for record in &self.records {
            if record.is_empty() {
                continue;
            }
            let mut first = true;
            for (k, v) in record {
                if !k.is_ascii() || k.is_empty() || k.contains('=') || k.contains(',') {
                    return Err(BextError::InvalidCodingHistory(format!("非法键名：{k}")));
                }
                if !v.is_ascii() || v.contains('\r') || v.contains('\n') {
                    return Err(BextError::InvalidCodingHistory(format!("非法值：{v}")));
                }
                if !first {
                    out.push(b',');
                }
                first = false;
                out.extend_from_slice(k.as_bytes());
                out.push(b'=');
                out.extend_from_slice(v.as_bytes());
            }
            out.extend_from_slice(b"\r\n");
        }
        if null_terminate && !out.is_empty() {
            out.push(0);
        }
        Ok(out)
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: Option<OriginationDate>,
    pub origination_time: Option<OriginationTime>,
    pub time_reference: TimeReference,
    pub version: BwfVersion,
    pub umid: Umid,
    pub loudness: LoudnessMetadata,
    pub coding_history: CodingHistory,
}

impl Default for BextChunk {
    fn default() -> Self {
        Self {
            description: String::new(),
            originator: String::new(),
            originator_reference: String::new(),
            origination_date: None,
            origination_time: None,
            time_reference: TimeReference::default(),
            version: BwfVersion::V2,
            umid: Umid::Empty,
            loudness: LoudnessMetadata::default(),
            coding_history: CodingHistory::default(),
        }
    }
}

impl BextChunk {
    pub fn fixed_payload_len() -> usize {
        FIXED_PAYLOAD_LEN
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, BextError> {
        self.loudness.validate()?;
        if !self.version.is_known() {
            return Err(BextError::VersionUnsupported(self.version.to_u16()));
        }

        let desc = encode_ascii_fixed::<DESCRIPTION_LEN>("Description", &self.description)?;
        let orig = encode_ascii_fixed::<ORIGINATOR_LEN>("Originator", &self.originator)?;
        let orig_ref = encode_ascii_fixed::<ORIGINATOR_REF_LEN>(
            "OriginatorReference",
            &self.originator_reference,
        )?;
        let date_bytes = match self.origination_date {
            Some(d) => d.to_fixed_bytes(),
            None => [0u8; ORIGINATION_DATE_LEN],
        };
        let time_bytes = match self.origination_time {
            Some(t) => t.to_fixed_bytes(),
            None => [0u8; ORIGINATION_TIME_LEN],
        };
        let history_bytes = self
            .coding_history
            .encode_bytes(!self.coding_history.is_empty())?;

        let mut payload = Vec::with_capacity(FIXED_PAYLOAD_LEN + history_bytes.len());
        payload.extend_from_slice(&desc);
        payload.extend_from_slice(&orig);
        payload.extend_from_slice(&orig_ref);
        payload.extend_from_slice(&date_bytes);
        payload.extend_from_slice(&time_bytes);
        payload.extend_from_slice(&self.time_reference.low().to_le_bytes());
        payload.extend_from_slice(&self.time_reference.high().to_le_bytes());
        payload.extend_from_slice(&self.version.to_u16().to_le_bytes());
        payload.extend_from_slice(&self.umid.to_fixed_bytes());
        for field in self.loudness.to_raw_fields(self.version) {
            payload.extend_from_slice(&field.to_le_bytes());
        }
        payload.extend_from_slice(&[0u8; RESERVED_LEN]);
        payload.extend_from_slice(&history_bytes);
        Ok(payload)
    }

    pub fn decode_payload(payload: &[u8], strict_reserved: bool) -> Result<Self, BextError> {
        if payload.len() < FIXED_PAYLOAD_LEN {
            return Err(BextError::ChunkTooShort {
                expected: FIXED_PAYLOAD_LEN,
                actual: payload.len(),
            });
        }
        let description = decode_ascii_fixed("Description", &payload[0..256])?;
        let originator = decode_ascii_fixed("Originator", &payload[256..288])?;
        let originator_reference = decode_ascii_fixed("OriginatorReference", &payload[288..320])?;
        let origination_date = OriginationDate::from_ascii_bytes(&payload[320..330])?;
        let origination_time = OriginationTime::from_ascii_bytes(&payload[330..338])?;
        let time_low = read_u32_le(payload, 338)?;
        let time_high = read_u32_le(payload, 342)?;
        let time_reference = TimeReference::from_parts(time_low, time_high);
        let version = BwfVersion::from_u16(read_u16_le(payload, 346)?);

        let mut umid_raw = [0u8; UMID_LEN];
        umid_raw.copy_from_slice(&payload[348..412]);
        let umid = Umid::from_fixed_bytes(&umid_raw);

        let loudness = LoudnessMetadata::from_raw_fields(
            read_i16_le(payload, 412)?,
            read_i16_le(payload, 414)?,
            read_i16_le(payload, 416)?,
            read_i16_le(payload, 418)?,
            read_i16_le(payload, 420)?,
            version,
        );
        loudness.validate()?;

        let reserved = &payload[422..602];
        if strict_reserved && let Some(pos) = reserved.iter().position(|&b| b != 0) {
            return Err(BextError::ReservedNotZero(pos));
        }

        let coding_history = CodingHistory::decode_bytes(&payload[602..])?;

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

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BextError> {
        let payload = self.encode_payload()?;
        let size = u32::try_from(payload.len())
            .map_err(|_| BextError::ArithmeticOverflow(String::from("bext 块大小超出 u32 上限")))?;
        let needs_pad = !payload.len().is_multiple_of(2);
        let mut out = Vec::with_capacity(8 + payload.len() + usize::from(needs_pad));
        out.extend_from_slice(&BEXT_CHUNK_ID);
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&payload);
        if needs_pad {
            out.push(0);
        }
        Ok(out)
    }

    pub fn decode_riff_chunk(chunk: &[u8], strict_reserved: bool) -> Result<Self, BextError> {
        if chunk.len() < 8 {
            return Err(BextError::ChunkTooShort {
                expected: 8,
                actual: chunk.len(),
            });
        }
        let mut id = [0u8; 4];
        id.copy_from_slice(&chunk[0..4]);
        if id != BEXT_CHUNK_ID {
            return Err(BextError::InvalidChunkId(id));
        }
        let declared = read_u32_le(chunk, 4)? as usize;
        let available = chunk.len() - 8;
        if declared > available {
            return Err(BextError::ChunkSizeMismatch {
                declared,
                available,
            });
        }
        Self::decode_payload(&chunk[8..8 + declared], strict_reserved)
    }

    pub fn scan_wav_for_bext(
        wav_bytes: &[u8],
        strict_reserved: bool,
    ) -> Result<Option<Self>, BextError> {
        if wav_bytes.len() < 12 {
            return Err(BextError::InvalidRiffHeader(String::from(
                "文件长度不足 12 字节",
            )));
        }
        if wav_bytes[0..4] != RIFF_CHUNK_ID || wav_bytes[8..12] != WAVE_FORMAT_ID {
            return Err(BextError::InvalidRiffHeader(String::from(
                "缺少 RIFF 或 WAVE 魔数",
            )));
        }
        let mut cursor = 12usize;
        while cursor + 8 <= wav_bytes.len() {
            let mut id = [0u8; 4];
            id.copy_from_slice(&wav_bytes[cursor..cursor + 4]);
            let chunk_size = read_u32_le(wav_bytes, cursor + 4)? as usize;
            let data_start = cursor + 8;
            let data_end = data_start
                .checked_add(chunk_size)
                .ok_or_else(|| BextError::ArithmeticOverflow(String::from("RIFF 块偏移溢出")))?;
            if data_end > wav_bytes.len() {
                return Err(BextError::ChunkSizeMismatch {
                    declared: chunk_size,
                    available: wav_bytes.len() - data_start,
                });
            }
            if id == BEXT_CHUNK_ID {
                return Self::decode_payload(&wav_bytes[data_start..data_end], strict_reserved)
                    .map(Some);
            }
            let padded = chunk_size + (chunk_size & 1);
            cursor = data_start
                .checked_add(padded)
                .ok_or_else(|| BextError::ArithmeticOverflow(String::from("RIFF 游标溢出")))?;
        }
        Ok(None)
    }

    pub fn to_summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(String::from("version"), self.version.to_u16().to_string());
        map.insert(String::from("description"), self.description.clone());
        map.insert(String::from("originator"), self.originator.clone());
        map.insert(
            String::from("originator_reference"),
            self.originator_reference.clone(),
        );
        if let Some(d) = self.origination_date {
            map.insert(String::from("origination_date"), d.to_string());
        }
        if let Some(t) = self.origination_time {
            map.insert(String::from("origination_time"), t.to_string());
        }
        map.insert(
            String::from("time_reference"),
            self.time_reference.samples_since_midnight.to_string(),
        );
        if !self.umid.is_empty() {
            map.insert(String::from("umid"), self.umid.to_hex_upper());
        }
        if let Some(v) = self.loudness.loudness_value_c_lufs {
            map.insert(
                String::from("loudness_value_lufs"),
                format!("{:.2}", (v as f64) / 100.0),
            );
        }
        if let Some(v) = self.loudness.max_true_peak_c_dbtp {
            map.insert(
                String::from("max_true_peak_dbtp"),
                format!("{:.2}", (v as f64) / 100.0),
            );
        }
        map
    }
}

fn encode_ascii_fixed<const N: usize>(field: &str, value: &str) -> Result<[u8; N], BextError> {
    let bytes = value.as_bytes();
    if bytes.len() > N {
        return Err(BextError::FieldTooLong {
            field: field.to_string(),
            max_len: N,
            actual_len: bytes.len(),
        });
    }
    for (offset, &byte) in bytes.iter().enumerate() {
        if !(0x20..=0x7E).contains(&byte) {
            return Err(BextError::NonAsciiField {
                field: field.to_string(),
                byte,
                offset,
            });
        }
    }
    let mut out = [0u8; N];
    out[..bytes.len()].copy_from_slice(bytes);
    Ok(out)
}

fn decode_ascii_fixed(field: &str, raw: &[u8]) -> Result<String, BextError> {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let slice = &raw[..end];
    for (offset, &byte) in slice.iter().enumerate() {
        if !(0x20..=0x7E).contains(&byte) {
            return Err(BextError::NonAsciiField {
                field: field.to_string(),
                byte,
                offset,
            });
        }
    }
    std::str::from_utf8(slice)
        .map(str::to_string)
        .map_err(|_| BextError::NonAsciiField {
            field: field.to_string(),
            byte: 0,
            offset: 0,
        })
}

fn trim_ascii_tail(raw: &[u8]) -> &[u8] {
    let nul_pos = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let mut end = nul_pos;
    while end > 0 && raw[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &raw[..end]
}

fn parse_digits_u16(bytes: &[u8]) -> Option<u16> {
    let mut val = 0u16;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add((b - b'0') as u16)?;
    }
    Some(val)
}

fn parse_digits_u8(bytes: &[u8]) -> Option<u8> {
    let mut val = 0u8;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val.checked_mul(10)?.checked_add(b - b'0')?;
    }
    Some(val)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if OriginationDate::is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn decode_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_loudness_field(raw: i16) -> Option<i16> {
    if raw == LOUDNESS_UNDEFINED {
        None
    } else {
        Some(raw)
    }
}

fn encode_loudness_field(val: Option<i16>) -> i16 {
    val.unwrap_or(LOUDNESS_UNDEFINED)
}

fn read_u16_le(data: &[u8], offset: usize) -> Result<u16, BextError> {
    let slice = data
        .get(offset..offset + 2)
        .ok_or(BextError::ChunkTooShort {
            expected: offset + 2,
            actual: data.len(),
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_i16_le(data: &[u8], offset: usize) -> Result<i16, BextError> {
    let slice = data
        .get(offset..offset + 2)
        .ok_or(BextError::ChunkTooShort {
            expected: offset + 2,
            actual: data.len(),
        })?;
    Ok(i16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, BextError> {
    let slice = data
        .get(offset..offset + 4)
        .ok_or(BextError::ChunkTooShort {
            expected: offset + 4,
            actual: data.len(),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests;
