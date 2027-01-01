use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const BEXT_FIXED_HEADER_LEN: usize = 602;
const DESCRIPTION_OFFSET: usize = 0;
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_OFFSET: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_OFFSET: usize = 288;
const ORIGINATOR_REF_LEN: usize = 32;
const DATE_OFFSET: usize = 320;
const DATE_LEN: usize = 10;
const TIME_OFFSET: usize = 330;
const TIME_LEN: usize = 8;
const TIME_REF_OFFSET: usize = 338;
const VERSION_OFFSET: usize = 346;
const UMID_OFFSET: usize = 348;
const UMID_LEN: usize = 64;
const BASIC_UMID_LEN: usize = 32;
const LOUDNESS_OFFSET: usize = 412;
const RESERVED_OFFSET: usize = 422;
const RESERVED_LEN: usize = 180;
const LOUDNESS_UNDEFINED: i16 = 0x7FFF;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const SMPTE_UL_PREFIX: [u8; 8] = [0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01, 0x05];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextUmidError {
    InvalidChunkId {
        found: [u8; 4],
    },
    ChunkTruncated {
        expected: usize,
        actual: usize,
    },
    ChunkSizeMismatch {
        declared: usize,
        available: usize,
    },
    MissingPaddingByte,
    NonZeroPaddingByte {
        value: u8,
    },
    FieldTooLong {
        field: &'static str,
        max_len: usize,
        actual: usize,
    },
    NonAsciiField {
        field: &'static str,
        byte: u8,
    },
    InvalidDateFormat {
        value: String,
    },
    InvalidCalendarDate {
        year: u16,
        month: u8,
        day: u8,
    },
    InvalidTimeFormat {
        value: String,
    },
    InvalidTimeValue {
        hour: u8,
        minute: u8,
        second: u8,
    },
    UnsupportedVersion {
        version: u16,
    },
    UmidDisallowedInV0,
    InvalidUmidUniversalLabel,
    InvalidUmidLengthByte {
        length_byte: u8,
    },
    ZeroMaterialNumber,
    UnexpectedExtendedUmidTrailingBytes,
    InvalidUmidUrnFormat {
        urn: String,
    },
    InvalidSourcePackCountryOrOrg {
        field: &'static str,
    },
    LoudnessDisallowedBeforeV2 {
        version: u16,
    },
    LoudnessOutOfRange {
        field: &'static str,
        raw: i16,
        min: i16,
        max: i16,
    },
    ReservedRegionNotZero {
        offset: usize,
        value: u8,
    },
    InvalidCodingHistoryByte {
        byte: u8,
    },
    InvalidCodingHistoryEntry {
        entry: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
}

impl BextUmidError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChunkId { found } => format!(
                "无效的扩展块标识：期望 bext，实际字节 {:02X} {:02X} {:02X} {:02X}",
                found[0], found[1], found[2], found[3]
            ),
            Self::ChunkTruncated { expected, actual } => {
                format!("扩展块数据被截断：至少需要 {expected} 字节，实际仅 {actual} 字节")
            }
            Self::ChunkSizeMismatch {
                declared,
                available,
            } => format!(
                "扩展块声明长度与可用字节不匹配：声明 {declared} 字节，可用 {available} 字节"
            ),
            Self::MissingPaddingByte => {
                "扩展块载荷为奇数长度，缺少末尾偶数字节对齐补齐字节".to_string()
            }
            Self::NonZeroPaddingByte { value } => {
                format!("扩展块对齐补齐字节必须为零，实际为 0x{value:02X}")
            }
            Self::FieldTooLong {
                field,
                max_len,
                actual,
            } => format!("字段 {field} 超过最大长度：上限 {max_len} 字节，实际 {actual} 字节"),
            Self::NonAsciiField { field, byte } => {
                format!("字段 {field} 包含非可打印 ASCII 字节 0x{byte:02X}")
            }
            Self::InvalidDateFormat { value } => {
                format!("创建日期格式无效：{value}，应为 YYYY-MM-DD")
            }
            Self::InvalidCalendarDate { year, month, day } => {
                format!("创建日期超出有效日历范围：{year:04}-{month:02}-{day:02}")
            }
            Self::InvalidTimeFormat { value } => {
                format!("创建时间格式无效：{value}，应为 HH:MM:SS")
            }
            Self::InvalidTimeValue {
                hour,
                minute,
                second,
            } => format!("创建时间超出有效范围：{hour:02}:{minute:02}:{second:02}"),
            Self::UnsupportedVersion { version } => {
                format!("不支持的 bext 版本号：{version}，仅允许 0、1 或 2")
            }
            Self::UmidDisallowedInV0 => "bext 版本 0 不允许写入非零 UMID 元数据".to_string(),
            Self::InvalidUmidUniversalLabel => {
                "SMPTE UMID 通用标签前缀无效，不符合 ST 330 规范".to_string()
            }
            Self::InvalidUmidLengthByte { length_byte } => {
                format!("SMPTE UMID 长度字节无效：0x{length_byte:02X}，仅允许 0x13 或 0x33")
            }
            Self::ZeroMaterialNumber => "SMPTE UMID 物质编号不得全为零".to_string(),
            Self::UnexpectedExtendedUmidTrailingBytes => {
                "基础 UMID（长度 0x13）的后 32 字节保留区必须全部为零".to_string()
            }
            Self::InvalidUmidUrnFormat { urn } => {
                format!("SMPTE UMID URN 字符串格式无效：{urn}")
            }
            Self::InvalidSourcePackCountryOrOrg { field } => {
                format!("扩展 UMID 源包字段 {field} 包含非法非 ASCII 字符")
            }
            Self::LoudnessDisallowedBeforeV2 { version } => {
                format!("bext 版本 {version} 不允许写入响度元数据字段")
            }
            Self::LoudnessOutOfRange {
                field,
                raw,
                min,
                max,
            } => format!("响度字段 {field} 超出合法范围：实际 {raw}，允许范围 {min}..={max}"),
            Self::ReservedRegionNotZero { offset, value } => {
                format!("保留区字节偏移 {offset} 必须为零，实际为 0x{value:02X}")
            }
            Self::InvalidCodingHistoryByte { byte } => {
                format!("编码历史字段包含非法非 ASCII 字节 0x{byte:02X}")
            }
            Self::InvalidCodingHistoryEntry { entry } => {
                format!("编码历史条目格式无效：{entry}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
        }
    }
}

