use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BEXT_MIN_LEN: usize = 602;
const DESC_START: usize = 0;
const DESC_LEN: usize = 256;
const ORIG_START: usize = 256;
const ORIG_LEN: usize = 32;
const ORIG_REF_START: usize = 288;
const ORIG_REF_LEN: usize = 32;
const DATE_START: usize = 320;
const DATE_LEN: usize = 10;
const TIME_START: usize = 330;
const TIME_LEN: usize = 8;
const TIME_REF_LOW_START: usize = 338;
const TIME_REF_HIGH_START: usize = 342;
const VERSION_START: usize = 346;
const UMID_START: usize = 348;
const UMID_LEN: usize = 64;
const UMID_BASIC_LEN: usize = 32;
const LOUDNESS_VALUE_START: usize = 412;
const LOUDNESS_RANGE_START: usize = 414;
const MAX_TRUE_PEAK_START: usize = 416;
const MAX_MOMENTARY_START: usize = 418;
const MAX_SHORT_TERM_START: usize = 420;
const RESERVED_START: usize = 422;
const RESERVED_LEN: usize = 180;
const LOUDNESS_UNSET_SENTINEL: i16 = 0x7FFF;
const SECONDS_PER_DAY: u64 = 86_400;
const UMID_UL_PREFIX: [u8; 8] = [0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01, 0x05];
const UMID_UL_MIN_BYTE10: u8 = 0x01;
const MIN_LUFS_X100: i16 = -7000;
const MAX_LUFS_X100: i16 = 0;
const MIN_LRA_X100: i16 = 0;
const MAX_LRA_X100: i16 = 6000;
const MIN_TRUE_PEAK_X100: i16 = -9000;
const MAX_TRUE_PEAK_X100: i16 = 1200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfError {
    ChunkTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidVersion {
        version: u16,
    },
    InvalidOriginationDate {
        raw: String,
    },
    InvalidOriginationTime {
        raw: String,
    },
    NonAsciiField {
        field: &'static str,
        byte: u8,
        offset: usize,
    },
    ReservedNotZero {
        offset: usize,
        byte: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimeReference {
        samples: u64,
        sample_rate_hz: u32,
    },
    InvalidUmidLength {
        actual: usize,
    },
    InvalidUmidUniversalLabel {
        prefix: [u8; 12],
    },
    MissingV2LoudnessMetadata,
    LoudnessOutOfRange {
        field: &'static str,
        scaled_value: i16,
        min: i16,
        max: i16,
    },
    InvalidCodingHistoryLine {
        line_index: usize,
        detail: &'static str,
    },
    DuplicateCodingHistoryKey {
        key: String,
        first_line: usize,
        second_line: usize,
    },
    MissingRequiredProfileField {
        field: &'static str,
    },
}

impl fmt::Display for BwfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort { actual, minimum } => {
                write!(
                    f,
                    "bext 块长度不足：实际 {actual} 字节，最小要求 {minimum} 字节"
                )
            }
            Self::InvalidVersion { version } => {
                write!(f, "不支持的 bext 版本号：{version}（仅支持 0、1、2）")
            }
            Self::InvalidOriginationDate { raw } => {
                write!(f, "创建日期格式无效：{raw}（要求 YYYY-MM-DD 合法日期）")
            }
            Self::InvalidOriginationTime { raw } => {
                write!(f, "创建时间格式无效：{raw}（要求 HH:MM:SS 合法时间）")
            }
            Self::NonAsciiField {
                field,
                byte,
                offset,
            } => {
                write!(
                    f,
                    "字段 {field} 在偏移 {offset} 处包含非 ASCII 字节 0x{byte:02X}"
                )
            }
            Self::ReservedNotZero { offset, byte } => {
                write!(f, "保留区在偏移 {offset} 处存在非零字节 0x{byte:02X}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz（必须大于 0）")
            }
            Self::InvalidTimeReference {
                samples,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "时间参考采样偏移 {samples} 超出 24 小时范围（采样率 {sample_rate_hz} Hz）"
                )
            }
            Self::InvalidUmidLength { actual } => {
                write!(f, "UMID 长度无效：{actual} 字节（仅支持 0、32 或 64 字节）")
            }
            Self::InvalidUmidUniversalLabel { prefix } => {
                write!(f, "UMID 通用标签前缀无效：{:02X?}", prefix)
            }
            Self::MissingV2LoudnessMetadata => {
                write!(f, "bext v2 要求至少包含综合响度（LoudnessValue）元数据")
            }
            Self::LoudnessOutOfRange {
                field,
                scaled_value,
                min,
                max,
            } => {
                write!(
                    f,
                    "响度字段 {field} 超出有效范围：当前值 {scaled_value}，允许区间 [{min}, {max}]"
                )
            }
            Self::InvalidCodingHistoryLine { line_index, detail } => {
                write!(f, "CodingHistory 第 {line_index} 行格式错误：{detail}")
            }
            Self::DuplicateCodingHistoryKey {
                key,
                first_line,
                second_line,
            } => {
                write!(
                    f,
                    "CodingHistory 键 {key} 重复出现（第 {first_line} 行与第 {second_line} 行）"
                )
            }
            Self::MissingRequiredProfileField { field } => {
                write!(f, "响度规范校验缺少必需字段：{field}")
            }
        }
    }
}

