use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const BEXT_FIXED_HEADER_LEN: usize = 602;
const DESCRIPTION_OFFSET: usize = 0;
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_OFFSET: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_OFFSET: usize = 288;
const ORIGINATOR_REF_LEN: usize = 32;
const ORIGINATION_DATE_OFFSET: usize = 320;
const ORIGINATION_DATE_LEN: usize = 10;
const ORIGINATION_TIME_OFFSET: usize = 330;
const ORIGINATION_TIME_LEN: usize = 8;
const TIME_REFERENCE_OFFSET: usize = 338;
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
const CODING_HISTORY_OFFSET: usize = 602;
const LOUDNESS_SCALE: f64 = 100.0;
const LOUDNESS_UNSPECIFIED: i16 = i16::MIN;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextError {
    ChunkTooShort {
        actual: usize,
        minimum: usize,
    },
    UnsupportedVersion {
        version: u16,
    },
    FieldTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
    InvalidAscii {
        field: &'static str,
        byte: u8,
        index: usize,
    },
    EmbeddedNul {
        field: &'static str,
        index: usize,
    },
    InvalidDateFormat {
        value: String,
    },
    InvalidDateValue {
        value: String,
    },
    InvalidTimeFormat {
        value: String,
    },
    InvalidTimeValue {
        value: String,
    },
    NonZeroReserved {
        index: usize,
        value: u8,
    },
    InvalidCodingHistoryLineEnding {
        index: usize,
    },
    NonZeroV0Umid,
    NonZeroLegacyLoudness {
        version: u16,
    },
    InvalidLoudnessRange {
        value: i16,
    },
    LoudnessOutOfRange {
        value: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSeconds {
        value: String,
    },
    TimeReferenceOverflow,
}

impl fmt::Display for BextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort { actual, minimum } => {
                write!(
                    f,
                    "bext 块长度不足：实际 {} 字节，至少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::UnsupportedVersion { version } => {
                write!(f, "不支持的 bext 版本号：{}（仅支持 0、1、2）", version)
            }
            Self::FieldTooLong { field, len, max } => {
                write!(
                    f,
                    "字段 {} 长度超限：实际 {} 字节，最大允许 {} 字节",
                    field, len, max
                )
            }
            Self::InvalidAscii { field, byte, index } => {
                write!(
                    f,
                    "字段 {} 在索引 {} 处包含非法非 ASCII 字节 0x{:02X}",
                    field, index, byte
                )
            }
            Self::EmbeddedNul { field, index } => {
                write!(f, "字段 {} 在索引 {} 处包含内部 NUL 字节", field, index)
            }
            Self::InvalidDateFormat { value } => {
                write!(f, "创作日期格式非法：{}（应为 YYYY-MM-DD）", value)
            }
            Self::InvalidDateValue { value } => {
                write!(f, "创作日期数值越界：{}", value)
            }
            Self::InvalidTimeFormat { value } => {
                write!(f, "创作时间格式非法：{}（应为 HH:MM:SS）", value)
            }
            Self::InvalidTimeValue { value } => {
                write!(f, "创作时间数值越界：{}", value)
            }
            Self::NonZeroReserved { index, value } => {
                write!(f, "保留区域在偏移 {} 处包含非零字节 0x{:02X}", index, value)
            }
            Self::InvalidCodingHistoryLineEnding { index } => {
                write!(f, "编码历史在索引 {} 处换行符非法（仅允许 CRLF）", index)
            }
            Self::NonZeroV0Umid => {
                write!(f, "bext 版本 0 的 UMID 字段必须全为零")
            }
            Self::NonZeroLegacyLoudness { version } => {
                write!(f, "bext 版本 {} 的响度扩展字段必须全为零", version)
            }
            Self::InvalidLoudnessRange { value } => {
                write!(f, "响度范围字段非法：{}（不能为负数）", value)
            }
            Self::LoudnessOutOfRange { value } => {
                write!(f, "响度浮点值超出可编码范围：{}", value)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{} Hz（必须大于 0）", sample_rate_hz)
            }
            Self::InvalidSeconds { value } => {
                write!(f, "时间秒数非法：{}（必须为有限非负数）", value)
            }
            Self::TimeReferenceOverflow => {
                write!(f, "时间参考采样点换算溢出 u64 范围")
            }
        }
    }
}

