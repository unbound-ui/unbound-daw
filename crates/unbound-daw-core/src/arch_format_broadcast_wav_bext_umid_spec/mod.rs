use std::collections::{BTreeMap, BTreeSet};

const BEXT_MIN_HEADER_LEN: usize = 602;
const BEXT_DESCRIPTION_OFF: usize = 0;
const BEXT_DESCRIPTION_LEN: usize = 256;
const BEXT_ORIGINATOR_OFF: usize = 256;
const BEXT_ORIGINATOR_LEN: usize = 32;
const BEXT_ORIGINATOR_REF_OFF: usize = 288;
const BEXT_ORIGINATOR_REF_LEN: usize = 32;
const BEXT_DATE_OFF: usize = 320;
const BEXT_DATE_LEN: usize = 10;
const BEXT_TIME_OFF: usize = 330;
const BEXT_TIME_LEN: usize = 8;
const BEXT_TIME_REF_LOW_OFF: usize = 338;
const BEXT_TIME_REF_HIGH_OFF: usize = 342;
const BEXT_VERSION_OFF: usize = 346;
const BEXT_UMID_OFF: usize = 348;
const BEXT_UMID_LEN: usize = 64;
const BEXT_LOUDNESS_VALUE_OFF: usize = 412;
const BEXT_LOUDNESS_RANGE_OFF: usize = 414;
const BEXT_MAX_TRUE_PEAK_OFF: usize = 416;
const BEXT_MAX_MOMENTARY_OFF: usize = 418;
const BEXT_MAX_SHORT_TERM_OFF: usize = 420;
const BEXT_RESERVED_OFF: usize = 422;
const BEXT_RESERVED_LEN: usize = 180;
const BEXT_V1_RESERVED_OFF: usize = 412;
const BEXT_V1_RESERVED_LEN: usize = 190;
const MAX_CODING_HISTORY_LEN: usize = 65_536;
const SECONDS_PER_DAY: u64 = 86_400;
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_MINUTE: u64 = 60;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_MAX_OFFSET_DAYS: u64 = 7;

const SMPTE_UL_PREFIX: [u8; 7] = [0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01];
const UMID_BASIC_LEN_INDICATOR: u8 = 0x13;
const UMID_EXTENDED_LEN_INDICATOR: u8 = 0x33;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BwfVersion {
    V0,
    V1,
    V2,
    Unknown(u16),
}

impl BwfVersion {
    pub fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::V0,
            1 => Self::V1,
            2 => Self::V2,
            other => Self::Unknown(other),
        }
    }

    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
            Self::Unknown(raw) => raw,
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
pub enum UmidStatus {
    Absent,
    Basic32Valid,
    Extended64Valid,
    InvalidUniversalLabel,
    InvalidLengthOrPadding,
    EmptyInstance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteUmid {
    pub raw: [u8; BEXT_UMID_LEN],
}

impl SmpteUmid {
    pub fn zeroed() -> Self {
        Self {
            raw: [0u8; BEXT_UMID_LEN],
        }
    }

    pub fn is_all_zero(&self) -> bool {
        self.raw.iter().all(|b| *b == 0)
    }

    pub fn has_valid_universal_label(&self) -> bool {
        if self.raw[..7] != SMPTE_UL_PREFIX {
            return false;
        }
        let version_byte = self.raw[7];
        if !(0x01..=0x05).contains(&version_byte) {
            return false;
        }
        let class_ok = self.raw[8] == 0x01 && self.raw[9] == 0x01;
        let kind_ok = matches!(self.raw[10], 0x0D | 0x0F | 0x01);
        class_ok && kind_ok
    }

    pub fn length_indicator(&self) -> u8 {
        self.raw[12]
    }

