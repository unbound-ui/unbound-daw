use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BEXT_HEADER_LEN: usize = 602;
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_LEN: usize = 32;
const ORIGINATION_DATE_LEN: usize = 10;
const ORIGINATION_TIME_LEN: usize = 8;
const UMID_LEN: usize = 64;
const UMID_BASIC_LEN: usize = 32;
const RESERVED_LEN: usize = 180;
const LOUDNESS_UNDEFINED: i16 = i16::MAX;
const LOUDNESS_VALUE_MIN: i16 = -9999;
const LOUDNESS_VALUE_MAX: i16 = 9999;
const LOUDNESS_RANGE_MIN: i16 = 0;
const LOUDNESS_RANGE_MAX: i16 = 9999;
const MAX_TRUE_PEAK_MIN: i16 = -9999;
const MAX_TRUE_PEAK_MAX: i16 = 9999;
const MOMENTARY_MIN: i16 = -9999;
const MOMENTARY_MAX: i16 = 9999;
const SHORT_TERM_MIN: i16 = -9999;
const SHORT_TERM_MAX: i16 = 9999;
const MAX_CODING_HISTORY_LEN: usize = 65536;
const MAX_SMPTE_LABEL_BYTE: u8 = 0x7F;
const SMPTE_UL_PREFIX: [u8; 6] = [0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn from_u16(raw: u16) -> Result<Self, BwfBextError> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BwfBextError::UnsupportedVersion { version: other }),
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    pub fn supports_umid(self) -> bool {
        matches!(self, Self::V1 | Self::V2)
    }

    pub fn supports_loudness(self) -> bool {
        matches!(self, Self::V2)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfBextError {
    ChunkTooShort {
        actual: usize,
        expected_min: usize,
    },
    UnsupportedVersion {
        version: u16,
    },
    FieldTooLong {
        field: &'static str,
        actual: usize,
        max: usize,
    },
    NonAsciiField {
        field: &'static str,
        byte_index: usize,
        byte_value: u8,
    },
    ControlCharInField {
        field: &'static str,
        byte_index: usize,
        byte_value: u8,
    },
    InvalidOriginationDate {
        value: String,
    },
    InvalidOriginationTime {
        value: String,
    },
    InvalidUmidLength {
        actual: usize,
        expected: usize,
    },
    InvalidUmidHex {
        detail: String,
    },
    InvalidUmidPrefix {
        actual: Vec<u8>,
    },
    UmidNotAllowedInV0,
    LoudnessNotAllowedBeforeV2 {
        version: u16,
    },
    LoudnessOutOfRange {
        field: &'static str,
        raw_hundredths: i16,
        min_hundredths: i16,
        max_hundredths: i16,
    },
    ReservedBytesNonZero {
        first_offset: usize,
        value: u8,
    },
    CodingHistoryTooLong {
        actual: usize,
        max: usize,
    },
    InvalidCodingHistoryLine {
        line_number: usize,
        detail: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFrameRate {
        fps_num: u32,
        fps_den: u32,
    },
    TimeReferenceOverflow {
        detail: String,
    },
    InvalidSpotTimeline {
        detail: String,
    },
    MissingRequiredField {
        field: &'static str,
    },
}

impl fmt::Display for BwfBextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort {
                actual,
                expected_min,
            } => write!(
                f,
                "bext 块长度不足：实际 {actual} 字节，至少需要 {expected_min} 字节"
            ),
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 bext 版本号：{version}（仅支持 0、1、2）")
            }
            Self::FieldTooLong { field, actual, max } => {
                write!(
                    f,
                    "字段 {field} 超出长度限制：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::NonAsciiField {
                field,
                byte_index,
                byte_value,
            } => write!(
                f,
                "字段 {field} 在偏移 {byte_index} 处包含非 ASCII 字节 0x{byte_value:02X}"
            ),
            Self::ControlCharInField {
                field,
                byte_index,
                byte_value,
            } => write!(
                f,
                "字段 {field} 在偏移 {byte_index} 处包含非法控制字符 0x{byte_value:02X}"
            ),
            Self::InvalidOriginationDate { value } => {
                write!(
                    f,
                    "源起日期格式非法：{value}（要求 YYYY-MM-DD 有效日历日期）"
                )
            }
            Self::InvalidOriginationTime { value } => {
                write!(f, "源起时间格式非法：{value}（要求 HH:MM:SS 有效时间）")
            }
            Self::InvalidUmidLength { actual, expected } => {
                write!(f, "UMID 长度非法：实际 {actual} 字节，要求 {expected} 字节")
            }
            Self::InvalidUmidHex { detail } => write!(f, "UMID 十六进制解析失败：{detail}"),
            Self::InvalidUmidPrefix { actual } => {
                write!(f, "UMID SMPTE 通用标签前缀非法：{actual:02X?}")
            }
            Self::UmidNotAllowedInV0 => write!(f, "bext 版本 0 不允许写入非零 UMID"),
            Self::LoudnessNotAllowedBeforeV2 { version } => {
                write!(f, "bext 版本 {version} 不允许包含响度扩展字段（需版本 2）")
            }
            Self::LoudnessOutOfRange {
                field,
                raw_hundredths,
                min_hundredths,
                max_hundredths,
            } => write!(
                f,
                "响度字段 {field} 超出范围：当前值 {raw_hundredths}，允许范围 {min_hundredths}..={max_hundredths}"
            ),
            Self::ReservedBytesNonZero {
                first_offset,
                value,
            } => write!(
                f,
                "bext 保留区偏移 {first_offset} 处出现非零字节 0x{value:02X}"
            ),
            Self::CodingHistoryTooLong { actual, max } => {
                write!(
                    f,
                    "CodingHistory 文本过长：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::InvalidCodingHistoryLine {
                line_number,
                detail,
            } => write!(f, "CodingHistory 第 {line_number} 行非法：{detail}"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz（必须大于 0）")
            }
            Self::InvalidFrameRate { fps_num, fps_den } => {
                write!(f, "帧率非法：{fps_num}/{fps_den}（分子与分母均必须大于 0）")
            }
            Self::TimeReferenceOverflow { detail } => write!(f, "时间参考偏移溢出：{detail}"),
            Self::InvalidSpotTimeline { detail } => write!(f, "时间轴落位参数非法：{detail}"),
            Self::MissingRequiredField { field } => write!(f, "缺少必填字段：{field}"),
        }
    }
}

