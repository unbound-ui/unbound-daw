use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_MAX_TOTAL_PATH_LEN: usize = 240;
const DEFAULT_MAX_COMPONENT_LEN: usize = 120;
const DEFAULT_MAX_SUBDIR_DEPTH: usize = 4;
const DEFAULT_MAX_CONFLICT_ATTEMPTS: usize = 999;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemWildcardError {
    EmptyTemplate,
    UnclosedBrace {
        position: usize,
    },
    UnexpectedClosingBrace {
        position: usize,
    },
    NestedBrace {
        position: usize,
    },
    EmptyToken {
        position: usize,
    },
    UnknownToken {
        name: String,
        position: usize,
    },
    InvalidFormatModifier {
        token: String,
        modifier: String,
    },
    MissingRequiredToken {
        token: String,
    },
    EmptyResolvedFilename {
        stem_id: String,
    },
    UnsafePath {
        path: String,
        reason: String,
    },
    DuplicateStemId {
        stem_id: String,
    },
    ConflictUnresolved {
        path: String,
        existing_stem_id: String,
        incoming_stem_id: String,
    },
    MaxRetryExceeded {
        path: String,
        max_attempts: usize,
    },
    MaxPathLengthExceeded {
        path: String,
        length: usize,
        limit: usize,
    },
    MaxComponentLengthExceeded {
        component: String,
        length: usize,
        limit: usize,
    },
    ReservedDeviceName {
        component: String,
    },
    EmptyOutputRoot,
    EmptyMatrix,
    UnsupportedExtension {
        extension: String,
    },
    InvalidPolicyConfig {
        reason: String,
    },
}

impl fmt::Display for StemWildcardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "导出通配符模板不能为空"),
            Self::UnclosedBrace { position } => {
                write!(f, "模板第 {position} 字符处的左花括号未闭合")
            }
            Self::UnexpectedClosingBrace { position } => {
                write!(f, "模板第 {position} 字符处存在多余的右花括号")
            }
            Self::NestedBrace { position } => {
                write!(f, "模板第 {position} 字符处不支持嵌套花括号")
            }
            Self::EmptyToken { position } => {
                write!(f, "模板第 {position} 字符处的通配符名称为空")
            }
            Self::UnknownToken { name, position } => {
                write!(f, "模板第 {position} 字符处包含未知通配符「{name}」")
            }
            Self::InvalidFormatModifier { token, modifier } => {
                write!(f, "通配符「{token}」的格式修饰符「{modifier}」无效")
            }
            Self::MissingRequiredToken { token } => {
                write!(f, "缺少必需通配符「{token}」的取值")
            }
            Self::EmptyResolvedFilename { stem_id } => {
                write!(f, "分轨「{stem_id}」解析后的文件名为空")
            }
            Self::UnsafePath { path, reason } => {
                write!(f, "路径「{path}」未通过安全校验：{reason}")
            }
            Self::DuplicateStemId { stem_id } => {
                write!(f, "导出矩阵中存在重复的分轨标识「{stem_id}」")
            }
            Self::ConflictUnresolved {
                path,
                existing_stem_id,
                incoming_stem_id,
            } => write!(
                f,
                "输出路径「{path}」冲突：分轨「{incoming_stem_id}」与「{existing_stem_id}」重名且当前策略禁止自动改名"
            ),
            Self::MaxRetryExceeded { path, max_attempts } => {
                write!(
                    f,
                    "输出路径「{path}」冲突消解超过最大重试次数 {max_attempts}"
                )
            }
            Self::MaxPathLengthExceeded {
                path,
                length,
                limit,
            } => write!(f, "输出路径「{path}」长度为 {length}，超出上限 {limit}"),
            Self::MaxComponentLengthExceeded {
                component,
                length,
                limit,
            } => write!(
                f,
                "路径分量「{component}」长度为 {length}，超出上限 {limit}"
            ),
            Self::ReservedDeviceName { component } => {
                write!(f, "路径分量「{component}」命中操作系统保留设备名")
            }
            Self::EmptyOutputRoot => write!(f, "输出根目录不能为空"),
            Self::EmptyMatrix => write!(f, "导出矩阵不能为空"),
            Self::UnsupportedExtension { extension } => {
                write!(f, "不支持的音频文件扩展名「{extension}」")
            }
            Self::InvalidPolicyConfig { reason } => {
                write!(f, "导出策略配置无效：{reason}")
            }
        }
    }
}