    pub fn classify(&self) -> UmidStatus {
        if self.is_all_zero() {
            return UmidStatus::Absent;
        }
        if !self.has_valid_universal_label() {
            return UmidStatus::InvalidUniversalLabel;
        }
        let indicator = self.length_indicator();
        if indicator == UMID_BASIC_LEN_INDICATOR {
            let tail_zero = self.raw[32..].iter().all(|b| *b == 0);
            if !tail_zero {
                return UmidStatus::InvalidLengthOrPadding;
            }
            let body_nonzero = self.raw[13..32].iter().any(|b| *b != 0);
            if !body_nonzero {
                return UmidStatus::EmptyInstance;
            }
            return UmidStatus::Basic32Valid;
        }
        if indicator == UMID_EXTENDED_LEN_INDICATOR {
            let body_nonzero = self.raw[13..32].iter().any(|b| *b != 0);
            if !body_nonzero {
                return UmidStatus::EmptyInstance;
            }
            let sig_nonzero = self.raw[32..64].iter().any(|b| *b != 0);
            if !sig_nonzero {
                return UmidStatus::InvalidLengthOrPadding;
            }
            return UmidStatus::Extended64Valid;
        }
        UmidStatus::InvalidLengthOrPadding
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingHistoryEntry {
    pub index: usize,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationRuleCode {
    ChunkTooShort,
    NonAsciiField,
    InvalidOriginationDate,
    InvalidOriginationTime,
    InvalidSampleRate,
    TimeReferenceOverflow,
    TimeReferenceMismatch,
    UnsupportedVersion,
    UmidMissingForVersion,
    UmidPresentInV0,
    UmidInvalidFormat,
    ReservedBytesNonZero,
    CodingHistoryTooLong,
    CodingHistoryMissing,
    CodingHistoryMalformed,
    CodingHistoryUnknownKey,
    CodingHistoryDuplicateKey,
    CodingHistoryLineEnding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: ValidationRuleCode,
    pub field: &'static str,
    pub message: String,
}

impl ValidationIssue {
    fn new(code: ValidationRuleCode, field: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            field,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextValidationConfig {
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub max_time_reference_days: u64,
    pub require_umid_for_v1_plus: bool,
    pub require_coding_history: bool,
    pub strict_reserved_zero: bool,
    pub enforce_crlf_line_endings: bool,
}

impl BextValidationConfig {
    pub fn default_broadcast() -> Self {
        Self {
            min_sample_rate: MIN_SAMPLE_RATE_HZ,
            max_sample_rate: MAX_SAMPLE_RATE_HZ,
            max_time_reference_days: DEFAULT_MAX_OFFSET_DAYS,
            require_umid_for_v1_plus: true,
            require_coding_history: false,
            strict_reserved_zero: true,
            enforce_crlf_line_endings: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextMetadata {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub version: BwfVersion,
    pub umid: SmpteUmid,
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    pub max_momentary_loudness: i16,
    pub max_short_term_loudness: i16,
    pub coding_history_raw: String,
    pub coding_history_entries: Vec<CodingHistoryEntry>,
    pub reserved_nonzero_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeReferenceSummary {
    pub sample_rate: u32,
    pub time_reference: u64,
    pub seconds: u64,
    pub sub_second_samples: u64,
    pub hours: u64,
    pub minutes: u64,
    pub secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextValidationReport {
    pub metadata: BextMetadata,
    pub umid_status: UmidStatus,
    pub time_reference_summary: Option<TimeReferenceSummary>,
    pub issues: Vec<ValidationIssue>,
}

impl BextValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn issue_codes(&self) -> BTreeSet<ValidationRuleCode> {
        self.issues.iter().map(|item| item.code).collect()
    }
}

fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    let mut buf = [0u8; 2];
    buf.copy_from_slice(&bytes[offset..offset + 2]);
    u16::from_le_bytes(buf)
}

fn read_i16_le(bytes: &[u8], offset: usize) -> i16 {
    let mut buf = [0u8; 2];
    buf.copy_from_slice(&bytes[offset..offset + 2]);
    i16::from_le_bytes(buf)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    let mut buf = [0u8; 4];
    buf.copy_from_slice(&bytes[offset..offset + 4]);
    u32::from_le_bytes(buf)
}

fn trim_ascii_field(slice: &[u8]) -> Result<String, ()> {
    let mut end = slice.len();
    for (idx, b) in slice.iter().enumerate() {
        if *b == 0 {
            end = idx;
            break;
        }
    }
    let content = &slice[..end];
    if !content.iter().all(|b| b.is_ascii()) {
        return Err(());
    }
    let text = match core::str::from_utf8(content) {
        Ok(s) => s.trim_end_matches(' ').to_string(),
        Err(_) => return Err(()),
    };
    Ok(text)
}

fn write_ascii_field(dst: &mut [u8], value: &str) {
    let raw = value.as_bytes();
    let copy_len = raw.len().min(dst.len());
    dst[..copy_len].copy_from_slice(&raw[..copy_len]);
}

pub fn compute_time_reference_summary(
    time_reference: u64,
    sample_rate: u32,
) -> Result<TimeReferenceSummary, ValidationIssue> {
    if sample_rate == 0 {
        return Err(ValidationIssue::new(
            ValidationRuleCode::InvalidSampleRate,
            "sample_rate",
            "采样率不能为零",
        ));
    }
    let sr = u64::from(sample_rate);
    let seconds = time_reference / sr;
    let sub_second_samples = time_reference % sr;
    let hours = seconds / SECONDS_PER_HOUR;
    let minutes = (seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let secs = seconds % SECONDS_PER_MINUTE;
    Ok(TimeReferenceSummary {
        sample_rate,
        time_reference,
        seconds,
        sub_second_samples,
        hours,
        minutes,
        secs,
    })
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

pub fn parse_origination_date(date: &str) -> Result<(u16, u8, u8), ValidationIssue> {
    let bytes = date.as_bytes();
    if bytes.len() != BEXT_DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(ValidationIssue::new(
            ValidationRuleCode::InvalidOriginationDate,
            "origination_date",
            "创建日期格式须为 YYYY-MM-DD",
        ));
    }
    let year: u16 = match date[0..4].parse() {
        Ok(v) if (1900..=2999).contains(&v) => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationDate,
                "origination_date",
                "创建日期年份超出有效范围（1900-2999）",
            ));
        }
    };
    let month: u8 = match date[5..7].parse() {
        Ok(v) if (1..=12).contains(&v) => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationDate,
                "origination_date",
                "创建日期月份超出有效范围（01-12）",
            ));
        }
    };
    let max_day = days_in_month(year, month);
    let day: u8 = match date[8..10].parse() {
        Ok(v) if (1..=max_day).contains(&v) => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationDate,
                "origination_date",
                "创建日期日数超出当月有效范围",
            ));
        }
    };
    Ok((year, month, day))
}

pub fn parse_origination_time(time: &str) -> Result<(u8, u8, u8), ValidationIssue> {
    let bytes = time.as_bytes();
    if bytes.len() != BEXT_TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
        return Err(ValidationIssue::new(
            ValidationRuleCode::InvalidOriginationTime,
            "origination_time",
            "创建时间格式须为 HH:MM:SS",
        ));
    }
    let hour: u8 = match time[0..2].parse() {
        Ok(v) if v <= 23 => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationTime,
                "origination_time",
                "创建时间小时超出有效范围（00-23）",
            ));
        }
    };
    let minute: u8 = match time[3..5].parse() {
        Ok(v) if v <= 59 => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationTime,
                "origination_time",
                "创建时间分钟超出有效范围（00-59）",
            ));
        }
    };
    let second: u8 = match time[6..8].parse() {
        Ok(v) if v <= 59 => v,
        _ => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::InvalidOriginationTime,
                "origination_time",
                "创建时间秒数超出有效范围（00-59）",
            ));
        }
    };
    Ok((hour, minute, second))
}