impl std::error::Error for BwfBextError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OriginationDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl OriginationDate {
    pub fn parse(raw: &str) -> Result<Self, BwfBextError> {
        let bytes = raw.as_bytes();
        if bytes.len() != ORIGINATION_DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        let year =
            parse_digits(&bytes[0..4]).ok_or_else(|| BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            })? as u16;
        let month =
            parse_digits(&bytes[5..7]).ok_or_else(|| BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            })? as u8;
        let day =
            parse_digits(&bytes[8..10]).ok_or_else(|| BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            })? as u8;
        if year == 0 || !(1..=12).contains(&month) {
            return Err(BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(BwfBextError::InvalidOriginationDate {
                value: raw.to_string(),
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn format_ascii(self) -> String {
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
    pub fn parse(raw: &str) -> Result<Self, BwfBextError> {
        let bytes = raw.as_bytes();
        if bytes.len() != ORIGINATION_TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
            return Err(BwfBextError::InvalidOriginationTime {
                value: raw.to_string(),
            });
        }
        let hour =
            parse_digits(&bytes[0..2]).ok_or_else(|| BwfBextError::InvalidOriginationTime {
                value: raw.to_string(),
            })? as u8;
        let minute =
            parse_digits(&bytes[3..5]).ok_or_else(|| BwfBextError::InvalidOriginationTime {
                value: raw.to_string(),
            })? as u8;
        let second =
            parse_digits(&bytes[6..8]).ok_or_else(|| BwfBextError::InvalidOriginationTime {
                value: raw.to_string(),
            })? as u8;
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BwfBextError::InvalidOriginationTime {
                value: raw.to_string(),
            });
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }

    pub fn format_ascii(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    pub fn seconds_since_midnight(self) -> u32 {
        u32::from(self.hour) * 3600 + u32::from(self.minute) * 60 + u32::from(self.second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeReference {
    pub low: u32,
    pub high: u32,
}

impl TimeReference {
    pub fn from_samples(samples: u64) -> Self {
        Self {
            low: (samples & 0xFFFF_FFFF) as u32,
            high: (samples >> 32) as u32,
        }
    }

    pub fn from_parts(low: u32, high: u32) -> Self {
        Self { low, high }
    }

    pub fn as_samples(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }

    pub fn to_seconds_f64(self, sample_rate_hz: u32) -> Result<f64, BwfBextError> {
        if sample_rate_hz == 0 {
            return Err(BwfBextError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(self.as_samples() as f64 / f64::from(sample_rate_hz))
    }

    pub fn to_timecode(
        self,
        sample_rate_hz: u32,
        fps_num: u32,
        fps_den: u32,
    ) -> Result<SmpteTimecode, BwfBextError> {
        if sample_rate_hz == 0 {
            return Err(BwfBextError::InvalidSampleRate { sample_rate_hz });
        }
        if fps_num == 0 || fps_den == 0 {
            return Err(BwfBextError::InvalidFrameRate { fps_num, fps_den });
        }
        let samples = u128::from(self.as_samples());
        let denom = u128::from(sample_rate_hz) * u128::from(fps_den);
        let total_frames = samples.checked_mul(u128::from(fps_num)).ok_or_else(|| {
            BwfBextError::TimeReferenceOverflow {
                detail: "计算总帧数时发生整数溢出".to_string(),
            }
        })? / denom;
        let nominal_fps = fps_num.div_ceil(fps_den);
        if nominal_fps == 0 {
            return Err(BwfBextError::InvalidFrameRate { fps_num, fps_den });
        }
        let frames_u128 = u128::from(nominal_fps);
        let frame = (total_frames % frames_u128) as u32;
        let total_seconds = total_frames / frames_u128;
        let second = (total_seconds % 60) as u32;
        let total_minutes = total_seconds / 60;
        let minute = (total_minutes % 60) as u32;
        let hour = total_minutes / 60;
        let hour_u32 = u32::try_from(hour).map_err(|_| BwfBextError::TimeReferenceOverflow {
            detail: "小时数超出 u32 表示范围".to_string(),
        })?;
        Ok(SmpteTimecode {
            hour: hour_u32,
            minute,
            second,
            frame,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub frame: u32,
}

impl SmpteTimecode {
    pub fn format_ndf(self) -> String {
        format!(
            "{:02}:{:02}:{:02}:{:02}",
            self.hour, self.minute, self.second, self.frame
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpotPlacement {
    pub source_time_ref_samples: u64,
    pub timeline_origin_samples: u64,
    pub target_timeline_samples: u64,
    pub target_seconds: u64,
    pub target_remainder_samples: u64,
    pub timecode: SmpteTimecode,
    pub clipped_before_origin: bool,
    pub offset_from_origin_samples: i128,
}

pub fn spot_to_timecode(
    time_ref: TimeReference,
    sample_rate_hz: u32,
    timeline_origin_samples: u64,
    fps_num: u32,
    fps_den: u32,
    allow_pre_origin_clamp: bool,
) -> Result<SpotPlacement, BwfBextError> {
    if sample_rate_hz == 0 {
        return Err(BwfBextError::InvalidSampleRate { sample_rate_hz });
    }
    let source_samples = time_ref.as_samples();
    let delta = i128::from(source_samples) - i128::from(timeline_origin_samples);
    let (target_samples, clipped) = if delta < 0 {
        if allow_pre_origin_clamp {
            (0u64, true)
        } else {
            return Err(BwfBextError::InvalidSpotTimeline {
                detail: format!(
                    "素材时间参考 {source_samples} 早于时间轴起点 {timeline_origin_samples}"
                ),
            });
        }
    } else {
        let target_u64 = u64::try_from(delta).map_err(|_| BwfBextError::TimeReferenceOverflow {
            detail: "落位目标采样点超出 u64 范围".to_string(),
        })?;
        (target_u64, false)
    };
    let sr_u64 = u64::from(sample_rate_hz);
    let timecode = TimeReference::from_samples(target_samples).to_timecode(
        sample_rate_hz,
        fps_num,
        fps_den,
    )?;
    Ok(SpotPlacement {
        source_time_ref_samples: source_samples,
        timeline_origin_samples,
        target_timeline_samples: target_samples,
        target_seconds: target_samples / sr_u64,
        target_remainder_samples: target_samples % sr_u64,
        timecode,
        clipped_before_origin: clipped,
        offset_from_origin_samples: delta,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmpteUmid {
    bytes: [u8; UMID_LEN],
}

impl SmpteUmid {
    pub fn zero() -> Self {
        Self {
            bytes: [0u8; UMID_LEN],
        }
    }

    pub fn from_bytes(raw: &[u8]) -> Result<Self, BwfBextError> {
        if raw.len() != UMID_LEN {
            return Err(BwfBextError::InvalidUmidLength {
                actual: raw.len(),
                expected: UMID_LEN,
            });
        }
        let mut bytes = [0u8; UMID_LEN];
        bytes.copy_from_slice(raw);
        let umid = Self { bytes };
        umid.validate_structure()?;
        Ok(umid)
    }

    pub fn from_hex(hex_str: &str) -> Result<Self, BwfBextError> {
        let cleaned: String = hex_str
            .chars()
            .filter(|ch| !ch.is_ascii_whitespace() && *ch != '-' && *ch != ':')
            .collect();
        if cleaned.len() != UMID_LEN * 2 {
            return Err(BwfBextError::InvalidUmidHex {
                detail: format!(
                    "期望 {} 个十六进制字符，实际 {} 个",
                    UMID_LEN * 2,
                    cleaned.len()
                ),
            });
        }
        let mut bytes = [0u8; UMID_LEN];
        let raw = cleaned.as_bytes();
        for (idx, out) in bytes.iter_mut().enumerate() {
            let hi = hex_nibble(raw[idx * 2]).ok_or_else(|| BwfBextError::InvalidUmidHex {
                detail: format!("偏移 {} 处包含非法十六进制字符", idx * 2),
            })?;
            let lo = hex_nibble(raw[idx * 2 + 1]).ok_or_else(|| BwfBextError::InvalidUmidHex {
                detail: format!("偏移 {} 处包含非法十六进制字符", idx * 2 + 1),
            })?;
            *out = (hi << 4) | lo;
        }
        let umid = Self { bytes };
        umid.validate_structure()?;
        Ok(umid)
    }

    pub fn validate_structure(&self) -> Result<(), BwfBextError> {
        if self.is_zero() {
            return Ok(());
        }
        if self.bytes[0..6] != SMPTE_UL_PREFIX {
            return Err(BwfBextError::InvalidUmidPrefix {
                actual: self.bytes[0..6].to_vec(),
            });
        }
        if self.bytes[6] > MAX_SMPTE_LABEL_BYTE {
            return Err(BwfBextError::InvalidUmidPrefix {
                actual: self.bytes[0..12].to_vec(),
            });
        }
        Ok(())
    }

    pub fn is_zero(&self) -> bool {
        self.bytes.iter().all(|b| *b == 0)
    }

    pub fn has_extended_source_pack(&self) -> bool {
        self.bytes[UMID_BASIC_LEN..UMID_LEN].iter().any(|b| *b != 0)
    }

    pub fn as_bytes(&self) -> &[u8; UMID_LEN] {
        &self.bytes
    }

    pub fn to_hex_upper(&self) -> String {
        let mut out = String::with_capacity(UMID_LEN * 2);
        for byte in self.bytes {
            out.push_str(&format!("{byte:02X}"));
        }
        out
    }

    pub fn basic_hex_upper(&self) -> String {
        let mut out = String::with_capacity(UMID_BASIC_LEN * 2);
        for byte in &self.bytes[0..UMID_BASIC_LEN] {
            out.push_str(&format!("{byte:02X}"));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoudnessMetrics {
    pub loudness_value: Option<i16>,
    pub loudness_range: Option<i16>,
    pub max_true_peak_level: Option<i16>,
    pub max_momentary_loudness_level: Option<i16>,
    pub max_short_term_loudness_level: Option<i16>,
}

impl LoudnessMetrics {
    pub fn from_raw_fields(
        loudness_value: i16,
        loudness_range: i16,
        max_true_peak_level: i16,
        max_momentary_loudness_level: i16,
        max_short_term_loudness_level: i16,
    ) -> Result<Self, BwfBextError> {
        let metrics = Self {
            loudness_value: decode_loudness_field(
                "LoudnessValue",
                loudness_value,
                LOUDNESS_VALUE_MIN,
                LOUDNESS_VALUE_MAX,
            )?,
            loudness_range: decode_loudness_field(
                "LoudnessRange",
                loudness_range,
                LOUDNESS_RANGE_MIN,
                LOUDNESS_RANGE_MAX,
            )?,
            max_true_peak_level: decode_loudness_field(
                "MaxTruePeakLevel",
                max_true_peak_level,
                MAX_TRUE_PEAK_MIN,
                MAX_TRUE_PEAK_MAX,
            )?,
            max_momentary_loudness_level: decode_loudness_field(
                "MaxMomentaryLoudnessLevel",
                max_momentary_loudness_level,
                MOMENTARY_MIN,
                MOMENTARY_MAX,
            )?,
            max_short_term_loudness_level: decode_loudness_field(
                "MaxShortTermLoudnessLevel",
                max_short_term_loudness_level,
                SHORT_TERM_MIN,
                SHORT_TERM_MAX,
            )?,
        };
        Ok(metrics)
    }

    pub fn is_empty(self) -> bool {
        self.loudness_value.is_none()
            && self.loudness_range.is_none()
            && self.max_true_peak_level.is_none()
            && self.max_momentary_loudness_level.is_none()
            && self.max_short_term_loudness_level.is_none()
    }

    pub fn validate(self) -> Result<(), BwfBextError> {
        validate_optional_loudness(
            "LoudnessValue",
            self.loudness_value,
            LOUDNESS_VALUE_MIN,
            LOUDNESS_VALUE_MAX,
        )?;
        validate_optional_loudness(
            "LoudnessRange",
            self.loudness_range,
            LOUDNESS_RANGE_MIN,
            LOUDNESS_RANGE_MAX,
        )?;
        validate_optional_loudness(
            "MaxTruePeakLevel",
            self.max_true_peak_level,
            MAX_TRUE_PEAK_MIN,
            MAX_TRUE_PEAK_MAX,
        )?;
        validate_optional_loudness(
            "MaxMomentaryLoudnessLevel",
            self.max_momentary_loudness_level,
            MOMENTARY_MIN,
            MOMENTARY_MAX,
        )?;
        validate_optional_loudness(
            "MaxShortTermLoudnessLevel",
            self.max_short_term_loudness_level,
            SHORT_TERM_MIN,
            SHORT_TERM_MAX,
        )?;
        Ok(())
    }

    pub fn to_raw_fields(self) -> [i16; 5] {
        [
            self.loudness_value.unwrap_or(LOUDNESS_UNDEFINED),
            self.loudness_range.unwrap_or(LOUDNESS_UNDEFINED),
            self.max_true_peak_level.unwrap_or(LOUDNESS_UNDEFINED),
            self.max_momentary_loudness_level
                .unwrap_or(LOUDNESS_UNDEFINED),
            self.max_short_term_loudness_level
                .unwrap_or(LOUDNESS_UNDEFINED),
        ]
    }

    pub fn format_hundredths(raw: i16) -> String {
        let sign = if raw < 0 { "-" } else { "" };
        let abs = i32::from(raw).unsigned_abs();
        format!("{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub line_number: usize,
    pub fields: BTreeMap<String, String>,
    pub raw_line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodingHistory {
    pub entries: Vec<CodingHistoryEntry>,
    pub keys_seen: BTreeSet<String>,
}

impl CodingHistory {
    pub fn parse(raw: &[u8]) -> Result<Self, BwfBextError> {
        let trimmed = trim_trailing_nuls(raw);
        if trimmed.len() > MAX_CODING_HISTORY_LEN {
            return Err(BwfBextError::CodingHistoryTooLong {
                actual: trimmed.len(),
                max: MAX_CODING_HISTORY_LEN,
            });
        }
        if trimmed.is_empty() {
            return Ok(Self::default());
        }
        for (idx, byte) in trimmed.iter().enumerate() {
            if *byte > 0x7F {
                return Err(BwfBextError::NonAsciiField {
                    field: "CodingHistory",
                    byte_index: idx,
                    byte_value: *byte,
                });
            }
            if *byte < 0x20 && *byte != b'\r' && *byte != b'\n' && *byte != b'\t' {
                return Err(BwfBextError::ControlCharInField {
                    field: "CodingHistory",
                    byte_index: idx,
                    byte_value: *byte,
                });
            }
        }
        let text = String::from_utf8_lossy(trimmed);
        let mut entries = Vec::new();
        let mut keys_seen = BTreeSet::new();
        for (zero_idx, line) in text.split('\n').enumerate() {
            let line_number = zero_idx + 1;
            let cleaned = line.strip_suffix('\r').unwrap_or(line).trim();
            if cleaned.is_empty() {
                continue;
            }
            let mut fields = BTreeMap::new();
            for part in cleaned.split(',') {
                let token = part.trim();
                if token.is_empty() {
                    continue;
                }
                let Some((key, value)) = token.split_once('=') else {
                    return Err(BwfBextError::InvalidCodingHistoryLine {
                        line_number,
                        detail: format!("缺少 '=' 键值分隔符：{token}"),
                    });
                };
                let k = key.trim();
                let v = value.trim();
                if k.is_empty() {
                    return Err(BwfBextError::InvalidCodingHistoryLine {
                        line_number,
                        detail: "存在空键名".to_string(),
                    });
                }
                if !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    return Err(BwfBextError::InvalidCodingHistoryLine {
                        line_number,
                        detail: format!("键名包含非法字符：{k}"),
                    });
                }
                if fields.insert(k.to_string(), v.to_string()).is_some() {
                    return Err(BwfBextError::InvalidCodingHistoryLine {
                        line_number,
                        detail: format!("同一行内存在重复键：{k}"),
                    });
                }
                keys_seen.insert(k.to_string());
            }
            if fields.is_empty() {
                return Err(BwfBextError::InvalidCodingHistoryLine {
                    line_number,
                    detail: "未解析出任何有效键值项".to_string(),
                });
            }
            entries.push(CodingHistoryEntry {
                line_number,
                fields,
                raw_line: cleaned.to_string(),
            });
        }
        Ok(Self { entries, keys_seen })
    }

    pub fn serialize_crlf(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            out.push_str(&entry.raw_line);
            out.push_str("\r\n");
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: OriginationDate,
    pub origination_time: OriginationTime,
    pub time_reference: TimeReference,
    pub version: BextVersion,
    pub umid: SmpteUmid,
    pub loudness: LoudnessMetrics,
    pub coding_history: CodingHistory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextValidationOptions {
    pub strict_reserved_zero: bool,
    pub require_non_empty_originator: bool,
    pub require_umid_in_v1_plus: bool,
}

impl Default for BextValidationOptions {
    fn default() -> Self {
        Self {
            strict_reserved_zero: true,
            require_non_empty_originator: false,
            require_umid_in_v1_plus: false,
        }
    }
}

impl BextChunk {
    pub fn parse(raw: &[u8], options: &BextValidationOptions) -> Result<Self, BwfBextError> {
        if raw.len() < BEXT_HEADER_LEN {
            return Err(BwfBextError::ChunkTooShort {
                actual: raw.len(),
                expected_min: BEXT_HEADER_LEN,
            });
        }
        let description = parse_fixed_ascii("Description", &raw[0..256])?;
        let originator = parse_fixed_ascii("Originator", &raw[256..288])?;
        let originator_reference = parse_fixed_ascii("OriginatorReference", &raw[288..320])?;
        let date_str = parse_fixed_ascii("OriginationDate", &raw[320..330])?;
        let time_str = parse_fixed_ascii("OriginationTime", &raw[330..338])?;
        let origination_date = OriginationDate::parse(&date_str)?;
        let origination_time = OriginationTime::parse(&time_str)?;

        let time_ref_low = read_u32_le(&raw[338..342]);
        let time_ref_high = read_u32_le(&raw[342..346]);
        let time_reference = TimeReference::from_parts(time_ref_low, time_ref_high);

        let version = BextVersion::from_u16(read_u16_le(&raw[346..348]))?;
        let umid = SmpteUmid::from_bytes(&raw[348..412])?;

        let raw_loudness_value = read_i16_le(&raw[412..414]);
        let raw_loudness_range = read_i16_le(&raw[414..416]);
        let raw_max_true_peak = read_i16_le(&raw[416..418]);
        let raw_max_momentary = read_i16_le(&raw[418..420]);
        let raw_max_short_term = read_i16_le(&raw[420..422]);

        let loudness = if version.supports_loudness() {
            LoudnessMetrics::from_raw_fields(
                raw_loudness_value,
                raw_loudness_range,
                raw_max_true_peak,
                raw_max_momentary,
                raw_max_short_term,
            )?
        } else {
            let raw_slice = &raw[412..422];
            if raw_slice.iter().any(|b| *b != 0) {
                let is_all_undefined = [
                    raw_loudness_value,
                    raw_loudness_range,
                    raw_max_true_peak,
                    raw_max_momentary,
                    raw_max_short_term,
                ]
                .iter()
                .all(|v| *v == LOUDNESS_UNDEFINED);
                if !is_all_undefined {
                    return Err(BwfBextError::LoudnessNotAllowedBeforeV2 {
                        version: version.as_u16(),
                    });
                }
            }
            LoudnessMetrics::default()
        };

        if options.strict_reserved_zero {
            let reserved = &raw[422..602];
            for (idx, byte) in reserved.iter().enumerate() {
                if *byte != 0 {
                    return Err(BwfBextError::ReservedBytesNonZero {
                        first_offset: 422 + idx,
                        value: *byte,
                    });
                }
            }
        }

        let coding_history = CodingHistory::parse(&raw[BEXT_HEADER_LEN..])?;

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
        chunk.validate(options)?;
        Ok(chunk)
    }

    pub fn validate(&self, options: &BextValidationOptions) -> Result<(), BwfBextError> {
        validate_ascii_str("Description", &self.description, DESCRIPTION_LEN)?;
        validate_ascii_str("Originator", &self.originator, ORIGINATOR_LEN)?;
        validate_ascii_str(
            "OriginatorReference",
            &self.originator_reference,
            ORIGINATOR_REF_LEN,
        )?;
        if options.require_non_empty_originator && self.originator.trim().is_empty() {
            return Err(BwfBextError::MissingRequiredField {
                field: "Originator",
            });
        }
        self.umid.validate_structure()?;
        if !self.version.supports_umid() && !self.umid.is_zero() {
            return Err(BwfBextError::UmidNotAllowedInV0);
        }
        if options.require_umid_in_v1_plus && self.version.supports_umid() && self.umid.is_zero() {
            return Err(BwfBextError::MissingRequiredField { field: "UMID" });
        }
        if !self.version.supports_loudness() && !self.loudness.is_empty() {
            return Err(BwfBextError::LoudnessNotAllowedBeforeV2 {
                version: self.version.as_u16(),
            });
        }
        self.loudness.validate()?;
        Ok(())
    }

    pub fn encode(&self, options: &BextValidationOptions) -> Result<Vec<u8>, BwfBextError> {
        self.validate(options)?;
        let history_text = self.coding_history.serialize_crlf();
        if history_text.len() > MAX_CODING_HISTORY_LEN {
            return Err(BwfBextError::CodingHistoryTooLong {
                actual: history_text.len(),
                max: MAX_CODING_HISTORY_LEN,
            });
        }
        let mut out = Vec::with_capacity(BEXT_HEADER_LEN + history_text.len());
        write_fixed_ascii(&mut out, &self.description, DESCRIPTION_LEN);
        write_fixed_ascii(&mut out, &self.originator, ORIGINATOR_LEN);
        write_fixed_ascii(&mut out, &self.originator_reference, ORIGINATOR_REF_LEN);
        write_fixed_ascii(
            &mut out,
            &self.origination_date.format_ascii(),
            ORIGINATION_DATE_LEN,
        );
        write_fixed_ascii(
            &mut out,
            &self.origination_time.format_ascii(),
            ORIGINATION_TIME_LEN,
        );
        out.extend_from_slice(&self.time_reference.low.to_le_bytes());
        out.extend_from_slice(&self.time_reference.high.to_le_bytes());
        out.extend_from_slice(&self.version.as_u16().to_le_bytes());
        out.extend_from_slice(self.umid.as_bytes());
        if self.version.supports_loudness() {
            for value in self.loudness.to_raw_fields() {
                out.extend_from_slice(&value.to_le_bytes());
            }
        } else {
            out.extend_from_slice(&[0u8; 10]);
        }
        out.extend_from_slice(&[0u8; RESERVED_LEN]);
        out.extend_from_slice(history_text.as_bytes());
        Ok(out)
    }

    pub fn export_snapshot(&self) -> BwfBextSnapshot {
        let mut fields = BTreeMap::new();
        fields.insert("version".to_string(), self.version.as_u16().to_string());
        fields.insert("description".to_string(), self.description.clone());
        fields.insert("originator".to_string(), self.originator.clone());
        fields.insert(
            "originator_reference".to_string(),
            self.originator_reference.clone(),
        );
        fields.insert(
            "origination_date".to_string(),
            self.origination_date.format_ascii(),
        );
        fields.insert(
            "origination_time".to_string(),
            self.origination_time.format_ascii(),
        );
        fields.insert(
            "time_reference_samples".to_string(),
            self.time_reference.as_samples().to_string(),
        );
        fields.insert(
            "time_reference_low".to_string(),
            self.time_reference.low.to_string(),
        );
        fields.insert(
            "time_reference_high".to_string(),
            self.time_reference.high.to_string(),
        );
        fields.insert(
            "umid_present".to_string(),
            (!self.umid.is_zero()).to_string(),
        );
        fields.insert(
            "umid_extended".to_string(),
            self.umid.has_extended_source_pack().to_string(),
        );
        fields.insert("umid_hex".to_string(), self.umid.to_hex_upper());
        if let Some(v) = self.loudness.loudness_value {
            fields.insert(
                "loudness_value_lufs".to_string(),
                LoudnessMetrics::format_hundredths(v),
            );
        }
        if let Some(v) = self.loudness.loudness_range {
            fields.insert(
                "loudness_range_lu".to_string(),
                LoudnessMetrics::format_hundredths(v),
            );
        }
        if let Some(v) = self.loudness.max_true_peak_level {
            fields.insert(
                "max_true_peak_dbtp".to_string(),
                LoudnessMetrics::format_hundredths(v),
            );
        }
        if let Some(v) = self.loudness.max_momentary_loudness_level {
            fields.insert(
                "max_momentary_lufs".to_string(),
                LoudnessMetrics::format_hundredths(v),
            );
        }
        if let Some(v) = self.loudness.max_short_term_loudness_level {
            fields.insert(
                "max_short_term_lufs".to_string(),
                LoudnessMetrics::format_hundredths(v),
            );
        }
        fields.insert(
            "coding_history_entries".to_string(),
            self.coding_history.entries.len().to_string(),
        );
        BwfBextSnapshot {
            fields,
            coding_history_keys: self.coding_history.keys_seen.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfBextSnapshot {
    pub fields: BTreeMap<String, String>,
    pub coding_history_keys: BTreeSet<String>,
}

impl BwfBextSnapshot {
    pub fn to_kv_report(&self) -> String {
        let mut lines = Vec::with_capacity(self.fields.len() + 1);
        for (key, value) in &self.fields {
            lines.push(format!("{key}={value}"));
        }
        let keys_joined = self
            .coding_history_keys
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!("coding_history_keys={keys_joined}"));
        lines.join("\n")
    }
}

fn parse_digits(slice: &[u8]) -> Option<u32> {
    let mut acc = 0u32;
    for byte in slice {
        if !byte.is_ascii_digit() {
            return None;
        }
        acc = acc * 10 + u32::from(byte - b'0');
    }
    Some(acc)
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn trim_trailing_nuls(raw: &[u8]) -> &[u8] {
    let mut end = raw.len();
    while end > 0 && raw[end - 1] == 0 {
        end -= 1;
    }
    &raw[..end]
}

fn parse_fixed_ascii(field: &'static str, raw: &[u8]) -> Result<String, BwfBextError> {
    let trimmed = trim_trailing_nuls(raw);
    for (idx, byte) in trimmed.iter().enumerate() {
        if *byte > 0x7F {
            return Err(BwfBextError::NonAsciiField {
                field,
                byte_index: idx,
                byte_value: *byte,
            });
        }
        if *byte < 0x20 || *byte == 0x7F {
            return Err(BwfBextError::ControlCharInField {
                field,
                byte_index: idx,
                byte_value: *byte,
            });
        }
    }
    Ok(String::from_utf8_lossy(trimmed).into_owned())
}

fn validate_ascii_str(
    field: &'static str,
    value: &str,
    max_len: usize,
) -> Result<(), BwfBextError> {
    let bytes = value.as_bytes();
    if bytes.len() > max_len {
        return Err(BwfBextError::FieldTooLong {
            field,
            actual: bytes.len(),
            max: max_len,
        });
    }
    for (idx, byte) in bytes.iter().enumerate() {
        if *byte > 0x7F {
            return Err(BwfBextError::NonAsciiField {
                field,
                byte_index: idx,
                byte_value: *byte,
            });
        }
        if *byte < 0x20 || *byte == 0x7F {
            return Err(BwfBextError::ControlCharInField {
                field,
                byte_index: idx,
                byte_value: *byte,
            });
        }
    }
    Ok(())
}

fn write_fixed_ascii(out: &mut Vec<u8>, value: &str, width: usize) {
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(width);
    out.extend_from_slice(&bytes[..copy_len]);
    for _ in copy_len..width {
        out.push(0);
    }
}

fn read_u16_le(slice: &[u8]) -> u16 {
    u16::from_le_bytes([slice[0], slice[1]])
}

fn read_i16_le(slice: &[u8]) -> i16 {
    i16::from_le_bytes([slice[0], slice[1]])
}

fn read_u32_le(slice: &[u8]) -> u32 {
    u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
}

fn decode_loudness_field(
    field: &'static str,
    raw: i16,
    min_val: i16,
    max_val: i16,
) -> Result<Option<i16>, BwfBextError> {
    if raw == LOUDNESS_UNDEFINED {
        return Ok(None);
    }
    if raw < min_val || raw > max_val {
        return Err(BwfBextError::LoudnessOutOfRange {
            field,
            raw_hundredths: raw,
            min_hundredths: min_val,
            max_hundredths: max_val,
        });
    }
    Ok(Some(raw))
}

fn validate_optional_loudness(
    field: &'static str,
    val: Option<i16>,
    min_val: i16,
    max_val: i16,
) -> Result<(), BwfBextError> {
    if let Some(raw) = val {
        let _ = decode_loudness_field(field, raw, min_val, max_val)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
