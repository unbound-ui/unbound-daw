use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_DEFAULT_BUNDLE_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_DEFAULT_ASSET_COUNT: usize = 100_000;
const MAX_DEFAULT_DEPTH: usize = 32;
const MAX_DEFAULT_SEGMENT_LEN: usize = 128;
const MAX_DEFAULT_PATH_LEN: usize = 240;
const MAX_COLLISION_ATTEMPTS: usize = 10_000;
const DEFAULT_SCHEMA_VERSION: u32 = 1;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const CRC32_POLY: u32 = 0xedb8_8320;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArchiveErrorCode {
    EmptyInput,
    InvalidPath,
    PathEscape,
    ReservedFileName,
    MissingAsset,
    DependencyCycle,
    DepthLimitExceeded,
    CountLimitExceeded,
    SizeLimitExceeded,
    DuplicateAssetId,
    CollisionOverflow,
    RewriteTargetMissing,
    RewriteNotIdempotent,
    ManifestSchemaMismatch,
    ManifestDigestMismatch,
    ManifestSizeMismatch,
    ManifestDuplicatePath,
    ManifestCaseCollision,
    InvalidPhaseTransition,
    TransactionAlreadyCommitted,
    TransactionAlreadyRolledBack,
    InjectedFailure,
    RollbackPartialFailure,
}

impl ArchiveErrorCode {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::EmptyInput => "归档输入为空",
            Self::InvalidPath => "归档路径非法",
            Self::PathEscape => "路径越界逃逸出归档根目录",
            Self::ReservedFileName => "文件名命中保留设备名",
            Self::MissingAsset => "依赖素材缺失",
            Self::DependencyCycle => "素材依赖图存在环路",
            Self::DepthLimitExceeded => "依赖闭包递归深度超限",
            Self::CountLimitExceeded => "归档素材数量超限",
            Self::SizeLimitExceeded => "归档总字节数超限",
            Self::DuplicateAssetId => "素材标识重复注册",
            Self::CollisionOverflow => "同名路径冲突消解次数超限",
            Self::RewriteTargetMissing => "路径重写目标不存在",
            Self::RewriteNotIdempotent => "相对路径重写未满足幂等性",
            Self::ManifestSchemaMismatch => "归档清单版本不兼容",
            Self::ManifestDigestMismatch => "归档清单校验摘要不匹配",
            Self::ManifestSizeMismatch => "归档清单文件字节数不匹配",
            Self::ManifestDuplicatePath => "归档清单存在重复相对路径",
            Self::ManifestCaseCollision => "归档清单存在大小写冲突路径",
            Self::InvalidPhaseTransition => "归档事务状态迁移非法",
            Self::TransactionAlreadyCommitted => "归档事务已提交且不可回滚",
            Self::TransactionAlreadyRolledBack => "归档事务已回滚",
            Self::InjectedFailure => "归档阶段触发注入故障",
            Self::RollbackPartialFailure => "归档回滚过程中存在未清理项",
        }
    }
}

impl fmt::Display for ArchiveErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_code())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveError {
    pub code: ArchiveErrorCode,
    pub subject: String,
    pub detail: String,
}

impl ArchiveError {
    pub fn new(
        code: ArchiveErrorCode,
        subject: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            subject: subject.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.subject.is_empty() {
            write!(f, "[{}] {}", self.code, self.detail)
        } else {
            write!(f, "[{}] {}：{}", self.code, self.subject, self.detail)
        }
    }
}

impl std::error::Error for ArchiveError {}

pub type ArchiveResult<T> = Result<T, ArchiveError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetCategory {
    AudioClip,
    Sample,
    ImpulseResponse,
    Wavetable,
    Preset,
    Midi,
    ProjectDescriptor,
    Metadata,
    Other,
}

