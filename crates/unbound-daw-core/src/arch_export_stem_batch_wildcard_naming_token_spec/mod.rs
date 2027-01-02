use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemNamingError {
    EmptyTemplate,
    UnclosedToken { position: usize },
    UnmatchedCloseBrace { position: usize },
    EmptyToken { position: usize },
    UnknownToken { name: String },
    InvalidTokenFormat { name: String, spec: String },
    MissingRequiredToken { name: String },
    InvalidExtension { extension: String },
    EmptyStemList,
    DuplicateStemId { stem_id: String },
    SequenceOverflow { base_name: String },
    InvalidMaxFilenameLen { len: usize },
    PathLengthExceeded { name: String, max_len: usize },
    EmptySanitizedName { stem_id: String },
    ConflictRejected { filename: String },
    InvalidConflictConfig { reason: String },
}

impl fmt::Display for StemNamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "命名模板不能为空"),
            Self::UnclosedToken { position } => {
                write!(f, "第 {} 字符处存在未闭合的令牌占位符", position)
            }
            Self::UnmatchedCloseBrace { position } => {
                write!(f, "第 {} 字符处存在多余的右花括号", position)
            }
            Self::EmptyToken { position } => {
                write!(f, "第 {} 字符处存在空令牌名称", position)
            }
            Self::UnknownToken { name } => write!(f, "未知的命名令牌：{}", name),
            Self::InvalidTokenFormat { name, spec } => {
                write!(f, "令牌 {} 的格式说明符非法：{}", name, spec)
            }
            Self::MissingRequiredToken { name } => {
                write!(f, "缺少必填令牌取值：{}", name)
            }
            Self::InvalidExtension { extension } => {
                write!(f, "文件扩展名非法：{}", extension)
            }
            Self::EmptyStemList => write!(f, "待导出的分轨列表为空"),
            Self::DuplicateStemId { stem_id } => write!(f, "分轨标识重复：{}", stem_id),
            Self::SequenceOverflow { base_name } => {
                write!(f, "文件冲突自增序号超出上限：{}", base_name)
            }
            Self::InvalidMaxFilenameLen { len } => {
                write!(f, "最大文件名长度非法，当前值：{}", len)
            }
            Self::PathLengthExceeded { name, max_len } => {
                write!(f, "清洗截断后仍超出最大长度限制 {}：{}", max_len, name)
            }
            Self::EmptySanitizedName { stem_id } => {
                write!(f, "分轨 {} 经非法字符清洗后文件名为空", stem_id)
            }
            Self::ConflictRejected { filename } => {
                write!(
                    f,
                    "检测到输出文件名冲突且当前策略禁止自动重命名：{}",
                    filename
                )
            }
            Self::InvalidConflictConfig { reason } => {
                write!(f, "冲突处理配置非法：{}", reason)
            }
        }
    }
}

