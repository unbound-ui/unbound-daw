use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SUPPORTED_SCHEMA_MAJOR: u16 = 1;
const SUPPORTED_SCHEMA_MINOR: u16 = 2;
const MAX_RELATIVE_PATH_LEN: usize = 240;
const MAX_FILENAME_LEN: usize = 128;
const MAX_TAGS_COUNT: usize = 64;
const MAX_SINGLE_VOLUME_MIN_BYTES: u64 = 1024 * 1024;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleManifestError {
    InvalidSchemaVersion {
        major: u16,
        minor: u16,
        patch: u16,
        reason: String,
    },
    EmptyField {
        field: String,
    },
    InvalidProjectSpec {
        detail: String,
    },
    InvalidPolicy {
        detail: String,
    },
    InvalidPath {
        path: String,
        reason: String,
    },
    InvalidDigest {
        asset_id: String,
        algorithm: String,
        value: String,
    },
    DuplicateAssetId {
        asset_id: String,
    },
    DuplicateArchivePath {
        archive_path: String,
    },
    CaseInsensitivePathCollision {
        first_path: String,
        second_path: String,
    },
    MissingRequiredProjectFile,
    AssetSizeLimitExceeded {
        asset_id: String,
        size_bytes: u64,
        limit_bytes: u64,
    },
    BundleBudgetExceeded {
        total_bytes: u64,
        budget_bytes: u64,
    },
    LicenseRedistributionBlocked {
        asset_id: String,
        logical_name: String,
    },
    ParseError {
        line_number: usize,
        detail: String,
    },
    IntegrityCheckFailed {
        detail: String,
    },
}

impl fmt::Display for BundleManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion {
                major,
                minor,
                patch,
                reason,
            } => write!(f, "归档清单规范版本 {major}.{minor}.{patch} 无效：{reason}"),
            Self::EmptyField { field } => write!(f, "必填字段“{field}”不能为空"),
            Self::InvalidProjectSpec { detail } => write!(f, "工程元数据规格非法：{detail}"),
            Self::InvalidPolicy { detail } => write!(f, "外部媒体收集策略配置非法：{detail}"),
            Self::InvalidPath { path, reason } => write!(f, "路径“{path}”不合法：{reason}"),
            Self::InvalidDigest {
                asset_id,
                algorithm,
                value,
            } => write!(
                f,
                "媒体资产“{asset_id}”的 {algorithm} 校验和“{value}”格式非法"
            ),
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "存在重复的媒体资产标识“{asset_id}”")
            }
            Self::DuplicateArchivePath { archive_path } => {
                write!(f, "归档包内存在重复目标路径“{archive_path}”")
            }
            Self::CaseInsensitivePathCollision {
                first_path,
                second_path,
            } => write!(
                f,
                "归档包内存在跨平台大小写路径冲突：“{first_path}”与“{second_path}”"
            ),
            Self::MissingRequiredProjectFile => {
                write!(f, "归档清单至少必须包含一个主工程定义文件")
            }
            Self::AssetSizeLimitExceeded {
                asset_id,
                size_bytes,
                limit_bytes,
            } => write!(
                f,
                "媒体资产“{asset_id}”体积为 {size_bytes} 字节，超出单文件上限 {limit_bytes} 字节"
            ),
            Self::BundleBudgetExceeded {
                total_bytes,
                budget_bytes,
            } => write!(
                f,
                "归档包预计总体积为 {total_bytes} 字节，超出预算上限 {budget_bytes} 字节"
            ),
            Self::LicenseRedistributionBlocked {
                asset_id,
                logical_name,
            } => write!(
                f,
                "媒体资产“{asset_id}”（{logical_name}）受不可再分发许可限制，禁止打入外部归档包"
            ),
            Self::ParseError {
                line_number,
                detail,
            } => write!(f, "归档清单第 {line_number} 行解析失败：{detail}"),
            Self::IntegrityCheckFailed { detail } => write!(f, "归档包完整性校验失败：{detail}"),
        }
    }
}

impl std::error::Error for BundleManifestError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ManifestSchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ManifestSchemaVersion {
    pub fn current() -> Self {
        Self {
            major: SUPPORTED_SCHEMA_MAJOR,
            minor: SUPPORTED_SCHEMA_MINOR,
            patch: 0,
        }
    }

    pub fn validate(&self) -> Result<(), BundleManifestError> {
        if self.major != SUPPORTED_SCHEMA_MAJOR {
            return Err(BundleManifestError::InvalidSchemaVersion {
                major: self.major,
                minor: self.minor,
                patch: self.patch,
                reason: format!("仅支持主版本 {SUPPORTED_SCHEMA_MAJOR}"),
            });
        }
        if self.minor > SUPPORTED_SCHEMA_MINOR {
            return Err(BundleManifestError::InvalidSchemaVersion {
                major: self.major,
                minor: self.minor,
                patch: self.patch,
                reason: format!("次版本高于当前解析器上限 {SUPPORTED_SCHEMA_MINOR}"),
            });
        }
        Ok(())
    }

    pub fn as_text(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    pub fn parse(raw: &str) -> Result<Self, BundleManifestError> {
        let parts: Vec<&str> = raw.trim().split('.').collect();
        if parts.len() != 3 {
            return Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("版本号“{raw}”必须为 major.minor.patch 三段格式"),
            });
        }
        let major = parts[0]
            .parse::<u16>()
            .map_err(|_| BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("主版本号“{}”不是有效无符号整数", parts[0]),
            })?;
        let minor = parts[1]
            .parse::<u16>()
            .map_err(|_| BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("次版本号“{}”不是有效无符号整数", parts[1]),
            })?;
        let patch = parts[2]
            .parse::<u16>()
            .map_err(|_| BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("修订版本号“{}”不是有效无符号整数", parts[2]),
            })?;
        let version = Self {
            major,
            minor,
            patch,
        };
        version.validate()?;
        Ok(version)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArchiveBundleMode {
    FullSelfContained,
    MinimalActiveOnly,
    StemExchange,
    IncrementalDelta,
    TemplateClean,
}

impl ArchiveBundleMode {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::FullSelfContained => "full_self_contained",
            Self::MinimalActiveOnly => "minimal_active_only",
            Self::StemExchange => "stem_exchange",
            Self::IncrementalDelta => "incremental_delta",
            Self::TemplateClean => "template_clean",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "full_self_contained" => Ok(Self::FullSelfContained),
            "minimal_active_only" => Ok(Self::MinimalActiveOnly),
            "stem_exchange" => Ok(Self::StemExchange),
            "incremental_delta" => Ok(Self::IncrementalDelta),
            "template_clean" => Ok(Self::TemplateClean),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知归档模式“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BundleLayoutPolicy {
    FlatMediaDir,
    CategorizedSubdirs,
    MirrorRelativeTree,
    ContentAddressed,
}

impl BundleLayoutPolicy {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::FlatMediaDir => "flat_media_dir",
            Self::CategorizedSubdirs => "categorized_subdirs",
            Self::MirrorRelativeTree => "mirror_relative_tree",
            Self::ContentAddressed => "content_addressed",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "flat_media_dir" => Ok(Self::FlatMediaDir),
            "categorized_subdirs" => Ok(Self::CategorizedSubdirs),
            "mirror_relative_tree" => Ok(Self::MirrorRelativeTree),
            "content_addressed" => Ok(Self::ContentAddressed),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知目录布局策略“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArchiveContainerFormat {
    DirectoryTree,
    TarUncompressed,
    TarZstd,
    ZipDeflate,
    ZipStore,
}

impl ArchiveContainerFormat {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::DirectoryTree => "directory_tree",
            Self::TarUncompressed => "tar_uncompressed",
            Self::TarZstd => "tar_zstd",
            Self::ZipDeflate => "zip_deflate",
            Self::ZipStore => "zip_store",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "directory_tree" => Ok(Self::DirectoryTree),
            "tar_uncompressed" => Ok(Self::TarUncompressed),
            "tar_zstd" => Ok(Self::TarZstd),
            "zip_deflate" => Ok(Self::ZipDeflate),
            "zip_store" => Ok(Self::ZipStore),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知容器封装格式“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DigestAlgorithm {
    Fnv1a64,
    Sha256,
    Blake3,
}

impl DigestAlgorithm {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Fnv1a64 => "fnv1a64",
            Self::Sha256 => "sha256",
            Self::Blake3 => "blake3",
        }
    }

