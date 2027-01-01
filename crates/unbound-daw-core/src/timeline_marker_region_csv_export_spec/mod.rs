use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const UTF8_BOM: char = '\u{feff}';
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_MAX_ROWS: usize = 50_000;
const DEFAULT_MAX_ID_LEN: usize = 64;
const DEFAULT_MAX_NAME_LEN: usize = 256;
const DEFAULT_MAX_NOTES_LEN: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    Marker,
    Region,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Marker => "marker",
            Self::Region => "region",
        }
    }

    pub fn parse_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "marker" | "m" | "标记" => Some(Self::Marker),
            "region" | "r" | "区间" | "区域" => Some(Self::Region),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeFormat {
    Samples,
    Seconds,
    Milliseconds,
    Timecode,
    Beats,
}

impl TimeFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Samples => "samples",
            Self::Seconds => "seconds",
            Self::Milliseconds => "ms",
            Self::Timecode => "timecode",
            Self::Beats => "beats",
        }
    }

    pub fn parse_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "samples" | "sample" | "采样" => Some(Self::Samples),
            "seconds" | "second" | "sec" | "s" | "秒" => Some(Self::Seconds),
            "ms" | "milliseconds" | "millisecond" | "毫秒" => Some(Self::Milliseconds),
            "timecode" | "tc" | "smpte" | "时间码" => Some(Self::Timecode),
            "beats" | "beat" | "拍" => Some(Self::Beats),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateIdPolicy {
    Reject,
    KeepFirst,
    KeepLast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Allow,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CsvColumn {
    Id,
    Kind,
    Name,
    Start,
    End,
    Duration,
    TimeFormat,
    SampleRate,
    Color,
    Category,
    Notes,
}

impl CsvColumn {
    pub fn header_name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Kind => "kind",
            Self::Name => "name",
            Self::Start => "start",
            Self::End => "end",
            Self::Duration => "duration",
            Self::TimeFormat => "time_format",
            Self::SampleRate => "sample_rate",
            Self::Color => "color",
            Self::Category => "category",
            Self::Notes => "notes",
        }
    }

    pub fn parse_header(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "id" | "编号" => Some(Self::Id),
            "kind" | "type" | "类型" => Some(Self::Kind),
            "name" | "title" | "名称" => Some(Self::Name),
            "start" | "start_time" | "开始" => Some(Self::Start),
            "end" | "end_time" | "结束" => Some(Self::End),
            "duration" | "length" | "时长" => Some(Self::Duration),
            "time_format" | "format" | "时间格式" => Some(Self::TimeFormat),
            "sample_rate" | "sr" | "采样率" => Some(Self::SampleRate),
            "color" | "colour" | "颜色" => Some(Self::Color),
            "category" | "group" | "分类" => Some(Self::Category),
            "notes" | "note" | "comment" | "备注" => Some(Self::Notes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSchema {
    pub columns: Vec<CsvColumn>,
}

impl Default for ExportSchema {
    fn default() -> Self {
        Self {
            columns: vec![
                CsvColumn::Id,
                CsvColumn::Kind,
                CsvColumn::Name,
                CsvColumn::Start,
                CsvColumn::End,
                CsvColumn::Duration,
                CsvColumn::TimeFormat,
                CsvColumn::SampleRate,
                CsvColumn::Color,
                CsvColumn::Category,
                CsvColumn::Notes,
            ],
        }
    }
}

impl ExportSchema {
    pub fn header_row(&self) -> Vec<&'static str> {
        self.columns.iter().map(|col| col.header_name()).collect()
    }

    pub fn validate(&self) -> Result<(), MarkerRegionCsvError> {
        if self.columns.is_empty() {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidSchema,
                None,
                Some("columns"),
                "导出列定义不能为空",
            ));
        }
        let mut seen = BTreeSet::new();
        for col in &self.columns {
            if !seen.insert(*col) {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidSchema,
                    None,
                    Some(col.header_name()),
                    format!("导出列定义存在重复列: {}", col.header_name()),
                ));
            }
        }
        for required in [CsvColumn::Id, CsvColumn::Kind, CsvColumn::Start] {
            if !seen.contains(&required) {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidSchema,
                    None,
                    Some(required.header_name()),
                    format!("导出列定义缺少必需列: {}", required.header_name()),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CsvDialect {
    pub delimiter: char,
    pub quote: char,
    pub line_ending: LineEnding,
    pub include_utf8_bom: bool,
    pub include_header: bool,
    pub time_format: TimeFormat,
    pub frame_rate: u32,
    pub bpm: f64,
    pub ppq: u32,
    pub sample_rate: u32,
}

impl Default for CsvDialect {
    fn default() -> Self {
        Self::standard_rfc4180()
    }
}

impl CsvDialect {
    pub fn standard_rfc4180() -> Self {
        Self {
            delimiter: ',',
            quote: '"',
            line_ending: LineEnding::Lf,
            include_utf8_bom: false,
            include_header: true,
            time_format: TimeFormat::Samples,
            frame_rate: 30,
            bpm: 120.0,
            ppq: 960,
            sample_rate: 48_000,
        }
    }

    pub fn excel_zh_friendly() -> Self {
        Self {
            delimiter: ',',
            quote: '"',
            line_ending: LineEnding::CrLf,
            include_utf8_bom: true,
            include_header: true,
            time_format: TimeFormat::Timecode,
            frame_rate: 25,
            bpm: 120.0,
            ppq: 960,
            sample_rate: 48_000,
        }
    }

    pub fn validate(&self) -> Result<(), MarkerRegionCsvError> {
        if self.delimiter == '\r' || self.delimiter == '\n' || self.delimiter == self.quote {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("delimiter"),
                "分隔符非法或与引号字符冲突",
            ));
        }
        if self.quote == '\r' || self.quote == '\n' {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("quote"),
                "引号字符不能为换行符",
            ));
        }
        if self.sample_rate == 0 {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("sample_rate"),
                "采样率必须大于 0",
            ));
        }
        if self.frame_rate == 0 {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("frame_rate"),
                "时间码帧率必须大于 0",
            ));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("bpm"),
                "节拍速度 BPM 必须为有限正数",
            ));
        }
        if self.ppq == 0 {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidDialect,
                None,
                Some("ppq"),
                "每拍脉冲数 PPQ 必须大于 0",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportValidationRule {
    pub require_header: bool,
    pub max_rows: usize,
    pub max_id_len: usize,
    pub max_name_len: usize,
    pub max_notes_len: usize,
    pub duplicate_id_policy: DuplicateIdPolicy,
    pub overlap_policy: OverlapPolicy,
    pub allow_zero_length_region: bool,
    pub strict_column_count: bool,
}

impl Default for ImportValidationRule {
    fn default() -> Self {
        Self {
            require_header: true,
            max_rows: DEFAULT_MAX_ROWS,
            max_id_len: DEFAULT_MAX_ID_LEN,
            max_name_len: DEFAULT_MAX_NAME_LEN,
            max_notes_len: DEFAULT_MAX_NOTES_LEN,
            duplicate_id_policy: DuplicateIdPolicy::Reject,
            overlap_policy: OverlapPolicy::Allow,
            allow_zero_length_region: false,
            strict_column_count: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRegionRecord {
    pub id: String,
    pub kind: EntryKind,
    pub name: String,
    pub start_samples: u64,
    pub end_samples: Option<u64>,
    pub color_hex: String,
    pub category: String,
    pub notes: String,
}

impl MarkerRegionRecord {
    pub fn marker(id: impl Into<String>, name: impl Into<String>, start_samples: u64) -> Self {
        Self {
            id: id.into(),
            kind: EntryKind::Marker,
            name: name.into(),
            start_samples,
            end_samples: None,
            color_hex: String::new(),
            category: String::new(),
            notes: String::new(),
        }
    }

    pub fn region(
        id: impl Into<String>,
        name: impl Into<String>,
        start_samples: u64,
        end_samples: u64,
    ) -> Self {
        Self {
            id: id.into(),
            kind: EntryKind::Region,
            name: name.into(),
            start_samples,
            end_samples: Some(end_samples),
            color_hex: String::new(),
            category: String::new(),
            notes: String::new(),
        }
    }

    pub fn duration_samples(&self) -> u64 {
        match (self.kind, self.end_samples) {
            (EntryKind::Region, Some(end)) => end.saturating_sub(self.start_samples),
            _ => 0,
        }
    }

    pub fn validate_with_rule(
        &self,
        rule: &ImportValidationRule,
        row_number: Option<usize>,
    ) -> Result<(), MarkerRegionCsvError> {
        if self.id.trim().is_empty() {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::EmptyId,
                row_number,
                Some("id"),
                "记录编号 id 不能为空",
            ));
        }
        if self.id.chars().count() > rule.max_id_len {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::FieldTooLong,
                row_number,
                Some("id"),
                format!("记录编号 id 长度超过上限 {}", rule.max_id_len),
            ));
        }
        if self.name.chars().count() > rule.max_name_len {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::FieldTooLong,
                row_number,
                Some("name"),
                format!("记录名称 name 长度超过上限 {}", rule.max_name_len),
            ));
        }
        if self.notes.chars().count() > rule.max_notes_len {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::FieldTooLong,
                row_number,
                Some("notes"),
                format!("备注 notes 长度超过上限 {}", rule.max_notes_len),
            ));
        }
        if !validate_color_hex(&self.color_hex) {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::InvalidColor,
                row_number,
                Some("color"),
                format!("颜色值格式无效: {}", self.color_hex),
            ));
        }
        match self.kind {
            EntryKind::Marker => {
                if self.end_samples.is_some() {
                    return Err(MarkerRegionCsvError::new(
                        CsvErrorCode::InvalidTimeRange,
                        row_number,
                        Some("end"),
                        "标记类型 marker 不应包含结束时间",
                    ));
                }
            }
            EntryKind::Region => {
                let end = match self.end_samples {
                    Some(v) => v,
                    None => {
                        return Err(MarkerRegionCsvError::new(
                            CsvErrorCode::InvalidTimeRange,
                            row_number,
                            Some("end"),
                            "区间类型 region 必须包含结束时间",
                        ));
                    }
                };
                if end < self.start_samples {
                    return Err(MarkerRegionCsvError::new(
                        CsvErrorCode::InvalidTimeRange,
                        row_number,
                        Some("end"),
                        "区间结束时间不能早于开始时间",
                    ));
                }
                if end == self.start_samples && !rule.allow_zero_length_region {
                    return Err(MarkerRegionCsvError::new(
                        CsvErrorCode::InvalidTimeRange,
                        row_number,
                        Some("end"),
                        "区间时长不能为 0",
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvErrorCode {
    InvalidDialect,
    InvalidSchema,
    EmptyInput,
    UnclosedQuote,
    MissingHeader,
    InvalidHeader,
    ColumnCountMismatch,
    TooManyRows,
    MissingRequiredField,
    EmptyId,
    FieldTooLong,
    InvalidKind,
    InvalidTimeValue,
    InvalidTimeRange,
    InvalidSampleRate,
    InvalidColor,
    DuplicateId,
    OverlappingRegion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRegionCsvError {
    pub code: CsvErrorCode,
    pub row_number: Option<usize>,
    pub field: Option<String>,
    pub message_zh: String,
}

impl MarkerRegionCsvError {
    pub fn new(
        code: CsvErrorCode,
        row_number: Option<usize>,
        field: Option<&str>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            code,
            row_number,
            field: field.map(str::to_string),
            message_zh: message_zh.into(),
        }
    }

    pub fn message_zh(&self) -> &str {
        &self.message_zh
    }
}

impl fmt::Display for MarkerRegionCsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.row_number, self.field.as_deref()) {
            (Some(row), Some(field)) => {
                write!(f, "第 {} 行字段 {}: {}", row, field, self.message_zh)
            }
            (Some(row), None) => write!(f, "第 {} 行: {}", row, self.message_zh),
            (None, Some(field)) => write!(f, "字段 {}: {}", field, self.message_zh),
            (None, None) => write!(f, "{}", self.message_zh),
        }
    }
}

impl Error for MarkerRegionCsvError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvExportReport {
    pub csv_text: String,
    pub row_count: usize,
    pub marker_count: usize,
    pub region_count: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvImportReport {
    pub records: Vec<MarkerRegionRecord>,
    pub marker_count: usize,
    pub region_count: usize,
    pub skipped_duplicates: usize,
    pub digest_fnv1a64: u64,
}

pub fn validate_color_hex(color: &str) -> bool {
    let trimmed = color.trim();
    if trimmed.is_empty() {
        return true;
    }
    let bytes = trimmed.as_bytes();
    if bytes.first() != Some(&b'#') {
        return false;
    }
    let digits = &bytes[1..];
    if digits.len() != 6 && digits.len() != 8 {
        return false;
    }
    digits.iter().all(|b| b.is_ascii_hexdigit())
}

pub fn escape_csv_field(value: &str, delimiter: char, quote: char) -> String {
    let needs_quote = value
        .chars()
        .any(|ch| ch == delimiter || ch == quote || ch == '\r' || ch == '\n');
    if !needs_quote {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push(quote);
    for ch in value.chars() {
        if ch == quote {
            out.push(quote);
        }
        out.push(ch);
    }
    out.push(quote);
    out
}

pub fn parse_csv_rows(
    input: &str,
    dialect: &CsvDialect,
) -> Result<Vec<Vec<String>>, MarkerRegionCsvError> {
    dialect.validate()?;
    let trimmed = input.strip_prefix(UTF8_BOM).unwrap_or(input);
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut field_started_quoted = false;
    let mut chars = trimmed.chars().peekable();
    let mut row_number: usize = 1;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == dialect.quote {
                if chars.peek() == Some(&dialect.quote) {
                    let _ = chars.next();
                    current_field.push(dialect.quote);
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
            continue;
        }

        if ch == dialect.quote && current_field.is_empty() && !field_started_quoted {
            in_quotes = true;
            field_started_quoted = true;
        } else if ch == dialect.delimiter {
            current_row.push(std::mem::take(&mut current_field));
            field_started_quoted = false;
        } else if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            current_row.push(std::mem::take(&mut current_field));
            rows.push(std::mem::take(&mut current_row));
            field_started_quoted = false;
            row_number += 1;
        } else if ch == '\n' {
            current_row.push(std::mem::take(&mut current_field));
            rows.push(std::mem::take(&mut current_row));
            field_started_quoted = false;
            row_number += 1;
        } else {
            current_field.push(ch);
        }
    }

    if in_quotes {
        return Err(MarkerRegionCsvError::new(
            CsvErrorCode::UnclosedQuote,
            Some(row_number),
            None,
            "存在未闭合的引号字段",
        ));
    }

    if !current_row.is_empty() || !current_field.is_empty() || field_started_quoted {
        current_row.push(current_field);
        rows.push(current_row);
    }

    Ok(rows)
}

pub fn format_time(samples: u64, dialect: &CsvDialect) -> String {
    let sr = f64::from(dialect.sample_rate.max(1));
    match dialect.time_format {
        TimeFormat::Samples => samples.to_string(),
        TimeFormat::Seconds => {
            let secs = samples as f64 / sr;
            format!("{:.6}", secs)
        }
        TimeFormat::Milliseconds => {
            let ms = samples as f64 * 1000.0 / sr;
            format!("{:.3}", ms)
        }
        TimeFormat::Timecode => {
            let fps = u64::from(dialect.frame_rate.max(1));
            let total_frames = ((samples as u128) * (fps as u128)
                / (u64::from(dialect.sample_rate.max(1)) as u128))
                as u64;
            let frames = total_frames % fps;
            let total_secs = total_frames / fps;
            let secs = total_secs % 60;
            let mins = (total_secs / 60) % 60;
            let hours = total_secs / 3600;
            format!("{:02}:{:02}:{:02}:{:02}", hours, mins, secs, frames)
        }
        TimeFormat::Beats => {
            let secs = samples as f64 / sr;
            let beats = secs * (dialect.bpm / 60.0);
            format!("{:.4}", beats)
        }
    }
}

pub fn parse_time(
    text: &str,
    format: TimeFormat,
    dialect: &CsvDialect,
    row_number: Option<usize>,
    field: &str,
) -> Result<u64, MarkerRegionCsvError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(MarkerRegionCsvError::new(
            CsvErrorCode::InvalidTimeValue,
            row_number,
            Some(field),
            "时间字段不能为空",
        ));
    }
    let sr = f64::from(dialect.sample_rate);
    match format {
        TimeFormat::Samples => trimmed.parse::<u64>().map_err(|_| {
            MarkerRegionCsvError::new(
                CsvErrorCode::InvalidTimeValue,
                row_number,
                Some(field),
                format!("采样时间格式无效: {}", trimmed),
            )
        }),
        TimeFormat::Seconds => {
            let secs = trimmed.parse::<f64>().map_err(|_| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    format!("秒时间格式无效: {}", trimmed),
                )
            })?;
            if !secs.is_finite() || secs < 0.0 {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    "秒时间必须为非负有限数值",
                ));
            }
            Ok((secs * sr).round() as u64)
        }
        TimeFormat::Milliseconds => {
            let ms = trimmed.parse::<f64>().map_err(|_| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    format!("毫秒时间格式无效: {}", trimmed),
                )
            })?;
            if !ms.is_finite() || ms < 0.0 {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    "毫秒时间必须为非负有限数值",
                ));
            }
            Ok((ms * sr / 1000.0).round() as u64)
        }
        TimeFormat::Timecode => {
            let parts: Vec<&str> = trimmed.split(':').collect();
            if parts.len() != 4 {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    format!("时间码格式必须为 HH:MM:SS:FF: {}", trimmed),
                ));
            }
            let h = parse_tc_part(parts[0], row_number, field)?;
            let m = parse_tc_part(parts[1], row_number, field)?;
            let s = parse_tc_part(parts[2], row_number, field)?;
            let fr = parse_tc_part(parts[3], row_number, field)?;
            let fps = u64::from(dialect.frame_rate);
            if m >= 60 || s >= 60 || fr >= fps {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    format!("时间码分量超出有效范围: {}", trimmed),
                ));
            }
            let total_frames = ((h * 3600 + m * 60 + s) * fps + fr) as u128;
            let samples = (total_frames * u128::from(dialect.sample_rate) + u128::from(fps / 2))
                / u128::from(fps);
            Ok(samples as u64)
        }
        TimeFormat::Beats => {
            let beats = trimmed.parse::<f64>().map_err(|_| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    format!("拍数时间格式无效: {}", trimmed),
                )
            })?;
            if !beats.is_finite() || beats < 0.0 {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    row_number,
                    Some(field),
                    "拍数时间必须为非负有限数值",
                ));
            }
            let secs = beats * 60.0 / dialect.bpm;
            Ok((secs * sr).round() as u64)
        }
    }
}

