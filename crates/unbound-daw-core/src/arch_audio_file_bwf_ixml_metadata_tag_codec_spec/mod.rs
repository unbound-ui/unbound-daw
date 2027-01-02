use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BEXT_FOURCC: [u8; 4] = *b"bext";
const IXML_FOURCC: [u8; 4] = *b"iXML";
const BEXT_FIXED_HEADER_LEN: usize = 602;
const BEXT_DESC_OFFSET: usize = 0;
const BEXT_DESC_LEN: usize = 256;
const BEXT_ORIGINATOR_OFFSET: usize = 256;
const BEXT_ORIGINATOR_LEN: usize = 32;
const BEXT_ORIGINATOR_REF_OFFSET: usize = 288;
const BEXT_ORIGINATOR_REF_LEN: usize = 32;
const BEXT_DATE_OFFSET: usize = 320;
const BEXT_DATE_LEN: usize = 10;
const BEXT_TIME_OFFSET: usize = 330;
const BEXT_TIME_LEN: usize = 8;
const BEXT_TIME_REF_LOW_OFFSET: usize = 338;
const BEXT_TIME_REF_HIGH_OFFSET: usize = 342;
const BEXT_VERSION_OFFSET: usize = 346;
const BEXT_UMID_OFFSET: usize = 348;
const BEXT_UMID_LEN: usize = 64;
const BEXT_LOUDNESS_VALUE_OFFSET: usize = 412;
const BEXT_LOUDNESS_RANGE_OFFSET: usize = 414;
const BEXT_MAX_TRUE_PEAK_OFFSET: usize = 416;
const BEXT_MAX_MOMENTARY_OFFSET: usize = 418;
const BEXT_MAX_SHORT_TERM_OFFSET: usize = 420;
const BEXT_RESERVED_LEN: usize = 180;
const BEXT_RESERVED_OFFSET: usize = 422;
const LOUDNESS_UNDEFINED_SENTINEL: i16 = 0x7FFF;
const MAX_IXML_BYTES: usize = 1024 * 1024;
const MAX_CODING_HISTORY_BYTES: usize = 64 * 1024;
const MAX_TRACK_COUNT: usize = 512;
const MAX_SAMPLE_RATE_HZ: u32 = 1_536_000;
const MIN_SAMPLE_RATE_HZ: u32 = 1_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfIxmlError {
    BufferTooShort {
        required: usize,
        actual: usize,
    },
    InvalidChunkId {
        required: [u8; 4],
        actual: [u8; 4],
    },
    ChunkSizeMismatch {
        declared: usize,
        available: usize,
    },
    ChunkTooLarge {
        size: usize,
        limit: usize,
    },
    UnsupportedBextVersion {
        version: u16,
    },
    FieldTooLong {
        field: &'static str,
        limit: usize,
        actual: usize,
    },
    InvalidAsciiField {
        field: &'static str,
    },
    InvalidOriginationDate {
        value: String,
    },
    InvalidOriginationTime {
        value: String,
    },
    InvalidUmidHex {
        value: String,
    },
    InvalidUmidLength {
        actual: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    DropFrameNotSupported {
        numerator: u32,
        denominator: u32,
    },
    InvalidTimecodeComponent {
        field: &'static str,
        value: u32,
        max: u32,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    LoudnessOutOfRange {
        field: &'static str,
        raw: i16,
    },
    InvalidXmlEncoding,
    MalformedXml {
        detail: String,
    },
    MissingXmlTag {
        tag: &'static str,
    },
    InvalidXmlBoolean {
        tag: &'static str,
        value: String,
    },
    InvalidXmlInteger {
        tag: &'static str,
        value: String,
    },
    DuplicateTrackChannelIndex {
        channel_index: u32,
    },
    DuplicateTrackInterleaveIndex {
        interleave_index: u32,
    },
    TrackCountMismatch {
        declared: usize,
        actual: usize,
    },
    TrackLimitExceeded {
        actual: usize,
        limit: usize,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidCodingHistoryEntry {
        line: String,
    },
    InvalidPadByte {
        actual: u8,
    },
}

impl fmt::Display for BwfIxmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort { required, actual } => {
                write!(
                    f,
                    "缓冲区长度不足，期望至少 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidChunkId { required, actual } => {
                write!(
                    f,
                    "块标识不匹配，期望 {:02X}{:02X}{:02X}{:02X}，实际 {:02X}{:02X}{:02X}{:02X}",
                    required[0],
                    required[1],
                    required[2],
                    required[3],
                    actual[0],
                    actual[1],
                    actual[2],
                    actual[3]
                )
            }
            Self::ChunkSizeMismatch {
                declared,
                available,
            } => {
                write!(
                    f,
                    "块声明长度越界，声明 {declared} 字节，可用 {available} 字节"
                )
            }
            Self::ChunkTooLarge { size, limit } => {
                write!(
                    f,
                    "数据块超出最大允许上限，实际 {size} 字节，上限 {limit} 字节"
                )
            }
            Self::UnsupportedBextVersion { version } => {
                write!(f, "不支持的 BWF bext 版本号：{version}（仅支持 0、1、2）")
            }
            Self::FieldTooLong {
                field,
                limit,
                actual,
            } => {
                write!(
                    f,
                    "字段 {field} 超出长度限制，上限 {limit} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidAsciiField { field } => {
                write!(f, "字段 {field} 包含非法非 ASCII 控制字符")
            }
            Self::InvalidOriginationDate { value } => {
                write!(
                    f,
                    "创建日期格式无效：{value}（要求 YYYY-MM-DD 合法公历日期）"
                )
            }
            Self::InvalidOriginationTime { value } => {
                write!(f, "创建时间格式无效：{value}（要求 HH:MM:SS 合法时刻）")
            }
            Self::InvalidUmidHex { value } => {
                write!(f, "UMID 十六进制字符串无效：{value}")
            }
            Self::InvalidUmidLength { actual } => {
                write!(f, "UMID 字节长度无效：{actual}（要求 32 或 64 字节）")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率超出合法范围：{sample_rate_hz} Hz")
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => {
                write!(f, "时间码帧率无效：{numerator}/{denominator}")
            }
            Self::DropFrameNotSupported {
                numerator,
                denominator,
            } => {
                write!(f, "帧率 {numerator}/{denominator} 不支持丢帧时间码")
            }
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(f, "时间码分量 {field} 越界：{value}（允许上限 {max}）")
            }
            Self::ArithmeticOverflow { operation } => {
                write!(f, "时间参考换算发生整数溢出：{operation}")
            }
            Self::LoudnessOutOfRange { field, raw } => {
                write!(f, "响度字段 {field} 数值超出合法范围：{raw}")
            }
            Self::InvalidXmlEncoding => write!(f, "iXML 数据不是合法的 UTF-8 编码"),
            Self::MalformedXml { detail } => write!(f, "iXML 语法解析失败：{detail}"),
            Self::MissingXmlTag { tag } => write!(f, "缺少必需的 iXML 标签：{tag}"),
            Self::InvalidXmlBoolean { tag, value } => {
                write!(f, "iXML 标签 {tag} 布尔值无效：{value}")
            }
            Self::InvalidXmlInteger { tag, value } => {
                write!(f, "iXML 标签 {tag} 整数值无效：{value}")
            }
            Self::DuplicateTrackChannelIndex { channel_index } => {
                write!(f, "音轨列表存在重复的通道索引：{channel_index}")
            }
            Self::DuplicateTrackInterleaveIndex { interleave_index } => {
                write!(f, "音轨列表存在重复的交错索引：{interleave_index}")
            }
            Self::TrackCountMismatch { declared, actual } => {
                write!(f, "音轨数量声明不一致，声明 {declared}，实际 {actual}")
            }
            Self::TrackLimitExceeded { actual, limit } => {
                write!(f, "音轨数量超出上限，实际 {actual}，上限 {limit}")
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "音频位深无效：{bit_depth}（要求 8、16、24、32 或 64）")
            }
            Self::InvalidCodingHistoryEntry { line } => {
                write!(f, "编码历史记录语法无效：{line}")
            }
            Self::InvalidPadByte { actual } => {
                write!(
                    f,
                    "RIFF 奇数字节对齐填充字节必须为 0x00，实际 0x{actual:02X}"
                )
            }
        }
    }
}

impl Error for BwfIxmlError {}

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

    pub fn from_u16(value: u16) -> Result<Self, BwfIxmlError> {
        match value {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BwfIxmlError::UnsupportedBextVersion { version: other }),
        }
    }

    pub fn supports_umid(self) -> bool {
        matches!(self, Self::V1 | Self::V2)
    }

    pub fn supports_loudness(self) -> bool {
        matches!(self, Self::V2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Umid {
    bytes: [u8; BEXT_UMID_LEN],
}

impl Umid {
    pub fn zero() -> Self {
        Self {
            bytes: [0u8; BEXT_UMID_LEN],
        }
    }

    pub fn from_bytes(bytes: [u8; BEXT_UMID_LEN]) -> Self {
        Self { bytes }
    }

    pub fn from_slice(slice: &[u8]) -> Result<Self, BwfIxmlError> {
        if slice.len() != 32 && slice.len() != BEXT_UMID_LEN {
            return Err(BwfIxmlError::InvalidUmidLength {
                actual: slice.len(),
            });
        }
        let mut bytes = [0u8; BEXT_UMID_LEN];
        bytes[..slice.len()].copy_from_slice(slice);
        Ok(Self { bytes })
    }

    pub fn from_hex(hex: &str) -> Result<Self, BwfIxmlError> {
        let trimmed = hex.trim();
        if trimmed.len() != 64 && trimmed.len() != 128 {
            return Err(BwfIxmlError::InvalidUmidHex {
                value: trimmed.to_string(),
            });
        }
        let raw = trimmed.as_bytes();
        let mut bytes = [0u8; BEXT_UMID_LEN];
        let pair_count = raw.len() / 2;
        for i in 0..pair_count {
            let hi = decode_hex_nibble(raw[i * 2]).ok_or_else(|| BwfIxmlError::InvalidUmidHex {
                value: trimmed.to_string(),
            })?;
            let lo =
                decode_hex_nibble(raw[i * 2 + 1]).ok_or_else(|| BwfIxmlError::InvalidUmidHex {
                    value: trimmed.to_string(),
                })?;
            bytes[i] = (hi << 4) | lo;
        }
        Ok(Self { bytes })
    }

    pub fn as_bytes(&self) -> &[u8; BEXT_UMID_LEN] {
        &self.bytes
    }

    pub fn is_zero(&self) -> bool {
        self.bytes.iter().all(|b| *b == 0)
    }

    pub fn is_extended(&self) -> bool {
        self.bytes[32..].iter().any(|b| *b != 0)
    }

    pub fn to_hex_upper(&self) -> String {
        let len = if self.is_extended() { 64 } else { 32 };
        let mut out = String::with_capacity(len * 2);
        for b in &self.bytes[..len] {
            let _ = fmt::Write::write_fmt(&mut out, format_args!("{b:02X}"));
        }
        out
    }

    pub fn to_full_hex_upper(&self) -> String {
        let mut out = String::with_capacity(128);
        for b in &self.bytes {
            let _ = fmt::Write::write_fmt(&mut out, format_args!("{b:02X}"));
        }
        out
    }
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BextLoudness {
    pub loudness_value: Option<i16>,
    pub loudness_range: Option<i16>,
    pub max_true_peak_level: Option<i16>,
    pub max_momentary_loudness: Option<i16>,
    pub max_short_term_loudness: Option<i16>,
}

impl BextLoudness {
    pub fn undefined() -> Self {
        Self {
            loudness_value: None,
            loudness_range: None,
            max_true_peak_level: None,
            max_momentary_loudness: None,
            max_short_term_loudness: None,
        }
    }

    pub fn is_all_undefined(&self) -> bool {
        self.loudness_value.is_none()
            && self.loudness_range.is_none()
            && self.max_true_peak_level.is_none()
            && self.max_momentary_loudness.is_none()
            && self.max_short_term_loudness.is_none()
    }

    pub fn validate(&self) -> Result<(), BwfIxmlError> {
        validate_loudness_i16("LoudnessValue", self.loudness_value, -9999, 999)?;
        validate_loudness_i16("LoudnessRange", self.loudness_range, 0, 9999)?;
        validate_loudness_i16("MaxTruePeakLevel", self.max_true_peak_level, -9999, 2400)?;
        validate_loudness_i16(
            "MaxMomentaryLoudness",
            self.max_momentary_loudness,
            -9999,
            999,
        )?;
        validate_loudness_i16(
            "MaxShortTermLoudness",
            self.max_short_term_loudness,
            -9999,
            999,
        )?;
        Ok(())
    }

    pub fn loudness_value_lufs(&self) -> Option<f64> {
        self.loudness_value.map(|v| f64::from(v) / 100.0)
    }

    pub fn loudness_range_lu(&self) -> Option<f64> {
        self.loudness_range.map(|v| f64::from(v) / 100.0)
    }

    pub fn max_true_peak_dbtp(&self) -> Option<f64> {
        self.max_true_peak_level.map(|v| f64::from(v) / 100.0)
    }

    pub fn max_momentary_lufs(&self) -> Option<f64> {
        self.max_momentary_loudness.map(|v| f64::from(v) / 100.0)
    }

    pub fn max_short_term_lufs(&self) -> Option<f64> {
        self.max_short_term_loudness.map(|v| f64::from(v) / 100.0)
    }
}

fn validate_loudness_i16(
    field: &'static str,
    value: Option<i16>,
    min: i16,
    max: i16,
) -> Result<(), BwfIxmlError> {
    if let Some(raw) = value {
        if raw == LOUDNESS_UNDEFINED_SENTINEL || raw < min || raw > max {
            return Err(BwfIxmlError::LoudnessOutOfRange { field, raw });
        }
    }
    Ok(())
}

fn decode_loudness_slot(raw: i16) -> Option<i16> {
    if raw == LOUDNESS_UNDEFINED_SENTINEL {
        None
    } else {
        Some(raw)
    }
}

fn encode_loudness_slot(value: Option<i16>) -> i16 {
    match value {
        Some(v) => v,
        None => LOUDNESS_UNDEFINED_SENTINEL,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeReference {
    pub samples: u64,
}

impl TimeReference {
    pub fn from_parts(low: u32, high: u32) -> Self {
        Self {
            samples: u64::from(low) | (u64::from(high) << 32),
        }
    }

    pub fn from_samples(samples: u64) -> Self {
        Self { samples }
    }

    pub fn low(&self) -> u32 {
        (self.samples & 0xFFFF_FFFF) as u32
    }

    pub fn high(&self) -> u32 {
        (self.samples >> 32) as u32
    }

    pub fn to_milliseconds(&self, sample_rate_hz: u32) -> Result<u64, BwfIxmlError> {
        validate_sample_rate(sample_rate_hz)?;
        let num =
            u128::from(self.samples)
                .checked_mul(1000)
                .ok_or(BwfIxmlError::ArithmeticOverflow {
                    operation: "采样偏移转毫秒",
                })?;
        let ms = num / u128::from(sample_rate_hz);
        u64::try_from(ms).map_err(|_| BwfIxmlError::ArithmeticOverflow {
            operation: "毫秒结果超出 u64",
        })
    }

    pub fn to_timecode(
        &self,
        sample_rate_hz: u32,
        rate: TimecodeRate,
    ) -> Result<Timecode, BwfIxmlError> {
        validate_sample_rate(sample_rate_hz)?;
        rate.validate()?;
        let denom = u128::from(sample_rate_hz)
            .checked_mul(u128::from(rate.denominator))
            .ok_or(BwfIxmlError::ArithmeticOverflow {
                operation: "采样率与帧率分母相乘",
            })?;
        let num = u128::from(self.samples)
            .checked_mul(u128::from(rate.numerator))
            .ok_or(BwfIxmlError::ArithmeticOverflow {
                operation: "采样偏移与帧率分子相乘",
            })?;
        let total_frames_u128 = num / denom;
        let total_frames =
            u64::try_from(total_frames_u128).map_err(|_| BwfIxmlError::ArithmeticOverflow {
                operation: "总帧数超出 u64",
            })?;
        Timecode::from_total_frames(total_frames, rate)
    }

    pub fn from_timecode(tc: Timecode, sample_rate_hz: u32) -> Result<Self, BwfIxmlError> {
        validate_sample_rate(sample_rate_hz)?;
        tc.validate()?;
        let total_frames = tc.to_total_frames()?;
        let num = u128::from(total_frames)
            .checked_mul(u128::from(sample_rate_hz))
            .and_then(|v| v.checked_mul(u128::from(tc.rate.denominator)))
            .ok_or(BwfIxmlError::ArithmeticOverflow {
                operation: "时间码转采样偏移乘法",
            })?;
        let den = u128::from(tc.rate.numerator);
        let rounded = (num + den / 2) / den;
        let samples = u64::try_from(rounded).map_err(|_| BwfIxmlError::ArithmeticOverflow {
            operation: "采样偏移超出 u64",
        })?;
        Ok(Self { samples })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeRate {
    pub numerator: u32,
    pub denominator: u32,
    pub drop_frame: bool,
}

impl TimecodeRate {
    pub fn new(numerator: u32, denominator: u32, drop_frame: bool) -> Result<Self, BwfIxmlError> {
        let rate = Self {
            numerator,
            denominator,
            drop_frame,
        };
        rate.validate()?;
        Ok(rate)
    }

    pub fn nominal_fps(self) -> Result<u32, BwfIxmlError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(BwfIxmlError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let rounded = (u64::from(self.numerator) + u64::from(self.denominator) / 2)
            / u64::from(self.denominator);
        u32::try_from(rounded).map_err(|_| BwfIxmlError::ArithmeticOverflow {
            operation: "标称帧率换算",
        })
    }

    pub fn validate(self) -> Result<(), BwfIxmlError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(BwfIxmlError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let nominal = self.nominal_fps()?;
        if nominal == 0 || nominal > 240 {
            return Err(BwfIxmlError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.drop_frame {
            let is_2997 = self.numerator == 30000 && self.denominator == 1001;
            let is_5994 = self.numerator == 60000 && self.denominator == 1001;
            if !is_2997 && !is_5994 {
                return Err(BwfIxmlError::DropFrameNotSupported {
                    numerator: self.numerator,
                    denominator: self.denominator,
                });
            }
        }
        Ok(())
    }

    pub fn to_ixml_rate_string(self) -> String {
        if self.denominator == 1 {
            format!("{}", self.numerator)
        } else {
            format!("{}/{}", self.numerator, self.denominator)
        }
    }

    pub fn from_ixml_rate_string(raw: &str, drop_frame: bool) -> Result<Self, BwfIxmlError> {
        let trimmed = raw.trim();
        if let Some((num_s, den_s)) = trimmed.split_once('/') {
            let numerator =
                num_s
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| BwfIxmlError::InvalidXmlInteger {
                        tag: "TIMECODE_RATE",
                        value: trimmed.to_string(),
                    })?;
            let denominator =
                den_s
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| BwfIxmlError::InvalidXmlInteger {
                        tag: "TIMECODE_RATE",
                        value: trimmed.to_string(),
                    })?;
            Self::new(numerator, denominator, drop_frame)
        } else if trimmed == "23.976" || trimmed == "23.98" {
            Self::new(24000, 1001, false)
        } else if trimmed == "29.97" {
            Self::new(30000, 1001, drop_frame)
        } else if trimmed == "59.94" {
            Self::new(60000, 1001, drop_frame)
        } else {
            let numerator =
                trimmed
                    .parse::<u32>()
                    .map_err(|_| BwfIxmlError::InvalidXmlInteger {
                        tag: "TIMECODE_RATE",
                        value: trimmed.to_string(),
                    })?;
            Self::new(numerator, 1, drop_frame)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub rate: TimecodeRate,
}

impl Timecode {
    pub fn validate(self) -> Result<(), BwfIxmlError> {
        self.rate.validate()?;
        let nominal = self.rate.nominal_fps()?;
        if self.minutes >= 60 {
            return Err(BwfIxmlError::InvalidTimecodeComponent {
                field: "minutes",
                value: self.minutes,
                max: 59,
            });
        }
        if self.seconds >= 60 {
            return Err(BwfIxmlError::InvalidTimecodeComponent {
                field: "seconds",
                value: self.seconds,
                max: 59,
            });
        }
        if self.frames >= nominal {
            return Err(BwfIxmlError::InvalidTimecodeComponent {
                field: "frames",
                value: self.frames,
                max: nominal.saturating_sub(1),
            });
        }
        if self.rate.drop_frame && self.seconds == 0 && !self.minutes.is_multiple_of(10) {
            let dropped = if nominal == 30 { 2 } else { 4 };
            if self.frames < dropped {
                return Err(BwfIxmlError::InvalidTimecodeComponent {
                    field: "drop_frame_frames",
                    value: self.frames,
                    max: nominal.saturating_sub(1),
                });
            }
        }
        Ok(())
    }

    pub fn to_total_frames(self) -> Result<u64, BwfIxmlError> {
        self.validate()?;
        let nominal = u64::from(self.rate.nominal_fps()?);
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        if self.rate.drop_frame {
            let drop = if nominal == 30 { 2u64 } else { 4u64 };
            let total_minutes = h.checked_mul(60).and_then(|v| v.checked_add(m)).ok_or(
                BwfIxmlError::ArithmeticOverflow {
                    operation: "丢帧总分钟数",
                },
            )?;
            let raw = h
                .checked_mul(3600)
                .and_then(|v| v.checked_add(m.saturating_mul(60)))
                .and_then(|v| v.checked_add(s))
                .and_then(|v| v.checked_mul(nominal))
                .and_then(|v| v.checked_add(f))
                .ok_or(BwfIxmlError::ArithmeticOverflow {
                    operation: "丢帧帧数累加",
                })?;
            let dropped = drop.saturating_mul(total_minutes.saturating_sub(total_minutes / 10));
            Ok(raw.saturating_sub(dropped))
        } else {
            h.checked_mul(3600)
                .and_then(|v| v.checked_add(m.saturating_mul(60)))
                .and_then(|v| v.checked_add(s))
                .and_then(|v| v.checked_mul(nominal))
                .and_then(|v| v.checked_add(f))
                .ok_or(BwfIxmlError::ArithmeticOverflow {
                    operation: "非丢帧帧数累加",
                })
        }
    }

    pub fn from_total_frames(total_frames: u64, rate: TimecodeRate) -> Result<Self, BwfIxmlError> {
        rate.validate()?;
        let nominal = u64::from(rate.nominal_fps()?);
        if rate.drop_frame {
            let drop = if nominal == 30 { 2u64 } else { 4u64 };
            let frames_per_min = nominal.saturating_mul(60).saturating_sub(drop);
            let frames_per_10min = nominal.saturating_mul(600).saturating_sub(drop * 9);
            let ten_min_blocks = total_frames / frames_per_10min;
            let rem = total_frames % frames_per_10min;
            let adjusted = if rem < drop {
                total_frames.saturating_add(drop * 9 * ten_min_blocks)
            } else {
                total_frames
                    .saturating_add(drop * 9 * ten_min_blocks)
                    .saturating_add(drop * ((rem - drop) / frames_per_min))
            };
            let frames = (adjusted % nominal) as u32;
            let seconds = ((adjusted / nominal) % 60) as u32;
            let minutes = ((adjusted / (nominal * 60)) % 60) as u32;
            let hours = (adjusted / (nominal * 3600)) as u32;
            Ok(Self {
                hours,
                minutes,
                seconds,
                frames,
                rate,
            })
        } else {
            let frames = (total_frames % nominal) as u32;
            let seconds = ((total_frames / nominal) % 60) as u32;
            let minutes = ((total_frames / (nominal * 60)) % 60) as u32;
            let hours = (total_frames / (nominal * 3600)) as u32;
            Ok(Self {
                hours,
                minutes,
                seconds,
                frames,
                rate,
            })
        }
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.rate.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: TimeReference,
    pub version: BextVersion,
    pub umid: Umid,
    pub loudness: BextLoudness,
    pub coding_history: String,
}

impl BextChunk {
    pub fn validate(&self) -> Result<(), BwfIxmlError> {
        validate_ascii_field("Description", &self.description, BEXT_DESC_LEN)?;
        validate_ascii_field("Originator", &self.originator, BEXT_ORIGINATOR_LEN)?;
        validate_ascii_field(
            "OriginatorReference",
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        )?;
        validate_origination_date(&self.origination_date)?;
        validate_origination_time(&self.origination_time)?;
        if self.version.supports_loudness() {
            self.loudness.validate()?;
        }
        if self.coding_history.len() > MAX_CODING_HISTORY_BYTES {
            return Err(BwfIxmlError::FieldTooLong {
                field: "CodingHistory",
                limit: MAX_CODING_HISTORY_BYTES,
                actual: self.coding_history.len(),
            });
        }
        for line in self.coding_history.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !trimmed.contains('=') {
                return Err(BwfIxmlError::InvalidCodingHistoryEntry {
                    line: trimmed.to_string(),
                });
            }
            for pair in trimmed.split(',') {
                let p = pair.trim();
                if p.is_empty() {
                    continue;
                }
                if let Some((k, v)) = p.split_once('=') {
                    if k.trim().is_empty() || v.trim().is_empty() {
                        return Err(BwfIxmlError::InvalidCodingHistoryEntry {
                            line: trimmed.to_string(),
                        });
                    }
                } else {
                    return Err(BwfIxmlError::InvalidCodingHistoryEntry {
                        line: trimmed.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, BwfIxmlError> {
        self.validate()?;
        let total = BEXT_FIXED_HEADER_LEN
            .checked_add(self.coding_history.len())
            .ok_or(BwfIxmlError::ArithmeticOverflow {
                operation: "bext 负载长度计算",
            })?;
        let mut buf = vec![0u8; total];
        write_padded_ascii(
            &mut buf[BEXT_DESC_OFFSET..BEXT_DESC_OFFSET + BEXT_DESC_LEN],
            &self.description,
        );
        write_padded_ascii(
            &mut buf[BEXT_ORIGINATOR_OFFSET..BEXT_ORIGINATOR_OFFSET + BEXT_ORIGINATOR_LEN],
            &self.originator,
        );
        write_padded_ascii(
            &mut buf
                [BEXT_ORIGINATOR_REF_OFFSET..BEXT_ORIGINATOR_REF_OFFSET + BEXT_ORIGINATOR_REF_LEN],
            &self.originator_reference,
        );
        write_padded_ascii(
            &mut buf[BEXT_DATE_OFFSET..BEXT_DATE_OFFSET + BEXT_DATE_LEN],
            &self.origination_date,
        );
        write_padded_ascii(
            &mut buf[BEXT_TIME_OFFSET..BEXT_TIME_OFFSET + BEXT_TIME_LEN],
            &self.origination_time,
        );
        buf[BEXT_TIME_REF_LOW_OFFSET..BEXT_TIME_REF_LOW_OFFSET + 4]
            .copy_from_slice(&self.time_reference.low().to_le_bytes());
        buf[BEXT_TIME_REF_HIGH_OFFSET..BEXT_TIME_REF_HIGH_OFFSET + 4]
            .copy_from_slice(&self.time_reference.high().to_le_bytes());
        buf[BEXT_VERSION_OFFSET..BEXT_VERSION_OFFSET + 2]
            .copy_from_slice(&self.version.as_u16().to_le_bytes());

        if self.version.supports_umid() {
            buf[BEXT_UMID_OFFSET..BEXT_UMID_OFFSET + BEXT_UMID_LEN]
                .copy_from_slice(self.umid.as_bytes());
        }
        if self.version.supports_loudness() {
            buf[BEXT_LOUDNESS_VALUE_OFFSET..BEXT_LOUDNESS_VALUE_OFFSET + 2]
                .copy_from_slice(&encode_loudness_slot(self.loudness.loudness_value).to_le_bytes());
            buf[BEXT_LOUDNESS_RANGE_OFFSET..BEXT_LOUDNESS_RANGE_OFFSET + 2]
                .copy_from_slice(&encode_loudness_slot(self.loudness.loudness_range).to_le_bytes());
            buf[BEXT_MAX_TRUE_PEAK_OFFSET..BEXT_MAX_TRUE_PEAK_OFFSET + 2].copy_from_slice(
                &encode_loudness_slot(self.loudness.max_true_peak_level).to_le_bytes(),
            );
            buf[BEXT_MAX_MOMENTARY_OFFSET..BEXT_MAX_MOMENTARY_OFFSET + 2].copy_from_slice(
                &encode_loudness_slot(self.loudness.max_momentary_loudness).to_le_bytes(),
            );
            buf[BEXT_MAX_SHORT_TERM_OFFSET..BEXT_MAX_SHORT_TERM_OFFSET + 2].copy_from_slice(
                &encode_loudness_slot(self.loudness.max_short_term_loudness).to_le_bytes(),
            );
        }
        if !self.coding_history.is_empty() {
            buf[BEXT_FIXED_HEADER_LEN..].copy_from_slice(self.coding_history.as_bytes());
        }
        Ok(buf)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, BwfIxmlError> {
        if payload.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BwfIxmlError::BufferTooShort {
                required: BEXT_FIXED_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let history_len = payload.len() - BEXT_FIXED_HEADER_LEN;
        if history_len > MAX_CODING_HISTORY_BYTES {
            return Err(BwfIxmlError::ChunkTooLarge {
                size: history_len,
                limit: MAX_CODING_HISTORY_BYTES,
            });
        }
        let version_raw = read_u16_le(payload, BEXT_VERSION_OFFSET);
        let version = BextVersion::from_u16(version_raw)?;
        let description = read_padded_ascii(
            "Description",
            &payload[BEXT_DESC_OFFSET..BEXT_DESC_OFFSET + BEXT_DESC_LEN],
        )?;
        let originator = read_padded_ascii(
            "Originator",
            &payload[BEXT_ORIGINATOR_OFFSET..BEXT_ORIGINATOR_OFFSET + BEXT_ORIGINATOR_LEN],
        )?;
        let originator_reference = read_padded_ascii(
            "OriginatorReference",
            &payload
                [BEXT_ORIGINATOR_REF_OFFSET..BEXT_ORIGINATOR_REF_OFFSET + BEXT_ORIGINATOR_REF_LEN],
        )?;
        let origination_date = read_padded_ascii(
            "OriginationDate",
            &payload[BEXT_DATE_OFFSET..BEXT_DATE_OFFSET + BEXT_DATE_LEN],
        )?;
        let origination_time = read_padded_ascii(
            "OriginationTime",
            &payload[BEXT_TIME_OFFSET..BEXT_TIME_OFFSET + BEXT_TIME_LEN],
        )?;
        let low = read_u32_le(payload, BEXT_TIME_REF_LOW_OFFSET);
        let high = read_u32_le(payload, BEXT_TIME_REF_HIGH_OFFSET);
        let time_reference = TimeReference::from_parts(low, high);

        let umid = if version.supports_umid() {
            let mut bytes = [0u8; BEXT_UMID_LEN];
            bytes.copy_from_slice(&payload[BEXT_UMID_OFFSET..BEXT_UMID_OFFSET + BEXT_UMID_LEN]);
            Umid::from_bytes(bytes)
        } else {
            Umid::zero()
        };

        let loudness = if version.supports_loudness() {
            BextLoudness {
                loudness_value: decode_loudness_slot(read_i16_le(
                    payload,
                    BEXT_LOUDNESS_VALUE_OFFSET,
                )),
                loudness_range: decode_loudness_slot(read_i16_le(
                    payload,
                    BEXT_LOUDNESS_RANGE_OFFSET,
                )),
                max_true_peak_level: decode_loudness_slot(read_i16_le(
                    payload,
                    BEXT_MAX_TRUE_PEAK_OFFSET,
                )),
                max_momentary_loudness: decode_loudness_slot(read_i16_le(
                    payload,
                    BEXT_MAX_MOMENTARY_OFFSET,
                )),
                max_short_term_loudness: decode_loudness_slot(read_i16_le(
                    payload,
                    BEXT_MAX_SHORT_TERM_OFFSET,
                )),
            }
        } else {
            BextLoudness::undefined()
        };

        let history_slice = trim_nul_suffix(&payload[BEXT_FIXED_HEADER_LEN..]);
        let coding_history = std::str::from_utf8(history_slice)
            .map_err(|_| BwfIxmlError::InvalidAsciiField {
                field: "CodingHistory",
            })?
            .to_string();

        let _reserved_ok = payload[BEXT_RESERVED_OFFSET..BEXT_RESERVED_OFFSET + BEXT_RESERVED_LEN]
            .len()
            == BEXT_RESERVED_LEN;

        let chunk = Self {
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
        };
        chunk.validate()?;
        Ok(chunk)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BwfIxmlError> {
        let payload = self.encode_payload()?;
        encode_riff_chunk_frame(BEXT_FOURCC, &payload)
    }

    pub fn decode_riff_chunk(bytes: &[u8]) -> Result<Self, BwfIxmlError> {
        let payload = decode_riff_chunk_frame(BEXT_FOURCC, bytes)?;
        Self::decode_payload(payload)
    }

    pub fn parse_coding_history(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for line in self.coding_history.lines() {
            for pair in line.split(',') {
                if let Some((k, v)) = pair.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    if !key.is_empty() && !val.is_empty() {
                        map.insert(key.to_string(), val.to_string());
                    }
                }
            }
        }
        map
    }
}

fn encode_riff_chunk_frame(fourcc: [u8; 4], payload: &[u8]) -> Result<Vec<u8>, BwfIxmlError> {
    let size = u32::try_from(payload.len()).map_err(|_| BwfIxmlError::ChunkTooLarge {
        size: payload.len(),
        limit: u32::MAX as usize,
    })?;
    let pad = payload.len() % 2;
    let total = 8usize
        .checked_add(payload.len())
        .and_then(|v| v.checked_add(pad))
        .ok_or(BwfIxmlError::ArithmeticOverflow {
            operation: "RIFF 块帧总长度",
        })?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
    if pad == 1 {
        out.push(0u8);
    }
    Ok(out)
}

fn decode_riff_chunk_frame(required: [u8; 4], bytes: &[u8]) -> Result<&[u8], BwfIxmlError> {
    if bytes.len() < 8 {
        return Err(BwfIxmlError::BufferTooShort {
            required: 8,
            actual: bytes.len(),
        });
    }
    let actual = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if actual != required {
        return Err(BwfIxmlError::InvalidChunkId { required, actual });
    }
    let declared = read_u32_le(bytes, 4) as usize;
    let available = bytes.len() - 8;
    if declared > available {
        return Err(BwfIxmlError::ChunkSizeMismatch {
            declared,
            available,
        });
    }
    if declared % 2 == 1 && available > declared {
        let pad = bytes[8 + declared];
        if pad != 0u8 {
            return Err(BwfIxmlError::InvalidPadByte { actual: pad });
        }
    }
    Ok(&bytes[8..8 + declared])
}

fn read_u16_le(buf: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([buf[offset], buf[offset + 1]])
}

fn read_i16_le(buf: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([buf[offset], buf[offset + 1]])
}

fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

fn write_padded_ascii(dst: &mut [u8], value: &str) {
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(dst.len());
    dst[..copy_len].copy_from_slice(&bytes[..copy_len]);
    for b in &mut dst[copy_len..] {
        *b = 0;
    }
}

fn trim_nul_suffix(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    &bytes[..end]
}

fn read_padded_ascii(field: &'static str, slice: &[u8]) -> Result<String, BwfIxmlError> {
    let end = match slice.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => slice.len(),
    };
    let trimmed = &slice[..end];
    let text =
        std::str::from_utf8(trimmed).map_err(|_| BwfIxmlError::InvalidAsciiField { field })?;
    for ch in text.chars() {
        if !ch.is_ascii() || (ch.is_ascii_control() && ch != '\t') {
            return Err(BwfIxmlError::InvalidAsciiField { field });
        }
    }
    Ok(text.to_string())
}

fn validate_ascii_field(
    field: &'static str,
    value: &str,
    limit: usize,
) -> Result<(), BwfIxmlError> {
    if value.len() > limit {
        return Err(BwfIxmlError::FieldTooLong {
            field,
            limit,
            actual: value.len(),
        });
    }
    for ch in value.chars() {
        if !ch.is_ascii() || (ch.is_ascii_control() && ch != '\t') {
            return Err(BwfIxmlError::InvalidAsciiField { field });
        }
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BwfIxmlError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BwfIxmlError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

pub fn validate_origination_date(value: &str) -> Result<(), BwfIxmlError> {
    let b = value.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(BwfIxmlError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    let year = parse_digits(&value[0..4]).ok_or_else(|| BwfIxmlError::InvalidOriginationDate {
        value: value.to_string(),
    })?;
    let month = parse_digits(&value[5..7]).ok_or_else(|| BwfIxmlError::InvalidOriginationDate {
        value: value.to_string(),
    })?;
    let day = parse_digits(&value[8..10]).ok_or_else(|| BwfIxmlError::InvalidOriginationDate {
        value: value.to_string(),
    })?;
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return Err(BwfIxmlError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    let max_day = match month {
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
    };
    if day > max_day {
        return Err(BwfIxmlError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn validate_origination_time(value: &str) -> Result<(), BwfIxmlError> {
    let b = value.as_bytes();
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return Err(BwfIxmlError::InvalidOriginationTime {
            value: value.to_string(),
        });
    }
    let hour = parse_digits(&value[0..2]).ok_or_else(|| BwfIxmlError::InvalidOriginationTime {
        value: value.to_string(),
    })?;
    let minute =
        parse_digits(&value[3..5]).ok_or_else(|| BwfIxmlError::InvalidOriginationTime {
            value: value.to_string(),
        })?;
    let second =
        parse_digits(&value[6..8]).ok_or_else(|| BwfIxmlError::InvalidOriginationTime {
            value: value.to_string(),
        })?;
    if hour > 23 || minute > 59 || second > 59 {
        return Err(BwfIxmlError::InvalidOriginationTime {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn parse_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxmlTrack {
    pub channel_index: u32,
    pub interleave_index: u32,
    pub name: String,
    pub function: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxmlSpeed {
    pub master_speed: String,
    pub current_speed: String,
    pub timecode_rate: TimecodeRate,
    pub file_sample_rate_hz: u32,
    pub audio_bit_depth: u16,
    pub timestamp_samples_since_midnight: TimeReference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IxmlDocument {
    pub ixml_version: String,
    pub project: String,
    pub scene: String,
    pub take: String,
    pub tape: String,
    pub circled: bool,
    pub note: String,
    pub speed: IxmlSpeed,
    pub tracks: Vec<IxmlTrack>,
    pub user_fields: BTreeMap<String, String>,
}

impl IxmlDocument {
    pub fn validate(&self) -> Result<(), BwfIxmlError> {
        validate_sample_rate(self.speed.file_sample_rate_hz)?;
        self.speed.timecode_rate.validate()?;
        if !matches!(self.speed.audio_bit_depth, 8 | 16 | 24 | 32 | 64) {
            return Err(BwfIxmlError::InvalidBitDepth {
                bit_depth: self.speed.audio_bit_depth,
            });
        }
        if self.tracks.len() > MAX_TRACK_COUNT {
            return Err(BwfIxmlError::TrackLimitExceeded {
                actual: self.tracks.len(),
                limit: MAX_TRACK_COUNT,
            });
        }
        let mut seen_channel = BTreeSet::new();
        let mut seen_interleave = BTreeSet::new();
        for track in &self.tracks {
            if !seen_channel.insert(track.channel_index) {
                return Err(BwfIxmlError::DuplicateTrackChannelIndex {
                    channel_index: track.channel_index,
                });
            }
            if !seen_interleave.insert(track.interleave_index) {
                return Err(BwfIxmlError::DuplicateTrackInterleaveIndex {
                    interleave_index: track.interleave_index,
                });
            }
        }
        Ok(())
    }

    pub fn encode_xml(&self) -> Result<String, BwfIxmlError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<BWFXML>\n");
        push_tag(&mut out, 1, "IXML_VERSION", &self.ixml_version);
        push_tag(&mut out, 1, "PROJECT", &self.project);
        push_tag(&mut out, 1, "SCENE", &self.scene);
        push_tag(&mut out, 1, "TAKE", &self.take);
        push_tag(&mut out, 1, "TAPE", &self.tape);
        push_tag(
            &mut out,
            1,
            "CIRCLED",
            if self.circled { "TRUE" } else { "FALSE" },
        );
        push_tag(&mut out, 1, "NOTE", &self.note);

        out.push_str("  <SPEED>\n");
        push_tag(&mut out, 2, "MASTER_SPEED", &self.speed.master_speed);
        push_tag(&mut out, 2, "CURRENT_SPEED", &self.speed.current_speed);
        push_tag(
            &mut out,
            2,
            "TIMECODE_RATE",
            &self.speed.timecode_rate.to_ixml_rate_string(),
        );
        push_tag(
            &mut out,
            2,
            "TIMECODE_FLAG",
            if self.speed.timecode_rate.drop_frame {
                "DF"
            } else {
                "NDF"
            },
        );
        push_tag(
            &mut out,
            2,
            "FILE_SAMPLE_RATE",
            &self.speed.file_sample_rate_hz.to_string(),
        );
        push_tag(
            &mut out,
            2,
            "AUDIO_BIT_DEPTH",
            &self.speed.audio_bit_depth.to_string(),
        );
        push_tag(
            &mut out,
            2,
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO",
            &self
                .speed
                .timestamp_samples_since_midnight
                .low()
                .to_string(),
        );
        push_tag(
            &mut out,
            2,
            "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI",
            &self
                .speed
                .timestamp_samples_since_midnight
                .high()
                .to_string(),
        );
        out.push_str("  </SPEED>\n");

        out.push_str("  <TRACK_LIST>\n");
        push_tag(&mut out, 2, "TRACK_COUNT", &self.tracks.len().to_string());
        for track in &self.tracks {
            out.push_str("    <TRACK>\n");
            push_tag(
                &mut out,
                3,
                "CHANNEL_INDEX",
                &track.channel_index.to_string(),
            );
            push_tag(
                &mut out,
                3,
                "INTERLEAVE_INDEX",
                &track.interleave_index.to_string(),
            );
            push_tag(&mut out, 3, "NAME", &track.name);
            push_tag(&mut out, 3, "FUNCTION", &track.function);
            out.push_str("    </TRACK>\n");
        }
        out.push_str("  </TRACK_LIST>\n");

        if !self.user_fields.is_empty() {
            out.push_str("  <USER>\n");
            for (k, v) in &self.user_fields {
                if !is_valid_xml_tag_name(k) {
                    return Err(BwfIxmlError::MalformedXml {
                        detail: format!("非法的 USER 子标签名：{k}"),
                    });
                }
                push_tag(&mut out, 2, k, v);
            }
            out.push_str("  </USER>\n");
        }

        out.push_str("</BWFXML>\n");
        if out.len() > MAX_IXML_BYTES {
            return Err(BwfIxmlError::ChunkTooLarge {
                size: out.len(),
                limit: MAX_IXML_BYTES,
            });
        }
        Ok(out)
    }

    pub fn decode_xml(xml: &str) -> Result<Self, BwfIxmlError> {
        if xml.len() > MAX_IXML_BYTES {
            return Err(BwfIxmlError::ChunkTooLarge {
                size: xml.len(),
                limit: MAX_IXML_BYTES,
            });
        }
        let body = strip_xml_declaration(xml.trim());
        let root =
            extract_element(body, "BWFXML").ok_or(BwfIxmlError::MissingXmlTag { tag: "BWFXML" })?;

        let ixml_version = match extract_element(root, "IXML_VERSION") {
            Some(v) => unescape_xml(v.trim())?,
            None => {
                return Err(BwfIxmlError::MissingXmlTag {
                    tag: "IXML_VERSION",
                });
            }
        };
        let project = read_optional_xml_text(root, "PROJECT")?;
        let scene = read_optional_xml_text(root, "SCENE")?;
        let take = read_optional_xml_text(root, "TAKE")?;
        let tape = read_optional_xml_text(root, "TAPE")?;
        let note = read_optional_xml_text(root, "NOTE")?;
        let circled_raw = read_optional_xml_text(root, "CIRCLED")?;
        let circled = match circled_raw.as_str() {
            "" | "FALSE" | "false" | "0" => false,
            "TRUE" | "true" | "1" => true,
            other => {
                return Err(BwfIxmlError::InvalidXmlBoolean {
                    tag: "CIRCLED",
                    value: other.to_string(),
                });
            }
        };

        let speed_block =
            extract_element(root, "SPEED").ok_or(BwfIxmlError::MissingXmlTag { tag: "SPEED" })?;
        let master_speed = read_optional_xml_text(speed_block, "MASTER_SPEED")?;
        let current_speed = read_optional_xml_text(speed_block, "CURRENT_SPEED")?;
        let tc_rate_raw = read_required_xml_text(speed_block, "TIMECODE_RATE")?;
        let tc_flag_raw = read_optional_xml_text(speed_block, "TIMECODE_FLAG")?;
        let drop_frame = match tc_flag_raw.as_str() {
            "DF" => true,
            "NDF" | "" => false,
            other => {
                return Err(BwfIxmlError::MalformedXml {
                    detail: format!("未知 TIMECODE_FLAG 取值：{other}"),
                });
            }
        };
        let timecode_rate = TimecodeRate::from_ixml_rate_string(&tc_rate_raw, drop_frame)?;
        let file_sample_rate_hz = parse_xml_u32(speed_block, "FILE_SAMPLE_RATE")?;
        let audio_bit_depth = parse_xml_u16(speed_block, "AUDIO_BIT_DEPTH")?;
        let lo = parse_xml_u32(speed_block, "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_LO")?;
        let hi = parse_xml_u32(speed_block, "TIMESTAMP_SAMPLES_SINCE_MIDNIGHT_HI")?;
        let timestamp_samples_since_midnight = TimeReference::from_parts(lo, hi);

        let track_list_block = extract_element(root, "TRACK_LIST")
            .ok_or(BwfIxmlError::MissingXmlTag { tag: "TRACK_LIST" })?;
        let declared_count = parse_xml_u32(track_list_block, "TRACK_COUNT")? as usize;
        let track_blocks = extract_all_elements(track_list_block, "TRACK");
        if declared_count != track_blocks.len() {
            return Err(BwfIxmlError::TrackCountMismatch {
                declared: declared_count,
                actual: track_blocks.len(),
            });
        }
        let mut tracks = Vec::with_capacity(track_blocks.len());
        for tb in track_blocks {
            let channel_index = parse_xml_u32(tb, "CHANNEL_INDEX")?;
            let interleave_index = parse_xml_u32(tb, "INTERLEAVE_INDEX")?;
            let name = read_optional_xml_text(tb, "NAME")?;
            let function = read_optional_xml_text(tb, "FUNCTION")?;
            tracks.push(IxmlTrack {
                channel_index,
                interleave_index,
                name,
                function,
            });
        }

        let user_fields = match extract_element(root, "USER") {
            Some(user_block) => parse_simple_child_tags(user_block)?,
            None => BTreeMap::new(),
        };

        let doc = Self {
            ixml_version,
            project,
            scene,
            take,
            tape,
            circled,
            note,
            speed: IxmlSpeed {
                master_speed,
                current_speed,
                timecode_rate,
                file_sample_rate_hz,
                audio_bit_depth,
                timestamp_samples_since_midnight,
            },
            tracks,
            user_fields,
        };
        doc.validate()?;
        Ok(doc)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BwfIxmlError> {
        let xml = self.encode_xml()?;
        encode_riff_chunk_frame(IXML_FOURCC, xml.as_bytes())
    }

    pub fn decode_riff_chunk(bytes: &[u8]) -> Result<Self, BwfIxmlError> {
        let payload = decode_riff_chunk_frame(IXML_FOURCC, bytes)?;
        let trimmed = trim_nul_suffix(payload);
        let xml = std::str::from_utf8(trimmed).map_err(|_| BwfIxmlError::InvalidXmlEncoding)?;
        Self::decode_xml(xml)
    }

    pub fn track_by_channel(&self, channel_index: u32) -> Option<&IxmlTrack> {
        self.tracks
            .iter()
            .find(|t| t.channel_index == channel_index)
    }
}

fn push_tag(out: &mut String, indent_level: usize, tag: &str, value: &str) {
    for _ in 0..indent_level {
        out.push_str("  ");
    }
    out.push('<');
    out.push_str(tag);
    out.push('>');
    escape_xml_into(out, value);
    out.push('<');
    out.push('/');
    out.push_str(tag);
    out.push_str(">\n");
}

fn escape_xml_into(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

fn unescape_xml(raw: &str) -> Result<String, BwfIxmlError> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp_pos) = rest.find('&') {
        out.push_str(&rest[..amp_pos]);
        let after_amp = &rest[amp_pos + 1..];
        let semi_pos = after_amp
            .find(';')
            .ok_or_else(|| BwfIxmlError::MalformedXml {
                detail: "XML 实体缺少结束分号".to_string(),
            })?;
        let entity = &after_amp[..semi_pos];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            other => {
                return Err(BwfIxmlError::MalformedXml {
                    detail: format!("不支持的 XML 实体：&{other};"),
                });
            }
        }
        rest = &after_amp[semi_pos + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_valid_xml_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first = match chars.next() {
        Some(c) => c,
        None => return false,
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn strip_xml_declaration(xml: &str) -> &str {
    if xml.starts_with("<?xml") {
        if let Some(end) = xml.find("?>") {
            return xml[end + 2..].trim_start();
        }
    }
    xml
}

fn extract_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start_idx = xml.find(&open)? + open.len();
    let rel_end = xml[start_idx..].find(&close)?;
    Some(&xml[start_idx..start_idx + rel_end])
}

fn extract_all_elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut items = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_open) = xml[cursor..].find(&open) {
        let content_start = cursor + rel_open + open.len();
        if let Some(rel_close) = xml[content_start..].find(&close) {
            let content_end = content_start + rel_close;
            items.push(&xml[content_start..content_end]);
            cursor = content_end + close.len();
        } else {
            break;
        }
    }
    items
}

fn read_optional_xml_text(xml: &str, tag: &str) -> Result<String, BwfIxmlError> {
    match extract_element(xml, tag) {
        Some(raw) => unescape_xml(raw.trim()),
        None => Ok(String::new()),
    }
}

fn read_required_xml_text(xml: &str, tag: &'static str) -> Result<String, BwfIxmlError> {
    match extract_element(xml, tag) {
        Some(raw) => unescape_xml(raw.trim()),
        None => Err(BwfIxmlError::MissingXmlTag { tag }),
    }
}

fn parse_xml_u32(xml: &str, tag: &'static str) -> Result<u32, BwfIxmlError> {
    let text = read_required_xml_text(xml, tag)?;
    text.parse::<u32>()
        .map_err(|_| BwfIxmlError::InvalidXmlInteger { tag, value: text })
}

fn parse_xml_u16(xml: &str, tag: &'static str) -> Result<u16, BwfIxmlError> {
    let text = read_required_xml_text(xml, tag)?;
    text.parse::<u16>()
        .map_err(|_| BwfIxmlError::InvalidXmlInteger { tag, value: text })
}

fn parse_simple_child_tags(block: &str) -> Result<BTreeMap<String, String>, BwfIxmlError> {
    let mut map = BTreeMap::new();
    let mut rest = block.trim();
    while !rest.is_empty() {
        let lt = rest.find('<').ok_or_else(|| BwfIxmlError::MalformedXml {
            detail: "USER 标签内部存在未包裹文本".to_string(),
        })?;
        rest = rest[lt..].trim_start();
        let gt = rest.find('>').ok_or_else(|| BwfIxmlError::MalformedXml {
            detail: "USER 子标签缺少闭合右尖括号".to_string(),
        })?;
        let tag = rest[1..gt].trim();
        if !is_valid_xml_tag_name(tag) {
            return Err(BwfIxmlError::MalformedXml {
                detail: format!("USER 子标签名无效：{tag}"),
            });
        }
        let close = format!("</{tag}>");
        let after_open = &rest[gt + 1..];
        let close_pos = after_open
            .find(&close)
            .ok_or_else(|| BwfIxmlError::MalformedXml {
                detail: format!("USER 子标签 {tag} 缺少闭合标签"),
            })?;
        let raw_val = after_open[..close_pos].trim();
        let val = unescape_xml(raw_val)?;
        map.insert(tag.to_string(), val);
        rest = after_open[close_pos + close.len()..].trim_start();
    }
    Ok(map)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsistencyIssueCode {
    TimeReferenceMismatch,
    MissingUmidInV1OrV2,
    LoudnessAllUndefinedInV2,
    NonContiguousTrackChannelIndex,
    SampleRateMismatchInCodingHistory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsistencyIssue {
    pub code: ConsistencyIssueCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfIxmlBundle {
    pub bext: BextChunk,
    pub ixml: IxmlDocument,
}

impl BwfIxmlBundle {
    pub fn validate_consistency(&self) -> Result<Vec<ConsistencyIssue>, BwfIxmlError> {
        self.bext.validate()?;
        self.ixml.validate()?;
        let mut issues = Vec::new();

        let bext_ref = self.bext.time_reference.samples;
        let ixml_ref = self.ixml.speed.timestamp_samples_since_midnight.samples;
        if bext_ref != ixml_ref {
            let drift = bext_ref.abs_diff(ixml_ref);
            issues.push(ConsistencyIssue {
                code: ConsistencyIssueCode::TimeReferenceMismatch,
                message: format!(
                    "bext TimeReference ({bext_ref}) 与 iXML 时间戳 ({ixml_ref}) 不一致，偏差 {drift} 采样"
                ),
            });
        }

        if self.bext.version.supports_umid() && self.bext.umid.is_zero() {
            issues.push(ConsistencyIssue {
                code: ConsistencyIssueCode::MissingUmidInV1OrV2,
                message: "bext v1/v2 声明了支持 UMID 但当前值为全零".to_string(),
            });
        }

        if self.bext.version.supports_loudness() && self.bext.loudness.is_all_undefined() {
            issues.push(ConsistencyIssue {
                code: ConsistencyIssueCode::LoudnessAllUndefinedInV2,
                message: "bext v2 所有响度字段均为未定义哨兵值 0x7FFF".to_string(),
            });
        }

        if !self.ixml.tracks.is_empty() {
            let mut sorted_channels: Vec<u32> =
                self.ixml.tracks.iter().map(|t| t.channel_index).collect();
            sorted_channels.sort_unstable();
            for (idx, ch) in sorted_channels.iter().enumerate() {
                let required = (idx as u32) + 1;
                if *ch != required {
                    issues.push(ConsistencyIssue {
                        code: ConsistencyIssueCode::NonContiguousTrackChannelIndex,
                        message: format!("iXML 音轨通道索引不连续，期望 {required}，实际 {ch}"),
                    });
                    break;
                }
            }
        }

        let history_kv = self.bext.parse_coding_history();
        if let Some(freq_str) = history_kv.get("F") {
            if let Ok(freq) = freq_str.parse::<u32>() {
                if freq != self.ixml.speed.file_sample_rate_hz {
                    issues.push(ConsistencyIssue {
                        code: ConsistencyIssueCode::SampleRateMismatchInCodingHistory,
                        message: format!(
                            "CodingHistory 采样率 ({freq} Hz) 与 iXML FILE_SAMPLE_RATE ({} Hz) 不一致",
                            self.ixml.speed.file_sample_rate_hz
                        ),
                    });
                }
            }
        }

        Ok(issues)
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, BwfIxmlError> {
        let bext_bytes = self.bext.encode_payload()?;
        let ixml_bytes = self.ixml.encode_xml()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update(hash, &bext_bytes);
        hash = fnv1a_update(hash, &[0xFF]);
        hash = fnv1a_update(hash, ixml_bytes.as_bytes());
        Ok(hash)
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