    pub fn required_hex_len(&self) -> usize {
        match self {
            Self::Fnv1a64 => 16,
            Self::Sha256 | Self::Blake3 => 64,
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "fnv1a64" => Ok(Self::Fnv1a64),
            "sha256" => Ok(Self::Sha256),
            "blake3" => Ok(Self::Blake3),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("不支持的摘要算法“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentDigest {
    pub algorithm: DigestAlgorithm,
    pub hex_value: String,
}

impl ContentDigest {
    pub fn new(
        asset_id: &str,
        algorithm: DigestAlgorithm,
        raw_hex: &str,
    ) -> Result<Self, BundleManifestError> {
        let normalized = raw_hex.trim().to_ascii_lowercase();
        let required_len = algorithm.required_hex_len();
        if normalized.len() != required_len || !normalized.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(BundleManifestError::InvalidDigest {
                asset_id: asset_id.to_string(),
                algorithm: algorithm.as_code().to_string(),
                value: raw_hex.to_string(),
            });
        }
        Ok(Self {
            algorithm,
            hex_value: normalized,
        })
    }

    pub fn short_prefix(&self) -> &str {
        let take = self.hex_value.len().min(8);
        &self.hex_value[..take]
    }

    pub fn as_tagged_string(&self) -> String {
        format!("{}:{}", self.algorithm.as_code(), self.hex_value)
    }

    pub fn parse_tagged(asset_id: &str, raw: &str) -> Result<Self, BundleManifestError> {
        let Some((algo_raw, hex_raw)) = raw.split_once(':') else {
            return Err(BundleManifestError::InvalidDigest {
                asset_id: asset_id.to_string(),
                algorithm: "未知".to_string(),
                value: raw.to_string(),
            });
        };
        let algorithm = DigestAlgorithm::parse_code(algo_raw)?;
        Self::new(asset_id, algorithm, hex_raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaAssetKind {
    AudioClip,
    ImpulseResponse,
    SamplerInstrument,
    MidiAsset,
    VideoReference,
    PluginPreset,
    AutomationArchive,
    FreezeRender,
    PeakCache,
}

impl MediaAssetKind {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::AudioClip => "audio_clip",
            Self::ImpulseResponse => "impulse_response",
            Self::SamplerInstrument => "sampler_instrument",
            Self::MidiAsset => "midi_asset",
            Self::VideoReference => "video_reference",
            Self::PluginPreset => "plugin_preset",
            Self::AutomationArchive => "automation_archive",
            Self::FreezeRender => "freeze_render",
            Self::PeakCache => "peak_cache",
        }
    }

    pub fn subdir_name(&self) -> &'static str {
        match self {
            Self::AudioClip => "audio",
            Self::ImpulseResponse => "impulses",
            Self::SamplerInstrument => "samples",
            Self::MidiAsset => "midi",
            Self::VideoReference => "video",
            Self::PluginPreset => "presets",
            Self::AutomationArchive => "automation",
            Self::FreezeRender => "freeze",
            Self::PeakCache => "cache",
        }
    }

    pub fn is_rebuildable_cache(&self) -> bool {
        matches!(self, Self::PeakCache | Self::FreezeRender)
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "audio_clip" => Ok(Self::AudioClip),
            "impulse_response" => Ok(Self::ImpulseResponse),
            "sampler_instrument" => Ok(Self::SamplerInstrument),
            "midi_asset" => Ok(Self::MidiAsset),
            "video_reference" => Ok(Self::VideoReference),
            "plugin_preset" => Ok(Self::PluginPreset),
            "automation_archive" => Ok(Self::AutomationArchive),
            "freeze_render" => Ok(Self::FreezeRender),
            "peak_cache" => Ok(Self::PeakCache),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知媒体资产类别“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetLocationOrigin {
    ProjectLocal,
    ExternalAbsolute,
    SharedLibrary,
    NetworkVolume,
    CloudSynced,
    EmbeddedInline,
}

impl AssetLocationOrigin {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::ProjectLocal => "project_local",
            Self::ExternalAbsolute => "external_absolute",
            Self::SharedLibrary => "shared_library",
            Self::NetworkVolume => "network_volume",
            Self::CloudSynced => "cloud_synced",
            Self::EmbeddedInline => "embedded_inline",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "project_local" => Ok(Self::ProjectLocal),
            "external_absolute" => Ok(Self::ExternalAbsolute),
            "shared_library" => Ok(Self::SharedLibrary),
            "network_volume" => Ok(Self::NetworkVolume),
            "cloud_synced" => Ok(Self::CloudSynced),
            "embedded_inline" => Ok(Self::EmbeddedInline),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知媒体来源位置类型“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetLicensePolicy {
    Redistributable,
    AttributionRequired,
    NonRedistributable,
}

impl AssetLicensePolicy {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Redistributable => "redistributable",
            Self::AttributionRequired => "attribution_required",
            Self::NonRedistributable => "non_redistributable",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "redistributable" => Ok(Self::Redistributable),
            "attribution_required" => Ok(Self::AttributionRequired),
            "non_redistributable" => Ok(Self::NonRedistributable),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知素材许可策略“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NonRedistributableHandling {
    FailBundle,
    KeepExternalReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionResolution {
    AppendShortHash,
    AppendNumericSuffix,
    RejectCollision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollectionAction {
    Copied,
    DeduplicatedAlias,
    KeptExternalReference,
    PrunedUnused,
    SkippedCache,
    BlockedByLicense,
}

impl CollectionAction {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Copied => "copied",
            Self::DeduplicatedAlias => "deduplicated_alias",
            Self::KeptExternalReference => "kept_external_reference",
            Self::PrunedUnused => "pruned_unused",
            Self::SkippedCache => "skipped_cache",
            Self::BlockedByLicense => "blocked_by_license",
        }
    }

    pub fn parse_code(code: &str) -> Result<Self, BundleManifestError> {
        match code.trim() {
            "copied" => Ok(Self::Copied),
            "deduplicated_alias" => Ok(Self::DeduplicatedAlias),
            "kept_external_reference" => Ok(Self::KeptExternalReference),
            "pruned_unused" => Ok(Self::PrunedUnused),
            "skipped_cache" => Ok(Self::SkippedCache),
            "blocked_by_license" => Ok(Self::BlockedByLicense),
            other => Err(BundleManifestError::ParseError {
                line_number: 0,
                detail: format!("未知媒体收集动作“{other}”"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormatHint {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub duration_frames: u64,
}

impl AudioFormatHint {
    pub fn validate(&self) -> Result<(), BundleManifestError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 768_000 {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "音频采样率 {} Hz 超出允许范围（8000..=768000 Hz）",
                    self.sample_rate_hz
                ),
            });
        }
        if !matches!(self.bit_depth, 8 | 16 | 24 | 32 | 64) {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "音频位深 {} 位不在支持集合（8/16/24/32/64）内",
                    self.bit_depth
                ),
            });
        }
        if self.channels == 0 || self.channels > 128 {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!("声道数 {} 超出允许范围（1..=128）", self.channels),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectArchiveMetadata {
    pub project_id: String,
    pub project_name: String,
    pub author: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub tempo_millibpm: u32,
    pub created_utc_ms: u64,
    pub min_daw_version: String,
    pub custom_tags: BTreeMap<String, String>,
}

impl ProjectArchiveMetadata {
    pub fn validate(&self) -> Result<(), BundleManifestError> {
        if self.project_id.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "project_id".to_string(),
            });
        }
        if self.project_name.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "project_name".to_string(),
            });
        }
        if self.author.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "author".to_string(),
            });
        }
        if self.min_daw_version.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "min_daw_version".to_string(),
            });
        }
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 768_000 {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "工程采样率 {} Hz 超出允许范围（8000..=768000 Hz）",
                    self.sample_rate_hz
                ),
            });
        }
        if !matches!(self.bit_depth, 16 | 24 | 32 | 64) {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "工程位深 {} 位不在支持集合（16/24/32/64）内",
                    self.bit_depth
                ),
            });
        }
        if self.tempo_millibpm < 10_000 || self.tempo_millibpm > 999_000 {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "工程速度 {} millibpm 超出允许范围（10.000..=999.000 BPM）",
                    self.tempo_millibpm
                ),
            });
        }
        if self.custom_tags.len() > MAX_TAGS_COUNT {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!(
                    "自定义标签数量 {} 超出上限 {MAX_TAGS_COUNT}",
                    self.custom_tags.len()
                ),
            });
        }
        for (key, value) in &self.custom_tags {
            if key.trim().is_empty() || key.contains('\n') || key.contains('=') || key.contains('|')
            {
                return Err(BundleManifestError::InvalidProjectSpec {
                    detail: format!("自定义标签键“{key}”包含非法分隔符或为空"),
                });
            }
            if value.contains('\n') || value.contains('|') {
                return Err(BundleManifestError::InvalidProjectSpec {
                    detail: format!("自定义标签“{key}”的值包含非法换行或竖线字符"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFileEntry {
    pub relative_path: String,
    pub is_primary_project: bool,
    pub size_bytes: u64,
    pub digest: ContentDigest,
}

impl ProjectFileEntry {
    pub fn validate(&self) -> Result<String, BundleManifestError> {
        let normalized = normalize_and_validate_relative_path(&self.relative_path)?;
        if self.size_bytes == 0 {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!("工程文件“{normalized}”体积不能为 0 字节"),
            });
        }
        Ok(normalized)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalMediaRecord {
    pub asset_id: String,
    pub logical_name: String,
    pub source_path: String,
    pub relative_hint: Option<String>,
    pub kind: MediaAssetKind,
    pub origin: AssetLocationOrigin,
    pub size_bytes: u64,
    pub digest: ContentDigest,
    pub audio_hint: Option<AudioFormatHint>,
    pub referenced_by_active_timeline: bool,
    pub referencing_owners: BTreeSet<String>,
    pub license: AssetLicensePolicy,
    pub is_symlink: bool,
}

impl ExternalMediaRecord {
    pub fn validate(&self) -> Result<(), BundleManifestError> {
        if self.asset_id.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "asset_id".to_string(),
            });
        }
        if self.asset_id.contains('|') || self.asset_id.contains('\n') {
            return Err(BundleManifestError::InvalidProjectSpec {
                detail: format!("媒体资产标识“{}”包含非法分隔符", self.asset_id),
            });
        }
        if self.logical_name.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "logical_name".to_string(),
            });
        }
        if self.source_path.trim().is_empty() {
            return Err(BundleManifestError::EmptyField {
                field: "source_path".to_string(),
            });
        }
        if self.source_path.contains('\0') || self.source_path.contains('\n') {
            return Err(BundleManifestError::InvalidPath {
                path: self.source_path.clone(),
                reason: "源路径不能包含空字符或换行符".to_string(),
            });
        }
        if let Some(hint) = &self.relative_hint {
            let _ = normalize_and_validate_relative_path(hint)?;
        }
        if let Some(audio) = &self.audio_hint {
            audio.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaCollectionPolicy {
    pub mode: ArchiveBundleMode,
    pub layout: BundleLayoutPolicy,
    pub container: ArchiveContainerFormat,
    pub collect_external_absolute: bool,
    pub collect_shared_library: bool,
    pub collect_network_volume: bool,
    pub collect_cloud_synced: bool,
    pub prune_unused_media: bool,
    pub exclude_rebuildable_caches: bool,
    pub deduplicate_by_digest: bool,
    pub dereference_symlinks: bool,
    pub non_redistributable_handling: NonRedistributableHandling,
    pub collision_resolution: CollisionResolution,
    pub max_single_asset_bytes: Option<u64>,
    pub max_total_bundle_bytes: Option<u64>,
    pub split_volume_bytes: Option<u64>,
}

impl MediaCollectionPolicy {
    pub fn self_contained_default() -> Self {
        Self {
            mode: ArchiveBundleMode::FullSelfContained,
            layout: BundleLayoutPolicy::CategorizedSubdirs,
            container: ArchiveContainerFormat::DirectoryTree,
            collect_external_absolute: true,
            collect_shared_library: true,
            collect_network_volume: true,
            collect_cloud_synced: true,
            prune_unused_media: false,
            exclude_rebuildable_caches: true,
            deduplicate_by_digest: true,
            dereference_symlinks: true,
            non_redistributable_handling: NonRedistributableHandling::KeepExternalReference,
            collision_resolution: CollisionResolution::AppendShortHash,
            max_single_asset_bytes: None,
            max_total_bundle_bytes: None,
            split_volume_bytes: None,
        }
    }

    pub fn validate(&self) -> Result<(), BundleManifestError> {
        if let Some(single_limit) = self.max_single_asset_bytes
            && single_limit == 0
        {
            return Err(BundleManifestError::InvalidPolicy {
                detail: "单文件体积上限必须大于 0 字节".to_string(),
            });
        }
        if let Some(total_budget) = self.max_total_bundle_bytes
            && total_budget == 0
        {
            return Err(BundleManifestError::InvalidPolicy {
                detail: "归档总预算上限必须大于 0 字节".to_string(),
            });
        }
        if let (Some(single_limit), Some(total_budget)) =
            (self.max_single_asset_bytes, self.max_total_bundle_bytes)
            && single_limit > total_budget
        {
            return Err(BundleManifestError::InvalidPolicy {
                detail: format!(
                    "单文件上限 {single_limit} 字节不能大于归档总预算 {total_budget} 字节"
                ),
            });
        }
        if let Some(split_bytes) = self.split_volume_bytes {
            if split_bytes < MAX_SINGLE_VOLUME_MIN_BYTES {
                return Err(BundleManifestError::InvalidPolicy {
                    detail: format!(
                        "分卷大小 {split_bytes} 字节低于最小阈值 {MAX_SINGLE_VOLUME_MIN_BYTES} 字节"
                    ),
                });
            }
            if self.container == ArchiveContainerFormat::DirectoryTree {
                return Err(BundleManifestError::InvalidPolicy {
                    detail: "目录树封装模式不支持设置分卷大小上限".to_string(),
                });
            }
        }
        if self.mode == ArchiveBundleMode::TemplateClean && !self.prune_unused_media {
            return Err(BundleManifestError::InvalidPolicy {
                detail: "模板净室归档模式必须启用未引用媒体裁剪".to_string(),
            });
        }
        Ok(())
    }

    fn should_collect_origin(&self, origin: AssetLocationOrigin) -> bool {
        match origin {
            AssetLocationOrigin::ProjectLocal | AssetLocationOrigin::EmbeddedInline => true,
            AssetLocationOrigin::ExternalAbsolute => self.collect_external_absolute,
            AssetLocationOrigin::SharedLibrary => self.collect_shared_library,
            AssetLocationOrigin::NetworkVolume => self.collect_network_volume,
            AssetLocationOrigin::CloudSynced => self.collect_cloud_synced,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestMediaEntry {
    pub asset_id: String,
    pub logical_name: String,
    pub kind: MediaAssetKind,
    pub origin: AssetLocationOrigin,
    pub license: AssetLicensePolicy,
    pub source_path: String,
    pub archive_path: Option<String>,
    pub action: CollectionAction,
    pub size_bytes: u64,
    pub digest: ContentDigest,
    pub deduplicated_from_asset_id: Option<String>,
    pub referencing_owners: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOperation {
    pub asset_id: String,
    pub source_path: String,
    pub target_archive_path: String,
    pub size_bytes: u64,
    pub digest: ContentDigest,
    pub dereference_symlink: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleStorageSummary {
    pub project_file_count: usize,
    pub project_files_bytes: u64,
    pub collected_unique_media_count: usize,
    pub deduplicated_alias_count: usize,
    pub kept_external_count: usize,
    pub pruned_unused_count: usize,
    pub skipped_cache_count: usize,
    pub logical_media_bytes: u64,
    pub physical_media_bytes: u64,
    pub deduplicated_saved_bytes: u64,
    pub pruned_saved_bytes: u64,
    pub total_archive_bytes: u64,
    pub estimated_volume_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveBundleManifest {
    pub schema_version: ManifestSchemaVersion,
    pub mode: ArchiveBundleMode,
    pub layout: BundleLayoutPolicy,
    pub container: ArchiveContainerFormat,
    pub metadata: ProjectArchiveMetadata,
    pub project_files: BTreeMap<String, ProjectFileEntry>,
    pub media_entries: BTreeMap<String, ManifestMediaEntry>,
    pub path_rewrites: BTreeMap<String, String>,
    pub summary: BundleStorageSummary,
    pub warnings: Vec<String>,
    pub manifest_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleCollectionPlan {
    pub manifest: ArchiveBundleManifest,
    pub copy_operations: Vec<CopyOperation>,
    pub pruned_asset_ids: BTreeSet<String>,
    pub external_reference_asset_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualFileSnapshot {
    pub size_bytes: u64,
    pub digest: ContentDigest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityAuditReport {
    pub is_valid: bool,
    pub manifest_digest_matched: bool,
    pub missing_paths: BTreeSet<String>,
    pub extra_paths: BTreeSet<String>,
    pub size_mismatches: BTreeMap<String, (u64, u64)>,
    pub digest_mismatches: BTreeMap<String, (String, String)>,
    pub dangling_rewrites: BTreeMap<String, String>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDiffReport {
    pub added_paths: BTreeSet<String>,
    pub modified_paths: BTreeSet<String>,
    pub removed_paths: BTreeSet<String>,
    pub unchanged_paths: BTreeSet<String>,
    pub delta_transfer_bytes: u64,
}

pub struct BundleManifestPlanner {
    metadata: ProjectArchiveMetadata,
    policy: MediaCollectionPolicy,
    project_files: BTreeMap<String, ProjectFileEntry>,
    media_records: BTreeMap<String, ExternalMediaRecord>,
}

impl BundleManifestPlanner {
    pub fn new(
        metadata: ProjectArchiveMetadata,
        policy: MediaCollectionPolicy,
    ) -> Result<Self, BundleManifestError> {
        metadata.validate()?;
        policy.validate()?;
        Ok(Self {
            metadata,
            policy,
            project_files: BTreeMap::new(),
            media_records: BTreeMap::new(),
        })
    }

    pub fn add_project_file(
        &mut self,
        mut entry: ProjectFileEntry,
    ) -> Result<(), BundleManifestError> {
        let normalized = entry.validate()?;
        entry.relative_path = normalized.clone();
        if self.project_files.contains_key(&normalized) {
            return Err(BundleManifestError::DuplicateArchivePath {
                archive_path: normalized,
            });
        }
        self.project_files.insert(normalized, entry);
        Ok(())
    }

    pub fn add_media_record(
        &mut self,
        record: ExternalMediaRecord,
    ) -> Result<(), BundleManifestError> {
        record.validate()?;
        if self.media_records.contains_key(&record.asset_id) {
            return Err(BundleManifestError::DuplicateAssetId {
                asset_id: record.asset_id,
            });
        }
        self.media_records.insert(record.asset_id.clone(), record);
        Ok(())
    }

    pub fn build_plan(&self) -> Result<BundleCollectionPlan, BundleManifestError> {
        let has_primary = self.project_files.values().any(|f| f.is_primary_project);
        if !has_primary {
            return Err(BundleManifestError::MissingRequiredProjectFile);
        }

        let mut occupied_paths: BTreeSet<String> = BTreeSet::new();
        let mut lower_path_owner: BTreeMap<String, String> = BTreeMap::new();
        let mut project_files_bytes: u64 = 0;

        for (rel_path, pf) in &self.project_files {
            register_archive_path(&mut occupied_paths, &mut lower_path_owner, rel_path)?;
            project_files_bytes = project_files_bytes.saturating_add(pf.size_bytes);
        }

        let mut digest_to_archive_path: BTreeMap<(DigestAlgorithm, String), (String, String)> =
            BTreeMap::new();
        let mut media_entries: BTreeMap<String, ManifestMediaEntry> = BTreeMap::new();
        let mut path_rewrites: BTreeMap<String, String> = BTreeMap::new();
        let mut copy_operations: Vec<CopyOperation> = Vec::new();
        let mut pruned_asset_ids: BTreeSet<String> = BTreeSet::new();
        let mut external_reference_asset_ids: BTreeSet<String> = BTreeSet::new();
        let mut warnings: Vec<String> = Vec::new();

        let mut collected_unique_media_count: usize = 0;
        let mut deduplicated_alias_count: usize = 0;
        let mut kept_external_count: usize = 0;
        let mut pruned_unused_count: usize = 0;
        let mut skipped_cache_count: usize = 0;
        let mut logical_media_bytes: u64 = 0;
        let mut physical_media_bytes: u64 = 0;
        let mut deduplicated_saved_bytes: u64 = 0;
        let mut pruned_saved_bytes: u64 = 0;

        for record in self.media_records.values() {
            if self.policy.exclude_rebuildable_caches && record.kind.is_rebuildable_cache() {
                skipped_cache_count += 1;
                pruned_saved_bytes = pruned_saved_bytes.saturating_add(record.size_bytes);
                media_entries.insert(
                    record.asset_id.clone(),
                    ManifestMediaEntry {
                        asset_id: record.asset_id.clone(),
                        logical_name: record.logical_name.clone(),
                        kind: record.kind,
                        origin: record.origin,
                        license: record.license,
                        source_path: record.source_path.clone(),
                        archive_path: None,
                        action: CollectionAction::SkippedCache,
                        size_bytes: record.size_bytes,
                        digest: record.digest.clone(),
                        deduplicated_from_asset_id: None,
                        referencing_owners: record.referencing_owners.clone(),
                    },
                );
                continue;
            }

            let is_active =
                record.referenced_by_active_timeline || !record.referencing_owners.is_empty();
            let should_prune_unused = self.policy.prune_unused_media
                || self.policy.mode == ArchiveBundleMode::MinimalActiveOnly
                || self.policy.mode == ArchiveBundleMode::TemplateClean;

            if should_prune_unused && !is_active {
                pruned_unused_count += 1;
                pruned_saved_bytes = pruned_saved_bytes.saturating_add(record.size_bytes);
                pruned_asset_ids.insert(record.asset_id.clone());
                media_entries.insert(
                    record.asset_id.clone(),
                    ManifestMediaEntry {
                        asset_id: record.asset_id.clone(),
                        logical_name: record.logical_name.clone(),
                        kind: record.kind,
                        origin: record.origin,
                        license: record.license,
                        source_path: record.source_path.clone(),
                        archive_path: None,
                        action: CollectionAction::PrunedUnused,
                        size_bytes: record.size_bytes,
                        digest: record.digest.clone(),
                        deduplicated_from_asset_id: None,
                        referencing_owners: record.referencing_owners.clone(),
                    },
                );
                continue;
            }

            if !self.policy.should_collect_origin(record.origin) {
                kept_external_count += 1;
                external_reference_asset_ids.insert(record.asset_id.clone());
                warnings.push(format!(
                    "媒体资产“{}”位于外部来源（{}），按策略保留原始外部引用",
                    record.asset_id,
                    record.origin.as_code()
                ));
                media_entries.insert(
                    record.asset_id.clone(),
                    ManifestMediaEntry {
                        asset_id: record.asset_id.clone(),
                        logical_name: record.logical_name.clone(),
                        kind: record.kind,
                        origin: record.origin,
                        license: record.license,
                        source_path: record.source_path.clone(),
                        archive_path: None,
                        action: CollectionAction::KeptExternalReference,
                        size_bytes: record.size_bytes,
                        digest: record.digest.clone(),
                        deduplicated_from_asset_id: None,
                        referencing_owners: record.referencing_owners.clone(),
                    },
                );
                continue;
            }

            if record.license == AssetLicensePolicy::NonRedistributable {
                match self.policy.non_redistributable_handling {
                    NonRedistributableHandling::FailBundle => {
                        return Err(BundleManifestError::LicenseRedistributionBlocked {
                            asset_id: record.asset_id.clone(),
                            logical_name: record.logical_name.clone(),
                        });
                    }
                    NonRedistributableHandling::KeepExternalReference => {
                        kept_external_count += 1;
                        external_reference_asset_ids.insert(record.asset_id.clone());
                        warnings.push(format!(
                            "媒体资产“{}”（{}）受不可再分发许可限制，已降级为外部路径引用",
                            record.asset_id, record.logical_name
                        ));
                        media_entries.insert(
                            record.asset_id.clone(),
                            ManifestMediaEntry {
                                asset_id: record.asset_id.clone(),
                                logical_name: record.logical_name.clone(),
                                kind: record.kind,
                                origin: record.origin,
                                license: record.license,
                                source_path: record.source_path.clone(),
                                archive_path: None,
                                action: CollectionAction::BlockedByLicense,
                                size_bytes: record.size_bytes,
                                digest: record.digest.clone(),
                                deduplicated_from_asset_id: None,
                                referencing_owners: record.referencing_owners.clone(),
                            },
                        );
                        continue;
                    }
                }
            }

            if let Some(single_limit) = self.policy.max_single_asset_bytes
                && record.size_bytes > single_limit
            {
                return Err(BundleManifestError::AssetSizeLimitExceeded {
                    asset_id: record.asset_id.clone(),
                    size_bytes: record.size_bytes,
                    limit_bytes: single_limit,
                });
            }

            if record.is_symlink && !self.policy.dereference_symlinks {
                warnings.push(format!(
                    "媒体资产“{}”为符号链接且策略未启用解引用，跨平台还原可能失效",
                    record.asset_id
                ));
            }

            if record.license == AssetLicensePolicy::AttributionRequired {
                warnings.push(format!(
                    "媒体资产“{}”（{}）需在交付说明中保留署名信息",
                    record.asset_id, record.logical_name
                ));
            }

            logical_media_bytes = logical_media_bytes.saturating_add(record.size_bytes);

            let digest_key = (record.digest.algorithm, record.digest.hex_value.clone());
            if self.policy.deduplicate_by_digest
                && let Some((canonical_asset_id, canonical_path)) =
                    digest_to_archive_path.get(&digest_key)
            {
                deduplicated_alias_count += 1;
                deduplicated_saved_bytes =
                    deduplicated_saved_bytes.saturating_add(record.size_bytes);
                path_rewrites.insert(record.source_path.clone(), canonical_path.clone());
                media_entries.insert(
                    record.asset_id.clone(),
                    ManifestMediaEntry {
                        asset_id: record.asset_id.clone(),
                        logical_name: record.logical_name.clone(),
                        kind: record.kind,
                        origin: record.origin,
                        license: record.license,
                        source_path: record.source_path.clone(),
                        archive_path: Some(canonical_path.clone()),
                        action: CollectionAction::DeduplicatedAlias,
                        size_bytes: record.size_bytes,
                        digest: record.digest.clone(),
                        deduplicated_from_asset_id: Some(canonical_asset_id.clone()),
                        referencing_owners: record.referencing_owners.clone(),
                    },
                );
                continue;
            }

            let target_path = compute_target_archive_path(
                record,
                self.policy.layout,
                self.policy.collision_resolution,
                &occupied_paths,
                &lower_path_owner,
            )?;
            register_archive_path(&mut occupied_paths, &mut lower_path_owner, &target_path)?;

            collected_unique_media_count += 1;
            physical_media_bytes = physical_media_bytes.saturating_add(record.size_bytes);
            digest_to_archive_path
                .insert(digest_key, (record.asset_id.clone(), target_path.clone()));
            path_rewrites.insert(record.source_path.clone(), target_path.clone());
            copy_operations.push(CopyOperation {
                asset_id: record.asset_id.clone(),
                source_path: record.source_path.clone(),
                target_archive_path: target_path.clone(),
                size_bytes: record.size_bytes,
                digest: record.digest.clone(),
                dereference_symlink: record.is_symlink && self.policy.dereference_symlinks,
            });
            media_entries.insert(
                record.asset_id.clone(),
                ManifestMediaEntry {
                    asset_id: record.asset_id.clone(),
                    logical_name: record.logical_name.clone(),
                    kind: record.kind,
                    origin: record.origin,
                    license: record.license,
                    source_path: record.source_path.clone(),
                    archive_path: Some(target_path),
                    action: CollectionAction::Copied,
                    size_bytes: record.size_bytes,
                    digest: record.digest.clone(),
                    deduplicated_from_asset_id: None,
                    referencing_owners: record.referencing_owners.clone(),
                },
            );
        }

        let total_archive_bytes = project_files_bytes.saturating_add(physical_media_bytes);
        if let Some(budget_bytes) = self.policy.max_total_bundle_bytes
            && total_archive_bytes > budget_bytes
        {
            return Err(BundleManifestError::BundleBudgetExceeded {
                total_bytes: total_archive_bytes,
                budget_bytes,
            });
        }

        let estimated_volume_count = match self.policy.split_volume_bytes {
            Some(split_size) if split_size > 0 => {
                let count = total_archive_bytes.div_ceil(split_size).max(1);
                match u32::try_from(count) {
                    Ok(v) => v,
                    Err(_) => u32::MAX,
                }
            }
            _ => 1,
        };

        let summary = BundleStorageSummary {
            project_file_count: self.project_files.len(),
            project_files_bytes,
            collected_unique_media_count,
            deduplicated_alias_count,
            kept_external_count,
            pruned_unused_count,
            skipped_cache_count,
            logical_media_bytes,
            physical_media_bytes,
            deduplicated_saved_bytes,
            pruned_saved_bytes,
            total_archive_bytes,
            estimated_volume_count,
        };

        let mut manifest = ArchiveBundleManifest {
            schema_version: ManifestSchemaVersion::current(),
            mode: self.policy.mode,
            layout: self.policy.layout,
            container: self.policy.container,
            metadata: self.metadata.clone(),
            project_files: self.project_files.clone(),
            media_entries,
            path_rewrites,
            summary,
            warnings,
            manifest_digest: String::new(),
        };
        manifest.manifest_digest = compute_manifest_digest(&manifest);

        Ok(BundleCollectionPlan {
            manifest,
            copy_operations,
            pruned_asset_ids,
            external_reference_asset_ids,
        })
    }
}

pub fn normalize_and_validate_relative_path(raw: &str) -> Result<String, BundleManifestError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: "相对路径不能为空".to_string(),
        });
    }
    if trimmed.contains('\0') || trimmed.contains('\n') || trimmed.contains('\r') {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: "路径不能包含空字符或换行符".to_string(),
        });
    }
    let unified = trimmed.replace('\\', "/");
    if unified.starts_with('/') {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: "包内路径必须为相对路径，不能以斜杠开头".to_string(),
        });
    }
    if has_windows_drive_prefix(&unified) {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: "包内路径不能包含盘符前缀".to_string(),
        });
    }

    let mut clean_segments: Vec<String> = Vec::new();
    for segment in unified.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(BundleManifestError::InvalidPath {
                path: raw.to_string(),
                reason: "包内路径禁止包含上级目录穿越段“..”".to_string(),
            });
        }
        validate_path_segment(raw, segment)?;
        clean_segments.push(segment.to_string());
    }

    if clean_segments.is_empty() {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: "归一化后的相对路径为空".to_string(),
        });
    }

    let normalized = clean_segments.join("/");
    if normalized.len() > MAX_RELATIVE_PATH_LEN {
        return Err(BundleManifestError::InvalidPath {
            path: raw.to_string(),
            reason: format!(
                "路径长度 {} 超出跨平台上限 {MAX_RELATIVE_PATH_LEN}",
                normalized.len()
            ),
        });
    }
    Ok(normalized)
}