impl AssetCategory {
    pub fn bucket_dir(self) -> &'static str {
        match self {
            Self::AudioClip => "Audio",
            Self::Sample => "Samples",
            Self::ImpulseResponse => "ImpulseResponses",
            Self::Wavetable => "Wavetables",
            Self::Preset => "Presets",
            Self::Midi => "Midi",
            Self::ProjectDescriptor => "Project",
            Self::Metadata => "Metadata",
            Self::Other => "Assets",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AudioClip => "音频片段",
            Self::Sample => "外部采样",
            Self::ImpulseResponse => "脉冲响应",
            Self::Wavetable => "波表素材",
            Self::Preset => "预设文件",
            Self::Midi => "MIDI 素材",
            Self::ProjectDescriptor => "工程描述",
            Self::Metadata => "元数据",
            Self::Other => "其他素材",
        }
    }

    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "wav" | "flac" | "aiff" | "aif" | "ogg" | "mp3" | "opus" => Self::AudioClip,
            "sfz" | "sf2" | "exs" | "nki" | "sam" => Self::Sample,
            "ir" | "sdir" | "wv" => Self::ImpulseResponse,
            "wt" | "wtb" => Self::Wavetable,
            "preset" | "fxp" | "fxb" | "vstpreset" | "clap" => Self::Preset,
            "mid" | "midi" | "smf" => Self::Midi,
            "udaw" | "proj" => Self::ProjectDescriptor,
            "json" | "toml" | "manifest" | "xml" => Self::Metadata,
            _ => Self::Other,
        }
    }

    pub fn is_binary_media(self) -> bool {
        matches!(
            self,
            Self::AudioClip | Self::Sample | Self::ImpulseResponse | Self::Wavetable | Self::Midi
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetOrigin {
    Internal,
    ExternalUserLibrary,
    ExternalAbsolute,
    SystemFactory,
    TemporaryCache,
}

impl AssetOrigin {
    pub fn should_collect_by_default(self) -> bool {
        !matches!(self, Self::SystemFactory)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Internal => "工程内部",
            Self::ExternalUserLibrary => "外部用户库",
            Self::ExternalAbsolute => "外部绝对路径",
            Self::SystemFactory => "系统出厂库",
            Self::TemporaryCache => "临时缓存",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformSensitivity {
    CaseSensitive,
    CaseInsensitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionStrategy {
    DeduplicateByDigest,
    NumericSuffix,
    DigestSuffix,
    FolderPrefix,
}

impl CollisionStrategy {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeduplicateByDigest => "按内容摘要去重",
            Self::NumericSuffix => "递增数字后缀",
            Self::DigestSuffix => "短摘要后缀",
            Self::FolderPrefix => "源目录前缀消歧",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivePolicy {
    pub collect_external: bool,
    pub collect_system_factory: bool,
    pub collect_temp_cache: bool,
    pub deduplicate_identical_content: bool,
    pub fail_on_missing_asset: bool,
    pub prune_unused_assets: bool,
    pub max_bundle_bytes: u64,
    pub max_asset_count: usize,
    pub max_dependency_depth: usize,
    pub max_segment_len: usize,
    pub max_path_len: usize,
    pub collision_strategy: CollisionStrategy,
    pub platform_sensitivity: PlatformSensitivity,
    pub rewrite_verify_idempotent: bool,
    pub schema_version: u32,
}

impl Default for ArchivePolicy {
    fn default() -> Self {
        Self {
            collect_external: true,
            collect_system_factory: false,
            collect_temp_cache: true,
            deduplicate_identical_content: true,
            fail_on_missing_asset: true,
            prune_unused_assets: true,
            max_bundle_bytes: MAX_DEFAULT_BUNDLE_BYTES,
            max_asset_count: MAX_DEFAULT_ASSET_COUNT,
            max_dependency_depth: MAX_DEFAULT_DEPTH,
            max_segment_len: MAX_DEFAULT_SEGMENT_LEN,
            max_path_len: MAX_DEFAULT_PATH_LEN,
            collision_strategy: CollisionStrategy::FolderPrefix,
            platform_sensitivity: PlatformSensitivity::CaseInsensitive,
            rewrite_verify_idempotent: true,
            schema_version: DEFAULT_SCHEMA_VERSION,
        }
    }
}

impl ArchivePolicy {
    pub fn strict_portable() -> Self {
        Self {
            collect_external: true,
            collect_system_factory: true,
            collect_temp_cache: true,
            deduplicate_identical_content: true,
            fail_on_missing_asset: true,
            prune_unused_assets: true,
            collision_strategy: CollisionStrategy::DigestSuffix,
            platform_sensitivity: PlatformSensitivity::CaseInsensitive,
            rewrite_verify_idempotent: true,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> ArchiveResult<()> {
        if self.max_asset_count == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::CountLimitExceeded,
                "max_asset_count",
                "素材数量上限必须大于零",
            ));
        }
        if self.max_bundle_bytes == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::SizeLimitExceeded,
                "max_bundle_bytes",
                "归档字节数上限必须大于零",
            ));
        }
        if self.max_dependency_depth == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::DepthLimitExceeded,
                "max_dependency_depth",
                "依赖闭包递归深度上限必须大于零",
            ));
        }
        if self.max_segment_len < 16 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::InvalidPath,
                "max_segment_len",
                "单段文件名长度上限不能小于十六个字符",
            ));
        }
        if self.max_path_len < self.max_segment_len {
            return Err(ArchiveError::new(
                ArchiveErrorCode::InvalidPath,
                "max_path_len",
                "完整相对路径长度上限不能小于单段文件名长度上限",
            ));
        }
        if self.schema_version == 0 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::ManifestSchemaMismatch,
                "schema_version",
                "归档清单版本号必须大于零",
            ));
        }
        Ok(())
    }

    pub fn allows_origin(&self, origin: AssetOrigin) -> bool {
        match origin {
            AssetOrigin::Internal => true,
            AssetOrigin::ExternalUserLibrary | AssetOrigin::ExternalAbsolute => {
                self.collect_external
            }
            AssetOrigin::SystemFactory => self.collect_system_factory,
            AssetOrigin::TemporaryCache => self.collect_temp_cache,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleLayoutConfig {
    pub bundle_root_name: String,
    pub project_file_name: String,
    pub manifest_file_name: String,
    pub staging_suffix: String,
    pub backup_suffix: String,
}

impl Default for BundleLayoutConfig {
    fn default() -> Self {
        Self {
            bundle_root_name: "ArchiveBundle".to_string(),
            project_file_name: "project.udaw".to_string(),
            manifest_file_name: "bundle_manifest.json".to_string(),
            staging_suffix: ".staging".to_string(),
            backup_suffix: ".bak".to_string(),
        }
    }
}

impl BundleLayoutConfig {
    pub fn validate(&self) -> ArchiveResult<()> {
        if self.bundle_root_name.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                "bundle_root_name",
                "归档根目录名称不能为空",
            ));
        }
        if self.project_file_name.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                "project_file_name",
                "工程描述文件名不能为空",
            ));
        }
        if self.manifest_file_name.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                "manifest_file_name",
                "归档清单文件名不能为空",
            ));
        }
        Ok(())
    }

    pub fn project_relative_path(&self) -> String {
        format!(
            "{}/{}",
            AssetCategory::ProjectDescriptor.bucket_dir(),
            self.project_file_name
        )
    }

    pub fn manifest_relative_path(&self) -> String {
        self.manifest_file_name.clone()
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

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn mix_digest_hex(bytes: &[u8]) -> String {
    let h64 = fnv1a_64(bytes);
    let c32 = crc32_ieee(bytes);
    let len_mix = (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let combined = h64 ^ len_mix.rotate_left(17);
    format!("{combined:016x}{c32:08x}")
}

pub fn verify_digest_pair(bytes: &[u8], expected_hex: &str) -> bool {
    let actual = mix_digest_hex(bytes);
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

pub fn split_file_stem_ext(file_name: &str) -> (&str, &str) {
    if file_name.is_empty() {
        return ("", "");
    }
    if let Some(pos) = file_name.rfind('.') {
        if pos == 0 {
            return (file_name, "");
        }
        let stem = &file_name[..pos];
        let ext = &file_name[pos + 1..];
        (stem, ext)
    } else {
        (file_name, "")
    }
}

pub fn is_windows_reserved_name(name: &str) -> bool {
    let (stem, _) = split_file_stem_ext(name);
    let upper = stem.trim_end_matches([' ', '.']).to_ascii_uppercase();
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

pub fn sanitize_path_segment(segment: &str, max_len: usize) -> ArchiveResult<String> {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return Err(ArchiveError::new(
            ArchiveErrorCode::InvalidPath,
            segment,
            "路径段不能为空白字符串",
        ));
    }
    if trimmed == "." || trimmed == ".." {
        return Err(ArchiveError::new(
            ArchiveErrorCode::PathEscape,
            segment,
            "路径段不能为当前目录或上级目录跳转符",
        ));
    }
    let mut cleaned = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        let forbidden =
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control();
        if forbidden {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    while cleaned.ends_with(['.', ' ']) {
        cleaned.pop();
    }
    if cleaned.is_empty() {
        return Err(ArchiveError::new(
            ArchiveErrorCode::InvalidPath,
            segment,
            "清理非法字符后路径段为空",
        ));
    }
    if is_windows_reserved_name(&cleaned) {
        cleaned = format!("_{cleaned}");
    }
    if cleaned.chars().count() > max_len {
        let (stem, ext) = split_file_stem_ext(&cleaned);
        let ext_part = if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        };
        let ext_chars = ext_part.chars().count();
        let keep_stem = max_len.saturating_sub(ext_chars);
        let truncated_stem: String = stem.chars().take(keep_stem).collect();
        cleaned = format!("{truncated_stem}{ext_part}");
        if cleaned.is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::InvalidPath,
                segment,
                "截断后的路径段为空",
            ));
        }
    }
    Ok(cleaned)
}

fn strip_windows_prefix(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return &raw[2..];
    }
    raw
}

pub fn normalize_posix_path(raw: &str) -> ArchiveResult<String> {
    let replaced = raw.trim().replace('\\', "/");
    if replaced.is_empty() {
        return Err(ArchiveError::new(
            ArchiveErrorCode::EmptyInput,
            raw,
            "待规范化路径不能为空",
        ));
    }
    let stripped = strip_windows_prefix(&replaced);
    let is_abs = stripped.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for part in stripped.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if let Some(last) = stack.last() {
                if *last != ".." {
                    stack.pop();
                    continue;
                }
            }
            if !is_abs {
                stack.push("..");
            }
            continue;
        }
        stack.push(part);
    }
    let joined = stack.join("/");
    if is_abs {
        if joined.is_empty() {
            Ok("/".to_string())
        } else {
            Ok(format!("/{joined}"))
        }
    } else if joined.is_empty() {
        Ok(".".to_string())
    } else {
        Ok(joined)
    }
}

pub fn ensure_relative_inside_root(rel_path: &str) -> ArchiveResult<String> {
    let normalized = normalize_posix_path(rel_path)?;
    if normalized.starts_with('/') {
        return Err(ArchiveError::new(
            ArchiveErrorCode::PathEscape,
            rel_path,
            "归档内部路径不能为绝对路径",
        ));
    }
    if normalized == "." {
        return Err(ArchiveError::new(
            ArchiveErrorCode::InvalidPath,
            rel_path,
            "归档内部路径不能仅指向根目录本身",
        ));
    }
    for segment in normalized.split('/') {
        if segment == ".." {
            return Err(ArchiveError::new(
                ArchiveErrorCode::PathEscape,
                rel_path,
                "归档内部路径禁止包含上级目录跳转符",
            ));
        }
    }
    Ok(normalized)
}

pub fn compute_relative_path(from_dir: &str, to_path: &str) -> ArchiveResult<String> {
    let norm_from = normalize_posix_path(from_dir)?;
    let norm_to = normalize_posix_path(to_path)?;
    let from_parts: Vec<&str> = norm_from
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    let to_parts: Vec<&str> = norm_to
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    let mut common = 0usize;
    while common < from_parts.len() && common < to_parts.len() {
        if from_parts[common] == to_parts[common] {
            common += 1;
        } else {
            break;
        }
    }
    let mut rel_parts: Vec<String> = Vec::new();
    for _ in common..from_parts.len() {
        rel_parts.push("..".to_string());
    }
    for part in &to_parts[common..] {
        rel_parts.push((*part).to_string());
    }
    if rel_parts.is_empty() {
        Ok(".".to_string())
    } else {
        Ok(rel_parts.join("/"))
    }
}

pub fn comparison_key(path: &str, sensitivity: PlatformSensitivity) -> String {
    match sensitivity {
        PlatformSensitivity::CaseSensitive => path.to_string(),
        PlatformSensitivity::CaseInsensitive => path.to_ascii_lowercase(),
    }
}

pub fn paths_equal_under_policy(a: &str, b: &str, sensitivity: PlatformSensitivity) -> bool {
    comparison_key(a, sensitivity) == comparison_key(b, sensitivity)
}