impl fmt::Display for BextUmidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BextUmidError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn from_u16(value: u16) -> Result<Self, BextUmidError> {
        match value {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BextUmidError::UnsupportedVersion { version: other }),
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UmidMaterialKind {
    Picture,
    Audio,
    Data,
    OtherGroup,
    Unknown(u8),
}

impl UmidMaterialKind {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0x01 | 0x0D => Self::Picture,
            0x02 | 0x0E => Self::Audio,
            0x03 | 0x0F => Self::Data,
            0x04 | 0x10 => Self::OtherGroup,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicUmid {
    pub universal_label: [u8; 12],
    pub instance_number: [u8; 3],
    pub material_number: [u8; 16],
}

impl BasicUmid {
    pub fn new(
        universal_label: [u8; 12],
        instance_number: [u8; 3],
        material_number: [u8; 16],
    ) -> Result<Self, BextUmidError> {
        validate_universal_label(&universal_label)?;
        if material_number.iter().all(|b| *b == 0) {
            return Err(BextUmidError::ZeroMaterialNumber);
        }
        Ok(Self {
            universal_label,
            instance_number,
            material_number,
        })
    }

    pub fn default_audio(instance: u32, material_number: [u8; 16]) -> Result<Self, BextUmidError> {
        let label = [
            0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0F, 0x20,
        ];
        let inst = [
            ((instance >> 16) & 0xFF) as u8,
            ((instance >> 8) & 0xFF) as u8,
            (instance & 0xFF) as u8,
        ];
        Self::new(label, inst, material_number)
    }

    pub fn material_kind(&self) -> UmidMaterialKind {
        UmidMaterialKind::from_byte(self.universal_label[10])
    }

    pub fn instance_value(&self) -> u32 {
        (u32::from(self.instance_number[0]) << 16)
            | (u32::from(self.instance_number[1]) << 8)
            | u32::from(self.instance_number[2])
    }