fn has_windows_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn validate_path_segment(full_path: &str, segment: &str) -> Result<(), BundleManifestError> {
    if segment.len() > MAX_FILENAME_LEN {
        return Err(BundleManifestError::InvalidPath {
            path: full_path.to_string(),
            reason: format!(
                "路径段“{segment}”长度 {} 超出上限 {MAX_FILENAME_LEN}",
                segment.len()
            ),
        });
    }
    if segment.ends_with(' ') || segment.ends_with('.') {
        return Err(BundleManifestError::InvalidPath {
            path: full_path.to_string(),
            reason: format!("路径段“{segment}”不能以空格或点号结尾"),
        });
    }
    for ch in segment.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') || ch.is_control() {
            return Err(BundleManifestError::InvalidPath {
                path: full_path.to_string(),
                reason: format!("路径段“{segment}”包含跨平台非法字符“{ch}”"),
            });
        }
    }
    let stem_part = match segment.split('.').next() {
        Some(first) => first,
        None => segment,
    };
    let stem_upper = stem_part.to_ascii_uppercase();
    if is_reserved_windows_name(&stem_upper) {
        return Err(BundleManifestError::InvalidPath {
            path: full_path.to_string(),
            reason: format!("路径段“{segment}”命中系统保留设备名"),
        });
    }
    Ok(())
}