fn is_known_coding_history_key(key: &str) -> bool {
    matches!(key, "A" | "F" | "W" | "M" | "T")
}

pub fn parse_coding_history(
    raw: &str,
    enforce_crlf: bool,
) -> (Vec<CodingHistoryEntry>, Vec<ValidationIssue>) {
    let mut entries = Vec::new();
    let mut issues = Vec::new();
    let trimmed = raw.trim_end_matches('\0');
    if trimmed.is_empty() {
        return (entries, issues);
    }
    if trimmed.len() > MAX_CODING_HISTORY_LEN {
        issues.push(ValidationIssue::new(
            ValidationRuleCode::CodingHistoryTooLong,
            "coding_history",
            "编码历史长度超过上限 65536 字节",
        ));
        return (entries, issues);
    }
    if enforce_crlf {
        let bytes = trimmed.as_bytes();
        let mut idx = 0usize;
        while idx < bytes.len() {
            if bytes[idx] == b'\n' && (idx == 0 || bytes[idx - 1] != b'\r') {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::CodingHistoryLineEnding,
                    "coding_history",
                    "编码历史换行须使用 CRLF（\\r\\n）",
                ));
                break;
            }
            idx += 1;
        }
    }
    for (index, line) in trimmed.split(['\r', '\n']).enumerate() {
        let clean = line.trim();
        if clean.is_empty() {
            continue;
        }
        let mut fields = BTreeMap::new();
        let mut seen_keys = BTreeSet::new();
        let mut line_valid = true;
        for token in clean.split(',') {
            let pair = token.trim();
            if pair.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = match pair.split_once('=') {
                Some((k, v)) => (k.trim(), v.trim()),
                None => {
                    issues.push(ValidationIssue::new(
                        ValidationRuleCode::CodingHistoryMalformed,
                        "coding_history",
                        format!("编码历史第 {} 行存在无效键值项：{}", index + 1, pair),
                    ));
                    line_valid = false;
                    continue;
                }
            };
            if raw_key.is_empty() || raw_val.is_empty() {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::CodingHistoryMalformed,
                    "coding_history",
                    format!("编码历史第 {} 行存在空键或空值", index + 1),
                ));
                line_valid = false;
                continue;
            }
            if !is_known_coding_history_key(raw_key) {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::CodingHistoryUnknownKey,
                    "coding_history",
                    format!("编码历史第 {} 行包含未知字段键：{}", index + 1, raw_key),
                ));
                line_valid = false;
                continue;
            }
            if !seen_keys.insert(raw_key.to_string()) {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::CodingHistoryDuplicateKey,
                    "coding_history",
                    format!("编码历史第 {} 行存在重复字段键：{}", index + 1, raw_key),
                ));
                line_valid = false;
                continue;
            }
            fields.insert(raw_key.to_string(), raw_val.to_string());
        }
        if line_valid && !fields.is_empty() {
            entries.push(CodingHistoryEntry { index, fields });
        }
    }
    (entries, issues)
}