    pub fn to_bytes(&self) -> [u8; BASIC_UMID_LEN] {
        let mut out = [0u8; BASIC_UMID_LEN];
        out[0..12].copy_from_slice(&self.universal_label);
        out[12] = 0x13;
        out[13..16].copy_from_slice(&self.instance_number);
        out[16..32].copy_from_slice(&self.material_number);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePack {
    pub time_date: [u8; 8],
    pub spatial_coords: [u8; 12],
    pub country: [u8; 4],
    pub organization: [u8; 4],
    pub user: [u8; 4],
}

impl SourcePack {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, BextUmidError> {
        let mut time_date = [0u8; 8];
        let mut spatial_coords = [0u8; 12];
        let mut country = [0u8; 4];
        let mut organization = [0u8; 4];
        let mut user = [0u8; 4];
        time_date.copy_from_slice(&bytes[0..8]);
        spatial_coords.copy_from_slice(&bytes[8..20]);
        country.copy_from_slice(&bytes[20..24]);
        organization.copy_from_slice(&bytes[24..28]);
        user.copy_from_slice(&bytes[28..32]);
        let pack = Self {
            time_date,
            spatial_coords,
            country,
            organization,
            user,
        };
        pack.validate()?;
        Ok(pack)
    }

    pub fn validate(&self) -> Result<(), BextUmidError> {
        validate_source_tag("country", &self.country)?;
        validate_source_tag("organization", &self.organization)?;
        validate_source_tag("user", &self.user)?;
        Ok(())
    }

    pub fn is_populated(&self) -> bool {
        self.time_date.iter().any(|b| *b != 0)
            || self.spatial_coords.iter().any(|b| *b != 0)
            || self.country.iter().any(|b| *b != 0)
            || self.organization.iter().any(|b| *b != 0)
            || self.user.iter().any(|b| *b != 0)
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[0..8].copy_from_slice(&self.time_date);
        out[8..20].copy_from_slice(&self.spatial_coords);
        out[20..24].copy_from_slice(&self.country);
        out[24..28].copy_from_slice(&self.organization);
        out[28..32].copy_from_slice(&self.user);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendedUmid {
    pub basic: BasicUmid,
    pub source_pack: SourcePack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Umid {
    Absent,
    Basic(BasicUmid),
    Extended(ExtendedUmid),
}

impl Umid {
    pub fn from_bytes(bytes: &[u8; UMID_LEN]) -> Result<Self, BextUmidError> {
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::Absent);
        }
        let mut label = [0u8; 12];
        label.copy_from_slice(&bytes[0..12]);
        let length_byte = bytes[12];
        let mut instance_number = [0u8; 3];
        instance_number.copy_from_slice(&bytes[13..16]);
        let mut material_number = [0u8; 16];
        material_number.copy_from_slice(&bytes[16..32]);
        let basic = BasicUmid::new(label, instance_number, material_number)?;
        match length_byte {
            0x13 => {
                if bytes[BASIC_UMID_LEN..UMID_LEN].iter().any(|b| *b != 0) {
                    return Err(BextUmidError::UnexpectedExtendedUmidTrailingBytes);
                }
                Ok(Self::Basic(basic))
            }
            0x33 => {
                let mut tail = [0u8; 32];
                tail.copy_from_slice(&bytes[BASIC_UMID_LEN..UMID_LEN]);
                let source_pack = SourcePack::from_bytes(&tail)?;
                Ok(Self::Extended(ExtendedUmid { basic, source_pack }))
            }
            other => Err(BextUmidError::InvalidUmidLengthByte { length_byte: other }),
        }
    }

    pub fn to_bytes(&self) -> [u8; UMID_LEN] {
        let mut out = [0u8; UMID_LEN];
        match self {
            Self::Absent => out,
            Self::Basic(basic) => {
                out[0..BASIC_UMID_LEN].copy_from_slice(&basic.to_bytes());
                out
            }
            Self::Extended(ext) => {
                out[0..BASIC_UMID_LEN].copy_from_slice(&ext.basic.to_bytes());
                out[12] = 0x33;
                out[BASIC_UMID_LEN..UMID_LEN].copy_from_slice(&ext.source_pack.to_bytes());
                out
            }
        }
    }

    pub fn is_absent(&self) -> bool {
        matches!(self, Self::Absent)
    }

    pub fn format_urn(&self) -> Option<String> {
        let bytes = self.to_bytes();
        let active_len = match self {
            Self::Absent => return None,
            Self::Basic(_) => BASIC_UMID_LEN,
            Self::Extended(_) => UMID_LEN,
        };
        let mut out = String::from("urn:smpte:umid:");
        for (idx, chunk) in bytes[..active_len].chunks(4).enumerate() {
            if idx > 0 {
                out.push('.');
            }
            for b in chunk {
                out.push_str(&format!("{b:02x}"));
            }
        }
        Some(out)
    }

    pub fn parse_urn(urn: &str) -> Result<Self, BextUmidError> {
        let prefix = "urn:smpte:umid:";
        let body = urn
            .strip_prefix(prefix)
            .ok_or_else(|| BextUmidError::InvalidUmidUrnFormat {
                urn: urn.to_string(),
            })?;
        let mut decoded = Vec::with_capacity(UMID_LEN);
        for part in body.split('.') {
            if part.len() != 8 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(BextUmidError::InvalidUmidUrnFormat {
                    urn: urn.to_string(),
                });
            }
            for pair in part.as_bytes().chunks(2) {
                let s =
                    std::str::from_utf8(pair).map_err(|_| BextUmidError::InvalidUmidUrnFormat {
                        urn: urn.to_string(),
                    })?;
                let val =
                    u8::from_str_radix(s, 16).map_err(|_| BextUmidError::InvalidUmidUrnFormat {
                        urn: urn.to_string(),
                    })?;
                decoded.push(val);
            }
        }
        if decoded.len() != BASIC_UMID_LEN && decoded.len() != UMID_LEN {
            return Err(BextUmidError::InvalidUmidUrnFormat {
                urn: urn.to_string(),
            });
        }
        let mut buf = [0u8; UMID_LEN];
        buf[..decoded.len()].copy_from_slice(&decoded);
        Self::from_bytes(&buf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginationDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl OriginationDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BextUmidError> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(BextUmidError::InvalidCalendarDate { year, month, day });
        }
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return Err(BextUmidError::InvalidCalendarDate { year, month, day });
        }
        Ok(Self { year, month, day })
    }

    pub fn parse(raw: &str) -> Result<Self, BextUmidError> {
        let bytes = raw.as_bytes();
        if bytes.len() != DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(BextUmidError::InvalidDateFormat {
                value: raw.to_string(),
            });
        }
        let year =
            parse_decimal_u16(&bytes[0..4]).ok_or_else(|| BextUmidError::InvalidDateFormat {
                value: raw.to_string(),
            })?;
        let month =
            parse_decimal_u8(&bytes[5..7]).ok_or_else(|| BextUmidError::InvalidDateFormat {
                value: raw.to_string(),
            })?;
        let day =
            parse_decimal_u8(&bytes[8..10]).ok_or_else(|| BextUmidError::InvalidDateFormat {
                value: raw.to_string(),
            })?;
        Self::new(year, month, day)
    }