fn is_reserved_windows_name(upper_stem: &str) -> bool {
    matches!(
        upper_stem,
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

fn register_archive_path(
    occupied_paths: &mut BTreeSet<String>,
    lower_path_owner: &mut BTreeMap<String, String>,
    path: &str,
) -> Result<(), BundleManifestError> {
    if occupied_paths.contains(path) {
        return Err(BundleManifestError::DuplicateArchivePath {
            archive_path: path.to_string(),
        });
    }
    let lower = path.to_ascii_lowercase();
    if let Some(existing) = lower_path_owner.get(&lower) {
        return Err(BundleManifestError::CaseInsensitivePathCollision {
            first_path: existing.clone(),
            second_path: path.to_string(),
        });
    }
    occupied_paths.insert(path.to_string());
    lower_path_owner.insert(lower, path.to_string());
    Ok(())
}

fn extract_filename_from_source(source_path: &str, fallback_name: &str) -> String {
    let unified = source_path.replace('\\', "/");
    let candidate = match unified.rsplit('/').find(|s| !s.is_empty()) {
        Some(found) => found,
        None => fallback_name,
    };
    sanitize_filename(candidate)
}

fn sanitize_filename(raw: &str) -> String {
    let mut cleaned = String::new();
    for ch in raw.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/' | '\\') || ch.is_control() {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim_end_matches([' ', '.']).trim();
    if trimmed.is_empty() {
        return "media_asset.bin".to_string();
    }
    let stem_part = match trimmed.split('.').next() {
        Some(first) => first,
        None => trimmed,
    };
    let stem_upper = stem_part.to_ascii_uppercase();
    if is_reserved_windows_name(&stem_upper) {
        format!("asset_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn split_filename_stem_ext(filename: &str) -> (&str, Option<&str>) {
    if let Some(dot_idx) = filename.rfind('.')
        && dot_idx > 0
        && dot_idx + 1 < filename.len()
    {
        return (&filename[..dot_idx], Some(&filename[dot_idx + 1..]));
    }
    (filename, None)
}

fn compute_target_archive_path(
    record: &ExternalMediaRecord,
    layout: BundleLayoutPolicy,
    collision_resolution: CollisionResolution,
    occupied_paths: &BTreeSet<String>,
    lower_path_owner: &BTreeMap<String, String>,
) -> Result<String, BundleManifestError> {
    let base_filename = extract_filename_from_source(&record.source_path, &record.logical_name);
    let initial_candidate = match layout {
        BundleLayoutPolicy::FlatMediaDir => format!("media/{base_filename}"),
        BundleLayoutPolicy::CategorizedSubdirs => {
            format!("media/{}/{base_filename}", record.kind.subdir_name())
        }
        BundleLayoutPolicy::MirrorRelativeTree => match &record.relative_hint {
            Some(hint) => {
                let norm = normalize_and_validate_relative_path(hint)?;
                format!("media/{norm}")
            }
            None => format!("media/{}/{base_filename}", record.kind.subdir_name()),
        },
        BundleLayoutPolicy::ContentAddressed => {
            let (_, ext_opt) = split_filename_stem_ext(&base_filename);
            let shard = &record.digest.hex_value[..2];
            match ext_opt {
                Some(ext) => format!("objects/{shard}/{}.{ext}", record.digest.hex_value),
                None => format!("objects/{shard}/{}", record.digest.hex_value),
            }
        }
    };

    let normalized_initial = normalize_and_validate_relative_path(&initial_candidate)?;
    if !has_path_conflict(&normalized_initial, occupied_paths, lower_path_owner) {
        return Ok(normalized_initial);
    }

    match collision_resolution {
        CollisionResolution::RejectCollision => {
            let lower = normalized_initial.to_ascii_lowercase();
            if occupied_paths.contains(&normalized_initial) {
                Err(BundleManifestError::DuplicateArchivePath {
                    archive_path: normalized_initial,
                })
            } else {
                let first = match lower_path_owner.get(&lower) {
                    Some(existing) => existing.clone(),
                    None => normalized_initial.clone(),
                };
                Err(BundleManifestError::CaseInsensitivePathCollision {
                    first_path: first,
                    second_path: normalized_initial,
                })
            }
        }
        CollisionResolution::AppendShortHash => {
            let (dir_prefix, file_part) = split_parent_and_name(&normalized_initial);
            let (stem, ext_opt) = split_filename_stem_ext(file_part);
            let short_hash = record.digest.short_prefix();
            let candidate = build_suffixed_path(dir_prefix, stem, short_hash, ext_opt);
            let normalized = normalize_and_validate_relative_path(&candidate)?;
            if !has_path_conflict(&normalized, occupied_paths, lower_path_owner) {
                return Ok(normalized);
            }
            find_numeric_non_conflicting_path(
                dir_prefix,
                &format!("{stem}_{short_hash}"),
                ext_opt,
                occupied_paths,
                lower_path_owner,
            )
        }
        CollisionResolution::AppendNumericSuffix => {
            let (dir_prefix, file_part) = split_parent_and_name(&normalized_initial);
            let (stem, ext_opt) = split_filename_stem_ext(file_part);
            find_numeric_non_conflicting_path(
                dir_prefix,
                stem,
                ext_opt,
                occupied_paths,
                lower_path_owner,
            )
        }
    }
}

fn has_path_conflict(
    candidate: &str,
    occupied_paths: &BTreeSet<String>,
    lower_path_owner: &BTreeMap<String, String>,
) -> bool {
    occupied_paths.contains(candidate)
        || lower_path_owner.contains_key(&candidate.to_ascii_lowercase())
}

fn split_parent_and_name(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", path),
    }
}

fn build_suffixed_path(
    dir_prefix: &str,
    stem: &str,
    suffix: &str,
    ext_opt: Option<&str>,
) -> String {
    let filename = match ext_opt {
        Some(ext) => format!("{stem}_{suffix}.{ext}"),
        None => format!("{stem}_{suffix}"),
    };
    if dir_prefix.is_empty() {
        filename
    } else {
        format!("{dir_prefix}/{filename}")
    }
}

fn find_numeric_non_conflicting_path(
    dir_prefix: &str,
    stem: &str,
    ext_opt: Option<&str>,
    occupied_paths: &BTreeSet<String>,
    lower_path_owner: &BTreeMap<String, String>,
) -> Result<String, BundleManifestError> {
    for index in 2..=9999u32 {
        let suffix = index.to_string();
        let candidate = build_suffixed_path(dir_prefix, stem, &suffix, ext_opt);
        let normalized = normalize_and_validate_relative_path(&candidate)?;
        if !has_path_conflict(&normalized, occupied_paths, lower_path_owner) {
            return Ok(normalized);
        }
    }
    Err(BundleManifestError::DuplicateArchivePath {
        archive_path: build_suffixed_path(dir_prefix, stem, "overflow", ext_opt),
    })
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    format!("{hash:016x}")
}

pub fn compute_manifest_digest(manifest: &ArchiveBundleManifest) -> String {
    let body = serialize_manifest_body_without_digest(manifest);
    format!("bundle-manifest-fnv1a64:{}", fnv1a_64_hex(body.as_bytes()))
}

fn serialize_manifest_body_without_digest(manifest: &ArchiveBundleManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!("schema={}\n", manifest.schema_version.as_text()));
    out.push_str(&format!("mode={}\n", manifest.mode.as_code()));
    out.push_str(&format!("layout={}\n", manifest.layout.as_code()));
    out.push_str(&format!("container={}\n", manifest.container.as_code()));
    out.push_str(&format!("project_id={}\n", manifest.metadata.project_id));
    out.push_str(&format!(
        "project_name={}\n",
        manifest.metadata.project_name
    ));
    out.push_str(&format!("author={}\n", manifest.metadata.author));
    out.push_str(&format!(
        "sample_rate_hz={}\n",
        manifest.metadata.sample_rate_hz
    ));
    out.push_str(&format!("bit_depth={}\n", manifest.metadata.bit_depth));
    out.push_str(&format!(
        "tempo_millibpm={}\n",
        manifest.metadata.tempo_millibpm
    ));
    out.push_str(&format!(
        "created_utc_ms={}\n",
        manifest.metadata.created_utc_ms
    ));
    out.push_str(&format!(
        "min_daw_version={}\n",
        manifest.metadata.min_daw_version
    ));
    for (k, v) in &manifest.metadata.custom_tags {
        out.push_str(&format!("tag={k}={v}\n"));
    }
    for pf in manifest.project_files.values() {
        out.push_str(&format!(
            "project_file={}|{}|{}|{}\n",
            pf.relative_path,
            if pf.is_primary_project { "1" } else { "0" },
            pf.size_bytes,
            pf.digest.as_tagged_string()
        ));
    }
    for entry in manifest.media_entries.values() {
        let archive_field = match entry.archive_path.as_deref() {
            Some(p) => p,
            None => "-",
        };
        let dedup_field = match entry.deduplicated_from_asset_id.as_deref() {
            Some(id) => id,
            None => "-",
        };
        let owners_joined = entry
            .referencing_owners
            .iter()
            .cloned()
            .collect::<Vec<String>>()
            .join(",");
        out.push_str(&format!(
            "media={}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            entry.asset_id,
            entry.logical_name,
            entry.kind.as_code(),
            entry.origin.as_code(),
            entry.license.as_code(),
            entry.source_path,
            archive_field,
            entry.action.as_code(),
            entry.size_bytes,
            entry.digest.as_tagged_string(),
            dedup_field,
            owners_joined
        ));
    }
    for (src, dst) in &manifest.path_rewrites {
        out.push_str(&format!("rewrite={src}|{dst}\n"));
    }
    for warning in &manifest.warnings {
        out.push_str(&format!("warning={warning}\n"));
    }
    out.push_str(&format!(
        "summary={}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
        manifest.summary.project_file_count,
        manifest.summary.project_files_bytes,
        manifest.summary.collected_unique_media_count,
        manifest.summary.deduplicated_alias_count,
        manifest.summary.kept_external_count,
        manifest.summary.pruned_unused_count,
        manifest.summary.skipped_cache_count,
        manifest.summary.logical_media_bytes,
        manifest.summary.physical_media_bytes,
        manifest.summary.deduplicated_saved_bytes,
        manifest.summary.pruned_saved_bytes,
        manifest.summary.total_archive_bytes,
        manifest.summary.estimated_volume_count
    ));
    out
}

pub fn serialize_manifest(manifest: &ArchiveBundleManifest) -> String {
    let mut text = serialize_manifest_body_without_digest(manifest);
    text.push_str(&format!("manifest_digest={}\n", manifest.manifest_digest));
    text
}

pub fn parse_manifest(raw: &str) -> Result<ArchiveBundleManifest, BundleManifestError> {
    let mut schema_version: Option<ManifestSchemaVersion> = None;
    let mut mode: Option<ArchiveBundleMode> = None;
    let mut layout: Option<BundleLayoutPolicy> = None;
    let mut container: Option<ArchiveContainerFormat> = None;
    let mut project_id = String::new();
    let mut project_name = String::new();
    let mut author = String::new();
    let mut sample_rate_hz: Option<u32> = None;
    let mut bit_depth: Option<u16> = None;
    let mut tempo_millibpm: Option<u32> = None;
    let mut created_utc_ms: Option<u64> = None;
    let mut min_daw_version = String::new();
    let mut custom_tags: BTreeMap<String, String> = BTreeMap::new();
    let mut project_files: BTreeMap<String, ProjectFileEntry> = BTreeMap::new();
    let mut media_entries: BTreeMap<String, ManifestMediaEntry> = BTreeMap::new();
    let mut path_rewrites: BTreeMap<String, String> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut summary: Option<BundleStorageSummary> = None;
    let mut manifest_digest = String::new();

    for (idx, line) in raw.lines().enumerate() {
        let line_number = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            return Err(BundleManifestError::ParseError {
                line_number,
                detail: "缺少键值分隔符“=”".to_string(),
            });
        };
        match key {
            "schema" => {
                schema_version = Some(ManifestSchemaVersion::parse(val).map_err(|err| {
                    BundleManifestError::ParseError {
                        line_number,
                        detail: err.to_string(),
                    }
                })?);
            }
            "mode" => {
                mode = Some(ArchiveBundleMode::parse_code(val).map_err(|err| {
                    BundleManifestError::ParseError {
                        line_number,
                        detail: err.to_string(),
                    }
                })?);
            }
            "layout" => {
                layout = Some(BundleLayoutPolicy::parse_code(val).map_err(|err| {
                    BundleManifestError::ParseError {
                        line_number,
                        detail: err.to_string(),
                    }
                })?);
            }
            "container" => {
                container = Some(ArchiveContainerFormat::parse_code(val).map_err(|err| {
                    BundleManifestError::ParseError {
                        line_number,
                        detail: err.to_string(),
                    }
                })?);
            }
            "project_id" => project_id = val.to_string(),
            "project_name" => project_name = val.to_string(),
            "author" => author = val.to_string(),
            "sample_rate_hz" => {
                sample_rate_hz =
                    Some(
                        val.parse::<u32>()
                            .map_err(|_| BundleManifestError::ParseError {
                                line_number,
                                detail: format!("采样率“{val}”不是有效整数"),
                            })?,
                    );
            }
            "bit_depth" => {
                bit_depth =
                    Some(
                        val.parse::<u16>()
                            .map_err(|_| BundleManifestError::ParseError {
                                line_number,
                                detail: format!("位深“{val}”不是有效整数"),
                            })?,
                    );
            }
            "tempo_millibpm" => {
                tempo_millibpm =
                    Some(
                        val.parse::<u32>()
                            .map_err(|_| BundleManifestError::ParseError {
                                line_number,
                                detail: format!("速度“{val}”不是有效整数"),
                            })?,
                    );
            }
            "created_utc_ms" => {
                created_utc_ms =
                    Some(
                        val.parse::<u64>()
                            .map_err(|_| BundleManifestError::ParseError {
                                line_number,
                                detail: format!("创建时间戳“{val}”不是有效整数"),
                            })?,
                    );
            }
            "min_daw_version" => min_daw_version = val.to_string(),
            "tag" => {
                let Some((tk, tv)) = val.split_once('=') else {
                    return Err(BundleManifestError::ParseError {
                        line_number,
                        detail: "标签条目缺少键值分隔符“=”".to_string(),
                    });
                };
                custom_tags.insert(tk.to_string(), tv.to_string());
            }
            "project_file" => {
                let cols: Vec<&str> = val.split('|').collect();
                if cols.len() != 4 {
                    return Err(BundleManifestError::ParseError {
                        line_number,
                        detail: "工程文件记录列数必须为 4".to_string(),
                    });
                }
                let rel_path = normalize_and_validate_relative_path(cols[0])?;
                let is_primary_project = match cols[1] {
                    "1" => true,
                    "0" => false,
                    other => {
                        return Err(BundleManifestError::ParseError {
                            line_number,
                            detail: format!("主工程标记“{other}”必须为 0 或 1"),
                        });
                    }
                };
                let size_bytes =
                    cols[2]
                        .parse::<u64>()
                        .map_err(|_| BundleManifestError::ParseError {
                            line_number,
                            detail: format!("工程文件体积“{}”非法", cols[2]),
                        })?;
                let digest = ContentDigest::parse_tagged(&rel_path, cols[3])?;
                project_files.insert(
                    rel_path.clone(),
                    ProjectFileEntry {
                        relative_path: rel_path,
                        is_primary_project,
                        size_bytes,
                        digest,
                    },
                );
            }
            "media" => {
                let cols: Vec<&str> = val.split('|').collect();
                if cols.len() != 12 {
                    return Err(BundleManifestError::ParseError {
                        line_number,
                        detail: "媒体条目列数必须为 12".to_string(),
                    });
                }
                let asset_id = cols[0].to_string();
                let logical_name = cols[1].to_string();
                let kind = MediaAssetKind::parse_code(cols[2])?;
                let origin = AssetLocationOrigin::parse_code(cols[3])?;
                let license = AssetLicensePolicy::parse_code(cols[4])?;
                let source_path = cols[5].to_string();
                let archive_path = if cols[6] == "-" {
                    None
                } else {
                    Some(normalize_and_validate_relative_path(cols[6])?)
                };
                let action = CollectionAction::parse_code(cols[7])?;
                let size_bytes =
                    cols[8]
                        .parse::<u64>()
                        .map_err(|_| BundleManifestError::ParseError {
                            line_number,
                            detail: format!("媒体体积“{}”非法", cols[8]),
                        })?;
                let digest = ContentDigest::parse_tagged(&asset_id, cols[9])?;
                let deduplicated_from_asset_id = if cols[10] == "-" {
                    None
                } else {
                    Some(cols[10].to_string())
                };
                let mut referencing_owners = BTreeSet::new();
                if !cols[11].is_empty() {
                    for owner in cols[11].split(',') {
                        if !owner.is_empty() {
                            referencing_owners.insert(owner.to_string());
                        }
                    }
                }
                media_entries.insert(
                    asset_id.clone(),
                    ManifestMediaEntry {
                        asset_id,
                        logical_name,
                        kind,
                        origin,
                        license,
                        source_path,
                        archive_path,
                        action,
                        size_bytes,
                        digest,
                        deduplicated_from_asset_id,
                        referencing_owners,
                    },
                );
            }
            "rewrite" => {
                let Some((src, dst)) = val.split_once('|') else {
                    return Err(BundleManifestError::ParseError {
                        line_number,
                        detail: "路径重写条目缺少竖线分隔符".to_string(),
                    });
                };
                let norm_dst = normalize_and_validate_relative_path(dst)?;
                path_rewrites.insert(src.to_string(), norm_dst);
            }
            "warning" => warnings.push(val.to_string()),
            "summary" => {
                let cols: Vec<&str> = val.split('|').collect();
                if cols.len() != 13 {
                    return Err(BundleManifestError::ParseError {
                        line_number,
                        detail: "存储汇总列数必须为 13".to_string(),
                    });
                }
                summary = Some(BundleStorageSummary {
                    project_file_count: parse_usize_col(cols[0], line_number)?,
                    project_files_bytes: parse_u64_col(cols[1], line_number)?,
                    collected_unique_media_count: parse_usize_col(cols[2], line_number)?,
                    deduplicated_alias_count: parse_usize_col(cols[3], line_number)?,
                    kept_external_count: parse_usize_col(cols[4], line_number)?,
                    pruned_unused_count: parse_usize_col(cols[5], line_number)?,
                    skipped_cache_count: parse_usize_col(cols[6], line_number)?,
                    logical_media_bytes: parse_u64_col(cols[7], line_number)?,
                    physical_media_bytes: parse_u64_col(cols[8], line_number)?,
                    deduplicated_saved_bytes: parse_u64_col(cols[9], line_number)?,
                    pruned_saved_bytes: parse_u64_col(cols[10], line_number)?,
                    total_archive_bytes: parse_u64_col(cols[11], line_number)?,
                    estimated_volume_count: parse_u32_col(cols[12], line_number)?,
                });
            }
            "manifest_digest" => manifest_digest = val.to_string(),
            other => {
                return Err(BundleManifestError::ParseError {
                    line_number,
                    detail: format!("无法识别的清单字段“{other}”"),
                });
            }
        }
    }

    let metadata = ProjectArchiveMetadata {
        project_id,
        project_name,
        author,
        sample_rate_hz: sample_rate_hz.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少工程采样率字段 sample_rate_hz".to_string(),
        })?,
        bit_depth: bit_depth.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少工程位深字段 bit_depth".to_string(),
        })?,
        tempo_millibpm: tempo_millibpm.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少工程速度字段 tempo_millibpm".to_string(),
        })?,
        created_utc_ms: created_utc_ms.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少创建时间戳字段 created_utc_ms".to_string(),
        })?,
        min_daw_version,
        custom_tags,
    };
    metadata.validate()?;

    let manifest = ArchiveBundleManifest {
        schema_version: schema_version.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少规范版本字段 schema".to_string(),
        })?,
        mode: mode.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少归档模式字段 mode".to_string(),
        })?,
        layout: layout.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少目录布局策略字段 layout".to_string(),
        })?,
        container: container.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少容器格式字段 container".to_string(),
        })?,
        metadata,
        project_files,
        media_entries,
        path_rewrites,
        summary: summary.ok_or_else(|| BundleManifestError::ParseError {
            line_number: 0,
            detail: "缺少存储汇总字段 summary".to_string(),
        })?,
        warnings,
        manifest_digest,
    };

    let computed_digest = compute_manifest_digest(&manifest);
    if manifest.manifest_digest != computed_digest {
        return Err(BundleManifestError::IntegrityCheckFailed {
            detail: format!(
                "清单自校验摘要不匹配：声明为“{}”，重算为“{}”",
                manifest.manifest_digest, computed_digest
            ),
        });
    }

    Ok(manifest)
}