pub fn parse_bext_chunk(bytes: &[u8]) -> Result<BextMetadata, ValidationIssue> {
    if bytes.len() < BEXT_MIN_HEADER_LEN {
        return Err(ValidationIssue::new(
            ValidationRuleCode::ChunkTooShort,
            "bext",
            format!(
                "bext 块长度不足：当前 {} 字节，至少需要 {} 字节",
                bytes.len(),
                BEXT_MIN_HEADER_LEN
            ),
        ));
    }
    let description =
        trim_ascii_field(&bytes[BEXT_DESCRIPTION_OFF..BEXT_DESCRIPTION_OFF + BEXT_DESCRIPTION_LEN])
            .map_err(|_| {
                ValidationIssue::new(
                    ValidationRuleCode::NonAsciiField,
                    "description",
                    "描述字段包含非 ASCII 字节",
                )
            })?;
    let originator =
        trim_ascii_field(&bytes[BEXT_ORIGINATOR_OFF..BEXT_ORIGINATOR_OFF + BEXT_ORIGINATOR_LEN])
            .map_err(|_| {
                ValidationIssue::new(
                    ValidationRuleCode::NonAsciiField,
                    "originator",
                    "来源字段包含非 ASCII 字节",
                )
            })?;
    let originator_reference = trim_ascii_field(
        &bytes[BEXT_ORIGINATOR_REF_OFF..BEXT_ORIGINATOR_REF_OFF + BEXT_ORIGINATOR_REF_LEN],
    )
    .map_err(|_| {
        ValidationIssue::new(
            ValidationRuleCode::NonAsciiField,
            "originator_reference",
            "来源引用字段包含非 ASCII 字节",
        )
    })?;
    let origination_date = trim_ascii_field(&bytes[BEXT_DATE_OFF..BEXT_DATE_OFF + BEXT_DATE_LEN])
        .map_err(|_| {
        ValidationIssue::new(
            ValidationRuleCode::NonAsciiField,
            "origination_date",
            "创建日期字段包含非 ASCII 字节",
        )
    })?;
    let origination_time = trim_ascii_field(&bytes[BEXT_TIME_OFF..BEXT_TIME_OFF + BEXT_TIME_LEN])
        .map_err(|_| {
        ValidationIssue::new(
            ValidationRuleCode::NonAsciiField,
            "origination_time",
            "创建时间字段包含非 ASCII 字节",
        )
    })?;
    let time_ref_low = u64::from(read_u32_le(bytes, BEXT_TIME_REF_LOW_OFF));
    let time_ref_high = u64::from(read_u32_le(bytes, BEXT_TIME_REF_HIGH_OFF));
    let time_reference = (time_ref_high << 32) | time_ref_low;
    let version = BwfVersion::from_raw(read_u16_le(bytes, BEXT_VERSION_OFF));
    let mut umid_raw = [0u8; BEXT_UMID_LEN];
    umid_raw.copy_from_slice(&bytes[BEXT_UMID_OFF..BEXT_UMID_OFF + BEXT_UMID_LEN]);
    let umid = SmpteUmid { raw: umid_raw };
    let (
        loudness_value,
        loudness_range,
        max_true_peak_level,
        max_momentary_loudness,
        max_short_term_loudness,
        reserved_slice,
    ) = if version.supports_loudness() {
        (
            read_i16_le(bytes, BEXT_LOUDNESS_VALUE_OFF),
            read_i16_le(bytes, BEXT_LOUDNESS_RANGE_OFF),
            read_i16_le(bytes, BEXT_MAX_TRUE_PEAK_OFF),
            read_i16_le(bytes, BEXT_MAX_MOMENTARY_OFF),
            read_i16_le(bytes, BEXT_MAX_SHORT_TERM_OFF),
            &bytes[BEXT_RESERVED_OFF..BEXT_RESERVED_OFF + BEXT_RESERVED_LEN],
        )
    } else {
        (
            0,
            0,
            0,
            0,
            0,
            &bytes[BEXT_V1_RESERVED_OFF..BEXT_V1_RESERVED_OFF + BEXT_V1_RESERVED_LEN],
        )
    };
    let reserved_nonzero_count = reserved_slice.iter().filter(|b| **b != 0).count();
    let history_bytes = &bytes[BEXT_MIN_HEADER_LEN..];
    let coding_history_raw = match core::str::from_utf8(history_bytes) {
        Ok(s) => s.trim_end_matches('\0').to_string(),
        Err(_) => {
            return Err(ValidationIssue::new(
                ValidationRuleCode::NonAsciiField,
                "coding_history",
                "编码历史包含非 UTF-8 字节",
            ));
        }
    };
    let (coding_history_entries, _) = parse_coding_history(&coding_history_raw, false);
    Ok(BextMetadata {
        description,
        originator,
        originator_reference,
        origination_date,
        origination_time,
        time_reference,
        version,
        umid,
        loudness_value,
        loudness_range,
        max_true_peak_level,
        max_momentary_loudness,
        max_short_term_loudness,
        coding_history_raw,
        coding_history_entries,
        reserved_nonzero_count,
    })
}

