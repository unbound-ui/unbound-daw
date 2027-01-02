use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NamingTokenKind {
    TrackName,
    Date,
    Bpm,
    Index,
}

impl NamingTokenKind {
    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::TrackName => "track",
            Self::Date => "date",
            Self::Bpm => "bpm",
            Self::Index => "index",
        }
    }

    pub fn from_alias(alias: &str) -> Option<Self> {
        let trimmed = alias.trim();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "track" | "track_name" | "trackname" | "name" => Some(Self::TrackName),
            "date" => Some(Self::Date),
            "bpm" | "tempo" => Some(Self::Bpm),
            "index" | "idx" | "seq" | "number" | "num" => Some(Self::Index),
            _ => match trimmed {
                "轨名" | "轨道名" | "轨道" => Some(Self::TrackName),
                "日期" => Some(Self::Date),
                "速度" => Some(Self::Bpm),
                "序号" | "编号" => Some(Self::Index),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenSpec {
    pub kind: NamingTokenKind,
    pub format_arg: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TemplateSegment {
    Literal(String),
    Token(TokenSpec),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamingTemplate {
    raw: String,
    segments: Vec<TemplateSegment>,
}

impl NamingTemplate {
    pub fn parse(template: &str) -> Result<Self, StemNamingError> {
        parse_template(template)
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[TemplateSegment] {
        &self.segments
    }

    pub fn tokens(&self) -> Vec<&TokenSpec> {
        self.segments
            .iter()
            .filter_map(|seg| match seg {
                TemplateSegment::Token(spec) => Some(spec),
                TemplateSegment::Literal(_) => None,
            })
            .collect()
    }

    pub fn used_kinds(&self) -> BTreeSet<NamingTokenKind> {
        self.tokens().into_iter().map(|spec| spec.kind).collect()
    }

    pub fn has_token(&self, kind: NamingTokenKind) -> bool {
        self.segments
            .iter()
            .any(|seg| matches!(seg, TemplateSegment::Token(spec) if spec.kind == kind))
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ExportDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl ExportDate {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, StemNamingError> {
        if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(StemNamingError::InvalidDate { year, month, day });
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(StemNamingError::InvalidDate { year, month, day });
        }
        Ok(Self { year, month, day })
    }

    pub fn format(&self, fmt_arg: Option<&str>) -> Result<String, StemNamingError> {
        let pattern = fmt_arg.map(str::trim).unwrap_or("YYYYMMDD");
        match pattern {
            "YYYYMMDD" | "yyyymmdd" => {
                Ok(format!("{:04}{:02}{:02}", self.year, self.month, self.day))
            }
            "YYYY-MM-DD" | "yyyy-mm-dd" => Ok(format!(
                "{:04}-{:02}-{:02}",
                self.year, self.month, self.day
            )),
            "YYYY_MM_DD" | "yyyy_mm_dd" => Ok(format!(
                "{:04}_{:02}_{:02}",
                self.year, self.month, self.day
            )),
            _ => Err(StemNamingError::InvalidTokenFormat {
                token: NamingTokenKind::Date.canonical_name().to_string(),
                format: pattern.to_string(),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemMetadata {
    pub track_name: String,
    pub date: ExportDate,
    pub bpm: f64,
    pub index: u32,
    pub extension: String,
}

impl StemMetadata {
    pub fn new(
        track_name: impl Into<String>,
        date: ExportDate,
        bpm: f64,
        index: u32,
        extension: impl Into<String>,
    ) -> Result<Self, StemNamingError> {
        if !bpm.is_finite() || bpm <= 0.0 || bpm > 9999.0 {
            return Err(StemNamingError::InvalidBpm {
                value: format!("{bpm}"),
            });
        }
        let raw_ext = extension.into();
        let resolved_ext = resolve_extension(&raw_ext)?;
        Ok(Self {
            track_name: track_name.into(),
            date,
            bpm,
            index,
            extension: resolved_ext,
        })
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CollisionStrategy {
    AppendCounter,
    AppendTrackIndex,
    FailOnConflict,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SanitizePolicy {
    pub replacement_char: char,
    pub max_stem_bytes: usize,
    pub collapse_repeated_replacement: bool,
    pub trim_edge_dots_and_spaces: bool,
    pub allow_spaces: bool,
    pub escape_windows_reserved: bool,
    pub counter_separator: char,
    pub counter_width: usize,
}

impl Default for SanitizePolicy {
    fn default() -> Self {
        Self {
            replacement_char: '_',
            max_stem_bytes: 120,
            collapse_repeated_replacement: true,
            trim_edge_dots_and_spaces: true,
            allow_spaces: true,
            escape_windows_reserved: true,
            counter_separator: '_',
            counter_width: 2,
        }
    }
}

impl SanitizePolicy {
    pub fn validate(&self) -> Result<(), StemNamingError> {
        if is_illegal_filename_char(self.replacement_char) {
            return Err(StemNamingError::InvalidPolicy {
                reason: "替换字符不能是非法文件名字符".to_string(),
            });
        }
        if is_illegal_filename_char(self.counter_separator) {
            return Err(StemNamingError::InvalidPolicy {
                reason: "冲突后缀分隔符不能是非法文件名字符".to_string(),
            });
        }
        if self.max_stem_bytes == 0 {
            return Err(StemNamingError::InvalidPolicy {
                reason: "最大文件名主干字节数必须大于 0".to_string(),
            });
        }
        if self.counter_width == 0 || self.counter_width > 8 {
            return Err(StemNamingError::InvalidPolicy {
                reason: "冲突计数宽度必须在 1 到 8 之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedStemFilename {
    pub original_index: usize,
    pub raw_stem: String,
    pub sanitized_stem: String,
    pub extension: String,
    pub final_filename: String,
    pub was_sanitized: bool,
    pub was_deduplicated: bool,
    pub collision_suffix: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StemExportBatchReport {
    pub entries: Vec<ResolvedStemFilename>,
    pub sanitized_count: usize,
    pub deduplicated_count: usize,
    pub collision_groups: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StemNamingError {
    EmptyTemplate,
    UnclosedToken { position: usize },
    UnmatchedClosingBrace { position: usize },
    NestedOpeningBrace { position: usize },
    EmptyToken { position: usize },
    UnknownToken { name: String, position: usize },
    InvalidTokenFormat { token: String, format: String },
    InvalidDate { year: u16, month: u8, day: u8 },
    InvalidBpm { value: String },
    InvalidExtension { extension: String },
    EmptyResolvedStem,
    InvalidPolicy { reason: String },
    FilenameCollision { filename: String },
    CollisionExhausted { base_filename: String },
}

impl fmt::Display for StemNamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "命名模板不能为空"),
            Self::UnclosedToken { position } => {
                write!(f, "位于字节位置 {position} 的占位符缺少右花括号")
            }
            Self::UnmatchedClosingBrace { position } => {
                write!(f, "位于字节位置 {position} 的右花括号缺少匹配的左花括号")
            }
            Self::NestedOpeningBrace { position } => {
                write!(f, "位于字节位置 {position} 的占位符内不允许嵌套左花括号")
            }
            Self::EmptyToken { position } => {
                write!(f, "位于字节位置 {position} 的占位符名称不能为空")
            }
            Self::UnknownToken { name, position } => {
                write!(f, "位于字节位置 {position} 的占位符名称不受支持: {name}")
            }
            Self::InvalidTokenFormat { token, format } => {
                write!(f, "占位符 {token} 的格式参数无效: {format}")
            }
            Self::InvalidDate { year, month, day } => {
                write!(f, "日期无效: {year:04}-{month:02}-{day:02}")
            }
            Self::InvalidBpm { value } => {
                write!(f, "BPM 数值无效，必须为有限正数且不超过 9999: {value}")
            }
            Self::InvalidExtension { extension } => {
                write!(f, "文件扩展名无效: {extension}")
            }
            Self::EmptyResolvedStem => write!(f, "清洗后的文件名主干为空"),
            Self::InvalidPolicy { reason } => write!(f, "清洗策略配置无效: {reason}"),
            Self::FilenameCollision { filename } => {
                write!(f, "检测到重名导出文件且当前策略禁止自动消歧: {filename}")
            }
            Self::CollisionExhausted { base_filename } => {
                write!(f, "重名冲突消歧尝试次数已耗尽: {base_filename}")
            }
        }
    }
}

impl core::error::Error for StemNamingError {}

pub fn parse_template(template: &str) -> Result<NamingTemplate, StemNamingError> {
    if template.trim().is_empty() {
        return Err(StemNamingError::EmptyTemplate);
    }

    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut iter = template.char_indices().peekable();

    while let Some((idx, ch)) = iter.next() {
        match ch {
            '{' => {
                if let Some(&(_, '{')) = iter.peek() {
                    iter.next();
                    literal.push('{');
                    continue;
                }
                if !literal.is_empty() {
                    segments.push(TemplateSegment::Literal(core::mem::take(&mut literal)));
                }
                let mut token_buf = String::new();
                let mut closed = false;
                for (inner_idx, inner_ch) in iter.by_ref() {
                    match inner_ch {
                        '{' => {
                            return Err(StemNamingError::NestedOpeningBrace {
                                position: inner_idx,
                            });
                        }
                        '}' => {
                            closed = true;
                            break;
                        }
                        other => token_buf.push(other),
                    }
                }
                if !closed {
                    return Err(StemNamingError::UnclosedToken { position: idx });
                }
                let spec = parse_token_spec(&token_buf, idx)?;
                segments.push(TemplateSegment::Token(spec));
            }
            '}' => {
                if let Some(&(_, '}')) = iter.peek() {
                    iter.next();
                    literal.push('}');
                    continue;
                }
                return Err(StemNamingError::UnmatchedClosingBrace { position: idx });
            }
            other => literal.push(other),
        }
    }

    if !literal.is_empty() {
        segments.push(TemplateSegment::Literal(literal));
    }

    Ok(NamingTemplate {
        raw: template.to_string(),
        segments,
    })
}

pub fn resolve_extension(ext: &str) -> Result<String, StemNamingError> {
    let trimmed = ext.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err(StemNamingError::InvalidExtension {
            extension: ext.to_string(),
        });
    }
    if trimmed.chars().any(is_illegal_filename_char) || trimmed.contains('.') {
        return Err(StemNamingError::InvalidExtension {
            extension: ext.to_string(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

pub fn sanitize_stem_component(
    input: &str,
    policy: &SanitizePolicy,
) -> Result<(String, bool), StemNamingError> {
    policy.validate()?;

    let mut modified = false;
    let mut cleaned = String::with_capacity(input.len());

    for ch in input.chars() {
        let should_replace = is_illegal_filename_char(ch) || (!policy.allow_spaces && ch == ' ');
        if should_replace {
            modified = true;
            if policy.collapse_repeated_replacement && cleaned.ends_with(policy.replacement_char) {
                continue;
            }
            cleaned.push(policy.replacement_char);
        } else if policy.collapse_repeated_replacement
            && ch == policy.replacement_char
            && cleaned.ends_with(policy.replacement_char)
        {
            modified = true;
        } else {
            cleaned.push(ch);
        }
    }

    if policy.trim_edge_dots_and_spaces {
        let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace() || c == '.');
        if trimmed.len() != cleaned.len() {
            modified = true;
            cleaned = trimmed.to_string();
        }
    }

    if cleaned.is_empty() {
        return Err(StemNamingError::EmptyResolvedStem);
    }

    if policy.escape_windows_reserved && is_windows_reserved_name(&cleaned) {
        modified = true;
        cleaned.insert(0, '_');
    }

    let truncated = truncate_utf8_bytes(&cleaned, policy.max_stem_bytes);
    if truncated.len() != cleaned.len() {
        modified = true;
        cleaned = truncated.to_string();
        if policy.trim_edge_dots_and_spaces {
            cleaned = cleaned
                .trim_matches(|c: char| c.is_whitespace() || c == '.')
                .to_string();
        }
    }

    if cleaned.is_empty() {
        return Err(StemNamingError::EmptyResolvedStem);
    }

    Ok((cleaned, modified))
}

pub fn render_stem_name(
    template: &NamingTemplate,
    meta: &StemMetadata,
    policy: &SanitizePolicy,
) -> Result<(String, String, bool), StemNamingError> {
    policy.validate()?;
    if !meta.bpm.is_finite() || meta.bpm <= 0.0 || meta.bpm > 9999.0 {
        return Err(StemNamingError::InvalidBpm {
            value: format!("{}", meta.bpm),
        });
    }
    let _ = ExportDate::new(meta.date.year, meta.date.month, meta.date.day)?;
    let _ = resolve_extension(&meta.extension)?;

    let mut raw_stem = String::new();
    for segment in &template.segments {
        match segment {
            TemplateSegment::Literal(text) => raw_stem.push_str(text),
            TemplateSegment::Token(spec) => {
                let value = format_token_value(spec, meta)?;
                raw_stem.push_str(&value);
            }
        }
    }

    let (sanitized, was_sanitized) = sanitize_stem_component(&raw_stem, policy)?;
    Ok((raw_stem, sanitized, was_sanitized))
}

pub fn resolve_stem_batch(
    template: &NamingTemplate,
    items: &[StemMetadata],
    policy: &SanitizePolicy,
    strategy: CollisionStrategy,
) -> Result<StemExportBatchReport, StemNamingError> {
    policy.validate()?;

    let mut seen_keys: BTreeSet<String> = BTreeSet::new();
    let mut base_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut entries = Vec::with_capacity(items.len());
    let mut sanitized_count = 0usize;
    let mut deduplicated_count = 0usize;

    for (orig_idx, meta) in items.iter().enumerate() {
        let ext = resolve_extension(&meta.extension)?;
        let (raw_stem, base_sanitized, was_sanitized) = render_stem_name(template, meta, policy)?;
        if was_sanitized {
            sanitized_count += 1;
        }

        let base_filename = format!("{base_sanitized}.{ext}");
        let base_key = base_filename.to_lowercase();
        let count_entry = base_counts.entry(base_key.clone()).or_insert(0);
        *count_entry += 1;

        let (final_filename, was_deduplicated, collision_suffix) = if !seen_keys.contains(&base_key)
        {
            seen_keys.insert(base_key);
            (base_filename, false, None)
        } else {
            match strategy {
                CollisionStrategy::FailOnConflict => {
                    return Err(StemNamingError::FilenameCollision {
                        filename: base_filename,
                    });
                }
                CollisionStrategy::AppendCounter => {
                    let (candidate, suffix) =
                        find_free_counter_name(&base_sanitized, &ext, policy, &seen_keys)?;
                    seen_keys.insert(candidate.to_lowercase());
                    deduplicated_count += 1;
                    (candidate, true, Some(suffix))
                }
                CollisionStrategy::AppendTrackIndex => {
                    let (candidate, suffix) = find_free_index_name(
                        &base_sanitized,
                        &ext,
                        meta.index,
                        policy,
                        &seen_keys,
                    )?;
                    seen_keys.insert(candidate.to_lowercase());
                    deduplicated_count += 1;
                    (candidate, true, Some(suffix))
                }
            }
        };

        entries.push(ResolvedStemFilename {
            original_index: orig_idx,
            raw_stem,
            sanitized_stem: base_sanitized,
            extension: ext,
            final_filename,
            was_sanitized,
            was_deduplicated,
            collision_suffix,
        });
    }

    let collision_groups: BTreeMap<String, usize> = base_counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .collect();

    Ok(StemExportBatchReport {
        entries,
        sanitized_count,
        deduplicated_count,
        collision_groups,
    })
}

fn parse_token_spec(raw_token: &str, position: usize) -> Result<TokenSpec, StemNamingError> {
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return Err(StemNamingError::EmptyToken { position });
    }

    let (name_part, format_arg) = match trimmed.split_once(':') {
        Some((name, fmt_part)) => {
            let fmt_trimmed = fmt_part.trim();
            if fmt_trimmed.is_empty() {
                return Err(StemNamingError::InvalidTokenFormat {
                    token: name.trim().to_string(),
                    format: fmt_part.to_string(),
                });
            }
            (name.trim(), Some(fmt_trimmed.to_string()))
        }
        None => (trimmed, None),
    };

    let kind =
        NamingTokenKind::from_alias(name_part).ok_or_else(|| StemNamingError::UnknownToken {
            name: name_part.to_string(),
            position,
        })?;

    if let Some(ref fmt_val) = format_arg {
        validate_token_format(kind, fmt_val)?;
    }

    Ok(TokenSpec { kind, format_arg })
}

fn validate_token_format(kind: NamingTokenKind, fmt_val: &str) -> Result<(), StemNamingError> {
    match kind {
        NamingTokenKind::TrackName => Err(StemNamingError::InvalidTokenFormat {
            token: kind.canonical_name().to_string(),
            format: fmt_val.to_string(),
        }),
        NamingTokenKind::Date => match fmt_val {
            "YYYYMMDD" | "yyyymmdd" | "YYYY-MM-DD" | "yyyy-mm-dd" | "YYYY_MM_DD" | "yyyy_mm_dd" => {
                Ok(())
            }
            _ => Err(StemNamingError::InvalidTokenFormat {
                token: kind.canonical_name().to_string(),
                format: fmt_val.to_string(),
            }),
        },
        NamingTokenKind::Bpm => {
            let decimals =
                fmt_val
                    .parse::<usize>()
                    .map_err(|_| StemNamingError::InvalidTokenFormat {
                        token: kind.canonical_name().to_string(),
                        format: fmt_val.to_string(),
                    })?;
            if decimals > 2 {
                return Err(StemNamingError::InvalidTokenFormat {
                    token: kind.canonical_name().to_string(),
                    format: fmt_val.to_string(),
                });
            }
            Ok(())
        }
        NamingTokenKind::Index => {
            let width_str = fmt_val.strip_prefix('0').unwrap_or(fmt_val);
            let width =
                width_str
                    .parse::<usize>()
                    .map_err(|_| StemNamingError::InvalidTokenFormat {
                        token: kind.canonical_name().to_string(),
                        format: fmt_val.to_string(),
                    })?;
            if width == 0 || width > 8 {
                return Err(StemNamingError::InvalidTokenFormat {
                    token: kind.canonical_name().to_string(),
                    format: fmt_val.to_string(),
                });
            }
            Ok(())
        }
    }
}

fn format_token_value(spec: &TokenSpec, meta: &StemMetadata) -> Result<String, StemNamingError> {
    match spec.kind {
        NamingTokenKind::TrackName => Ok(meta.track_name.clone()),
        NamingTokenKind::Date => meta.date.format(spec.format_arg.as_deref()),
        NamingTokenKind::Bpm => {
            let decimals = match spec.format_arg.as_deref() {
                None => 0usize,
                Some(raw) => {
                    raw.parse::<usize>()
                        .map_err(|_| StemNamingError::InvalidTokenFormat {
                            token: NamingTokenKind::Bpm.canonical_name().to_string(),
                            format: raw.to_string(),
                        })?
                }
            };
            let formatted = format!("{:.*}bpm", decimals, meta.bpm);
            Ok(formatted)
        }
        NamingTokenKind::Index => {
            let width = match spec.format_arg.as_deref() {
                None => 2usize,
                Some(raw) => {
                    let stripped = raw.strip_prefix('0').unwrap_or(raw);
                    stripped
                        .parse::<usize>()
                        .map_err(|_| StemNamingError::InvalidTokenFormat {
                            token: NamingTokenKind::Index.canonical_name().to_string(),
                            format: raw.to_string(),
                        })?
                }
            };
            Ok(format!("{:0width$}", meta.index, width = width))
        }
    }
}

fn find_free_counter_name(
    base_stem: &str,
    ext: &str,
    policy: &SanitizePolicy,
    seen_keys: &BTreeSet<String>,
) -> Result<(String, String), StemNamingError> {
    for counter in 1..=9999u32 {
        let suffix = format!(
            "{}{:0width$}",
            policy.counter_separator,
            counter,
            width = policy.counter_width
        );
        let candidate_stem = build_suffixed_stem(base_stem, &suffix, policy)?;
        let candidate = format!("{candidate_stem}.{ext}");
        if !seen_keys.contains(&candidate.to_lowercase()) {
            return Ok((candidate, suffix));
        }
    }
    Err(StemNamingError::CollisionExhausted {
        base_filename: format!("{base_stem}.{ext}"),
    })
}

fn find_free_index_name(
    base_stem: &str,
    ext: &str,
    track_index: u32,
    policy: &SanitizePolicy,
    seen_keys: &BTreeSet<String>,
) -> Result<(String, String), StemNamingError> {
    let primary_suffix = format!(
        "{}idx{:0width$}",
        policy.counter_separator,
        track_index,
        width = policy.counter_width
    );
    let primary_stem = build_suffixed_stem(base_stem, &primary_suffix, policy)?;
    let primary_candidate = format!("{primary_stem}.{ext}");
    if !seen_keys.contains(&primary_candidate.to_lowercase()) {
        return Ok((primary_candidate, primary_suffix));
    }
    find_free_counter_name(&primary_stem, ext, policy, seen_keys)
}

fn build_suffixed_stem(
    base_stem: &str,
    suffix: &str,
    policy: &SanitizePolicy,
) -> Result<String, StemNamingError> {
    if suffix.len() >= policy.max_stem_bytes {
        return Err(StemNamingError::InvalidPolicy {
            reason: "最大文件名主干字节数不足以容纳冲突消歧后缀".to_string(),
        });
    }
    let keep_bytes = policy.max_stem_bytes - suffix.len();
    let trimmed_base = truncate_utf8_bytes(base_stem, keep_bytes);
    let trimmed_base = if policy.trim_edge_dots_and_spaces {
        trimmed_base.trim_end_matches(|c: char| c.is_whitespace() || c == '.')
    } else {
        trimmed_base
    };
    if trimmed_base.is_empty() {
        return Err(StemNamingError::EmptyResolvedStem);
    }
    Ok(format!("{trimmed_base}{suffix}"))
}

fn is_illegal_filename_char(ch: char) -> bool {
    matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem_before_dot = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem_before_dot.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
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

#[cfg(test)]
mod tests;