pub fn file_name_of(path: &str) -> String {
    let norm = path.replace('\\', "/");
    if let Some(pos) = norm.rfind('/') {
        norm[pos + 1..].to_string()
    } else {
        norm
    }
}

pub fn parent_folder_hint(path: &str) -> String {
    let norm = path.replace('\\', "/");
    let parts: Vec<&str> = norm
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if parts.len() >= 2 {
        parts[parts.len() - 2].to_string()
    } else {
        "root".to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetNode {
    pub asset_id: String,
    pub source_path: String,
    pub category: AssetCategory,
    pub origin: AssetOrigin,
    pub byte_size: u64,
    pub digest_hex: String,
    pub available: bool,
    pub tags: BTreeSet<String>,
}

impl AssetNode {
    pub fn new(
        asset_id: impl Into<String>,
        source_path: impl Into<String>,
        category: AssetCategory,
        origin: AssetOrigin,
        byte_size: u64,
        digest_hex: impl Into<String>,
    ) -> Self {
        Self {
            asset_id: asset_id.into(),
            source_path: source_path.into(),
            category,
            origin,
            byte_size,
            digest_hex: digest_hex.into(),
            available: true,
            tags: BTreeSet::new(),
        }
    }

    pub fn with_availability(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn validate(&self) -> ArchiveResult<()> {
        if self.asset_id.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                &self.source_path,
                "素材标识不能为空",
            ));
        }
        if self.source_path.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                &self.asset_id,
                "素材源路径不能为空",
            ));
        }
        if self.digest_hex.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                &self.asset_id,
                "素材内容摘要不能为空",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetDependencyEdge {
    pub from_id: String,
    pub to_id: String,
    pub reference_kind: String,
    pub required: bool,
}