impl Error for StemNamingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformKind {
    Windows,
    Posix,
    CrossPlatform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WhitespacePolicy {
    Preserve,
    CollapseToSingle,
    ReplaceWithUnderscore,
    ReplaceWithHyphen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CasePolicy {
    Preserve,
    Lowercase,
    Uppercase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizationConfig {
    pub platform: PlatformKind,
    pub replacement: char,
    pub whitespace: WhitespacePolicy,
    pub case_policy: CasePolicy,
    pub strip_leading_dots: bool,
    pub collapse_repeated_replacements: bool,
    pub max_basename_chars: usize,
    pub reserved_suffix: String,
    pub fallback_name: String,
}

impl Default for SanitizationConfig {
    fn default() -> Self {
        Self {
            platform: PlatformKind::CrossPlatform,
            replacement: '_',
            whitespace: WhitespacePolicy::CollapseToSingle,
            case_policy: CasePolicy::Preserve,
            strip_leading_dots: true,
            collapse_repeated_replacements: true,
            max_basename_chars: 180,
            reserved_suffix: String::from("_stem"),
            fallback_name: String::from("untitled"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizationReport {
    pub sanitized: String,
    pub replaced_illegal_count: usize,
    pub trimmed_trailing_chars: usize,
    pub reserved_name_escaped: bool,
    pub truncated: bool,
    pub used_fallback: bool,
}

fn is_illegal_char(ch: char, platform: PlatformKind) -> bool {
    let code = ch as u32;
    if code == 0 {
        return true;
    }
    match platform {
        PlatformKind::Posix => ch == '/',
        PlatformKind::Windows | PlatformKind::CrossPlatform => {
            if code <= 0x1F {
                return true;
            }
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        }
    }
}

fn is_windows_reserved_name(name: &str) -> bool {
    let base = match name.split('.').next() {
        Some(part) => part,
        None => return false,
    };
    let upper = base.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if upper.len() == 4 {
        let bytes = upper.as_bytes();
        let is_com = bytes[0] == b'C' && bytes[1] == b'O' && bytes[2] == b'M';
        let is_lpt = bytes[0] == b'L' && bytes[1] == b'P' && bytes[2] == b'T';
        if (is_com || is_lpt) && (b'1'..=b'9').contains(&bytes[3]) {
            return true;
        }
    }
    false
}

fn truncate_chars(input: &str, max_chars: usize) -> (String, bool) {
    let mut out = String::new();
    let mut count = 0usize;
    let mut truncated = false;
    for ch in input.chars() {
        if count >= max_chars {
            truncated = true;
            break;
        }
        out.push(ch);
        count += 1;
    }
    (out, truncated)
}

fn strip_trailing_for_platform(mut text: String, platform: PlatformKind) -> (String, usize) {
    if matches!(platform, PlatformKind::Posix) {
        return (text, 0);
    }
    let mut trimmed = 0usize;
    while let Some(last) = text.chars().last() {
        if last == '.' || last == ' ' {
            text.pop();
            trimmed += 1;
        } else {
            break;
        }
    }
    (text, trimmed)
}

pub fn sanitize_filename_component(raw: &str, cfg: &SanitizationConfig) -> SanitizationReport {
    let safe_replacement = if is_illegal_char(cfg.replacement, cfg.platform) {
        '_'
    } else {
        cfg.replacement
    };
    let mut replaced_illegal_count = 0usize;
    let mut buf = String::with_capacity(raw.len());
    let mut prev_ws = false;
    let mut prev_rep = false;

    for ch in raw.chars() {
        if is_illegal_char(ch, cfg.platform) {
            replaced_illegal_count += 1;
            if !cfg.collapse_repeated_replacements || !prev_rep {
                buf.push(safe_replacement);
                prev_rep = true;
            }
            prev_ws = false;
            continue;
        }

        if ch.is_whitespace() {
            match cfg.whitespace {
                WhitespacePolicy::Preserve => {
                    buf.push(ch);
                    prev_rep = ch == safe_replacement;
                }
                WhitespacePolicy::CollapseToSingle => {
                    if !prev_ws {
                        buf.push(' ');
                    }
                    prev_rep = false;
                }
                WhitespacePolicy::ReplaceWithUnderscore => {
                    if !cfg.collapse_repeated_replacements || !prev_rep || safe_replacement != '_' {
                        buf.push('_');
                    }
                    prev_rep = safe_replacement == '_';
                }
                WhitespacePolicy::ReplaceWithHyphen => {
                    if !cfg.collapse_repeated_replacements || !prev_rep || safe_replacement != '-' {
                        buf.push('-');
                    }
                    prev_rep = safe_replacement == '-';
                }
            }
            prev_ws = true;
            continue;
        }

        prev_ws = false;
        let transformed = match cfg.case_policy {
            CasePolicy::Preserve => ch,
            CasePolicy::Lowercase => {
                for lc in ch.to_lowercase() {
                    buf.push(lc);
                }
                prev_rep = ch == safe_replacement;
                continue;
            }
            CasePolicy::Uppercase => {
                for uc in ch.to_uppercase() {
                    buf.push(uc);
                }
                prev_rep = ch == safe_replacement;
                continue;
            }
        };
        if transformed == safe_replacement {
            if !cfg.collapse_repeated_replacements || !prev_rep {
                buf.push(transformed);
            }
            prev_rep = true;
        } else {
            buf.push(transformed);
            prev_rep = false;
        }
    }

    if cfg.strip_leading_dots {
        let stripped = buf.trim_start_matches('.').to_string();
        buf = stripped;
    }

    let (trimmed_buf, trimmed_trailing_chars) = strip_trailing_for_platform(buf, cfg.platform);
    buf = trimmed_buf;

    let mut reserved_name_escaped = false;
    if matches!(
        cfg.platform,
        PlatformKind::Windows | PlatformKind::CrossPlatform
    ) && is_windows_reserved_name(&buf)
    {
        buf.push_str(&cfg.reserved_suffix);
        reserved_name_escaped = true;
    }

    let mut used_fallback = false;
    if buf.is_empty() {
        buf = cfg.fallback_name.clone();
        used_fallback = true;
    }

    let (final_buf, truncated) = if cfg.max_basename_chars > 0 {
        truncate_chars(&buf, cfg.max_basename_chars)
    } else {
        (buf, false)
    };
    let (final_clean, extra_trimmed) = strip_trailing_for_platform(final_buf, cfg.platform);
    let sanitized = if final_clean.is_empty() {
        used_fallback = true;
        cfg.fallback_name.clone()
    } else {
        final_clean
    };

    SanitizationReport {
        sanitized,
        replaced_illegal_count,
        trimmed_trailing_chars: trimmed_trailing_chars + extra_trimmed,
        reserved_name_escaped,
        truncated,
        used_fallback,
    }
}

pub fn normalize_extension(raw: &str) -> Result<String, StemNamingError> {
    let trimmed = raw.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err(StemNamingError::InvalidExtension {
            extension: raw.to_string(),
        });
    }
    if !trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(StemNamingError::InvalidExtension {
            extension: raw.to_string(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetadataInheritanceMode {
    Override,
    InheritOnlyIfMissing,
    StrictProjectOnly,
    MergeWithCustomKeys,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemMetadata {
    pub project_name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub bpm_hundredths: Option<u32>,
    pub time_sig_num: Option<u8>,
    pub time_sig_den: Option<u8>,
    pub key_signature: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u16>,
    pub author: Option<String>,
    pub copyright: Option<String>,
    pub comment: Option<String>,
    pub custom_tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMetadata {
    pub fields: StemMetadata,
    pub provenance: BTreeMap<String, String>,
    pub inherited_count: usize,
    pub overridden_count: usize,
}

fn non_empty_opt(value: &Option<String>) -> Option<String> {
    value
        .as_ref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

fn merge_string_field(
    field_key: &str,
    dst: &mut Option<String>,
    candidate: &Option<String>,
    source_label: &str,
    mode: MetadataInheritanceMode,
    provenance: &mut BTreeMap<String, String>,
    inherited_count: &mut usize,
    overridden_count: &mut usize,
) {
    let incoming = non_empty_opt(candidate);
    match mode {
        MetadataInheritanceMode::StrictProjectOnly => {}
        MetadataInheritanceMode::InheritOnlyIfMissing => {
            if dst.is_none()
                && let Some(val) = incoming
            {
                *dst = Some(val);
                provenance.insert(field_key.to_string(), source_label.to_string());
                *inherited_count += 1;
            }
        }
        MetadataInheritanceMode::Override | MetadataInheritanceMode::MergeWithCustomKeys => {
            if let Some(val) = incoming {
                if dst.is_some() {
                    *overridden_count += 1;
                } else {
                    *inherited_count += 1;
                }
                *dst = Some(val);
                provenance.insert(field_key.to_string(), source_label.to_string());
            }
        }
    }
}

fn merge_copy_field<T: Copy + PartialEq>(
    field_key: &str,
    dst: &mut Option<T>,
    candidate: Option<T>,
    source_label: &str,
    mode: MetadataInheritanceMode,
    provenance: &mut BTreeMap<String, String>,
    inherited_count: &mut usize,
    overridden_count: &mut usize,
) {
    match mode {
        MetadataInheritanceMode::StrictProjectOnly => {}
        MetadataInheritanceMode::InheritOnlyIfMissing => {
            if dst.is_none()
                && let Some(val) = candidate
            {
                *dst = Some(val);
                provenance.insert(field_key.to_string(), source_label.to_string());
                *inherited_count += 1;
            }
        }
        MetadataInheritanceMode::Override | MetadataInheritanceMode::MergeWithCustomKeys => {
            if let Some(val) = candidate {
                if dst.is_some() {
                    *overridden_count += 1;
                } else {
                    *inherited_count += 1;
                }
                *dst = Some(val);
                provenance.insert(field_key.to_string(), source_label.to_string());
            }
        }
    }
}

fn apply_layer(
    dst: &mut StemMetadata,
    layer: &StemMetadata,
    source_label: &str,
    mode: MetadataInheritanceMode,
    provenance: &mut BTreeMap<String, String>,
    inherited_count: &mut usize,
    overridden_count: &mut usize,
) {
    merge_string_field(
        "project_name",
        &mut dst.project_name,
        &layer.project_name,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "artist",
        &mut dst.artist,
        &layer.artist,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "album",
        &mut dst.album,
        &layer.album,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "genre",
        &mut dst.genre,
        &layer.genre,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "date",
        &mut dst.date,
        &layer.date,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_copy_field(
        "bpm_hundredths",
        &mut dst.bpm_hundredths,
        layer.bpm_hundredths,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_copy_field(
        "time_sig_num",
        &mut dst.time_sig_num,
        layer.time_sig_num,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_copy_field(
        "time_sig_den",
        &mut dst.time_sig_den,
        layer.time_sig_den,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "key_signature",
        &mut dst.key_signature,
        &layer.key_signature,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_copy_field(
        "sample_rate_hz",
        &mut dst.sample_rate_hz,
        layer.sample_rate_hz,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_copy_field(
        "bit_depth",
        &mut dst.bit_depth,
        layer.bit_depth,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "author",
        &mut dst.author,
        &layer.author,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "copyright",
        &mut dst.copyright,
        &layer.copyright,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );
    merge_string_field(
        "comment",
        &mut dst.comment,
        &layer.comment,
        source_label,
        mode,
        provenance,
        inherited_count,
        overridden_count,
    );

    if matches!(mode, MetadataInheritanceMode::StrictProjectOnly) {
        return;
    }

    for (k, v) in &layer.custom_tags {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            continue;
        }
        let prov_key = format!("tag.{}", k);
        match mode {
            MetadataInheritanceMode::InheritOnlyIfMissing => {
                if !dst.custom_tags.contains_key(k) {
                    dst.custom_tags.insert(k.clone(), trimmed.to_string());
                    provenance.insert(prov_key, source_label.to_string());
                    *inherited_count += 1;
                }
            }
            MetadataInheritanceMode::Override | MetadataInheritanceMode::MergeWithCustomKeys => {
                if dst.custom_tags.contains_key(k) {
                    *overridden_count += 1;
                } else {
                    *inherited_count += 1;
                }
                dst.custom_tags.insert(k.clone(), trimmed.to_string());
                provenance.insert(prov_key, source_label.to_string());
            }
            MetadataInheritanceMode::StrictProjectOnly => {}
        }
    }
}

pub fn resolve_metadata_hierarchy(
    project: &StemMetadata,
    bus: Option<&StemMetadata>,
    stem: Option<&StemMetadata>,
    mode: MetadataInheritanceMode,
) -> ResolvedMetadata {
    let mut fields = StemMetadata::default();
    let mut provenance = BTreeMap::new();
    let mut inherited_count = 0usize;
    let mut overridden_count = 0usize;

    let seed_mode = MetadataInheritanceMode::Override;
    apply_layer(
        &mut fields,
        project,
        "工程",
        seed_mode,
        &mut provenance,
        &mut inherited_count,
        &mut overridden_count,
    );

    if let Some(bus_meta) = bus {
        apply_layer(
            &mut fields,
            bus_meta,
            "总线",
            mode,
            &mut provenance,
            &mut inherited_count,
            &mut overridden_count,
        );
    }

    if let Some(stem_meta) = stem {
        apply_layer(
            &mut fields,
            stem_meta,
            "分轨",
            mode,
            &mut provenance,
            &mut inherited_count,
            &mut overridden_count,
        );
    }

    ResolvedMetadata {
        fields,
        provenance,
        inherited_count,
        overridden_count,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    Project,
    Track,
    TrackIndex,
    Bus,
    Stem,
    Bpm,
    SampleRate,
    BitDepth,
    Date,
    TimeSig,
    Key,
    Artist,
    Album,
    Genre,
    Channel,
    RangeStart,
    RangeEnd,
    Counter,
    Custom(String),
}

impl TokenKind {
    pub fn canonical_name(&self) -> String {
        match self {
            Self::Project => String::from("project"),
            Self::Track => String::from("track"),
            Self::TrackIndex => String::from("track_index"),
            Self::Bus => String::from("bus"),
            Self::Stem => String::from("stem"),
            Self::Bpm => String::from("bpm"),
            Self::SampleRate => String::from("sample_rate"),
            Self::BitDepth => String::from("bit_depth"),
            Self::Date => String::from("date"),
            Self::TimeSig => String::from("time_sig"),
            Self::Key => String::from("key"),
            Self::Artist => String::from("artist"),
            Self::Album => String::from("album"),
            Self::Genre => String::from("genre"),
            Self::Channel => String::from("channel"),
            Self::RangeStart => String::from("range_start"),
            Self::RangeEnd => String::from("range_end"),
            Self::Counter => String::from("counter"),
            Self::Custom(key) => format!("tag.{}", key),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenFormat {
    None,
    ZeroPad(usize),
    Decimals(usize),
    Kilohertz,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSegment {
    Literal(String),
    Token {
        kind: TokenKind,
        format: TokenFormat,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    pub raw: String,
    pub segments: Vec<TemplateSegment>,
}

impl NamingTemplate {
    pub fn required_tokens(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for seg in &self.segments {
            if let TemplateSegment::Token { kind, .. } = seg {
                set.insert(kind.canonical_name());
            }
        }
        set
    }
}

fn parse_token_kind(name: &str) -> Result<TokenKind, StemNamingError> {
    let trimmed = name.trim();
    match trimmed {
        "project" => Ok(TokenKind::Project),
        "track" => Ok(TokenKind::Track),
        "track_index" => Ok(TokenKind::TrackIndex),
        "bus" => Ok(TokenKind::Bus),
        "stem" => Ok(TokenKind::Stem),
        "bpm" => Ok(TokenKind::Bpm),
        "sample_rate" => Ok(TokenKind::SampleRate),
        "bit_depth" => Ok(TokenKind::BitDepth),
        "date" => Ok(TokenKind::Date),
        "time_sig" => Ok(TokenKind::TimeSig),
        "key" => Ok(TokenKind::Key),
        "artist" => Ok(TokenKind::Artist),
        "album" => Ok(TokenKind::Album),
        "genre" => Ok(TokenKind::Genre),
        "channel" => Ok(TokenKind::Channel),
        "range_start" => Ok(TokenKind::RangeStart),
        "range_end" => Ok(TokenKind::RangeEnd),
        "counter" => Ok(TokenKind::Counter),
        other => {
            if let Some(key) = other.strip_prefix("tag.")
                && !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Ok(TokenKind::Custom(key.to_string()));
            }
            Err(StemNamingError::UnknownToken {
                name: trimmed.to_string(),
            })
        }
    }
}

fn parse_token_format(kind: &TokenKind, spec: &str) -> Result<TokenFormat, StemNamingError> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok(TokenFormat::None);
    }
    match kind {
        TokenKind::TrackIndex | TokenKind::Counter => {
            let digits = trimmed.strip_prefix('0').unwrap_or(trimmed);
            let width =
                digits
                    .parse::<usize>()
                    .map_err(|_| StemNamingError::InvalidTokenFormat {
                        name: kind.canonical_name(),
                        spec: trimmed.to_string(),
                    })?;
            if width == 0 || width > 8 {
                return Err(StemNamingError::InvalidTokenFormat {
                    name: kind.canonical_name(),
                    spec: trimmed.to_string(),
                });
            }
            Ok(TokenFormat::ZeroPad(width))
        }
        TokenKind::Bpm => match trimmed {
            "0" => Ok(TokenFormat::Decimals(0)),
            "1" => Ok(TokenFormat::Decimals(1)),
            "2" => Ok(TokenFormat::Decimals(2)),
            _ => Err(StemNamingError::InvalidTokenFormat {
                name: kind.canonical_name(),
                spec: trimmed.to_string(),
            }),
        },
        TokenKind::SampleRate => match trimmed.to_ascii_lowercase().as_str() {
            "hz" => Ok(TokenFormat::None),
            "khz" => Ok(TokenFormat::Kilohertz),
            _ => Err(StemNamingError::InvalidTokenFormat {
                name: kind.canonical_name(),
                spec: trimmed.to_string(),
            }),
        },
        _ => Err(StemNamingError::InvalidTokenFormat {
            name: kind.canonical_name(),
            spec: trimmed.to_string(),
        }),
    }
}

pub fn parse_template(input: &str) -> Result<NamingTemplate, StemNamingError> {
    if input.trim().is_empty() {
        return Err(StemNamingError::EmptyTemplate);
    }
    let chars: Vec<char> = input.chars().collect();
    let mut segments = Vec::new();
    let mut lit = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        match chars[i] {
            '{' => {
                if i + 1 < chars.len() && chars[i + 1] == '{' {
                    lit.push('{');
                    i += 2;
                    continue;
                }
                if !lit.is_empty() {
                    segments.push(TemplateSegment::Literal(lit.clone()));
                    lit.clear();
                }
                let start = i;
                i += 1;
                let mut inner = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '}' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    inner.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    return Err(StemNamingError::UnclosedToken { position: start });
                }
                if inner.trim().is_empty() {
                    return Err(StemNamingError::EmptyToken { position: start });
                }
                let (token_name, format_spec) = match inner.split_once(':') {
                    Some((n, s)) => (n, s),
                    None => (inner.as_str(), ""),
                };
                let kind = parse_token_kind(token_name)?;
                let format = parse_token_format(&kind, format_spec)?;
                segments.push(TemplateSegment::Token { kind, format });
            }
            '}' => {
                if i + 1 < chars.len() && chars[i + 1] == '}' {
                    lit.push('}');
                    i += 2;
                    continue;
                }
                return Err(StemNamingError::UnmatchedCloseBrace { position: i });
            }
            ch => {
                lit.push(ch);
                i += 1;
            }
        }
    }

    if !lit.is_empty() {
        segments.push(TemplateSegment::Literal(lit));
    }

    Ok(NamingTemplate {
        raw: input.to_string(),
        segments,
    })
}

fn format_bpm(bpm_hundredths: u32, format: &TokenFormat) -> String {
    let whole = bpm_hundredths / 100;
    let frac = bpm_hundredths % 100;
    match format {
        TokenFormat::Decimals(0) => format!("{}", whole),
        TokenFormat::Decimals(1) => format!("{}.{}", whole, frac / 10),
        TokenFormat::Decimals(2) => format!("{}.{:02}", whole, frac),
        _ => {
            if frac == 0 {
                format!("{}", whole)
            } else {
                format!("{}.{:02}", whole, frac)
            }
        }
    }
}

fn format_sample_rate(hz: u32, format: &TokenFormat) -> String {
    match format {
        TokenFormat::Kilohertz => {
            let whole = hz / 1000;
            let tenths = (hz % 1000) / 100;
            if tenths == 0 {
                format!("{}kHz", whole)
            } else {
                format!("{}.{}kHz", whole, tenths)
            }
        }
        _ => format!("{}Hz", hz),
    }
}

fn format_padded_u32(val: u32, format: &TokenFormat) -> String {
    match format {
        TokenFormat::ZeroPad(width) => format!("{:0width$}", val, width = *width),
        _ => format!("{}", val),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportItem {
    pub stem_id: String,
    pub track_index: u32,
    pub track_name: String,
    pub bus_name: Option<String>,
    pub stem_name: Option<String>,
    pub channel_label: Option<String>,
    pub range_start: Option<String>,
    pub range_end: Option<String>,
    pub bus_metadata: Option<StemMetadata>,
    pub stem_metadata: Option<StemMetadata>,
}

fn evaluate_template(
    template: &NamingTemplate,
    item: &StemExportItem,
    resolved: &StemMetadata,
    counter: u32,
    strict_missing_tokens: bool,
) -> Result<String, StemNamingError> {
    let mut out = String::new();
    for seg in &template.segments {
        match seg {
            TemplateSegment::Literal(text) => out.push_str(text),
            TemplateSegment::Token { kind, format } => {
                let value = match kind {
                    TokenKind::Project => resolved.project_name.clone(),
                    TokenKind::Track => Some(item.track_name.clone()),
                    TokenKind::TrackIndex => Some(format_padded_u32(item.track_index, format)),
                    TokenKind::Bus => item.bus_name.clone(),
                    TokenKind::Stem => item
                        .stem_name
                        .clone()
                        .or_else(|| Some(item.track_name.clone())),
                    TokenKind::Bpm => resolved.bpm_hundredths.map(|b| format_bpm(b, format)),
                    TokenKind::SampleRate => resolved
                        .sample_rate_hz
                        .map(|sr| format_sample_rate(sr, format)),
                    TokenKind::BitDepth => resolved.bit_depth.map(|bd| format!("{}bit", bd)),
                    TokenKind::Date => resolved.date.clone(),
                    TokenKind::TimeSig => match (resolved.time_sig_num, resolved.time_sig_den) {
                        (Some(n), Some(d)) => Some(format!("{}-{}", n, d)),
                        _ => None,
                    },
                    TokenKind::Key => resolved.key_signature.clone(),
                    TokenKind::Artist => resolved.artist.clone(),
                    TokenKind::Album => resolved.album.clone(),
                    TokenKind::Genre => resolved.genre.clone(),
                    TokenKind::Channel => item.channel_label.clone(),
                    TokenKind::RangeStart => item.range_start.clone(),
                    TokenKind::RangeEnd => item.range_end.clone(),
                    TokenKind::Counter => Some(format_padded_u32(counter, format)),
                    TokenKind::Custom(k) => resolved.custom_tags.get(k).cloned(),
                };
                match value {
                    Some(v) => out.push_str(&v),
                    None => {
                        if strict_missing_tokens {
                            return Err(StemNamingError::MissingRequiredToken {
                                name: kind.canonical_name(),
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    AutoIncrement,
    FailOnConflict,
    IncludeTrackIndex,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictConfig {
    pub policy: ConflictPolicy,
    pub separator: String,
    pub start_index: u32,
    pub pad_width: usize,
    pub max_attempts: u32,
    pub case_insensitive_collision: bool,
}

impl Default for ConflictConfig {
    fn default() -> Self {
        Self {
            policy: ConflictPolicy::AutoIncrement,
            separator: String::from("_"),
            start_index: 1,
            pad_width: 2,
            max_attempts: 9999,
            case_insensitive_collision: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBatchRequest {
    pub template: NamingTemplate,
    pub extension: String,
    pub project_metadata: StemMetadata,
    pub inheritance_mode: MetadataInheritanceMode,
    pub sanitization: SanitizationConfig,
    pub conflict: ConflictConfig,
    pub existing_files: BTreeSet<String>,
    pub strict_missing_tokens: bool,
    pub items: Vec<StemExportItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedStemOutput {
    pub stem_id: String,
    pub raw_rendered_name: String,
    pub basename: String,
    pub filename: String,
    pub conflict_sequence: Option<u32>,
    pub sanitization: SanitizationReport,
    pub metadata: ResolvedMetadata,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBatchPlan {
    pub outputs: Vec<PlannedStemOutput>,
    pub collision_count: usize,
    pub sanitized_file_count: usize,
    pub truncated_file_count: usize,
    pub by_bus: BTreeMap<String, Vec<String>>,
    pub fingerprint_fnv1a64: u64,
}

fn collision_key(filename: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        filename.to_lowercase()
    } else {
        filename.to_string()
    }
}

fn fit_base_with_suffix(
    base: &str,
    suffix: &str,
    max_basename_chars: usize,
    platform: PlatformKind,
) -> Result<String, StemNamingError> {
    if max_basename_chars == 0 {
        return Ok(format!("{}{}", base, suffix));
    }
    let suffix_len = suffix.chars().count();
    if suffix_len >= max_basename_chars {
        return Err(StemNamingError::PathLengthExceeded {
            name: format!("{}{}", base, suffix),
            max_len: max_basename_chars,
        });
    }
    let allowed_base = max_basename_chars - suffix_len;
    let (trimmed_base, _) = truncate_chars(base, allowed_base);
    let (clean_base, _) = strip_trailing_for_platform(trimmed_base, platform);
    Ok(format!("{}{}", clean_base, suffix))
}

fn fnv1a64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn validate_conflict_config(cfg: &ConflictConfig) -> Result<(), StemNamingError> {
    if cfg.max_attempts == 0 {
        return Err(StemNamingError::InvalidConflictConfig {
            reason: String::from("最大冲突尝试次数必须大于 0"),
        });
    }
    if cfg.pad_width > 8 {
        return Err(StemNamingError::InvalidConflictConfig {
            reason: String::from("冲突序号补零宽度不能超过 8"),
        });
    }
    if cfg.separator.is_empty() {
        return Err(StemNamingError::InvalidConflictConfig {
            reason: String::from("冲突序号分隔符不能为空"),
        });
    }
    Ok(())
}

pub fn plan_stem_batch_export(
    request: &StemBatchRequest,
) -> Result<StemBatchPlan, StemNamingError> {
    if request.items.is_empty() {
        return Err(StemNamingError::EmptyStemList);
    }
    validate_conflict_config(&request.conflict)?;
    let ext = normalize_extension(&request.extension)?;

    let max_base_cfg = request.sanitization.max_basename_chars;
    if max_base_cfg > 0 && max_base_cfg < 4 {
        return Err(StemNamingError::InvalidMaxFilenameLen { len: max_base_cfg });
    }

    let mut seen_ids = BTreeSet::new();
    for item in &request.items {
        if !seen_ids.insert(item.stem_id.clone()) {
            return Err(StemNamingError::DuplicateStemId {
                stem_id: item.stem_id.clone(),
            });
        }
    }

    let mut occupied = BTreeSet::new();
    for existing in &request.existing_files {
        occupied.insert(collision_key(
            existing,
            request.conflict.case_insensitive_collision,
        ));
    }

    let mut outputs = Vec::with_capacity(request.items.len());
    let mut collision_count = 0usize;
    let mut sanitized_file_count = 0usize;
    let mut truncated_file_count = 0usize;
    let mut by_bus: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

    for (idx, item) in request.items.iter().enumerate() {
        let resolved = resolve_metadata_hierarchy(
            &request.project_metadata,
            item.bus_metadata.as_ref(),
            item.stem_metadata.as_ref(),
            request.inheritance_mode,
        );

        let counter = (idx as u32) + 1;
        let raw_rendered_name = evaluate_template(
            &request.template,
            item,
            &resolved.fields,
            counter,
            request.strict_missing_tokens,
        )?;

        let mut report = sanitize_filename_component(&raw_rendered_name, &request.sanitization);
        if report.sanitized.trim().is_empty() {
            return Err(StemNamingError::EmptySanitizedName {
                stem_id: item.stem_id.clone(),
            });
        }

        let mut warnings = Vec::new();
        if report.replaced_illegal_count > 0 {
            warnings.push(format!(
                "已替换 {} 个非法文件名字符",
                report.replaced_illegal_count
            ));
        }
        if report.reserved_name_escaped {
            warnings.push(String::from("命中系统保留文件名，已自动追加保护后缀"));
        }
        if report.used_fallback {
            warnings.push(String::from("原始名称清洗后为空，已回退默认名称"));
        }
        if report.truncated {
            warnings.push(format!(
                "文件名超过上限 {} 字符，已执行截断",
                request.sanitization.max_basename_chars
            ));
        }

        let candidate_filename = format!("{}.{}", report.sanitized, ext);
        let candidate_key = collision_key(
            &candidate_filename,
            request.conflict.case_insensitive_collision,
        );

        let (final_base, final_filename, conflict_sequence) = if !occupied.contains(&candidate_key)
        {
            occupied.insert(candidate_key);
            (report.sanitized.clone(), candidate_filename, None)
        } else {
            collision_count += 1;
            match request.conflict.policy {
                ConflictPolicy::FailOnConflict => {
                    return Err(StemNamingError::ConflictRejected {
                        filename: candidate_filename,
                    });
                }
                ConflictPolicy::IncludeTrackIndex => {
                    let track_suffix =
                        format!("{}t{:02}", request.conflict.separator, item.track_index);
                    let with_track = fit_base_with_suffix(
                        &report.sanitized,
                        &track_suffix,
                        request.sanitization.max_basename_chars,
                        request.sanitization.platform,
                    )?;
                    let with_track_file = format!("{}.{}", with_track, ext);
                    let with_track_key = collision_key(
                        &with_track_file,
                        request.conflict.case_insensitive_collision,
                    );
                    if !occupied.contains(&with_track_key) {
                        occupied.insert(with_track_key);
                        warnings.push(format!("检测到冲突，已附加轨道序号后缀：{}", track_suffix));
                        (with_track, with_track_file, None)
                    } else {
                        let resolved_seq = resolve_auto_increment(
                            &with_track,
                            &ext,
                            &request.conflict,
                            request.sanitization.max_basename_chars,
                            request.sanitization.platform,
                            &mut occupied,
                        )?;
                        warnings.push(format!(
                            "轨道序号后缀仍冲突，已自动追加序号：{}",
                            resolved_seq.2
                        ));
                        (resolved_seq.0, resolved_seq.1, Some(resolved_seq.2))
                    }
                }
                ConflictPolicy::AutoIncrement => {
                    let resolved_seq = resolve_auto_increment(
                        &report.sanitized,
                        &ext,
                        &request.conflict,
                        request.sanitization.max_basename_chars,
                        request.sanitization.platform,
                        &mut occupied,
                    )?;
                    warnings.push(format!(
                        "检测到同名冲突，已自动追加序号：{}",
                        resolved_seq.2
                    ));
                    (resolved_seq.0, resolved_seq.1, Some(resolved_seq.2))
                }
            }
        };

        if final_base != report.sanitized {
            let expected_len = final_base.chars().count();
            if request.sanitization.max_basename_chars > 0
                && expected_len == request.sanitization.max_basename_chars
                && report.sanitized.chars().count() >= request.sanitization.max_basename_chars
            {
                report.truncated = true;
            }
        }

        if report.replaced_illegal_count > 0
            || report.reserved_name_escaped
            || report.trimmed_trailing_chars > 0
            || report.used_fallback
        {
            sanitized_file_count += 1;
        }
        if report.truncated {
            truncated_file_count += 1;
        }

        let bus_key = item
            .bus_name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| String::from("Master"));
        by_bus
            .entry(bus_key)
            .or_default()
            .push(final_filename.clone());

        hash = fnv1a64_update(hash, item.stem_id.as_bytes());
        hash = fnv1a64_update(hash, b"|");
        hash = fnv1a64_update(hash, final_filename.as_bytes());
        hash = fnv1a64_update(hash, b"\n");

        outputs.push(PlannedStemOutput {
            stem_id: item.stem_id.clone(),
            raw_rendered_name,
            basename: final_base,
            filename: final_filename,
            conflict_sequence,
            sanitization: report,
            metadata: resolved,
            warnings,
        });
    }

    Ok(StemBatchPlan {
        outputs,
        collision_count,
        sanitized_file_count,
        truncated_file_count,
        by_bus,
        fingerprint_fnv1a64: hash,
    })
}

fn resolve_auto_increment(
    base: &str,
    ext: &str,
    conflict: &ConflictConfig,
    max_basename_chars: usize,
    platform: PlatformKind,
    occupied: &mut BTreeSet<String>,
) -> Result<(String, String, u32), StemNamingError> {
    let mut seq = conflict.start_index;
    for _ in 0..conflict.max_attempts {
        let suffix = if conflict.pad_width > 0 {
            format!(
                "{}{:0width$}",
                conflict.separator,
                seq,
                width = conflict.pad_width
            )
        } else {
            format!("{}{}", conflict.separator, seq)
        };
        let fitted = fit_base_with_suffix(base, &suffix, max_basename_chars, platform)?;
        let candidate_file = format!("{}.{}", fitted, ext);
        let key = collision_key(&candidate_file, conflict.case_insensitive_collision);
        if !occupied.contains(&key) {
            occupied.insert(key);
            return Ok((fitted, candidate_file, seq));
        }
        seq = seq
            .checked_add(1)
            .ok_or_else(|| StemNamingError::SequenceOverflow {
                base_name: base.to_string(),
            })?;
    }
    Err(StemNamingError::SequenceOverflow {
        base_name: base.to_string(),
    })
}

#[cfg(test)]
mod tests;
