use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV1A_PRIME: u64 = 1_099_511_628_211;
const MANIFEST_HEADER: &str = "BUNDLE_MANIFEST_V1";
const MAX_COLLISION_SUFFIX_ATTEMPTS: u32 = 9_999;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundlePackError {
    EmptyIdentifier {
        field_name: String,
    },
    InvalidIdentifierCharacter {
        field_name: String,
        value: String,
    },
    EmptyPath {
        context: String,
    },
    PathEscapesRoot {
        raw_path: String,
    },
    InvalidRelativePath {
        raw_path: String,
    },
    IncompatiblePathRoots {
        base_path: String,
        target_path: String,
    },
    DuplicateAssetId {
        asset_id: String,
    },
    ArchivePathCollision {
        archive_path: String,
        first_asset_id: String,
        second_asset_id: String,
    },
    MissingRequiredAsset {
        asset_id: String,
        recorded_path: String,
    },
    SingleAssetSizeLimitExceeded {
        asset_id: String,
        actual_bytes: u64,
        limit_bytes: u64,
    },
    BundleBudgetExceeded {
        required_bytes: u64,
        budget_bytes: u64,
    },
    InvalidPolicyParameter {
        detail: String,
    },
    DuplicateRemapRuleId {
        rule_id: String,
    },
    EmptyRemapPrefix {
        rule_id: String,
    },
    AbsolutePathLeakDetected {
        asset_id: String,
        leaked_path: String,
    },
    InvalidManifestFormat {
        line_number: usize,
        detail: String,
    },
    UnsupportedManifestVersion {
        version: String,
    },
    ManifestChecksumMismatch {
        recorded: u64,
        computed: u64,
    },
    UnknownAssetInRepairChoice {
        asset_id: String,
    },
}

impl fmt::Display for BundlePackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field_name } => {
                write!(f, "标识字段“{}”不能为空白", field_name)
            }
            Self::InvalidIdentifierCharacter { field_name, value } => {
                write!(
                    f,
                    "标识字段“{}”包含非法控制字符或分隔符：{}",
                    field_name, value
                )
            }
            Self::EmptyPath { context } => {
                write!(f, "{}中的路径不能为空", context)
            }
            Self::PathEscapesRoot { raw_path } => {
                write!(f, "路径越界逃逸出工程根目录：{}", raw_path)
            }
            Self::InvalidRelativePath { raw_path } => {
                write!(f, "要求相对路径，但收到绝对路径或无效路径：{}", raw_path)
            }
            Self::IncompatiblePathRoots {
                base_path,
                target_path,
            } => {
                write!(
                    f,
                    "基准路径“{}”与目标路径“{}”根域不一致，无法计算相对路径",
                    base_path, target_path
                )
            }
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "工程素材标识重复：{}", asset_id)
            }
            Self::ArchivePathCollision {
                archive_path,
                first_asset_id,
                second_asset_id,
            } => {
                write!(
                    f,
                    "归档目标路径冲突“{}”，涉及素材 {} 与 {}",
                    archive_path, first_asset_id, second_asset_id
                )
            }
            Self::MissingRequiredAsset {
                asset_id,
                recorded_path,
            } => {
                write!(
                    f,
                    "严格打包模式下存在缺失素材 {}（原路径：{}）",
                    asset_id, recorded_path
                )
            }
            Self::SingleAssetSizeLimitExceeded {
                asset_id,
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "素材 {} 体积 {} 字节超出单文件上限 {} 字节",
                    asset_id, actual_bytes, limit_bytes
                )
            }
            Self::BundleBudgetExceeded {
                required_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "归档包总体积 {} 字节超出配额上限 {} 字节",
                    required_bytes, budget_bytes
                )
            }
            Self::InvalidPolicyParameter { detail } => {
                write!(f, "打包或修复策略参数无效：{}", detail)
            }
            Self::DuplicateRemapRuleId { rule_id } => {
                write!(f, "路径重映射规则标识重复：{}", rule_id)
            }
            Self::EmptyRemapPrefix { rule_id } => {
                write!(f, "路径重映射规则 {} 的源前缀或目标前缀为空", rule_id)
            }
            Self::AbsolutePathLeakDetected {
                asset_id,
                leaked_path,
            } => {
                write!(
                    f,
                    "自包含归档禁止残留绝对路径，素材 {} 仍指向：{}",
                    asset_id, leaked_path
                )
            }
            Self::InvalidManifestFormat {
                line_number,
                detail,
            } => {
                write!(f, "清单第 {} 行格式无效：{}", line_number, detail)
            }
            Self::UnsupportedManifestVersion { version } => {
                write!(f, "不支持的归档清单版本头：{}", version)
            }
            Self::ManifestChecksumMismatch { recorded, computed } => {
                write!(
                    f,
                    "归档清单校验和不匹配：记录值 {:016x}，实际计算 {:016x}",
                    recorded, computed
                )
            }
            Self::UnknownAssetInRepairChoice { asset_id } => {
                write!(f, "人工修复决策引用了未知的素材标识：{}", asset_id)
            }
        }
    }
}

impl std::error::Error for BundlePackError {}

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn fnv1a_64_str(text: &str) -> u64 {
    fnv1a_64_bytes(text.as_bytes())
}