impl AssetDependencyEdge {
    pub fn new(
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        reference_kind: impl Into<String>,
        required: bool,
    ) -> Self {
        Self {
            from_id: from_id.into(),
            to_id: to_id.into(),
            reference_kind: reference_kind.into(),
            required,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureResult {
    pub collected_ids: Vec<String>,
    pub collected_nodes: Vec<AssetNode>,
    pub skipped_system_ids: BTreeSet<String>,
    pub pruned_unused_ids: BTreeSet<String>,
    pub missing_asset_ids: BTreeSet<String>,
    pub total_bytes: u64,
    pub unique_digest_bytes: u64,
    pub max_depth_reached: usize,
    pub cycle_edges: Vec<(String, String)>,
}

impl ClosureResult {
    pub fn count_by_category(&self) -> BTreeMap<AssetCategory, usize> {
        let mut counts = BTreeMap::new();
        for node in &self.collected_nodes {
            *counts.entry(node.category).or_insert(0) += 1;
        }
        counts
    }

    pub fn bytes_by_category(&self) -> BTreeMap<AssetCategory, u64> {
        let mut totals = BTreeMap::new();
        for node in &self.collected_nodes {
            let entry = totals.entry(node.category).or_insert(0u64);
            *entry = entry.saturating_add(node.byte_size);
        }
        totals
    }

    pub fn dedup_savings_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.unique_digest_bytes)
    }
}

#[derive(Debug, Clone, Default)]
pub struct DependencyClosureCollector {
    nodes: BTreeMap<String, AssetNode>,
    edges: BTreeMap<String, Vec<AssetDependencyEdge>>,
}

impl DependencyClosureCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_node(&mut self, node: AssetNode) -> ArchiveResult<()> {
        node.validate()?;
        if self.nodes.contains_key(&node.asset_id) {
            return Err(ArchiveError::new(
                ArchiveErrorCode::DuplicateAssetId,
                &node.asset_id,
                "重复注册了相同的素材标识",
            ));
        }
        self.nodes.insert(node.asset_id.clone(), node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: AssetDependencyEdge) -> ArchiveResult<()> {
        if edge.from_id.trim().is_empty() || edge.to_id.trim().is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                &edge.reference_kind,
                "依赖边的源标识和目标标识均不能为空",
            ));
        }
        self.edges
            .entry(edge.from_id.clone())
            .or_default()
            .push(edge);
        Ok(())
    }

    pub fn node(&self, asset_id: &str) -> Option<&AssetNode> {
        self.nodes.get(asset_id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.values().map(Vec::len).sum()
    }

    pub fn collect_closure(
        &self,
        roots: &[String],
        policy: &ArchivePolicy,
    ) -> ArchiveResult<ClosureResult> {
        policy.validate()?;
        if roots.is_empty() {
            return Err(ArchiveError::new(
                ArchiveErrorCode::EmptyInput,
                "roots",
                "依赖闭包收集至少需要一个根节点",
            ));
        }
        let mut visiting: BTreeSet<String> = BTreeSet::new();
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut missing_ids: BTreeSet<String> = BTreeSet::new();
        let mut skipped_system_ids: BTreeSet<String> = BTreeSet::new();
        let mut cycle_edges: Vec<(String, String)> = Vec::new();
        let mut max_depth_reached = 0usize;

        for root in roots {
            self.visit_dfs(
                root,
                0,
                policy,
                &mut visiting,
                &mut visited,
                &mut missing_ids,
                &mut skipped_system_ids,
                &mut cycle_edges,
                &mut max_depth_reached,
            )?;
        }

        if policy.fail_on_missing_asset && !missing_ids.is_empty() {
            let joined = missing_ids.iter().cloned().collect::<Vec<_>>().join(", ");
            return Err(ArchiveError::new(
                ArchiveErrorCode::MissingAsset,
                joined,
                "存在缺失或不可读的依赖素材",
            ));
        }

        let mut collected_ids: Vec<String> = Vec::new();
        let mut collected_nodes: Vec<AssetNode> = Vec::new();
        let mut total_bytes = 0u64;
        let mut seen_digests: BTreeMap<String, u64> = BTreeMap::new();

        for id in &visited {
            if let Some(node) = self.nodes.get(id) {
                if !policy.allows_origin(node.origin) {
                    skipped_system_ids.insert(id.clone());
                    continue;
                }
                if !node.available {
                    missing_ids.insert(id.clone());
                    continue;
                }
                total_bytes = total_bytes.checked_add(node.byte_size).ok_or_else(|| {
                    ArchiveError::new(
                        ArchiveErrorCode::SizeLimitExceeded,
                        id,
                        "累计归档字节数发生整数溢出",
                    )
                })?;
                seen_digests
                    .entry(node.digest_hex.clone())
                    .or_insert(node.byte_size);
                collected_ids.push(id.clone());
                collected_nodes.push(node.clone());
            }
        }

        if collected_nodes.len() > policy.max_asset_count {
            return Err(ArchiveError::new(
                ArchiveErrorCode::CountLimitExceeded,
                format!("{}", collected_nodes.len()),
                "收集到的素材总数超出策略上限",
            ));
        }

        let unique_digest_bytes: u64 = seen_digests.values().copied().sum();
        let effective_bytes = if policy.deduplicate_identical_content {
            unique_digest_bytes
        } else {
            total_bytes
        };
        if effective_bytes > policy.max_bundle_bytes {
            return Err(ArchiveError::new(
                ArchiveErrorCode::SizeLimitExceeded,
                format!("{effective_bytes}"),
                "有效归档总字节数超出策略上限",
            ));
        }

        let mut pruned_unused_ids = BTreeSet::new();
        if policy.prune_unused_assets {
            for id in self.nodes.keys() {
                if !visited.contains(id) {
                    pruned_unused_ids.insert(id.clone());
                }
            }
        } else {
            for (id, node) in &self.nodes {
                if !visited.contains(id) && node.available && policy.allows_origin(node.origin) {
                    collected_ids.push(id.clone());
                    collected_nodes.push(node.clone());
                    total_bytes = total_bytes.saturating_add(node.byte_size);
                }
            }
        }

        Ok(ClosureResult {
            collected_ids,
            collected_nodes,
            skipped_system_ids,
            pruned_unused_ids,
            missing_asset_ids: missing_ids,
            total_bytes,
            unique_digest_bytes,
            max_depth_reached,
            cycle_edges,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_dfs(
        &self,
        id: &str,
        depth: usize,
        policy: &ArchivePolicy,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
        missing_ids: &mut BTreeSet<String>,
        skipped_system_ids: &mut BTreeSet<String>,
        cycle_edges: &mut Vec<(String, String)>,
        max_depth_reached: &mut usize,
    ) -> ArchiveResult<()> {
        if depth > policy.max_dependency_depth {
            return Err(ArchiveError::new(
                ArchiveErrorCode::DepthLimitExceeded,
                id,
                "依赖遍历深度超过允许上限",
            ));
        }
        if depth > *max_depth_reached {
            *max_depth_reached = depth;
        }
        if visited.contains(id) {
            return Ok(());
        }
        let Some(node) = self.nodes.get(id) else {
            missing_ids.insert(id.to_string());
            return Ok(());
        };
        if !policy.allows_origin(node.origin) {
            skipped_system_ids.insert(id.to_string());
            return Ok(());
        }
        if !node.available {
            missing_ids.insert(id.to_string());
            return Ok(());
        }
        visiting.insert(id.to_string());
        if let Some(edges) = self.edges.get(id) {
            for edge in edges {
                if visiting.contains(&edge.to_id) {
                    cycle_edges.push((edge.from_id.clone(), edge.to_id.clone()));
                    return Err(ArchiveError::new(
                        ArchiveErrorCode::DependencyCycle,
                        format!("{} -> {}", edge.from_id, edge.to_id),
                        "检测到循环依赖关系",
                    ));
                }
                if !visited.contains(&edge.to_id) {
                    if let Some(target_node) = self.nodes.get(&edge.to_id) {
                        if !target_node.available && !edge.required {
                            continue;
                        }
                    } else if !edge.required {
                        continue;
                    }
                    self.visit_dfs(
                        &edge.to_id,
                        depth + 1,
                        policy,
                        visiting,
                        visited,
                        missing_ids,
                        skipped_system_ids,
                        cycle_edges,
                        max_depth_reached,
                    )?;
                }
            }
        }
        visiting.remove(id);
        visited.insert(id.to_string());
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionRecord {
    pub asset_id: String,
    pub original_path: String,
    pub attempted_path: String,
    pub resolved_path: String,
    pub strategy_used: CollisionStrategy,
    pub deduplicated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPathEntry {
    pub asset_id: String,
    pub source_path: String,
    pub archive_rel_path: String,
    pub category: AssetCategory,
    pub byte_size: u64,
    pub digest_hex: String,
    pub deduplicated_to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionResolutionReport {
    pub entries: Vec<ResolvedPathEntry>,
    pub collisions: Vec<CollisionRecord>,
    pub deduplicated_count: usize,
    pub unique_bundle_files: usize,
    pub total_unique_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CollisionResolver {
    occupied_keys: BTreeMap<String, (String, String)>,
    digest_to_path: BTreeMap<String, (String, String)>,
}

impl CollisionResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn resolve_all(
        &mut self,
        nodes: &[AssetNode],
        policy: &ArchivePolicy,
    ) -> ArchiveResult<CollisionResolutionReport> {
        policy.validate()?;
        let mut entries = Vec::with_capacity(nodes.len());
        let mut collisions = Vec::new();
        let mut deduplicated_count = 0usize;
        let mut total_unique_bytes = 0u64;

        for node in nodes {
            if policy.deduplicate_identical_content {
                if let Some((owner_id, existing_path)) = self.digest_to_path.get(&node.digest_hex) {
                    deduplicated_count += 1;
                    entries.push(ResolvedPathEntry {
                        asset_id: node.asset_id.clone(),
                        source_path: node.source_path.clone(),
                        archive_rel_path: existing_path.clone(),
                        category: node.category,
                        byte_size: node.byte_size,
                        digest_hex: node.digest_hex.clone(),
                        deduplicated_to: Some(owner_id.clone()),
                    });
                    collisions.push(CollisionRecord {
                        asset_id: node.asset_id.clone(),
                        original_path: node.source_path.clone(),
                        attempted_path: existing_path.clone(),
                        resolved_path: existing_path.clone(),
                        strategy_used: CollisionStrategy::DeduplicateByDigest,
                        deduplicated: true,
                    });
                    continue;
                }
            }

            let raw_name = file_name_of(&node.source_path);
            let sanitized_name = sanitize_path_segment(&raw_name, policy.max_segment_len)?;
            let bucket = node.category.bucket_dir();
            let base_candidate =
                ensure_relative_inside_root(&format!("{bucket}/{sanitized_name}"))?;
            let clamped_base = clamp_path_length(&base_candidate, policy.max_path_len)?;
            let base_key = comparison_key(&clamped_base, policy.platform_sensitivity);

            let resolved_path = if !self.occupied_keys.contains_key(&base_key) {
                clamped_base
            } else {
                let candidate =
                    self.disambiguate(node, bucket, &sanitized_name, &clamped_base, policy)?;
                collisions.push(CollisionRecord {
                    asset_id: node.asset_id.clone(),
                    original_path: node.source_path.clone(),
                    attempted_path: clamped_base,
                    resolved_path: candidate.clone(),
                    strategy_used: policy.collision_strategy,
                    deduplicated: false,
                });
                candidate
            };

            let final_key = comparison_key(&resolved_path, policy.platform_sensitivity);
            self.occupied_keys
                .insert(final_key, (node.asset_id.clone(), resolved_path.clone()));
            self.digest_to_path
                .entry(node.digest_hex.clone())
                .or_insert_with(|| (node.asset_id.clone(), resolved_path.clone()));
            total_unique_bytes = total_unique_bytes.saturating_add(node.byte_size);

            entries.push(ResolvedPathEntry {
                asset_id: node.asset_id.clone(),
                source_path: node.source_path.clone(),
                archive_rel_path: resolved_path,
                category: node.category,
                byte_size: node.byte_size,
                digest_hex: node.digest_hex.clone(),
                deduplicated_to: None,
            });
        }

        let unique_bundle_files = self.occupied_keys.len();
        Ok(CollisionResolutionReport {
            entries,
            collisions,
            deduplicated_count,
            unique_bundle_files,
            total_unique_bytes,
        })
    }

    fn disambiguate(
        &self,
        node: &AssetNode,
        bucket: &str,
        sanitized_name: &str,
        _base_candidate: &str,
        policy: &ArchivePolicy,
    ) -> ArchiveResult<String> {
        let (stem, ext) = split_file_stem_ext(sanitized_name);
        let short_digest: String = node.digest_hex.chars().take(8).collect();
        let folder_hint_raw = parent_folder_hint(&node.source_path);
        let folder_hint = sanitize_path_segment(&folder_hint_raw, 32)?;

        let primary_stem = match policy.collision_strategy {
            CollisionStrategy::FolderPrefix => format!("{folder_hint}_{stem}"),
            CollisionStrategy::DigestSuffix => format!("{stem}_{short_digest}"),
            CollisionStrategy::NumericSuffix => stem.to_string(),
            CollisionStrategy::DeduplicateByDigest => format!("{stem}_{short_digest}"),
        };

        let first_name = join_stem_ext(&primary_stem, ext);
        let first_sanitized = sanitize_path_segment(&first_name, policy.max_segment_len)?;
        let first_path =
            clamp_path_length(&format!("{bucket}/{first_sanitized}"), policy.max_path_len)?;
        let first_key = comparison_key(&first_path, policy.platform_sensitivity);
        if !self.occupied_keys.contains_key(&first_key) {
            return ensure_relative_inside_root(&first_path);
        }

        for idx in 1..=MAX_COLLISION_ATTEMPTS {
            let suffix = format!("_{idx:03}");
            let ext_len = if ext.is_empty() {
                0
            } else {
                ext.chars().count() + 1
            };
            let max_stem = policy
                .max_segment_len
                .saturating_sub(ext_len)
                .saturating_sub(suffix.len());
            let trimmed_stem: String = primary_stem.chars().take(max_stem).collect();
            let candidate_name = join_stem_ext(&format!("{trimmed_stem}{suffix}"), ext);
            let candidate_sanitized =
                sanitize_path_segment(&candidate_name, policy.max_segment_len)?;
            let candidate_path = clamp_path_length(
                &format!("{bucket}/{candidate_sanitized}"),
                policy.max_path_len,
            )?;
            let key = comparison_key(&candidate_path, policy.platform_sensitivity);
            if !self.occupied_keys.contains_key(&key) {
                return ensure_relative_inside_root(&candidate_path);
            }
        }

        Err(ArchiveError::new(
            ArchiveErrorCode::CollisionOverflow,
            &node.source_path,
            "无法在最大尝试次数内消解同名路径冲突",
        ))
    }
}

fn join_stem_ext(stem: &str, ext: &str) -> String {
    if ext.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{ext}")
    }
}

fn clamp_path_length(path: &str, max_len: usize) -> ArchiveResult<String> {
    let norm = ensure_relative_inside_root(path)?;
    if norm.chars().count() <= max_len {
        return Ok(norm);
    }
    let parts: Vec<&str> = norm.split('/').collect();
    if parts.len() < 2 {
        let truncated: String = norm.chars().take(max_len).collect();
        return ensure_relative_inside_root(&truncated);
    }
    let file_name = parts[parts.len() - 1];
    let dir_prefix = parts[..parts.len() - 1].join("/");
    let reserve = dir_prefix.chars().count() + 1;
    let available = max_len.saturating_sub(reserve);
    if available < 4 {
        return Err(ArchiveError::new(
            ArchiveErrorCode::InvalidPath,
            path,
            "目录前缀过长导致文件名无可用长度",
        ));
    }
    let sanitized = sanitize_path_segment(file_name, available)?;
    ensure_relative_inside_root(&format!("{dir_prefix}/{sanitized}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceSite {
    pub site_id: String,
    pub owner_asset_id: String,
    pub owner_archive_rel_path: String,
    pub target_asset_id: String,
    pub original_ref: String,
    pub field_path: String,
}

impl ReferenceSite {
    pub fn new(
        site_id: impl Into<String>,
        owner_asset_id: impl Into<String>,
        owner_archive_rel_path: impl Into<String>,
        target_asset_id: impl Into<String>,
        original_ref: impl Into<String>,
        field_path: impl Into<String>,
    ) -> Self {
        Self {
            site_id: site_id.into(),
            owner_asset_id: owner_asset_id.into(),
            owner_archive_rel_path: owner_archive_rel_path.into(),
            target_asset_id: target_asset_id.into(),
            original_ref: original_ref.into(),
            field_path: field_path.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteEntry {
    pub site_id: String,
    pub owner_asset_id: String,
    pub target_asset_id: String,
    pub field_path: String,
    pub old_ref: String,
    pub new_rel_ref: String,
    pub target_bundle_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewritePlan {
    pub entries: Vec<RewriteEntry>,
    pub reverse_map: BTreeMap<String, String>,
    pub unchanged_count: usize,
    pub rewritten_count: usize,
    pub idempotent_verified: bool,
}

impl RewritePlan {
    pub fn lookup_original(&self, new_rel_ref: &str) -> Option<&str> {
        self.reverse_map.get(new_rel_ref).map(String::as_str)
    }

    pub fn apply_to_map(&self, references: &mut BTreeMap<String, String>) -> usize {
        let mut applied = 0usize;
        for entry in &self.entries {
            if let Some(value) = references.get_mut(&entry.site_id) {
                if *value != entry.new_rel_ref {
                    *value = entry.new_rel_ref.clone();
                    applied += 1;
                }
            }
        }
        applied
    }

    pub fn restore_map(&self, references: &mut BTreeMap<String, String>) -> usize {
        let mut restored = 0usize;
        for entry in &self.entries {
            if let Some(value) = references.get_mut(&entry.site_id) {
                if *value != entry.old_ref {
                    *value = entry.old_ref.clone();
                    restored += 1;
                }
            }
        }
        restored
    }
}

#[derive(Debug, Clone, Default)]
pub struct RelativePathRewriter;

impl RelativePathRewriter {
    pub fn new() -> Self {
        Self
    }

    pub fn build_plan(
        &self,
        sites: &[ReferenceSite],
        resolved_entries: &[ResolvedPathEntry],
        policy: &ArchivePolicy,
    ) -> ArchiveResult<RewritePlan> {
        let mut target_lookup: BTreeMap<&str, &str> = BTreeMap::new();
        for entry in resolved_entries {
            target_lookup.insert(entry.asset_id.as_str(), entry.archive_rel_path.as_str());
        }

        let mut entries = Vec::with_capacity(sites.len());
        let mut reverse_map = BTreeMap::new();
        let mut unchanged_count = 0usize;
        let mut rewritten_count = 0usize;

        for site in sites {
            let Some(target_bundle_path) = target_lookup.get(site.target_asset_id.as_str()) else {
                return Err(ArchiveError::new(
                    ArchiveErrorCode::RewriteTargetMissing,
                    &site.target_asset_id,
                    "重写引用时未找到目标素材的归档路径",
                ));
            };
            let owner_norm = ensure_relative_inside_root(&site.owner_archive_rel_path)?;
            let owner_dir = owner_dir_of(&owner_norm);
            let new_rel_ref = compute_relative_path(&owner_dir, target_bundle_path)?;

            if policy.rewrite_verify_idempotent {
                let recomputed = compute_relative_path(&owner_dir, target_bundle_path)?;
                if recomputed != new_rel_ref {
                    return Err(ArchiveError::new(
                        ArchiveErrorCode::RewriteNotIdempotent,
                        &site.site_id,
                        "二次计算的相对路径与首次重写结果不一致",
                    ));
                }
            }

            if new_rel_ref == site.original_ref {
                unchanged_count += 1;
            } else {
                rewritten_count += 1;
            }
            reverse_map.insert(new_rel_ref.clone(), site.original_ref.clone());
            entries.push(RewriteEntry {
                site_id: site.site_id.clone(),
                owner_asset_id: site.owner_asset_id.clone(),
                target_asset_id: site.target_asset_id.clone(),
                field_path: site.field_path.clone(),
                old_ref: site.original_ref.clone(),
                new_rel_ref,
                target_bundle_path: (*target_bundle_path).to_string(),
            });
        }

        Ok(RewritePlan {
            entries,
            reverse_map,
            unchanged_count,
            rewritten_count,
            idempotent_verified: policy.rewrite_verify_idempotent,
        })
    }

    pub fn verify_roundtrip_plan(
        &self,
        plan: &RewritePlan,
        sites: &[ReferenceSite],
    ) -> ArchiveResult<()> {
        let mut live: BTreeMap<String, String> = BTreeMap::new();
        for site in sites {
            live.insert(site.site_id.clone(), site.original_ref.clone());
        }
        plan.apply_to_map(&mut live);
        for entry in &plan.entries {
            let current = live.get(&entry.site_id).map(String::as_str).unwrap_or("");
            if current != entry.new_rel_ref {
                return Err(ArchiveError::new(
                    ArchiveErrorCode::RewriteNotIdempotent,
                    &entry.site_id,
                    "重写应用后字段值与计划不一致",
                ));
            }
        }
        let second_apply = plan.apply_to_map(&mut live);
        if second_apply != 0 {
            return Err(ArchiveError::new(
                ArchiveErrorCode::RewriteNotIdempotent,
                "second_apply",
                "重复执行路径重写计划产生了额外变更",
            ));
        }
        plan.restore_map(&mut live);
        for site in sites {
            let restored = live.get(&site.site_id).map(String::as_str).unwrap_or("");
            if restored != site.original_ref {
                return Err(ArchiveError::new(
                    ArchiveErrorCode::RewriteNotIdempotent,
                    &site.site_id,
                    "回滚还原后的引用与原始路径不一致",
                ));
            }
        }
        Ok(())
    }
}

fn owner_dir_of(rel_path: &str) -> String {
    if let Some(pos) = rel_path.rfind('/') {
        rel_path[..pos].to_string()
    } else {
        ".".to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestHeader {
    pub schema_version: u32,
    pub bundle_id: String,
    pub project_name: String,
    pub created_epoch_ms: u64,
    pub project_rel_path: String,
    pub total_unique_files: usize,
    pub total_logical_assets: usize,
    pub total_unique_bytes: u64,
    pub collision_count: usize,
    pub deduplicated_count: usize,
    pub manifest_checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFileEntry {
    pub archive_rel_path: String,
    pub category: AssetCategory,
    pub byte_size: u64,
    pub digest_hex: String,
    pub logical_asset_ids: Vec<String>,
    pub original_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleManifest {
    pub header: ManifestHeader,
    pub files: Vec<ManifestFileEntry>,
    pub asset_to_bundle_path: BTreeMap<String, String>,
}

impl BundleManifest {
    pub fn compute_header_checksum(&self) -> String {
        let mut payload = String::new();
        payload.push_str(&format!(
            "{}|{}|{}|{}|",
            self.header.schema_version,
            self.header.bundle_id,
            self.header.project_name,
            self.header.project_rel_path
        ));
        for entry in &self.files {
            payload.push_str(&format!(
                "{}:{}:{};",
                entry.archive_rel_path, entry.byte_size, entry.digest_hex
            ));
        }
        mix_digest_hex(payload.as_bytes())
    }

    pub fn seal_checksum(&mut self) {
        self.header.manifest_checksum_hex = self.compute_header_checksum();
    }

    pub fn file_entry(&self, archive_rel_path: &str) -> Option<&ManifestFileEntry> {
        self.files
            .iter()
            .find(|entry| entry.archive_rel_path == archive_rel_path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrityIssueSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntegrityIssueCode {
    SchemaMismatch,
    HeaderChecksumMismatch,
    MissingPhysicalFile,
    OrphanPhysicalFile,
    DigestMismatch,
    ByteSizeMismatch,
    DuplicateArchivePath,
    CaseCollisionPath,
    EscapePathDetected,
    MissingAssetMapping,
}

impl IntegrityIssueCode {
    pub fn label(self) -> &'static str {
        match self {
            Self::SchemaMismatch => "清单架构版本不匹配",
            Self::HeaderChecksumMismatch => "清单头校验和不匹配",
            Self::MissingPhysicalFile => "清单登记文件缺失",
            Self::OrphanPhysicalFile => "归档中存在未登记孤儿文件",
            Self::DigestMismatch => "文件内容摘要不一致",
            Self::ByteSizeMismatch => "文件字节数不一致",
            Self::DuplicateArchivePath => "清单存在重复归档路径",
            Self::CaseCollisionPath => "清单存在大小写冲突路径",
            Self::EscapePathDetected => "检测到越界相对路径",
            Self::MissingAssetMapping => "逻辑素材未映射到归档文件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityIssue {
    pub severity: IntegrityIssueSeverity,
    pub code: IntegrityIssueCode,
    pub target_path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    pub passed: bool,
    pub checked_files: usize,
    pub verified_bytes: u64,
    pub issues: Vec<IntegrityIssue>,
}

impl IntegrityReport {
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == IntegrityIssueSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == IntegrityIssueSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone, Default)]
pub struct ManifestBuilder;

impl ManifestBuilder {
    pub fn new() -> Self {
        Self
    }

    pub fn build(
        &self,
        bundle_id: impl Into<String>,
        project_name: impl Into<String>,
        created_epoch_ms: u64,
        layout: &BundleLayoutConfig,
        resolution: &CollisionResolutionReport,
        policy: &ArchivePolicy,
    ) -> ArchiveResult<BundleManifest> {
        layout.validate()?;
        policy.validate()?;
        let mut grouped: BTreeMap<String, ManifestFileEntry> = BTreeMap::new();
        let mut asset_to_bundle_path = BTreeMap::new();

        for item in &resolution.entries {
            asset_to_bundle_path.insert(item.asset_id.clone(), item.archive_rel_path.clone());
            let entry = grouped
                .entry(item.archive_rel_path.clone())
                .or_insert_with(|| ManifestFileEntry {
                    archive_rel_path: item.archive_rel_path.clone(),
                    category: item.category,
                    byte_size: item.byte_size,
                    digest_hex: item.digest_hex.clone(),
                    logical_asset_ids: Vec::new(),
                    original_paths: Vec::new(),
                });
            entry.logical_asset_ids.push(item.asset_id.clone());
            entry.original_paths.push(item.source_path.clone());
        }

        let files: Vec<ManifestFileEntry> = grouped.into_values().collect();
        let total_unique_bytes: u64 = files.iter().map(|entry| entry.byte_size).sum();

        let mut manifest = BundleManifest {
            header: ManifestHeader {
                schema_version: policy.schema_version,
                bundle_id: bundle_id.into(),
                project_name: project_name.into(),
                created_epoch_ms,
                project_rel_path: layout.project_relative_path(),
                total_unique_files: files.len(),
                total_logical_assets: resolution.entries.len(),
                total_unique_bytes,
                collision_count: resolution.collisions.len(),
                deduplicated_count: resolution.deduplicated_count,
                manifest_checksum_hex: String::new(),
            },
            files,
            asset_to_bundle_path,
        };
        manifest.seal_checksum();
        Ok(manifest)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ManifestVerifier;

impl ManifestVerifier {
    pub fn new() -> Self {
        Self
    }

    pub fn verify(
        &self,
        manifest: &BundleManifest,
        physical_files: &BTreeMap<String, Vec<u8>>,
        expected_schema_version: u32,
        sensitivity: PlatformSensitivity,
    ) -> IntegrityReport {
        let mut issues = Vec::new();
        let mut verified_bytes = 0u64;

        if manifest.header.schema_version != expected_schema_version {
            issues.push(IntegrityIssue {
                severity: IntegrityIssueSeverity::Error,
                code: IntegrityIssueCode::SchemaMismatch,
                target_path: "header.schema_version".to_string(),
                message: format!(
                    "清单版本为 {}，期望版本为 {}",
                    manifest.header.schema_version, expected_schema_version
                ),
            });
        }

        let recomputed_checksum = manifest.compute_header_checksum();
        if !recomputed_checksum.eq_ignore_ascii_case(&manifest.header.manifest_checksum_hex) {
            issues.push(IntegrityIssue {
                severity: IntegrityIssueSeverity::Error,
                code: IntegrityIssueCode::HeaderChecksumMismatch,
                target_path: "header.manifest_checksum_hex".to_string(),
                message: "清单整体校验和与条目计算结果不匹配".to_string(),
            });
        }

        let mut seen_exact: BTreeSet<String> = BTreeSet::new();
        let mut seen_folded: BTreeMap<String, String> = BTreeMap::new();

        for entry in &manifest.files {
            if ensure_relative_inside_root(&entry.archive_rel_path).is_err() {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::EscapePathDetected,
                    target_path: entry.archive_rel_path.clone(),
                    message: "清单条目包含非法或越界相对路径".to_string(),
                });
                continue;
            }
            if !seen_exact.insert(entry.archive_rel_path.clone()) {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::DuplicateArchivePath,
                    target_path: entry.archive_rel_path.clone(),
                    message: "清单中出现重复的归档相对路径".to_string(),
                });
                continue;
            }
            let folded = comparison_key(&entry.archive_rel_path, sensitivity);
            if let Some(prev) = seen_folded.insert(folded, entry.archive_rel_path.clone()) {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::CaseCollisionPath,
                    target_path: entry.archive_rel_path.clone(),
                    message: format!("与路径 {prev} 在目标平台规则下存在大小写冲突"),
                });
            }

            let Some(bytes) = physical_files.get(&entry.archive_rel_path) else {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::MissingPhysicalFile,
                    target_path: entry.archive_rel_path.clone(),
                    message: "归档介质中缺少清单登记的文件".to_string(),
                });
                continue;
            };

            let actual_size = bytes.len() as u64;
            if actual_size != entry.byte_size {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::ByteSizeMismatch,
                    target_path: entry.archive_rel_path.clone(),
                    message: format!(
                        "实际字节数为 {actual_size}，清单记录字节数为 {}",
                        entry.byte_size
                    ),
                });
            }

            if !verify_digest_pair(bytes, &entry.digest_hex) {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::DigestMismatch,
                    target_path: entry.archive_rel_path.clone(),
                    message: "实际文件摘要与清单登记摘要不一致".to_string(),
                });
            } else {
                verified_bytes = verified_bytes.saturating_add(actual_size);
            }
        }

        for actual_path in physical_files.keys() {
            if !seen_exact.contains(actual_path) {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Warning,
                    code: IntegrityIssueCode::OrphanPhysicalFile,
                    target_path: actual_path.clone(),
                    message: "归档介质中存在未登记到清单的额外文件".to_string(),
                });
            }
        }

        for (asset_id, mapped_path) in &manifest.asset_to_bundle_path {
            if !seen_exact.contains(mapped_path) {
                issues.push(IntegrityIssue {
                    severity: IntegrityIssueSeverity::Error,
                    code: IntegrityIssueCode::MissingAssetMapping,
                    target_path: mapped_path.clone(),
                    message: format!("逻辑素材 {asset_id} 指向不存在的清单路径"),
                });
            }
        }

        let passed = issues
            .iter()
            .all(|issue| issue.severity != IntegrityIssueSeverity::Error);

        IntegrityReport {
            passed,
            checked_files: manifest.files.len(),
            verified_bytes,
            issues,
        }
    }

    pub fn verify_strict(
        &self,
        manifest: &BundleManifest,
        physical_files: &BTreeMap<String, Vec<u8>>,
        expected_schema_version: u32,
        sensitivity: PlatformSensitivity,
    ) -> ArchiveResult<IntegrityReport> {
        let report = self.verify(
            manifest,
            physical_files,
            expected_schema_version,
            sensitivity,
        );
        if report.passed {
            Ok(report)
        } else if let Some(first) = report
            .issues
            .iter()
            .find(|issue| issue.severity == IntegrityIssueSeverity::Error)
        {
            let code = match first.code {
                IntegrityIssueCode::SchemaMismatch => ArchiveErrorCode::ManifestSchemaMismatch,
                IntegrityIssueCode::HeaderChecksumMismatch | IntegrityIssueCode::DigestMismatch => {
                    ArchiveErrorCode::ManifestDigestMismatch
                }
                IntegrityIssueCode::ByteSizeMismatch => ArchiveErrorCode::ManifestSizeMismatch,
                IntegrityIssueCode::DuplicateArchivePath => ArchiveErrorCode::ManifestDuplicatePath,
                IntegrityIssueCode::CaseCollisionPath => ArchiveErrorCode::ManifestCaseCollision,
                IntegrityIssueCode::EscapePathDetected => ArchiveErrorCode::PathEscape,
                IntegrityIssueCode::MissingPhysicalFile
                | IntegrityIssueCode::MissingAssetMapping => ArchiveErrorCode::MissingAsset,
                IntegrityIssueCode::OrphanPhysicalFile => ArchiveErrorCode::InvalidPath,
            };
            Err(ArchiveError::new(code, &first.target_path, &first.message))
        } else {
            Err(ArchiveError::new(
                ArchiveErrorCode::ManifestDigestMismatch,
                "manifest",
                "归档清单严格校验未通过",
            ))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArchivePhase {
    Idle,
    Planning,
    Staging,
    Copying,
    Rewriting,
    Verifying,
    Committing,
    Committed,
    RollingBack,
    RolledBack,
    Failed,
}

impl ArchivePhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Planning => "规划中",
            Self::Staging => "暂存准备中",
            Self::Copying => "素材拷贝中",
            Self::Rewriting => "路径重写中",
            Self::Verifying => "完整性校验中",
            Self::Committing => "事务提交中",
            Self::Committed => "已提交",
            Self::RollingBack => "回滚中",
            Self::RolledBack => "已回滚",
            Self::Failed => "失败",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Committed | Self::RolledBack | Self::Failed)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Idle, Self::Planning)
            | (Self::Planning, Self::Staging)
            | (Self::Staging, Self::Copying)
            | (Self::Copying, Self::Rewriting)
            | (Self::Rewriting, Self::Verifying)
            | (Self::Verifying, Self::Committing)
            | (Self::Committing, Self::Committed) => true,
            (
                Self::Planning
                | Self::Staging
                | Self::Copying
                | Self::Rewriting
                | Self::Verifying
                | Self::Committing,
                Self::RollingBack,
            ) => true,
            (Self::RollingBack, Self::RolledBack | Self::Failed) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollbackActionKind {
    RemoveStagingDir,
    DeleteCopiedFile,
    RestoreProjectDescriptor,
    RemoveManifestFile,
    ReleaseBundleLock,
}

impl RollbackActionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::RemoveStagingDir => "移除暂存目录",
            Self::DeleteCopiedFile => "删除已拷贝文件",
            Self::RestoreProjectDescriptor => "还原工程描述文件",
            Self::RemoveManifestFile => "移除已写入清单文件",
            Self::ReleaseBundleLock => "释放归档目录锁",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackAction {
    pub seq: u64,
    pub kind: RollbackActionKind,
    pub target_path: String,
    pub previous_payload: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub executed_actions: usize,
    pub remaining_staged_files: BTreeSet<String>,
    pub restored_references: BTreeMap<String, String>,
    pub lock_released: bool,
    pub errors: Vec<String>,
}

impl RollbackOutcome {
    pub fn is_clean(&self) -> bool {
        self.remaining_staged_files.is_empty() && self.lock_released && self.errors.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureInjection {
    pub fail_at_phase: ArchivePhase,
    pub reason: String,
    pub sticky_file_path: Option<String>,
}

impl FailureInjection {
    pub fn at(phase: ArchivePhase, reason: impl Into<String>) -> Self {
        Self {
            fail_at_phase: phase,
            reason: reason.into(),
            sticky_file_path: None,
        }
    }

    pub fn with_sticky_file(mut self, path: impl Into<String>) -> Self {
        self.sticky_file_path = Some(path.into());
        self
    }
}

#[derive(Debug, Clone)]
pub struct ArchiveTransaction {
    pub tx_id: String,
    pub phase: ArchivePhase,
    pub lock_held: bool,
    pub staging_dir: String,
    pub staged_files: BTreeSet<String>,
    pub written_manifest_path: Option<String>,
    pub live_references: BTreeMap<String, String>,
    pub journal: Vec<RollbackAction>,
    pub phase_history: Vec<ArchivePhase>,
    next_seq: u64,
}

impl ArchiveTransaction {
    pub fn new(tx_id: impl Into<String>, staging_dir: impl Into<String>) -> Self {
        Self {
            tx_id: tx_id.into(),
            phase: ArchivePhase::Idle,
            lock_held: false,
            staging_dir: staging_dir.into(),
            staged_files: BTreeSet::new(),
            written_manifest_path: None,
            live_references: BTreeMap::new(),
            journal: Vec::new(),
            phase_history: vec![ArchivePhase::Idle],
            next_seq: 1,
        }
    }

    pub fn transition(&mut self, next: ArchivePhase) -> ArchiveResult<()> {
        if !self.phase.can_transition_to(next) {
            return Err(ArchiveError::new(
                ArchiveErrorCode::InvalidPhaseTransition,
                format!("{} -> {}", self.phase.label(), next.label()),
                "当前归档事务状态不允许执行该迁移",
            ));
        }
        self.phase = next;
        self.phase_history.push(next);
        Ok(())
    }

    pub fn acquire_lock(&mut self) {
        if !self.lock_held {
            self.lock_held = true;
            self.record_action(
                RollbackActionKind::ReleaseBundleLock,
                &self.staging_dir.clone(),
                None,
            );
        }
    }

    pub fn register_staging_dir(&mut self) {
        self.record_action(
            RollbackActionKind::RemoveStagingDir,
            &self.staging_dir.clone(),
            None,
        );
    }

    pub fn record_copied_file(&mut self, rel_path: impl Into<String>) {
        let path = rel_path.into();
        self.staged_files.insert(path.clone());
        self.record_action(RollbackActionKind::DeleteCopiedFile, &path, None);
    }

    pub fn record_manifest_written(&mut self, manifest_path: impl Into<String>) {
        let path = manifest_path.into();
        self.written_manifest_path = Some(path.clone());
        self.staged_files.insert(path.clone());
        self.record_action(RollbackActionKind::RemoveManifestFile, &path, None);
    }

    pub fn record_reference_rewrite(
        &mut self,
        site_id: impl Into<String>,
        old_ref: impl Into<String>,
        new_ref: impl Into<String>,
    ) {
        let key = site_id.into();
        let old = old_ref.into();
        let new_val = new_ref.into();
        self.record_action(
            RollbackActionKind::RestoreProjectDescriptor,
            &key,
            Some(old),
        );
        self.live_references.insert(key, new_val);
    }

    pub fn rollback(&mut self, sticky_file: Option<&str>) -> ArchiveResult<RollbackOutcome> {
        match self.phase {
            ArchivePhase::Committed => {
                return Err(ArchiveError::new(
                    ArchiveErrorCode::TransactionAlreadyCommitted,
                    &self.tx_id,
                    "已提交的归档事务不能再执行回滚",
                ));
            }
            ArchivePhase::RolledBack => {
                return Ok(RollbackOutcome {
                    executed_actions: 0,
                    remaining_staged_files: self.staged_files.clone(),
                    restored_references: self.live_references.clone(),
                    lock_released: !self.lock_held,
                    errors: Vec::new(),
                });
            }
            ArchivePhase::RollingBack => {}
            _ => {
                self.transition(ArchivePhase::RollingBack)?;
            }
        }

        let mut executed = 0usize;
        let mut errors = Vec::new();
        let mut restored_references = BTreeMap::new();

        let actions: Vec<RollbackAction> = self.journal.drain(..).rev().collect();
        for action in actions {
            executed += 1;
            match action.kind {
                RollbackActionKind::DeleteCopiedFile => {
                    if sticky_file == Some(action.target_path.as_str()) {
                        errors.push(format!("无法删除受占用文件：{}", action.target_path));
                    } else {
                        self.staged_files.remove(&action.target_path);
                    }
                }
                RollbackActionKind::RemoveManifestFile => {
                    if sticky_file == Some(action.target_path.as_str()) {
                        errors.push(format!("无法移除受占用清单：{}", action.target_path));
                    } else {
                        self.staged_files.remove(&action.target_path);
                        self.written_manifest_path = None;
                    }
                }
                RollbackActionKind::RestoreProjectDescriptor => {
                    if let Some(prev) = action.previous_payload {
                        self.live_references
                            .insert(action.target_path.clone(), prev.clone());
                        restored_references.insert(action.target_path, prev);
                    }
                }
                RollbackActionKind::RemoveStagingDir => {
                    if self.staged_files.is_empty() {
                        self.written_manifest_path = None;
                    }
                }
                RollbackActionKind::ReleaseBundleLock => {
                    self.lock_held = false;
                }
            }
        }

        if errors.is_empty() && self.staged_files.is_empty() {
            self.transition(ArchivePhase::RolledBack)?;
        } else {
            self.transition(ArchivePhase::Failed)?;
        }

        Ok(RollbackOutcome {
            executed_actions: executed,
            remaining_staged_files: self.staged_files.clone(),
            restored_references,
            lock_released: !self.lock_held,
            errors,
        })
    }

    fn record_action(
        &mut self,
        kind: RollbackActionKind,
        target_path: &str,
        previous_payload: Option<String>,
    ) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.journal.push(RollbackAction {
            seq,
            kind,
            target_path: target_path.to_string(),
            previous_payload,
        });
    }
}

#[derive(Debug, Clone)]
pub struct BundleExecutionRequest {
    pub bundle_id: String,
    pub project_name: String,
    pub created_epoch_ms: u64,
    pub roots: Vec<String>,
    pub sites: Vec<ReferenceSite>,
    pub payloads: BTreeMap<String, Vec<u8>>,
    pub layout: BundleLayoutConfig,
    pub policy: ArchivePolicy,
    pub failure_injection: Option<FailureInjection>,
}

#[derive(Debug, Clone)]
pub struct BundleExecutionResult {
    pub tx_id: String,
    pub final_phase: ArchivePhase,
    pub closure: ClosureResult,
    pub resolution: CollisionResolutionReport,
    pub rewrite_plan: RewritePlan,
    pub manifest: BundleManifest,
    pub integrity_report: IntegrityReport,
    pub bundle_files: BTreeMap<String, Vec<u8>>,
    pub rollback_outcome: Option<RollbackOutcome>,
}

#[derive(Debug, Clone, Default)]
pub struct ArchiveBundleOrchestrator;

impl ArchiveBundleOrchestrator {
    pub fn new() -> Self {
        Self
    }

    pub fn execute(
        &self,
        collector: &DependencyClosureCollector,
        request: &BundleExecutionRequest,
    ) -> ArchiveResult<BundleExecutionResult> {
        request.policy.validate()?;
        request.layout.validate()?;
        let staging_dir = format!(
            "{}{}",
            request.layout.bundle_root_name, request.layout.staging_suffix
        );
        let mut tx = ArchiveTransaction::new(&request.bundle_id, staging_dir);
        let sticky_path = request
            .failure_injection
            .as_ref()
            .and_then(|inj| inj.sticky_file_path.as_deref());

        tx.transition(ArchivePhase::Planning)?;
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Planning {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Planning",
                    &inj.reason,
                ));
            }
        }
        let closure = match collector.collect_closure(&request.roots, &request.policy) {
            Ok(res) => res,
            Err(err) => {
                let _ = tx.rollback(sticky_path)?;
                return Err(err);
            }
        };

        tx.transition(ArchivePhase::Staging)?;
        tx.acquire_lock();
        tx.register_staging_dir();
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Staging {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Staging",
                    &inj.reason,
                ));
            }
        }

        let mut resolver = CollisionResolver::new();
        let resolution = match resolver.resolve_all(&closure.collected_nodes, &request.policy) {
            Ok(res) => res,
            Err(err) => {
                let _ = tx.rollback(sticky_path)?;
                return Err(err);
            }
        };

        tx.transition(ArchivePhase::Copying)?;
        let mut bundle_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for entry in &resolution.entries {
            if entry.deduplicated_to.is_some() {
                continue;
            }
            let Some(bytes) = request.payloads.get(&entry.asset_id) else {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::MissingAsset,
                    &entry.asset_id,
                    "拷贝素材时未提供对应的二进制载荷",
                ));
            };
            bundle_files.insert(entry.archive_rel_path.clone(), bytes.clone());
            tx.record_copied_file(&entry.archive_rel_path);
        }
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Copying {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Copying",
                    &inj.reason,
                ));
            }
        }

        tx.transition(ArchivePhase::Rewriting)?;
        let rewriter = RelativePathRewriter::new();
        let rewrite_plan =
            match rewriter.build_plan(&request.sites, &resolution.entries, &request.policy) {
                Ok(plan) => plan,
                Err(err) => {
                    let _ = tx.rollback(sticky_path)?;
                    return Err(err);
                }
            };
        for entry in &rewrite_plan.entries {
            tx.record_reference_rewrite(&entry.site_id, &entry.old_ref, &entry.new_rel_ref);
        }
        if let Err(err) = rewriter.verify_roundtrip_plan(&rewrite_plan, &request.sites) {
            let _ = tx.rollback(sticky_path)?;
            return Err(err);
        }
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Rewriting {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Rewriting",
                    &inj.reason,
                ));
            }
        }

        tx.transition(ArchivePhase::Verifying)?;
        let builder = ManifestBuilder::new();
        let manifest = builder.build(
            &request.bundle_id,
            &request.project_name,
            request.created_epoch_ms,
            &request.layout,
            &resolution,
            &request.policy,
        )?;
        tx.record_manifest_written(request.layout.manifest_relative_path());
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Verifying {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Verifying",
                    &inj.reason,
                ));
            }
        }

        let verifier = ManifestVerifier::new();
        let integrity_report = match verifier.verify_strict(
            &manifest,
            &bundle_files,
            request.policy.schema_version,
            request.policy.platform_sensitivity,
        ) {
            Ok(report) => report,
            Err(err) => {
                let _ = tx.rollback(sticky_path)?;
                return Err(err);
            }
        };

        tx.transition(ArchivePhase::Committing)?;
        if let Some(inj) = &request.failure_injection {
            if inj.fail_at_phase == ArchivePhase::Committing {
                let _ = tx.rollback(sticky_path)?;
                return Err(ArchiveError::new(
                    ArchiveErrorCode::InjectedFailure,
                    "Committing",
                    &inj.reason,
                ));
            }
        }
        tx.lock_held = false;
        tx.transition(ArchivePhase::Committed)?;

        Ok(BundleExecutionResult {
            tx_id: tx.tx_id,
            final_phase: tx.phase,
            closure,
            resolution,
            rewrite_plan,
            manifest,
            integrity_report,
            bundle_files,
            rollback_outcome: None,
        })
    }

    pub fn execute_with_rollback_inspection(
        &self,
        collector: &DependencyClosureCollector,
        request: &BundleExecutionRequest,
    ) -> (ArchiveResult<BundleExecutionResult>, ArchivePhase) {
        let result = self.execute(collector, request);
        let phase = match &result {
            Ok(ok) => ok.final_phase,
            Err(_) => {
                if let Some(inj) = &request.failure_injection {
                    if inj.sticky_file_path.is_some() {
                        ArchivePhase::Failed
                    } else {
                        ArchivePhase::RolledBack
                    }
                } else {
                    ArchivePhase::RolledBack
                }
            }
        };
        (result, phase)
    }
}

pub fn summarize_bundle(result: &BundleExecutionResult) -> String {
    format!(
        "归档包 {}（状态：{}）：逻辑素材 {} 个，物理文件 {} 个，去重节省 {} 字节，路径冲突消解 {} 处，引用重写 {} 处，校验{}",
        result.manifest.header.bundle_id,
        result.final_phase.label(),
        result.manifest.header.total_logical_assets,
        result.manifest.header.total_unique_files,
        result.closure.dedup_savings_bytes(),
        result.resolution.collisions.len(),
        result.rewrite_plan.rewritten_count,
        if result.integrity_report.passed {
            "通过"
        } else {
            "未通过"
        }
    )
}