pub fn validate_bext_chunk(
    bytes: &[u8],
    sample_rate: u32,
    config: &BextValidationConfig,
) -> Result<BextValidationReport, ValidationIssue> {
    let mut metadata = parse_bext_chunk(bytes)?;
    let mut issues = Vec::new();
    if let Err(err) = parse_origination_date(&metadata.origination_date) {
        issues.push(err);
    }
    let parsed_time = match parse_origination_time(&metadata.origination_time) {
        Ok(t) => Some(t),
        Err(err) => {
            issues.push(err);
            None
        }
    };
    let mut time_reference_summary = None;
    if sample_rate < config.min_sample_rate || sample_rate > config.max_sample_rate {
        issues.push(ValidationIssue::new(
            ValidationRuleCode::InvalidSampleRate,
            "sample_rate",
            format!(
                "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                sample_rate, config.min_sample_rate, config.max_sample_rate
            ),
        ));
    } else if let Ok(summary) = compute_time_reference_summary(metadata.time_reference, sample_rate)
    {
        let max_seconds = config
            .max_time_reference_days
            .saturating_mul(SECONDS_PER_DAY);
        if summary.seconds > max_seconds {
            issues.push(ValidationIssue::new(
                ValidationRuleCode::TimeReferenceOverflow,
                "time_reference",
                format!(
                    "时间参考偏移 {} 秒超出最大允许值 {} 秒",
                    summary.seconds, max_seconds
                ),
            ));
        }
        if let Some((hour, minute, second)) = parsed_time {
            let expected_secs = u64::from(hour) * SECONDS_PER_HOUR
                + u64::from(minute) * SECONDS_PER_MINUTE
                + u64::from(second);
            if summary.seconds > SECONDS_PER_DAY && expected_secs == 0 {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::TimeReferenceMismatch,
                    "time_reference",
                    "时间参考偏移超过一日但创建时间为零时零分零秒",
                ));
            }
        }
        time_reference_summary = Some(summary);
    }
    if let BwfVersion::Unknown(raw) = metadata.version {
        issues.push(ValidationIssue::new(
            ValidationRuleCode::UnsupportedVersion,
            "version",
            format!("不支持的 BWF 版本号：{}", raw),
        ));
    }
    let umid_status = metadata.umid.classify();
    match (metadata.version, umid_status) {
        (BwfVersion::V0, UmidStatus::Absent) => {}
        (BwfVersion::V0, _) => {
            issues.push(ValidationIssue::new(
                ValidationRuleCode::UmidPresentInV0,
                "umid",
                "BWF v0 版本不应写入 SMPTE UMID 字段",
            ));
        }
        (BwfVersion::V1 | BwfVersion::V2, UmidStatus::Absent) => {
            if config.require_umid_for_v1_plus {
                issues.push(ValidationIssue::new(
                    ValidationRuleCode::UmidMissingForVersion,
                    "umid",
                    "BWF v1/v2 版本要求提供有效的 SMPTE UMID",
                ));
            }
        }
        (BwfVersion::Unknown(_), UmidStatus::Absent) => {}
        (_, UmidStatus::Basic32Valid | UmidStatus::Extended64Valid) => {}
        (_, UmidStatus::InvalidUniversalLabel) => {
            issues.push(ValidationIssue::new(
                ValidationRuleCode::UmidInvalidFormat,
                "umid",
                "SMPTE UMID 通用标签（Universal Label）不符合规范",
            ));
        }
        (_, UmidStatus::InvalidLengthOrPadding) => {
            issues.push(ValidationIssue::new(
                ValidationRuleCode::UmidInvalidFormat,
                "umid",
                "SMPTE UMID 长度指示符或填充字节不合法",
            ));
        }
        (_, UmidStatus::EmptyInstance) => {
            issues.push(ValidationIssue::new(
                ValidationRuleCode::UmidInvalidFormat,
                "umid",
                "SMPTE UMID 实例编号与材质编号全为零",
            ));
        }
    }
    if config.strict_reserved_zero && metadata.reserved_nonzero_count > 0 {
        issues.push(ValidationIssue::new(
            ValidationRuleCode::ReservedBytesNonZero,
            "reserved",
            format!(
                "保留字段存在 {} 个非零字节",
                metadata.reserved_nonzero_count
            ),
        ));
    }
    let (entries, mut history_issues) = parse_coding_history(
        &metadata.coding_history_raw,
        config.enforce_crlf_line_endings,
    );
    metadata.coding_history_entries = entries;
    if config.require_coding_history && metadata.coding_history_raw.trim().is_empty() {
        issues.push(ValidationIssue::new(
            ValidationRuleCode::CodingHistoryMissing,
            "coding_history",
            "缺少必填的编码历史内容",
        ));
    }
    issues.append(&mut history_issues);
    Ok(BextValidationReport {
        metadata,
        umid_status,
        time_reference_summary,
        issues,
    })
}

