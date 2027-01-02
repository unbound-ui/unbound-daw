use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const SUPPORTED_SCHEMA_VERSION_MIN: u32 = 1;
const SUPPORTED_SCHEMA_VERSION_MAX: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveVerifierError {
    EmptyPath,
    ControlCharacterInPath(String),
    AbsolutePathRejected(String),
    WindowsDrivePrefixRejected(String),
    UrlSchemeRejected(String),
    PathTraversalDetected(String),
    DirectoryPathRejected(String),
    ReservedDeviceNameRejected(String),
    SymlinkEntryRejected(String),
    EmptyProjectName,
    UnsupportedSchemaVersion(u32),
    DuplicateManifestEntry(String),
    SignatureMissing,
    SignatureMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for ArchiveVerifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "归档路径不能为空"),
            Self::ControlCharacterInPath(path) => {
                write!(f, "归档路径包含非法控制字符或空字节：{}", path)
            }
            Self::AbsolutePathRejected(path) => {
                write!(f, "禁止使用绝对路径作为归档条目路径：{}", path)
            }
            Self::WindowsDrivePrefixRejected(path) => {
                write!(f, "禁止使用磁盘驱动器前缀路径：{}", path)
            }
            Self::UrlSchemeRejected(path) => {
                write!(f, "禁止在归档路径中使用协议前缀：{}", path)
            }
            Self::PathTraversalDetected(path) => {
                write!(f, "检测到路径穿越片段（..），已拒绝：{}", path)
            }
            Self::DirectoryPathRejected(path) => {
                write!(f, "归档条目路径必须指向文件而非目录：{}", path)
            }
            Self::ReservedDeviceNameRejected(path) => {
                write!(f, "归档路径包含系统保留设备名：{}", path)
            }
            Self::SymlinkEntryRejected(path) => {
                write!(f, "归档清单禁止包含符号链接条目：{}", path)
            }
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的归档清单协议版本：{}", version)
            }
            Self::DuplicateManifestEntry(path) => {
                write!(f, "归档清单存在重复条目路径：{}", path)
            }
            Self::SignatureMissing => write!(f, "归档清单缺少完整性签名"),
            Self::SignatureMismatch { expected, actual } => {
                write!(
                    f,
                    "归档清单验签失败：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for ArchiveVerifierError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    ProjectFile,
    AudioSample,
    ImpulseResponse,
    MidiClip,
    PluginPreset,
    AutomationData,
    Other,
}

impl AssetKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ProjectFile => "project_file",
            Self::AudioSample => "audio_sample",
            Self::ImpulseResponse => "impulse_response",
            Self::MidiClip => "midi_clip",
            Self::PluginPreset => "plugin_preset",
            Self::AutomationData => "automation_data",
            Self::Other => "other",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ProjectFile => "工程主文件",
            Self::AudioSample => "外部音频采样",
            Self::ImpulseResponse => "脉冲响应文件",
            Self::MidiClip => "MIDI 片段",
            Self::PluginPreset => "插件预设",
            Self::AutomationData => "自动化数据",
            Self::Other => "其他资源",
        }
    }

    pub fn requires_self_containment(&self) -> bool {
        matches!(self, Self::AudioSample | Self::ImpulseResponse)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

impl FindingSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingCategory {
    PathTraversal,
    InvalidPath,
    CaseCollision,
    SymlinkDisallowed,
    SignatureMissing,
    SignatureMismatch,
    MissingAsset,
    ExternalUnbundledSample,
    ExternalUnbundledImpulseResponse,
    ChecksumMismatch,
    SizeMismatch,
    DuplicateEntry,
    OrphanEntry,
    UnsupportedSchemaVersion,
    EmptyProjectName,
}

impl FindingCategory {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PathTraversal => "路径穿越风险",
            Self::InvalidPath => "非法路径",
            Self::CaseCollision => "大小写路径冲突",
            Self::SymlinkDisallowed => "禁止符号链接",
            Self::SignatureMissing => "缺失清单签名",
            Self::SignatureMismatch => "清单验签失败",
            Self::MissingAsset => "缺失资源文件",
            Self::ExternalUnbundledSample => "外部采样未自包含",
            Self::ExternalUnbundledImpulseResponse => "脉冲响应未自包含",
            Self::ChecksumMismatch => "校验和不匹配",
            Self::SizeMismatch => "文件大小不匹配",
            Self::DuplicateEntry => "清单条目重复",
            Self::OrphanEntry => "未引用孤立条目",
            Self::UnsupportedSchemaVersion => "不支持的清单版本",
            Self::EmptyProjectName => "工程名称为空",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub archive_path: String,
    pub kind: AssetKind,
    pub byte_size: u64,
    pub content_fnv1a64: u64,
    pub is_symlink: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyRef {
    pub asset_id: String,
    pub kind: AssetKind,
    pub source_path: String,
    pub expected_archive_path: String,
    pub required: bool,
    pub embedded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    pub schema_version: u32,
    pub project_name: String,
    pub created_epoch_secs: u64,
    pub entries: BTreeMap<String, ArchiveEntry>,
    pub dependencies: Vec<DependencyRef>,
    pub signature_fnv1a64: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveVerifierPolicy {
    pub require_signature: bool,
    pub allow_symlinks: bool,
    pub require_samples_embedded: bool,
    pub require_impulse_responses_embedded: bool,
    pub report_orphan_entries: bool,
    pub check_case_collisions: bool,
}

impl Default for ArchiveVerifierPolicy {
    fn default() -> Self {
        Self {
            require_signature: true,
            allow_symlinks: false,
            require_samples_embedded: true,
            require_impulse_responses_embedded: true,
            report_orphan_entries: true,
            check_case_collisions: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: FindingSeverity,
    pub category: FindingCategory,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAssetReport {
    pub asset_id: String,
    pub kind: AssetKind,
    pub expected_archive_path: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveAuditReport {
    pub project_name: String,
    pub schema_version: u32,
    pub total_entries: usize,
    pub total_dependencies: usize,
    pub total_bytes: u64,
    pub signature_valid: bool,
    pub self_contained: bool,
    pub missing_assets: Vec<MissingAssetReport>,
    pub findings: Vec<AuditFinding>,
    pub counts_by_severity: BTreeMap<FindingSeverity, usize>,
}

impl ArchiveAuditReport {
    pub fn is_passed(&self) -> bool {
        let errors = self
            .counts_by_severity
            .get(&FindingSeverity::Error)
            .copied()
            .unwrap_or(0);
        let criticals = self
            .counts_by_severity
            .get(&FindingSeverity::Critical)
            .copied()
            .unwrap_or(0);
        errors == 0 && criticals == 0
    }

    pub fn format_summary_zh(&self) -> String {
        let status = if self.is_passed() {
            "通过"
        } else {
            "未通过"
        };
        let sig = if self.signature_valid {
            "有效"
        } else {
            "无效"
        };
        let contained = if self.self_contained { "是" } else { "否" };
        format!(
            "工程归档审计报告 [{}]：工程={}，版本={}，条目={}，依赖={}，总字节={}，验签={}，自包含={}，缺失项={}，发现项={}",
            status,
            self.project_name,
            self.schema_version,
            self.total_entries,
            self.total_dependencies,
            self.total_bytes,
            sig,
            contained,
            self.missing_assets.len(),
            self.findings.len()
        )
    }
}

pub fn fnv1a_64_bytes(data: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(data: &[u8]) -> String {
    format!("{:016x}", fnv1a_64_bytes(data))
}

fn fnv1a_update(hash: &mut u64, data: &[u8]) {
    for byte in data {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    let len_bytes = (text.len() as u64).to_le_bytes();
    fnv1a_update(hash, &len_bytes);
    fnv1a_update(hash, text.as_bytes());
}

fn is_windows_drive_prefix(normalized: &str) -> bool {
    let bytes = normalized.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn has_url_scheme(normalized: &str) -> bool {
    let Some(colon_pos) = normalized.find(':') else {
        return false;
    };
    let slash_pos = normalized.find('/').unwrap_or(normalized.len());
    if colon_pos == 0 || colon_pos >= slash_pos {
        return false;
    }
    let prefix = &normalized[..colon_pos];
    prefix
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
}

fn is_reserved_windows_device_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or("");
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

pub fn normalize_archive_path(raw: &str) -> Result<String, ArchiveVerifierError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ArchiveVerifierError::EmptyPath);
    }
    if trimmed
        .chars()
        .any(|c| c == '\0' || (c as u32) < 0x20 || c == '\x7f')
    {
        return Err(ArchiveVerifierError::ControlCharacterInPath(
            trimmed.to_string(),
        ));
    }

    let unified = trimmed.replace('\\', "/");
    if is_windows_drive_prefix(&unified) {
        return Err(ArchiveVerifierError::WindowsDrivePrefixRejected(unified));
    }
    if has_url_scheme(&unified) {
        return Err(ArchiveVerifierError::UrlSchemeRejected(unified));
    }
    if unified.starts_with('/') {
        return Err(ArchiveVerifierError::AbsolutePathRejected(unified));
    }
    if unified.ends_with('/') {
        return Err(ArchiveVerifierError::DirectoryPathRejected(unified));
    }

    let mut segments = Vec::new();
    for segment in unified.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(ArchiveVerifierError::PathTraversalDetected(unified));
        }
        if is_reserved_windows_device_name(segment) {
            return Err(ArchiveVerifierError::ReservedDeviceNameRejected(unified));
        }
        segments.push(segment);
    }

    if segments.is_empty() {
        return Err(ArchiveVerifierError::EmptyPath);
    }
    Ok(segments.join("/"))
}

pub fn validate_archive_entry_path(raw: &str) -> Result<String, ArchiveVerifierError> {
    normalize_archive_path(raw)
}

pub fn is_external_absolute_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }
    let unified = trimmed.replace('\\', "/");
    unified.starts_with('/') || is_windows_drive_prefix(&unified) || has_url_scheme(&unified)
}

pub fn detect_case_insensitive_collisions(paths: &[String]) -> Vec<(String, String)> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut collisions = Vec::new();
    for path in paths {
        let key = path.to_ascii_lowercase();
        if let Some(existing) = seen.get(&key) {
            if existing != path {
                collisions.push((existing.clone(), path.clone()));
            }
        } else {
            seen.insert(key, path.clone());
        }
    }
    collisions
}

pub fn compute_manifest_signature(manifest: &ArchiveManifest) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update(&mut hash, b"UNBOUND-DAW-ARCHIVE-MANIFEST");
    fnv1a_update(&mut hash, &manifest.schema_version.to_le_bytes());
    fnv1a_update_str(&mut hash, manifest.project_name.trim());
    fnv1a_update(&mut hash, &manifest.created_epoch_secs.to_le_bytes());

    fnv1a_update(&mut hash, &(manifest.entries.len() as u64).to_le_bytes());
    for (key, entry) in &manifest.entries {
        fnv1a_update_str(&mut hash, key);
        fnv1a_update_str(&mut hash, &entry.archive_path);
        fnv1a_update_str(&mut hash, entry.kind.as_str());
        fnv1a_update(&mut hash, &entry.byte_size.to_le_bytes());
        fnv1a_update(&mut hash, &entry.content_fnv1a64.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(entry.is_symlink)]);
    }

    let mut sorted_deps = manifest.dependencies.clone();
    sorted_deps.sort_by(|a, b| {
        a.asset_id
            .cmp(&b.asset_id)
            .then_with(|| a.expected_archive_path.cmp(&b.expected_archive_path))
            .then_with(|| a.source_path.cmp(&b.source_path))
    });
    fnv1a_update(&mut hash, &(sorted_deps.len() as u64).to_le_bytes());
    for dep in &sorted_deps {
        fnv1a_update_str(&mut hash, &dep.asset_id);
        fnv1a_update_str(&mut hash, dep.kind.as_str());
        fnv1a_update_str(&mut hash, &dep.source_path);
        fnv1a_update_str(&mut hash, &dep.expected_archive_path);
        fnv1a_update(&mut hash, &[u8::from(dep.required), u8::from(dep.embedded)]);
    }

    hash
}

