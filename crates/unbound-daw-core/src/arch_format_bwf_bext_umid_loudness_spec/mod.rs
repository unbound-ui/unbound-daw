use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const BEXT_MIN_FIXED_SIZE: usize = 602;
const BEXT_DESCRIPTION_LEN: usize = 256;
const BEXT_ORIGINATOR_LEN: usize = 32;
const BEXT_ORIGINATOR_REF_LEN: usize = 32;
const BEXT_DATE_LEN: usize = 10;
const BEXT_TIME_LEN: usize = 8;
const BEXT_UMID_LEN: usize = 64;
const BEXT_UMID_BASIC_LEN: usize = 32;
const BEXT_RESERVED_LEN: usize = 180;
const LOUDNESS_UNDEFINED: i16 = 0x7FFF;
const LOUDNESS_MIN_LUFS_C: i16 = -7000;
const LOUDNESS_MAX_LUFS_C: i16 = 0;
const LOUDNESS_MIN_RANGE_C: i16 = 0;
const LOUDNESS_MAX_RANGE_C: i16 = 6000;
const TRUE_PEAK_MIN_C: i16 = -9000;
const TRUE_PEAK_MAX_C: i16 = 1200;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_TIME_REF_SECONDS: u64 = 86_400 * 365;
const SMPTE_UL_PREFIX: [u8; 4] = [0x06, 0x0A, 0x2B, 0x34];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfSpecError {
    DataTooShort {
        actual: usize,
        expected: usize,
    },
    UnsupportedVersion(u16),
    InvalidAsciiField {
        field: &'static str,
        byte: u8,
        offset: usize,
    },
    FieldTooLong {
        field: &'static str,
        actual: usize,
        max: usize,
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
    InvalidUmidLength(usize),
    InvalidUmidPrefix,
    PartialExtendedUmid,
    LoudnessNotAllowedInVersion {
        version: u16,
    },
    LoudnessOutOfRange {
        field: &'static str,
        value_c: i16,
        min_c: i16,
        max_c: i16,
    },
    ReservedNotZero {
        nonzero_bytes: usize,
    },
    InvalidSampleRate(u32),
    TimeReferenceOverflow {
        samples: u64,
        sample_rate_hz: u32,
    },
    DuplicateRegistryKey(String),
    DuplicateUmid {
        key: String,
        existing_hex: String,
    },
    InvalidCodingHistory(String),
}

impl fmt::Display for BwfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataTooShort { actual, expected } => {
                write!(
                    f,
                    "bext 块长度不足：当前 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::UnsupportedVersion(v) => {
                write!(f, "不支持的 BWF bext 版本号：{v}（仅支持 0、1 或 2）")
            }
            Self::InvalidAsciiField {
                field,
                byte,
                offset,
            } => {
                write!(
                    f,
                    "字段 {field} 在偏移 {offset} 处包含非 ASCII 字符：0x{byte:02X}"
                )
            }
            Self::FieldTooLong { field, actual, max } => {
                write!(
                    f,
                    "字段 {field} 超出最大长度：当前 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::InvalidDateFormat(s) => {
                write!(f, "创建日期格式无效：{s}，应为 YYYY-MM-DD")
            }
            Self::InvalidDateValue { year, month, day } => {
                write!(f, "创建日期取值无效：{year:04}-{month:02}-{day:02}")
            }
            Self::InvalidTimeFormat(s) => {
                write!(f, "创建时间格式无效：{s}，应为 HH:MM:SS")
            }
            Self::InvalidTimeValue {
                hour,
                minute,
                second,
            } => {
                write!(f, "创建时间取值无效：{hour:02}:{minute:02}:{second:02}")
            }
            Self::InvalidUmidLength(len) => {
                write!(f, "SMPTE UMID 长度无效：当前 {len} 字节，必须为 64 字节")
            }
            Self::InvalidUmidPrefix => {
                write!(f, "SMPTE UMID 通用标签前缀无效，应以 06-0A-2B-34 开头")
            }
            Self::PartialExtendedUmid => {
                write!(
                    f,
                    "SMPTE UMID 扩展区（第 32..64 字节）存在数据，但基础区（第 0..32 字节）为空"
                )
            }
            Self::LoudnessNotAllowedInVersion { version } => {
                write!(
                    f,
                    "BWF 版本 {version} 不支持携带 EBU R128 响度元数据（需要版本 2）"
                )
            }
            Self::LoudnessOutOfRange {
                field,
                value_c,
                min_c,
                max_c,
            } => {
                write!(
                    f,
                    "响度字段 {field} 超出有效范围：{value_c}（允许范围 {min_c}..={max_c}）"
                )
            }
            Self::ReservedNotZero { nonzero_bytes } => {
                write!(
                    f,
                    "bext 保留区必须全为零，检测到 {nonzero_bytes} 个非零字节"
                )
            }
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::TimeReferenceOverflow {
                samples,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "时间参考采样数 {samples} 在 {sample_rate_hz} Hz 下超出允许上限"
                )
            }
            Self::DuplicateRegistryKey(key) => {
                write!(f, "bext 注册表已存在重复键名：{key}")
            }
            Self::DuplicateUmid { key, existing_hex } => {
                write!(
                    f,
                    "检测到重复 SMPTE UMID：键 {key} 与已注册标识 {existing_hex} 冲突"
                )
            }
            Self::InvalidCodingHistory(reason) => {
                write!(f, "编码历史字段无效：{reason}")
            }
        }
    }
}