pub fn encode_bext_chunk(meta: &BextMetadata) -> Vec<u8> {
    let mut out = vec![0u8; BEXT_MIN_HEADER_LEN + meta.coding_history_raw.len()];
    write_ascii_field(
        &mut out[BEXT_DESCRIPTION_OFF..BEXT_DESCRIPTION_OFF + BEXT_DESCRIPTION_LEN],
        &meta.description,
    );
    write_ascii_field(
        &mut out[BEXT_ORIGINATOR_OFF..BEXT_ORIGINATOR_OFF + BEXT_ORIGINATOR_LEN],
        &meta.originator,
    );
    write_ascii_field(
        &mut out[BEXT_ORIGINATOR_REF_OFF..BEXT_ORIGINATOR_REF_OFF + BEXT_ORIGINATOR_REF_LEN],
        &meta.originator_reference,
    );
    write_ascii_field(
        &mut out[BEXT_DATE_OFF..BEXT_DATE_OFF + BEXT_DATE_LEN],
        &meta.origination_date,
    );
    write_ascii_field(
        &mut out[BEXT_TIME_OFF..BEXT_TIME_OFF + BEXT_TIME_LEN],
        &meta.origination_time,
    );
    let low = (meta.time_reference & 0xFFFF_FFFF) as u32;
    let high = (meta.time_reference >> 32) as u32;
    out[BEXT_TIME_REF_LOW_OFF..BEXT_TIME_REF_LOW_OFF + 4].copy_from_slice(&low.to_le_bytes());
    out[BEXT_TIME_REF_HIGH_OFF..BEXT_TIME_REF_HIGH_OFF + 4].copy_from_slice(&high.to_le_bytes());
    out[BEXT_VERSION_OFF..BEXT_VERSION_OFF + 2]
        .copy_from_slice(&meta.version.as_u16().to_le_bytes());
    out[BEXT_UMID_OFF..BEXT_UMID_OFF + BEXT_UMID_LEN].copy_from_slice(&meta.umid.raw);
    if meta.version.supports_loudness() {
        out[BEXT_LOUDNESS_VALUE_OFF..BEXT_LOUDNESS_VALUE_OFF + 2]
            .copy_from_slice(&meta.loudness_value.to_le_bytes());
        out[BEXT_LOUDNESS_RANGE_OFF..BEXT_LOUDNESS_RANGE_OFF + 2]
            .copy_from_slice(&meta.loudness_range.to_le_bytes());
        out[BEXT_MAX_TRUE_PEAK_OFF..BEXT_MAX_TRUE_PEAK_OFF + 2]
            .copy_from_slice(&meta.max_true_peak_level.to_le_bytes());
        out[BEXT_MAX_MOMENTARY_OFF..BEXT_MAX_MOMENTARY_OFF + 2]
            .copy_from_slice(&meta.max_momentary_loudness.to_le_bytes());
        out[BEXT_MAX_SHORT_TERM_OFF..BEXT_MAX_SHORT_TERM_OFF + 2]
            .copy_from_slice(&meta.max_short_term_loudness.to_le_bytes());
    }
    let hist = meta.coding_history_raw.as_bytes();
    out[BEXT_MIN_HEADER_LEN..BEXT_MIN_HEADER_LEN + hist.len()].copy_from_slice(hist);
    out
}

#[cfg(test)]
mod tests;
