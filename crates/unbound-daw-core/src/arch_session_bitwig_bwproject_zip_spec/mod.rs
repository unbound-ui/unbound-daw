use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const REQUIRED_PROJECT_ENTRY: &str = "project.bitwig";
const REQUIRED_METADATA_ENTRY: &str = "metadata";
const PLUGIN_STATE_PREFIX: &str = "plugins-states/";
const ALLOWED_MEDIA_PREFIXES: [&str; 3] = ["samples/", "recordings/", "bounces/"];
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const ALLOWED_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const DEFAULT_MAX_ZIP_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const DEFAULT_MAX_COMPRESSION_RATIO: u32 = 100;
const DEFAULT_MAX_DEVICE_NESTING_DEPTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigZipCompressionMethod {
    Stored,
    Deflated,
    Unsupported(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigZipEntry {
    pub path: String,
    pub compression: BitwigZipCompressionMethod,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub crc32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BitwigFormatVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BitwigProjectMetadata {
    pub format_version: BitwigFormatVersion,
    pub application_version: String,
    pub title: String,
    pub tempo_bpm: f64,
    pub sample_rate_hz: u32,
    pub time_signature_numerator: u8,
    pub time_signature_denominator: u8,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigTrackKind {
    Audio,
    Instrument,
    Hybrid,
    Group,
    Effect,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigDeviceFormat {
    BitwigNative,
    Vst2,
    Vst3,
    Clap,
    Container,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigDeviceNode {
    pub device_id: String,
    pub track_id: String,
    pub parent_device_id: Option<String>,
    pub slot_name: Option<String>,
    pub chain_order: u32,
    pub display_name: String,
    pub format: BitwigDeviceFormat,
    pub plugin_uid: String,
    pub bypassed: bool,
    pub plugin_state_entry: Option<String>,
    pub macro_parameter_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BitwigDeviceChainIndex {
    pub tracks: BTreeMap<String, BitwigTrackKind>,
    pub devices: BTreeMap<String, BitwigDeviceNode>,
}

impl BitwigDeviceChainIndex {
    pub fn ordered_chain_for_track(&self, track_id: &str) -> Vec<&BitwigDeviceNode> {
        let mut nodes: Vec<&BitwigDeviceNode> = self
            .devices
            .values()
            .filter(|node| node.track_id == track_id && node.parent_device_id.is_none())
            .collect();
        nodes.sort_by(|left, right| {
            left.chain_order
                .cmp(&right.chain_order)
                .then_with(|| left.device_id.cmp(&right.device_id))
        });
        nodes
    }

    pub fn child_devices(&self, parent_device_id: &str) -> Vec<&BitwigDeviceNode> {
        let mut nodes: Vec<&BitwigDeviceNode> = self
            .devices
            .values()
            .filter(|node| node.parent_device_id.as_deref() == Some(parent_device_id))
            .collect();
        nodes.sort_by(|left, right| {
            left.slot_name
                .cmp(&right.slot_name)
                .then_with(|| left.chain_order.cmp(&right.chain_order))
                .then_with(|| left.device_id.cmp(&right.device_id))
        });
        nodes
    }

    pub fn devices_by_format(&self, format: BitwigDeviceFormat) -> Vec<&BitwigDeviceNode> {
        let mut nodes: Vec<&BitwigDeviceNode> = self
            .devices
            .values()
            .filter(|node| node.format == format)
            .collect();
        nodes.sort_by(|left, right| {
            left.track_id
                .cmp(&right.track_id)
                .then_with(|| left.chain_order.cmp(&right.chain_order))
                .then_with(|| left.device_id.cmp(&right.device_id))
        });
        nodes
    }

    pub fn referenced_plugin_state_entries(&self) -> BTreeSet<String> {
        self.devices
            .values()
            .filter_map(|node| node.plugin_state_entry.clone())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigMediaOrigin {
    EmbeddedZip,
    ExternalRelative,
    ExternalAbsolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigMediaRole {
    Sample,
    Recording,
    Bounce,
    ImpulseResponse,
    Wavetable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigMediaReference {
    pub reference_id: String,
    pub owner_track_id: String,
    pub owner_device_id: Option<String>,
    pub role: BitwigMediaRole,
    pub origin: BitwigMediaOrigin,
    pub path: String,
    pub expected_size_bytes: Option<u64>,
    pub expected_crc32: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub channel_count: Option<u16>,
    pub frame_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BitwigBwprojectArchiveSpec {
    pub metadata: BitwigProjectMetadata,
    pub zip_entries: Vec<BitwigZipEntry>,
    pub device_chain_index: BitwigDeviceChainIndex,
    pub media_references: Vec<BitwigMediaReference>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigValidationPolicy {
    pub require_self_contained: bool,
    pub max_zip_entry_bytes: u64,
    pub max_total_uncompressed_bytes: u64,
    pub max_compression_ratio: u32,
    pub max_device_nesting_depth: usize,
    pub allowed_audio_extensions: BTreeSet<String>,
}

impl Default for BitwigValidationPolicy {
    fn default() -> Self {
        let mut allowed_audio_extensions = BTreeSet::new();
        for ext in ["wav", "flac", "aif", "aiff", "ogg", "mp3", "bwclip", "wt"] {
            allowed_audio_extensions.insert(ext.to_string());
        }
        Self {
            require_self_contained: true,
            max_zip_entry_bytes: DEFAULT_MAX_ZIP_ENTRY_BYTES,
            max_total_uncompressed_bytes: DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES,
            max_compression_ratio: DEFAULT_MAX_COMPRESSION_RATIO,
            max_device_nesting_depth: DEFAULT_MAX_DEVICE_NESTING_DEPTH,
            allowed_audio_extensions,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigIssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BitwigIssueCode {
    InvalidZipEntryPath,
    DuplicateZipEntryPath,
    UnsupportedZipCompression,
    StoredSizeMismatch,
    ZipEntrySizeLimitExceeded,
    ZipTotalSizeLimitExceeded,
    ZipCompressionRatioExceeded,
    MissingRequiredZipEntry,
    InvalidFormatVersion,
    EmptyProjectTitle,
    InvalidTempoBpm,
    UnsupportedSampleRate,
    InvalidTimeSignature,
    DeviceKeyMismatch,
    UnknownDeviceTrack,
    UnknownParentDevice,
    CrossTrackParentDevice,
    NonContainerParentDevice,
    DeviceChainCycle,
    DeviceNestingDepthExceeded,
    DuplicateDeviceChainSlot,
    InvalidPluginStatePath,
    MissingPluginStateEntry,
    DuplicateMediaReferenceId,
    UnknownMediaOwnerTrack,
    UnknownMediaOwnerDevice,
    MediaOwnerTrackMismatch,
    DisallowedMediaExtension,
    InvalidEmbeddedMediaPath,
    MissingEmbeddedMediaEntry,
    EmbeddedMediaSizeMismatch,
    EmbeddedMediaCrcMismatch,
    ExternalMediaForbidden,
    ExternalMediaReferenceNotice,
    OrphanMediaZipEntry,
    OrphanPluginStateZipEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigSpecIssue {
    pub severity: BitwigIssueSeverity,
    pub code: BitwigIssueCode,
    pub subject: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigBwprojectValidationReport {
    pub is_valid: bool,
    pub issues: Vec<BitwigSpecIssue>,
    pub total_zip_entries: usize,
    pub total_uncompressed_bytes: u64,
    pub indexed_track_count: usize,
    pub indexed_device_count: usize,
    pub embedded_media_count: usize,
    pub external_media_count: usize,
    pub orphan_media_entries: BTreeSet<String>,
    pub orphan_plugin_state_entries: BTreeSet<String>,
}

impl BitwigBwprojectValidationReport {
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == BitwigIssueSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == BitwigIssueSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitwigSpecError {
    pub error_count: usize,
    pub first_code: BitwigIssueCode,
    pub message: String,
    pub report: BitwigBwprojectValidationReport,
}

impl fmt::Display for BitwigSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Bitwig 工程规范校验失败（共 {} 项错误）：{}",
            self.error_count, self.message
        )
    }
}

impl Error for BitwigSpecError {}

pub fn validate_bwproject_archive(
    spec: &BitwigBwprojectArchiveSpec,
    policy: &BitwigValidationPolicy,
) -> BitwigBwprojectValidationReport {
    let mut issues = Vec::new();
    let mut zip_index: BTreeMap<String, &BitwigZipEntry> = BTreeMap::new();
    let mut total_uncompressed_bytes: u64 = 0;

    validate_zip_manifest(
        &spec.zip_entries,
        policy,
        &mut zip_index,
        &mut total_uncompressed_bytes,
        &mut issues,
    );
    validate_metadata(&spec.metadata, &mut issues);
    validate_device_chain_index(&spec.device_chain_index, &zip_index, policy, &mut issues);

    let mut embedded_media_count: usize = 0;
    let mut external_media_count: usize = 0;
    let mut referenced_media_paths: BTreeSet<String> = BTreeSet::new();

    validate_media_references(
        &spec.media_references,
        &spec.device_chain_index,
        &zip_index,
        policy,
        &mut embedded_media_count,
        &mut external_media_count,
        &mut referenced_media_paths,
        &mut issues,
    );

    let referenced_plugin_states = spec.device_chain_index.referenced_plugin_state_entries();
    let mut orphan_media_entries = BTreeSet::new();
    let mut orphan_plugin_state_entries = BTreeSet::new();

    for entry_path in zip_index.keys() {
        if is_media_zip_path(entry_path) && !referenced_media_paths.contains(entry_path) {
            orphan_media_entries.insert(entry_path.clone());
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Warning,
                code: BitwigIssueCode::OrphanMediaZipEntry,
                subject: Some(entry_path.clone()),
                message: format!("压缩包内存在未被工程引用的孤立媒体文件：{}", entry_path),
            });
        } else if entry_path.starts_with(PLUGIN_STATE_PREFIX)
            && !referenced_plugin_states.contains(entry_path)
        {
            orphan_plugin_state_entries.insert(entry_path.clone());
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Warning,
                code: BitwigIssueCode::OrphanPluginStateZipEntry,
                subject: Some(entry_path.clone()),
                message: format!(
                    "压缩包内存在未被设备链引用的孤立插件状态文件：{}",
                    entry_path
                ),
            });
        }
    }

    let is_valid = !issues
        .iter()
        .any(|issue| issue.severity == BitwigIssueSeverity::Error);

    BitwigBwprojectValidationReport {
        is_valid,
        issues,
        total_zip_entries: spec.zip_entries.len(),
        total_uncompressed_bytes,
        indexed_track_count: spec.device_chain_index.tracks.len(),
        indexed_device_count: spec.device_chain_index.devices.len(),
        embedded_media_count,
        external_media_count,
        orphan_media_entries,
        orphan_plugin_state_entries,
    }
}

pub fn validate_bwproject_archive_strict(
    spec: &BitwigBwprojectArchiveSpec,
    policy: &BitwigValidationPolicy,
) -> Result<BitwigBwprojectValidationReport, BitwigSpecError> {
    let report = validate_bwproject_archive(spec, policy);
    if report.is_valid {
        return Ok(report);
    }
    let error_count = report.error_count();
    let (first_code, message) = match report
        .issues
        .iter()
        .find(|issue| issue.severity == BitwigIssueSeverity::Error)
    {
        Some(issue) => (issue.code, issue.message.clone()),
        None => (
            BitwigIssueCode::MissingRequiredZipEntry,
            "工程规范校验未通过".to_string(),
        ),
    };
    Err(BitwigSpecError {
        error_count,
        first_code,
        message,
        report,
    })
}

fn validate_zip_manifest<'a>(
    entries: &'a [BitwigZipEntry],
    policy: &BitwigValidationPolicy,
    zip_index: &mut BTreeMap<String, &'a BitwigZipEntry>,
    total_uncompressed_bytes: &mut u64,
    issues: &mut Vec<BitwigSpecIssue>,
) {
    for entry in entries {
        if !is_safe_zip_relative_path(&entry.path) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::InvalidZipEntryPath,
                subject: Some(entry.path.clone()),
                message: format!("压缩包条目路径不合法或存在路径穿越风险：{}", entry.path),
            });
            continue;
        }

        if zip_index.insert(entry.path.clone(), entry).is_some() {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::DuplicateZipEntryPath,
                subject: Some(entry.path.clone()),
                message: format!("压缩包内存在重复的条目路径：{}", entry.path),
            });
        }

        match entry.compression {
            BitwigZipCompressionMethod::Stored => {
                if entry.compressed_size != entry.uncompressed_size {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::StoredSizeMismatch,
                        subject: Some(entry.path.clone()),
                        message: format!(
                            "未压缩条目 {} 的压缩后体积（{}）与原始体积（{}）不一致",
                            entry.path, entry.compressed_size, entry.uncompressed_size
                        ),
                    });
                }
            }
            BitwigZipCompressionMethod::Deflated => {
                let ratio_limit = u128::from(policy.max_compression_ratio);
                let uncompressed = u128::from(entry.uncompressed_size);
                let compressed = u128::from(entry.compressed_size);
                let ratio_exceeded = if compressed == 0 {
                    uncompressed > 0
                } else {
                    uncompressed > compressed.saturating_mul(ratio_limit)
                };
                if ratio_exceeded {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::ZipCompressionRatioExceeded,
                        subject: Some(entry.path.clone()),
                        message: format!(
                            "压缩包条目 {} 的压缩比超出安全上限（最大 {} 倍）",
                            entry.path, policy.max_compression_ratio
                        ),
                    });
                }
            }
            BitwigZipCompressionMethod::Unsupported(method_id) => {
                issues.push(BitwigSpecIssue {
                    severity: BitwigIssueSeverity::Error,
                    code: BitwigIssueCode::UnsupportedZipCompression,
                    subject: Some(entry.path.clone()),
                    message: format!(
                        "压缩包条目 {} 使用了不受支持的压缩算法编号：{}",
                        entry.path, method_id
                    ),
                });
            }
        }

        if entry.uncompressed_size > policy.max_zip_entry_bytes {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::ZipEntrySizeLimitExceeded,
                subject: Some(entry.path.clone()),
                message: format!(
                    "压缩包条目 {} 的解压体积（{} 字节）超出单文件上限（{} 字节）",
                    entry.path, entry.uncompressed_size, policy.max_zip_entry_bytes
                ),
            });
        }

        *total_uncompressed_bytes =
            total_uncompressed_bytes.saturating_add(entry.uncompressed_size);
    }

    if *total_uncompressed_bytes > policy.max_total_uncompressed_bytes {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::ZipTotalSizeLimitExceeded,
            subject: None,
            message: format!(
                "压缩包解压总体积（{} 字节）超出允许上限（{} 字节）",
                *total_uncompressed_bytes, policy.max_total_uncompressed_bytes
            ),
        });
    }

    for required in [REQUIRED_PROJECT_ENTRY, REQUIRED_METADATA_ENTRY] {
        if !zip_index.contains_key(required) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::MissingRequiredZipEntry,
                subject: Some(required.to_string()),
                message: format!("压缩包缺少必需的核心工程条目：{}", required),
            });
        }
    }
}