    pub fn format_ascii(&self) -> [u8; DATE_LEN] {
        let s = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        let mut out = [0u8; DATE_LEN];
        out.copy_from_slice(s.as_bytes());
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginationTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl OriginationTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, BextUmidError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BextUmidError::InvalidTimeValue {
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

    pub fn parse(raw: &str) -> Result<Self, BextUmidError> {
        let bytes = raw.as_bytes();
        if bytes.len() != TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
            return Err(BextUmidError::InvalidTimeFormat {
                value: raw.to_string(),
            });
        }
        let hour =
            parse_decimal_u8(&bytes[0..2]).ok_or_else(|| BextUmidError::InvalidTimeFormat {
                value: raw.to_string(),
            })?;
        let minute =
            parse_decimal_u8(&bytes[3..5]).ok_or_else(|| BextUmidError::InvalidTimeFormat {
                value: raw.to_string(),
            })?;
        let second =
            parse_decimal_u8(&bytes[6..8]).ok_or_else(|| BextUmidError::InvalidTimeFormat {
                value: raw.to_string(),
            })?;
        Self::new(hour, minute, second)
    }

    pub fn format_ascii(&self) -> [u8; TIME_LEN] {
        let s = format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second);
        let mut out = [0u8; TIME_LEN];
        out.copy_from_slice(s.as_bytes());
        out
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

impl BextLoudness {
    pub fn zeroed() -> Self {
        Self {
            loudness_value: 0,
            loudness_range: 0,
            max_true_peak_level: 0,
            max_momentary_loudness: 0,
            max_short_term_loudness: 0,
        }
    }

    pub fn undefined() -> Self {
        Self {
            loudness_value: LOUDNESS_UNDEFINED,
            loudness_range: LOUDNESS_UNDEFINED,
            max_true_peak_level: LOUDNESS_UNDEFINED,
            max_momentary_loudness: LOUDNESS_UNDEFINED,
            max_short_term_loudness: LOUDNESS_UNDEFINED,
        }
    }

    pub fn is_all_zero(&self) -> bool {
        self.loudness_value == 0
            && self.loudness_range == 0
            && self.max_true_peak_level == 0
            && self.max_momentary_loudness == 0
            && self.max_short_term_loudness == 0
    }

    pub fn validate_for_version(&self, version: BextVersion) -> Result<(), BextUmidError> {
        match version {
            BextVersion::V0 | BextVersion::V1 => {
                if !self.is_all_zero() {
                    return Err(BextUmidError::LoudnessDisallowedBeforeV2 {
                        version: version.as_u16(),
                    });
                }
                Ok(())
            }
            BextVersion::V2 => {
                validate_loudness_field("loudness_value", self.loudness_value, -9999, 9999)?;
                validate_loudness_field("loudness_range", self.loudness_range, 0, 9999)?;
                validate_loudness_field(
                    "max_true_peak_level",
                    self.max_true_peak_level,
                    -9999,
                    9999,
                )?;
                validate_loudness_field(
                    "max_momentary_loudness",
                    self.max_momentary_loudness,
                    -9999,
                    9999,
                )?;
                validate_loudness_field(
                    "max_short_term_loudness",
                    self.max_short_term_loudness,
                    -9999,
                    9999,
                )?;
                Ok(())
            }
        }
    }

    pub fn integrated_lufs(&self) -> Option<f64> {
        if self.loudness_value == LOUDNESS_UNDEFINED {
            None
        } else {
            Some(f64::from(self.loudness_value) / 100.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub coding_algorithm: String,
    pub sample_rate_hz: Option<u32>,
    pub word_length: Option<u16>,
    pub mode: Option<String>,
    pub text: Option<String>,
}

impl CodingHistoryEntry {
    pub fn parse_line(line: &str) -> Result<Self, BextUmidError> {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            return Err(BextUmidError::InvalidCodingHistoryEntry {
                entry: line.to_string(),
            });
        }
        for b in trimmed.bytes() {
            if !(0x20..=0x7E).contains(&b) {
                return Err(BextUmidError::InvalidCodingHistoryByte { byte: b });
            }
        }
        let mut coding_algorithm: Option<String> = None;
        let mut sample_rate_hz: Option<u32> = None;
        let mut word_length: Option<u16> = None;
        let mut mode: Option<String> = None;
        let mut text: Option<String> = None;
        for token in trimmed.split(',') {
            let (key, val) =
                token
                    .split_once('=')
                    .ok_or_else(|| BextUmidError::InvalidCodingHistoryEntry {
                        entry: trimmed.to_string(),
                    })?;
            match key {
                "A" => coding_algorithm = Some(val.to_string()),
                "F" => {
                    let parsed = val.parse::<u32>().map_err(|_| {
                        BextUmidError::InvalidCodingHistoryEntry {
                            entry: trimmed.to_string(),
                        }
                    })?;
                    if parsed == 0 {
                        return Err(BextUmidError::InvalidSampleRate { sample_rate_hz: 0 });
                    }
                    sample_rate_hz = Some(parsed);
                }
                "W" => {
                    let parsed = val.parse::<u16>().map_err(|_| {
                        BextUmidError::InvalidCodingHistoryEntry {
                            entry: trimmed.to_string(),
                        }
                    })?;
                    word_length = Some(parsed);
                }
                "M" => mode = Some(val.to_string()),
                "T" => text = Some(val.to_string()),
                _ => {
                    return Err(BextUmidError::InvalidCodingHistoryEntry {
                        entry: trimmed.to_string(),
                    });
                }
            }
        }
        let alg = coding_algorithm.ok_or_else(|| BextUmidError::InvalidCodingHistoryEntry {
            entry: trimmed.to_string(),
        })?;
        Ok(Self {
            coding_algorithm: alg,
            sample_rate_hz,
            word_length,
            mode,
            text,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: OriginationDate,
    pub origination_time: OriginationTime,
    pub time_reference: u64,
    pub version: BextVersion,
    pub umid: Umid,
    pub loudness: BextLoudness,
    pub coding_history: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextUmidAuditReport {
    pub version: BextVersion,
    pub has_umid: bool,
    pub is_extended_umid: bool,
    pub has_coding_history: bool,
    pub history_entry_count: usize,
    pub warning_codes: BTreeSet<&'static str>,
    pub digest_fnv1a64: u64,
}

impl BextUmidAuditReport {
    pub fn is_strictly_compliant(&self) -> bool {
        self.warning_codes.is_empty()
    }
}

impl BextChunk {
    pub fn validate(&self) -> Result<BextUmidAuditReport, BextUmidError> {
        validate_ascii_field("description", &self.description, DESCRIPTION_LEN)?;
        validate_ascii_field("originator", &self.originator, ORIGINATOR_LEN)?;
        validate_ascii_field(
            "originator_reference",
            &self.originator_reference,
            ORIGINATOR_REF_LEN,
        )?;
        OriginationDate::new(
            self.origination_date.year,
            self.origination_date.month,
            self.origination_date.day,
        )?;
        OriginationTime::new(
            self.origination_time.hour,
            self.origination_time.minute,
            self.origination_time.second,
        )?;
        if self.version == BextVersion::V0 && !self.umid.is_absent() {
            return Err(BextUmidError::UmidDisallowedInV0);
        }
        let raw_umid = self.umid.to_bytes();
        let reparsed_umid = Umid::from_bytes(&raw_umid)?;
        self.loudness.validate_for_version(self.version)?;
        let mut history_entry_count = 0usize;
        if !self.coding_history.is_empty() {
            for b in self.coding_history.bytes() {
                if b != b'\r' && b != b'\n' && !(0x20..=0x7E).contains(&b) {
                    return Err(BextUmidError::InvalidCodingHistoryByte { byte: b });
                }
            }
            for line in self.coding_history.split('\n') {
                let clean = line.trim_end_matches('\r');
                if !clean.is_empty() {
                    let _ = CodingHistoryEntry::parse_line(clean)?;
                    history_entry_count += 1;
                }
            }
        }
        let mut warning_codes = BTreeSet::new();
        if self.description.is_empty() {
            warning_codes.insert("EMPTY_DESCRIPTION");
        }
        if self.originator.is_empty() {
            warning_codes.insert("EMPTY_ORIGINATOR");
        }
        if self.version != BextVersion::V0 && self.umid.is_absent() {
            warning_codes.insert("MISSING_UMID");
        }
        if self.version == BextVersion::V2 && self.loudness.loudness_value == LOUDNESS_UNDEFINED {
            warning_codes.insert("UNDEFINED_LOUDNESS_VALUE");
        }
        if history_entry_count == 0 {
            warning_codes.insert("EMPTY_CODING_HISTORY");
        }
        let payload = self.encode_payload_unchecked();
        Ok(BextUmidAuditReport {
            version: self.version,
            has_umid: !reparsed_umid.is_absent(),
            is_extended_umid: matches!(reparsed_umid, Umid::Extended(_)),
            has_coding_history: history_entry_count > 0,
            history_entry_count,
            warning_codes,
            digest_fnv1a64: fnv1a_64(&payload),
        })
    }

    pub fn time_reference_seconds(&self, sample_rate_hz: u32) -> Result<f64, BextUmidError> {
        if sample_rate_hz == 0 {
            return Err(BextUmidError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(self.time_reference as f64 / f64::from(sample_rate_hz))
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, BextUmidError> {
        let _ = self.validate()?;
        Ok(self.encode_payload_unchecked())
    }

    fn encode_payload_unchecked(&self) -> Vec<u8> {
        let mut buf = vec![0u8; BEXT_FIXED_HEADER_LEN + self.coding_history.len()];
        copy_padded(
            &mut buf[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
            self.description.as_bytes(),
        );
        copy_padded(
            &mut buf[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            self.originator.as_bytes(),
        );
        copy_padded(
            &mut buf[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            self.originator_reference.as_bytes(),
        );
        let date_bytes = self.origination_date.format_ascii();
        buf[DATE_OFFSET..DATE_OFFSET + DATE_LEN].copy_from_slice(&date_bytes);
        let time_bytes = self.origination_time.format_ascii();
        buf[TIME_OFFSET..TIME_OFFSET + TIME_LEN].copy_from_slice(&time_bytes);
        buf[TIME_REF_OFFSET..TIME_REF_OFFSET + 8]
            .copy_from_slice(&self.time_reference.to_le_bytes());
        buf[VERSION_OFFSET..VERSION_OFFSET + 2]
            .copy_from_slice(&self.version.as_u16().to_le_bytes());
        buf[UMID_OFFSET..UMID_OFFSET + UMID_LEN].copy_from_slice(&self.umid.to_bytes());
        buf[LOUDNESS_OFFSET..LOUDNESS_OFFSET + 2]
            .copy_from_slice(&self.loudness.loudness_value.to_le_bytes());
        buf[LOUDNESS_OFFSET + 2..LOUDNESS_OFFSET + 4]
            .copy_from_slice(&self.loudness.loudness_range.to_le_bytes());
        buf[LOUDNESS_OFFSET + 4..LOUDNESS_OFFSET + 6]
            .copy_from_slice(&self.loudness.max_true_peak_level.to_le_bytes());
        buf[LOUDNESS_OFFSET + 6..LOUDNESS_OFFSET + 8]
            .copy_from_slice(&self.loudness.max_momentary_loudness.to_le_bytes());
        buf[LOUDNESS_OFFSET + 8..LOUDNESS_OFFSET + 10]
            .copy_from_slice(&self.loudness.max_short_term_loudness.to_le_bytes());
        if !self.coding_history.is_empty() {
            buf[BEXT_FIXED_HEADER_LEN..].copy_from_slice(self.coding_history.as_bytes());
        }
        buf
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, BextUmidError> {
        if payload.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextUmidError::ChunkTruncated {
                expected: BEXT_FIXED_HEADER_LEN,
                actual: payload.len(),
            });
        }
        for (idx, b) in payload[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN]
            .iter()
            .enumerate()
        {
            if *b != 0 {
                return Err(BextUmidError::ReservedRegionNotZero {
                    offset: RESERVED_OFFSET + idx,
                    value: *b,
                });
            }
        }
        let description = decode_ascii_trimmed(
            "description",
            &payload[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
        )?;
        let originator = decode_ascii_trimmed(
            "originator",
            &payload[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
        )?;
        let originator_reference = decode_ascii_trimmed(
            "originator_reference",
            &payload[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
        )?;
        let date_str = decode_ascii_trimmed(
            "origination_date",
            &payload[DATE_OFFSET..DATE_OFFSET + DATE_LEN],
        )?;
        let time_str = decode_ascii_trimmed(
            "origination_time",
            &payload[TIME_OFFSET..TIME_OFFSET + TIME_LEN],
        )?;
        let origination_date = OriginationDate::parse(&date_str)?;
        let origination_time = OriginationTime::parse(&time_str)?;
        let time_reference = read_u64_le(&payload[TIME_REF_OFFSET..TIME_REF_OFFSET + 8])?;
        let version_raw = read_u16_le(&payload[VERSION_OFFSET..VERSION_OFFSET + 2])?;
        let version = BextVersion::from_u16(version_raw)?;
        let mut umid_bytes = [0u8; UMID_LEN];
        umid_bytes.copy_from_slice(&payload[UMID_OFFSET..UMID_OFFSET + UMID_LEN]);
        let umid = Umid::from_bytes(&umid_bytes)?;
        let loudness = BextLoudness {
            loudness_value: read_i16_le(&payload[LOUDNESS_OFFSET..LOUDNESS_OFFSET + 2])?,
            loudness_range: read_i16_le(&payload[LOUDNESS_OFFSET + 2..LOUDNESS_OFFSET + 4])?,
            max_true_peak_level: read_i16_le(&payload[LOUDNESS_OFFSET + 4..LOUDNESS_OFFSET + 6])?,
            max_momentary_loudness: read_i16_le(
                &payload[LOUDNESS_OFFSET + 6..LOUDNESS_OFFSET + 8],
            )?,
            max_short_term_loudness: read_i16_le(
                &payload[LOUDNESS_OFFSET + 8..LOUDNESS_OFFSET + 10],
            )?,
        };
        let hist_slice = trim_trailing_zeros(&payload[BEXT_FIXED_HEADER_LEN..]);
        let coding_history = std::str::from_utf8(hist_slice)
            .map_err(|_| BextUmidError::InvalidCodingHistoryByte { byte: 0xFF })?
            .to_string();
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
        let _ = chunk.validate()?;
        Ok(chunk)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, BextUmidError> {
        let payload = self.encode_payload()?;
        let payload_len = payload.len();
        let pad = payload_len % 2;
        let mut out = Vec::with_capacity(8 + payload_len + pad);
        out.extend_from_slice(b"bext");
        out.extend_from_slice(&(payload_len as u32).to_le_bytes());
        out.extend_from_slice(&payload);
        if pad == 1 {
            out.push(0);
        }
        Ok(out)
    }

    pub fn decode_riff_chunk(raw: &[u8]) -> Result<Self, BextUmidError> {
        if raw.len() < 8 {
            return Err(BextUmidError::ChunkTruncated {
                expected: 8,
                actual: raw.len(),
            });
        }
        let id = [raw[0], raw[1], raw[2], raw[3]];
        if &id != b"bext" {
            return Err(BextUmidError::InvalidChunkId { found: id });
        }
        let declared = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
        let available = raw.len() - 8;
        if available < declared {
            return Err(BextUmidError::ChunkSizeMismatch {
                declared,
                available,
            });
        }
        let payload = &raw[8..8 + declared];
        if declared % 2 == 1 {
            if available < declared + 1 {
                return Err(BextUmidError::MissingPaddingByte);
            }
            let pad_byte = raw[8 + declared];
            if pad_byte != 0 {
                return Err(BextUmidError::NonZeroPaddingByte { value: pad_byte });
            }
        }
        Self::decode_payload(payload)
    }
}

fn validate_universal_label(label: &[u8; 12]) -> Result<(), BextUmidError> {
    if label[0..7] != SMPTE_UL_PREFIX[0..7] {
        return Err(BextUmidError::InvalidUmidUniversalLabel);
    }
    if label[7] == 0 {
        return Err(BextUmidError::InvalidUmidUniversalLabel);
    }
    if label[8] != 0x01 || label[9] != 0x01 {
        return Err(BextUmidError::InvalidUmidUniversalLabel);
    }
    Ok(())
}

fn validate_source_tag(field: &'static str, bytes: &[u8; 4]) -> Result<(), BextUmidError> {
    for b in bytes {
        if *b != 0 && !(0x20..=0x7E).contains(b) {
            return Err(BextUmidError::InvalidSourcePackCountryOrOrg { field });
        }
    }
    Ok(())
}

fn validate_ascii_field(
    field: &'static str,
    value: &str,
    max_len: usize,
) -> Result<(), BextUmidError> {
    if value.len() > max_len {
        return Err(BextUmidError::FieldTooLong {
            field,
            max_len,
            actual: value.len(),
        });
    }
    for b in value.bytes() {
        if !(0x20..=0x7E).contains(&b) {
            return Err(BextUmidError::NonAsciiField { field, byte: b });
        }
    }
    Ok(())
}

fn decode_ascii_trimmed(field: &'static str, slice: &[u8]) -> Result<String, BextUmidError> {
    let trimmed = trim_trailing_zeros(slice);
    for b in trimmed {
        if !(0x20..=0x7E).contains(b) {
            return Err(BextUmidError::NonAsciiField { field, byte: *b });
        }
    }
    std::str::from_utf8(trimmed)
        .map(|s| s.to_string())
        .map_err(|_| BextUmidError::NonAsciiField { field, byte: 0xFF })
}

fn trim_trailing_zeros(slice: &[u8]) -> &[u8] {
    let mut end = slice.len();
    while end > 0 && slice[end - 1] == 0 {
        end -= 1;
    }
    &slice[..end]
}

fn copy_padded(dst: &mut [u8], src: &[u8]) {
    let len = dst.len().min(src.len());
    dst[..len].copy_from_slice(&src[..len]);
}

fn validate_loudness_field(
    field: &'static str,
    raw: i16,
    min: i16,
    max: i16,
) -> Result<(), BextUmidError> {
    if raw == LOUDNESS_UNDEFINED {
        return Ok(());
    }
    if raw < min || raw > max {
        return Err(BextUmidError::LoudnessOutOfRange {
            field,
            raw,
            min,
            max,
        });
    }
    Ok(())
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

fn parse_decimal_u8(bytes: &[u8]) -> Option<u8> {
    if !bytes.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let s = std::str::from_utf8(bytes).ok()?;
    s.parse::<u8>().ok()
}

fn parse_decimal_u16(bytes: &[u8]) -> Option<u16> {
    if !bytes.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let s = std::str::from_utf8(bytes).ok()?;
    s.parse::<u16>().ok()
}

fn read_u16_le(slice: &[u8]) -> Result<u16, BextUmidError> {
    if slice.len() < 2 {
        return Err(BextUmidError::ChunkTruncated {
            expected: 2,
            actual: slice.len(),
        });
    }
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_i16_le(slice: &[u8]) -> Result<i16, BextUmidError> {
    if slice.len() < 2 {
        return Err(BextUmidError::ChunkTruncated {
            expected: 2,
            actual: slice.len(),
        });
    }
    Ok(i16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u64_le(slice: &[u8]) -> Result<u64, BextUmidError> {
    if slice.len() < 8 {
        return Err(BextUmidError::ChunkTruncated {
            expected: 8,
            actual: slice.len(),
        });
    }
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}