impl std::error::Error for StemWildcardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetPlatform {
    CrossPlatform,
    Windows,
    Posix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenModifier {
    None,
    PadZero(usize),
    Upper,
    Lower,
    Slug,
    Snake,
    Truncate(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum WildcardToken {
    Project,
    Stem,
    Track,
    TrackNum,
    Bus,
    Group,
    Region,
    Marker,
    BarStart,
    BarEnd,
    Bpm,
    SampleRate,
    BitDepth,
    Channels,
    Format,
    Ext,
    Date,
    Time,
    Index,
    Take,
    Artist,
    Album,
    Isrc,
    Custom(String),
}

impl WildcardToken {
    pub fn canonical_name(&self) -> String {
        match self {
            Self::Project => String::from("project"),
            Self::Stem => String::from("stem"),
            Self::Track => String::from("track"),
            Self::TrackNum => String::from("track_num"),
            Self::Bus => String::from("bus"),
            Self::Group => String::from("group"),
            Self::Region => String::from("region"),
            Self::Marker => String::from("marker"),
            Self::BarStart => String::from("bar_start"),
            Self::BarEnd => String::from("bar_end"),
            Self::Bpm => String::from("bpm"),
            Self::SampleRate => String::from("sample_rate"),
            Self::BitDepth => String::from("bit_depth"),
            Self::Channels => String::from("channels"),
            Self::Format => String::from("format"),
            Self::Ext => String::from("ext"),
            Self::Date => String::from("date"),
            Self::Time => String::from("time"),
            Self::Index => String::from("index"),
            Self::Take => String::from("take"),
            Self::Artist => String::from("artist"),
            Self::Album => String::from("album"),
            Self::Isrc => String::from("isrc"),
            Self::Custom(key) => format!("custom:{key}"),
        }
    }

    pub fn from_name(name: &str, position: usize) -> Result<Self, StemWildcardError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StemWildcardError::EmptyToken { position });
        }
        if let Some(rest) = trimmed.strip_prefix("custom.") {
            let key = rest.trim();
            if key.is_empty() || !is_valid_custom_key(key) {
                return Err(StemWildcardError::UnknownToken {
                    name: trimmed.to_string(),
                    position,
                });
            }
            return Ok(Self::Custom(key.to_ascii_lowercase()));
        }
        match trimmed.to_ascii_lowercase().as_str() {
            "project" => Ok(Self::Project),
            "stem" => Ok(Self::Stem),
            "track" => Ok(Self::Track),
            "track_num" => Ok(Self::TrackNum),
            "bus" => Ok(Self::Bus),
            "group" => Ok(Self::Group),
            "region" => Ok(Self::Region),
            "marker" => Ok(Self::Marker),
            "bar_start" => Ok(Self::BarStart),
            "bar_end" => Ok(Self::BarEnd),
            "bpm" => Ok(Self::Bpm),
            "sample_rate" => Ok(Self::SampleRate),
            "bit_depth" => Ok(Self::BitDepth),
            "channels" => Ok(Self::Channels),
            "format" => Ok(Self::Format),
            "ext" => Ok(Self::Ext),
            "date" => Ok(Self::Date),
            "time" => Ok(Self::Time),
            "index" => Ok(Self::Index),
            "take" => Ok(Self::Take),
            "artist" => Ok(Self::Artist),
            "album" => Ok(Self::Album),
            "isrc" => Ok(Self::Isrc),
            _ => Err(StemWildcardError::UnknownToken {
                name: trimmed.to_string(),
                position,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSegment {
    Literal(String),
    Token {
        token: WildcardToken,
        modifier: TokenModifier,
        raw: String,
        position: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTemplate {
    pub raw: String,
    pub segments: Vec<TemplateSegment>,
}

impl ParsedTemplate {
    pub fn parse(template: &str) -> Result<Self, StemWildcardError> {
        if template.trim().is_empty() {
            return Err(StemWildcardError::EmptyTemplate);
        }
        let mut segments = Vec::new();
        let mut literal_buf = String::new();
        let chars: Vec<(usize, char)> = template.char_indices().collect();
        let mut idx = 0usize;
        while idx < chars.len() {
            let (byte_pos, ch) = chars[idx];
            if ch == '{' {
                if idx + 1 < chars.len() && chars[idx + 1].1 == '{' {
                    literal_buf.push('{');
                    idx += 2;
                    continue;
                }
                if !literal_buf.is_empty() {
                    segments.push(TemplateSegment::Literal(std::mem::take(&mut literal_buf)));
                }
                let start_pos = byte_pos;
                idx += 1;
                let mut inner = String::new();
                let mut closed = false;
                while idx < chars.len() {
                    let (inner_pos, inner_ch) = chars[idx];
                    if inner_ch == '{' {
                        return Err(StemWildcardError::NestedBrace {
                            position: inner_pos,
                        });
                    }
                    if inner_ch == '}' {
                        closed = true;
                        idx += 1;
                        break;
                    }
                    inner.push(inner_ch);
                    idx += 1;
                }
                if !closed {
                    return Err(StemWildcardError::UnclosedBrace {
                        position: start_pos,
                    });
                }
                let (token, modifier) = parse_token_and_modifier(&inner, start_pos)?;
                segments.push(TemplateSegment::Token {
                    token,
                    modifier,
                    raw: inner,
                    position: start_pos,
                });
            } else if ch == '}' {
                if idx + 1 < chars.len() && chars[idx + 1].1 == '}' {
                    literal_buf.push('}');
                    idx += 2;
                    continue;
                }
                return Err(StemWildcardError::UnexpectedClosingBrace { position: byte_pos });
            } else {
                literal_buf.push(ch);
                idx += 1;
            }
        }
        if !literal_buf.is_empty() {
            segments.push(TemplateSegment::Literal(literal_buf));
        }
        Ok(Self {
            raw: template.to_string(),
            segments,
        })
    }

    pub fn referenced_tokens(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for seg in &self.segments {
            if let TemplateSegment::Token { token, .. } = seg {
                set.insert(token.canonical_name());
            }
        }
        set
    }

    pub fn has_subdirectories(&self) -> bool {
        for seg in &self.segments {
            if let TemplateSegment::Literal(text) = seg
                && (text.contains('/') || text.contains('\\'))
            {
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissingTokenPolicy {
    Error,
    ReplaceWith(String),
    DropSegment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictPolicy {
    Reject,
    AppendNumericSuffix {
        separator: String,
        pad_width: usize,
        start_index: usize,
    },
    AppendStemId {
        separator: String,
    },
    AppendTrackNumber {
        separator: String,
        pad_width: usize,
    },
    KeepExistingSkip,
    OverwriteExplicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictAction {
    Renamed,
    Skipped,
    Overwritten,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizationPolicy {
    pub replace_char: char,
    pub collapse_repeated_separators: bool,
    pub trim_leading_trailing_dots_spaces: bool,
    pub ascii_only: bool,
    pub lowercase_extension: bool,
    pub preserve_subdirectories: bool,
}

impl Default for SanitizationPolicy {
    fn default() -> Self {
        Self {
            replace_char: '_',
            collapse_repeated_separators: true,
            trim_leading_trailing_dots_spaces: true,
            ascii_only: false,
            lowercase_extension: true,
            preserve_subdirectories: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSafetyPolicy {
    pub platform: TargetPlatform,
    pub allow_subdirectories: bool,
    pub max_total_path_len: usize,
    pub max_component_len: usize,
    pub max_subdir_depth: usize,
    pub allowed_extensions: BTreeSet<String>,
    pub case_insensitive_conflict_check: bool,
    pub reject_hidden_components: bool,
}

impl Default for PathSafetyPolicy {
    fn default() -> Self {
        let mut allowed_extensions = BTreeSet::new();
        for ext in [
            "wav", "flac", "aiff", "aif", "ogg", "mp3", "opus", "wv", "caf",
        ] {
            allowed_extensions.insert(ext.to_string());
        }
        Self {
            platform: TargetPlatform::CrossPlatform,
            allow_subdirectories: true,
            max_total_path_len: DEFAULT_MAX_TOTAL_PATH_LEN,
            max_component_len: DEFAULT_MAX_COMPONENT_LEN,
            max_subdir_depth: DEFAULT_MAX_SUBDIR_DEPTH,
            allowed_extensions,
            case_insensitive_conflict_check: true,
            reject_hidden_components: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportWildcardConfig {
    pub sanitization: SanitizationPolicy,
    pub path_safety: PathSafetyPolicy,
    pub conflict_policy: ConflictPolicy,
    pub missing_token_policy: MissingTokenPolicy,
    pub max_conflict_attempts: usize,
}

impl Default for ExportWildcardConfig {
    fn default() -> Self {
        Self {
            sanitization: SanitizationPolicy::default(),
            path_safety: PathSafetyPolicy::default(),
            conflict_policy: ConflictPolicy::AppendNumericSuffix {
                separator: String::from("_"),
                pad_width: 2,
                start_index: 2,
            },
            missing_token_policy: MissingTokenPolicy::Error,
            max_conflict_attempts: DEFAULT_MAX_CONFLICT_ATTEMPTS,
        }
    }
}

impl ExportWildcardConfig {
    pub fn validate(&self) -> Result<(), StemWildcardError> {
        if self.path_safety.max_total_path_len == 0 {
            return Err(StemWildcardError::InvalidPolicyConfig {
                reason: String::from("总路径最大长度必须大于 0"),
            });
        }
        if self.path_safety.max_component_len == 0 {
            return Err(StemWildcardError::InvalidPolicyConfig {
                reason: String::from("单个路径分量最大长度必须大于 0"),
            });
        }
        if self.path_safety.max_component_len > self.path_safety.max_total_path_len {
            return Err(StemWildcardError::InvalidPolicyConfig {
                reason: String::from("单个路径分量最大长度不能大于总路径最大长度"),
            });
        }
        if is_illegal_windows_char(self.sanitization.replace_char)
            || is_control_char(self.sanitization.replace_char)
            || self.sanitization.replace_char == '/'
            || self.sanitization.replace_char == '\\'
        {
            return Err(StemWildcardError::InvalidPolicyConfig {
                reason: String::from("替换字符不能为控制字符、路径分隔符或系统非法字符"),
            });
        }
        if self.max_conflict_attempts == 0 {
            return Err(StemWildcardError::InvalidPolicyConfig {
                reason: String::from("冲突消解最大重试次数必须大于 0"),
            });
        }
        if let ConflictPolicy::AppendNumericSuffix {
            separator,
            start_index,
            ..
        } = &self.conflict_policy
        {
            if separator.chars().any(is_illegal_filename_char) {
                return Err(StemWildcardError::InvalidPolicyConfig {
                    reason: String::from("数字后缀分隔符包含非法文件名字符"),
                });
            }
            if *start_index == 0 {
                return Err(StemWildcardError::InvalidPolicyConfig {
                    reason: String::from("数字后缀起始序号必须大于 0"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StemContext {
    pub stem_id: String,
    pub project: Option<String>,
    pub stem_name: Option<String>,
    pub track_name: Option<String>,
    pub track_number: Option<u32>,
    pub bus_name: Option<String>,
    pub group_name: Option<String>,
    pub region_name: Option<String>,
    pub marker_name: Option<String>,
    pub bar_start: Option<u32>,
    pub bar_end: Option<u32>,
    pub bpm_millis: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u16>,
    pub channels: Option<u16>,
    pub format: Option<String>,
    pub extension: Option<String>,
    pub date_ymd: Option<String>,
    pub time_hms: Option<String>,
    pub index: Option<u32>,
    pub take: Option<u32>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub isrc: Option<String>,
    pub custom: BTreeMap<String, String>,
}

impl StemContext {
    pub fn resolve_token(&self, token: &WildcardToken) -> Option<String> {
        match token {
            WildcardToken::Project => non_empty_opt(&self.project),
            WildcardToken::Stem => non_empty_opt(&self.stem_name),
            WildcardToken::Track => non_empty_opt(&self.track_name),
            WildcardToken::TrackNum => self.track_number.map(|v| v.to_string()),
            WildcardToken::Bus => non_empty_opt(&self.bus_name),
            WildcardToken::Group => non_empty_opt(&self.group_name),
            WildcardToken::Region => non_empty_opt(&self.region_name),
            WildcardToken::Marker => non_empty_opt(&self.marker_name),
            WildcardToken::BarStart => self.bar_start.map(|v| v.to_string()),
            WildcardToken::BarEnd => self.bar_end.map(|v| v.to_string()),
            WildcardToken::Bpm => self.bpm_millis.map(format_bpm_millis),
            WildcardToken::SampleRate => self.sample_rate_hz.map(|v| v.to_string()),
            WildcardToken::BitDepth => self.bit_depth.map(|v| v.to_string()),
            WildcardToken::Channels => self.channels.map(|v| v.to_string()),
            WildcardToken::Format => non_empty_opt(&self.format),
            WildcardToken::Ext => non_empty_opt(&self.extension),
            WildcardToken::Date => non_empty_opt(&self.date_ymd),
            WildcardToken::Time => non_empty_opt(&self.time_hms),
            WildcardToken::Index => self.index.map(|v| v.to_string()),
            WildcardToken::Take => self.take.map(|v| v.to_string()),
            WildcardToken::Artist => non_empty_opt(&self.artist),
            WildcardToken::Album => non_empty_opt(&self.album),
            WildcardToken::Isrc => non_empty_opt(&self.isrc),
            WildcardToken::Custom(key) => self
                .custom
                .get(key)
                .filter(|v| !v.trim().is_empty())
                .cloned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMatrixRequest {
    pub output_root: String,
    pub template: String,
    pub stems: Vec<StemContext>,
    pub existing_paths: BTreeSet<String>,
    pub config: ExportWildcardConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub stem_id: String,
    pub original_relative_path: String,
    pub resolved_relative_path: String,
    pub colliding_with: String,
    pub action: ConflictAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportEntry {
    pub stem_id: String,
    pub relative_path: String,
    pub full_path: String,
    pub conflict_key: String,
    pub directory_parts: Vec<String>,
    pub file_name: String,
    pub extension: Option<String>,
    pub was_sanitized: bool,
    pub was_renamed: bool,
    pub skipped: bool,
    pub overwrite_existing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPlanSummary {
    pub total_stems: usize,
    pub scheduled_count: usize,
    pub renamed_count: usize,
    pub skipped_count: usize,
    pub overwritten_count: usize,
    pub sanitized_count: usize,
    pub unique_directories: BTreeSet<String>,
    pub max_path_length: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMatrixPlan {
    pub output_root: String,
    pub template: ParsedTemplate,
    pub entries: Vec<StemExportEntry>,
    pub conflicts: Vec<ConflictRecord>,
    pub summary: ExportPlanSummary,
}

pub fn preview_template(
    template: &str,
    stem: &StemContext,
    config: &ExportWildcardConfig,
) -> Result<String, StemWildcardError> {
    config.validate()?;
    let parsed = ParsedTemplate::parse(template)?;
    let (relative, _) = render_and_sanitize(&parsed, stem, config)?;
    let (dir_parts, file_name, _ext) =
        validate_relative_path(&relative, stem, &config.path_safety, &config.sanitization)?;
    Ok(join_relative_parts(&dir_parts, &file_name))
}

pub fn build_export_matrix_plan(
    request: &ExportMatrixRequest,
) -> Result<ExportMatrixPlan, StemWildcardError> {
    request.config.validate()?;
    let output_root =
        normalize_output_root(&request.output_root, request.config.path_safety.platform)?;
    if request.stems.is_empty() {
        return Err(StemWildcardError::EmptyMatrix);
    }
    let parsed = ParsedTemplate::parse(&request.template)?;
    let mut seen_ids = BTreeSet::new();
    for stem in &request.stems {
        if stem.stem_id.trim().is_empty() {
            return Err(StemWildcardError::EmptyResolvedFilename {
                stem_id: String::from("(空分轨标识)"),
            });
        }
        if !seen_ids.insert(stem.stem_id.clone()) {
            return Err(StemWildcardError::DuplicateStemId {
                stem_id: stem.stem_id.clone(),
            });
        }
    }

    let mut occupied: BTreeMap<String, String> = BTreeMap::new();
    for existing in &request.existing_paths {
        let norm = normalize_existing_path(existing);
        if !norm.is_empty() {
            let key = conflict_key_for(
                &norm,
                request.config.path_safety.case_insensitive_conflict_check,
            );
            occupied.insert(key, String::from("<已存在文件>"));
        }
    }

    let mut entries = Vec::with_capacity(request.stems.len());
    let mut conflicts = Vec::new();
    let mut unique_directories = BTreeSet::new();
    let mut scheduled_count = 0usize;
    let mut renamed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut overwritten_count = 0usize;
    let mut sanitized_count = 0usize;
    let mut max_path_length = 0usize;

    for stem in &request.stems {
        let (rendered_rel, was_sanitized) = render_and_sanitize(&parsed, stem, &request.config)?;
        let (dir_parts, file_name, ext) = validate_relative_path(
            &rendered_rel,
            stem,
            &request.config.path_safety,
            &request.config.sanitization,
        )?;
        let base_rel = join_relative_parts(&dir_parts, &file_name);
        let base_key = conflict_key_for(
            &base_rel,
            request.config.path_safety.case_insensitive_conflict_check,
        );

        let mut final_rel = base_rel.clone();
        let mut final_file_name = file_name.clone();
        let mut final_key = base_key.clone();
        let mut was_renamed = false;
        let mut skipped = false;
        let mut overwrite_existing = false;

        if let Some(existing_owner) = occupied.get(&base_key).cloned() {
            match &request.config.conflict_policy {
                ConflictPolicy::Reject => {
                    return Err(StemWildcardError::ConflictUnresolved {
                        path: base_rel,
                        existing_stem_id: existing_owner,
                        incoming_stem_id: stem.stem_id.clone(),
                    });
                }
                ConflictPolicy::KeepExistingSkip => {
                    skipped = true;
                    skipped_count += 1;
                    conflicts.push(ConflictRecord {
                        stem_id: stem.stem_id.clone(),
                        original_relative_path: base_rel.clone(),
                        resolved_relative_path: base_rel.clone(),
                        colliding_with: existing_owner,
                        action: ConflictAction::Skipped,
                    });
                }
                ConflictPolicy::OverwriteExplicit => {
                    overwrite_existing = true;
                    overwritten_count += 1;
                    occupied.insert(base_key.clone(), stem.stem_id.clone());
                    conflicts.push(ConflictRecord {
                        stem_id: stem.stem_id.clone(),
                        original_relative_path: base_rel.clone(),
                        resolved_relative_path: base_rel.clone(),
                        colliding_with: existing_owner,
                        action: ConflictAction::Overwritten,
                    });
                }
                ConflictPolicy::AppendNumericSuffix {
                    separator,
                    pad_width,
                    start_index,
                } => {
                    let (resolved_name, resolved_rel, resolved_key) = resolve_numeric_conflict(
                        &dir_parts,
                        &file_name,
                        &ext,
                        separator,
                        *pad_width,
                        *start_index,
                        request.config.max_conflict_attempts,
                        &occupied,
                        stem,
                        &request.config,
                    )?;
                    final_file_name = resolved_name;
                    final_rel = resolved_rel;
                    final_key = resolved_key;
                    was_renamed = true;
                    renamed_count += 1;
                    occupied.insert(final_key.clone(), stem.stem_id.clone());
                    conflicts.push(ConflictRecord {
                        stem_id: stem.stem_id.clone(),
                        original_relative_path: base_rel,
                        resolved_relative_path: final_rel.clone(),
                        colliding_with: existing_owner,
                        action: ConflictAction::Renamed,
                    });
                }
                ConflictPolicy::AppendStemId { separator } => {
                    let suffix = sanitize_component(&stem.stem_id, &request.config.sanitization).0;
                    let (resolved_name, resolved_rel, resolved_key) = resolve_tagged_conflict(
                        &dir_parts,
                        &file_name,
                        &ext,
                        separator,
                        &suffix,
                        &occupied,
                        &existing_owner,
                        stem,
                        &request.config,
                    )?;
                    final_file_name = resolved_name;
                    final_rel = resolved_rel;
                    final_key = resolved_key;
                    was_renamed = true;
                    renamed_count += 1;
                    occupied.insert(final_key.clone(), stem.stem_id.clone());
                    conflicts.push(ConflictRecord {
                        stem_id: stem.stem_id.clone(),
                        original_relative_path: base_rel,
                        resolved_relative_path: final_rel.clone(),
                        colliding_with: existing_owner,
                        action: ConflictAction::Renamed,
                    });
                }
                ConflictPolicy::AppendTrackNumber {
                    separator,
                    pad_width,
                } => {
                    let num = stem.track_number.ok_or_else(|| {
                        StemWildcardError::MissingRequiredToken {
                            token: String::from("track_num"),
                        }
                    })?;
                    let suffix = format_zero_padded(num, *pad_width);
                    let (resolved_name, resolved_rel, resolved_key) = resolve_tagged_conflict(
                        &dir_parts,
                        &file_name,
                        &ext,
                        separator,
                        &suffix,
                        &occupied,
                        &existing_owner,
                        stem,
                        &request.config,
                    )?;
                    final_file_name = resolved_name;
                    final_rel = resolved_rel;
                    final_key = resolved_key;
                    was_renamed = true;
                    renamed_count += 1;
                    occupied.insert(final_key.clone(), stem.stem_id.clone());
                    conflicts.push(ConflictRecord {
                        stem_id: stem.stem_id.clone(),
                        original_relative_path: base_rel,
                        resolved_relative_path: final_rel.clone(),
                        colliding_with: existing_owner,
                        action: ConflictAction::Renamed,
                    });
                }
            }
        } else {
            occupied.insert(base_key.clone(), stem.stem_id.clone());
        }

        let full_path = join_root_and_relative(&output_root, &final_rel);
        let full_len = full_path.chars().count();
        if full_len > request.config.path_safety.max_total_path_len {
            return Err(StemWildcardError::MaxPathLengthExceeded {
                path: full_path,
                length: full_len,
                limit: request.config.path_safety.max_total_path_len,
            });
        }
        if !skipped {
            scheduled_count += 1;
            if full_len > max_path_length {
                max_path_length = full_len;
            }
            if !dir_parts.is_empty() {
                unique_directories.insert(dir_parts.join("/"));
            }
        }
        if was_sanitized {
            sanitized_count += 1;
        }

        entries.push(StemExportEntry {
            stem_id: stem.stem_id.clone(),
            relative_path: final_rel,
            full_path,
            conflict_key: final_key,
            directory_parts: dir_parts,
            file_name: final_file_name,
            extension: ext,
            was_sanitized,
            was_renamed,
            skipped,
            overwrite_existing,
        });
    }

    let fingerprint = compute_plan_fingerprint(&output_root, &parsed.raw, &entries);
    let summary = ExportPlanSummary {
        total_stems: request.stems.len(),
        scheduled_count,
        renamed_count,
        skipped_count,
        overwritten_count,
        sanitized_count,
        unique_directories,
        max_path_length,
        fingerprint,
    };

    Ok(ExportMatrixPlan {
        output_root,
        template: parsed,
        entries,
        conflicts,
        summary,
    })
}

fn parse_token_and_modifier(
    raw: &str,
    position: usize,
) -> Result<(WildcardToken, TokenModifier), StemWildcardError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(StemWildcardError::EmptyToken { position });
    }
    let (token_part, modifier_part) = match trimmed.split_once(':') {
        Some((left, right)) => (left.trim(), Some(right.trim())),
        None => (trimmed, None),
    };
    let token = WildcardToken::from_name(token_part, position)?;
    let modifier = match modifier_part {
        None => TokenModifier::None,
        Some("") => {
            return Err(StemWildcardError::InvalidFormatModifier {
                token: token.canonical_name(),
                modifier: String::new(),
            });
        }
        Some(spec) => parse_modifier(spec, &token)?,
    };
    Ok((token, modifier))
}

fn parse_modifier(spec: &str, token: &WildcardToken) -> Result<TokenModifier, StemWildcardError> {
    let lower = spec.to_ascii_lowercase();
    match lower.as_str() {
        "upper" => Ok(TokenModifier::Upper),
        "lower" => Ok(TokenModifier::Lower),
        "slug" => Ok(TokenModifier::Slug),
        "snake" => Ok(TokenModifier::Snake),
        _ => {
            if let Some(rest) = lower.strip_prefix("trunc=") {
                let width = rest
                    .parse::<usize>()
                    .ok()
                    .filter(|w| *w > 0)
                    .ok_or_else(|| StemWildcardError::InvalidFormatModifier {
                        token: token.canonical_name(),
                        modifier: spec.to_string(),
                    })?;
                return Ok(TokenModifier::Truncate(width));
            }
            if spec.chars().all(|c| c.is_ascii_digit()) {
                let width = spec
                    .parse::<usize>()
                    .ok()
                    .filter(|w| *w > 0 && *w <= 16)
                    .ok_or_else(|| StemWildcardError::InvalidFormatModifier {
                        token: token.canonical_name(),
                        modifier: spec.to_string(),
                    })?;
                return Ok(TokenModifier::PadZero(width));
            }
            Err(StemWildcardError::InvalidFormatModifier {
                token: token.canonical_name(),
                modifier: spec.to_string(),
            })
        }
    }
}

fn apply_modifier(value: &str, modifier: &TokenModifier) -> String {
    match modifier {
        TokenModifier::None => value.to_string(),
        TokenModifier::Upper => value.to_uppercase(),
        TokenModifier::Lower => value.to_lowercase(),
        TokenModifier::Slug => normalize_case_separator(value, '-'),
        TokenModifier::Snake => normalize_case_separator(value, '_'),
        TokenModifier::Truncate(limit) => value.chars().take(*limit).collect(),
        TokenModifier::PadZero(width) => {
            if value.chars().all(|c| c.is_ascii_digit()) && value.len() < *width {
                let mut out = String::with_capacity(*width);
                for _ in 0..(*width - value.len()) {
                    out.push('0');
                }
                out.push_str(value);
                out
            } else {
                value.to_string()
            }
        }
    }
}

fn normalize_case_separator(input: &str, sep: char) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_sep = true;
    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            if !last_sep {
                out.push(sep);
                last_sep = true;
            }
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            last_sep = false;
        }
    }
    while out.ends_with(sep) {
        out.pop();
    }
    out
}

fn render_and_sanitize(
    parsed: &ParsedTemplate,
    stem: &StemContext,
    config: &ExportWildcardConfig,
) -> Result<(String, bool), StemWildcardError> {
    let mut out = String::new();
    let mut any_sanitized = false;

    for seg in &parsed.segments {
        match seg {
            TemplateSegment::Literal(text) => {
                if config.sanitization.preserve_subdirectories {
                    out.push_str(text);
                } else {
                    for ch in text.chars() {
                        if ch == '/' || ch == '\\' {
                            out.push(config.sanitization.replace_char);
                            any_sanitized = true;
                        } else {
                            out.push(ch);
                        }
                    }
                }
            }
            TemplateSegment::Token {
                token, modifier, ..
            } => {
                let raw_val = match stem.resolve_token(token) {
                    Some(v) => v,
                    None => match &config.missing_token_policy {
                        MissingTokenPolicy::Error => {
                            return Err(StemWildcardError::MissingRequiredToken {
                                token: token.canonical_name(),
                            });
                        }
                        MissingTokenPolicy::ReplaceWith(fallback) => fallback.clone(),
                        MissingTokenPolicy::DropSegment => continue,
                    },
                };
                let modified = apply_modifier(&raw_val, modifier);
                let (clean, changed) = sanitize_token_value(&modified, &config.sanitization);
                if changed {
                    any_sanitized = true;
                }
                out.push_str(&clean);
            }
        }
    }

    let trimmed = out.trim().to_string();
    if trimmed.is_empty() {
        return Err(StemWildcardError::EmptyResolvedFilename {
            stem_id: stem.stem_id.clone(),
        });
    }

    if trimmed.contains('\0') {
        return Err(StemWildcardError::UnsafePath {
            path: trimmed,
            reason: String::from("包含空字符"),
        });
    }

    Ok((trimmed, any_sanitized))
}

fn sanitize_token_value(value: &str, policy: &SanitizationPolicy) -> (String, bool) {
    let mut out = String::with_capacity(value.len());
    let mut changed = false;
    let mut prev_replace = false;
    for ch in value.chars() {
        let invalid = is_control_char(ch)
            || is_illegal_filename_char(ch)
            || (policy.ascii_only && !ch.is_ascii());
        if invalid {
            if !policy.collapse_repeated_separators || !prev_replace {
                out.push(policy.replace_char);
                prev_replace = true;
            }
            changed = true;
        } else {
            out.push(ch);
            prev_replace = policy.collapse_repeated_separators && ch == policy.replace_char;
        }
    }
    if policy.trim_leading_trailing_dots_spaces {
        let cleaned = out.trim_matches(|c: char| c == ' ' || c == '.');
        if cleaned.len() != out.len() {
            changed = true;
            out = cleaned.to_string();
        }
    }
    if policy.collapse_repeated_separators {
        let cleaned = out.trim_end_matches(policy.replace_char);
        if cleaned.len() != out.len() {
            changed = true;
            out = cleaned.to_string();
        }
    }
    (out, changed)
}

fn sanitize_component(value: &str, policy: &SanitizationPolicy) -> (String, bool) {
    sanitize_token_value(value, policy)
}

fn validate_relative_path(
    raw_rel: &str,
    stem: &StemContext,
    safety: &PathSafetyPolicy,
    sanitization: &SanitizationPolicy,
) -> Result<(Vec<String>, String, Option<String>), StemWildcardError> {
    if raw_rel.starts_with('/') || raw_rel.starts_with('\\') || has_windows_drive_prefix(raw_rel) {
        return Err(StemWildcardError::UnsafePath {
            path: raw_rel.to_string(),
            reason: String::from("禁止使用绝对路径或盘符前缀"),
        });
    }

    let raw_parts: Vec<&str> = raw_rel.split(['/', '\\']).collect();
    if raw_parts.is_empty() {
        return Err(StemWildcardError::EmptyResolvedFilename {
            stem_id: stem.stem_id.clone(),
        });
    }

    let mut clean_parts = Vec::with_capacity(raw_parts.len());
    for part in raw_parts {
        if part.is_empty() {
            return Err(StemWildcardError::UnsafePath {
                path: raw_rel.to_string(),
                reason: String::from("存在空路径分量或连续分隔符"),
            });
        }
        if part == "." || part == ".." {
            return Err(StemWildcardError::UnsafePath {
                path: raw_rel.to_string(),
                reason: String::from("禁止使用目录穿越分量"),
            });
        }
        if part.chars().any(is_control_char) {
            return Err(StemWildcardError::UnsafePath {
                path: raw_rel.to_string(),
                reason: String::from("路径分量包含控制字符"),
            });
        }
        if safety.reject_hidden_components && part.starts_with('.') {
            return Err(StemWildcardError::UnsafePath {
                path: raw_rel.to_string(),
                reason: String::from("禁止生成隐藏文件或隐藏目录"),
            });
        }
        let check_windows = matches!(
            safety.platform,
            TargetPlatform::CrossPlatform | TargetPlatform::Windows
        );
        if check_windows {
            if part.chars().any(is_illegal_windows_char) {
                return Err(StemWildcardError::UnsafePath {
                    path: raw_rel.to_string(),
                    reason: String::from("路径分量包含平台非法字符"),
                });
            }
            if part.ends_with('.') || part.ends_with(' ') {
                return Err(StemWildcardError::UnsafePath {
                    path: raw_rel.to_string(),
                    reason: String::from("路径分量末尾不能为点号或空格"),
                });
            }
            if is_windows_reserved_name(part) {
                return Err(StemWildcardError::ReservedDeviceName {
                    component: part.to_string(),
                });
            }
        }
        let part_len = part.chars().count();
        if part_len > safety.max_component_len {
            return Err(StemWildcardError::MaxComponentLengthExceeded {
                component: part.to_string(),
                length: part_len,
                limit: safety.max_component_len,
            });
        }
        clean_parts.push(part.to_string());
    }

    let subdir_depth = clean_parts.len().saturating_sub(1);
    if subdir_depth > 0 && !safety.allow_subdirectories {
        return Err(StemWildcardError::UnsafePath {
            path: raw_rel.to_string(),
            reason: String::from("当前策略禁止导出到子目录"),
        });
    }
    if subdir_depth > safety.max_subdir_depth {
        return Err(StemWildcardError::UnsafePath {
            path: raw_rel.to_string(),
            reason: format!(
                "子目录层级为 {subdir_depth}，超出上限 {}",
                safety.max_subdir_depth
            ),
        });
    }

    let mut file_name =
        clean_parts
            .pop()
            .ok_or_else(|| StemWildcardError::EmptyResolvedFilename {
                stem_id: stem.stem_id.clone(),
            })?;
    let (base, ext_opt) = split_file_extension(&file_name);
    if base.trim().is_empty() {
        return Err(StemWildcardError::EmptyResolvedFilename {
            stem_id: stem.stem_id.clone(),
        });
    }
    let final_ext = if let Some(raw_ext) = ext_opt {
        let normalized_ext = if sanitization.lowercase_extension {
            raw_ext.to_ascii_lowercase()
        } else {
            raw_ext.clone()
        };
        let lower_ext = normalized_ext.to_ascii_lowercase();
        if !safety.allowed_extensions.is_empty() && !safety.allowed_extensions.contains(&lower_ext)
        {
            return Err(StemWildcardError::UnsupportedExtension { extension: raw_ext });
        }
        file_name = format!("{base}.{normalized_ext}");
        Some(normalized_ext)
    } else {
        None
    };

    Ok((clean_parts, file_name, final_ext))
}

#[allow(clippy::too_many_arguments)]
fn resolve_numeric_conflict(
    dir_parts: &[String],
    file_name: &str,
    ext: &Option<String>,
    separator: &str,
    pad_width: usize,
    start_index: usize,
    max_attempts: usize,
    occupied: &BTreeMap<String, String>,
    stem: &StemContext,
    config: &ExportWildcardConfig,
) -> Result<(String, String, String), StemWildcardError> {
    let (base, _) = split_file_extension(file_name);
    let base_rel = join_relative_parts(dir_parts, file_name);
    for attempt in 0..max_attempts {
        let num = start_index.saturating_add(attempt);
        let num_str = format_zero_padded_usize(num, pad_width);
        let candidate_name = match ext {
            Some(e) => format!("{base}{separator}{num_str}.{e}"),
            None => format!("{base}{separator}{num_str}"),
        };
        let candidate_rel = join_relative_parts(dir_parts, &candidate_name);
        let (_, validated_name, _) = validate_relative_path(
            &candidate_rel,
            stem,
            &config.path_safety,
            &config.sanitization,
        )?;
        let validated_rel = join_relative_parts(dir_parts, &validated_name);
        let key = conflict_key_for(
            &validated_rel,
            config.path_safety.case_insensitive_conflict_check,
        );
        if !occupied.contains_key(&key) {
            return Ok((validated_name, validated_rel, key));
        }
    }
    Err(StemWildcardError::MaxRetryExceeded {
        path: base_rel,
        max_attempts,
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_tagged_conflict(
    dir_parts: &[String],
    file_name: &str,
    ext: &Option<String>,
    separator: &str,
    tag: &str,
    occupied: &BTreeMap<String, String>,
    existing_owner: &str,
    stem: &StemContext,
    config: &ExportWildcardConfig,
) -> Result<(String, String, String), StemWildcardError> {
    let (base, _) = split_file_extension(file_name);
    let candidate_name = match ext {
        Some(e) => format!("{base}{separator}{tag}.{e}"),
        None => format!("{base}{separator}{tag}"),
    };
    let candidate_rel = join_relative_parts(dir_parts, &candidate_name);
    let (_, validated_name, _) = validate_relative_path(
        &candidate_rel,
        stem,
        &config.path_safety,
        &config.sanitization,
    )?;
    let validated_rel = join_relative_parts(dir_parts, &validated_name);
    let key = conflict_key_for(
        &validated_rel,
        config.path_safety.case_insensitive_conflict_check,
    );
    if occupied.contains_key(&key) {
        return Err(StemWildcardError::ConflictUnresolved {
            path: validated_rel,
            existing_stem_id: existing_owner.to_string(),
            incoming_stem_id: stem.stem_id.clone(),
        });
    }
    Ok((validated_name, validated_rel, key))
}

fn normalize_output_root(
    root: &str,
    platform: TargetPlatform,
) -> Result<String, StemWildcardError> {
    let trimmed = root.trim();
    if trimmed.is_empty() {
        return Err(StemWildcardError::EmptyOutputRoot);
    }
    if trimmed.chars().any(is_control_char) {
        return Err(StemWildcardError::UnsafePath {
            path: trimmed.to_string(),
            reason: String::from("输出根目录包含控制字符"),
        });
    }
    let normalized = trimmed.replace('\\', "/");
    let stripped = normalized.trim_end_matches('/');
    if stripped.is_empty() {
        if matches!(platform, TargetPlatform::Windows) {
            return Err(StemWildcardError::EmptyOutputRoot);
        }
        return Ok(String::from("/"));
    }
    Ok(stripped.to_string())
}

fn normalize_existing_path(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_matches('/')
        .to_string()
}

fn join_relative_parts(dir_parts: &[String], file_name: &str) -> String {
    if dir_parts.is_empty() {
        file_name.to_string()
    } else {
        format!("{}/{file_name}", dir_parts.join("/"))
    }
}

fn join_root_and_relative(root: &str, relative: &str) -> String {
    if root == "/" {
        format!("/{relative}")
    } else {
        format!("{root}/{relative}")
    }
}

fn split_file_extension(file_name: &str) -> (String, Option<String>) {
    match file_name.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() && !ext.is_empty() => {
            (base.to_string(), Some(ext.to_string()))
        }
        _ => (file_name.to_string(), None),
    }
}

fn conflict_key_for(path: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        path.to_lowercase()
    } else {
        path.to_string()
    }
}

fn format_bpm_millis(bpm_millis: u32) -> String {
    if bpm_millis.is_multiple_of(1000) {
        (bpm_millis / 1000).to_string()
    } else {
        let whole = bpm_millis / 1000;
        let frac = bpm_millis % 1000;
        let frac_str = format!("{frac:03}");
        let trimmed = frac_str.trim_end_matches('0');
        format!("{whole}.{trimmed}")
    }
}

fn format_zero_padded(value: u32, width: usize) -> String {
    format_zero_padded_usize(value as usize, width)
}

fn format_zero_padded_usize(value: usize, width: usize) -> String {
    let raw = value.to_string();
    if raw.len() >= width {
        raw
    } else {
        let mut out = String::with_capacity(width);
        for _ in 0..(width - raw.len()) {
            out.push('0');
        }
        out.push_str(&raw);
        out
    }
}

fn non_empty_opt(opt: &Option<String>) -> Option<String> {
    opt.as_ref().filter(|s| !s.trim().is_empty()).cloned()
}

fn is_valid_custom_key(key: &str) -> bool {
    key.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_control_char(ch: char) -> bool {
    (ch as u32) < 0x20 || (ch as u32) == 0x7f
}

fn is_illegal_windows_char(ch: char) -> bool {
    matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

fn is_illegal_filename_char(ch: char) -> bool {
    is_illegal_windows_char(ch) || ch == '/' || ch == '\\'
}

fn has_windows_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_windows_reserved_name(component: &str) -> bool {
    let stem = match component.split_once('.') {
        Some((head, _)) => head,
        None => component,
    };
    let upper = stem.to_ascii_uppercase();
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

fn compute_plan_fingerprint(
    output_root: &str,
    template: &str,
    entries: &[StemExportEntry],
) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, output_root.as_bytes());
    fnv1a_update(&mut hash, b"|");
    fnv1a_update(&mut hash, template.as_bytes());
    for entry in entries {
        fnv1a_update(&mut hash, b"\n");
        fnv1a_update(&mut hash, entry.stem_id.as_bytes());
        fnv1a_update(&mut hash, b"=");
        fnv1a_update(&mut hash, entry.relative_path.as_bytes());
        fnv1a_update(&mut hash, b":");
        fnv1a_update(&mut hash, if entry.skipped { b"S" } else { b"E" });
        fnv1a_update(&mut hash, if entry.was_renamed { b"R" } else { b"N" });
        fnv1a_update(
            &mut hash,
            if entry.overwrite_existing { b"O" } else { b"K" },
        );
    }
    format!("stem-matrix-v1:{hash:016x}")
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

#[cfg(test)]
mod tests;