fn parse_usize_col(raw: &str, line_number: usize) -> Result<usize, BundleManifestError> {
    raw.parse::<usize>()
        .map_err(|_| BundleManifestError::ParseError {
            line_number,
            detail: format!("汇总结算数字段“{raw}”不是有效非负整数"),
        })
}

fn parse_u64_col(raw: &str, line_number: usize) -> Result<u64, BundleManifestError> {
    raw.parse::<u64>()
        .map_err(|_| BundleManifestError::ParseError {
            line_number,
            detail: format!("汇总字节数字段“{raw}”不是有效非负整数"),
        })
}

fn parse_u32_col(raw: &str, line_number: usize) -> Result<u32, BundleManifestError> {
    raw.parse::<u32>()
        .map_err(|_| BundleManifestError::ParseError {
            line_number,
            detail: format!("分卷数量字段“{raw}”不是有效正整数"),
        })
}

pub fn declared_physical_files(
    manifest: &ArchiveBundleManifest,
) -> BTreeMap<String, ActualFileSnapshot> {
    let mut declared: BTreeMap<String, ActualFileSnapshot> = BTreeMap::new();
    for (path, pf) in &manifest.project_files {
        declared.insert(
            path.clone(),
            ActualFileSnapshot {
                size_bytes: pf.size_bytes,
                digest: pf.digest.clone(),
            },
        );
    }
    for entry in manifest.media_entries.values() {
        if entry.action == CollectionAction::Copied
            && let Some(path) = &entry.archive_path
        {
            declared.insert(
                path.clone(),
                ActualFileSnapshot {
                    size_bytes: entry.size_bytes,
                    digest: entry.digest.clone(),
                },
            );
        }
    }
    declared
}