pub fn sign_manifest(manifest: &mut ArchiveManifest) -> u64 {
    let sig = compute_manifest_signature(manifest);
    manifest.signature_fnv1a64 = Some(sig);
    sig
}

pub fn verify_manifest_signature(manifest: &ArchiveManifest) -> Result<(), ArchiveVerifierError> {
    let Some(expected) = manifest.signature_fnv1a64 else {
        return Err(ArchiveVerifierError::SignatureMissing);
    };
    let actual = compute_manifest_signature(manifest);
    if expected != actual {
        return Err(ArchiveVerifierError::SignatureMismatch { expected, actual });
    }
    Ok(())
}

pub fn build_manifest_from_payloads(
    schema_version: u32,
    project_name: &str,
    created_epoch_secs: u64,
    payloads: &[(String, AssetKind, Vec<u8>)],
    dependencies: Vec<DependencyRef>,
) -> Result<ArchiveManifest, ArchiveVerifierError> {
    if !(SUPPORTED_SCHEMA_VERSION_MIN..=SUPPORTED_SCHEMA_VERSION_MAX).contains(&schema_version) {
        return Err(ArchiveVerifierError::UnsupportedSchemaVersion(
            schema_version,
        ));
    }
    if project_name.trim().is_empty() {
        return Err(ArchiveVerifierError::EmptyProjectName);
    }

    let mut entries = BTreeMap::new();
    for (raw_path, kind, bytes) in payloads {
        let normalized = normalize_archive_path(raw_path)?;
        if entries.contains_key(&normalized) {
            return Err(ArchiveVerifierError::DuplicateManifestEntry(normalized));
        }
        let entry = ArchiveEntry {
            archive_path: normalized.clone(),
            kind: *kind,
            byte_size: bytes.len() as u64,
            content_fnv1a64: fnv1a_64_bytes(bytes),
            is_symlink: false,
        };
        entries.insert(normalized, entry);
    }

    let mut manifest = ArchiveManifest {
        schema_version,
        project_name: project_name.trim().to_string(),
        created_epoch_secs,
        entries,
        dependencies,
        signature_fnv1a64: None,
    };
    sign_manifest(&mut manifest);
    Ok(manifest)
}