fn validate_metadata(metadata: &BitwigProjectMetadata, issues: &mut Vec<BitwigSpecIssue>) {
    if metadata.format_version.major == 0 {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::InvalidFormatVersion,
            subject: None,
            message: format!(
                "工程格式主版本号无效：{}.{}.{}",
                metadata.format_version.major,
                metadata.format_version.minor,
                metadata.format_version.patch
            ),
        });
    }

    if metadata.title.trim().is_empty() {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::EmptyProjectTitle,
            subject: None,
            message: "工程元清单中的工程标题不能为空".to_string(),
        });
    }

    if !metadata.tempo_bpm.is_finite()
        || metadata.tempo_bpm < MIN_TEMPO_BPM
        || metadata.tempo_bpm > MAX_TEMPO_BPM
    {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::InvalidTempoBpm,
            subject: None,
            message: format!(
                "工程速度超出有效范围（需在 {:.1} 至 {:.1} 拍每分钟之间）",
                MIN_TEMPO_BPM, MAX_TEMPO_BPM
            ),
        });
    }

    if !ALLOWED_SAMPLE_RATES.contains(&metadata.sample_rate_hz) {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::UnsupportedSampleRate,
            subject: None,
            message: format!("工程采样率不受支持：{} 赫兹", metadata.sample_rate_hz),
        });
    }

    let denominator_valid = metadata.time_signature_denominator >= 1
        && metadata.time_signature_denominator <= 32
        && metadata.time_signature_denominator.is_power_of_two();
    if metadata.time_signature_numerator == 0 || !denominator_valid {
        issues.push(BitwigSpecIssue {
            severity: BitwigIssueSeverity::Error,
            code: BitwigIssueCode::InvalidTimeSignature,
            subject: None,
            message: format!(
                "工程拍号配置无效：{}/{}",
                metadata.time_signature_numerator, metadata.time_signature_denominator
            ),
        });
    }
}

