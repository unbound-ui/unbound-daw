use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetOsProfile {
    CrossPlatformStrict,
    WindowsNtfs,
    PosixUnix,
    MacOsApfs,
}

impl TargetOsProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CrossPlatformStrict => "cross_platform_strict",
            Self::WindowsNtfs => "windows_ntfs",
            Self::PosixUnix => "posix_unix",
            Self::MacOsApfs => "macos_apfs",
        }
    }

    pub fn is_case_insensitive_default(&self) -> bool {
        matches!(
            self,
            Self::CrossPlatformStrict | Self::WindowsNtfs | Self::MacOsApfs
        )
    }

    pub fn enforces_windows_reserved(&self) -> bool {
        matches!(self, Self::CrossPlatformStrict | Self::WindowsNtfs)
    }

    pub fn enforces_trailing_dot_space(&self) -> bool {
        matches!(self, Self::CrossPlatformStrict | Self::WindowsNtfs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaseFoldPolicy {
    PreserveCase,
    LowerAscii,
    UpperAscii,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WhitespacePolicy {
    KeepSingle,
    CollapseToUnderscore,
    CollapseToHyphen,
    RemoveAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidCharPolicy {
    ReplaceWithUnderscore,
    ReplaceWithHyphen,
    Strip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionStrategy {
    NumericSuffix,
    LetterSuffix,
    TrackIdSuffix,
    RejectDuplicate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackRole {
    Master,
    Music,
    Vocal,
    Drum,
    Bass,
    Synth,
    Guitar,
    FxReturn,
    SubGroup,
    Dialog,
    Ambience,
    Sfx,
    Guide,
    Custom,
}

impl TrackRole {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::Music => "music",
            Self::Vocal => "vocal",
            Self::Drum => "drum",
            Self::Bass => "bass",
            Self::Synth => "synth",
            Self::Guitar => "guitar",
            Self::FxReturn => "fx",
            Self::SubGroup => "bus",
            Self::Dialog => "dialog",
            Self::Ambience => "ambience",
            Self::Sfx => "sfx",
            Self::Guide => "guide",
            Self::Custom => "custom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainerFormat {
    Wav,
    Flac,
    Aiff,
    Ogg,
    Mp3,
    Opus,
    Caf,
}

impl AudioContainerFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
            Self::Caf => "caf",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardDecision {
    Allowed,
    AllowedWithNormalization,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathViolationKind {
    EmptyPath,
    NullByte,
    ControlChar,
    PathTraversalParent,
    CurrentDirSegment,
    AbsoluteRootPath,
    WindowsDrivePrefix,
    WindowsUncPrefix,
    WindowsAlternateDataStream,
    ReservedDeviceName,
    ForbiddenCharacter,
    TrailingDotOrSpace,
    ComponentTooLong,
    FullPathTooLong,
    SymlinkEscape,
    EscapesOutputRoot,
    CaseInsensitiveCollision,
    DuplicateExactName,
    UnsafeHiddenDotfile,
    UnicodeBidiControl,
    InvalidTemplatePlaceholder,
    UnknownTemplateToken,
    TooManyStems,
}

impl PathViolationKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyPath => "EMPTY_PATH",
            Self::NullByte => "NULL_BYTE",
            Self::ControlChar => "CONTROL_CHAR",
            Self::PathTraversalParent => "PATH_TRAVERSAL_PARENT",
            Self::CurrentDirSegment => "CURRENT_DIR_SEGMENT",
            Self::AbsoluteRootPath => "ABSOLUTE_ROOT_PATH",
            Self::WindowsDrivePrefix => "WINDOWS_DRIVE_PREFIX",
            Self::WindowsUncPrefix => "WINDOWS_UNC_PREFIX",
            Self::WindowsAlternateDataStream => "WINDOWS_ADS",
            Self::ReservedDeviceName => "RESERVED_DEVICE_NAME",
            Self::ForbiddenCharacter => "FORBIDDEN_CHARACTER",
            Self::TrailingDotOrSpace => "TRAILING_DOT_OR_SPACE",
            Self::ComponentTooLong => "COMPONENT_TOO_LONG",
            Self::FullPathTooLong => "FULL_PATH_TOO_LONG",
            Self::SymlinkEscape => "SYMLINK_ESCAPE",
            Self::EscapesOutputRoot => "ESCAPES_OUTPUT_ROOT",
            Self::CaseInsensitiveCollision => "CASE_INSENSITIVE_COLLISION",
            Self::DuplicateExactName => "DUPLICATE_EXACT_NAME",
            Self::UnsafeHiddenDotfile => "UNSAFE_HIDDEN_DOTFILE",
            Self::UnicodeBidiControl => "UNICODE_BIDI_CONTROL",
            Self::InvalidTemplatePlaceholder => "INVALID_TEMPLATE_PLACEHOLDER",
            Self::UnknownTemplateToken => "UNKNOWN_TEMPLATE_TOKEN",
            Self::TooManyStems => "TOO_MANY_STEMS",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StemNamingError {
    InvalidPolicy(String),
    InvalidOutputRoot(String),
    EmptyComponent,
    NullByteDetected(String),
    PathTraversalDetected(String),
    AbsolutePathNotAllowed(String),
    WindowsDriveNotAllowed(String),
    WindowsUncNotAllowed(String),
    AlternateDataStreamDetected(String),
    SymlinkEscapeDetected {
        link: String,
        target: String,
    },
    EscapesOutputRoot {
        root: String,
        candidate: String,
    },
    FullPathTooLong {
        path: String,
        len: usize,
        limit: usize,
    },
    ComponentTooLong {
        component: String,
        len: usize,
        limit: usize,
    },
    InvalidTemplateSyntax(String),
    UnknownTemplateToken(String),
    MissingCustomToken(String),
    DuplicateTrackId(u64),
    TooManyStems {
        count: usize,
        limit: usize,
    },
    DuplicateOutputPath(String),
    CaseInsensitivePathCollision {
        first: String,
        second: String,
    },
    FingerprintMismatch {
        want: String,
        actual: String,
    },
    CollisionSuffixExhausted {
        base: String,
    },
}

impl StemNamingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy(msg) => format!("命名清洗策略配置非法：{}", msg),
            Self::InvalidOutputRoot(msg) => format!("导出根目录非法：{}", msg),
            Self::EmptyComponent => "路径分量清洗后为空且未配置兜底名称".to_string(),
            Self::NullByteDetected(raw) => format!("检测到非法空字节（NUL）：{}", raw),
            Self::PathTraversalDetected(raw) => format!("检测到路径穿越片段（..）：{}", raw),
            Self::AbsolutePathNotAllowed(raw) => format!("相对子目录禁止使用绝对路径：{}", raw),
            Self::WindowsDriveNotAllowed(raw) => format!("相对子目录禁止包含盘符前缀：{}", raw),
            Self::WindowsUncNotAllowed(raw) => format!("相对子目录禁止使用 UNC 网络路径：{}", raw),
            Self::AlternateDataStreamDetected(raw) => {
                format!("检测到 NTFS 备用数据流语法（:）：{}", raw)
            }
            Self::SymlinkEscapeDetected { link, target } => {
                format!("符号链接逃逸导出根目录：{} -> {}", link, target)
            }
            Self::EscapesOutputRoot { root, candidate } => {
                format!("目标路径越出导出根目录（{}）：{}", root, candidate)
            }
            Self::FullPathTooLong { path, len, limit } => {
                format!(
                    "完整导出路径超出长度上限（{} > {} 字节）：{}",
                    len, limit, path
                )
            }
            Self::ComponentTooLong {
                component,
                len,
                limit,
            } => format!(
                "路径分量超出长度上限（{} > {} 字节）：{}",
                len, limit, component
            ),
            Self::InvalidTemplateSyntax(msg) => format!("导出命名模板语法错误：{}", msg),
            Self::UnknownTemplateToken(tok) => format!("未知的导出命名模板占位符：{}", tok),
            Self::MissingCustomToken(key) => format!("缺少自定义模板占位符取值：{}", key),
            Self::DuplicateTrackId(id) => format!("分轨导出批次中存在重复轨道标识：{}", id),
            Self::TooManyStems { count, limit } => {
                format!("单批分轨数量超出上限（{} > {}）", count, limit)
            }
            Self::DuplicateOutputPath(path) => format!("导出目标路径存在精确冲突：{}", path),
            Self::CaseInsensitivePathCollision { first, second } => {
                format!("导出目标路径存在大小写冲突：{} 与 {}", first, second)
            }
            Self::FingerprintMismatch { want, actual } => {
                format!("导出计划校验指纹不一致（期望 {}，实际 {}）", want, actual)
            }
            Self::CollisionSuffixExhausted { base } => {
                format!("命名冲突去重后缀已耗尽：{}", base)
            }
        }
    }
}

impl fmt::Display for StemNamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for StemNamingError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SanitizerPolicy {
    pub profile: TargetOsProfile,
    pub whitespace: WhitespacePolicy,
    pub invalid_char: InvalidCharPolicy,
    pub case_fold: CaseFoldPolicy,
    pub collision_strategy: CollisionStrategy,
    pub max_component_bytes: usize,
    pub max_component_chars: usize,
    pub max_full_path_bytes: usize,
    pub allow_unicode_text: bool,
    pub allow_hidden_dotfiles: bool,
    pub strip_bidi_controls: bool,
    pub strip_trailing_dots_spaces: bool,
    pub preserve_internal_dots: bool,
    pub fallback_stem_name: String,
    pub numeric_pad_width: usize,
    pub suffix_separator: char,
    pub format: AudioContainerFormat,
    pub enforce_lowercase_extension: bool,
    pub max_stems_per_batch: usize,
}

impl SanitizerPolicy {
    pub fn cross_platform_strict() -> Self {
        Self {
            profile: TargetOsProfile::CrossPlatformStrict,
            whitespace: WhitespacePolicy::CollapseToUnderscore,
            invalid_char: InvalidCharPolicy::ReplaceWithUnderscore,
            case_fold: CaseFoldPolicy::PreserveCase,
            collision_strategy: CollisionStrategy::NumericSuffix,
            max_component_bytes: 180,
            max_component_chars: 120,
            max_full_path_bytes: 240,
            allow_unicode_text: true,
            allow_hidden_dotfiles: false,
            strip_bidi_controls: true,
            strip_trailing_dots_spaces: true,
            preserve_internal_dots: true,
            fallback_stem_name: "untitled_stem".to_string(),
            numeric_pad_width: 2,
            suffix_separator: '_',
            format: AudioContainerFormat::Wav,
            enforce_lowercase_extension: true,
            max_stems_per_batch: 4096,
        }
    }

    pub fn windows_studio_safe() -> Self {
        Self {
            profile: TargetOsProfile::WindowsNtfs,
            whitespace: WhitespacePolicy::KeepSingle,
            invalid_char: InvalidCharPolicy::ReplaceWithUnderscore,
            case_fold: CaseFoldPolicy::PreserveCase,
            collision_strategy: CollisionStrategy::NumericSuffix,
            max_component_bytes: 200,
            max_component_chars: 140,
            max_full_path_bytes: 255,
            allow_unicode_text: true,
            allow_hidden_dotfiles: false,
            strip_bidi_controls: true,
            strip_trailing_dots_spaces: true,
            preserve_internal_dots: true,
            fallback_stem_name: "stem".to_string(),
            numeric_pad_width: 2,
            suffix_separator: '_',
            format: AudioContainerFormat::Wav,
            enforce_lowercase_extension: true,
            max_stems_per_batch: 4096,
        }
    }

    pub fn posix_archive_default() -> Self {
        Self {
            profile: TargetOsProfile::PosixUnix,
            whitespace: WhitespacePolicy::CollapseToHyphen,
            invalid_char: InvalidCharPolicy::ReplaceWithHyphen,
            case_fold: CaseFoldPolicy::LowerAscii,
            collision_strategy: CollisionStrategy::NumericSuffix,
            max_component_bytes: 220,
            max_component_chars: 200,
            max_full_path_bytes: 1024,
            allow_unicode_text: true,
            allow_hidden_dotfiles: false,
            strip_bidi_controls: true,
            strip_trailing_dots_spaces: true,
            preserve_internal_dots: true,
            fallback_stem_name: "stem".to_string(),
            numeric_pad_width: 3,
            suffix_separator: '-',
            format: AudioContainerFormat::Flac,
            enforce_lowercase_extension: true,
            max_stems_per_batch: 8192,
        }
    }

    pub fn macos_apfs_default() -> Self {
        Self {
            profile: TargetOsProfile::MacOsApfs,
            whitespace: WhitespacePolicy::KeepSingle,
            invalid_char: InvalidCharPolicy::ReplaceWithUnderscore,
            case_fold: CaseFoldPolicy::PreserveCase,
            collision_strategy: CollisionStrategy::NumericSuffix,
            max_component_bytes: 220,
            max_component_chars: 160,
            max_full_path_bytes: 900,
            allow_unicode_text: true,
            allow_hidden_dotfiles: false,
            strip_bidi_controls: true,
            strip_trailing_dots_spaces: true,
            preserve_internal_dots: true,
            fallback_stem_name: "stem".to_string(),
            numeric_pad_width: 2,
            suffix_separator: '_',
            format: AudioContainerFormat::Aiff,
            enforce_lowercase_extension: true,
            max_stems_per_batch: 4096,
        }
    }

    pub fn validate(&self) -> Result<(), StemNamingError> {
        if self.max_component_bytes < 16 {
            return Err(StemNamingError::InvalidPolicy(
                "单个路径分量字节上限不得小于 16".to_string(),
            ));
        }
        if self.max_component_chars < 8 {
            return Err(StemNamingError::InvalidPolicy(
                "单个路径分量字符上限不得小于 8".to_string(),
            ));
        }
        if self.max_full_path_bytes < 32 {
            return Err(StemNamingError::InvalidPolicy(
                "完整路径字节上限不得小于 32".to_string(),
            ));
        }
        if self.fallback_stem_name.trim().is_empty() {
            return Err(StemNamingError::InvalidPolicy(
                "兜底分轨名称不得为空".to_string(),
            ));
        }
        if is_forbidden_char(self.suffix_separator, self.profile) || self.suffix_separator == '.' {
            return Err(StemNamingError::InvalidPolicy(
                "冲突去重分隔符为非法路径字符".to_string(),
            ));
        }
        if self.max_stems_per_batch == 0 {
            return Err(StemNamingError::InvalidPolicy(
                "单批最大分轨数量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemExportContext {
    pub project_name: String,
    pub date_iso: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub range_label: String,
    pub bpm: u16,
    pub custom_tokens: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemExportItem {
    pub track_id: u64,
    pub track_index: u32,
    pub track_name: String,
    pub bus_name: String,
    pub role: TrackRole,
    pub take_number: u16,
    pub channel_layout: String,
    pub sub_dir_hint: String,
    pub custom_filename_override: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymlinkRule {
    pub link_relative_path: String,
    pub target_relative_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizationStep {
    pub rule_code: String,
    pub before: String,
    pub after: String,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathViolation {
    pub kind: PathViolationKind,
    pub segment: String,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SanitizedComponentResult {
    pub raw: String,
    pub sanitized: String,
    pub changed: bool,
    pub steps: Vec<NormalizationStep>,
    pub violations: Vec<PathViolation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedStemPath {
    pub track_id: u64,
    pub track_index: u32,
    pub relative_dir: String,
    pub file_stem: String,
    pub extension: String,
    pub file_name: String,
    pub relative_path: String,
    pub full_path: String,
    pub utf8_byte_len: usize,
    pub char_len: usize,
    pub collision_renamed: bool,
    pub decision: GuardDecision,
    pub steps: Vec<NormalizationStep>,
    pub violations: Vec<PathViolation>,
    pub fingerprint_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchExportPlan {
    pub output_root: String,
    pub policy_profile: TargetOsProfile,
    pub items: Vec<ResolvedStemPath>,
    pub exact_collisions_resolved: usize,
    pub case_collisions_resolved: usize,
    pub total_normalized_items: usize,
    pub blocked_count: usize,
    pub batch_fingerprint_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathGuardAuditReport {
    pub total_items: usize,
    pub allowed_count: usize,
    pub normalized_count: usize,
    pub blocked_count: usize,
    pub unique_relative_paths: usize,
    pub unique_folded_paths: usize,
    pub max_component_bytes: usize,
    pub max_full_path_bytes: usize,
    pub violation_counts: BTreeMap<String, usize>,
    pub passed: bool,
    pub summary_zh: String,
    pub fingerprint_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateToken {
    Project,
    TrackIndex,
    TrackId,
    TrackName,
    BusName,
    Role,
    DateIso,
    SampleRateHz,
    BitDepth,
    RangeLabel,
    TakeNumber,
    ChannelLayout,
    Bpm,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplatePart {
    Literal(String),
    Token(TemplateToken),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateAst {
    pub raw_pattern: String,
    pub parts: Vec<TemplatePart>,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_finish_hex(hash: u64) -> String {
    format!("{:016x}", hash)
}

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

pub fn is_bidi_or_zero_width(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

pub fn is_forbidden_char(ch: char, profile: TargetOsProfile) -> bool {
    if ch.is_control() {
        return true;
    }
    match profile {
        TargetOsProfile::CrossPlatformStrict | TargetOsProfile::WindowsNtfs => {
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        }
        TargetOsProfile::MacOsApfs => matches!(ch, '/' | ':' | '\\'),
        TargetOsProfile::PosixUnix => matches!(ch, '/' | '\\'),
    }
}

pub fn is_windows_reserved_name(input: &str) -> bool {
    let base = match input.split('.').next() {
        Some(v) => v,
        None => "",
    };
    let trimmed = base.trim_end_matches(' ');
    if trimmed.is_empty() {
        return false;
    }
    let upper = trimmed.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let bytes = upper.as_bytes();
    if bytes.len() == 4
        && (bytes.starts_with(b"COM") || bytes.starts_with(b"LPT"))
        && matches!(bytes[3], b'1'..=b'9')
    {
        return true;
    }
    if upper.starts_with("COM") || upper.starts_with("LPT") {
        let mut chars = upper.chars().skip(3);
        if let (Some(sup), None) = (chars.next(), chars.next()) {
            if matches!(sup, '\u{00B9}' | '\u{00B2}' | '\u{00B3}') {
                return true;
            }
        }
    }
    false
}

fn is_windows_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_windows_unc_prefix(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(
        (cs.next(), cs.next()),
        (Some('\\'), Some('\\')) | (Some('/'), Some('/'))
    )
}

fn truncate_utf8_respecting_limits(s: &str, max_bytes: usize, max_chars: usize) -> String {
    let mut out = String::new();
    let mut bytes_used = 0usize;
    let mut chars_used = 0usize;
    for ch in s.chars() {
        let ch_len = ch.len_utf8();
        if chars_used + 1 > max_chars || bytes_used + ch_len > max_bytes {
            break;
        }
        out.push(ch);
        bytes_used += ch_len;
        chars_used += 1;
    }
    out
}

fn collapse_repeated_char(s: &str, target: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_was_target = false;
    for ch in s.chars() {
        if ch == target {
            if !prev_was_target {
                out.push(ch);
                prev_was_target = true;
            }
        } else {
            out.push(ch);
            prev_was_target = false;
        }
    }
    out
}

fn apply_case_fold(s: &str, fold: CaseFoldPolicy) -> String {
    match fold {
        CaseFoldPolicy::PreserveCase => s.to_string(),
        CaseFoldPolicy::LowerAscii => {
            let mut out = String::with_capacity(s.len());
            for ch in s.chars() {
                out.push(ch.to_ascii_lowercase());
            }
            out
        }
        CaseFoldPolicy::UpperAscii => {
            let mut out = String::with_capacity(s.len());
            for ch in s.chars() {
                out.push(ch.to_ascii_uppercase());
            }
            out
        }
    }
}

fn fold_key_for_collision(s: &str, profile: TargetOsProfile) -> String {
    if profile.is_case_insensitive_default() {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            for low in ch.to_lowercase() {
                out.push(low);
            }
        }
        out
    } else {
        s.to_string()
    }
}

pub fn sanitize_component(
    raw: &str,
    policy: &SanitizerPolicy,
) -> Result<SanitizedComponentResult, StemNamingError> {
    if raw.contains('\0') {
        return Err(StemNamingError::NullByteDetected(raw.replace('\0', "\\0")));
    }

    let mut steps = Vec::new();
    let mut violations = Vec::new();
    let mut current = raw.to_string();

    if policy.strip_bidi_controls && current.chars().any(is_bidi_or_zero_width) {
        let after: String = current
            .chars()
            .filter(|ch| !is_bidi_or_zero_width(*ch))
            .collect();
        violations.push(PathViolation {
            kind: PathViolationKind::UnicodeBidiControl,
            segment: raw.to_string(),
            detail_zh: "已移除 Unicode 双向控制或零宽字符".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "STRIP_BIDI".to_string(),
            before: current,
            after: after.clone(),
            detail_zh: "移除双向控制字符防止扩展名伪装".to_string(),
        });
        current = after;
    }

    let mut filtered = String::with_capacity(current.len());
    let mut saw_control = false;
    let mut saw_forbidden = false;
    let mut saw_non_ascii_stripped = false;
    for ch in current.chars() {
        if ch.is_control() {
            saw_control = true;
            match policy.invalid_char {
                InvalidCharPolicy::ReplaceWithUnderscore => filtered.push('_'),
                InvalidCharPolicy::ReplaceWithHyphen => filtered.push('-'),
                InvalidCharPolicy::Strip => {}
            }
        } else if is_forbidden_char(ch, policy.profile) {
            saw_forbidden = true;
            match policy.invalid_char {
                InvalidCharPolicy::ReplaceWithUnderscore => filtered.push('_'),
                InvalidCharPolicy::ReplaceWithHyphen => filtered.push('-'),
                InvalidCharPolicy::Strip => {}
            }
        } else if !policy.allow_unicode_text && !ch.is_ascii() {
            saw_non_ascii_stripped = true;
            match policy.invalid_char {
                InvalidCharPolicy::ReplaceWithUnderscore => filtered.push('_'),
                InvalidCharPolicy::ReplaceWithHyphen => filtered.push('-'),
                InvalidCharPolicy::Strip => {}
            }
        } else if !policy.preserve_internal_dots && ch == '.' {
            filtered.push('_');
        } else {
            filtered.push(ch);
        }
    }
    if saw_control {
        violations.push(PathViolation {
            kind: PathViolationKind::ControlChar,
            segment: current.clone(),
            detail_zh: "检测到控制字符并已清洗".to_string(),
        });
    }
    if saw_forbidden {
        violations.push(PathViolation {
            kind: PathViolationKind::ForbiddenCharacter,
            segment: current.clone(),
            detail_zh: "检测到跨平台非法路径字符并已清洗".to_string(),
        });
    }
    if saw_control || saw_forbidden || saw_non_ascii_stripped || filtered != current {
        steps.push(NormalizationStep {
            rule_code: "CHAR_SANITIZE".to_string(),
            before: current,
            after: filtered.clone(),
            detail_zh: "清洗非法字符、控制字符或受限字符集".to_string(),
        });
        current = filtered;
    }

    let ws_after = match policy.whitespace {
        WhitespacePolicy::KeepSingle => {
            let mut out = String::with_capacity(current.len());
            let mut prev_ws = false;
            for ch in current.trim().chars() {
                if ch.is_whitespace() {
                    if !prev_ws {
                        out.push(' ');
                        prev_ws = true;
                    }
                } else {
                    out.push(ch);
                    prev_ws = false;
                }
            }
            out
        }
        WhitespacePolicy::CollapseToUnderscore => {
            let mut out = String::with_capacity(current.len());
            let mut prev_sep = false;
            for ch in current.trim().chars() {
                if ch.is_whitespace() {
                    if !prev_sep {
                        out.push('_');
                        prev_sep = true;
                    }
                } else {
                    out.push(ch);
                    prev_sep = ch == '_';
                }
            }
            out
        }
        WhitespacePolicy::CollapseToHyphen => {
            let mut out = String::with_capacity(current.len());
            let mut prev_sep = false;
            for ch in current.trim().chars() {
                if ch.is_whitespace() {
                    if !prev_sep {
                        out.push('-');
                        prev_sep = true;
                    }
                } else {
                    out.push(ch);
                    prev_sep = ch == '-';
                }
            }
            out
        }
        WhitespacePolicy::RemoveAll => current.chars().filter(|ch| !ch.is_whitespace()).collect(),
    };
    if ws_after != current {
        steps.push(NormalizationStep {
            rule_code: "WHITESPACE_NORM".to_string(),
            before: current,
            after: ws_after.clone(),
            detail_zh: "按策略规范化空白字符".to_string(),
        });
        current = ws_after;
    }

    let collapsed = match policy.invalid_char {
        InvalidCharPolicy::ReplaceWithUnderscore => collapse_repeated_char(&current, '_'),
        InvalidCharPolicy::ReplaceWithHyphen => collapse_repeated_char(&current, '-'),
        InvalidCharPolicy::Strip => current.clone(),
    };
    let trimmed_sep = collapsed
        .trim_matches(|ch| ch == '_' || ch == '-')
        .to_string();
    if !trimmed_sep.is_empty() && trimmed_sep != current {
        steps.push(NormalizationStep {
            rule_code: "COLLAPSE_SEP".to_string(),
            before: current,
            after: trimmed_sep.clone(),
            detail_zh: "折叠连续分隔符并清理首尾冗余分隔符".to_string(),
        });
        current = trimmed_sep;
    } else if collapsed != current {
        steps.push(NormalizationStep {
            rule_code: "COLLAPSE_SEP".to_string(),
            before: current,
            after: collapsed.clone(),
            detail_zh: "折叠连续替换分隔符".to_string(),
        });
        current = collapsed;
    }

    if !policy.allow_hidden_dotfiles && current.starts_with('.') {
        let stripped = current.trim_start_matches('.').to_string();
        violations.push(PathViolation {
            kind: PathViolationKind::UnsafeHiddenDotfile,
            segment: current.clone(),
            detail_zh: "禁止以点号开头的隐藏文件名，已剥离前导点号".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "STRIP_LEADING_DOT".to_string(),
            before: current,
            after: stripped.clone(),
            detail_zh: "移除前导点号避免生成隐藏文件".to_string(),
        });
        current = stripped;
    }

    if (policy.strip_trailing_dots_spaces || policy.profile.enforces_trailing_dot_space())
        && (current.ends_with('.') || current.ends_with(' '))
    {
        let stripped = current.trim_end_matches(['.', ' ']).to_string();
        violations.push(PathViolation {
            kind: PathViolationKind::TrailingDotOrSpace,
            segment: current.clone(),
            detail_zh: "检测到结尾点号或空格并已裁剪".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "STRIP_TRAILING_DOT_SPACE".to_string(),
            before: current,
            after: stripped.clone(),
            detail_zh: "裁剪 Windows 不允许的结尾点号与空格".to_string(),
        });
        current = stripped;
    }

    if current.is_empty() || current == "." || current == ".." {
        let fb = policy.fallback_stem_name.trim().to_string();
        if fb.is_empty() {
            return Err(StemNamingError::EmptyComponent);
        }
        violations.push(PathViolation {
            kind: PathViolationKind::EmptyPath,
            segment: raw.to_string(),
            detail_zh: "清洗后名称为空，已回退到兜底名称".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "FALLBACK_EMPTY".to_string(),
            before: current,
            after: fb.clone(),
            detail_zh: "使用兜底名称替代空分量".to_string(),
        });
        current = fb;
    }

    if policy.profile.enforces_windows_reserved() && is_windows_reserved_name(&current) {
        let guarded = format!(
            "{}stem",
            if policy.suffix_separator == '_' {
                format!("{}_", current)
            } else {
                format!("{}{}", current, policy.suffix_separator)
            }
        );
        violations.push(PathViolation {
            kind: PathViolationKind::ReservedDeviceName,
            segment: current.clone(),
            detail_zh: "命中 Windows 保留设备名并已安全重命名".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "GUARD_RESERVED_NAME".to_string(),
            before: current,
            after: guarded.clone(),
            detail_zh: "为 Windows 保留设备名添加安全后缀".to_string(),
        });
        current = guarded;
    }

    let cased = apply_case_fold(&current, policy.case_fold);
    if cased != current {
        steps.push(NormalizationStep {
            rule_code: "CASE_FOLD".to_string(),
            before: current,
            after: cased.clone(),
            detail_zh: "按策略统一 ASCII 大小写".to_string(),
        });
        current = cased;
    }

    if current.len() > policy.max_component_bytes
        || current.chars().count() > policy.max_component_chars
    {
        let truncated = truncate_utf8_respecting_limits(
            &current,
            policy.max_component_bytes,
            policy.max_component_chars,
        );
        let cleaned = truncated.trim_end_matches(['.', ' ', '_', '-']).to_string();
        let final_trunc = if cleaned.is_empty() {
            truncated
        } else {
            cleaned
        };
        violations.push(PathViolation {
            kind: PathViolationKind::ComponentTooLong,
            segment: current.clone(),
            detail_zh: "路径分量超出长度上限，已按 UTF-8 字符边界安全截断".to_string(),
        });
        steps.push(NormalizationStep {
            rule_code: "TRUNCATE_COMPONENT".to_string(),
            before: current,
            after: final_trunc.clone(),
            detail_zh: "按字符与字节双重上限执行安全截断".to_string(),
        });
        current = final_trunc;
    }

    if current.is_empty() {
        return Err(StemNamingError::EmptyComponent);
    }

    let changed = current != raw;
    Ok(SanitizedComponentResult {
        raw: raw.to_string(),
        sanitized: current,
        changed,
        steps,
        violations,
    })
}

pub fn parse_template(pattern: &str) -> Result<TemplateAst, StemNamingError> {
    if pattern.trim().is_empty() {
        return Err(StemNamingError::InvalidTemplateSyntax(
            "模板字符串不得为空".to_string(),
        ));
    }
    if pattern.contains('\0') {
        return Err(StemNamingError::NullByteDetected(
            pattern.replace('\0', "\\0"),
        ));
    }

    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut chars = pattern.chars().peekable();
    let mut token_count = 0usize;

    while let Some(ch) = chars.next() {
        match ch {
            '{' => {
                if chars.peek() == Some(&'{') {
                    chars.next();
                    lit.push('{');
                    continue;
                }
                if !lit.is_empty() {
                    parts.push(TemplatePart::Literal(std::mem::take(&mut lit)));
                }
                let mut tok_name = String::new();
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == '}' {
                        closed = true;
                        break;
                    }
                    if inner == '{' {
                        return Err(StemNamingError::InvalidTemplateSyntax(
                            "占位符内禁止嵌套左花括号".to_string(),
                        ));
                    }
                    tok_name.push(inner);
                }
                if !closed {
                    return Err(StemNamingError::InvalidTemplateSyntax(
                        "存在未闭合的占位符左花括号".to_string(),
                    ));
                }
                let trimmed = tok_name.trim();
                if trimmed.is_empty() {
                    return Err(StemNamingError::InvalidTemplateSyntax(
                        "存在空的占位符 {}".to_string(),
                    ));
                }
                let token = match trimmed {
                    "project" => TemplateToken::Project,
                    "track_index" => TemplateToken::TrackIndex,
                    "track_id" => TemplateToken::TrackId,
                    "track_name" => TemplateToken::TrackName,
                    "bus_name" => TemplateToken::BusName,
                    "role" => TemplateToken::Role,
                    "date" => TemplateToken::DateIso,
                    "sample_rate" => TemplateToken::SampleRateHz,
                    "bit_depth" => TemplateToken::BitDepth,
                    "range" => TemplateToken::RangeLabel,
                    "take" => TemplateToken::TakeNumber,
                    "channels" => TemplateToken::ChannelLayout,
                    "bpm" => TemplateToken::Bpm,
                    other if other.starts_with("custom:") => {
                        let key = other.trim_start_matches("custom:").trim();
                        if key.is_empty() {
                            return Err(StemNamingError::InvalidTemplateSyntax(
                                "custom 占位符必须指定非空键名".to_string(),
                            ));
                        }
                        TemplateToken::Custom(key.to_string())
                    }
                    unknown => {
                        return Err(StemNamingError::UnknownTemplateToken(unknown.to_string()));
                    }
                };
                token_count += 1;
                parts.push(TemplatePart::Token(token));
            }
            '}' => {
                if chars.peek() == Some(&'}') {
                    chars.next();
                    lit.push('}');
                } else {
                    return Err(StemNamingError::InvalidTemplateSyntax(
                        "存在多余的未转义右花括号".to_string(),
                    ));
                }
            }
            other => lit.push(other),
        }
    }

    if !lit.is_empty() {
        parts.push(TemplatePart::Literal(lit));
    }
    if token_count == 0 {
        return Err(StemNamingError::InvalidTemplateSyntax(
            "模板至少需要包含一个有效占位符".to_string(),
        ));
    }

    Ok(TemplateAst {
        raw_pattern: pattern.to_string(),
        parts,
    })
}

pub fn render_template(
    ast: &TemplateAst,
    ctx: &StemExportContext,
    item: &StemExportItem,
) -> Result<String, StemNamingError> {
    let mut out = String::new();
    for part in &ast.parts {
        match part {
            TemplatePart::Literal(s) => out.push_str(s),
            TemplatePart::Token(tok) => match tok {
                TemplateToken::Project => out.push_str(&ctx.project_name),
                TemplateToken::TrackIndex => out.push_str(&format!("{:02}", item.track_index)),
                TemplateToken::TrackId => out.push_str(&item.track_id.to_string()),
                TemplateToken::TrackName => out.push_str(&item.track_name),
                TemplateToken::BusName => out.push_str(&item.bus_name),
                TemplateToken::Role => out.push_str(item.role.label()),
                TemplateToken::DateIso => out.push_str(&ctx.date_iso),
                TemplateToken::SampleRateHz => out.push_str(&ctx.sample_rate_hz.to_string()),
                TemplateToken::BitDepth => out.push_str(&ctx.bit_depth.to_string()),
                TemplateToken::RangeLabel => out.push_str(&ctx.range_label),
                TemplateToken::TakeNumber => out.push_str(&format!("T{:02}", item.take_number)),
                TemplateToken::ChannelLayout => out.push_str(&item.channel_layout),
                TemplateToken::Bpm => out.push_str(&ctx.bpm.to_string()),
                TemplateToken::Custom(key) => {
                    let val = ctx
                        .custom_tokens
                        .get(key)
                        .ok_or_else(|| StemNamingError::MissingCustomToken(key.clone()))?;
                    out.push_str(val);
                }
            },
        }
    }
    Ok(out)
}

pub fn validate_output_root(
    raw_root: &str,
    profile: TargetOsProfile,
) -> Result<String, StemNamingError> {
    if raw_root.contains('\0') {
        return Err(StemNamingError::NullByteDetected(
            raw_root.replace('\0', "\\0"),
        ));
    }
    let trimmed = raw_root.trim();
    if trimmed.is_empty() {
        return Err(StemNamingError::InvalidOutputRoot(
            "导出根目录不得为空".to_string(),
        ));
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || is_bidi_or_zero_width(ch))
    {
        return Err(StemNamingError::InvalidOutputRoot(
            "导出根目录包含控制字符或双向控制字符".to_string(),
        ));
    }
    let normalized_slash = trimmed.replace('\\', "/");
    let (prefix, rest) = if is_windows_drive_prefix(&normalized_slash) {
        let head = &normalized_slash[..2];
        let after = normalized_slash[2..].trim_start_matches('/');
        (format!("{}/", head), after)
    } else if normalized_slash.starts_with('/') {
        if is_windows_unc_prefix(trimmed) {
            return Err(StemNamingError::WindowsUncNotAllowed(trimmed.to_string()));
        }
        ("/".to_string(), normalized_slash.trim_start_matches('/'))
    } else {
        (String::new(), normalized_slash.as_str())
    };

    let mut clean_segments = Vec::new();
    for seg in rest.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(StemNamingError::PathTraversalDetected(trimmed.to_string()));
        }
        if seg.contains(':')
            && matches!(
                profile,
                TargetOsProfile::CrossPlatformStrict | TargetOsProfile::WindowsNtfs
            )
        {
            return Err(StemNamingError::AlternateDataStreamDetected(
                seg.to_string(),
            ));
        }
        clean_segments.push(seg);
    }

    if prefix.is_empty() && clean_segments.is_empty() {
        return Err(StemNamingError::InvalidOutputRoot(
            "导出根目录不包含有效路径片段".to_string(),
        ));
    }

    let joined = clean_segments.join("/");
    let result = if prefix.is_empty() {
        joined
    } else if joined.is_empty() {
        prefix
    } else {
        format!("{}{}", prefix, joined)
    };
    Ok(result)
}

fn check_symlink_escape(rel_dir: &str, symlinks: &[SymlinkRule]) -> Result<(), StemNamingError> {
    if symlinks.is_empty() || rel_dir.is_empty() {
        return Ok(());
    }
    for rule in symlinks {
        let norm_link = rule.link_relative_path.replace('\\', "/");
        let link_clean = norm_link.trim_matches('/');
        if link_clean.is_empty() {
            continue;
        }
        let matches_dir = rel_dir == link_clean || rel_dir.starts_with(&format!("{}/", link_clean));
        if !matches_dir {
            continue;
        }
        let target_norm = rule.target_relative_path.replace('\\', "/");
        if target_norm.starts_with('/') || is_windows_drive_prefix(&target_norm) {
            return Err(StemNamingError::SymlinkEscapeDetected {
                link: rule.link_relative_path.clone(),
                target: rule.target_relative_path.clone(),
            });
        }
        let mut depth: isize = link_clean.split('/').filter(|s| !s.is_empty()).count() as isize - 1;
        for seg in target_norm.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." {
                depth -= 1;
                if depth < 0 {
                    return Err(StemNamingError::SymlinkEscapeDetected {
                        link: rule.link_relative_path.clone(),
                        target: rule.target_relative_path.clone(),
                    });
                }
            } else {
                depth += 1;
            }
        }
    }
    Ok(())
}

pub fn normalize_and_guard_relative_dir(
    raw_dir: &str,
    policy: &SanitizerPolicy,
    symlinks: &[SymlinkRule],
) -> Result<(String, Vec<NormalizationStep>, Vec<PathViolation>), StemNamingError> {
    if raw_dir.contains('\0') {
        return Err(StemNamingError::NullByteDetected(
            raw_dir.replace('\0', "\\0"),
        ));
    }
    let trimmed = raw_dir.trim();
    if trimmed.is_empty() {
        return Ok((String::new(), Vec::new(), Vec::new()));
    }
    if is_windows_unc_prefix(trimmed) {
        return Err(StemNamingError::WindowsUncNotAllowed(trimmed.to_string()));
    }
    if is_windows_drive_prefix(trimmed) {
        return Err(StemNamingError::WindowsDriveNotAllowed(trimmed.to_string()));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(StemNamingError::AbsolutePathNotAllowed(trimmed.to_string()));
    }

    let mut steps = Vec::new();
    let mut violations = Vec::new();
    let mut clean_segments = Vec::new();

    for raw_seg in trimmed.split(['/', '\\']) {
        if raw_seg.is_empty() {
            continue;
        }
        if raw_seg == "." {
            violations.push(PathViolation {
                kind: PathViolationKind::CurrentDirSegment,
                segment: raw_seg.to_string(),
                detail_zh: "已忽略冗余当前目录片段（.）".to_string(),
            });
            continue;
        }
        if raw_seg == ".." {
            return Err(StemNamingError::PathTraversalDetected(trimmed.to_string()));
        }
        if raw_seg.contains(':')
            && matches!(
                policy.profile,
                TargetOsProfile::CrossPlatformStrict | TargetOsProfile::WindowsNtfs
            )
        {
            return Err(StemNamingError::AlternateDataStreamDetected(
                raw_seg.to_string(),
            ));
        }
        let sanitized = sanitize_component(raw_seg, policy)?;
        steps.extend(sanitized.steps);
        violations.extend(sanitized.violations);
        clean_segments.push(sanitized.sanitized);
    }

    let rel_dir = clean_segments.join("/");
    check_symlink_escape(&rel_dir, symlinks)?;
    Ok((rel_dir, steps, violations))
}

fn format_collision_suffix(
    strategy: CollisionStrategy,
    attempt: usize,
    track_id: u64,
    pad_width: usize,
    sep: char,
) -> Result<String, StemNamingError> {
    match strategy {
        CollisionStrategy::NumericSuffix => {
            if attempt > 9999 {
                return Err(StemNamingError::CollisionSuffixExhausted {
                    base: format!("attempt_{}", attempt),
                });
            }
            let num = format!("{:0width$}", attempt + 1, width = pad_width.max(1));
            Ok(format!("{}{}", sep, num))
        }
        CollisionStrategy::LetterSuffix => {
            if attempt >= 26 * 26 {
                return Err(StemNamingError::CollisionSuffixExhausted {
                    base: format!("letter_{}", attempt),
                });
            }
            let alpha = if attempt < 26 {
                let ch = (b'a' + (attempt as u8)) as char;
                ch.to_string()
            } else {
                let hi = (b'a' + ((attempt / 26 - 1) as u8)) as char;
                let lo = (b'a' + ((attempt % 26) as u8)) as char;
                format!("{}{}", hi, lo)
            };
            Ok(format!("{}{}", sep, alpha))
        }
        CollisionStrategy::TrackIdSuffix => {
            if attempt == 0 {
                Ok(format!("{}t{}", sep, track_id))
            } else {
                Ok(format!("{}t{}{}{}", sep, track_id, sep, attempt + 1))
            }
        }
        CollisionStrategy::RejectDuplicate => Err(StemNamingError::DuplicateOutputPath(
            "策略禁止冲突自动重命名".to_string(),
        )),
    }
}

fn join_root_and_relative(root: &str, relative: &str) -> String {
    if root.ends_with('/') {
        format!("{}{}", root, relative)
    } else {
        format!("{}/{}", root, relative)
    }
}

fn verify_inside_root(root: &str, candidate: &str) -> Result<(), StemNamingError> {
    let root_prefix = if root.ends_with('/') {
        root.to_string()
    } else {
        format!("{}/", root)
    };
    if !candidate.starts_with(&root_prefix) {
        return Err(StemNamingError::EscapesOutputRoot {
            root: root.to_string(),
            candidate: candidate.to_string(),
        });
    }
    let tail = &candidate[root_prefix.len()..];
    if tail.is_empty() || tail.split('/').any(|seg| seg == "..") {
        return Err(StemNamingError::EscapesOutputRoot {
            root: root.to_string(),
            candidate: candidate.to_string(),
        });
    }
    Ok(())
}

fn compute_item_fingerprint(
    track_id: u64,
    relative_path: &str,
    full_path: &str,
    decision: GuardDecision,
    collision_renamed: bool,
) -> String {
    let mut h = fnv1a_init();
    h = fnv1a_update(h, &track_id.to_le_bytes());
    h = fnv1a_update(h, relative_path.as_bytes());
    h = fnv1a_update(h, b"|");
    h = fnv1a_update(h, full_path.as_bytes());
    h = fnv1a_update(h, b"|");
    let d_tag = match decision {
        GuardDecision::Allowed => b"A",
        GuardDecision::AllowedWithNormalization => b"N",
        GuardDecision::Blocked => b"B",
    };
    h = fnv1a_update(h, d_tag);
    h = fnv1a_update(h, if collision_renamed { b"1" } else { b"0" });
    fnv1a_finish_hex(h)
}

fn compute_batch_fingerprint(
    output_root: &str,
    profile: TargetOsProfile,
    items: &[ResolvedStemPath],
) -> String {
    let mut h = fnv1a_init();
    h = fnv1a_update(h, output_root.as_bytes());
    h = fnv1a_update(h, b"|");
    h = fnv1a_update(h, profile.as_str().as_bytes());
    for item in items {
        h = fnv1a_update(h, b"|");
        h = fnv1a_update(h, item.fingerprint_hex.as_bytes());
    }
    fnv1a_finish_hex(h)
}

pub fn resolve_stem_export_batch(
    output_root: &str,
    template_pattern: &str,
    ctx: &StemExportContext,
    items: &[StemExportItem],
    policy: &SanitizerPolicy,
    symlinks: &[SymlinkRule],
) -> Result<BatchExportPlan, StemNamingError> {
    policy.validate()?;
    if items.len() > policy.max_stems_per_batch {
        return Err(StemNamingError::TooManyStems {
            count: items.len(),
            limit: policy.max_stems_per_batch,
        });
    }
    let clean_root = validate_output_root(output_root, policy.profile)?;
    let ast = parse_template(template_pattern)?;

    let mut seen_track_ids = BTreeSet::new();
    for item in items {
        if !seen_track_ids.insert(item.track_id) {
            return Err(StemNamingError::DuplicateTrackId(item.track_id));
        }
    }

    let raw_ext = policy.format.extension();
    let ext = if policy.enforce_lowercase_extension {
        raw_ext.to_ascii_lowercase()
    } else {
        raw_ext.to_string()
    };
    let ext_with_dot_bytes = ext.len() + 1;
    let ext_with_dot_chars = ext.chars().count() + 1;

    let mut used_exact = BTreeSet::new();
    let mut used_folded = BTreeSet::new();
    let mut resolved = Vec::with_capacity(items.len());
    let mut exact_collisions_resolved = 0usize;
    let mut case_collisions_resolved = 0usize;
    let mut total_normalized_items = 0usize;
    let mut blocked_count = 0usize;

    for item in items {
        let (rel_dir, mut steps, mut violations) =
            normalize_and_guard_relative_dir(&item.sub_dir_hint, policy, symlinks)?;

        let raw_stem = match &item.custom_filename_override {
            Some(ov) if !ov.trim().is_empty() => ov.clone(),
            _ => render_template(&ast, ctx, item)?,
        };

        let stem_res = sanitize_component(&raw_stem, policy)?;
        steps.extend(stem_res.steps);
        violations.extend(stem_res.violations);

        let max_stem_bytes = policy
            .max_component_bytes
            .saturating_sub(ext_with_dot_bytes);
        let max_stem_chars = policy
            .max_component_chars
            .saturating_sub(ext_with_dot_chars);
        let base_stem = if stem_res.sanitized.len() > max_stem_bytes
            || stem_res.sanitized.chars().count() > max_stem_chars
        {
            let truncated = truncate_utf8_respecting_limits(
                &stem_res.sanitized,
                max_stem_bytes,
                max_stem_chars,
            );
            let cleaned = truncated.trim_end_matches(['.', ' ', '_', '-']).to_string();
            let final_base = if cleaned.is_empty() {
                truncated
            } else {
                cleaned
            };
            violations.push(PathViolation {
                kind: PathViolationKind::ComponentTooLong,
                segment: stem_res.sanitized.clone(),
                detail_zh: "为文件扩展名预留空间后已安全截断文件名主干".to_string(),
            });
            steps.push(NormalizationStep {
                rule_code: "RESERVE_EXT_BUDGET".to_string(),
                before: stem_res.sanitized,
                after: final_base.clone(),
                detail_zh: "为扩展名预留长度预算并保持 UTF-8 字符完整".to_string(),
            });
            final_base
        } else {
            stem_res.sanitized
        };

        let mut chosen_stem = base_stem.clone();
        let mut collision_renamed = false;
        let mut attempt = 0usize;

        loop {
            let file_name = format!("{}.{}", chosen_stem, ext);
            let rel_path = if rel_dir.is_empty() {
                file_name.clone()
            } else {
                format!("{}/{}", rel_dir, file_name)
            };
            let folded_rel = fold_key_for_collision(&rel_path, policy.profile);
            let exact_hit = used_exact.contains(&rel_path);
            let case_hit = !exact_hit
                && policy.profile.is_case_insensitive_default()
                && used_folded.contains(&folded_rel);

            if !exact_hit && !case_hit {
                let full_path = join_root_and_relative(&clean_root, &rel_path);
                verify_inside_root(&clean_root, &full_path)?;
                if file_name.len() > policy.max_component_bytes {
                    return Err(StemNamingError::ComponentTooLong {
                        component: file_name,
                        len: chosen_stem.len() + ext_with_dot_bytes,
                        limit: policy.max_component_bytes,
                    });
                }
                if full_path.len() > policy.max_full_path_bytes {
                    return Err(StemNamingError::FullPathTooLong {
                        path: full_path.clone(),
                        len: full_path.len(),
                        limit: policy.max_full_path_bytes,
                    });
                }
                used_exact.insert(rel_path.clone());
                used_folded.insert(folded_rel);

                let decision = if !violations.is_empty() || !steps.is_empty() || collision_renamed {
                    GuardDecision::AllowedWithNormalization
                } else {
                    GuardDecision::Allowed
                };
                if decision == GuardDecision::AllowedWithNormalization {
                    total_normalized_items += 1;
                }
                if decision == GuardDecision::Blocked {
                    blocked_count += 1;
                }
                let fingerprint_hex = compute_item_fingerprint(
                    item.track_id,
                    &rel_path,
                    &full_path,
                    decision,
                    collision_renamed,
                );
                let utf8_byte_len = full_path.len();
                let char_len = full_path.chars().count();

                resolved.push(ResolvedStemPath {
                    track_id: item.track_id,
                    track_index: item.track_index,
                    relative_dir: rel_dir,
                    file_stem: chosen_stem,
                    extension: ext.clone(),
                    file_name,
                    relative_path: rel_path,
                    full_path,
                    utf8_byte_len,
                    char_len,
                    collision_renamed,
                    decision,
                    steps,
                    violations,
                    fingerprint_hex,
                });
                break;
            }

            if policy.collision_strategy == CollisionStrategy::RejectDuplicate {
                if exact_hit {
                    return Err(StemNamingError::DuplicateOutputPath(rel_path));
                }
                return Err(StemNamingError::CaseInsensitivePathCollision {
                    first: rel_path.clone(),
                    second: folded_rel,
                });
            }

            if exact_hit {
                exact_collisions_resolved += 1;
                violations.push(PathViolation {
                    kind: PathViolationKind::DuplicateExactName,
                    segment: file_name.clone(),
                    detail_zh: "检测到精确重名，已应用冲突去重后缀".to_string(),
                });
            } else {
                case_collisions_resolved += 1;
                violations.push(PathViolation {
                    kind: PathViolationKind::CaseInsensitiveCollision,
                    segment: file_name.clone(),
                    detail_zh: "检测到大小写不敏感重名，已应用冲突去重后缀".to_string(),
                });
            }

            let suffix = format_collision_suffix(
                policy.collision_strategy,
                attempt,
                item.track_id,
                policy.numeric_pad_width,
                policy.suffix_separator,
            )?;
            let budget_bytes = max_stem_bytes.saturating_sub(suffix.len());
            let budget_chars = max_stem_chars.saturating_sub(suffix.chars().count());
            let clipped_base =
                truncate_utf8_respecting_limits(&base_stem, budget_bytes, budget_chars);
            let next_stem = format!("{}{}", clipped_base, suffix);
            steps.push(NormalizationStep {
                rule_code: "RESOLVE_COLLISION".to_string(),
                before: chosen_stem,
                after: next_stem.clone(),
                detail_zh: "追加确定性后缀解决分轨导出重名冲突".to_string(),
            });
            chosen_stem = next_stem;
            collision_renamed = true;
            attempt += 1;
        }
    }

    let batch_fingerprint_hex = compute_batch_fingerprint(&clean_root, policy.profile, &resolved);

    Ok(BatchExportPlan {
        output_root: clean_root,
        policy_profile: policy.profile,
        items: resolved,
        exact_collisions_resolved,
        case_collisions_resolved,
        total_normalized_items,
        blocked_count,
        batch_fingerprint_hex,
    })
}

pub fn verify_batch_integrity(
    plan: &BatchExportPlan,
    policy: &SanitizerPolicy,
) -> Result<(), StemNamingError> {
    let mut exact = BTreeSet::new();
    let mut folded = BTreeSet::new();
    for item in &plan.items {
        verify_inside_root(&plan.output_root, &item.full_path)?;
        if !exact.insert(item.relative_path.clone()) {
            return Err(StemNamingError::DuplicateOutputPath(
                item.relative_path.clone(),
            ));
        }
        let fkey = fold_key_for_collision(&item.relative_path, policy.profile);
        if policy.profile.is_case_insensitive_default() && !folded.insert(fkey.clone()) {
            return Err(StemNamingError::CaseInsensitivePathCollision {
                first: item.relative_path.clone(),
                second: fkey,
            });
        }
        let computed_item_fp = compute_item_fingerprint(
            item.track_id,
            &item.relative_path,
            &item.full_path,
            item.decision,
            item.collision_renamed,
        );
        if item.fingerprint_hex != computed_item_fp {
            return Err(StemNamingError::FingerprintMismatch {
                want: computed_item_fp,
                actual: item.fingerprint_hex.clone(),
            });
        }
    }
    let computed_batch_fp =
        compute_batch_fingerprint(&plan.output_root, plan.policy_profile, &plan.items);
    if plan.batch_fingerprint_hex != computed_batch_fp {
        return Err(StemNamingError::FingerprintMismatch {
            want: computed_batch_fp,
            actual: plan.batch_fingerprint_hex.clone(),
        });
    }
    Ok(())
}

pub fn audit_export_batch(plan: &BatchExportPlan) -> PathGuardAuditReport {
    let mut allowed_count = 0usize;
    let mut normalized_count = 0usize;
    let mut blocked_count = 0usize;
    let mut unique_rel = BTreeSet::new();
    let mut unique_fold = BTreeSet::new();
    let mut max_comp = 0usize;
    let mut max_full = 0usize;
    let mut violation_counts = BTreeMap::new();

    for item in &plan.items {
        match item.decision {
            GuardDecision::Allowed => allowed_count += 1,
            GuardDecision::AllowedWithNormalization => normalized_count += 1,
            GuardDecision::Blocked => blocked_count += 1,
        }
        unique_rel.insert(item.relative_path.clone());
        unique_fold.insert(fold_key_for_collision(
            &item.relative_path,
            plan.policy_profile,
        ));
        if item.file_name.len() > max_comp {
            max_comp = item.file_name.len();
        }
        if item.full_path.len() > max_full {
            max_full = item.full_path.len();
        }
        for v in &item.violations {
            let entry = violation_counts
                .entry(v.kind.code().to_string())
                .or_insert(0usize);
            *entry += 1;
        }
    }

    let unique_relative_paths = unique_rel.len();
    let unique_folded_paths = unique_fold.len();
    let total_items = plan.items.len();
    let passed = blocked_count == 0
        && unique_relative_paths == total_items
        && (!plan.policy_profile.is_case_insensitive_default()
            || unique_folded_paths == total_items);

    let summary_zh = if passed {
        format!(
            "审计通过：共 {} 条分轨，{} 条直通，{} 条规范化，精确去重 {} 次，大小写去重 {} 次",
            total_items,
            allowed_count,
            normalized_count,
            plan.exact_collisions_resolved,
            plan.case_collisions_resolved
        )
    } else {
        format!(
            "审计未通过：共 {} 条分轨，阻断 {} 条，唯一相对路径 {} 条，唯一折叠路径 {} 条",
            total_items, blocked_count, unique_relative_paths, unique_folded_paths
        )
    };

    PathGuardAuditReport {
        total_items,
        allowed_count,
        normalized_count,
        blocked_count,
        unique_relative_paths,
        unique_folded_paths,
        max_component_bytes: max_comp,
        max_full_path_bytes: max_full,
        violation_counts,
        passed,
        summary_zh,
        fingerprint_hex: plan.batch_fingerprint_hex.clone(),
    }
}

#[cfg(test)]
mod tests;