fn parse_tc_part(
    part: &str,
    row_number: Option<usize>,
    field: &str,
) -> Result<u64, MarkerRegionCsvError> {
    part.parse::<u64>().map_err(|_| {
        MarkerRegionCsvError::new(
            CsvErrorCode::InvalidTimeValue,
            row_number,
            Some(field),
            format!("时间码分量不是有效非负整数: {}", part),
        )
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}

pub fn compute_records_digest(records: &[MarkerRegionRecord]) -> u64 {
    let mut ordered: Vec<&MarkerRegionRecord> = records.iter().collect();
    ordered.sort_by(|a, b| {
        a.start_samples
            .cmp(&b.start_samples)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.end_samples.cmp(&b.end_samples))
    });

    let mut hash = FNV1A_OFFSET_BASIS;
    for rec in ordered {
        fnv1a_update(&mut hash, rec.id.as_bytes());
        fnv1a_update(&mut hash, rec.kind.as_str().as_bytes());
        fnv1a_update(&mut hash, rec.name.as_bytes());
        fnv1a_update(&mut hash, &rec.start_samples.to_le_bytes());
        match rec.end_samples {
            Some(end) => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &end.to_le_bytes());
            }
            None => fnv1a_update(&mut hash, &[0]),
        }
        fnv1a_update(&mut hash, rec.color_hex.as_bytes());
        fnv1a_update(&mut hash, rec.category.as_bytes());
        fnv1a_update(&mut hash, rec.notes.as_bytes());
    }
    hash
}