fn validate_identifier(field_name: &str, raw: &str) -> Result<String, BundlePackError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BundlePackError::EmptyIdentifier {
            field_name: field_name.to_string(),
        });
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c == '|' || c == '\t' || c == '\n' || c == '\r')
    {
        return Err(BundlePackError::InvalidIdentifierCharacter {
            field_name: field_name.to_string(),
            value: raw.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(String);

impl AssetId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, BundlePackError> {
        Ok(Self(validate_identifier("素材标识", raw.as_ref())?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, BundlePackError> {
        Ok(Self(validate_identifier("工程标识", raw.as_ref())?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BundleId(String);

impl BundleId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, BundlePackError> {
        Ok(Self(validate_identifier("归档包标识", raw.as_ref())?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathRootKind {
    Relative,
    PosixAbsolute,
    WindowsDrive(char),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct VirtualPath {
    root: PathRootKind,
    segments: Vec<String>,
}

impl VirtualPath {
    pub fn parse(raw: &str) -> Result<Self, BundlePackError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BundlePackError::EmptyPath {
                context: "路径解析".to_string(),
            });
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err(BundlePackError::InvalidIdentifierCharacter {
                field_name: "路径".to_string(),
                value: raw.to_string(),
            });
        }
        let unified = trimmed.replace('\\', "/");
        let (root, remainder) = extract_path_root(&unified);
        let mut stack: Vec<String> = Vec::new();
        for part in remainder.split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if let Some(last) = stack.last() {
                    if last != ".." {
                        stack.pop();
                    } else if root == PathRootKind::Relative {
                        return Err(BundlePackError::PathEscapesRoot {
                            raw_path: raw.to_string(),
                        });
                    }
                } else {
                    match root {
                        PathRootKind::Relative => {
                            return Err(BundlePackError::PathEscapesRoot {
                                raw_path: raw.to_string(),
                            });
                        }
                        PathRootKind::PosixAbsolute | PathRootKind::WindowsDrive(_) => {}
                    }
                }
            } else {
                stack.push(part.to_string());
            }
        }
        Ok(Self {
            root,
            segments: stack,
        })
    }

    pub fn parse_relative(raw: &str) -> Result<Self, BundlePackError> {
        let parsed = Self::parse(raw)?;
        if parsed.is_absolute() || parsed.segments.is_empty() {
            return Err(BundlePackError::InvalidRelativePath {
                raw_path: raw.to_string(),
            });
        }
        Ok(parsed)
    }

    pub fn root(&self) -> PathRootKind {
        self.root
    }

    pub fn is_absolute(&self) -> bool {
        !matches!(self.root, PathRootKind::Relative)
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    pub fn file_name(&self) -> Option<&str> {
        self.segments.last().map(String::as_str)
    }

    pub fn extension_lower(&self) -> Option<String> {
        let name = self.file_name()?;
        let dot_pos = name.rfind('.')?;
        if dot_pos == 0 || dot_pos + 1 >= name.len() {
            return None;
        }
        Some(name[dot_pos + 1..].to_ascii_lowercase())
    }

    pub fn file_stem(&self) -> Option<&str> {
        let name = self.file_name()?;
        match name.rfind('.') {
            Some(dot_pos) if dot_pos > 0 => Some(&name[..dot_pos]),
            _ => Some(name),
        }
    }

    pub fn parent(&self) -> Option<Self> {
        if self.segments.is_empty() {
            return None;
        }
        let mut parent_segments = self.segments.clone();
        parent_segments.pop();
        Some(Self {
            root: self.root,
            segments: parent_segments,
        })
    }

    pub fn join(&self, child: &Self) -> Result<Self, BundlePackError> {
        if child.is_absolute() {
            return Err(BundlePackError::InvalidRelativePath {
                raw_path: child.to_portable_string(),
            });
        }
        let mut combined = self.segments.clone();
        combined.extend(child.segments.iter().cloned());
        Ok(Self {
            root: self.root,
            segments: combined,
        })
    }

    pub fn join_segment(&self, segment: &str) -> Result<Self, BundlePackError> {
        let child = Self::parse_relative(segment)?;
        self.join(&child)
    }

    pub fn to_portable_string(&self) -> String {
        match self.root {
            PathRootKind::Relative => {
                if self.segments.is_empty() {
                    ".".to_string()
                } else {
                    self.segments.join("/")
                }
            }
            PathRootKind::PosixAbsolute => {
                if self.segments.is_empty() {
                    "/".to_string()
                } else {
                    format!("/{}", self.segments.join("/"))
                }
            }
            PathRootKind::WindowsDrive(drive) => {
                if self.segments.is_empty() {
                    format!("{}:/", drive)
                } else {
                    format!("{}:/{}", drive, self.segments.join("/"))
                }
            }
        }
    }

    pub fn to_windows_string(&self) -> String {
        match self.root {
            PathRootKind::Relative => {
                if self.segments.is_empty() {
                    ".".to_string()
                } else {
                    self.segments.join("\\")
                }
            }
            PathRootKind::PosixAbsolute => {
                if self.segments.is_empty() {
                    "\\".to_string()
                } else {
                    format!("\\{}", self.segments.join("\\"))
                }
            }
            PathRootKind::WindowsDrive(drive) => {
                if self.segments.is_empty() {
                    format!("{}:\\", drive)
                } else {
                    format!("{}:\\{}", drive, self.segments.join("\\"))
                }
            }
        }
    }

    pub fn starts_with_path(&self, prefix: &Self, case_insensitive: bool) -> bool {
        if !roots_equal(self.root, prefix.root, case_insensitive) {
            return false;
        }
        if prefix.segments.len() > self.segments.len() {
            return false;
        }
        prefix
            .segments
            .iter()
            .zip(self.segments.iter())
            .all(|(a, b)| segments_equal(a, b, case_insensitive))
    }

    pub fn strip_prefix_path(&self, prefix: &Self, case_insensitive: bool) -> Option<Self> {
        if !self.starts_with_path(prefix, case_insensitive) {
            return None;
        }
        Some(Self {
            root: PathRootKind::Relative,
            segments: self.segments[prefix.segments.len()..].to_vec(),
        })
    }

    pub fn relative_to(
        &self,
        base_dir: &Self,
        case_insensitive: bool,
    ) -> Result<String, BundlePackError> {
        if !roots_equal(self.root, base_dir.root, case_insensitive) {
            return Err(BundlePackError::IncompatiblePathRoots {
                base_path: base_dir.to_portable_string(),
                target_path: self.to_portable_string(),
            });
        }
        let mut common = 0usize;
        let max_common = self.segments.len().min(base_dir.segments.len());
        while common < max_common
            && segments_equal(
                &self.segments[common],
                &base_dir.segments[common],
                case_insensitive,
            )
        {
            common += 1;
        }
        let mut parts: Vec<String> = Vec::new();
        for _ in common..base_dir.segments.len() {
            parts.push("..".to_string());
        }
        for seg in &self.segments[common..] {
            parts.push(seg.clone());
        }
        if parts.is_empty() {
            Ok(".".to_string())
        } else {
            Ok(parts.join("/"))
        }
    }

    pub fn resolve_against(&self, base_dir: &Self) -> Result<Self, BundlePackError> {
        if self.is_absolute() {
            return Ok(self.clone());
        }
        base_dir.join(self)
    }

    pub fn canonical_lookup_key(&self, case_insensitive: bool) -> String {
        let text = self.to_portable_string();
        if case_insensitive {
            text.to_ascii_lowercase()
        } else {
            text
        }
    }

    pub fn suffix_segments_match_count(&self, other: &Self, case_insensitive: bool) -> usize {
        let mut count = 0usize;
        let mut left = self.segments.iter().rev();
        let mut right = other.segments.iter().rev();
        while let (Some(a), Some(b)) = (left.next(), right.next()) {
            if segments_equal(a, b, case_insensitive) {
                count += 1;
            } else {
                break;
            }
        }
        count
    }
}

fn extract_path_root(unified: &str) -> (PathRootKind, &str) {
    let bytes = unified.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        let rest = &unified[2..];
        let trimmed_rest = rest.trim_start_matches('/');
        return (PathRootKind::WindowsDrive(drive), trimmed_rest);
    }
    if let Some(rest) = unified.strip_prefix('/') {
        return (PathRootKind::PosixAbsolute, rest.trim_start_matches('/'));
    }
    (PathRootKind::Relative, unified)
}

fn roots_equal(left: PathRootKind, right: PathRootKind, case_insensitive: bool) -> bool {
    match (left, right) {
        (PathRootKind::Relative, PathRootKind::Relative) => true,
        (PathRootKind::PosixAbsolute, PathRootKind::PosixAbsolute) => true,
        (PathRootKind::WindowsDrive(a), PathRootKind::WindowsDrive(b)) => {
            if case_insensitive {
                a.eq_ignore_ascii_case(&b)
            } else {
                a == b
            }
        }
        _ => false,
    }
}

fn segments_equal(left: &str, right: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetCategory {
    AudioClip,
    ImpulseResponse,
    SampleLibrary,
    MidiFile,
    VideoReference,
    PluginPreset,
    ScoreSheet,
    AutomationCurve,
    ProjectMetadata,
    Other,
}

impl AssetCategory {
    pub fn bundle_subdir(self) -> &'static str {
        match self {
            Self::AudioClip => "audio",
            Self::ImpulseResponse => "impulse_responses",
            Self::SampleLibrary => "samples",
            Self::MidiFile => "midi",
            Self::VideoReference => "video",
            Self::PluginPreset => "presets",
            Self::ScoreSheet => "scores",
            Self::AutomationCurve => "automation",
            Self::ProjectMetadata => "metadata",
            Self::Other => "misc",
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::AudioClip => "AUDIO_CLIP",
            Self::ImpulseResponse => "IMPULSE_RESPONSE",
            Self::SampleLibrary => "SAMPLE_LIBRARY",
            Self::MidiFile => "MIDI_FILE",
            Self::VideoReference => "VIDEO_REFERENCE",
            Self::PluginPreset => "PLUGIN_PRESET",
            Self::ScoreSheet => "SCORE_SHEET",
            Self::AutomationCurve => "AUTOMATION_CURVE",
            Self::ProjectMetadata => "PROJECT_METADATA",
            Self::Other => "OTHER",
        }
    }

    pub fn parse_code_name(raw: &str) -> Option<Self> {
        match raw {
            "AUDIO_CLIP" => Some(Self::AudioClip),
            "IMPULSE_RESPONSE" => Some(Self::ImpulseResponse),
            "SAMPLE_LIBRARY" => Some(Self::SampleLibrary),
            "MIDI_FILE" => Some(Self::MidiFile),
            "VIDEO_REFERENCE" => Some(Self::VideoReference),
            "PLUGIN_PRESET" => Some(Self::PluginPreset),
            "SCORE_SHEET" => Some(Self::ScoreSheet),
            "AUTOMATION_CURVE" => Some(Self::AutomationCurve),
            "PROJECT_METADATA" => Some(Self::ProjectMetadata),
            "OTHER" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioClip => "音频片段",
            Self::ImpulseResponse => "脉冲响应",
            Self::SampleLibrary => "采样音源",
            Self::MidiFile => "MIDI 乐段",
            Self::VideoReference => "参考视频",
            Self::PluginPreset => "插件预设",
            Self::ScoreSheet => "总谱乐谱",
            Self::AutomationCurve => "自动化曲线",
            Self::ProjectMetadata => "工程元数据",
            Self::Other => "其他素材",
        }
    }

    pub fn infer_from_extension(ext_lower: &str) -> Self {
        match ext_lower {
            "wav" | "flac" | "aif" | "aiff" | "mp3" | "ogg" | "opus" | "caf" => Self::AudioClip,
            "ir" | "sdir" => Self::ImpulseResponse,
            "sfz" | "sf2" | "nki" | "exs" => Self::SampleLibrary,
            "mid" | "midi" | "smf" => Self::MidiFile,
            "mp4" | "mov" | "mkv" | "webm" => Self::VideoReference,
            "fxp" | "fxb" | "vstpreset" | "aupreset" | "clap-preset" => Self::PluginPreset,
            "musicxml" | "mxl" | "mei" => Self::ScoreSheet,
            "auto" | "curve" => Self::AutomationCurve,
            "json" | "toml" | "xml" => Self::ProjectMetadata,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceOrigin {
    ProjectInternal,
    ExternalLocal,
    SharedLibrary,
    RemovableMedia,
    NetworkShare,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetMetadata {
    pub byte_size: u64,
    pub content_hash_fnv1a: u64,
    pub duration_ms: Option<u64>,
    pub sample_rate_hz: Option<u32>,
    pub channel_count: Option<u16>,
    pub modified_epoch_secs: u64,
}

impl AssetMetadata {
    pub fn matches_audio_signature(&self, other: &Self) -> bool {
        match (
            self.duration_ms,
            other.duration_ms,
            self.sample_rate_hz,
            other.sample_rate_hz,
            self.channel_count,
            other.channel_count,
        ) {
            (Some(d1), Some(d2), Some(sr1), Some(sr2), Some(c1), Some(c2)) => {
                d1.abs_diff(d2) <= 20 && sr1 == sr2 && c1 == c2
            }
            (Some(d1), Some(d2), Some(sr1), Some(sr2), _, _) => d1.abs_diff(d2) <= 20 && sr1 == sr2,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAssetRef {
    pub asset_id: AssetId,
    pub track_name: String,
    pub display_name: String,
    pub category: AssetCategory,
    pub origin: ReferenceOrigin,
    pub stored_path: VirtualPath,
    pub is_used_in_arrangement: bool,
    pub is_frozen_render: bool,
    pub is_locked_external: bool,
    pub metadata: AssetMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableSourceFile {
    pub canonical_path: VirtualPath,
    pub metadata: AssetMetadata,
    pub readable: bool,
    pub volume_online: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackScopeMode {
    AllReferenced,
    UsedInArrangementOnly,
    ExternalOnly,
    SelfContainedArchive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeduplicationStrategy {
    Disabled,
    ByContentHash,
    ByContentHashAndSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameCollisionStrategy {
    AppendNumericSuffix,
    AppendHashPrefix,
    PreserveSubtree,
    RejectCollision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingAssetPackPolicy {
    FailFast,
    RecordPlaceholderAndContinue,
    SkipMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundlePackConfig {
    pub project_root: VirtualPath,
    pub bundle_root_name: String,
    pub scope_mode: PackScopeMode,
    pub deduplication: DeduplicationStrategy,
    pub collision_strategy: NameCollisionStrategy,
    pub missing_policy: MissingAssetPackPolicy,
    pub include_frozen_renders: bool,
    pub case_insensitive_fs: bool,
    pub max_total_bytes: Option<u64>,
    pub max_single_asset_bytes: Option<u64>,
    pub flatten_category_dirs: bool,
    pub strip_absolute_origin_in_manifest: bool,
}

impl BundlePackConfig {
    pub fn portable_archive_preset(
        project_root: VirtualPath,
        bundle_root_name: impl AsRef<str>,
    ) -> Result<Self, BundlePackError> {
        let name = validate_identifier("归档包目录名", bundle_root_name.as_ref())?;
        Ok(Self {
            project_root,
            bundle_root_name: name,
            scope_mode: PackScopeMode::SelfContainedArchive,
            deduplication: DeduplicationStrategy::ByContentHashAndSize,
            collision_strategy: NameCollisionStrategy::AppendHashPrefix,
            missing_policy: MissingAssetPackPolicy::FailFast,
            include_frozen_renders: true,
            case_insensitive_fs: true,
            max_total_bytes: None,
            max_single_asset_bytes: None,
            flatten_category_dirs: false,
            strip_absolute_origin_in_manifest: true,
        })
    }

    pub fn studio_handoff_preset(
        project_root: VirtualPath,
        bundle_root_name: impl AsRef<str>,
    ) -> Result<Self, BundlePackError> {
        let name = validate_identifier("归档包目录名", bundle_root_name.as_ref())?;
        Ok(Self {
            project_root,
            bundle_root_name: name,
            scope_mode: PackScopeMode::UsedInArrangementOnly,
            deduplication: DeduplicationStrategy::ByContentHashAndSize,
            collision_strategy: NameCollisionStrategy::AppendNumericSuffix,
            missing_policy: MissingAssetPackPolicy::RecordPlaceholderAndContinue,
            include_frozen_renders: true,
            case_insensitive_fs: true,
            max_total_bytes: Some(4 * 1024 * 1024 * 1024),
            max_single_asset_bytes: Some(1024 * 1024 * 1024),
            flatten_category_dirs: false,
            strip_absolute_origin_in_manifest: true,
        })
    }

    pub fn lightweight_collab_preset(
        project_root: VirtualPath,
        bundle_root_name: impl AsRef<str>,
    ) -> Result<Self, BundlePackError> {
        let name = validate_identifier("归档包目录名", bundle_root_name.as_ref())?;
        Ok(Self {
            project_root,
            bundle_root_name: name,
            scope_mode: PackScopeMode::ExternalOnly,
            deduplication: DeduplicationStrategy::ByContentHash,
            collision_strategy: NameCollisionStrategy::PreserveSubtree,
            missing_policy: MissingAssetPackPolicy::RecordPlaceholderAndContinue,
            include_frozen_renders: false,
            case_insensitive_fs: true,
            max_total_bytes: Some(512 * 1024 * 1024),
            max_single_asset_bytes: Some(128 * 1024 * 1024),
            flatten_category_dirs: false,
            strip_absolute_origin_in_manifest: false,
        })
    }

    pub fn validate(&self) -> Result<(), BundlePackError> {
        let _ = validate_identifier("归档包目录名", &self.bundle_root_name)?;
        if !self.project_root.is_absolute() {
            return Err(BundlePackError::InvalidPolicyParameter {
                detail: "工程根目录必须为绝对路径".to_string(),
            });
        }
        if let Some(0) = self.max_total_bytes {
            return Err(BundlePackError::InvalidPolicyParameter {
                detail: "归档包总体积上限不能为 0 字节".to_string(),
            });
        }
        if let Some(0) = self.max_single_asset_bytes {
            return Err(BundlePackError::InvalidPolicyParameter {
                detail: "单素材体积上限不能为 0 字节".to_string(),
            });
        }
        if let (Some(total), Some(single)) = (self.max_total_bytes, self.max_single_asset_bytes) {
            if single > total {
                return Err(BundlePackError::InvalidPolicyParameter {
                    detail: "单素材体积上限不能大于归档包总体积上限".to_string(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissingReason {
    FileNotFound,
    VolumeOffline,
    PermissionDenied,
    HashMismatch,
    PathEscapedRoot,
    CrossPlatformSeparatorBroken,
}

impl MissingReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FileNotFound => "文件不存在",
            Self::VolumeOffline => "存储卷离线",
            Self::PermissionDenied => "无读取权限",
            Self::HashMismatch => "内容哈希不匹配",
            Self::PathEscapedRoot => "路径越界逃逸",
            Self::CrossPlatformSeparatorBroken => "跨平台路径分隔异常",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAssetRecord {
    pub asset_id: AssetId,
    pub recorded_path: VirtualPath,
    pub category: AssetCategory,
    pub recorded_size: u64,
    pub recorded_hash_fnv1a: u64,
    pub recorded_duration_ms: Option<u64>,
    pub recorded_sample_rate_hz: Option<u32>,
    pub recorded_channel_count: Option<u16>,
    pub reason: MissingReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackEntryDisposition {
    Copied,
    DeduplicatedAlias { primary_archive_path: VirtualPath },
    KeptExternal,
    SkippedUnused,
    MissingPlaceholder,
}

impl PackEntryDisposition {
    pub fn code_name(&self) -> &'static str {
        match self {
            Self::Copied => "COPIED",
            Self::DeduplicatedAlias { .. } => "DEDUP_ALIAS",
            Self::KeptExternal => "KEPT_EXTERNAL",
            Self::SkippedUnused => "SKIPPED_UNUSED",
            Self::MissingPlaceholder => "MISSING_PLACEHOLDER",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemappedAssetEntry {
    pub asset_id: AssetId,
    pub category: AssetCategory,
    pub original_path: VirtualPath,
    pub remapped_relative_path: Option<VirtualPath>,
    pub disposition: PackEntryDisposition,
    pub byte_size: u64,
    pub content_hash_fnv1a: u64,
    pub collision_renamed: bool,
    pub dedup_saved_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveBlobRecord {
    pub archive_relative_path: VirtualPath,
    pub source_canonical_path: VirtualPath,
    pub byte_size: u64,
    pub content_hash_fnv1a: u64,
    pub ref_count: usize,
    pub referencing_assets: Vec<AssetId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundlePackPlan {
    pub bundle_id: BundleId,
    pub project_id: ProjectId,
    pub bundle_root_name: String,
    pub project_root: VirtualPath,
    pub entries: Vec<RemappedAssetEntry>,
    pub archive_blobs: BTreeMap<String, ArchiveBlobRecord>,
    pub missing_assets: Vec<MissingAssetRecord>,
    pub skipped_assets: Vec<AssetId>,
    pub total_source_bytes: u64,
    pub total_archived_bytes: u64,
    pub dedup_saved_bytes: u64,
    pub collision_rename_count: usize,
    pub strip_absolute_origin_in_manifest: bool,
    pub manifest_checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRemapRule {
    pub rule_id: String,
    pub source_prefix: VirtualPath,
    pub target_prefix: VirtualPath,
    pub priority: u16,
    pub case_insensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossPlatformPathRemapper {
    rules: Vec<PathRemapRule>,
}

impl CrossPlatformPathRemapper {
    pub fn new(rules: Vec<PathRemapRule>) -> Result<Self, BundlePackError> {
        let mut seen_ids: BTreeSet<String> = BTreeSet::new();
        for rule in &rules {
            let trimmed_id = validate_identifier("重映射规则标识", &rule.rule_id)?;
            if !seen_ids.insert(trimmed_id) {
                return Err(BundlePackError::DuplicateRemapRuleId {
                    rule_id: rule.rule_id.clone(),
                });
            }
            if rule.source_prefix.segments().is_empty()
                && rule.source_prefix.root() == PathRootKind::Relative
            {
                return Err(BundlePackError::EmptyRemapPrefix {
                    rule_id: rule.rule_id.clone(),
                });
            }
            if rule.target_prefix.segments().is_empty()
                && rule.target_prefix.root() == PathRootKind::Relative
            {
                return Err(BundlePackError::EmptyRemapPrefix {
                    rule_id: rule.rule_id.clone(),
                });
            }
        }
        let mut sorted = rules;
        sorted.sort_by(|a, b| {
            b.source_prefix
                .depth()
                .cmp(&a.source_prefix.depth())
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });
        Ok(Self { rules: sorted })
    }

    pub fn rules(&self) -> &[PathRemapRule] {
        &self.rules
    }

    pub fn remap_path(
        &self,
        path: &VirtualPath,
    ) -> Result<(VirtualPath, Option<String>), BundlePackError> {
        for rule in &self.rules {
            if let Some(tail) = path.strip_prefix_path(&rule.source_prefix, rule.case_insensitive) {
                let remapped = rule.target_prefix.join(&tail)?;
                return Ok((remapped, Some(rule.rule_id.clone())));
            }
        }
        Ok((path.clone(), None))
    }

    pub fn remap_project_assets(
        &self,
        assets: &[ProjectAssetRef],
    ) -> Result<(Vec<ProjectAssetRef>, RemapDiffReport), BundlePackError> {
        let mut updated = Vec::with_capacity(assets.len());
        let mut entries = Vec::with_capacity(assets.len());
        let mut remapped_count = 0usize;
        let mut unchanged_count = 0usize;
        for asset in assets {
            let (new_path, applied_rule_id) = self.remap_path(&asset.stored_path)?;
            let changed = new_path != asset.stored_path;
            if changed {
                remapped_count += 1;
            } else {
                unchanged_count += 1;
            }
            entries.push(RemapDiffEntry {
                asset_id: asset.asset_id.clone(),
                before_path: asset.stored_path.clone(),
                after_path: new_path.clone(),
                applied_rule_id,
                changed,
            });
            let mut cloned = asset.clone();
            cloned.stored_path = new_path;
            updated.push(cloned);
        }
        Ok((
            updated,
            RemapDiffReport {
                remapped_count,
                unchanged_count,
                entries,
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemapDiffEntry {
    pub asset_id: AssetId,
    pub before_path: VirtualPath,
    pub after_path: VirtualPath,
    pub applied_rule_id: Option<String>,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemapDiffReport {
    pub remapped_count: usize,
    pub unchanged_count: usize,
    pub entries: Vec<RemapDiffEntry>,
}

pub fn build_bundle_pack_plan(
    bundle_id: BundleId,
    project_id: ProjectId,
    assets: &[ProjectAssetRef],
    available_files: &[AvailableSourceFile],
    config: &BundlePackConfig,
) -> Result<BundlePackPlan, BundlePackError> {
    config.validate()?;

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for asset in assets {
        if !seen_ids.insert(asset.asset_id.as_str().to_string()) {
            return Err(BundlePackError::DuplicateAssetId {
                asset_id: asset.asset_id.as_str().to_string(),
            });
        }
    }

    let mut file_index: BTreeMap<String, &AvailableSourceFile> = BTreeMap::new();
    for file in available_files {
        file_index.insert(
            file.canonical_path
                .canonical_lookup_key(config.case_insensitive_fs),
            file,
        );
    }

    let mut sorted_assets: Vec<&ProjectAssetRef> = assets.iter().collect();
    sorted_assets.sort_by(|a, b| a.asset_id.cmp(&b.asset_id));

    let mut entries: Vec<RemappedAssetEntry> = Vec::with_capacity(sorted_assets.len());
    let mut archive_blobs: BTreeMap<String, ArchiveBlobRecord> = BTreeMap::new();
    let mut missing_assets: Vec<MissingAssetRecord> = Vec::new();
    let mut skipped_assets: Vec<AssetId> = Vec::new();
    let mut dedup_key_to_archive: BTreeMap<(u64, u64), VirtualPath> = BTreeMap::new();
    let mut archive_path_owner: BTreeMap<String, AssetId> = BTreeMap::new();

    let mut total_source_bytes = 0u64;
    let mut total_archived_bytes = 0u64;
    let mut dedup_saved_bytes = 0u64;
    let mut collision_rename_count = 0usize;

    for asset in sorted_assets {
        if !should_include_asset(asset, config) {
            skipped_assets.push(asset.asset_id.clone());
            entries.push(RemappedAssetEntry {
                asset_id: asset.asset_id.clone(),
                category: asset.category,
                original_path: asset.stored_path.clone(),
                remapped_relative_path: None,
                disposition: PackEntryDisposition::SkippedUnused,
                byte_size: asset.metadata.byte_size,
                content_hash_fnv1a: asset.metadata.content_hash_fnv1a,
                collision_renamed: false,
                dedup_saved_bytes: 0,
            });
            continue;
        }

        if asset.is_locked_external && config.scope_mode != PackScopeMode::SelfContainedArchive {
            entries.push(RemappedAssetEntry {
                asset_id: asset.asset_id.clone(),
                category: asset.category,
                original_path: asset.stored_path.clone(),
                remapped_relative_path: None,
                disposition: PackEntryDisposition::KeptExternal,
                byte_size: asset.metadata.byte_size,
                content_hash_fnv1a: asset.metadata.content_hash_fnv1a,
                collision_renamed: false,
                dedup_saved_bytes: 0,
            });
            continue;
        }

        let resolved_source_path = asset.stored_path.resolve_against(&config.project_root)?;
        let lookup_key = resolved_source_path.canonical_lookup_key(config.case_insensitive_fs);

        let found_file = match file_index.get(&lookup_key) {
            Some(file) if !file.volume_online => {
                handle_missing_asset(
                    asset,
                    MissingReason::VolumeOffline,
                    config.missing_policy,
                    &mut missing_assets,
                    &mut entries,
                )?;
                continue;
            }
            Some(file) if !file.readable => {
                handle_missing_asset(
                    asset,
                    MissingReason::PermissionDenied,
                    config.missing_policy,
                    &mut missing_assets,
                    &mut entries,
                )?;
                continue;
            }
            Some(file) => *file,
            None => {
                handle_missing_asset(
                    asset,
                    MissingReason::FileNotFound,
                    config.missing_policy,
                    &mut missing_assets,
                    &mut entries,
                )?;
                continue;
            }
        };

        let actual_size = found_file.metadata.byte_size;
        let actual_hash = found_file.metadata.content_hash_fnv1a;

        if let Some(limit) = config.max_single_asset_bytes {
            if actual_size > limit {
                return Err(BundlePackError::SingleAssetSizeLimitExceeded {
                    asset_id: asset.asset_id.as_str().to_string(),
                    actual_bytes: actual_size,
                    limit_bytes: limit,
                });
            }
        }

        total_source_bytes = total_source_bytes.saturating_add(actual_size);

        let dedup_key = match config.deduplication {
            DeduplicationStrategy::Disabled => None,
            DeduplicationStrategy::ByContentHash => Some((actual_hash, 0u64)),
            DeduplicationStrategy::ByContentHashAndSize => Some((actual_hash, actual_size)),
        };

        if let Some(key) = dedup_key {
            if let Some(existing_archive_path) = dedup_key_to_archive.get(&key).cloned() {
                let blob_key = existing_archive_path.to_portable_string();
                if let Some(blob) = archive_blobs.get_mut(&blob_key) {
                    blob.ref_count += 1;
                    blob.referencing_assets.push(asset.asset_id.clone());
                }
                dedup_saved_bytes = dedup_saved_bytes.saturating_add(actual_size);
                entries.push(RemappedAssetEntry {
                    asset_id: asset.asset_id.clone(),
                    category: asset.category,
                    original_path: asset.stored_path.clone(),
                    remapped_relative_path: Some(existing_archive_path.clone()),
                    disposition: PackEntryDisposition::DeduplicatedAlias {
                        primary_archive_path: existing_archive_path,
                    },
                    byte_size: actual_size,
                    content_hash_fnv1a: actual_hash,
                    collision_renamed: false,
                    dedup_saved_bytes: actual_size,
                });
                continue;
            }
        }

        let (archive_rel_path, collision_renamed) = allocate_archive_path(
            asset,
            &resolved_source_path,
            actual_hash,
            config,
            &archive_path_owner,
        )?;
        if collision_renamed {
            collision_rename_count += 1;
        }

        let next_total_archived = total_archived_bytes.saturating_add(actual_size);
        if let Some(budget) = config.max_total_bytes {
            if next_total_archived > budget {
                return Err(BundlePackError::BundleBudgetExceeded {
                    required_bytes: next_total_archived,
                    budget_bytes: budget,
                });
            }
        }
        total_archived_bytes = next_total_archived;

        let archive_key = archive_rel_path.to_portable_string();
        let owner_key = archive_rel_path.canonical_lookup_key(config.case_insensitive_fs);
        archive_path_owner.insert(owner_key, asset.asset_id.clone());

        if let Some(key) = dedup_key {
            dedup_key_to_archive.insert(key, archive_rel_path.clone());
        }

        archive_blobs.insert(
            archive_key,
            ArchiveBlobRecord {
                archive_relative_path: archive_rel_path.clone(),
                source_canonical_path: found_file.canonical_path.clone(),
                byte_size: actual_size,
                content_hash_fnv1a: actual_hash,
                ref_count: 1,
                referencing_assets: vec![asset.asset_id.clone()],
            },
        );

        entries.push(RemappedAssetEntry {
            asset_id: asset.asset_id.clone(),
            category: asset.category,
            original_path: asset.stored_path.clone(),
            remapped_relative_path: Some(archive_rel_path),
            disposition: PackEntryDisposition::Copied,
            byte_size: actual_size,
            content_hash_fnv1a: actual_hash,
            collision_renamed,
            dedup_saved_bytes: 0,
        });
    }

    if config.scope_mode == PackScopeMode::SelfContainedArchive {
        for entry in &entries {
            if let Some(rel) = &entry.remapped_relative_path {
                if rel.is_absolute() {
                    return Err(BundlePackError::AbsolutePathLeakDetected {
                        asset_id: entry.asset_id.as_str().to_string(),
                        leaked_path: rel.to_portable_string(),
                    });
                }
            }
        }
    }

    let mut plan = BundlePackPlan {
        bundle_id,
        project_id,
        bundle_root_name: config.bundle_root_name.clone(),
        project_root: config.project_root.clone(),
        entries,
        archive_blobs,
        missing_assets,
        skipped_assets,
        total_source_bytes,
        total_archived_bytes,
        dedup_saved_bytes,
        collision_rename_count,
        strip_absolute_origin_in_manifest: config.strip_absolute_origin_in_manifest,
        manifest_checksum_fnv1a: 0,
    };
    plan.manifest_checksum_fnv1a = compute_plan_checksum(&plan);
    Ok(plan)
}

fn should_include_asset(asset: &ProjectAssetRef, config: &BundlePackConfig) -> bool {
    if asset.is_frozen_render && !config.include_frozen_renders {
        return false;
    }
    match config.scope_mode {
        PackScopeMode::AllReferenced | PackScopeMode::SelfContainedArchive => true,
        PackScopeMode::UsedInArrangementOnly => asset.is_used_in_arrangement,
        PackScopeMode::ExternalOnly => asset.origin != ReferenceOrigin::ProjectInternal,
    }
}

fn handle_missing_asset(
    asset: &ProjectAssetRef,
    reason: MissingReason,
    policy: MissingAssetPackPolicy,
    missing_assets: &mut Vec<MissingAssetRecord>,
    entries: &mut Vec<RemappedAssetEntry>,
) -> Result<(), BundlePackError> {
    let record = MissingAssetRecord {
        asset_id: asset.asset_id.clone(),
        recorded_path: asset.stored_path.clone(),
        category: asset.category,
        recorded_size: asset.metadata.byte_size,
        recorded_hash_fnv1a: asset.metadata.content_hash_fnv1a,
        recorded_duration_ms: asset.metadata.duration_ms,
        recorded_sample_rate_hz: asset.metadata.sample_rate_hz,
        recorded_channel_count: asset.metadata.channel_count,
        reason,
    };
    match policy {
        MissingAssetPackPolicy::FailFast => Err(BundlePackError::MissingRequiredAsset {
            asset_id: asset.asset_id.as_str().to_string(),
            recorded_path: asset.stored_path.to_portable_string(),
        }),
        MissingAssetPackPolicy::RecordPlaceholderAndContinue => {
            missing_assets.push(record);
            entries.push(RemappedAssetEntry {
                asset_id: asset.asset_id.clone(),
                category: asset.category,
                original_path: asset.stored_path.clone(),
                remapped_relative_path: None,
                disposition: PackEntryDisposition::MissingPlaceholder,
                byte_size: asset.metadata.byte_size,
                content_hash_fnv1a: asset.metadata.content_hash_fnv1a,
                collision_renamed: false,
                dedup_saved_bytes: 0,
            });
            Ok(())
        }
        MissingAssetPackPolicy::SkipMissing => {
            missing_assets.push(record);
            Ok(())
        }
    }
}

fn allocate_archive_path(
    asset: &ProjectAssetRef,
    resolved_source_path: &VirtualPath,
    content_hash: u64,
    config: &BundlePackConfig,
    existing_owners: &BTreeMap<String, AssetId>,
) -> Result<(VirtualPath, bool), BundlePackError> {
    let base_dir = if config.flatten_category_dirs {
        VirtualPath::parse_relative("assets")?
    } else {
        VirtualPath::parse_relative(asset.category.bundle_subdir())?
    };

    let raw_file_name = resolved_source_path
        .file_name()
        .unwrap_or(asset.asset_id.as_str());
    let sanitized_name = sanitize_archive_filename(raw_file_name);

    let initial_candidate = match config.collision_strategy {
        NameCollisionStrategy::PreserveSubtree => {
            if let Some(rel) = resolved_source_path
                .strip_prefix_path(&config.project_root, config.case_insensitive_fs)
            {
                if !rel.segments().is_empty() {
                    base_dir.join(&rel)?
                } else {
                    base_dir.join_segment(&sanitized_name)?
                }
            } else {
                base_dir.join_segment(&sanitized_name)?
            }
        }
        _ => base_dir.join_segment(&sanitized_name)?,
    };

    let initial_key = initial_candidate.canonical_lookup_key(config.case_insensitive_fs);
    let Some(first_owner) = existing_owners.get(&initial_key) else {
        return Ok((initial_candidate, false));
    };

    match config.collision_strategy {
        NameCollisionStrategy::RejectCollision => Err(BundlePackError::ArchivePathCollision {
            archive_path: initial_candidate.to_portable_string(),
            first_asset_id: first_owner.as_str().to_string(),
            second_asset_id: asset.asset_id.as_str().to_string(),
        }),
        NameCollisionStrategy::AppendHashPrefix => {
            let hash_tag = format!("{:08x}", (content_hash >> 32) as u32);
            let renamed = append_suffix_to_filename(&sanitized_name, &hash_tag);
            let candidate = base_dir.join_segment(&renamed)?;
            let key = candidate.canonical_lookup_key(config.case_insensitive_fs);
            if !existing_owners.contains_key(&key) {
                return Ok((candidate, true));
            }
            find_numeric_suffix_slot(
                &base_dir,
                &renamed,
                config.case_insensitive_fs,
                existing_owners,
                first_owner,
                &asset.asset_id,
            )
        }
        NameCollisionStrategy::AppendNumericSuffix | NameCollisionStrategy::PreserveSubtree => {
            let target_parent = initial_candidate.parent().unwrap_or(base_dir);
            find_numeric_suffix_slot(
                &target_parent,
                &sanitized_name,
                config.case_insensitive_fs,
                existing_owners,
                first_owner,
                &asset.asset_id,
            )
        }
    }
}

fn find_numeric_suffix_slot(
    parent_dir: &VirtualPath,
    base_name: &str,
    case_insensitive: bool,
    existing_owners: &BTreeMap<String, AssetId>,
    first_owner: &AssetId,
    second_owner: &AssetId,
) -> Result<(VirtualPath, bool), BundlePackError> {
    for index in 1..=MAX_COLLISION_SUFFIX_ATTEMPTS {
        let renamed = append_suffix_to_filename(base_name, &index.to_string());
        let candidate = parent_dir.join_segment(&renamed)?;
        let key = candidate.canonical_lookup_key(case_insensitive);
        if !existing_owners.contains_key(&key) {
            return Ok((candidate, true));
        }
    }
    Err(BundlePackError::ArchivePathCollision {
        archive_path: parent_dir.join_segment(base_name)?.to_portable_string(),
        first_asset_id: first_owner.as_str().to_string(),
        second_asset_id: second_owner.as_str().to_string(),
    })
}

fn sanitize_archive_filename(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "unnamed_asset.bin".to_string()
    } else {
        cleaned
    }
}

fn append_suffix_to_filename(filename: &str, suffix: &str) -> String {
    match filename.rfind('.') {
        Some(dot_pos) if dot_pos > 0 => {
            format!(
                "{}_{}.{}",
                &filename[..dot_pos],
                suffix,
                &filename[dot_pos + 1..]
            )
        }
        _ => format!("{}_{}", filename, suffix),
    }
}

pub fn apply_pack_plan_to_project(
    assets: &[ProjectAssetRef],
    plan: &BundlePackPlan,
) -> Vec<ProjectAssetRef> {
    let mut remapped_lookup: BTreeMap<&str, &VirtualPath> = BTreeMap::new();
    for entry in &plan.entries {
        if let Some(rel) = &entry.remapped_relative_path {
            remapped_lookup.insert(entry.asset_id.as_str(), rel);
        }
    }
    let mut result = Vec::with_capacity(assets.len());
    for asset in assets {
        let mut cloned = asset.clone();
        if let Some(new_rel) = remapped_lookup.get(asset.asset_id.as_str()) {
            cloned.stored_path = (*new_rel).clone();
            cloned.origin = ReferenceOrigin::ProjectInternal;
        }
        result.push(cloned);
    }
    result
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRootSpec {
    pub root_path: VirtualPath,
    pub priority: u16,
    pub case_insensitive: bool,
    pub max_depth: u8,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CandidateMatchKind {
    ExactHashAndSize,
    ExactHashRenamed,
    ExactRelativeSuffixAndSize,
    ExactFileNameAndAudioSignature,
    ExactFileNameAndSize,
    CaseInsensitiveFileNameAndSize,
    FuzzyStemAndCategory,
}

impl CandidateMatchKind {
    pub fn base_score(self) -> u16 {
        match self {
            Self::ExactHashAndSize => 1000,
            Self::ExactHashRenamed => 940,
            Self::ExactRelativeSuffixAndSize => 860,
            Self::ExactFileNameAndAudioSignature => 800,
            Self::ExactFileNameAndSize => 720,
            Self::CaseInsensitiveFileNameAndSize => 650,
            Self::FuzzyStemAndCategory => 480,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactHashAndSize => "内容哈希与体积完全一致",
            Self::ExactHashRenamed => "内容哈希一致（文件已重命名）",
            Self::ExactRelativeSuffixAndSize => "目录后缀与体积完全一致",
            Self::ExactFileNameAndAudioSignature => "文件名与音频特征签名一致",
            Self::ExactFileNameAndSize => "文件名与体积一致",
            Self::CaseInsensitiveFileNameAndSize => "忽略大小写文件名与体积一致",
            Self::FuzzyStemAndCategory => "主干词干与素材类别模糊匹配",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairCandidate {
    pub candidate_path: VirtualPath,
    pub search_root_label: String,
    pub match_kind: CandidateMatchKind,
    pub confidence_score: u16,
    pub hash_matches: bool,
    pub size_matches: bool,
    pub audio_signature_matches: bool,
    pub relative_depth: usize,
    pub explanation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairResolution {
    AutoRelinked(RepairCandidate),
    NeedsManualReview(Vec<RepairCandidate>),
    StillMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPolicy {
    pub min_auto_relink_score: u16,
    pub min_margin_over_second: u16,
    pub require_hash_match_for_auto: bool,
    pub max_candidates_per_asset: usize,
    pub allow_fuzzy_stem_match: bool,
}

impl RepairPolicy {
    pub fn strict_hash_preset() -> Self {
        Self {
            min_auto_relink_score: 900,
            min_margin_over_second: 50,
            require_hash_match_for_auto: true,
            max_candidates_per_asset: 5,
            allow_fuzzy_stem_match: false,
        }
    }

    pub fn balanced_studio_preset() -> Self {
        Self {
            min_auto_relink_score: 780,
            min_margin_over_second: 60,
            require_hash_match_for_auto: false,
            max_candidates_per_asset: 8,
            allow_fuzzy_stem_match: true,
        }
    }

    pub fn validate(&self) -> Result<(), BundlePackError> {
        if self.min_auto_relink_score > 1000 {
            return Err(BundlePackError::InvalidPolicyParameter {
                detail: "自动重链最低置信度分数不能超过 1000".to_string(),
            });
        }
        if self.max_candidates_per_asset == 0 {
            return Err(BundlePackError::InvalidPolicyParameter {
                detail: "单素材最大候选数不能为 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPlan {
    pub resolutions: BTreeMap<AssetId, RepairResolution>,
    pub auto_relinked_count: usize,
    pub manual_review_count: usize,
    pub still_missing_count: usize,
}

pub fn discover_missing_asset_repairs(
    missing_assets: &[MissingAssetRecord],
    search_roots: &[SearchRootSpec],
    indexed_files: &[AvailableSourceFile],
    policy: &RepairPolicy,
) -> Result<RepairPlan, BundlePackError> {
    policy.validate()?;

    let mut ordered_roots: Vec<&SearchRootSpec> = search_roots.iter().collect();
    ordered_roots.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.label.cmp(&b.label))
    });

    let mut resolutions: BTreeMap<AssetId, RepairResolution> = BTreeMap::new();
    let mut auto_relinked_count = 0usize;
    let mut manual_review_count = 0usize;
    let mut still_missing_count = 0usize;

    for missing in missing_assets {
        let mut candidates: Vec<RepairCandidate> = Vec::new();
        let mut seen_candidate_paths: BTreeSet<String> = BTreeSet::new();

        for root in &ordered_roots {
            for file in indexed_files {
                if !file.volume_online || !file.readable {
                    continue;
                }
                let Some(rel_under_root) = file
                    .canonical_path
                    .strip_prefix_path(&root.root_path, root.case_insensitive)
                else {
                    continue;
                };
                if rel_under_root.depth() > usize::from(root.max_depth) {
                    continue;
                }
                let dedup_path_key = file
                    .canonical_path
                    .canonical_lookup_key(root.case_insensitive);
                if seen_candidate_paths.contains(&dedup_path_key) {
                    continue;
                }
                if let Some(candidate) = score_repair_candidate(
                    missing,
                    file,
                    root,
                    rel_under_root.depth(),
                    policy.allow_fuzzy_stem_match,
                ) {
                    seen_candidate_paths.insert(dedup_path_key);
                    candidates.push(candidate);
                }
            }
        }

        candidates.sort_by(|a, b| {
            b.confidence_score
                .cmp(&a.confidence_score)
                .then_with(|| a.match_kind.cmp(&b.match_kind))
                .then_with(|| a.relative_depth.cmp(&b.relative_depth))
                .then_with(|| {
                    a.candidate_path
                        .to_portable_string()
                        .cmp(&b.candidate_path.to_portable_string())
                })
        });

        if candidates.len() > policy.max_candidates_per_asset {
            candidates.truncate(policy.max_candidates_per_asset);
        }

        let resolution = decide_repair_resolution(candidates, policy);
        match &resolution {
            RepairResolution::AutoRelinked(_) => auto_relinked_count += 1,
            RepairResolution::NeedsManualReview(_) => manual_review_count += 1,
            RepairResolution::StillMissing => still_missing_count += 1,
        }
        resolutions.insert(missing.asset_id.clone(), resolution);
    }

    Ok(RepairPlan {
        resolutions,
        auto_relinked_count,
        manual_review_count,
        still_missing_count,
    })
}

fn score_repair_candidate(
    missing: &MissingAssetRecord,
    file: &AvailableSourceFile,
    root: &SearchRootSpec,
    relative_depth: usize,
    allow_fuzzy_stem: bool,
) -> Option<RepairCandidate> {
    let hash_matches = missing.recorded_hash_fnv1a != 0
        && file.metadata.content_hash_fnv1a == missing.recorded_hash_fnv1a;
    let size_matches = file.metadata.byte_size == missing.recorded_size;
    let missing_meta = AssetMetadata {
        byte_size: missing.recorded_size,
        content_hash_fnv1a: missing.recorded_hash_fnv1a,
        duration_ms: missing.recorded_duration_ms,
        sample_rate_hz: missing.recorded_sample_rate_hz,
        channel_count: missing.recorded_channel_count,
        modified_epoch_secs: 0,
    };
    let audio_sig_matches = missing_meta.matches_audio_signature(&file.metadata);

    let exact_name_match = match (
        missing.recorded_path.file_name(),
        file.canonical_path.file_name(),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    let ci_name_match = match (
        missing.recorded_path.file_name(),
        file.canonical_path.file_name(),
    ) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => false,
    };
    let suffix_match_depth = missing
        .recorded_path
        .suffix_segments_match_count(&file.canonical_path, root.case_insensitive);

    let match_kind = if hash_matches && size_matches && ci_name_match {
        CandidateMatchKind::ExactHashAndSize
    } else if hash_matches && size_matches {
        CandidateMatchKind::ExactHashRenamed
    } else if suffix_match_depth >= 2 && size_matches {
        CandidateMatchKind::ExactRelativeSuffixAndSize
    } else if exact_name_match && audio_sig_matches {
        CandidateMatchKind::ExactFileNameAndAudioSignature
    } else if exact_name_match && size_matches {
        CandidateMatchKind::ExactFileNameAndSize
    } else if ci_name_match && size_matches {
        CandidateMatchKind::CaseInsensitiveFileNameAndSize
    } else if allow_fuzzy_stem && is_fuzzy_stem_candidate(missing, file) {
        CandidateMatchKind::FuzzyStemAndCategory
    } else {
        return None;
    };

    let mut score = i32::from(match_kind.base_score());
    if audio_sig_matches {
        score += 30;
    }
    if suffix_match_depth >= 2 {
        score += ((suffix_match_depth.min(5) as i32) - 1) * 15;
    }
    let depth_penalty = (relative_depth.min(10) as i32) * 4;
    let priority_penalty = i32::from(root.priority.min(20)) * 3;
    score -= depth_penalty + priority_penalty;
    let clamped = score.clamp(0, 1000) as u16;

    let explanation_zh = format!(
        "在检索根“{}”命中：{}（置信度 {}）",
        root.label,
        match_kind.label_zh(),
        clamped
    );

    Some(RepairCandidate {
        candidate_path: file.canonical_path.clone(),
        search_root_label: root.label.clone(),
        match_kind,
        confidence_score: clamped,
        hash_matches,
        size_matches,
        audio_signature_matches: audio_sig_matches,
        relative_depth,
        explanation_zh,
    })
}

fn is_fuzzy_stem_candidate(missing: &MissingAssetRecord, file: &AvailableSourceFile) -> bool {
    let Some(ext) = file.canonical_path.extension_lower() else {
        return false;
    };
    if AssetCategory::infer_from_extension(&ext) != missing.category {
        return false;
    }
    let (Some(missing_stem), Some(cand_stem)) = (
        missing.recorded_path.file_stem(),
        file.canonical_path.file_stem(),
    ) else {
        return false;
    };
    let left_tokens = tokenize_stem(missing_stem);
    let right_tokens = tokenize_stem(cand_stem);
    if left_tokens.is_empty() || right_tokens.is_empty() {
        return false;
    }
    let overlap = left_tokens.intersection(&right_tokens).count();
    let union = left_tokens.union(&right_tokens).count();
    overlap > 0 && overlap * 2 >= union
}

fn tokenize_stem(stem: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let mut current = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            tokens.insert(core::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.insert(current);
    }
    tokens
}

fn decide_repair_resolution(
    candidates: Vec<RepairCandidate>,
    policy: &RepairPolicy,
) -> RepairResolution {
    if candidates.is_empty() {
        return RepairResolution::StillMissing;
    }
    let top = &candidates[0];
    let meets_score = top.confidence_score >= policy.min_auto_relink_score;
    let meets_hash = !policy.require_hash_match_for_auto || top.hash_matches;
    let meets_margin = match candidates.get(1) {
        Some(second) => {
            top.confidence_score.saturating_sub(second.confidence_score)
                >= policy.min_margin_over_second
        }
        None => true,
    };

    if meets_score && meets_hash && meets_margin {
        return match candidates.into_iter().next() {
            Some(winner) => RepairResolution::AutoRelinked(winner),
            None => RepairResolution::StillMissing,
        };
    }
    RepairResolution::NeedsManualReview(candidates)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualRepairChoice {
    RelinkTo(VirtualPath),
    ReplaceWithSilencePlaceholder,
    KeepMissing,
    RemoveReference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairAuditReport {
    pub total_missing_before: usize,
    pub auto_relinked_count: usize,
    pub manual_relinked_count: usize,
    pub placeholder_replaced_count: usize,
    pub removed_reference_count: usize,
    pub remaining_missing_count: usize,
    pub applied_actions: BTreeMap<AssetId, String>,
}

pub fn apply_repair_plan(
    assets: &[ProjectAssetRef],
    repair_plan: &RepairPlan,
    manual_choices: &BTreeMap<AssetId, ManualRepairChoice>,
) -> Result<(Vec<ProjectAssetRef>, RepairAuditReport), BundlePackError> {
    let known_ids: BTreeSet<&str> = assets.iter().map(|a| a.asset_id.as_str()).collect();
    for chosen_id in manual_choices.keys() {
        if !known_ids.contains(chosen_id.as_str()) {
            return Err(BundlePackError::UnknownAssetInRepairChoice {
                asset_id: chosen_id.as_str().to_string(),
            });
        }
    }

    let mut updated: Vec<ProjectAssetRef> = Vec::with_capacity(assets.len());
    let mut auto_relinked_count = 0usize;
    let mut manual_relinked_count = 0usize;
    let mut placeholder_replaced_count = 0usize;
    let mut removed_reference_count = 0usize;
    let mut remaining_missing_count = 0usize;
    let mut applied_actions: BTreeMap<AssetId, String> = BTreeMap::new();

    for asset in assets {
        if let Some(choice) = manual_choices.get(&asset.asset_id) {
            match choice {
                ManualRepairChoice::RelinkTo(new_path) => {
                    let mut cloned = asset.clone();
                    cloned.stored_path = new_path.clone();
                    updated.push(cloned);
                    manual_relinked_count += 1;
                    applied_actions.insert(
                        asset.asset_id.clone(),
                        format!("人工重链至 {}", new_path.to_portable_string()),
                    );
                }
                ManualRepairChoice::ReplaceWithSilencePlaceholder => {
                    let mut cloned = asset.clone();
                    cloned.stored_path = VirtualPath::parse_relative(&format!(
                        "placeholders/{}.silent.wav",
                        asset.asset_id.as_str()
                    ))?;
                    cloned.origin = ReferenceOrigin::ProjectInternal;
                    updated.push(cloned);
                    placeholder_replaced_count += 1;
                    applied_actions
                        .insert(asset.asset_id.clone(), "已替换为静音占位素材".to_string());
                }
                ManualRepairChoice::KeepMissing => {
                    updated.push(asset.clone());
                    remaining_missing_count += 1;
                    applied_actions.insert(
                        asset.asset_id.clone(),
                        "人工确认暂时保留缺失状态".to_string(),
                    );
                }
                ManualRepairChoice::RemoveReference => {
                    removed_reference_count += 1;
                    applied_actions
                        .insert(asset.asset_id.clone(), "已移除无效素材引用".to_string());
                }
            }
            continue;
        }

        if let Some(resolution) = repair_plan.resolutions.get(&asset.asset_id) {
            match resolution {
                RepairResolution::AutoRelinked(candidate) => {
                    let mut cloned = asset.clone();
                    cloned.stored_path = candidate.candidate_path.clone();
                    updated.push(cloned);
                    auto_relinked_count += 1;
                    applied_actions.insert(
                        asset.asset_id.clone(),
                        format!(
                            "自动重链至 {}（置信度 {}）",
                            candidate.candidate_path.to_portable_string(),
                            candidate.confidence_score
                        ),
                    );
                }
                RepairResolution::NeedsManualReview(candidates) => {
                    updated.push(asset.clone());
                    remaining_missing_count += 1;
                    applied_actions.insert(
                        asset.asset_id.clone(),
                        format!("待人工确认（共 {} 个候选）", candidates.len()),
                    );
                }
                RepairResolution::StillMissing => {
                    updated.push(asset.clone());
                    remaining_missing_count += 1;
                    applied_actions.insert(
                        asset.asset_id.clone(),
                        "未找到匹配候选，仍处于缺失状态".to_string(),
                    );
                }
            }
        } else {
            updated.push(asset.clone());
        }
    }

    Ok((
        updated,
        RepairAuditReport {
            total_missing_before: repair_plan.resolutions.len(),
            auto_relinked_count,
            manual_relinked_count,
            placeholder_replaced_count,
            removed_reference_count,
            remaining_missing_count,
            applied_actions,
        },
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedManifestEntry {
    pub asset_id: AssetId,
    pub category: AssetCategory,
    pub disposition_code: String,
    pub archive_relative_path: Option<VirtualPath>,
    pub byte_size: u64,
    pub content_hash_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBundleManifest {
    pub bundle_id: BundleId,
    pub project_id: ProjectId,
    pub bundle_root_name: String,
    pub total_archived_bytes: u64,
    pub dedup_saved_bytes: u64,
    pub entries: Vec<DecodedManifestEntry>,
    pub recorded_checksum_fnv1a: u64,
}

fn build_manifest_body(plan: &BundlePackPlan) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(MANIFEST_HEADER.to_string());
    lines.push(format!("BUNDLE_ID|{}", plan.bundle_id.as_str()));
    lines.push(format!("PROJECT_ID|{}", plan.project_id.as_str()));
    lines.push(format!("BUNDLE_ROOT|{}", plan.bundle_root_name));
    lines.push(format!(
        "TOTAL_ARCHIVED_BYTES|{}",
        plan.total_archived_bytes
    ));
    lines.push(format!("DEDUP_SAVED_BYTES|{}", plan.dedup_saved_bytes));
    for entry in &plan.entries {
        let rel_str = match &entry.remapped_relative_path {
            Some(path) => path.to_portable_string(),
            None => "-".to_string(),
        };
        let origin_str = if plan.strip_absolute_origin_in_manifest {
            "REDACTED".to_string()
        } else {
            entry.original_path.to_portable_string()
        };
        lines.push(format!(
            "ENTRY|{}|{}|{}|{}|{}|{:016x}|{}",
            entry.asset_id.as_str(),
            entry.category.code_name(),
            entry.disposition.code_name(),
            rel_str,
            entry.byte_size,
            entry.content_hash_fnv1a,
            origin_str
        ));
    }
    lines.join("\n")
}

fn compute_plan_checksum(plan: &BundlePackPlan) -> u64 {
    let body = build_manifest_body(plan);
    fnv1a_64_str(&body)
}

pub fn encode_bundle_manifest(plan: &BundlePackPlan) -> String {
    let body = build_manifest_body(plan);
    let checksum = fnv1a_64_str(&body);
    format!("{}\nCHECKSUM_FNV1A|{:016x}\n", body, checksum)
}

pub fn decode_bundle_manifest(raw: &str) -> Result<DecodedBundleManifest, BundlePackError> {
    let mut non_empty_lines: Vec<(usize, &str)> = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            non_empty_lines.push((idx + 1, trimmed));
        }
    }
    if non_empty_lines.len() < 2 {
        return Err(BundlePackError::InvalidManifestFormat {
            line_number: 1,
            detail: "归档清单内容不完整，缺少头或校验和行".to_string(),
        });
    }

    let (header_line_no, header) = non_empty_lines[0];
    if header != MANIFEST_HEADER {
        return Err(BundlePackError::UnsupportedManifestVersion {
            version: format!("{}（第 {} 行）", header, header_line_no),
        });
    }

    let (checksum_line_no, checksum_line) = non_empty_lines[non_empty_lines.len() - 1];
    let checksum_parts: Vec<&str> = checksum_line.split('|').collect();
    if checksum_parts.len() != 2 || checksum_parts[0] != "CHECKSUM_FNV1A" {
        return Err(BundlePackError::InvalidManifestFormat {
            line_number: checksum_line_no,
            detail: "末行必须为 CHECKSUM_FNV1A|<16位十六进制>".to_string(),
        });
    }
    let recorded_checksum = u64::from_str_radix(checksum_parts[1], 16).map_err(|_| {
        BundlePackError::InvalidManifestFormat {
            line_number: checksum_line_no,
            detail: "校验和十六进制格式无效".to_string(),
        }
    })?;

    let body_lines: Vec<&str> = non_empty_lines[..non_empty_lines.len() - 1]
        .iter()
        .map(|(_, text)| *text)
        .collect();
    let computed_checksum = fnv1a_64_str(&body_lines.join("\n"));
    if computed_checksum != recorded_checksum {
        return Err(BundlePackError::ManifestChecksumMismatch {
            recorded: recorded_checksum,
            computed: computed_checksum,
        });
    }

    let mut bundle_id: Option<BundleId> = None;
    let mut project_id: Option<ProjectId> = None;
    let mut bundle_root_name: Option<String> = None;
    let mut total_archived_bytes: Option<u64> = None;
    let mut dedup_saved_bytes: Option<u64> = None;
    let mut entries: Vec<DecodedManifestEntry> = Vec::new();

    for (line_no, line) in &non_empty_lines[1..non_empty_lines.len() - 1] {
        let parts: Vec<&str> = line.split('|').collect();
        match parts.first().copied() {
            Some("BUNDLE_ID") if parts.len() == 2 => {
                bundle_id = Some(BundleId::new(parts[1])?);
            }
            Some("PROJECT_ID") if parts.len() == 2 => {
                project_id = Some(ProjectId::new(parts[1])?);
            }
            Some("BUNDLE_ROOT") if parts.len() == 2 => {
                bundle_root_name = Some(validate_identifier("归档包目录名", parts[1])?);
            }
            Some("TOTAL_ARCHIVED_BYTES") if parts.len() == 2 => {
                let parsed = parts[1].parse::<u64>().map_err(|_| {
                    BundlePackError::InvalidManifestFormat {
                        line_number: *line_no,
                        detail: "归档总字节数字段解析失败".to_string(),
                    }
                })?;
                total_archived_bytes = Some(parsed);
            }
            Some("DEDUP_SAVED_BYTES") if parts.len() == 2 => {
                let parsed = parts[1].parse::<u64>().map_err(|_| {
                    BundlePackError::InvalidManifestFormat {
                        line_number: *line_no,
                        detail: "去重节省字节数字段解析失败".to_string(),
                    }
                })?;
                dedup_saved_bytes = Some(parsed);
            }
            Some("ENTRY") if parts.len() == 8 => {
                let asset_id = AssetId::new(parts[1])?;
                let category = AssetCategory::parse_code_name(parts[2]).ok_or_else(|| {
                    BundlePackError::InvalidManifestFormat {
                        line_number: *line_no,
                        detail: format!("未知素材类别编码：{}", parts[2]),
                    }
                })?;
                let disposition_code = parts[3].to_string();
                let archive_relative_path = if parts[4] == "-" {
                    None
                } else {
                    Some(VirtualPath::parse_relative(parts[4])?)
                };
                let byte_size = parts[5].parse::<u64>().map_err(|_| {
                    BundlePackError::InvalidManifestFormat {
                        line_number: *line_no,
                        detail: "条目字节数解析失败".to_string(),
                    }
                })?;
                let content_hash_fnv1a = u64::from_str_radix(parts[6], 16).map_err(|_| {
                    BundlePackError::InvalidManifestFormat {
                        line_number: *line_no,
                        detail: "条目内容哈希十六进制格式无效".to_string(),
                    }
                })?;
                entries.push(DecodedManifestEntry {
                    asset_id,
                    category,
                    disposition_code,
                    archive_relative_path,
                    byte_size,
                    content_hash_fnv1a,
                });
            }
            _ => {
                return Err(BundlePackError::InvalidManifestFormat {
                    line_number: *line_no,
                    detail: format!("无法识别的清单字段行：{}", line),
                });
            }
        }
    }

    Ok(DecodedBundleManifest {
        bundle_id: bundle_id.ok_or_else(|| BundlePackError::InvalidManifestFormat {
            line_number: 1,
            detail: "清单缺少 BUNDLE_ID 字段".to_string(),
        })?,
        project_id: project_id.ok_or_else(|| BundlePackError::InvalidManifestFormat {
            line_number: 1,
            detail: "清单缺少 PROJECT_ID 字段".to_string(),
        })?,
        bundle_root_name: bundle_root_name.ok_or_else(|| {
            BundlePackError::InvalidManifestFormat {
                line_number: 1,
                detail: "清单缺少 BUNDLE_ROOT 字段".to_string(),
            }
        })?,
        total_archived_bytes: total_archived_bytes.ok_or_else(|| {
            BundlePackError::InvalidManifestFormat {
                line_number: 1,
                detail: "清单缺少 TOTAL_ARCHIVED_BYTES 字段".to_string(),
            }
        })?,
        dedup_saved_bytes: dedup_saved_bytes.ok_or_else(|| {
            BundlePackError::InvalidManifestFormat {
                line_number: 1,
                detail: "清单缺少 DEDUP_SAVED_BYTES 字段".to_string(),
            }
        })?,
        entries,
        recorded_checksum_fnv1a: recorded_checksum,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityStatus {
    Healthy,
    HasExtraFiles,
    Corrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrityIssue {
    MissingArchiveBlob {
        asset_id: AssetId,
        archive_path: String,
    },
    BlobSizeMismatch {
        asset_id: AssetId,
        archive_path: String,
        recorded_bytes: u64,
        actual_bytes: u64,
    },
    BlobHashMismatch {
        asset_id: AssetId,
        archive_path: String,
        recorded_hash: u64,
        actual_hash: u64,
    },
    UnexpectedExtraBlob {
        archive_path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub status: IntegrityStatus,
    pub verified_entry_count: usize,
    pub issues: Vec<IntegrityIssue>,
}

pub fn verify_bundle_integrity(
    manifest: &DecodedBundleManifest,
    present_blobs: &BTreeMap<String, AssetMetadata>,
) -> IntegrityAuditReport {
    let mut issues: Vec<IntegrityIssue> = Vec::new();
    let mut referenced_blob_paths: BTreeSet<String> = BTreeSet::new();
    let mut verified_entry_count = 0usize;
    let mut has_corruption = false;

    for entry in &manifest.entries {
        let Some(rel_path) = &entry.archive_relative_path else {
            continue;
        };
        let key = rel_path.to_portable_string();
        referenced_blob_paths.insert(key.clone());

        match present_blobs.get(&key) {
            None => {
                has_corruption = true;
                issues.push(IntegrityIssue::MissingArchiveBlob {
                    asset_id: entry.asset_id.clone(),
                    archive_path: key,
                });
            }
            Some(actual) => {
                if actual.byte_size != entry.byte_size {
                    has_corruption = true;
                    issues.push(IntegrityIssue::BlobSizeMismatch {
                        asset_id: entry.asset_id.clone(),
                        archive_path: key.clone(),
                        recorded_bytes: entry.byte_size,
                        actual_bytes: actual.byte_size,
                    });
                } else if actual.content_hash_fnv1a != entry.content_hash_fnv1a {
                    has_corruption = true;
                    issues.push(IntegrityIssue::BlobHashMismatch {
                        asset_id: entry.asset_id.clone(),
                        archive_path: key,
                        recorded_hash: entry.content_hash_fnv1a,
                        actual_hash: actual.content_hash_fnv1a,
                    });
                } else {
                    verified_entry_count += 1;
                }
            }
        }
    }

    let mut has_extra = false;
    for present_key in present_blobs.keys() {
        if !referenced_blob_paths.contains(present_key) {
            has_extra = true;
            issues.push(IntegrityIssue::UnexpectedExtraBlob {
                archive_path: present_key.clone(),
            });
        }
    }

    let status = if has_corruption {
        IntegrityStatus::Corrupted
    } else if has_extra {
        IntegrityStatus::HasExtraFiles
    } else {
        IntegrityStatus::Healthy
    };

    IntegrityAuditReport {
        status,
        verified_entry_count,
        issues,
    }
}

pub fn format_pack_audit_summary_zh(plan: &BundlePackPlan) -> String {
    format!(
        "归档包 {}（工程 {}）：共处理 {} 项素材，归档实体 {} 个（总计 {} 字节，去重节省 {} 字节），冲突重命名 {} 次，缺失 {} 项，跳过 {} 项，清单校验和 {:016x}",
        plan.bundle_id.as_str(),
        plan.project_id.as_str(),
        plan.entries.len(),
        plan.archive_blobs.len(),
        plan.total_archived_bytes,
        plan.dedup_saved_bytes,
        plan.collision_rename_count,
        plan.missing_assets.len(),
        plan.skipped_assets.len(),
        plan.manifest_checksum_fnv1a
    )
}

pub fn format_repair_summary_zh(report: &RepairAuditReport) -> String {
    format!(
        "缺失素材修复审计：修复前缺失 {} 项，自动重链 {} 项，人工重链 {} 项，静音占位 {} 项，移除引用 {} 项，仍缺失 {} 项",
        report.total_missing_before,
        report.auto_relinked_count,
        report.manual_relinked_count,
        report.placeholder_replaced_count,
        report.removed_reference_count,
        report.remaining_missing_count
    )
}

#[cfg(test)]
mod tests;
