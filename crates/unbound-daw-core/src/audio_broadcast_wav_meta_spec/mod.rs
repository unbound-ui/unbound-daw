use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const BEXT_CHUNK_ID: [u8; 4] = *b"bext";
const BEXT_FIXED_SIZE: usize = 602;
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_LEN: usize = 32;
const DATE_LEN: usize = 10;
const TIME_LEN: usize = 8;
const UMID_LEN: usize = 64;
const RESERVED_LEN: usize = 180;
const LOUDNESS_OFFSET: usize = 412;
const RESERVED_OFFSET: usize = 422;
const LOUDNESS_UNSET: i16 = 0x7FFF;
const LOUDNESS_MIN_HUNDREDTHS: i16 = -9999;
const LOUDNESS_MAX_HUNDREDTHS: i16 = 0;
const LOUDNESS_RANGE_MIN_HUNDREDTHS: i16 = 0;
const LOUDNESS_RANGE_MAX_HUNDREDTHS: i16 = 9999;
const TRUE_PEAK_MIN_HUNDREDTHS: i16 = -9999;
const TRUE_PEAK_MAX_HUNDREDTHS: i16 = 1200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BwfMetaError {
    FieldTooLong {
        field: &'static str,
        max_bytes: usize,
        actual_bytes: usize,
    },
    NonAsciiCharacter {
        field: &'static str,
        byte_index: usize,
        byte_value: u8,
    },
    InvalidDateFormat {
        value: String,
    },
    InvalidTimeFormat {
        value: String,
    },
    UnsupportedVersion {
        version: u16,
    },
    InvalidLoudnessValue {
        field: &'static str,
        raw_value: i16,
        min: i16,
        max: i16,
    },
    InvalidCodingHistory {
        detail: &'static str,
    },
    InvalidChunkHeader {
        detail: &'static str,
    },
    TruncatedPayload {
        expected_bytes: usize,
        actual_bytes: usize,
    },
    VersionUmidMismatch {
        version: u16,
    },
    VersionLoudnessMismatch {
        version: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeSeconds,
    LengthOverflow,
}

impl fmt::Display for BwfMetaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FieldTooLong {
                field,
                max_bytes,
                actual_bytes,
            } => write!(
                f,
                "字段 {field} 长度超出限制：最大 {max_bytes} 字节，实际 {actual_bytes} 字节"
            ),
            Self::NonAsciiCharacter {
                field,
                byte_index,
                byte_value,
            } => write!(
                f,
                "字段 {field} 在第 {byte_index} 字节包含非 ASCII 字符：0x{byte_value:02X}"
            ),
            Self::InvalidDateFormat { value } => {
                write!(
                    f,
                    "无效的起始日期格式，要求 YYYY-MM-DD 且为合法日期：{value}"
                )
            }
            Self::InvalidTimeFormat { value } => {
                write!(f, "无效的起始时间格式，要求 HH:MM:SS 且为合法时间：{value}")
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的广播波形文件版本号：{version}，仅支持 0、1、2")
            }
            Self::InvalidLoudnessValue {
                field,
                raw_value,
                min,
                max,
            } => write!(
                f,
                "响度字段 {field} 超出有效范围：当前值 {raw_value}，允许区间 [{min}, {max}] 或未定义值 32767"
            ),
            Self::InvalidCodingHistory { detail } => {
                write!(f, "编码历史字段无效：{detail}")
            }
            Self::InvalidChunkHeader { detail } => {
                write!(f, "广播扩展块头无效：{detail}")
            }
            Self::TruncatedPayload {
                expected_bytes,
                actual_bytes,
            } => write!(
                f,
                "广播扩展块数据长度不足：至少需要 {expected_bytes} 字节，实际 {actual_bytes} 字节"
            ),
            Self::VersionUmidMismatch { version } => {
                write!(f, "版本 {version} 不允许携带非零全球唯一媒体标识符")
            }
            Self::VersionLoudnessMismatch { version } => {
                write!(f, "版本 {version} 不允许携带非零响度元数据")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::InvalidTimeSeconds => write!(f, "时间偏移秒数必须为有限且非负的数值"),
            Self::LengthOverflow => write!(f, "广播扩展块长度超出 32 位无符号整数上限"),
        }
    }
}