fn check_overlaps(records: &[MarkerRegionRecord]) -> Result<(), MarkerRegionCsvError> {
    let mut regions: Vec<(u64, u64, &str)> = Vec::new();
    for rec in records {
        if rec.kind == EntryKind::Region
            && let Some(end) = rec.end_samples
        {
            regions.push((rec.start_samples, end, rec.id.as_str()));
        }
    }
    regions.sort_by_key(|item| (item.0, item.1, item.2));
    for pair in regions.windows(2) {
        let prev = pair[0];
        let next = pair[1];
        if next.0 < prev.1 {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::OverlappingRegion,
                None,
                Some("start"),
                format!("区间 {} 与区间 {} 存在时间重叠", prev.2, next.2),
            ));
        }
    }
    Ok(())
}

pub fn export_records_to_csv(
    records: &[MarkerRegionRecord],
    schema: &ExportSchema,
    dialect: &CsvDialect,
) -> Result<CsvExportReport, MarkerRegionCsvError> {
    schema.validate()?;
    dialect.validate()?;

    let rule = ImportValidationRule::default();
    let mut seen_ids = BTreeSet::new();
    let mut sorted_records: Vec<&MarkerRegionRecord> = Vec::with_capacity(records.len());

    for (idx, rec) in records.iter().enumerate() {
        let row_num = idx + 1;
        rec.validate_with_rule(&rule, Some(row_num))?;
        if !seen_ids.insert(rec.id.as_str()) {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::DuplicateId,
                Some(row_num),
                Some("id"),
                format!("导出记录存在重复编号: {}", rec.id),
            ));
        }
        sorted_records.push(rec);
    }

    sorted_records.sort_by(|a, b| {
        a.start_samples
            .cmp(&b.start_samples)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });

    let sep = dialect.delimiter.to_string();
    let eol = dialect.line_ending.as_str();
    let mut out = String::new();
    if dialect.include_utf8_bom {
        out.push(UTF8_BOM);
    }

    if dialect.include_header {
        let header_line: Vec<String> = schema
            .columns
            .iter()
            .map(|c| escape_csv_field(c.header_name(), dialect.delimiter, dialect.quote))
            .collect();
        out.push_str(&header_line.join(&sep));
        out.push_str(eol);
    }

    let mut marker_count: usize = 0;
    let mut region_count: usize = 0;
    let mut owned_for_digest: Vec<MarkerRegionRecord> = Vec::with_capacity(sorted_records.len());

    for rec in sorted_records {
        match rec.kind {
            EntryKind::Marker => marker_count += 1,
            EntryKind::Region => region_count += 1,
        }
        let row_fields: Vec<String> = schema
            .columns
            .iter()
            .map(|col| {
                let raw = match col {
                    CsvColumn::Id => rec.id.clone(),
                    CsvColumn::Kind => rec.kind.as_str().to_string(),
                    CsvColumn::Name => rec.name.clone(),
                    CsvColumn::Start => format_time(rec.start_samples, dialect),
                    CsvColumn::End => rec
                        .end_samples
                        .map(|end| format_time(end, dialect))
                        .unwrap_or_default(),
                    CsvColumn::Duration => {
                        if rec.kind == EntryKind::Region {
                            format_time(rec.duration_samples(), dialect)
                        } else {
                            String::new()
                        }
                    }
                    CsvColumn::TimeFormat => dialect.time_format.as_str().to_string(),
                    CsvColumn::SampleRate => dialect.sample_rate.to_string(),
                    CsvColumn::Color => rec.color_hex.clone(),
                    CsvColumn::Category => rec.category.clone(),
                    CsvColumn::Notes => rec.notes.clone(),
                };
                escape_csv_field(&raw, dialect.delimiter, dialect.quote)
            })
            .collect();
        out.push_str(&row_fields.join(&sep));
        out.push_str(eol);
        owned_for_digest.push(rec.clone());
    }

    let digest_fnv1a64 = compute_records_digest(&owned_for_digest);
    Ok(CsvExportReport {
        csv_text: out,
        row_count: owned_for_digest.len(),
        marker_count,
        region_count,
        digest_fnv1a64,
    })
}