impl Error for BwfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn from_u16(value: u16) -> Result<Self, BwfSpecError> {
        match value {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BwfSpecError::UnsupportedVersion(other)),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteUmidKind {
    Empty,
    Basic32,
    Extended64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteUmid {
    bytes: [u8; BEXT_UMID_LEN],
}

impl SmpteUmid {
    pub fn empty() -> Self {
        Self {
            bytes: [0u8; BEXT_UMID_LEN],
        }
    }

    pub fn from_bytes(raw: &[u8]) -> Result<Self, BwfSpecError> {
        if raw.len() != BEXT_UMID_LEN {
            return Err(BwfSpecError::InvalidUmidLength(raw.len()));
        }
        let mut bytes = [0u8; BEXT_UMID_LEN];
        bytes.copy_from_slice(raw);
        Ok(Self { bytes })
    }

    pub fn as_bytes(&self) -> &[u8; BEXT_UMID_LEN] {
        &self.bytes
    }

    pub fn is_zero(&self) -> bool {
        self.bytes.iter().all(|&b| b == 0)
    }

    pub fn has_smpte_universal_label(&self) -> bool {
        self.bytes[..4] == SMPTE_UL_PREFIX
    }

    pub fn kind(&self) -> SmpteUmidKind {
        let basic_empty = self.bytes[..BEXT_UMID_BASIC_LEN].iter().all(|&b| b == 0);
        let ext_empty = self.bytes[BEXT_UMID_BASIC_LEN..].iter().all(|&b| b == 0);
        if basic_empty && ext_empty {
            SmpteUmidKind::Empty
        } else if ext_empty {
            SmpteUmidKind::Basic32
        } else {
            SmpteUmidKind::Extended64
        }
    }

    pub fn validate(&self) -> Result<SmpteUmidKind, BwfSpecError> {
        let basic_empty = self.bytes[..BEXT_UMID_BASIC_LEN].iter().all(|&b| b == 0);
        let ext_empty = self.bytes[BEXT_UMID_BASIC_LEN..].iter().all(|&b| b == 0);
        if basic_empty && !ext_empty {
            return Err(BwfSpecError::PartialExtendedUmid);
        }
        let kind = self.kind();
        if kind != SmpteUmidKind::Empty && !self.has_smpte_universal_label() {
            return Err(BwfSpecError::InvalidUmidPrefix);
        }
        Ok(kind)
    }

    pub fn hex_string(&self) -> String {
        let mut out = String::with_capacity(BEXT_UMID_LEN * 2);
        for b in self.bytes {
            let hi = hex_digit(b >> 4);
            let lo = hex_digit(b & 0x0F);
            out.push(hi);
            out.push(lo);
        }
        out
    }
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EbuR128Loudness {
    pub loudness_value_c: Option<i16>,
    pub loudness_range_c: Option<i16>,
    pub max_true_peak_c: Option<i16>,
    pub max_momentary_c: Option<i16>,
    pub max_short_term_c: Option<i16>,
}

impl EbuR128Loudness {
    pub fn undefined() -> Self {
        Self::default()
    }

    pub fn from_raw_fields(
        loudness_value: i16,
        loudness_range: i16,
        max_true_peak: i16,
        max_momentary: i16,
        max_short_term: i16,
    ) -> Self {
        Self {
            loudness_value_c: decode_loudness_field(loudness_value),
            loudness_range_c: decode_loudness_field(loudness_range),
            max_true_peak_c: decode_loudness_field(max_true_peak),
            max_momentary_c: decode_loudness_field(max_momentary),
            max_short_term_c: decode_loudness_field(max_short_term),
        }
    }

    pub fn to_raw_fields(self) -> [i16; 5] {
        [
            encode_loudness_field(self.loudness_value_c),
            encode_loudness_field(self.loudness_range_c),
            encode_loudness_field(self.max_true_peak_c),
            encode_loudness_field(self.max_momentary_c),
            encode_loudness_field(self.max_short_term_c),
        ]
    }

    pub fn defined_count(self) -> usize {
        let mut count = 0usize;
        if self.loudness_value_c.is_some() {
            count += 1;
        }
        if self.loudness_range_c.is_some() {
            count += 1;
        }
        if self.max_true_peak_c.is_some() {
            count += 1;
        }
        if self.max_momentary_c.is_some() {
            count += 1;
        }
        if self.max_short_term_c.is_some() {
            count += 1;
        }
        count
    }

    pub fn validate_for_version(self, version: BextVersion) -> Result<(), BwfSpecError> {
        if !version.supports_loudness() && self.defined_count() > 0 {
            return Err(BwfSpecError::LoudnessNotAllowedInVersion {
                version: version.as_u16(),
            });
        }
        if let Some(v) = self.loudness_value_c {
            check_i16_range(
                "loudness_value",
                v,
                LOUDNESS_MIN_LUFS_C,
                LOUDNESS_MAX_LUFS_C,
            )?;
        }
        if let Some(v) = self.loudness_range_c {
            check_i16_range(
                "loudness_range",
                v,
                LOUDNESS_MIN_RANGE_C,
                LOUDNESS_MAX_RANGE_C,
            )?;
        }
        if let Some(v) = self.max_true_peak_c {
            check_i16_range("max_true_peak_level", v, TRUE_PEAK_MIN_C, TRUE_PEAK_MAX_C)?;
        }
        if let Some(v) = self.max_momentary_c {
            check_i16_range(
                "max_momentary_loudness",
                v,
                LOUDNESS_MIN_LUFS_C,
                LOUDNESS_MAX_LUFS_C,
            )?;
        }
        if let Some(v) = self.max_short_term_c {
            check_i16_range(
                "max_short_term_loudness",
                v,
                LOUDNESS_MIN_LUFS_C,
                LOUDNESS_MAX_LUFS_C,
            )?;
        }
        Ok(())
    }

    pub fn check_compliance(self, profile: LoudnessComplianceProfile) -> LoudnessComplianceReport {
        let (target_lufs_c, tolerance_c, max_true_peak_c, max_lra_c) = profile.thresholds();
        let mut violations = Vec::new();
        let delta_c = self.loudness_value_c.map(|v| v - target_lufs_c);

        match self.loudness_value_c {
            Some(v) => {
                let diff = (v - target_lufs_c).abs();
                if diff > tolerance_c {
                    violations.push(format!(
                        "综合响度 {v} 偏离目标 {target_lufs_c} 超过容差 ±{tolerance_c}"
                    ));
                }
            }
            None => violations.push(String::from("缺少综合响度 loudness_value 字段")),
        }

        if let Some(tp) = self.max_true_peak_c {
            if tp > max_true_peak_c {
                violations.push(format!("最大真峰值 {tp} 超过上限 {max_true_peak_c}"));
            }
        } else {
            violations.push(String::from("缺少最大真峰值 max_true_peak_level 字段"));
        }

        if let Some(lra) = self.loudness_range_c
            && lra > max_lra_c
        {
            violations.push(format!("响度范围 {lra} 超过上限 {max_lra_c}"));
        }

        LoudnessComplianceReport {
            is_compliant: violations.is_empty(),
            violations,
            measured_lufs_c: self.loudness_value_c,
            target_lufs_c,
            delta_c,
        }
    }
}

fn decode_loudness_field(raw: i16) -> Option<i16> {
    if raw == LOUDNESS_UNDEFINED {
        None
    } else {
        Some(raw)
    }
}

fn encode_loudness_field(value: Option<i16>) -> i16 {
    value.unwrap_or(LOUDNESS_UNDEFINED)
}

fn check_i16_range(
    field: &'static str,
    value_c: i16,
    min_c: i16,
    max_c: i16,
) -> Result<(), BwfSpecError> {
    if value_c < min_c || value_c > max_c {
        Err(BwfSpecError::LoudnessOutOfRange {
            field,
            value_c,
            min_c,
            max_c,
        })
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessComplianceProfile {
    EbuR128Broadcast,
    StreamingStandard,
    Custom {
        target_lufs_c: i16,
        tolerance_c: i16,
        max_true_peak_c: i16,
        max_lra_c: i16,
    },
}

impl LoudnessComplianceProfile {
    pub fn thresholds(self) -> (i16, i16, i16, i16) {
        match self {
            Self::EbuR128Broadcast => (-2300, 100, -100, 2000),
            Self::StreamingStandard => (-1400, 150, -100, 1800),
            Self::Custom {
                target_lufs_c,
                tolerance_c,
                max_true_peak_c,
                max_lra_c,
            } => (target_lufs_c, tolerance_c, max_true_peak_c, max_lra_c),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoudnessComplianceReport {
    pub is_compliant: bool,
    pub violations: Vec<String>,
    pub measured_lufs_c: Option<i16>,
    pub target_lufs_c: i16,
    pub delta_c: Option<i16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeReference {
    pub low: u32,
    pub high: u32,
}

impl TimeReference {
    pub fn from_u64(samples: u64) -> Self {
        Self {
            low: (samples & 0xFFFF_FFFF) as u32,
            high: (samples >> 32) as u32,
        }
    }

    pub fn as_u64(self) -> u64 {
        (u64::from(self.high) << 32) | u64::from(self.low)
    }

    pub fn validate_for_sample_rate(self, sample_rate_hz: u32) -> Result<f64, BwfSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(BwfSpecError::InvalidSampleRate(sample_rate_hz));
        }
        let samples = self.as_u64();
        let max_samples = MAX_TIME_REF_SECONDS.saturating_mul(u64::from(sample_rate_hz));
        if samples > max_samples {
            return Err(BwfSpecError::TimeReferenceOverflow {
                samples,
                sample_rate_hz,
            });
        }
        Ok(samples as f64 / f64::from(sample_rate_hz))
    }

    pub fn to_seconds(self, sample_rate_hz: u32) -> Result<f64, BwfSpecError> {
        self.validate_for_sample_rate(sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BextDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl BextDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BwfSpecError> {
        if !(1900..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(BwfSpecError::InvalidDateValue { year, month, day });
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return Err(BwfSpecError::InvalidDateValue { year, month, day });
        }
        Ok(Self { year, month, day })
    }

    pub fn parse_ascii(raw: &[u8]) -> Result<Self, BwfSpecError> {
        let s = std::str::from_utf8(raw).map_err(|_| {
            BwfSpecError::InvalidDateFormat(String::from_utf8_lossy(raw).into_owned())
        })?;
        let trimmed = s.trim_end_matches(['\0', ' ']);
        if trimmed.len() != BEXT_DATE_LEN {
            return Err(BwfSpecError::InvalidDateFormat(trimmed.to_owned()));
        }
        let bytes = trimmed.as_bytes();
        if bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BwfSpecError::InvalidDateFormat(trimmed.to_owned()));
        }
        let year: u16 = trimmed[0..4]
            .parse()
            .map_err(|_| BwfSpecError::InvalidDateFormat(trimmed.to_owned()))?;
        let month: u8 = trimmed[5..7]
            .parse()
            .map_err(|_| BwfSpecError::InvalidDateFormat(trimmed.to_owned()))?;
        let day: u8 = trimmed[8..10]
            .parse()
            .map_err(|_| BwfSpecError::InvalidDateFormat(trimmed.to_owned()))?;
        Self::new(year, month, day)
    }

    pub fn format_ascii(self) -> [u8; BEXT_DATE_LEN] {
        let s = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let mut out = [b' '; BEXT_DATE_LEN];
        let src = s.as_bytes();
        let copy_len = src.len().min(BEXT_DATE_LEN);
        out[..copy_len].copy_from_slice(&src[..copy_len]);
        out
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BextTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl BextTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, BwfSpecError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BwfSpecError::InvalidTimeValue {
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

    pub fn parse_ascii(raw: &[u8]) -> Result<Self, BwfSpecError> {
        let s = std::str::from_utf8(raw).map_err(|_| {
            BwfSpecError::InvalidTimeFormat(String::from_utf8_lossy(raw).into_owned())
        })?;
        let trimmed = s.trim_end_matches(['\0', ' ']);
        if trimmed.len() != BEXT_TIME_LEN {
            return Err(BwfSpecError::InvalidTimeFormat(trimmed.to_owned()));
        }
        let bytes = trimmed.as_bytes();
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(BwfSpecError::InvalidTimeFormat(trimmed.to_owned()));
        }
        let hour: u8 = trimmed[0..2]
            .parse()
            .map_err(|_| BwfSpecError::InvalidTimeFormat(trimmed.to_owned()))?;
        let minute: u8 = trimmed[3..5]
            .parse()
            .map_err(|_| BwfSpecError::InvalidTimeFormat(trimmed.to_owned()))?;
        let second: u8 = trimmed[6..8]
            .parse()
            .map_err(|_| BwfSpecError::InvalidTimeFormat(trimmed.to_owned()))?;
        Self::new(hour, minute, second)
    }

    pub fn format_ascii(self) -> [u8; BEXT_TIME_LEN] {
        let s = format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second);
        let mut out = [b' '; BEXT_TIME_LEN];
        let src = s.as_bytes();
        let copy_len = src.len().min(BEXT_TIME_LEN);
        out[..copy_len].copy_from_slice(&src[..copy_len]);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunkSpec {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: BextDate,
    pub origination_time: BextTime,
    pub time_reference: TimeReference,
    pub version: BextVersion,
    pub umid: SmpteUmid,
    pub loudness: EbuR128Loudness,
    pub reserved_nonzero_count: usize,
    pub coding_history: String,
}

impl BextChunkSpec {
    pub fn parse_bytes(data: &[u8]) -> Result<Self, BwfSpecError> {
        if data.len() < BEXT_MIN_FIXED_SIZE {
            return Err(BwfSpecError::DataTooShort {
                actual: data.len(),
                expected: BEXT_MIN_FIXED_SIZE,
            });
        }

        let description = decode_ascii_field("description", &data[0..256])?;
        let originator = decode_ascii_field("originator", &data[256..288])?;
        let originator_reference = decode_ascii_field("originator_reference", &data[288..320])?;
        let origination_date = BextDate::parse_ascii(&data[320..330])?;
        let origination_time = BextTime::parse_ascii(&data[330..338])?;
        let time_low = read_u32_le(&data[338..342]);
        let time_high = read_u32_le(&data[342..346]);
        let version = BextVersion::from_u16(read_u16_le(&data[346..348]))?;
        let umid = SmpteUmid::from_bytes(&data[348..412])?;
        let loudness = EbuR128Loudness::from_raw_fields(
            read_i16_le(&data[412..414]),
            read_i16_le(&data[414..416]),
            read_i16_le(&data[416..418]),
            read_i16_le(&data[418..420]),
            read_i16_le(&data[420..422]),
        );
        let reserved_nonzero_count = data[422..602].iter().filter(|&&b| b != 0).count();
        let coding_history = decode_coding_history(&data[602..])?;

        Ok(Self {
            description,
            originator,
            originator_reference,
            origination_date,
            origination_time,
            time_reference: TimeReference {
                low: time_low,
                high: time_high,
            },
            version,
            umid,
            loudness,
            reserved_nonzero_count,
            coding_history,
        })
    }

    pub fn encode_bytes(&self) -> Result<Vec<u8>, BwfSpecError> {
        let mut out = Vec::with_capacity(BEXT_MIN_FIXED_SIZE + self.coding_history.len());
        write_ascii_field(
            &mut out,
            "description",
            &self.description,
            BEXT_DESCRIPTION_LEN,
        )?;
        write_ascii_field(
            &mut out,
            "originator",
            &self.originator,
            BEXT_ORIGINATOR_LEN,
        )?;
        write_ascii_field(
            &mut out,
            "originator_reference",
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        )?;
        out.extend_from_slice(&self.origination_date.format_ascii());
        out.extend_from_slice(&self.origination_time.format_ascii());
        out.extend_from_slice(&self.time_reference.low.to_le_bytes());
        out.extend_from_slice(&self.time_reference.high.to_le_bytes());
        out.extend_from_slice(&self.version.as_u16().to_le_bytes());
        out.extend_from_slice(self.umid.as_bytes());
        for raw in self.loudness.to_raw_fields() {
            out.extend_from_slice(&raw.to_le_bytes());
        }
        out.extend_from_slice(&[0u8; BEXT_RESERVED_LEN]);
        if !self.coding_history.is_empty() {
            if !self.coding_history.is_ascii() {
                return Err(BwfSpecError::InvalidCodingHistory(String::from(
                    "编码历史包含非 ASCII 字符",
                )));
            }
            out.extend_from_slice(self.coding_history.as_bytes());
        }
        Ok(out)
    }

    pub fn validate(&self, sample_rate_hz: u32) -> BextValidationReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        let umid_kind = match self.umid.validate() {
            Ok(kind) => kind,
            Err(e) => {
                errors.push(e.to_string());
                self.umid.kind()
            }
        };

        if !self.version.supports_umid() && umid_kind != SmpteUmidKind::Empty {
            warnings.push(format!(
                "BWF 版本 {} 通常不携带 SMPTE UMID（建议升级到版本 1 或 2）",
                self.version.as_u16()
            ));
        }

        if let Err(e) = self.loudness.validate_for_version(self.version) {
            errors.push(e.to_string());
        }

        if self.reserved_nonzero_count > 0 {
            errors.push(
                BwfSpecError::ReservedNotZero {
                    nonzero_bytes: self.reserved_nonzero_count,
                }
                .to_string(),
            );
        }

        if let Err(e) = self.time_reference.validate_for_sample_rate(sample_rate_hz) {
            errors.push(e.to_string());
        }

        if !self.coding_history.is_empty() && !self.coding_history.ends_with("\r\n") {
            warnings.push(String::from("coding_history 建议以 CRLF 结尾"));
        }

        if self.description.trim().is_empty() {
            warnings.push(String::from("description 描述字段为空"));
        }

        BextValidationReport {
            version: self.version,
            umid_kind,
            loudness_defined_fields: self.loudness.defined_count(),
            warnings,
            is_valid: errors.is_empty(),
            errors,
        }
    }

    pub fn validate_strict(&self, sample_rate_hz: u32) -> Result<(), BwfSpecError> {
        let _ = self.umid.validate()?;
        self.loudness.validate_for_version(self.version)?;
        if self.reserved_nonzero_count > 0 {
            return Err(BwfSpecError::ReservedNotZero {
                nonzero_bytes: self.reserved_nonzero_count,
            });
        }
        let _ = self
            .time_reference
            .validate_for_sample_rate(sample_rate_hz)?;
        if !self.coding_history.is_empty() && !self.coding_history.is_ascii() {
            return Err(BwfSpecError::InvalidCodingHistory(String::from(
                "编码历史包含非 ASCII 字符",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextValidationReport {
    pub version: BextVersion,
    pub umid_kind: SmpteUmidKind,
    pub loudness_defined_fields: usize,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub is_valid: bool,
}

#[derive(Debug, Clone, Default)]
pub struct BextSpecRegistry {
    entries: BTreeMap<String, BextChunkSpec>,
    seen_umids: BTreeSet<String>,
}

impl BextSpecRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, key: String, spec: BextChunkSpec) -> Result<(), BwfSpecError> {
        if self.entries.contains_key(&key) {
            return Err(BwfSpecError::DuplicateRegistryKey(key));
        }
        if !spec.umid.is_zero() {
            let hex = spec.umid.hex_string();
            if self.seen_umids.contains(&hex) {
                return Err(BwfSpecError::DuplicateUmid {
                    key,
                    existing_hex: hex,
                });
            }
            self.seen_umids.insert(hex);
        }
        self.entries.insert(key, spec);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&BextChunkSpec> {
        self.entries.get(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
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

fn decode_ascii_field(field: &'static str, slice: &[u8]) -> Result<String, BwfSpecError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let mut out = String::with_capacity(end);
    for (idx, &byte) in slice[..end].iter().enumerate() {
        if !byte.is_ascii() {
            return Err(BwfSpecError::InvalidAsciiField {
                field,
                byte,
                offset: idx,
            });
        }
        out.push(byte as char);
    }
    Ok(out.trim_end_matches(' ').to_owned())
}

fn write_ascii_field(
    out: &mut Vec<u8>,
    field: &'static str,
    value: &str,
    fixed_len: usize,
) -> Result<(), BwfSpecError> {
    let bytes = value.as_bytes();
    if bytes.len() > fixed_len {
        return Err(BwfSpecError::FieldTooLong {
            field,
            actual: bytes.len(),
            max: fixed_len,
        });
    }
    for (idx, &byte) in bytes.iter().enumerate() {
        if !byte.is_ascii() {
            return Err(BwfSpecError::InvalidAsciiField {
                field,
                byte,
                offset: idx,
            });
        }
    }
    out.extend_from_slice(bytes);
    if bytes.len() < fixed_len {
        out.resize(out.len() + (fixed_len - bytes.len()), 0u8);
    }
    Ok(())
}

fn decode_coding_history(slice: &[u8]) -> Result<String, BwfSpecError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let bytes = &slice[..end];
    if bytes.is_empty() {
        return Ok(String::new());
    }
    for &b in bytes {
        if !b.is_ascii() {
            return Err(BwfSpecError::InvalidCodingHistory(format!(
                "包含非 ASCII 字节：0x{b:02X}"
            )));
        }
    }
    let s = std::str::from_utf8(bytes)
        .map_err(|_| BwfSpecError::InvalidCodingHistory(String::from("UTF-8 解码失败")))?;
    Ok(s.to_owned())
}

#[cfg(test)]
mod tests;