impl Error for BwfMetaError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BwfVersion {
    V0,
    V1,
    V2,
}

impl BwfVersion {
    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    pub fn from_u16(version: u16) -> Result<Self, BwfMetaError> {
        match version {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(BwfMetaError::UnsupportedVersion { version: other }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BwfLoudnessMetadata {
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
}

impl BwfLoudnessMetadata {
    pub fn zeroed() -> Self {
        Self {
            loudness_value: 0,
            loudness_range: 0,
            max_true_peak_level: 0,
            max_momentary_loudness: 0,
            max_short_term_loudness: 0,
        }
    }

    pub fn unset() -> Self {
        Self {
            loudness_value: LOUDNESS_UNSET,
            loudness_range: LOUDNESS_UNSET,
            max_true_peak_level: LOUDNESS_UNSET,
            max_momentary_loudness: LOUDNESS_UNSET,
            max_short_term_loudness: LOUDNESS_UNSET,
        }
    }

    pub fn ebu_r128_target() -> Self {
        Self {
            loudness_value: -2300,
            loudness_range: 700,
            max_true_peak_level: -100,
            max_momentary_loudness: -1800,
            max_short_term_loudness: -2000,
        }
    }

    pub fn is_zeroed(&self) -> bool {
        self.loudness_value == 0
            && self.loudness_range == 0
            && self.max_true_peak_level == 0
            && self.max_momentary_loudness == 0
            && self.max_short_term_loudness == 0
    }

    pub fn is_unset(&self) -> bool {
        self.loudness_value == LOUDNESS_UNSET
            && self.loudness_range == LOUDNESS_UNSET
            && self.max_true_peak_level == LOUDNESS_UNSET
            && self.max_momentary_loudness == LOUDNESS_UNSET
            && self.max_short_term_loudness == LOUDNESS_UNSET
    }

    pub fn validate(&self) -> Result<(), BwfMetaError> {
        check_loudness_range(
            "loudness_value",
            self.loudness_value,
            LOUDNESS_MIN_HUNDREDTHS,
            LOUDNESS_MAX_HUNDREDTHS,
        )?;
        check_loudness_range(
            "loudness_range",
            self.loudness_range,
            LOUDNESS_RANGE_MIN_HUNDREDTHS,
            LOUDNESS_RANGE_MAX_HUNDREDTHS,
        )?;
        check_loudness_range(
            "max_true_peak_level",
            self.max_true_peak_level,
            TRUE_PEAK_MIN_HUNDREDTHS,
            TRUE_PEAK_MAX_HUNDREDTHS,
        )?;
        check_loudness_range(
            "max_momentary_loudness",
            self.max_momentary_loudness,
            LOUDNESS_MIN_HUNDREDTHS,
            LOUDNESS_MAX_HUNDREDTHS,
        )?;
        check_loudness_range(
            "max_short_term_loudness",
            self.max_short_term_loudness,
            LOUDNESS_MIN_HUNDREDTHS,
            LOUDNESS_MAX_HUNDREDTHS,
        )?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BwfMetadata {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub version: BwfVersion,
    pub umid: [u8; UMID_LEN],
    pub loudness: BwfLoudnessMetadata,
    pub coding_history: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BwfValidationReport {
    pub byte_length: usize,
    pub padded_byte_length: usize,
    pub chunk_total_bytes: usize,
    pub has_umid: bool,
    pub has_loudness: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub algorithm: String,
    pub frequency_hz: u32,
    pub bit_rate_kbps: Option<u32>,
    pub word_length_bits: u16,
    pub mode: String,
    pub text: String,
}

impl CodingHistoryEntry {
    pub fn format_line(&self) -> Result<String, BwfMetaError> {
        if self.algorithm.is_empty() {
            return Err(BwfMetaError::InvalidCodingHistory {
                detail: "算法标识不能为空",
            });
        }
        if self.frequency_hz == 0 {
            return Err(BwfMetaError::InvalidCodingHistory {
                detail: "采样率必须大于 0",
            });
        }
        if self.word_length_bits == 0 {
            return Err(BwfMetaError::InvalidCodingHistory {
                detail: "位深必须大于 0",
            });
        }
        if self.mode.is_empty() {
            return Err(BwfMetaError::InvalidCodingHistory {
                detail: "声道模式不能为空",
            });
        }
        validate_ascii_field("coding_history.algorithm", &self.algorithm, 32)?;
        validate_ascii_field("coding_history.mode", &self.mode, 32)?;
        validate_ascii_field("coding_history.text", &self.text, 512)?;
        let mut line = String::new();
        line.push_str("A=");
        line.push_str(&self.algorithm);
        line.push_str(",F=");
        line.push_str(&self.frequency_hz.to_string());
        if let Some(bit_rate) = self.bit_rate_kbps {
            if bit_rate == 0 {
                return Err(BwfMetaError::InvalidCodingHistory {
                    detail: "码率若已指定则必须大于 0",
                });
            }
            line.push_str(",B=");
            line.push_str(&bit_rate.to_string());
        }
        line.push_str(",W=");
        line.push_str(&self.word_length_bits.to_string());
        line.push_str(",M=");
        line.push_str(&self.mode);
        if !self.text.is_empty() {
            line.push_str(",T=");
            line.push_str(&self.text);
        }
        line.push_str("\r\n");
        Ok(line)
    }
}

pub fn bext_fixed_header_len() -> usize {
    BEXT_FIXED_SIZE
}

pub fn validate_ascii_field(
    field: &'static str,
    value: &str,
    max_bytes: usize,
) -> Result<(), BwfMetaError> {
    let bytes = value.as_bytes();
    if bytes.len() > max_bytes {
        return Err(BwfMetaError::FieldTooLong {
            field,
            max_bytes,
            actual_bytes: bytes.len(),
        });
    }
    for (index, byte) in bytes.iter().copied().enumerate() {
        if !byte.is_ascii() || (byte < 0x20 && byte != b'\r' && byte != b'\n' && byte != b'\t') {
            return Err(BwfMetaError::NonAsciiCharacter {
                field,
                byte_index: index,
                byte_value: byte,
            });
        }
    }
    Ok(())
}

pub fn validate_date(value: &str) -> Result<(), BwfMetaError> {
    let bytes = value.as_bytes();
    if bytes.len() != DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(BwfMetaError::InvalidDateFormat {
            value: value.to_string(),
        });
    }
    let year = parse_digits(&bytes[0..4]).ok_or_else(|| BwfMetaError::InvalidDateFormat {
        value: value.to_string(),
    })?;
    let month = parse_digits(&bytes[5..7]).ok_or_else(|| BwfMetaError::InvalidDateFormat {
        value: value.to_string(),
    })?;
    let day = parse_digits(&bytes[8..10]).ok_or_else(|| BwfMetaError::InvalidDateFormat {
        value: value.to_string(),
    })?;
    if year == 0 || !(1..=12).contains(&month) {
        return Err(BwfMetaError::InvalidDateFormat {
            value: value.to_string(),
        });
    }
    let max_day = days_in_month(year, month);
    if !(1..=max_day).contains(&day) {
        return Err(BwfMetaError::InvalidDateFormat {
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn validate_time(value: &str) -> Result<(), BwfMetaError> {
    let bytes = value.as_bytes();
    if bytes.len() != TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
        return Err(BwfMetaError::InvalidTimeFormat {
            value: value.to_string(),
        });
    }
    let hour = parse_digits(&bytes[0..2]).ok_or_else(|| BwfMetaError::InvalidTimeFormat {
        value: value.to_string(),
    })?;
    let minute = parse_digits(&bytes[3..5]).ok_or_else(|| BwfMetaError::InvalidTimeFormat {
        value: value.to_string(),
    })?;
    let second = parse_digits(&bytes[6..8]).ok_or_else(|| BwfMetaError::InvalidTimeFormat {
        value: value.to_string(),
    })?;
    if hour > 23 || minute > 59 || second > 59 {
        return Err(BwfMetaError::InvalidTimeFormat {
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn validate_coding_history(history: &str) -> Result<(), BwfMetaError> {
    if history.is_empty() {
        return Ok(());
    }
    for (index, byte) in history.as_bytes().iter().copied().enumerate() {
        if !byte.is_ascii() || byte == 0 {
            return Err(BwfMetaError::NonAsciiCharacter {
                field: "coding_history",
                byte_index: index,
                byte_value: byte,
            });
        }
    }
    if history.contains('\n') && !history.contains("\r\n") {
        return Err(BwfMetaError::InvalidCodingHistory {
            detail: "换行符必须使用回车换行序列",
        });
    }
    Ok(())
}

pub fn format_coding_history_entries(
    entries: &[CodingHistoryEntry],
) -> Result<String, BwfMetaError> {
    let mut out = String::new();
    for entry in entries {
        out.push_str(&entry.format_line()?);
    }
    Ok(out)
}

pub fn validate_bwf_metadata(meta: &BwfMetadata) -> Result<BwfValidationReport, BwfMetaError> {
    validate_ascii_field("description", &meta.description, DESCRIPTION_LEN)?;
    validate_ascii_field("originator", &meta.originator, ORIGINATOR_LEN)?;
    validate_ascii_field(
        "originator_reference",
        &meta.originator_reference,
        ORIGINATOR_REF_LEN,
    )?;
    validate_date(&meta.origination_date)?;
    validate_time(&meta.origination_time)?;
    validate_coding_history(&meta.coding_history)?;

    let has_umid = meta.umid.iter().any(|b| *b != 0);
    if meta.version == BwfVersion::V0 && has_umid {
        return Err(BwfMetaError::VersionUmidMismatch {
            version: meta.version.as_u16(),
        });
    }

    let loudness_zeroed = meta.loudness.is_zeroed();
    if meta.version != BwfVersion::V2 && !loudness_zeroed {
        return Err(BwfMetaError::VersionLoudnessMismatch {
            version: meta.version.as_u16(),
        });
    }
    if meta.version == BwfVersion::V2 {
        meta.loudness.validate()?;
    }

    let byte_length = BEXT_FIXED_SIZE
        .checked_add(meta.coding_history.len())
        .ok_or(BwfMetaError::LengthOverflow)?;
    if byte_length > u32::MAX as usize {
        return Err(BwfMetaError::LengthOverflow);
    }
    let pad = byte_length % 2;
    let padded_byte_length = byte_length
        .checked_add(pad)
        .ok_or(BwfMetaError::LengthOverflow)?;
    let chunk_total_bytes = padded_byte_length
        .checked_add(8)
        .ok_or(BwfMetaError::LengthOverflow)?;

    let mut warnings = Vec::new();
    if meta.description.trim().is_empty() {
        warnings.push("建议填写描述字段以便归档检索".to_string());
    }
    if meta.originator.trim().is_empty() {
        warnings.push("建议填写来源软件或设备名称".to_string());
    }
    if meta.originator_reference.trim().is_empty() {
        warnings.push("建议填写来源引用编号".to_string());
    }

    Ok(BwfValidationReport {
        byte_length,
        padded_byte_length,
        chunk_total_bytes,
        has_umid,
        has_loudness: meta.version == BwfVersion::V2
            && !meta.loudness.is_unset()
            && !loudness_zeroed,
        warnings,
    })
}

pub fn encode_bext_payload(meta: &BwfMetadata) -> Result<Vec<u8>, BwfMetaError> {
    let report = validate_bwf_metadata(meta)?;
    let mut buf = vec![0u8; report.byte_length];
    write_padded(&mut buf[0..256], meta.description.as_bytes());
    write_padded(&mut buf[256..288], meta.originator.as_bytes());
    write_padded(&mut buf[288..320], meta.originator_reference.as_bytes());
    write_padded(&mut buf[320..330], meta.origination_date.as_bytes());
    write_padded(&mut buf[330..338], meta.origination_time.as_bytes());

    let time_low = (meta.time_reference & 0xFFFF_FFFF) as u32;
    let time_high = (meta.time_reference >> 32) as u32;
    buf[338..342].copy_from_slice(&time_low.to_le_bytes());
    buf[342..346].copy_from_slice(&time_high.to_le_bytes());
    buf[346..348].copy_from_slice(&meta.version.as_u16().to_le_bytes());
    buf[348..412].copy_from_slice(&meta.umid);

    buf[LOUDNESS_OFFSET..LOUDNESS_OFFSET + 2]
        .copy_from_slice(&meta.loudness.loudness_value.to_le_bytes());
    buf[LOUDNESS_OFFSET + 2..LOUDNESS_OFFSET + 4]
        .copy_from_slice(&meta.loudness.loudness_range.to_le_bytes());
    buf[LOUDNESS_OFFSET + 4..LOUDNESS_OFFSET + 6]
        .copy_from_slice(&meta.loudness.max_true_peak_level.to_le_bytes());
    buf[LOUDNESS_OFFSET + 6..LOUDNESS_OFFSET + 8]
        .copy_from_slice(&meta.loudness.max_momentary_loudness.to_le_bytes());
    buf[LOUDNESS_OFFSET + 8..LOUDNESS_OFFSET + 10]
        .copy_from_slice(&meta.loudness.max_short_term_loudness.to_le_bytes());

    buf[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN].fill(0);
    if !meta.coding_history.is_empty() {
        buf[BEXT_FIXED_SIZE..].copy_from_slice(meta.coding_history.as_bytes());
    }
    Ok(buf)
}

pub fn encode_bext_chunk(meta: &BwfMetadata) -> Result<Vec<u8>, BwfMetaError> {
    let payload = encode_bext_payload(meta)?;
    let payload_len = u32::try_from(payload.len()).map_err(|_| BwfMetaError::LengthOverflow)?;
    let pad = payload.len() % 2;
    let total_len = 8usize
        .checked_add(payload.len())
        .and_then(|v| v.checked_add(pad))
        .ok_or(BwfMetaError::LengthOverflow)?;
    let mut chunk = Vec::with_capacity(total_len);
    chunk.extend_from_slice(&BEXT_CHUNK_ID);
    chunk.extend_from_slice(&payload_len.to_le_bytes());
    chunk.extend_from_slice(&payload);
    if pad == 1 {
        chunk.push(0);
    }
    Ok(chunk)
}

pub fn decode_bext_payload(bytes: &[u8]) -> Result<BwfMetadata, BwfMetaError> {
    if bytes.len() < BEXT_FIXED_SIZE {
        return Err(BwfMetaError::TruncatedPayload {
            expected_bytes: BEXT_FIXED_SIZE,
            actual_bytes: bytes.len(),
        });
    }
    let description = read_trimmed_ascii("description", &bytes[0..256])?;
    let originator = read_trimmed_ascii("originator", &bytes[256..288])?;
    let originator_reference = read_trimmed_ascii("originator_reference", &bytes[288..320])?;
    let origination_date = read_trimmed_ascii("origination_date", &bytes[320..330])?;
    let origination_time = read_trimmed_ascii("origination_time", &bytes[330..338])?;

    let time_low = read_u32_le(&bytes[338..342])?;
    let time_high = read_u32_le(&bytes[342..346])?;
    let time_reference = ((time_high as u64) << 32) | (time_low as u64);

    let version_raw = read_u16_le(&bytes[346..348])?;
    let version = BwfVersion::from_u16(version_raw)?;

    let mut umid = [0u8; UMID_LEN];
    umid.copy_from_slice(&bytes[348..412]);

    let loudness = BwfLoudnessMetadata {
        loudness_value: read_i16_le(&bytes[412..414])?,
        loudness_range: read_i16_le(&bytes[414..416])?,
        max_true_peak_level: read_i16_le(&bytes[416..418])?,
        max_momentary_loudness: read_i16_le(&bytes[418..420])?,
        max_short_term_loudness: read_i16_le(&bytes[420..422])?,
    };

    let coding_history = read_trimmed_ascii("coding_history", &bytes[BEXT_FIXED_SIZE..])?;

    let meta = BwfMetadata {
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
    validate_bwf_metadata(&meta)?;
    Ok(meta)
}

pub fn decode_bext_chunk(bytes: &[u8]) -> Result<BwfMetadata, BwfMetaError> {
    if bytes.len() < 8 {
        return Err(BwfMetaError::InvalidChunkHeader {
            detail: "块头长度不足 8 字节",
        });
    }
    if bytes[0..4] != BEXT_CHUNK_ID {
        return Err(BwfMetaError::InvalidChunkHeader {
            detail: "块标识不是 bext",
        });
    }
    let payload_len = read_u32_le(&bytes[4..8])? as usize;
    let payload_end = 8usize
        .checked_add(payload_len)
        .ok_or(BwfMetaError::LengthOverflow)?;
    if bytes.len() < payload_end {
        return Err(BwfMetaError::TruncatedPayload {
            expected_bytes: payload_end,
            actual_bytes: bytes.len(),
        });
    }
    decode_bext_payload(&bytes[8..payload_end])
}

pub fn time_reference_from_seconds(seconds: f64, sample_rate_hz: u32) -> Result<u64, BwfMetaError> {
    if sample_rate_hz == 0 {
        return Err(BwfMetaError::InvalidSampleRate { sample_rate_hz });
    }
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(BwfMetaError::InvalidTimeSeconds);
    }
    let samples = (seconds * f64::from(sample_rate_hz)).round();
    if !samples.is_finite() || samples < 0.0 || samples > (u64::MAX as f64) {
        return Err(BwfMetaError::InvalidTimeSeconds);
    }
    Ok(samples as u64)
}

pub fn seconds_from_time_reference(
    time_reference: u64,
    sample_rate_hz: u32,
) -> Result<f64, BwfMetaError> {
    if sample_rate_hz == 0 {
        return Err(BwfMetaError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((time_reference as f64) / f64::from(sample_rate_hz))
}

fn check_loudness_range(
    field: &'static str,
    raw_value: i16,
    min: i16,
    max: i16,
) -> Result<(), BwfMetaError> {
    if raw_value == LOUDNESS_UNSET {
        return Ok(());
    }
    if raw_value < min || raw_value > max {
        return Err(BwfMetaError::InvalidLoudnessValue {
            field,
            raw_value,
            min,
            max,
        });
    }
    Ok(())
}

fn parse_digits(slice: &[u8]) -> Option<u32> {
    let mut acc = 0u32;
    for byte in slice {
        if !byte.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u32::from(byte - b'0'))?;
    }
    Some(acc)
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn write_padded(dest: &mut [u8], src: &[u8]) {
    dest.fill(0);
    let len = src.len().min(dest.len());
    dest[..len].copy_from_slice(&src[..len]);
}

fn read_trimmed_ascii(field: &'static str, raw: &[u8]) -> Result<String, BwfMetaError> {
    let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
    let slice = &raw[..end];
    for (index, byte) in slice.iter().copied().enumerate() {
        if !byte.is_ascii() {
            return Err(BwfMetaError::NonAsciiCharacter {
                field,
                byte_index: index,
                byte_value: byte,
            });
        }
    }
    String::from_utf8(slice.to_vec()).map_err(|_| BwfMetaError::NonAsciiCharacter {
        field,
        byte_index: 0,
        byte_value: 0,
    })
}

fn read_u16_le(slice: &[u8]) -> Result<u16, BwfMetaError> {
    let arr: [u8; 2] = slice
        .try_into()
        .map_err(|_| BwfMetaError::TruncatedPayload {
            expected_bytes: 2,
            actual_bytes: slice.len(),
        })?;
    Ok(u16::from_le_bytes(arr))
}

fn read_u32_le(slice: &[u8]) -> Result<u32, BwfMetaError> {
    let arr: [u8; 4] = slice
        .try_into()
        .map_err(|_| BwfMetaError::TruncatedPayload {
            expected_bytes: 4,
            actual_bytes: slice.len(),
        })?;
    Ok(u32::from_le_bytes(arr))
}

fn read_i16_le(slice: &[u8]) -> Result<i16, BwfMetaError> {
    let arr: [u8; 2] = slice
        .try_into()
        .map_err(|_| BwfMetaError::TruncatedPayload {
            expected_bytes: 2,
            actual_bytes: slice.len(),
        })?;
    Ok(i16::from_le_bytes(arr))
}