impl std::error::Error for BwfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BwfVersion {
    V0,
    V1,
    V2,
}

impl BwfVersion {
    pub fn from_u16(raw: u16) -> Result<Self, BwfError> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            version => Err(BwfError::InvalidVersion { version }),
        }
    }

    pub fn to_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BwfOriginationDateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl BwfOriginationDateTime {
    pub fn parse_parts(date_bytes: &[u8], time_bytes: &[u8]) -> Result<Self, BwfError> {
        let date_str = parse_fixed_ascii_raw(date_bytes, "OriginationDate")?;
        let time_str = parse_fixed_ascii_raw(time_bytes, "OriginationTime")?;
        let d = date_str.as_bytes();
        if d.len() != 10 || d[4] != b'-' || d[7] != b'-' {
            return Err(BwfError::InvalidOriginationDate { raw: date_str });
        }
        let year = parse_digits_u16(&d[0..4]).ok_or_else(|| BwfError::InvalidOriginationDate {
            raw: date_str.clone(),
        })?;
        let month = parse_digits_u8(&d[5..7]).ok_or_else(|| BwfError::InvalidOriginationDate {
            raw: date_str.clone(),
        })?;
        let day = parse_digits_u8(&d[8..10]).ok_or_else(|| BwfError::InvalidOriginationDate {
            raw: date_str.clone(),
        })?;
        if !is_valid_calendar_date(year, month, day) {
            return Err(BwfError::InvalidOriginationDate { raw: date_str });
        }

        let t = time_str.as_bytes();
        if t.len() != 8 || t[2] != b':' || t[5] != b':' {
            return Err(BwfError::InvalidOriginationTime { raw: time_str });
        }
        let hour = parse_digits_u8(&t[0..2]).ok_or_else(|| BwfError::InvalidOriginationTime {
            raw: time_str.clone(),
        })?;
        let minute = parse_digits_u8(&t[3..5]).ok_or_else(|| BwfError::InvalidOriginationTime {
            raw: time_str.clone(),
        })?;
        let second = parse_digits_u8(&t[6..8]).ok_or_else(|| BwfError::InvalidOriginationTime {
            raw: time_str.clone(),
        })?;
        if hour > 23 || minute > 59 || second > 59 {
            return Err(BwfError::InvalidOriginationTime { raw: time_str });
        }

        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    pub fn format_date(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn format_time(self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BwfTimeReference {
    pub samples: u64,
}

impl BwfTimeReference {
    pub fn from_le_parts(low: u32, high: u32) -> Self {
        Self {
            samples: (u64::from(high) << 32) | u64::from(low),
        }
    }

    pub fn to_le_parts(self) -> (u32, u32) {
        let low = (self.samples & 0xFFFF_FFFF) as u32;
        let high = (self.samples >> 32) as u32;
        (low, high)
    }

    pub fn validate_within_day(self, sample_rate_hz: u32) -> Result<(), BwfError> {
        if sample_rate_hz == 0 {
            return Err(BwfError::InvalidSampleRate { sample_rate_hz });
        }
        let max_samples = u64::from(sample_rate_hz).saturating_mul(SECONDS_PER_DAY);
        if self.samples > max_samples {
            return Err(BwfError::InvalidTimeReference {
                samples: self.samples,
                sample_rate_hz,
            });
        }
        Ok(())
    }

    pub fn duration_seconds(self, sample_rate_hz: u32) -> Result<f64, BwfError> {
        self.validate_within_day(sample_rate_hz)?;
        Ok(self.samples as f64 / f64::from(sample_rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfUmid {
    Empty,
    Basic([u8; 32]),
    Extended([u8; 64]),
}

impl BwfUmid {
    pub fn from_bext_field(field: &[u8]) -> Result<Self, BwfError> {
        if field.len() != UMID_LEN {
            return Err(BwfError::InvalidUmidLength {
                actual: field.len(),
            });
        }
        if field.iter().all(|&b| b == 0) {
            return Ok(Self::Empty);
        }
        let tail_zero = field[UMID_BASIC_LEN..].iter().all(|&b| b == 0);
        if tail_zero {
            let mut basic = [0u8; 32];
            basic.copy_from_slice(&field[..UMID_BASIC_LEN]);
            return Ok(Self::Basic(basic));
        }
        let mut ext = [0u8; 64];
        ext.copy_from_slice(field);
        Ok(Self::Extended(ext))
    }

    pub fn to_bext_field(&self) -> [u8; 64] {
        let mut out = [0u8; 64];
        match self {
            Self::Empty => {}
            Self::Basic(basic) => {
                out[..UMID_BASIC_LEN].copy_from_slice(basic);
            }
            Self::Extended(ext) => {
                out.copy_from_slice(ext);
            }
        }
        out
    }

    pub fn validate_smpte_ul(&self) -> Result<(), BwfError> {
        let raw = match self {
            Self::Empty => return Ok(()),
            Self::Basic(b) => &b[..12],
            Self::Extended(e) => &e[..12],
        };
        let mut prefix = [0u8; 12];
        prefix.copy_from_slice(raw);
        let prefix_match =
            prefix[..8] == UMID_UL_PREFIX && prefix[8] == UMID_UL_MIN_BYTE10 && prefix[9] == 0x01;
        if !prefix_match {
            return Err(BwfError::InvalidUmidUniversalLabel { prefix });
        }
        Ok(())
    }

    pub fn to_hex(&self) -> String {
        let slice: &[u8] = match self {
            Self::Empty => &[],
            Self::Basic(b) => b.as_slice(),
            Self::Extended(e) => e.as_slice(),
        };
        let mut s = String::with_capacity(slice.len() * 2);
        for byte in slice {
            use fmt::Write as _;
            let _ = write!(&mut s, "{byte:02X}");
        }
        s
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Basic(_) => "basic-32",
            Self::Extended(_) => "extended-64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BwfLoudnessMetadata {
    pub integrated_lufs_x100: Option<i16>,
    pub loudness_range_lu_x100: Option<i16>,
    pub max_true_peak_dbtp_x100: Option<i16>,
    pub max_momentary_lufs_x100: Option<i16>,
    pub max_short_term_lufs_x100: Option<i16>,
}

impl BwfLoudnessMetadata {
    pub fn empty() -> Self {
        Self {
            integrated_lufs_x100: None,
            loudness_range_lu_x100: None,
            max_true_peak_dbtp_x100: None,
            max_momentary_lufs_x100: None,
            max_short_term_lufs_x100: None,
        }
    }

    pub fn has_any(&self) -> bool {
        self.integrated_lufs_x100.is_some()
            || self.loudness_range_lu_x100.is_some()
            || self.max_true_peak_dbtp_x100.is_some()
            || self.max_momentary_lufs_x100.is_some()
            || self.max_short_term_lufs_x100.is_some()
    }

    pub fn validate_ranges(&self) -> Result<(), BwfError> {
        check_optional_range(
            "LoudnessValue",
            self.integrated_lufs_x100,
            MIN_LUFS_X100,
            MAX_LUFS_X100,
        )?;
        check_optional_range(
            "LoudnessRange",
            self.loudness_range_lu_x100,
            MIN_LRA_X100,
            MAX_LRA_X100,
        )?;
        check_optional_range(
            "MaxTruePeakLevel",
            self.max_true_peak_dbtp_x100,
            MIN_TRUE_PEAK_X100,
            MAX_TRUE_PEAK_X100,
        )?;
        check_optional_range(
            "MaxMomentaryLoudness",
            self.max_momentary_lufs_x100,
            MIN_LUFS_X100,
            MAX_LUFS_X100,
        )?;
        check_optional_range(
            "MaxShortTermLoudness",
            self.max_short_term_lufs_x100,
            MIN_LUFS_X100,
            MAX_LUFS_X100,
        )?;
        Ok(())
    }

    pub fn evaluate_profile(
        &self,
        profile: LoudnessProfile,
    ) -> Result<LoudnessComplianceReport, BwfError> {
        self.validate_ranges()?;
        let integrated =
            self.integrated_lufs_x100
                .ok_or(BwfError::MissingRequiredProfileField {
                    field: "LoudnessValue",
                })?;
        let true_peak =
            self.max_true_peak_dbtp_x100
                .ok_or(BwfError::MissingRequiredProfileField {
                    field: "MaxTruePeakLevel",
                })?;

        let (target_lufs, tol_lufs, max_tp) = match profile {
            LoudnessProfile::EbuR128Broadcast => (-2300i16, 50i16, -100i16),
            LoudnessProfile::AtscA85 => (-2400i16, 200i16, -200i16),
            LoudnessProfile::StreamingStandard => (-1400i16, 100i16, -100i16),
        };

        let mut issues = Vec::new();
        let diff = integrated.saturating_sub(target_lufs).abs();
        if diff > tol_lufs {
            issues.push(format!(
                "综合响度偏差过大：当前 {:.2} LUFS，目标 {:.2} +/- {:.2} LUFS",
                f64::from(integrated) / 100.0,
                f64::from(target_lufs) / 100.0,
                f64::from(tol_lufs) / 100.0
            ));
        }
        if true_peak > max_tp {
            issues.push(format!(
                "最大真峰值超标：当前 {:.2} dBTP，上限 {:.2} dBTP",
                f64::from(true_peak) / 100.0,
                f64::from(max_tp) / 100.0
            ));
        }

        let mut summary = BTreeMap::new();
        summary.insert(
            "integrated_lufs".to_string(),
            format!("{:.2}", f64::from(integrated) / 100.0),
        );
        summary.insert(
            "max_true_peak_dbtp".to_string(),
            format!("{:.2}", f64::from(true_peak) / 100.0),
        );
        if let Some(lra) = self.loudness_range_lu_x100 {
            summary.insert(
                "loudness_range_lu".to_string(),
                format!("{:.2}", f64::from(lra) / 100.0),
            );
        }
        if let Some(mom) = self.max_momentary_lufs_x100 {
            summary.insert(
                "max_momentary_lufs".to_string(),
                format!("{:.2}", f64::from(mom) / 100.0),
            );
        }
        if let Some(st) = self.max_short_term_lufs_x100 {
            summary.insert(
                "max_short_term_lufs".to_string(),
                format!("{:.2}", f64::from(st) / 100.0),
            );
        }

        Ok(LoudnessComplianceReport {
            profile,
            compliant: issues.is_empty(),
            issues,
            summary,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessProfile {
    EbuR128Broadcast,
    AtscA85,
    StreamingStandard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoudnessComplianceReport {
    pub profile: LoudnessProfile,
    pub compliant: bool,
    pub issues: Vec<String>,
    pub summary: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub line_index: usize,
    pub key: String,
    pub value: String,
}

pub fn parse_coding_history(raw: &[u8]) -> Result<Vec<CodingHistoryEntry>, BwfError> {
    let trimmed = trim_trailing_nuls(raw);
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    for (idx, &b) in trimmed.iter().enumerate() {
        if !b.is_ascii() {
            return Err(BwfError::NonAsciiField {
                field: "CodingHistory",
                byte: b,
                offset: BEXT_MIN_LEN + idx,
            });
        }
    }
    let text = std::str::from_utf8(trimmed).map_err(|_| BwfError::InvalidCodingHistoryLine {
        line_index: 0,
        detail: "无法按 UTF-8 解析",
    })?;

    let mut entries = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, raw_line) in text.split('\n').enumerate() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let line_num = idx + 1;
        let eq_pos = line.find('=').ok_or(BwfError::InvalidCodingHistoryLine {
            line_index: line_num,
            detail: "缺少 '=' 分隔符",
        })?;
        let key = line[..eq_pos].trim();
        let value = line[eq_pos + 1..].trim();
        if key.is_empty() {
            return Err(BwfError::InvalidCodingHistoryLine {
                line_index: line_num,
                detail: "键名不能为空",
            });
        }
        let key_upper = key.to_ascii_uppercase();
        if let Some(&first_line) = seen.get(&key_upper) {
            return Err(BwfError::DuplicateCodingHistoryKey {
                key: key_upper,
                first_line,
                second_line: line_num,
            });
        }
        seen.insert(key_upper.clone(), line_num);
        entries.push(CodingHistoryEntry {
            line_index: line_num,
            key: key_upper,
            value: value.to_string(),
        });
    }
    Ok(entries)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_datetime: BwfOriginationDateTime,
    pub time_reference: BwfTimeReference,
    pub version: BwfVersion,
    pub umid: BwfUmid,
    pub loudness: BwfLoudnessMetadata,
    pub reserved: [u8; RESERVED_LEN],
    pub coding_history: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextValidationReport {
    pub version: BwfVersion,
    pub umid_kind: &'static str,
    pub time_reference_samples: u64,
    pub duration_seconds_text: String,
    pub fields_present: BTreeSet<String>,
    pub metrics: BTreeMap<String, String>,
}

impl BextChunk {
    pub fn parse_bext(data: &[u8], strict_reserved: bool) -> Result<Self, BwfError> {
        if data.len() < BEXT_MIN_LEN {
            return Err(BwfError::ChunkTooShort {
                actual: data.len(),
                minimum: BEXT_MIN_LEN,
            });
        }

        let description = parse_fixed_ascii_field(
            &data[DESC_START..DESC_START + DESC_LEN],
            "Description",
            DESC_START,
        )?;
        let originator = parse_fixed_ascii_field(
            &data[ORIG_START..ORIG_START + ORIG_LEN],
            "Originator",
            ORIG_START,
        )?;
        let originator_reference = parse_fixed_ascii_field(
            &data[ORIG_REF_START..ORIG_REF_START + ORIG_REF_LEN],
            "OriginatorReference",
            ORIG_REF_START,
        )?;
        let origination_datetime = BwfOriginationDateTime::parse_parts(
            &data[DATE_START..DATE_START + DATE_LEN],
            &data[TIME_START..TIME_START + TIME_LEN],
        )?;

        let low = read_u32_le(data, TIME_REF_LOW_START);
        let high = read_u32_le(data, TIME_REF_HIGH_START);
        let time_reference = BwfTimeReference::from_le_parts(low, high);
        let version = BwfVersion::from_u16(read_u16_le(data, VERSION_START))?;
        let umid = BwfUmid::from_bext_field(&data[UMID_START..UMID_START + UMID_LEN])?;

        let loudness = BwfLoudnessMetadata {
            integrated_lufs_x100: decode_loudness_i16(read_i16_le(data, LOUDNESS_VALUE_START)),
            loudness_range_lu_x100: decode_loudness_i16(read_i16_le(data, LOUDNESS_RANGE_START)),
            max_true_peak_dbtp_x100: decode_loudness_i16(read_i16_le(data, MAX_TRUE_PEAK_START)),
            max_momentary_lufs_x100: decode_loudness_i16(read_i16_le(data, MAX_MOMENTARY_START)),
            max_short_term_lufs_x100: decode_loudness_i16(read_i16_le(data, MAX_SHORT_TERM_START)),
        };

        let mut reserved = [0u8; RESERVED_LEN];
        reserved.copy_from_slice(&data[RESERVED_START..RESERVED_START + RESERVED_LEN]);
        if strict_reserved {
            for (idx, &byte) in reserved.iter().enumerate() {
                if byte != 0 {
                    return Err(BwfError::ReservedNotZero {
                        offset: RESERVED_START + idx,
                        byte,
                    });
                }
            }
        }

        let history_raw = &data[BEXT_MIN_LEN..];
        let coding_history = if history_raw.is_empty() {
            String::new()
        } else {
            let trimmed = trim_trailing_nuls(history_raw);
            for (idx, &b) in trimmed.iter().enumerate() {
                if !b.is_ascii() {
                    return Err(BwfError::NonAsciiField {
                        field: "CodingHistory",
                        byte: b,
                        offset: BEXT_MIN_LEN + idx,
                    });
                }
            }
            String::from_utf8(trimmed.to_vec()).map_err(|_| BwfError::InvalidCodingHistoryLine {
                line_index: 0,
                detail: "无法按 UTF-8 解码",
            })?
        };

        Ok(Self {
            description,
            originator,
            originator_reference,
            origination_datetime,
            time_reference,
            version,
            umid,
            loudness,
            reserved,
            coding_history,
        })
    }

    pub fn encode_bext(&self) -> Vec<u8> {
        let mut out = vec![0u8; BEXT_MIN_LEN];
        write_fixed_ascii(
            &mut out[DESC_START..DESC_START + DESC_LEN],
            &self.description,
        );
        write_fixed_ascii(
            &mut out[ORIG_START..ORIG_START + ORIG_LEN],
            &self.originator,
        );
        write_fixed_ascii(
            &mut out[ORIG_REF_START..ORIG_REF_START + ORIG_REF_LEN],
            &self.originator_reference,
        );
        let date_str = self.origination_datetime.format_date();
        let time_str = self.origination_datetime.format_time();
        write_fixed_ascii(&mut out[DATE_START..DATE_START + DATE_LEN], &date_str);
        write_fixed_ascii(&mut out[TIME_START..TIME_START + TIME_LEN], &time_str);

        let (low, high) = self.time_reference.to_le_parts();
        out[TIME_REF_LOW_START..TIME_REF_LOW_START + 4].copy_from_slice(&low.to_le_bytes());
        out[TIME_REF_HIGH_START..TIME_REF_HIGH_START + 4].copy_from_slice(&high.to_le_bytes());
        out[VERSION_START..VERSION_START + 2].copy_from_slice(&self.version.to_u16().to_le_bytes());

        let umid_raw = self.umid.to_bext_field();
        out[UMID_START..UMID_START + UMID_LEN].copy_from_slice(&umid_raw);

        out[LOUDNESS_VALUE_START..LOUDNESS_VALUE_START + 2].copy_from_slice(
            &encode_loudness_i16(self.loudness.integrated_lufs_x100).to_le_bytes(),
        );
        out[LOUDNESS_RANGE_START..LOUDNESS_RANGE_START + 2].copy_from_slice(
            &encode_loudness_i16(self.loudness.loudness_range_lu_x100).to_le_bytes(),
        );
        out[MAX_TRUE_PEAK_START..MAX_TRUE_PEAK_START + 2].copy_from_slice(
            &encode_loudness_i16(self.loudness.max_true_peak_dbtp_x100).to_le_bytes(),
        );
        out[MAX_MOMENTARY_START..MAX_MOMENTARY_START + 2].copy_from_slice(
            &encode_loudness_i16(self.loudness.max_momentary_lufs_x100).to_le_bytes(),
        );
        out[MAX_SHORT_TERM_START..MAX_SHORT_TERM_START + 2].copy_from_slice(
            &encode_loudness_i16(self.loudness.max_short_term_lufs_x100).to_le_bytes(),
        );

        out[RESERVED_START..RESERVED_START + RESERVED_LEN].copy_from_slice(&self.reserved);

        if !self.coding_history.is_empty() {
            out.extend_from_slice(self.coding_history.as_bytes());
        }
        out
    }

    pub fn validate_bext(
        &self,
        sample_rate_hz: u32,
        require_v2_loudness: bool,
        check_umid_ul: bool,
    ) -> Result<BextValidationReport, BwfError> {
        let secs = self.time_reference.duration_seconds(sample_rate_hz)?;
        if check_umid_ul {
            self.umid.validate_smpte_ul()?;
        }
        self.loudness.validate_ranges()?;
        if require_v2_loudness
            && self.version == BwfVersion::V2
            && self.loudness.integrated_lufs_x100.is_none()
        {
            return Err(BwfError::MissingV2LoudnessMetadata);
        }

        let history_entries = parse_coding_history(self.coding_history.as_bytes())?;

        let mut fields_present = BTreeSet::new();
        if !self.description.is_empty() {
            fields_present.insert("Description".to_string());
        }
        if !self.originator.is_empty() {
            fields_present.insert("Originator".to_string());
        }
        if !self.originator_reference.is_empty() {
            fields_present.insert("OriginatorReference".to_string());
        }
        if self.umid != BwfUmid::Empty {
            fields_present.insert("UMID".to_string());
        }
        if self.loudness.has_any() {
            fields_present.insert("Loudness".to_string());
        }
        if !history_entries.is_empty() {
            fields_present.insert("CodingHistory".to_string());
        }

        let mut metrics = BTreeMap::new();
        metrics.insert("version".to_string(), self.version.to_u16().to_string());
        metrics.insert("sample_rate_hz".to_string(), sample_rate_hz.to_string());
        metrics.insert(
            "coding_history_entries".to_string(),
            history_entries.len().to_string(),
        );
        if let Some(lufs) = self.loudness.integrated_lufs_x100 {
            metrics.insert(
                "integrated_lufs".to_string(),
                format!("{:.2}", f64::from(lufs) / 100.0),
            );
        }

        Ok(BextValidationReport {
            version: self.version,
            umid_kind: self.umid.kind_name(),
            time_reference_samples: self.time_reference.samples,
            duration_seconds_text: format!("{secs:.6}"),
            fields_present,
            metrics,
        })
    }
}

fn check_optional_range(
    field: &'static str,
    val: Option<i16>,
    min: i16,
    max: i16,
) -> Result<(), BwfError> {
    if let Some(v) = val
        && (v < min || v > max)
    {
        return Err(BwfError::LoudnessOutOfRange {
            field,
            scaled_value: v,
            min,
            max,
        });
    }
    Ok(())
}

fn decode_loudness_i16(raw: i16) -> Option<i16> {
    if raw == LOUDNESS_UNSET_SENTINEL {
        None
    } else {
        Some(raw)
    }
}

fn encode_loudness_i16(val: Option<i16>) -> i16 {
    match val {
        Some(v) => v,
        None => LOUDNESS_UNSET_SENTINEL,
    }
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

fn trim_trailing_nuls(slice: &[u8]) -> &[u8] {
    let mut end = slice.len();
    while end > 0 && slice[end - 1] == 0 {
        end -= 1;
    }
    &slice[..end]
}

fn parse_fixed_ascii_field(
    slice: &[u8],
    field: &'static str,
    base_offset: usize,
) -> Result<String, BwfError> {
    let mut end = slice.len();
    for (idx, &b) in slice.iter().enumerate() {
        if b == 0 {
            end = idx;
            break;
        }
        if !b.is_ascii() {
            return Err(BwfError::NonAsciiField {
                field,
                byte: b,
                offset: base_offset + idx,
            });
        }
    }
    String::from_utf8(slice[..end].to_vec()).map_err(|_| BwfError::NonAsciiField {
        field,
        byte: 0xFF,
        offset: base_offset,
    })
}

fn parse_fixed_ascii_raw(slice: &[u8], field: &'static str) -> Result<String, BwfError> {
    parse_fixed_ascii_field(slice, field, 0)
}

fn write_fixed_ascii(dst: &mut [u8], value: &str) {
    let bytes = value.as_bytes();
    let count = bytes.len().min(dst.len());
    dst[..count].copy_from_slice(&bytes[..count]);
}

fn parse_digits_u16(slice: &[u8]) -> Option<u16> {
    let mut acc: u16 = 0;
    for &b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u16::from(b - b'0'))?;
    }
    Some(acc)
}

fn parse_digits_u8(slice: &[u8]) -> Option<u8> {
    let mut acc: u8 = 0;
    for &b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(b - b'0')?;
    }
    Some(acc)
}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn is_valid_calendar_date(year: u16, month: u8, day: u8) -> bool {
    if year == 0 || month == 0 || month > 12 || day == 0 {
        return false;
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
        _ => return false,
    };
    day <= max_day
}

#[cfg(test)]
mod tests;