pub fn verify_bundle_integrity(
    manifest: &ArchiveBundleManifest,
    actual_files: &BTreeMap<String, ActualFileSnapshot>,
) -> IntegrityAuditReport {
    let recalculated = compute_manifest_digest(manifest);
    let manifest_digest_matched = manifest.manifest_digest == recalculated;
    let declared = declared_physical_files(manifest);

    let mut missing_paths: BTreeSet<String> = BTreeSet::new();
    let mut extra_paths: BTreeSet<String> = BTreeSet::new();
    let mut size_mismatches: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut digest_mismatches: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut dangling_rewrites: BTreeMap<String, String> = BTreeMap::new();
    let mut diagnostics: Vec<String> = Vec::new();

    if !manifest_digest_matched {
        diagnostics.push(format!(
            "清单顶层校验摘要不一致：声明“{}”，实际计算“{}”",
            manifest.manifest_digest, recalculated
        ));
    }

    for (path, exp) in &declared {
        match actual_files.get(path) {
            None => {
                missing_paths.insert(path.clone());
                diagnostics.push(format!("归档包缺失声明文件：“{path}”"));
            }
            Some(act) => {
                if act.size_bytes != exp.size_bytes {
                    size_mismatches.insert(path.clone(), (exp.size_bytes, act.size_bytes));
                    diagnostics.push(format!(
                        "文件“{path}”体积不匹配：预期 {} 字节，实测 {} 字节",
                        exp.size_bytes, act.size_bytes
                    ));
                }
                if act.digest != exp.digest {
                    digest_mismatches.insert(
                        path.clone(),
                        (exp.digest.as_tagged_string(), act.digest.as_tagged_string()),
                    );
                    diagnostics.push(format!(
                        "文件“{path}”校验和不匹配：预期 {}，实测 {}",
                        exp.digest.as_tagged_string(),
                        act.digest.as_tagged_string()
                    ));
                }
            }
        }
    }

    for path in actual_files.keys() {
        if !declared.contains_key(path) {
            extra_paths.insert(path.clone());
            diagnostics.push(format!("归档包中存在未登记的多余文件：“{path}”"));
        }
    }

    for (src, target) in &manifest.path_rewrites {
        if !declared.contains_key(target) {
            dangling_rewrites.insert(src.clone(), target.clone());
            diagnostics.push(format!("路径重写映射“{src}”指向不存在的包内文件“{target}”"));
        }
    }

    let is_valid = manifest_digest_matched
        && missing_paths.is_empty()
        && extra_paths.is_empty()
        && size_mismatches.is_empty()
        && digest_mismatches.is_empty()
        && dangling_rewrites.is_empty();

    IntegrityAuditReport {
        is_valid,
        manifest_digest_matched,
        missing_paths,
        extra_paths,
        size_mismatches,
        digest_mismatches,
        dangling_rewrites,
        diagnostics,
    }
}