fn push_finding(
    findings: &mut Vec<AuditFinding>,
    counts: &mut BTreeMap<FindingSeverity, usize>,
    severity: FindingSeverity,
    category: FindingCategory,
    target: String,
    message: String,
) {
    *counts.entry(severity).or_insert(0) += 1;
    findings.push(AuditFinding {
        severity,
        category,
        target,
        message,
    });
}

fn path_error_category(err: &ArchiveVerifierError) -> FindingCategory {
    match err {
        ArchiveVerifierError::PathTraversalDetected(_) => FindingCategory::PathTraversal,
        _ => FindingCategory::InvalidPath,
    }
}

pub fn verify_archive_manifest(
    manifest: &ArchiveManifest,
    actual_payloads: &BTreeMap<String, Vec<u8>>,
    policy: &ArchiveVerifierPolicy,
) -> ArchiveAuditReport {
    let mut findings = Vec::new();
    let mut counts = BTreeMap::new();
    let mut missing_assets = Vec::new();
    let mut normalized_entries: BTreeMap<String, &ArchiveEntry> = BTreeMap::new();
    let mut referenced_paths: BTreeSet<String> = BTreeSet::new();
    let mut total_bytes: u64 = 0;

    if manifest.project_name.trim().is_empty() {
        push_finding(
            &mut findings,
            &mut counts,
            FindingSeverity::Error,
            FindingCategory::EmptyProjectName,
            "project_name".to_string(),
            "归档清单的工程名称为空".to_string(),
        );
    }

    if !(SUPPORTED_SCHEMA_VERSION_MIN..=SUPPORTED_SCHEMA_VERSION_MAX)
        .contains(&manifest.schema_version)
    {
        push_finding(
            &mut findings,
            &mut counts,
            FindingSeverity::Error,
            FindingCategory::UnsupportedSchemaVersion,
            manifest.schema_version.to_string(),
            format!("不支持的归档清单协议版本：{}", manifest.schema_version),
        );
    }

    let signature_valid = match verify_manifest_signature(manifest) {
        Ok(()) => true,
        Err(ArchiveVerifierError::SignatureMissing) => {
            if policy.require_signature {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Error,
                    FindingCategory::SignatureMissing,
                    "signature_fnv1a64".to_string(),
                    "归档清单缺少完整性签名".to_string(),
                );
            } else {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Warning,
                    FindingCategory::SignatureMissing,
                    "signature_fnv1a64".to_string(),
                    "归档清单未提供签名（当前策略允许跳过）".to_string(),
                );
            }
            false
        }
        Err(err) => {
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Critical,
                FindingCategory::SignatureMismatch,
                "signature_fnv1a64".to_string(),
                err.to_string(),
            );
            false
        }
    };

    let mut normalized_paths_for_collision = Vec::new();
    for (key, entry) in &manifest.entries {
        total_bytes = total_bytes.saturating_add(entry.byte_size);
        let norm_key = match normalize_archive_path(key) {
            Ok(p) => p,
            Err(err) => {
                let category = path_error_category(&err);
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Critical,
                    category,
                    key.clone(),
                    err.to_string(),
                );
                continue;
            }
        };

        let norm_entry = match normalize_archive_path(&entry.archive_path) {
            Ok(p) => p,
            Err(err) => {
                let category = path_error_category(&err);
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Critical,
                    category,
                    entry.archive_path.clone(),
                    err.to_string(),
                );
                continue;
            }
        };

        if norm_key != norm_entry {
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Error,
                FindingCategory::InvalidPath,
                norm_key.clone(),
                format!("清单键值与条目路径不一致：{} != {}", norm_key, norm_entry),
            );
            continue;
        }

        if normalized_entries.contains_key(&norm_key) {
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Error,
                FindingCategory::DuplicateEntry,
                norm_key.clone(),
                format!("规范化后存在重复的归档条目路径：{}", norm_key),
            );
            continue;
        }

        if entry.is_symlink && !policy.allow_symlinks {
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Critical,
                FindingCategory::SymlinkDisallowed,
                norm_key.clone(),
                format!("归档条目禁止为符号链接：{}", norm_key),
            );
        }

        normalized_paths_for_collision.push(norm_key.clone());
        normalized_entries.insert(norm_key, entry);
    }

    if policy.check_case_collisions {
        let collisions = detect_case_insensitive_collisions(&normalized_paths_for_collision);
        for (first, second) in collisions {
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Error,
                FindingCategory::CaseCollision,
                format!("{} <> {}", first, second),
                format!("检测到仅大小写不同的路径冲突：{} 与 {}", first, second),
            );
        }
    }

    let mut normalized_payloads: BTreeMap<String, &Vec<u8>> = BTreeMap::new();
    for (raw_path, data) in actual_payloads {
        match normalize_archive_path(raw_path) {
            Ok(norm) => {
                normalized_payloads.insert(norm, data);
            }
            Err(err) => {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Critical,
                    path_error_category(&err),
                    raw_path.clone(),
                    err.to_string(),
                );
            }
        }
    }

    for (norm_path, entry) in &normalized_entries {
        if let Some(payload) = normalized_payloads.get(norm_path) {
            let actual_size = payload.len() as u64;
            if actual_size != entry.byte_size {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Error,
                    FindingCategory::SizeMismatch,
                    norm_path.clone(),
                    format!(
                        "文件大小与清单不一致：清单 {} 字节，实际 {} 字节",
                        entry.byte_size, actual_size
                    ),
                );
            }
            let actual_hash = fnv1a_64_bytes(payload);
            if actual_hash != entry.content_fnv1a64 {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Critical,
                    FindingCategory::ChecksumMismatch,
                    norm_path.clone(),
                    format!(
                        "文件 FNV-1a 校验和不匹配：期望 {:016x}，实际 {:016x}",
                        entry.content_fnv1a64, actual_hash
                    ),
                );
            }
        } else {
            missing_assets.push(MissingAssetReport {
                asset_id: norm_path.clone(),
                kind: entry.kind,
                expected_archive_path: norm_path.clone(),
                required: true,
            });
            push_finding(
                &mut findings,
                &mut counts,
                FindingSeverity::Error,
                FindingCategory::MissingAsset,
                norm_path.clone(),
                format!("清单已登记但归档包内缺失该文件：{}", norm_path),
            );
        }
    }

    let mut self_contained = true;
    for dep in &manifest.dependencies {
        let norm_dep_path = match normalize_archive_path(&dep.expected_archive_path) {
            Ok(p) => p,
            Err(err) => {
                self_contained = false;
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Critical,
                    path_error_category(&err),
                    dep.asset_id.clone(),
                    format!("依赖项 {} 期望归档路径非法：{}", dep.asset_id, err),
                );
                continue;
            }
        };

        referenced_paths.insert(norm_dep_path.clone());

        let must_embed = match dep.kind {
            AssetKind::AudioSample => policy.require_samples_embedded,
            AssetKind::ImpulseResponse => policy.require_impulse_responses_embedded,
            _ => false,
        };

        if must_embed && !dep.embedded {
            self_contained = false;
            let category = match dep.kind {
                AssetKind::AudioSample => FindingCategory::ExternalUnbundledSample,
                AssetKind::ImpulseResponse => FindingCategory::ExternalUnbundledImpulseResponse,
                _ => FindingCategory::MissingAsset,
            };
            let sev = if dep.required {
                FindingSeverity::Error
            } else {
                FindingSeverity::Warning
            };
            push_finding(
                &mut findings,
                &mut counts,
                sev,
                category,
                dep.asset_id.clone(),
                format!(
                    "{} 未打包进归档（外部路径：{}），破坏工程自包含性",
                    dep.kind.label_zh(),
                    dep.source_path
                ),
            );
        }

        let in_manifest = normalized_entries.contains_key(&norm_dep_path);
        let in_payloads = normalized_payloads.contains_key(&norm_dep_path);
        if !in_manifest || !in_payloads {
            if dep.required || dep.kind.requires_self_containment() {
                self_contained = false;
            }
            let already_listed = missing_assets
                .iter()
                .any(|m| m.expected_archive_path == norm_dep_path);
            if !already_listed {
                missing_assets.push(MissingAssetReport {
                    asset_id: dep.asset_id.clone(),
                    kind: dep.kind,
                    expected_archive_path: norm_dep_path.clone(),
                    required: dep.required,
                });
            }
            let sev = if dep.required {
                FindingSeverity::Error
            } else {
                FindingSeverity::Warning
            };
            push_finding(
                &mut findings,
                &mut counts,
                sev,
                FindingCategory::MissingAsset,
                dep.asset_id.clone(),
                format!(
                    "依赖项 {}（{}）在归档中缺失：{}",
                    dep.asset_id,
                    dep.kind.label_zh(),
                    norm_dep_path
                ),
            );
        }
    }

    if policy.report_orphan_entries {
        for norm_path in normalized_entries.keys() {
            if let Some(entry) = normalized_entries.get(norm_path)
                && entry.kind != AssetKind::ProjectFile
                && !referenced_paths.contains(norm_path)
            {
                push_finding(
                    &mut findings,
                    &mut counts,
                    FindingSeverity::Info,
                    FindingCategory::OrphanEntry,
                    norm_path.clone(),
                    format!("归档条目未被任何依赖声明引用：{}", norm_path),
                );
            }
        }
    }

    ArchiveAuditReport {
        project_name: manifest.project_name.clone(),
        schema_version: manifest.schema_version,
        total_entries: manifest.entries.len(),
        total_dependencies: manifest.dependencies.len(),
        total_bytes,
        signature_valid,
        self_contained,
        missing_assets,
        findings,
        counts_by_severity: counts,
    }
}

#[cfg(test)]
mod tests;