impl Error for BextError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn from_u16(raw: u16) -> Result<Self, BextError> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            version => Err(BextError::UnsupportedVersion { version }),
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
        Self {
            loudness_value: 0,
            loudness_range: 0,
            max_true_peak_level: 0,
            max_momentary_loudness: 0,
            max_short_term_loudness: 0,
        }
    }
}

impl BextLoudness {
    pub fn unspecified() -> Self {
        Self {
            loudness_value: LOUDNESS_UNSPECIFIED,
            loudness_range: LOUDNESS_UNSPECIFIED,
            max_true_peak_level: LOUDNESS_UNSPECIFIED,
            max_momentary_loudness: LOUDNESS_UNSPECIFIED,
            max_short_term_loudness: LOUDNESS_UNSPECIFIED,
        }
    }

    pub fn is_all_zero(self) -> bool {
        self.loudness_value == 0
            && self.loudness_range == 0
            && self.max_true_peak_level == 0
            && self.max_momentary_loudness == 0
            && self.max_short_term_loudness == 0
    }

    pub fn loudness_value_lufs(self) -> Option<f64> {
        loudness_i16_to_option_f64(self.loudness_value)
    }

    pub fn loudness_range_lu(self) -> Option<f64> {
        loudness_i16_to_option_f64(self.loudness_range)
    }

    pub fn max_true_peak_dbtp(self) -> Option<f64> {
        loudness_i16_to_option_f64(self.max_true_peak_level)
    }

    pub fn max_momentary_lufs(self) -> Option<f64> {
        loudness_i16_to_option_f64(self.max_momentary_loudness)
    }

    pub fn max_short_term_lufs(self) -> Option<f64> {
        loudness_i16_to_option_f64(self.max_short_term_loudness)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub version: BextVersion,
    pub umid: [u8; UMID_LEN],
    pub loudness: BextLoudness,
    pub reserved: [u8; RESERVED_LEN],
    pub coding_history: String,
}

impl Default for BextChunk {
    fn default() -> Self {
        Self {
            description: String::new(),
            originator: String::new(),
            originator_reference: String::new(),
            origination_date: "1970-01-01".to_string(),
            origination_time: "00:00:00".to_string(),
            time_reference: 0,
            version: BextVersion::V2,
            umid: [0u8; UMID_LEN],
            loudness: BextLoudness::default(),
            reserved: [0u8; RESERVED_LEN],
            coding_history: String::new(),
        }
    }
}

impl BextChunk {
    pub fn fixed_header_len() -> usize {
        BEXT_FIXED_HEADER_LEN
    }

    pub fn loudness_unspecified_sentinel() -> i16 {
        LOUDNESS_UNSPECIFIED
    }

