use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingError {
    EmptyTemplate,
    UnclosedBrace { position: usize },
    UnexpectedClosingBrace { position: usize },
    EmptyTokenName { position: usize },
    InvalidTokenChar { position: usize, ch: char },
    InvalidFormatWidth { token: String, raw: String },
    UnknownToken { token: String },
    MissingTokenValue { token: String },
    EmptyExtension,
    InvalidExtension { extension: String },
    InvalidBudgetConfig { detail: String },
    InvalidNumberingConfig { detail: String },
    DirectoryTooLong { required: usize, budget: usize },
    ExtensionTooLong { required: usize, budget: usize },
    BudgetExhausted { stem: String, budget: usize },
    CollisionLimitExceeded { stem: String, limit: u32 },
    EmptyBatch,
    DuplicateTrackId { track_id: String },
    InvalidUtf8LengthMetric,
    ManifestCorrupted { detail: String },
}

impl fmt::Display for NamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "命名模板不能为空"),
            Self::UnclosedBrace { position } => {
                write!(f, "位置 {} 处存在未闭合的花括号令牌", position)
            }
            Self::UnexpectedClosingBrace { position } => {
                write!(f, "位置 {} 处出现多余的右花括号", position)
            }
            Self::EmptyTokenName { position } => {
                write!(f, "位置 {} 处的令牌名称为空", position)
            }
            Self::InvalidTokenChar { position, ch } => {
                write!(f, "位置 {} 处的令牌包含非法字符 '{}'", position, ch)
            }
            Self::InvalidFormatWidth { token, raw } => {
                write!(f, "令牌 '{}' 的补零宽度配置无效：'{}'", token, raw)
            }
            Self::UnknownToken { token } => {
                write!(f, "遇到未知命名令牌：'{}'", token)
            }
            Self::MissingTokenValue { token } => {
                write!(f, "命名令牌 '{}' 缺少对应值", token)
            }
            Self::EmptyExtension => write!(f, "输出文件扩展名不能为空"),
            Self::InvalidExtension { extension } => {
                write!(f, "输出文件扩展名非法：'{}'", extension)
            }
            Self::InvalidBudgetConfig { detail } => {
                write!(f, "路径长度预算配置无效：{}", detail)
            }
            Self::InvalidNumberingConfig { detail } => {
                write!(f, "重名编号配置无效：{}", detail)
            }
            Self::DirectoryTooLong { required, budget } => {
                write!(f, "输出目录前缀长度 {} 超出总路径预算 {}", required, budget)
            }
            Self::ExtensionTooLong { required, budget } => {
                write!(
                    f,
                    "扩展名与分隔点长度 {} 超出文件名可用预算 {}",
                    required, budget
                )
            }
            Self::BudgetExhausted { stem, budget } => {
                write!(
                    f,
                    "分轨主干 '{}' 截断与消歧后仍无法满足长度预算 {}",
                    stem, budget
                )
            }
            Self::CollisionLimitExceeded { stem, limit } => {
                write!(f, "分轨主干 '{}' 的重名消歧次数已达上限 {}", stem, limit)
            }
            Self::EmptyBatch => write!(f, "批量分轨导出清单不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "批量导出清单中存在重复轨道标识：'{}'", track_id)
            }
            Self::InvalidUtf8LengthMetric => write!(f, "长度度量方式配置无效"),
            Self::ManifestCorrupted { detail } => {
                write!(f, "导出命名清单校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for NamingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetPlatform {
    Windows,
    MacOs,
    Linux,
    CrossPlatformUnion,
}

impl TargetPlatform {
    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::CrossPlatformUnion => "跨平台并集",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LengthUnit {
    Utf8Bytes,
    Utf16CodeUnits,
    UnicodeScalars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnknownTokenPolicy {
    RejectError,
    PreserveLiteral,
    ReplaceEmpty,
    ReplaceFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissingValuePolicy {
    RejectError,
    UseFallback,
    UseEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaseTransform {
    Preserve,
    Lowercase,
    Uppercase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionStyle {
    UnderscoreNumber,
    DashNumber,
    ParenthesizedSpace,
    DotNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruncationStrategy {
    Tail,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReservedNameAction {
    PrefixUnderscore,
    SuffixUnderscore,
    SuffixTag,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    Track,
    TrackIndex,
    Project,
    Artist,
    Album,
    Group,
    Role,
    Bpm,
    Date,
    Time,
    SampleRate,
    BitDepth,
    Channels,
    Format,
    Region,
    Take,
    Version,
    KeySignature,
    StartTimecode,
    EndTimecode,
    Custom(String),
}

impl TokenKind {
    pub fn from_name(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "track" | "stem" | "trackname" => Self::Track,
            "tracknum" | "index" | "num" => Self::TrackIndex,
            "project" | "proj" | "song" => Self::Project,
            "artist" => Self::Artist,
            "album" => Self::Album,
            "group" | "bus" | "folder" => Self::Group,
            "role" => Self::Role,
            "bpm" | "tempo" => Self::Bpm,
            "date" => Self::Date,
            "time" => Self::Time,
            "samplerate" | "sr" | "rate" => Self::SampleRate,
            "bitdepth" | "bits" | "depth" => Self::BitDepth,
            "channels" | "ch" | "layout" => Self::Channels,
            "format" | "fmt" | "ext" => Self::Format,
            "region" | "marker" | "section" => Self::Region,
            "take" => Self::Take,
            "version" | "ver" => Self::Version,
            "key" | "keysignature" => Self::KeySignature,
            "start" | "starttime" => Self::StartTimecode,
            "end" | "endtime" => Self::EndTimecode,
            _ => Self::Custom(lower),
        }
    }

    pub fn canonical_name(&self) -> &str {
        match self {
            Self::Track => "track",
            Self::TrackIndex => "tracknum",
            Self::Project => "project",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Group => "group",
            Self::Role => "role",
            Self::Bpm => "bpm",
            Self::Date => "date",
            Self::Time => "time",
            Self::SampleRate => "samplerate",
            Self::BitDepth => "bitdepth",
            Self::Channels => "channels",
            Self::Format => "format",
            Self::Region => "region",
            Self::Take => "take",
            Self::Version => "version",
            Self::KeySignature => "key",
            Self::StartTimecode => "start",
            Self::EndTimecode => "end",
            Self::Custom(name) => name.as_str(),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Custom(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpec {
    pub raw_name: String,
    pub kind: TokenKind,
    pub pad_width: Option<usize>,
    pub default_value: Option<String>,
    pub braced: bool,
    pub position: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSegment {
    Literal(String),
    Token(TokenSpec),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTemplate {
    pub raw: String,
    pub segments: Vec<TemplateSegment>,
}

impl ParsedTemplate {
    pub fn token_count(&self) -> usize {
        self.segments
            .iter()
            .filter(|seg| matches!(seg, TemplateSegment::Token(_)))
            .count()
    }

    pub fn used_tokens(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for seg in &self.segments {
            if let TemplateSegment::Token(spec) = seg {
                set.insert(spec.kind.canonical_name().to_string());
            }
        }
        set
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenExpandOptions {
    pub unknown_policy: UnknownTokenPolicy,
    pub missing_policy: MissingValuePolicy,
    pub unknown_fallback: String,
    pub missing_fallback: String,
    pub decimal_bpm_separator: char,
    pub samplerate_khz: bool,
}

impl Default for TokenExpandOptions {
    fn default() -> Self {
        Self {
            unknown_policy: UnknownTokenPolicy::RejectError,
            missing_policy: MissingValuePolicy::UseFallback,
            unknown_fallback: "unknown".to_string(),
            missing_fallback: "untitled".to_string(),
            decimal_bpm_separator: 'p',
            samplerate_khz: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizePolicy {
    pub platform: TargetPlatform,
    pub replacement_char: char,
    pub collapse_whitespace: bool,
    pub whitespace_to_underscore: bool,
    pub collapse_repeated_separators: bool,
    pub trim_leading_trailing_separators: bool,
    pub trim_trailing_dots_and_spaces: bool,
    pub guard_hidden_leading_dot: bool,
    pub allow_unicode_letters: bool,
    pub case_transform: CaseTransform,
    pub empty_fallback_stem: String,
    pub reserved_name_action: ReservedNameAction,
    pub reserved_suffix: String,
}

impl Default for SanitizePolicy {
    fn default() -> Self {
        Self {
            platform: TargetPlatform::CrossPlatformUnion,
            replacement_char: '_',
            collapse_whitespace: true,
            whitespace_to_underscore: true,
            collapse_repeated_separators: true,
            trim_leading_trailing_separators: true,
            trim_trailing_dots_and_spaces: true,
            guard_hidden_leading_dot: true,
            allow_unicode_letters: true,
            case_transform: CaseTransform::Preserve,
            empty_fallback_stem: "untitled_stem".to_string(),
            reserved_name_action: ReservedNameAction::PrefixUnderscore,
            reserved_suffix: "_file".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathBudgetConfig {
    pub max_filename_units: usize,
    pub max_full_path_units: usize,
    pub filename_unit: LengthUnit,
    pub full_path_unit: LengthUnit,
    pub truncation_strategy: TruncationStrategy,
    pub middle_ellipsis: String,
    pub reserve_suffix_chars: usize,
}

impl PathBudgetConfig {
    pub fn cross_platform_safe() -> Self {
        Self {
            max_filename_units: 255,
            max_full_path_units: 240,
            filename_unit: LengthUnit::Utf8Bytes,
            full_path_unit: LengthUnit::Utf16CodeUnits,
            truncation_strategy: TruncationStrategy::Tail,
            middle_ellipsis: "~".to_string(),
            reserve_suffix_chars: 6,
        }
    }

    pub fn windows_strict() -> Self {
        Self {
            max_filename_units: 255,
            max_full_path_units: 259,
            filename_unit: LengthUnit::Utf16CodeUnits,
            full_path_unit: LengthUnit::Utf16CodeUnits,
            truncation_strategy: TruncationStrategy::Tail,
            middle_ellipsis: "~".to_string(),
            reserve_suffix_chars: 6,
        }
    }

    pub fn linux_ext4() -> Self {
        Self {
            max_filename_units: 255,
            max_full_path_units: 4096,
            filename_unit: LengthUnit::Utf8Bytes,
            full_path_unit: LengthUnit::Utf8Bytes,
            truncation_strategy: TruncationStrategy::Middle,
            middle_ellipsis: "~".to_string(),
            reserve_suffix_chars: 6,
        }
    }

    pub fn validate(&self) -> Result<(), NamingError> {
        if self.max_filename_units < 8 {
            return Err(NamingError::InvalidBudgetConfig {
                detail: "单文件名最大长度不能小于 8".to_string(),
            });
        }
        if self.max_full_path_units < 16 {
            return Err(NamingError::InvalidBudgetConfig {
                detail: "完整路径最大长度不能小于 16".to_string(),
            });
        }
        Ok(())
    }
}

impl Default for PathBudgetConfig {
    fn default() -> Self {
        Self::cross_platform_safe()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionPolicy {
    pub style: CollisionStyle,
    pub start_index: u32,
    pub zero_pad_width: usize,
    pub max_attempts: u32,
}

impl CollisionPolicy {
    pub fn validate(&self) -> Result<(), NamingError> {
        if self.start_index == 0 {
            return Err(NamingError::InvalidNumberingConfig {
                detail: "重名编号起始值必须大于等于 1".to_string(),
            });
        }
        if self.max_attempts == 0 {
            return Err(NamingError::InvalidNumberingConfig {
                detail: "重名消歧最大尝试次数必须大于等于 1".to_string(),
            });
        }
        Ok(())
    }

    pub fn format_suffix(&self, number: u32) -> String {
        let digits = if self.zero_pad_width > 0 {
            format!("{:0width$}", number, width = self.zero_pad_width)
        } else {
            number.to_string()
        };
        match self.style {
            CollisionStyle::UnderscoreNumber => format!("_{}", digits),
            CollisionStyle::DashNumber => format!("-{}", digits),
            CollisionStyle::ParenthesizedSpace => format!(" ({})", digits),
            CollisionStyle::DotNumber => format!(".{}", digits),
        }
    }
}

impl Default for CollisionPolicy {
    fn default() -> Self {
        Self {
            style: CollisionStyle::UnderscoreNumber,
            start_index: 2,
            zero_pad_width: 0,
            max_attempts: 9999,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemTokenContext {
    pub track_id: String,
    pub values: BTreeMap<String, String>,
    pub custom_values: BTreeMap<String, String>,
}

impl StemTokenContext {
    pub fn new(track_id: &str) -> Self {
        Self {
            track_id: track_id.to_string(),
            values: BTreeMap::new(),
            custom_values: BTreeMap::new(),
        }
    }

    pub fn with_track(mut self, name: &str) -> Self {
        self.values.insert("track".to_string(), name.to_string());
        self
    }

    pub fn with_track_index(mut self, index: u32) -> Self {
        self.values
            .insert("tracknum".to_string(), index.to_string());
        self
    }

    pub fn with_project(mut self, project: &str) -> Self {
        self.values
            .insert("project".to_string(), project.to_string());
        self
    }

    pub fn with_artist(mut self, artist: &str) -> Self {
        self.values.insert("artist".to_string(), artist.to_string());
        self
    }

    pub fn with_album(mut self, album: &str) -> Self {
        self.values.insert("album".to_string(), album.to_string());
        self
    }

    pub fn with_group(mut self, group: &str) -> Self {
        self.values.insert("group".to_string(), group.to_string());
        self
    }

    pub fn with_role(mut self, role: &str) -> Self {
        self.values.insert("role".to_string(), role.to_string());
        self
    }

    pub fn with_bpm(mut self, bpm: &str) -> Self {
        self.values.insert("bpm".to_string(), bpm.to_string());
        self
    }

    pub fn with_date(mut self, date: &str) -> Self {
        self.values.insert("date".to_string(), date.to_string());
        self
    }

    pub fn with_time(mut self, time: &str) -> Self {
        self.values.insert("time".to_string(), time.to_string());
        self
    }

    pub fn with_sample_rate(mut self, sample_rate_hz: u32) -> Self {
        self.values
            .insert("samplerate".to_string(), sample_rate_hz.to_string());
        self
    }

    pub fn with_bit_depth(mut self, bit_depth: u16) -> Self {
        self.values
            .insert("bitdepth".to_string(), bit_depth.to_string());
        self
    }

    pub fn with_channels(mut self, channels: &str) -> Self {
        self.values
            .insert("channels".to_string(), channels.to_string());
        self
    }

    pub fn with_format(mut self, format: &str) -> Self {
        self.values.insert("format".to_string(), format.to_string());
        self
    }

    pub fn with_region(mut self, region: &str) -> Self {
        self.values.insert("region".to_string(), region.to_string());
        self
    }

    pub fn with_take(mut self, take: u32) -> Self {
        self.values.insert("take".to_string(), take.to_string());
        self
    }

    pub fn with_version(mut self, version: &str) -> Self {
        self.values
            .insert("version".to_string(), version.to_string());
        self
    }

    pub fn with_key_signature(mut self, key: &str) -> Self {
        self.values.insert("key".to_string(), key.to_string());
        self
    }

    pub fn with_custom(mut self, key: &str, value: &str) -> Self {
        self.custom_values
            .insert(key.to_ascii_lowercase(), value.to_string());
        self
    }

    pub fn lookup(&self, kind: &TokenKind) -> Option<&str> {
        match kind {
            TokenKind::Custom(name) => self.custom_values.get(name).map(String::as_str),
            other => self.values.get(other.canonical_name()).map(String::as_str),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizeDiagnostics {
    pub replaced_chars: usize,
    pub removed_control_chars: usize,
    pub collapsed_separators: usize,
    pub trimmed_edges: bool,
    pub reserved_name_escaped: bool,
    pub hidden_dot_escaped: bool,
    pub fallback_used: bool,
    pub truncated: bool,
    pub original_filename_units: usize,
    pub final_filename_units: usize,
}

impl Default for SanitizeDiagnostics {
    fn default() -> Self {
        Self {
            replaced_chars: 0,
            removed_control_chars: 0,
            collapsed_separators: 0,
            trimmed_edges: false,
            reserved_name_escaped: false,
            hidden_dot_escaped: false,
            fallback_used: false,
            truncated: false,
            original_filename_units: 0,
            final_filename_units: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStemPath {
    pub track_id: String,
    pub expanded_raw: String,
    pub sanitized_stem: String,
    pub final_stem: String,
    pub extension: String,
    pub filename: String,
    pub full_path: String,
    pub collision_index: Option<u32>,
    pub used_tokens: BTreeSet<String>,
    pub diagnostics: SanitizeDiagnostics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchExportPlan {
    pub entries: Vec<ResolvedStemPath>,
    pub collision_count: usize,
    pub truncated_count: usize,
    pub reserved_escaped_count: usize,
    pub manifest_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPipelineConfig {
    pub directory: String,
    pub extension: String,
    pub path_separator: char,
    pub expand_options: TokenExpandOptions,
    pub sanitize_policy: SanitizePolicy,
    pub budget_config: PathBudgetConfig,
    pub collision_policy: CollisionPolicy,
}

impl ExportPipelineConfig {
    pub fn new(directory: &str, extension: &str) -> Self {
        Self {
            directory: directory.to_string(),
            extension: extension.to_string(),
            path_separator: '/',
            expand_options: TokenExpandOptions::default(),
            sanitize_policy: SanitizePolicy::default(),
            budget_config: PathBudgetConfig::default(),
            collision_policy: CollisionPolicy::default(),
        }
    }
}

pub fn parse_template(input: &str) -> Result<ParsedTemplate, NamingError> {
    if input.is_empty() {
        return Err(NamingError::EmptyTemplate);
    }
    let bytes = input.as_bytes();
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut idx = 0usize;

    while idx < bytes.len() {
        let ch = input[idx..].chars().next().unwrap_or('\0');
        if ch == '$' {
            let next_idx = idx + ch.len_utf8();
            if next_idx < bytes.len() && bytes[next_idx] == b'$' {
                literal.push('$');
                idx = next_idx + 1;
                continue;
            }
            if next_idx < bytes.len() && bytes[next_idx] == b'{' {
                if !literal.is_empty() {
                    segments.push(TemplateSegment::Literal(std::mem::take(&mut literal)));
                }
                let inner_start = next_idx + 1;
                let mut cursor = inner_start;
                let mut closed = false;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'}' {
                        closed = true;
                        break;
                    }
                    cursor += 1;
                }
                if !closed {
                    return Err(NamingError::UnclosedBrace { position: idx });
                }
                let inner = &input[inner_start..cursor];
                let spec = parse_braced_token(inner, idx)?;
                segments.push(TemplateSegment::Token(spec));
                idx = cursor + 1;
                continue;
            }
            if next_idx < bytes.len() {
                let first = input[next_idx..].chars().next().unwrap_or('\0');
                if is_token_start_char(first) {
                    if !literal.is_empty() {
                        segments.push(TemplateSegment::Literal(std::mem::take(&mut literal)));
                    }
                    let mut end = next_idx + first.len_utf8();
                    while end < bytes.len() {
                        let c = input[end..].chars().next().unwrap_or('\0');
                        if is_token_continue_char(c) {
                            end += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let raw_name = &input[next_idx..end];
                    let kind = TokenKind::from_name(raw_name);
                    segments.push(TemplateSegment::Token(TokenSpec {
                        raw_name: raw_name.to_string(),
                        kind,
                        pad_width: None,
                        default_value: None,
                        braced: false,
                        position: idx,
                    }));
                    idx = end;
                    continue;
                }
            }
            literal.push('$');
            idx = next_idx;
            continue;
        }
        if ch == '}' {
            return Err(NamingError::UnexpectedClosingBrace { position: idx });
        }
        literal.push(ch);
        idx += ch.len_utf8();
    }

    if !literal.is_empty() {
        segments.push(TemplateSegment::Literal(literal));
    }

    Ok(ParsedTemplate {
        raw: input.to_string(),
        segments,
    })
}

fn parse_braced_token(inner: &str, position: usize) -> Result<TokenSpec, NamingError> {
    if inner.trim().is_empty() {
        return Err(NamingError::EmptyTokenName { position });
    }
    let (head, default_value) = match inner.split_once(':') {
        Some((h, d)) => (h, Some(d.to_string())),
        None => (inner, None),
    };
    let (raw_name, pad_width) = match head.split_once('%') {
        Some((name, width_raw)) => {
            let parsed =
                width_raw
                    .parse::<usize>()
                    .map_err(|_| NamingError::InvalidFormatWidth {
                        token: name.to_string(),
                        raw: width_raw.to_string(),
                    })?;
            if parsed == 0 || parsed > 16 {
                return Err(NamingError::InvalidFormatWidth {
                    token: name.to_string(),
                    raw: width_raw.to_string(),
                });
            }
            (name, Some(parsed))
        }
        None => (head, None),
    };
    if raw_name.is_empty() {
        return Err(NamingError::EmptyTokenName { position });
    }
    let mut chars = raw_name.chars();
    if let Some(first) = chars.next() {
        if !is_token_start_char(first) {
            return Err(NamingError::InvalidTokenChar {
                position,
                ch: first,
            });
        }
    }
    for ch in chars {
        if !is_token_continue_char(ch) {
            return Err(NamingError::InvalidTokenChar { position, ch });
        }
    }
    let kind = TokenKind::from_name(raw_name);
    Ok(TokenSpec {
        raw_name: raw_name.to_string(),
        kind,
        pad_width,
        default_value,
        braced: true,
        position,
    })
}

fn is_token_start_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_token_continue_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

pub fn expand_template(
    template: &ParsedTemplate,
    ctx: &StemTokenContext,
    options: &TokenExpandOptions,
) -> Result<String, NamingError> {
    let mut out = String::new();
    for seg in &template.segments {
        match seg {
            TemplateSegment::Literal(lit) => out.push_str(lit),
            TemplateSegment::Token(spec) => {
                if !spec.kind.is_known() && ctx.lookup(&spec.kind).is_none() {
                    if let Some(def) = &spec.default_value {
                        out.push_str(def);
                        continue;
                    }
                    match options.unknown_policy {
                        UnknownTokenPolicy::RejectError => {
                            return Err(NamingError::UnknownToken {
                                token: spec.raw_name.clone(),
                            });
                        }
                        UnknownTokenPolicy::PreserveLiteral => {
                            if spec.braced {
                                out.push_str("${");
                                out.push_str(&spec.raw_name);
                                out.push('}');
                            } else {
                                out.push('$');
                                out.push_str(&spec.raw_name);
                            }
                        }
                        UnknownTokenPolicy::ReplaceEmpty => {}
                        UnknownTokenPolicy::ReplaceFallback => {
                            out.push_str(&options.unknown_fallback);
                        }
                    }
                    continue;
                }
                let raw_val = match ctx.lookup(&spec.kind) {
                    Some(v) if !v.is_empty() => v.to_string(),
                    _ => {
                        if let Some(def) = &spec.default_value {
                            def.clone()
                        } else {
                            match options.missing_policy {
                                MissingValuePolicy::RejectError => {
                                    return Err(NamingError::MissingTokenValue {
                                        token: spec.raw_name.clone(),
                                    });
                                }
                                MissingValuePolicy::UseFallback => options.missing_fallback.clone(),
                                MissingValuePolicy::UseEmpty => String::new(),
                            }
                        }
                    }
                };
                let formatted = format_token_value(&spec.kind, &raw_val, spec.pad_width, options);
                out.push_str(&formatted);
            }
        }
    }
    Ok(out)
}

fn format_token_value(
    kind: &TokenKind,
    raw: &str,
    pad_width: Option<usize>,
    options: &TokenExpandOptions,
) -> String {
    match kind {
        TokenKind::Bpm => {
            if options.decimal_bpm_separator == '.' {
                raw.to_string()
            } else {
                raw.replace('.', &options.decimal_bpm_separator.to_string())
            }
        }
        TokenKind::SampleRate => {
            if options.samplerate_khz {
                if let Ok(hz) = raw.parse::<u32>() {
                    if hz % 1000 == 0 {
                        return format!("{}k", hz / 1000);
                    }
                    let whole = hz / 1000;
                    let frac = (hz % 1000) / 100;
                    return format!("{}{}k", whole, frac);
                }
            }
            raw.to_string()
        }
        TokenKind::TrackIndex | TokenKind::Take => {
            if let Some(width) = pad_width {
                if let Ok(num) = raw.parse::<u64>() {
                    return format!("{:0width$}", num, width = width);
                }
            }
            raw.to_string()
        }
        _ => {
            if let Some(width) = pad_width {
                if raw.len() < width && raw.chars().all(|c| c.is_ascii_digit()) {
                    return format!("{:0>width$}", raw, width = width);
                }
            }
            raw.to_string()
        }
    }
}

pub fn normalize_extension(ext: &str) -> Result<String, NamingError> {
    let trimmed = ext.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err(NamingError::EmptyExtension);
    }
    for ch in trimmed.chars() {
        if ch.is_control() || is_forbidden_char(ch, TargetPlatform::CrossPlatformUnion) || ch == '.'
        {
            return Err(NamingError::InvalidExtension {
                extension: ext.to_string(),
            });
        }
    }
    Ok(trimmed.to_ascii_lowercase())
}

pub fn is_forbidden_char(ch: char, platform: TargetPlatform) -> bool {
    if ch == '\0' {
        return true;
    }
    match platform {
        TargetPlatform::Linux => ch == '/',
        TargetPlatform::MacOs => ch == '/' || ch == ':',
        TargetPlatform::Windows | TargetPlatform::CrossPlatformUnion => {
            let code = ch as u32;
            if code <= 0x1F || code == 0x7F {
                return true;
            }
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        }
    }
}

pub fn is_windows_reserved_device_name(name: &str) -> bool {
    let trimmed = name.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return false;
    }
    let stem = match trimmed.split_once('.') {
        Some((head, _)) => head,
        None => trimmed,
    };
    let upper = stem.to_ascii_uppercase();
    match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            if upper.len() == 4 {
                if let Some(rest) = upper
                    .strip_prefix("COM")
                    .or_else(|| upper.strip_prefix("LPT"))
                {
                    let b = rest.as_bytes()[0];
                    return matches!(b, b'1'..=b'9');
                }
            }
            false
        }
    }
}

pub fn measure_length(text: &str, unit: LengthUnit) -> usize {
    match unit {
        LengthUnit::Utf8Bytes => text.len(),
        LengthUnit::Utf16CodeUnits => text.encode_utf16().count(),
        LengthUnit::UnicodeScalars => text.chars().count(),
    }
}

pub fn truncate_to_budget(
    text: &str,
    max_units: usize,
    unit: LengthUnit,
    strategy: TruncationStrategy,
    ellipsis: &str,
) -> String {
    if measure_length(text, unit) <= max_units {
        return text.to_string();
    }
    if max_units == 0 {
        return String::new();
    }
    match strategy {
        TruncationStrategy::Tail => take_prefix_units(text, max_units, unit),
        TruncationStrategy::Middle => {
            let ell_units = measure_length(ellipsis, unit);
            if ell_units >= max_units || max_units < ell_units + 2 {
                return take_prefix_units(text, max_units, unit);
            }
            let remain = max_units - ell_units;
            let head_budget = remain.div_ceil(2);
            let tail_budget = remain / 2;
            let head = take_prefix_units(text, head_budget, unit);
            let tail = take_suffix_units(text, tail_budget, unit);
            format!("{}{}{}", head, ellipsis, tail)
        }
    }
}

fn take_prefix_units(text: &str, max_units: usize, unit: LengthUnit) -> String {
    let mut used = 0usize;
    let mut end = 0usize;
    for (idx, ch) in text.char_indices() {
        let w = char_unit_width(ch, unit);
        if used + w > max_units {
            break;
        }
        used += w;
        end = idx + ch.len_utf8();
    }
    text[..end].to_string()
}

fn take_suffix_units(text: &str, max_units: usize, unit: LengthUnit) -> String {
    let mut used = 0usize;
    let mut start = text.len();
    for (idx, ch) in text.char_indices().rev() {
        let w = char_unit_width(ch, unit);
        if used + w > max_units {
            break;
        }
        used += w;
        start = idx;
    }
    text[start..].to_string()
}

fn char_unit_width(ch: char, unit: LengthUnit) -> usize {
    match unit {
        LengthUnit::Utf8Bytes => ch.len_utf8(),
        LengthUnit::Utf16CodeUnits => ch.len_utf16(),
        LengthUnit::UnicodeScalars => 1,
    }
}

pub fn sanitize_stem(raw: &str, policy: &SanitizePolicy) -> (String, SanitizeDiagnostics) {
    let mut diag = SanitizeDiagnostics::default();
    let repl = if is_forbidden_char(policy.replacement_char, policy.platform) {
        '_'
    } else {
        policy.replacement_char
    };

    let mut stage1 = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        if ch.is_control() || ch == '\0' {
            diag.removed_control_chars += 1;
            continue;
        }
        if is_forbidden_char(ch, policy.platform) {
            stage1.push(repl);
            diag.replaced_chars += 1;
            prev_ws = false;
            continue;
        }
        if !policy.allow_unicode_letters && !ch.is_ascii() {
            stage1.push(repl);
            diag.replaced_chars += 1;
            prev_ws = false;
            continue;
        }
        if ch.is_whitespace() {
            if policy.collapse_whitespace && prev_ws {
                diag.collapsed_separators += 1;
                continue;
            }
            if policy.whitespace_to_underscore {
                stage1.push('_');
            } else {
                stage1.push(' ');
            }
            prev_ws = true;
            continue;
        }
        prev_ws = false;
        stage1.push(ch);
    }

    let mut stage2 = String::with_capacity(stage1.len());
    if policy.collapse_repeated_separators {
        let mut last_sep: Option<char> = None;
        for ch in stage1.chars() {
            if matches!(ch, '_' | '-') || ch == repl {
                if last_sep == Some(ch) {
                    diag.collapsed_separators += 1;
                    continue;
                }
                last_sep = Some(ch);
            } else {
                last_sep = None;
            }
            stage2.push(ch);
        }
    } else {
        stage2 = stage1;
    }

    let mut stage3 = stage2;
    if policy.trim_leading_trailing_separators {
        let trimmed = stage3.trim_matches(|c| matches!(c, '_' | '-' | ' '));
        if trimmed.len() != stage3.len() {
            diag.trimmed_edges = true;
        }
        stage3 = trimmed.to_string();
    }

    if policy.trim_trailing_dots_and_spaces
        && matches!(
            policy.platform,
            TargetPlatform::Windows | TargetPlatform::CrossPlatformUnion
        )
    {
        let trimmed = stage3.trim_end_matches(['.', ' ']);
        if trimmed.len() != stage3.len() {
            diag.trimmed_edges = true;
        }
        stage3 = trimmed.to_string();
        if policy.trim_leading_trailing_separators {
            let trimmed_again = stage3.trim_matches(|c| matches!(c, '_' | '-' | ' '));
            if trimmed_again.len() != stage3.len() {
                diag.trimmed_edges = true;
            }
            stage3 = trimmed_again.to_string();
        }
    }

    if policy.guard_hidden_leading_dot && stage3.starts_with('.') {
        let stripped = stage3.trim_start_matches('.');
        if stripped.is_empty() {
            stage3.clear();
        } else {
            stage3 = format!("_{}", stripped);
            diag.hidden_dot_escaped = true;
        }
    }

    stage3 = match policy.case_transform {
        CaseTransform::Preserve => stage3,
        CaseTransform::Lowercase => stage3.to_lowercase(),
        CaseTransform::Uppercase => stage3.to_uppercase(),
    };

    if stage3.is_empty() {
        stage3 = policy.empty_fallback_stem.clone();
        diag.fallback_used = true;
    }

    if matches!(
        policy.platform,
        TargetPlatform::Windows | TargetPlatform::CrossPlatformUnion
    ) && is_windows_reserved_device_name(&stage3)
    {
        stage3 = escape_reserved_name(&stage3, policy);
        diag.reserved_name_escaped = true;
    }

    (stage3, diag)
}

fn escape_reserved_name(name: &str, policy: &SanitizePolicy) -> String {
    match policy.reserved_name_action {
        ReservedNameAction::PrefixUnderscore => format!("_{}", name),
        ReservedNameAction::SuffixUnderscore => format!("{}_", name),
        ReservedNameAction::SuffixTag => format!("{}{}", name, policy.reserved_suffix),
    }
}

fn compute_available_stem_budget(
    directory: &str,
    path_separator: char,
    extension: &str,
    budget: &PathBudgetConfig,
) -> Result<(usize, usize), NamingError> {
    budget.validate()?;
    let ext_with_dot_fn =
        measure_length(".", budget.filename_unit) + measure_length(extension, budget.filename_unit);
    if ext_with_dot_fn >= budget.max_filename_units {
        return Err(NamingError::ExtensionTooLong {
            required: ext_with_dot_fn,
            budget: budget.max_filename_units,
        });
    }
    let fn_stem_budget = budget.max_filename_units - ext_with_dot_fn;

    let dir_clean = directory.trim_end_matches(['/', '\\']);
    let dir_prefix_units = if dir_clean.is_empty() {
        0
    } else {
        measure_length(dir_clean, budget.full_path_unit)
            + char_unit_width(path_separator, budget.full_path_unit)
    };
    let ext_with_dot_fp = measure_length(".", budget.full_path_unit)
        + measure_length(extension, budget.full_path_unit);
    if dir_prefix_units + ext_with_dot_fp >= budget.max_full_path_units {
        return Err(NamingError::DirectoryTooLong {
            required: dir_prefix_units + ext_with_dot_fp,
            budget: budget.max_full_path_units,
        });
    }
    let fp_stem_budget = budget.max_full_path_units - dir_prefix_units - ext_with_dot_fp;
    Ok((fn_stem_budget, fp_stem_budget))
}

fn join_path(directory: &str, filename: &str, sep: char) -> String {
    let dir_clean = directory.trim_end_matches(['/', '\\']);
    if dir_clean.is_empty() {
        filename.to_string()
    } else {
        format!("{}{}{}", dir_clean, sep, filename)
    }
}

fn apply_stem_budget(
    stem: &str,
    suffix: &str,
    fn_stem_budget: usize,
    fp_stem_budget: usize,
    budget: &PathBudgetConfig,
    sanitize_policy: &SanitizePolicy,
) -> Result<(String, bool), NamingError> {
    let suffix_fn = measure_length(suffix, budget.filename_unit);
    let suffix_fp = measure_length(suffix, budget.full_path_unit);
    if suffix_fn >= fn_stem_budget || suffix_fp >= fp_stem_budget {
        return Err(NamingError::BudgetExhausted {
            stem: stem.to_string(),
            budget: fn_stem_budget.min(fp_stem_budget),
        });
    }
    let avail_fn = fn_stem_budget - suffix_fn;
    let avail_fp = fp_stem_budget - suffix_fp;

    let mut current = stem.to_string();
    let mut truncated = false;

    if measure_length(&current, budget.filename_unit) > avail_fn {
        current = truncate_to_budget(
            &current,
            avail_fn,
            budget.filename_unit,
            budget.truncation_strategy,
            &budget.middle_ellipsis,
        );
        truncated = true;
    }
    if measure_length(&current, budget.full_path_unit) > avail_fp {
        current = truncate_to_budget(
            &current,
            avail_fp,
            budget.full_path_unit,
            budget.truncation_strategy,
            &budget.middle_ellipsis,
        );
        truncated = true;
    }
    if truncated {
        if sanitize_policy.trim_trailing_dots_and_spaces
            && matches!(
                sanitize_policy.platform,
                TargetPlatform::Windows | TargetPlatform::CrossPlatformUnion
            )
        {
            current = current.trim_end_matches(['.', ' ']).to_string();
        }
        if current.is_empty() {
            current = "s".to_string();
        }
        if matches!(
            sanitize_policy.platform,
            TargetPlatform::Windows | TargetPlatform::CrossPlatformUnion
        ) && is_windows_reserved_device_name(&current)
        {
            let escaped = escape_reserved_name(&current, sanitize_policy);
            if measure_length(&escaped, budget.filename_unit) <= avail_fn
                && measure_length(&escaped, budget.full_path_unit) <= avail_fp
            {
                current = escaped;
            }
        }
    }
    Ok((current, truncated))
}

#[derive(Debug, Clone)]
pub struct CollisionRegistry {
    occupied_lower: BTreeSet<String>,
    policy: CollisionPolicy,
}

impl CollisionRegistry {
    pub fn new(policy: CollisionPolicy) -> Result<Self, NamingError> {
        policy.validate()?;
        Ok(Self {
            occupied_lower: BTreeSet::new(),
            policy,
        })
    }

    pub fn reserve_existing(&mut self, filename: &str) {
        self.occupied_lower.insert(filename.to_lowercase());
    }

    pub fn contains_case_insensitive(&self, filename: &str) -> bool {
        self.occupied_lower.contains(&filename.to_lowercase())
    }

    pub fn occupied_count(&self) -> usize {
        self.occupied_lower.len()
    }

    pub fn allocate(
        &mut self,
        sanitized_stem: &str,
        extension: &str,
        fn_stem_budget: usize,
        fp_stem_budget: usize,
        budget: &PathBudgetConfig,
        sanitize_policy: &SanitizePolicy,
    ) -> Result<(String, Option<u32>, bool), NamingError> {
        let (base_stem, base_trunc) = apply_stem_budget(
            sanitized_stem,
            "",
            fn_stem_budget,
            fp_stem_budget,
            budget,
            sanitize_policy,
        )?;
        let base_filename = format!("{}.{}", base_stem, extension);
        let base_key = base_filename.to_lowercase();
        if !self.occupied_lower.contains(&base_key) {
            self.occupied_lower.insert(base_key);
            return Ok((base_stem, None, base_trunc));
        }

        let mut attempt = 0u32;
        let mut num = self.policy.start_index;
        while attempt < self.policy.max_attempts {
            let suffix = self.policy.format_suffix(num);
            let (cand_base, trunc) = apply_stem_budget(
                sanitized_stem,
                &suffix,
                fn_stem_budget,
                fp_stem_budget,
                budget,
                sanitize_policy,
            )?;
            let cand_stem = format!("{}{}", cand_base, suffix);
            let cand_filename = format!("{}.{}", cand_stem, extension);
            let key = cand_filename.to_lowercase();
            if !self.occupied_lower.contains(&key) {
                self.occupied_lower.insert(key);
                return Ok((cand_stem, Some(num), trunc || base_trunc));
            }
            attempt += 1;
            num = num.saturating_add(1);
        }

        Err(NamingError::CollisionLimitExceeded {
            stem: sanitized_stem.to_string(),
            limit: self.policy.max_attempts,
        })
    }
}

pub fn plan_stem_exports(
    template_str: &str,
    contexts: &[StemTokenContext],
    existing_filenames: &[&str],
    config: &ExportPipelineConfig,
) -> Result<BatchExportPlan, NamingError> {
    if contexts.is_empty() {
        return Err(NamingError::EmptyBatch);
    }
    let parsed = parse_template(template_str)?;
    let extension = normalize_extension(&config.extension)?;
    let (fn_stem_budget, fp_stem_budget) = compute_available_stem_budget(
        &config.directory,
        config.path_separator,
        &extension,
        &config.budget_config,
    )?;

    let mut seen_ids = BTreeSet::new();
    let mut registry = CollisionRegistry::new(config.collision_policy.clone())?;
    for existing in existing_filenames {
        registry.reserve_existing(existing);
    }

    let used_tokens = parsed.used_tokens();
    let mut entries = Vec::with_capacity(contexts.len());
    let mut collision_count = 0usize;
    let mut truncated_count = 0usize;
    let mut reserved_escaped_count = 0usize;

    for ctx in contexts {
        if !seen_ids.insert(ctx.track_id.clone()) {
            return Err(NamingError::DuplicateTrackId {
                track_id: ctx.track_id.clone(),
            });
        }
        let expanded_raw = expand_template(&parsed, ctx, &config.expand_options)?;
        let (sanitized_stem, mut diag) = sanitize_stem(&expanded_raw, &config.sanitize_policy);
        let original_filename = format!("{}.{}", sanitized_stem, extension);
        diag.original_filename_units =
            measure_length(&original_filename, config.budget_config.filename_unit);

        let (final_stem, collision_index, truncated) = registry.allocate(
            &sanitized_stem,
            &extension,
            fn_stem_budget,
            fp_stem_budget,
            &config.budget_config,
            &config.sanitize_policy,
        )?;
        let filename = format!("{}.{}", final_stem, extension);
        let full_path = join_path(&config.directory, &filename, config.path_separator);
        diag.truncated = truncated;
        diag.final_filename_units = measure_length(&filename, config.budget_config.filename_unit);

        if collision_index.is_some() {
            collision_count += 1;
        }
        if truncated {
            truncated_count += 1;
        }
        if diag.reserved_name_escaped {
            reserved_escaped_count += 1;
        }

        entries.push(ResolvedStemPath {
            track_id: ctx.track_id.clone(),
            expanded_raw,
            sanitized_stem,
            final_stem,
            extension: extension.clone(),
            filename,
            full_path,
            collision_index,
            used_tokens: used_tokens.clone(),
            diagnostics: diag,
        });
    }

    let manifest_fingerprint = compute_plan_fingerprint(&entries);
    Ok(BatchExportPlan {
        entries,
        collision_count,
        truncated_count,
        reserved_escaped_count,
        manifest_fingerprint,
    })
}

pub fn compute_plan_fingerprint(entries: &[ResolvedStemPath]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for entry in entries {
        for b in entry.track_id.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= 0x1f;
        hash = hash.wrapping_mul(prime);
        for b in entry.full_path.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(prime);
        }
        hash ^= 0x0a;
        hash = hash.wrapping_mul(prime);
    }
    hash
}

pub fn encode_manifest(plan: &BatchExportPlan) -> String {
    let mut out = String::new();
    out.push_str("STEM_NAMING_MANIFEST_V1\n");
    out.push_str(&format!(
        "COUNT={}\nCOLLISIONS={}\nTRUNCATED={}\nRESERVED={}\nFINGERPRINT={:016x}\n",
        plan.entries.len(),
        plan.collision_count,
        plan.truncated_count,
        plan.reserved_escaped_count,
        plan.manifest_fingerprint
    ));
    for entry in &plan.entries {
        out.push_str(&format!(
            "ENTRY|{}|{}|{}\n",
            entry.track_id,
            entry.filename,
            entry.collision_index.map_or(0, |n| n)
        ));
    }
    out
}

pub fn verify_manifest(manifest: &str) -> Result<u64, NamingError> {
    let mut lines = manifest.lines();
    let header = lines.next().ok_or_else(|| NamingError::ManifestCorrupted {
        detail: "缺少清单头部标识".to_string(),
    })?;
    if header != "STEM_NAMING_MANIFEST_V1" {
        return Err(NamingError::ManifestCorrupted {
            detail: format!("清单版本标识不匹配：'{}'", header),
        });
    }
    let mut expected_count: Option<usize> = None;
    let mut expected_fp: Option<u64> = None;
    let mut actual_count = 0usize;
    for line in lines {
        if let Some(v) = line.strip_prefix("COUNT=") {
            expected_count =
                Some(
                    v.parse::<usize>()
                        .map_err(|_| NamingError::ManifestCorrupted {
                            detail: "条目计数格式非法".to_string(),
                        })?,
                );
        } else if let Some(v) = line.strip_prefix("FINGERPRINT=") {
            expected_fp =
                Some(
                    u64::from_str_radix(v, 16).map_err(|_| NamingError::ManifestCorrupted {
                        detail: "指纹十六进制格式非法".to_string(),
                    })?,
                );
        } else if line.starts_with("ENTRY|") {
            actual_count += 1;
        }
    }
    let count = expected_count.ok_or_else(|| NamingError::ManifestCorrupted {
        detail: "缺少条目计数字段".to_string(),
    })?;
    let fp = expected_fp.ok_or_else(|| NamingError::ManifestCorrupted {
        detail: "缺少指纹字段".to_string(),
    })?;
    if count != actual_count {
        return Err(NamingError::ManifestCorrupted {
            detail: format!("条目数量不一致：声明 {} 实际 {}", count, actual_count),
        });
    }
    Ok(fp)
}

#[cfg(test)]
mod tests;