fn validate_device_chain_index(
    index: &BitwigDeviceChainIndex,
    zip_index: &BTreeMap<String, &BitwigZipEntry>,
    policy: &BitwigValidationPolicy,
    issues: &mut Vec<BitwigSpecIssue>,
) {
    let mut occupied_slots: BTreeSet<(String, Option<String>, Option<String>, u32)> =
        BTreeSet::new();

    for (map_key, node) in &index.devices {
        if map_key != &node.device_id {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::DeviceKeyMismatch,
                subject: Some(map_key.clone()),
                message: format!(
                    "设备链索引键（{}）与节点内部设备标识（{}）不一致",
                    map_key, node.device_id
                ),
            });
        }

        if !index.tracks.contains_key(&node.track_id) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::UnknownDeviceTrack,
                subject: Some(node.device_id.clone()),
                message: format!(
                    "设备 {} 所属轨道 {} 未在轨道清单中登记",
                    node.device_id, node.track_id
                ),
            });
        }

        let slot_key = (
            node.track_id.clone(),
            node.parent_device_id.clone(),
            node.slot_name.clone(),
            node.chain_order,
        );
        if !occupied_slots.insert(slot_key) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::DuplicateDeviceChainSlot,
                subject: Some(node.device_id.clone()),
                message: format!(
                    "设备 {} 在轨道 {} 的同级设备链中存在重复的槽位序号 {}",
                    node.device_id, node.track_id, node.chain_order
                ),
            });
        }

        if let Some(parent_id) = &node.parent_device_id {
            match index.devices.get(parent_id) {
                None => {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::UnknownParentDevice,
                        subject: Some(node.device_id.clone()),
                        message: format!(
                            "设备 {} 指定的父级容器设备 {} 不存在",
                            node.device_id, parent_id
                        ),
                    });
                }
                Some(parent) => {
                    if parent.track_id != node.track_id {
                        issues.push(BitwigSpecIssue {
                            severity: BitwigIssueSeverity::Error,
                            code: BitwigIssueCode::CrossTrackParentDevice,
                            subject: Some(node.device_id.clone()),
                            message: format!(
                                "设备 {}（轨道 {}）不能挂载到其他轨道 {} 的父级设备 {}",
                                node.device_id, node.track_id, parent.track_id, parent_id
                            ),
                        });
                    }
                    if parent.format != BitwigDeviceFormat::Container {
                        issues.push(BitwigSpecIssue {
                            severity: BitwigIssueSeverity::Error,
                            code: BitwigIssueCode::NonContainerParentDevice,
                            subject: Some(node.device_id.clone()),
                            message: format!(
                                "设备 {} 的父级设备 {} 不是容器类型，无法承载子设备链",
                                node.device_id, parent_id
                            ),
                        });
                    }
                }
            }
        }

        let mut visited = BTreeSet::new();
        visited.insert(node.device_id.as_str());
        let mut cursor = node.parent_device_id.as_deref();
        let mut depth: usize = 0;

        while let Some(parent_id) = cursor {
            depth += 1;
            if !visited.insert(parent_id) {
                issues.push(BitwigSpecIssue {
                    severity: BitwigIssueSeverity::Error,
                    code: BitwigIssueCode::DeviceChainCycle,
                    subject: Some(node.device_id.clone()),
                    message: format!("设备链索引检测到循环嵌套关系，涉及设备：{}", node.device_id),
                });
                break;
            }
            if depth > policy.max_device_nesting_depth {
                issues.push(BitwigSpecIssue {
                    severity: BitwigIssueSeverity::Error,
                    code: BitwigIssueCode::DeviceNestingDepthExceeded,
                    subject: Some(node.device_id.clone()),
                    message: format!(
                        "设备 {} 的容器嵌套层级超出上限（最大 {} 层）",
                        node.device_id, policy.max_device_nesting_depth
                    ),
                });
                break;
            }
            cursor = index
                .devices
                .get(parent_id)
                .and_then(|parent| parent.parent_device_id.as_deref());
        }

        if let Some(state_path) = &node.plugin_state_entry {
            if !is_safe_zip_relative_path(state_path)
                || !state_path.starts_with(PLUGIN_STATE_PREFIX)
            {
                issues.push(BitwigSpecIssue {
                    severity: BitwigIssueSeverity::Error,
                    code: BitwigIssueCode::InvalidPluginStatePath,
                    subject: Some(state_path.clone()),
                    message: format!(
                        "设备 {} 的插件状态路径必须位于 {} 目录下且无非法片段：{}",
                        node.device_id, PLUGIN_STATE_PREFIX, state_path
                    ),
                });
            } else if !zip_index.contains_key(state_path) {
                issues.push(BitwigSpecIssue {
                    severity: BitwigIssueSeverity::Error,
                    code: BitwigIssueCode::MissingPluginStateEntry,
                    subject: Some(state_path.clone()),
                    message: format!(
                        "设备 {} 引用的插件状态文件在压缩包内缺失：{}",
                        node.device_id, state_path
                    ),
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_media_references(
    references: &[BitwigMediaReference],
    device_index: &BitwigDeviceChainIndex,
    zip_index: &BTreeMap<String, &BitwigZipEntry>,
    policy: &BitwigValidationPolicy,
    embedded_media_count: &mut usize,
    external_media_count: &mut usize,
    referenced_media_paths: &mut BTreeSet<String>,
    issues: &mut Vec<BitwigSpecIssue>,
) {
    let mut seen_ids = BTreeSet::new();

    for media in references {
        if !seen_ids.insert(media.reference_id.as_str()) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::DuplicateMediaReferenceId,
                subject: Some(media.reference_id.clone()),
                message: format!("媒体引用清单中存在重复的引用标识：{}", media.reference_id),
            });
        }

        if !device_index.tracks.contains_key(&media.owner_track_id) {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::UnknownMediaOwnerTrack,
                subject: Some(media.reference_id.clone()),
                message: format!(
                    "媒体引用 {} 所属轨道 {} 未在轨道清单中登记",
                    media.reference_id, media.owner_track_id
                ),
            });
        }

        if let Some(device_id) = &media.owner_device_id {
            match device_index.devices.get(device_id) {
                None => {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::UnknownMediaOwnerDevice,
                        subject: Some(media.reference_id.clone()),
                        message: format!(
                            "媒体引用 {} 指定的宿主设备 {} 不存在",
                            media.reference_id, device_id
                        ),
                    });
                }
                Some(device) => {
                    if device.track_id != media.owner_track_id {
                        issues.push(BitwigSpecIssue {
                            severity: BitwigIssueSeverity::Error,
                            code: BitwigIssueCode::MediaOwnerTrackMismatch,
                            subject: Some(media.reference_id.clone()),
                            message: format!(
                                "媒体引用 {} 的所属轨道（{}）与宿主设备 {} 所在轨道（{}）不一致",
                                media.reference_id,
                                media.owner_track_id,
                                device_id,
                                device.track_id
                            ),
                        });
                    }
                }
            }
        }

        let extension_allowed = extract_lowercase_extension(&media.path)
            .map(|ext| policy.allowed_audio_extensions.contains(&ext))
            .unwrap_or(false);
        if !extension_allowed {
            issues.push(BitwigSpecIssue {
                severity: BitwigIssueSeverity::Error,
                code: BitwigIssueCode::DisallowedMediaExtension,
                subject: Some(media.path.clone()),
                message: format!(
                    "媒体引用 {} 使用了不在允许列表内的文件扩展名：{}",
                    media.reference_id, media.path
                ),
            });
        }

        match media.origin {
            BitwigMediaOrigin::EmbeddedZip => {
                *embedded_media_count += 1;
                if !is_safe_zip_relative_path(&media.path) || !is_media_zip_path(&media.path) {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::InvalidEmbeddedMediaPath,
                        subject: Some(media.path.clone()),
                        message: format!(
                            "内嵌媒体引用 {} 的路径必须位于允许的媒体目录内且合法：{}",
                            media.reference_id, media.path
                        ),
                    });
                    continue;
                }

                referenced_media_paths.insert(media.path.clone());

                match zip_index.get(&media.path) {
                    None => {
                        issues.push(BitwigSpecIssue {
                            severity: BitwigIssueSeverity::Error,
                            code: BitwigIssueCode::MissingEmbeddedMediaEntry,
                            subject: Some(media.path.clone()),
                            message: format!(
                                "内嵌媒体引用 {} 指向的压缩包文件缺失：{}",
                                media.reference_id, media.path
                            ),
                        });
                    }
                    Some(entry) => {
                        if let Some(expected_size) = media.expected_size_bytes
                            && entry.uncompressed_size != expected_size
                        {
                            issues.push(BitwigSpecIssue {
                                severity: BitwigIssueSeverity::Error,
                                code: BitwigIssueCode::EmbeddedMediaSizeMismatch,
                                subject: Some(media.path.clone()),
                                message: format!(
                                    "内嵌媒体 {} 预期体积（{} 字节）与压缩包实际体积（{} 字节）不一致",
                                    media.path, expected_size, entry.uncompressed_size
                                ),
                            });
                        }
                        if let Some(expected_crc32) = media.expected_crc32
                            && entry.crc32 != expected_crc32
                        {
                            issues.push(BitwigSpecIssue {
                                severity: BitwigIssueSeverity::Error,
                                code: BitwigIssueCode::EmbeddedMediaCrcMismatch,
                                subject: Some(media.path.clone()),
                                message: format!(
                                    "内嵌媒体 {} 校验和不一致（预期 0x{:08X}，实际 0x{:08X}）",
                                    media.path, expected_crc32, entry.crc32
                                ),
                            });
                        }
                    }
                }
            }
            BitwigMediaOrigin::ExternalRelative | BitwigMediaOrigin::ExternalAbsolute => {
                *external_media_count += 1;
                if policy.require_self_contained {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Error,
                        code: BitwigIssueCode::ExternalMediaForbidden,
                        subject: Some(media.path.clone()),
                        message: format!(
                            "当前策略要求工程自包含，禁止外部媒体引用 {}：{}",
                            media.reference_id, media.path
                        ),
                    });
                } else {
                    issues.push(BitwigSpecIssue {
                        severity: BitwigIssueSeverity::Warning,
                        code: BitwigIssueCode::ExternalMediaReferenceNotice,
                        subject: Some(media.path.clone()),
                        message: format!(
                            "工程包含外部媒体引用 {}，跨机迁移前建议执行素材归集：{}",
                            media.reference_id, media.path
                        ),
                    });
                }
            }
        }
    }
}

fn is_safe_zip_relative_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.chars().any(|ch| ch.is_control())
    {
        return false;
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
    }
    true
}

fn is_media_zip_path(path: &str) -> bool {
    ALLOWED_MEDIA_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

fn extract_lowercase_extension(path: &str) -> Option<String> {
    let file_name = path.rsplit(['/', '\\']).next()?;
    let (_, ext) = file_name.rsplit_once('.')?;
    if ext.is_empty() {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}

#[cfg(test)]
mod tests;