    pub fn encode(&self) -> Result<Vec<u8>, BextError> {
        validate_fixed_ascii("description", &self.description, DESCRIPTION_LEN)?;
        validate_fixed_ascii("originator", &self.originator, ORIGINATOR_LEN)?;
        validate_fixed_ascii(
            "originator_reference",
            &self.originator_reference,
            ORIGINATOR_REF_LEN,
        )?;
        validate_date(&self.origination_date)?;
        validate_time(&self.origination_time)?;
        validate_reserved(&self.reserved)?;
        validate_version_fields(self.version, &self.umid, self.loudness)?;
        validate_coding_history(&self.coding_history)?;

        let history_bytes = self.coding_history.as_bytes();
        let mut out = vec![0u8; BEXT_FIXED_HEADER_LEN + history_bytes.len()];

        copy_ascii_field(
            &mut out[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
            &self.description,
        );
        copy_ascii_field(
            &mut out[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            &self.originator,
        );
        copy_ascii_field(
            &mut out[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            &self.originator_reference,
        );
        copy_ascii_field(
            &mut out[ORIGINATION_DATE_OFFSET..ORIGINATION_DATE_OFFSET + ORIGINATION_DATE_LEN],
            &self.origination_date,
        );
        copy_ascii_field(
            &mut out[ORIGINATION_TIME_OFFSET..ORIGINATION_TIME_OFFSET + ORIGINATION_TIME_LEN],
            &self.origination_time,
        );

        let tr_bytes = self.time_reference.to_le_bytes();
        out[TIME_REFERENCE_OFFSET..TIME_REFERENCE_OFFSET + 8].copy_from_slice(&tr_bytes);

        let ver_bytes = self.version.as_u16().to_le_bytes();
        out[VERSION_OFFSET..VERSION_OFFSET + 2].copy_from_slice(&ver_bytes);

        out[UMID_OFFSET..UMID_OFFSET + UMID_LEN].copy_from_slice(&self.umid);

        write_i16_le(
            &mut out,
            LOUDNESS_VALUE_OFFSET,
            self.loudness.loudness_value,
        );
        write_i16_le(
            &mut out,
            LOUDNESS_RANGE_OFFSET,
            self.loudness.loudness_range,
        );
        write_i16_le(
            &mut out,
            MAX_TRUE_PEAK_OFFSET,
            self.loudness.max_true_peak_level,
        );
        write_i16_le(
            &mut out,
            MAX_MOMENTARY_OFFSET,
            self.loudness.max_momentary_loudness,
        );
        write_i16_le(
            &mut out,
            MAX_SHORT_TERM_OFFSET,
            self.loudness.max_short_term_loudness,
        );

        out[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN].copy_from_slice(&self.reserved);

        if !history_bytes.is_empty() {
            out[CODING_HISTORY_OFFSET..].copy_from_slice(history_bytes);
        }

        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, BextError> {
        if bytes.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextError::ChunkTooShort {
                actual: bytes.len(),
                minimum: BEXT_FIXED_HEADER_LEN,
            });
        }

        let version_raw = read_u16_le(bytes, VERSION_OFFSET)?;
        let version = BextVersion::from_u16(version_raw)?;

        let description = decode_ascii_trim_nul(
            "description",
            &bytes[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
            false,
        )?;
        let originator = decode_ascii_trim_nul(
            "originator",
            &bytes[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            false,
        )?;
        let originator_reference = decode_ascii_trim_nul(
            "originator_reference",
            &bytes[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            false,
        )?;
        let origination_date = decode_ascii_trim_nul(
            "origination_date",
            &bytes[ORIGINATION_DATE_OFFSET..ORIGINATION_DATE_OFFSET + ORIGINATION_DATE_LEN],
            false,
        )?;
        let origination_time = decode_ascii_trim_nul(
            "origination_time",
            &bytes[ORIGINATION_TIME_OFFSET..ORIGINATION_TIME_OFFSET + ORIGINATION_TIME_LEN],
            false,
        )?;

        let time_reference = read_u64_le(bytes, TIME_REFERENCE_OFFSET)?;

        let mut umid = [0u8; UMID_LEN];
        umid.copy_from_slice(&bytes[UMID_OFFSET..UMID_OFFSET + UMID_LEN]);

        let loudness = BextLoudness {
            loudness_value: read_i16_le(bytes, LOUDNESS_VALUE_OFFSET)?,
            loudness_range: read_i16_le(bytes, LOUDNESS_RANGE_OFFSET)?,
            max_true_peak_level: read_i16_le(bytes, MAX_TRUE_PEAK_OFFSET)?,
            max_momentary_loudness: read_i16_le(bytes, MAX_MOMENTARY_OFFSET)?,
            max_short_term_loudness: read_i16_le(bytes, MAX_SHORT_TERM_OFFSET)?,
        };

        let mut reserved = [0u8; RESERVED_LEN];
        reserved.copy_from_slice(&bytes[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN]);

        let coding_history =
            decode_ascii_trim_nul("coding_history", &bytes[CODING_HISTORY_OFFSET..], false)?;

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
            reserved,
            coding_history,
        })
    }

    pub fn decode_strict(bytes: &[u8]) -> Result<Self, BextError> {
        if bytes.len() < BEXT_FIXED_HEADER_LEN {
            return Err(BextError::ChunkTooShort {
                actual: bytes.len(),
                minimum: BEXT_FIXED_HEADER_LEN,
            });
        }

        let version_raw = read_u16_le(bytes, VERSION_OFFSET)?;
        let version = BextVersion::from_u16(version_raw)?;

        let description = decode_ascii_trim_nul(
            "description",
            &bytes[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
            true,
        )?;
        let originator = decode_ascii_trim_nul(
            "originator",
            &bytes[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
            true,
        )?;
        let originator_reference = decode_ascii_trim_nul(
            "originator_reference",
            &bytes[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
            true,
        )?;
        let origination_date = decode_ascii_trim_nul(
            "origination_date",
            &bytes[ORIGINATION_DATE_OFFSET..ORIGINATION_DATE_OFFSET + ORIGINATION_DATE_LEN],
            true,
        )?;
        let origination_time = decode_ascii_trim_nul(
            "origination_time",
            &bytes[ORIGINATION_TIME_OFFSET..ORIGINATION_TIME_OFFSET + ORIGINATION_TIME_LEN],
            true,
        )?;

        validate_date(&origination_date)?;
        validate_time(&origination_time)?;

        let time_reference = read_u64_le(bytes, TIME_REFERENCE_OFFSET)?;

        let mut umid = [0u8; UMID_LEN];
        umid.copy_from_slice(&bytes[UMID_OFFSET..UMID_OFFSET + UMID_LEN]);

        let loudness = BextLoudness {
            loudness_value: read_i16_le(bytes, LOUDNESS_VALUE_OFFSET)?,
            loudness_range: read_i16_le(bytes, LOUDNESS_RANGE_OFFSET)?,
            max_true_peak_level: read_i16_le(bytes, MAX_TRUE_PEAK_OFFSET)?,
            max_momentary_loudness: read_i16_le(bytes, MAX_MOMENTARY_OFFSET)?,
            max_short_term_loudness: read_i16_le(bytes, MAX_SHORT_TERM_OFFSET)?,
        };

        let mut reserved = [0u8; RESERVED_LEN];
        reserved.copy_from_slice(&bytes[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN]);
        validate_reserved(&reserved)?;
        validate_version_fields(version, &umid, loudness)?;

        let coding_history =
            decode_ascii_trim_nul("coding_history", &bytes[CODING_HISTORY_OFFSET..], true)?;
        validate_coding_history(&coding_history)?;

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
            reserved,
            coding_history,
        })
    }

    pub fn time_reference_seconds(&self, sample_rate_hz: u32) -> Result<f64, BextError> {
        time_reference_to_seconds(self.time_reference, sample_rate_hz)
    }

    pub fn set_time_reference_seconds(
        &mut self,
        seconds: f64,
        sample_rate_hz: u32,
    ) -> Result<(), BextError> {
        self.time_reference = seconds_to_time_reference(seconds, sample_rate_hz)?;
        Ok(())
    }

    pub fn digest(&self) -> Result<u64, BextError> {
        let encoded = self.encode()?;
        Ok(fnv1a_64(&encoded))
    }

    pub fn summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("description".to_string(), self.description.clone());
        map.insert("originator".to_string(), self.originator.clone());
        map.insert(
            "originator_reference".to_string(),
            self.originator_reference.clone(),
        );
        map.insert(
            "origination_date".to_string(),
            self.origination_date.clone(),
        );
        map.insert(
            "origination_time".to_string(),
            self.origination_time.clone(),
        );
        map.insert(
            "time_reference".to_string(),
            self.time_reference.to_string(),
        );
        map.insert("version".to_string(), self.version.as_u16().to_string());
        map.insert(
            "loudness_value".to_string(),
            self.loudness.loudness_value.to_string(),
        );
        map.insert(
            "loudness_range".to_string(),
            self.loudness.loudness_range.to_string(),
        );
        map.insert(
            "max_true_peak_level".to_string(),
            self.loudness.max_true_peak_level.to_string(),
        );
        map.insert(
            "max_momentary_loudness".to_string(),
            self.loudness.max_momentary_loudness.to_string(),
        );
        map.insert(
            "max_short_term_loudness".to_string(),
            self.loudness.max_short_term_loudness.to_string(),
        );
        map.insert("coding_history".to_string(), self.coding_history.clone());
        map
    }
}

pub fn time_reference_to_seconds(
    time_reference: u64,
    sample_rate_hz: u32,
) -> Result<f64, BextError> {
    if sample_rate_hz == 0 {
        return Err(BextError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(time_reference as f64 / f64::from(sample_rate_hz))
}

pub fn seconds_to_time_reference(seconds: f64, sample_rate_hz: u32) -> Result<u64, BextError> {
    if sample_rate_hz == 0 {
        return Err(BextError::InvalidSampleRate { sample_rate_hz });
    }
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(BextError::InvalidSeconds {
            value: seconds.to_string(),
        });
    }
    let samples = (seconds * f64::from(sample_rate_hz)).round();
    if !samples.is_finite() || samples < 0.0 || samples >= (u64::MAX as f64) {
        return Err(BextError::TimeReferenceOverflow);
    }
    Ok(samples as u64)
}

pub fn loudness_i16_to_f64(raw: i16) -> f64 {
    f64::from(raw) / LOUDNESS_SCALE
}

pub fn loudness_i16_to_option_f64(raw: i16) -> Option<f64> {
    if raw == LOUDNESS_UNSPECIFIED {
        None
    } else {
        Some(loudness_i16_to_f64(raw))
    }
}

pub fn loudness_f64_to_i16(value: f64) -> Result<i16, BextError> {
    if !value.is_finite() {
        return Err(BextError::LoudnessOutOfRange {
            value: value.to_string(),
        });
    }
    let scaled = (value * LOUDNESS_SCALE).round();
    let min_valid = f64::from(i16::MIN + 1);
    let max_valid = f64::from(i16::MAX);
    if scaled < min_valid || scaled > max_valid {
        return Err(BextError::LoudnessOutOfRange {
            value: value.to_string(),
        });
    }
    Ok(scaled as i16)
}

pub fn option_f64_to_loudness_i16(value: Option<f64>) -> Result<i16, BextError> {
    match value {
        None => Ok(LOUDNESS_UNSPECIFIED),
        Some(v) => loudness_f64_to_i16(v),
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, BextError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(BextError::ChunkTooShort {
            actual: bytes.len(),
            minimum: offset + 2,
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_i16_le(bytes: &[u8], offset: usize) -> Result<i16, BextError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(BextError::ChunkTooShort {
            actual: bytes.len(),
            minimum: offset + 2,
        })?;
    Ok(i16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, BextError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(BextError::ChunkTooShort {
            actual: bytes.len(),
            minimum: offset + 8,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn write_i16_le(out: &mut [u8], offset: usize, value: i16) {
    let encoded = value.to_le_bytes();
    out[offset..offset + 2].copy_from_slice(&encoded);
}

fn copy_ascii_field(dest: &mut [u8], value: &str) {
    let bytes = value.as_bytes();
    let copy_len = bytes.len().min(dest.len());
    dest[..copy_len].copy_from_slice(&bytes[..copy_len]);
}

fn validate_fixed_ascii(field: &'static str, value: &str, max: usize) -> Result<(), BextError> {
    let bytes = value.as_bytes();
    if bytes.len() > max {
        return Err(BextError::FieldTooLong {
            field,
            len: bytes.len(),
            max,
        });
    }
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == 0 {
            return Err(BextError::EmbeddedNul { field, index });
        }
        if !byte.is_ascii() {
            return Err(BextError::InvalidAscii {
                field,
                byte: *byte,
                index,
            });
        }
    }
    Ok(())
}

fn decode_ascii_trim_nul(
    field: &'static str,
    raw: &[u8],
    strict: bool,
) -> Result<String, BextError> {
    let mut end = raw.len();
    while end > 0 && raw[end - 1] == 0 {
        end -= 1;
    }
    let trimmed = &raw[..end];
    for (index, byte) in trimmed.iter().enumerate() {
        if *byte == 0 {
            if strict {
                return Err(BextError::EmbeddedNul { field, index });
            }
            let prefix = &trimmed[..index];
            for (p_idx, p_byte) in prefix.iter().enumerate() {
                if !p_byte.is_ascii() {
                    return Err(BextError::InvalidAscii {
                        field,
                        byte: *p_byte,
                        index: p_idx,
                    });
                }
            }
            return String::from_utf8(prefix.to_vec()).map_err(|_| BextError::InvalidAscii {
                field,
                byte: *byte,
                index,
            });
        }
        if !byte.is_ascii() {
            return Err(BextError::InvalidAscii {
                field,
                byte: *byte,
                index,
            });
        }
    }
    String::from_utf8(trimmed.to_vec()).map_err(|_| BextError::InvalidAscii {
        field,
        byte: trimmed.first().copied().unwrap_or(0),
        index: 0,
    })
}

fn validate_reserved(reserved: &[u8; RESERVED_LEN]) -> Result<(), BextError> {
    for (index, value) in reserved.iter().enumerate() {
        if *value != 0 {
            return Err(BextError::NonZeroReserved {
                index,
                value: *value,
            });
        }
    }
    Ok(())
}

fn validate_version_fields(
    version: BextVersion,
    umid: &[u8; UMID_LEN],
    loudness: BextLoudness,
) -> Result<(), BextError> {
    match version {
        BextVersion::V0 => {
            if umid.iter().any(|b| *b != 0) {
                return Err(BextError::NonZeroV0Umid);
            }
            if !loudness.is_all_zero() {
                return Err(BextError::NonZeroLegacyLoudness { version: 0 });
            }
        }
        BextVersion::V1 => {
            if !loudness.is_all_zero() {
                return Err(BextError::NonZeroLegacyLoudness { version: 1 });
            }
        }
        BextVersion::V2 => {
            if loudness.loudness_range != LOUDNESS_UNSPECIFIED && loudness.loudness_range < 0 {
                return Err(BextError::InvalidLoudnessRange {
                    value: loudness.loudness_range,
                });
            }
        }
    }
    Ok(())
}

fn validate_coding_history(history: &str) -> Result<(), BextError> {
    let bytes = history.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 {
            return Err(BextError::EmbeddedNul {
                field: "coding_history",
                index: i,
            });
        }
        if !b.is_ascii() {
            return Err(BextError::InvalidAscii {
                field: "coding_history",
                byte: b,
                index: i,
            });
        }
        if b == b'\r' {
            if i + 1 >= bytes.len() || bytes[i + 1] != b'\n' {
                return Err(BextError::InvalidCodingHistoryLineEnding { index: i });
            }
            i += 2;
            continue;
        }
        if b == b'\n' {
            return Err(BextError::InvalidCodingHistoryLineEnding { index: i });
        }
        i += 1;
    }
    Ok(())
}

fn validate_date(value: &str) -> Result<(), BextError> {
    let bytes = value.as_bytes();
    if bytes.len() != ORIGINATION_DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(BextError::InvalidDateFormat {
            value: value.to_string(),
        });
    }
    let year = parse_digits_u32(bytes, 0, 4).ok_or_else(|| BextError::InvalidDateFormat {
        value: value.to_string(),
    })?;
    let month = parse_digits_u32(bytes, 5, 2).ok_or_else(|| BextError::InvalidDateFormat {
        value: value.to_string(),
    })?;
    let day = parse_digits_u32(bytes, 8, 2).ok_or_else(|| BextError::InvalidDateFormat {
        value: value.to_string(),
    })?;

    if year == 0 || !(1..=12).contains(&month) {
        return Err(BextError::InvalidDateValue {
            value: value.to_string(),
        });
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return Err(BextError::InvalidDateValue {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_time(value: &str) -> Result<(), BextError> {
    let bytes = value.as_bytes();
    if bytes.len() != ORIGINATION_TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
        return Err(BextError::InvalidTimeFormat {
            value: value.to_string(),
        });
    }
    let hour = parse_digits_u32(bytes, 0, 2).ok_or_else(|| BextError::InvalidTimeFormat {
        value: value.to_string(),
    })?;
    let minute = parse_digits_u32(bytes, 3, 2).ok_or_else(|| BextError::InvalidTimeFormat {
        value: value.to_string(),
    })?;
    let second = parse_digits_u32(bytes, 6, 2).ok_or_else(|| BextError::InvalidTimeFormat {
        value: value.to_string(),
    })?;

    if hour > 23 || minute > 59 || second > 59 {
        return Err(BextError::InvalidTimeValue {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn parse_digits_u32(bytes: &[u8], start: usize, len: usize) -> Option<u32> {
    let mut acc = 0u32;
    for b in bytes.get(start..start + len)? {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc * 10 + u32::from(*b - b'0');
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

#[cfg(test)]
mod tests;