pub fn diff_bundle_manifests(
    base: &ArchiveBundleManifest,
    target: &ArchiveBundleManifest,
) -> ManifestDiffReport {
    let base_files = declared_physical_files(base);
    let target_files = declared_physical_files(target);

    let mut added_paths: BTreeSet<String> = BTreeSet::new();
    let mut modified_paths: BTreeSet<String> = BTreeSet::new();
    let mut removed_paths: BTreeSet<String> = BTreeSet::new();
    let mut unchanged_paths: BTreeSet<String> = BTreeSet::new();
    let mut delta_transfer_bytes: u64 = 0;

    for (path, target_snap) in &target_files {
        match base_files.get(path) {
            None => {
                added_paths.insert(path.clone());
                delta_transfer_bytes = delta_transfer_bytes.saturating_add(target_snap.size_bytes);
            }
            Some(base_snap) => {
                if base_snap == target_snap {
                    unchanged_paths.insert(path.clone());
                } else {
                    modified_paths.insert(path.clone());
                    delta_transfer_bytes =
                        delta_transfer_bytes.saturating_add(target_snap.size_bytes);
                }
            }
        }
    }

    for path in base_files.keys() {
        if !target_files.contains_key(path) {
            removed_paths.insert(path.clone());
        }
    }

    ManifestDiffReport {
        added_paths,
        modified_paths,
        removed_paths,
        unchanged_paths,
        delta_transfer_bytes,
    }
}

#[cfg(test)]
mod tests;