pub fn import_records_from_csv(
    input: &str,
    dialect: &CsvDialect,
    rule: &ImportValidationRule,
) -> Result<CsvImportReport, MarkerRegionCsvError> {
    dialect.validate()?;
    let rows = parse_csv_rows(input, dialect)?;
    if rows.is_empty() {
        return Err(MarkerRegionCsvError::new(
            CsvErrorCode::EmptyInput,
            None,
            None,
            "导入的 CSV 内容为空",
        ));
    }

    let (col_map, data_start_idx, expected_cols) = if rule.require_header {
        let header = &rows[0];
        if header.is_empty() {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::MissingHeader,
                Some(1),
                None,
                "缺少表头行",
            ));
        }
        let mut map: BTreeMap<CsvColumn, usize> = BTreeMap::new();
        for (idx, name) in header.iter().enumerate() {
            let col = CsvColumn::parse_header(name).ok_or_else(|| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidHeader,
                    Some(1),
                    Some(name.trim()),
                    format!("无法识别的表头列: {}", name.trim()),
                )
            })?;
            if map.insert(col, idx).is_some() {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidHeader,
                    Some(1),
                    Some(col.header_name()),
                    format!("表头存在重复列: {}", col.header_name()),
                ));
            }
        }
        for required in [CsvColumn::Id, CsvColumn::Kind, CsvColumn::Start] {
            if !map.contains_key(&required) {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::MissingHeader,
                    Some(1),
                    Some(required.header_name()),
                    format!("表头缺少必需列: {}", required.header_name()),
                ));
            }
        }
        (map, 1usize, header.len())
    } else {
        let schema = ExportSchema::default();
        let mut map = BTreeMap::new();
        for (idx, col) in schema.columns.iter().enumerate() {
            map.insert(*col, idx);
        }
        (map, 0usize, schema.columns.len())
    };

    let data_rows = &rows[data_start_idx..];
    if data_rows.len() > rule.max_rows {
        return Err(MarkerRegionCsvError::new(
            CsvErrorCode::TooManyRows,
            None,
            None,
            format!(
                "导入数据行数 {} 超过上限 {}",
                data_rows.len(),
                rule.max_rows
            ),
        ));
    }

    let mut records_by_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut records: Vec<MarkerRegionRecord> = Vec::new();
    let mut skipped_duplicates: usize = 0;

    for (offset, row) in data_rows.iter().enumerate() {
        let row_num = data_start_idx + offset + 1;
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        if rule.strict_column_count && row.len() != expected_cols {
            return Err(MarkerRegionCsvError::new(
                CsvErrorCode::ColumnCountMismatch,
                Some(row_num),
                None,
                format!(
                    "列数不匹配，期望 {} 列，实际 {} 列",
                    expected_cols,
                    row.len()
                ),
            ));
        }

        let id = get_cell(row, &col_map, CsvColumn::Id).to_string();
        let kind_raw = get_cell(row, &col_map, CsvColumn::Kind);
        let kind = EntryKind::parse_label(kind_raw).ok_or_else(|| {
            MarkerRegionCsvError::new(
                CsvErrorCode::InvalidKind,
                Some(row_num),
                Some("kind"),
                format!("无法识别的记录类型: {}", kind_raw),
            )
        })?;

        let sr_raw = get_cell(row, &col_map, CsvColumn::SampleRate).trim();
        let row_sample_rate = if sr_raw.is_empty() {
            dialect.sample_rate
        } else {
            let parsed = sr_raw.parse::<u32>().map_err(|_| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidSampleRate,
                    Some(row_num),
                    Some("sample_rate"),
                    format!("采样率格式无效: {}", sr_raw),
                )
            })?;
            if parsed != dialect.sample_rate {
                return Err(MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidSampleRate,
                    Some(row_num),
                    Some("sample_rate"),
                    format!(
                        "采样率不匹配，期望 {} Hz，实际 {} Hz",
                        dialect.sample_rate, parsed
                    ),
                ));
            }
            parsed
        };

        let mut row_dialect = dialect.clone();
        row_dialect.sample_rate = row_sample_rate;

        let fmt_raw = get_cell(row, &col_map, CsvColumn::TimeFormat).trim();
        let time_fmt = if fmt_raw.is_empty() {
            dialect.time_format
        } else {
            TimeFormat::parse_label(fmt_raw).ok_or_else(|| {
                MarkerRegionCsvError::new(
                    CsvErrorCode::InvalidTimeValue,
                    Some(row_num),
                    Some("time_format"),
                    format!("无法识别的时间格式: {}", fmt_raw),
                )
            })?
        };
        row_dialect.time_format = time_fmt;

        let start_raw = get_cell(row, &col_map, CsvColumn::Start);
        let start_samples = parse_time(start_raw, time_fmt, &row_dialect, Some(row_num), "start")?;

        let end_raw = get_cell(row, &col_map, CsvColumn::End).trim();
        let end_samples = if end_raw.is_empty() {
            None
        } else {
            Some(parse_time(
                end_raw,
                time_fmt,
                &row_dialect,
                Some(row_num),
                "end",
            )?)
        };

        let rec = MarkerRegionRecord {
            id,
            kind,
            name: get_cell(row, &col_map, CsvColumn::Name).to_string(),
            start_samples,
            end_samples,
            color_hex: get_cell(row, &col_map, CsvColumn::Color).trim().to_string(),
            category: get_cell(row, &col_map, CsvColumn::Category).to_string(),
            notes: get_cell(row, &col_map, CsvColumn::Notes).to_string(),
        };

        rec.validate_with_rule(rule, Some(row_num))?;

        if let Some(&existing_idx) = records_by_id.get(&rec.id) {
            match rule.duplicate_id_policy {
                DuplicateIdPolicy::Reject => {
                    return Err(MarkerRegionCsvError::new(
                        CsvErrorCode::DuplicateId,
                        Some(row_num),
                        Some("id"),
                        format!("导入记录存在重复编号: {}", rec.id),
                    ));
                }
                DuplicateIdPolicy::KeepFirst => {
                    skipped_duplicates += 1;
                    continue;
                }
                DuplicateIdPolicy::KeepLast => {
                    skipped_duplicates += 1;
                    records[existing_idx] = rec;
                    continue;
                }
            }
        }

        records_by_id.insert(rec.id.clone(), records.len());
        records.push(rec);
    }

    records.sort_by(|a, b| {
        a.start_samples
            .cmp(&b.start_samples)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });

    if rule.overlap_policy == OverlapPolicy::Reject {
        check_overlaps(&records)?;
    }

    let marker_count = records
        .iter()
        .filter(|r| r.kind == EntryKind::Marker)
        .count();
    let region_count = records
        .iter()
        .filter(|r| r.kind == EntryKind::Region)
        .count();
    let digest_fnv1a64 = compute_records_digest(&records);

    Ok(CsvImportReport {
        records,
        marker_count,
        region_count,
        skipped_duplicates,
        digest_fnv1a64,
    })
}

fn get_cell<'a>(
    row: &'a [String],
    col_map: &BTreeMap<CsvColumn, usize>,
    col: CsvColumn,
) -> &'a str {
    col_map
        .get(&col)
        .and_then(|&idx| row.get(idx))
        .map(String::as_str)
        .unwrap_or("")
}

#[cfg(test)]
mod tests;
