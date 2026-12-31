use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ARCHIVE_SCHEMA_VERSION: u32 = 1;
const MANIFEST_HEADER: &str = "UNDAW-ARC-1";
const DEFAULT_SAMPLES_SUBDIR: &str = "samples";
const DEFAULT_IMPULSES_SUBDIR: &str = "impulses";
const DEFAULT_MEDIA_SUBDIR: &str = "media";
const MAX_ARCHIVE_FILES: usize = 65_536;
const MAX_SINGLE_FILE_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_RELATIVE_PATH_LEN: usize = 512;
const SHA256_HEX_LEN: usize = 64;
const FNV1A64_HEX_LEN: usize = 16;
const FNV1A64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A64_PRIME: u64 = 0x0100_0000_01b3;
const DOUBLE_SLASH: &str = concat!("/", "/");
const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
const SHA256_ROUND_CONSTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    AudioSample,
    ImpulseResponse,
    MidiClip,
    VideoReference,
    PresetBank,
    AutomationCurve,
    Other,
}

impl AssetKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::AudioSample => "audio_sample",
            Self::ImpulseResponse => "impulse_response",
            Self::MidiClip => "midi_clip",
            Self::VideoReference => "video_reference",
            Self::PresetBank => "preset_bank",
            Self::AutomationCurve => "automation_curve",
            Self::Other => "other",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, ArchiveError> {
        match code {
            "audio_sample" => Ok(Self::AudioSample),
            "impulse_response" => Ok(Self::ImpulseResponse),
            "midi_clip" => Ok(Self::MidiClip),
            "video_reference" => Ok(Self::VideoReference),
            "preset_bank" => Ok(Self::PresetBank),
            "automation_curve" => Ok(Self::AutomationCurve),
            "other" => Ok(Self::Other),
            _ => Err(ArchiveError::ManifestParseError(format!(
                "无法识别的资产类型标识：{}",
                code
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectPolicy {
    CollectAll,
    CollectExternalOnly,
    CollectUsedExternalOnly,
    DryRunReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionStrategy {
    DeduplicateByHash,
    SuffixSequence,
    RejectConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
    Fnv1a64,
}

impl HashAlgorithm {
    pub fn expected_hex_len(self) -> usize {
        match self {
            Self::Sha256 => SHA256_HEX_LEN,
            Self::Fnv1a64 => FNV1A64_HEX_LEN,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Fnv1a64 => "fnv1a64",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, ArchiveError> {
        match code {
            "sha256" => Ok(Self::Sha256),
            "fnv1a64" => Ok(Self::Fnv1a64),
            _ => Err(ArchiveError::ManifestParseError(format!(
                "无法识别的哈希算法标识：{}",
                code
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPlatform {
    Posix,
    Windows,
    CrossPlatformPortable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    EmptyProjectName,
    EmptyProjectRoot,
    EmptySourcePath {
        asset_id: String,
    },
    EmptyAssetId,
    InvalidRelativePath {
        path: String,
        reason: String,
    },
    PathTraversalDetected(String),
    DuplicateAssetId(String),
    DuplicateArchivePath(String),
    AssetOutsideBudget {
        path: String,
        bytes: u64,
        limit: u64,
    },
    TooManyAssets {
        count: usize,
        limit: usize,
    },
    InvalidDigestFormat {
        path: String,
        expected_len: usize,
        actual_len: usize,
    },
    HashAlgorithmMismatch {
        asset_id: String,
        expected: HashAlgorithm,
        actual: HashAlgorithm,
    },
    CollisionRejected {
        target: String,
        existing_id: String,
        incoming_id: String,
    },
    SchemaVersionUnsupported {
        found: u32,
        supported: u32,
    },
    ManifestParseError(String),
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::EmptyProjectRoot => write!(f, "工程根目录不能为空"),
            Self::EmptySourcePath { asset_id } => {
                write!(f, "资产 {} 的源路径不能为空", asset_id)
            }
            Self::EmptyAssetId => write!(f, "资产标识不能为空"),
            Self::InvalidRelativePath { path, reason } => {
                write!(f, "相对路径非法（{}）：{}", path, reason)
            }
            Self::PathTraversalDetected(path) => {
                write!(f, "检测到目录越权跳转路径：{}", path)
            }
            Self::DuplicateAssetId(id) => write!(f, "存在重复的资产标识：{}", id),
            Self::DuplicateArchivePath(path) => {
                write!(f, "归档目标相对路径重复：{}", path)
            }
            Self::AssetOutsideBudget { path, bytes, limit } => {
                write!(
                    f,
                    "资产 {} 大小 {} 字节超过单文件上限 {} 字节",
                    path, bytes, limit
                )
            }
            Self::TooManyAssets { count, limit } => {
                write!(f, "资产数量 {} 超过归档上限 {}", count, limit)
            }
            Self::InvalidDigestFormat {
                path,
                expected_len,
                actual_len,
            } => {
                write!(
                    f,
                    "资产 {} 的摘要格式非法：期望 {} 位十六进制字符，实际为 {} 位",
                    path, expected_len, actual_len
                )
            }
            Self::HashAlgorithmMismatch {
                asset_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "资产 {} 的哈希算法不匹配：期望 {}，实际为 {}",
                    asset_id,
                    expected.as_code(),
                    actual.as_code()
                )
            }
            Self::CollisionRejected {
                target,
                existing_id,
                incoming_id,
            } => {
                write!(
                    f,
                    "归档目标路径 {} 发生冲突：已被资产 {} 占用，拒绝资产 {}",
                    target, existing_id, incoming_id
                )
            }
            Self::SchemaVersionUnsupported { found, supported } => {
                write!(
                    f,
                    "不支持的归档清单版本：{}（当前仅支持版本 {}）",
                    found, supported
                )
            }
            Self::ManifestParseError(msg) => {
                write!(f, "归档清单解析失败：{}", msg)
            }
        }
    }
}

impl Error for ArchiveError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAsset {
    pub id: String,
    pub original_path: String,
    pub kind: AssetKind,
    pub size_bytes: u64,
    pub digest: String,
    pub hash_algorithm: HashAlgorithm,
    pub is_external: bool,
    pub is_used: bool,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectReference {
    pub owner_id: String,
    pub asset_id: String,
    pub reference_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveConfig {
    pub project_name: String,
    pub project_root: String,
    pub policy: CollectPolicy,
    pub collision_strategy: CollisionStrategy,
    pub hash_algorithm: HashAlgorithm,
    pub platform: PathPlatform,
    pub samples_subdir: String,
    pub impulses_subdir: String,
    pub media_subdir: String,
    pub max_single_file_bytes: u64,
    pub max_files: usize,
    pub include_unused: bool,
    pub normalize_separators: bool,
}

impl Default for ArchiveConfig {
    fn default() -> Self {
        Self {
            project_name: "未命名工程".to_string(),
            project_root: ".".to_string(),
            policy: CollectPolicy::CollectExternalOnly,
            collision_strategy: CollisionStrategy::DeduplicateByHash,
            hash_algorithm: HashAlgorithm::Sha256,
            platform: PathPlatform::CrossPlatformPortable,
            samples_subdir: DEFAULT_SAMPLES_SUBDIR.to_string(),
            impulses_subdir: DEFAULT_IMPULSES_SUBDIR.to_string(),
            media_subdir: DEFAULT_MEDIA_SUBDIR.to_string(),
            max_single_file_bytes: MAX_SINGLE_FILE_BYTES,
            max_files: MAX_ARCHIVE_FILES,
            include_unused: false,
            normalize_separators: true,
        }
    }
}

impl ArchiveConfig {
    pub fn validate(&self) -> Result<(), ArchiveError> {
        if self.project_name.trim().is_empty() {
            return Err(ArchiveError::EmptyProjectName);
        }
        if self.project_root.trim().is_empty() {
            return Err(ArchiveError::EmptyProjectRoot);
        }
        validate_portable_relative_path(&self.samples_subdir)?;
        validate_portable_relative_path(&self.impulses_subdir)?;
        validate_portable_relative_path(&self.media_subdir)?;
        Ok(())
    }

    pub fn subdir_for_kind(&self, kind: AssetKind) -> &str {
        match kind {
            AssetKind::AudioSample => &self.samples_subdir,
            AssetKind::ImpulseResponse => &self.impulses_subdir,
            AssetKind::MidiClip
            | AssetKind::VideoReference
            | AssetKind::PresetBank
            | AssetKind::AutomationCurve
            | AssetKind::Other => &self.media_subdir,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub asset_id: String,
    pub original_path: String,
    pub archive_relative_path: String,
    pub kind: AssetKind,
    pub size_bytes: u64,
    pub digest: String,
    pub hash_algorithm: HashAlgorithm,
    pub deduplicated_from: Option<String>,
    pub collected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRewriteRule {
    pub asset_id: String,
    pub from_path: String,
    pub to_relative_path: String,
    pub rewritten: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOperation {
    pub asset_id: String,
    pub source_path: String,
    pub destination_relative_path: String,
    pub size_bytes: u64,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    pub schema_version: u32,
    pub project_name: String,
    pub hash_algorithm: HashAlgorithm,
    pub entries: BTreeMap<String, ArchiveEntry>,
    pub asset_index: BTreeMap<String, String>,
    pub rewrite_rules: Vec<PathRewriteRule>,
    pub total_collected_bytes: u64,
    pub total_deduplicated_bytes: u64,
    pub skipped_assets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivePlan {
    pub manifest: ArchiveManifest,
    pub rewritten_references: Vec<ProjectReference>,
    pub copy_operations: Vec<CopyOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualFileRecord {
    pub relative_path: String,
    pub size_bytes: u64,
    pub digest: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityIssueKind {
    DigestMismatch,
    SizeMismatch,
    MissingFile,
    UnexpectedFile,
    InvalidRelativePath,
    InvalidDigestFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityIssue {
    pub path: String,
    pub kind: IntegrityIssueKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    pub checked_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub issues: Vec<IntegrityIssue>,
}

impl IntegrityReport {
    pub fn is_valid(&self) -> bool {
        self.failed_count == 0 && self.issues.is_empty()
    }
}

pub fn compute_fnv1a64_hex(data: &[u8]) -> String {
    let mut hash = FNV1A64_OFFSET;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A64_PRIME);
    }
    format!("{:016x}", hash)
}

pub fn compute_sha256_hex(data: &[u8]) -> String {
    let mut state = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (idx, word) in chunk.chunks_exact(4).enumerate() {
            w[idx] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_ROUND_CONSTS[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = String::with_capacity(SHA256_HEX_LEN);
    for word in state {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

pub fn compute_digest_hex(data: &[u8], algorithm: HashAlgorithm) -> String {
    match algorithm {
        HashAlgorithm::Sha256 => compute_sha256_hex(data),
        HashAlgorithm::Fnv1a64 => compute_fnv1a64_hex(data),
    }
}

pub fn validate_digest_hex(
    path: &str,
    digest: &str,
    algorithm: HashAlgorithm,
) -> Result<String, ArchiveError> {
    let expected = algorithm.expected_hex_len();
    let trimmed = digest.trim();
    if trimmed.len() != expected || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ArchiveError::InvalidDigestFormat {
            path: path.to_string(),
            expected_len: expected,
            actual_len: trimmed.len(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

pub fn normalize_separators(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut parts = Vec::new();
    let is_unc = replaced.starts_with(DOUBLE_SLASH);
    let is_abs_posix = !is_unc && replaced.starts_with('/');
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        parts.push(seg);
    }
    let joined = parts.join("/");
    if is_unc {
        format!("{}{}", DOUBLE_SLASH, joined)
    } else if is_abs_posix {
        format!("/{}", joined)
    } else {
        joined
    }
}

pub fn is_absolute_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if path.starts_with('/') || path.starts_with('\\') {
        return true;
    }
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return bytes[2] == b'/' || bytes[2] == b'\\';
    }
    false
}

fn is_windows_reserved_stem(segment: &str) -> bool {
    let stem = match segment.split('.').next() {
        Some(s) => s,
        None => return false,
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

pub fn validate_portable_relative_path(raw: &str) -> Result<String, ArchiveError> {
    if raw.trim().is_empty() {
        return Err(ArchiveError::InvalidRelativePath {
            path: raw.to_string(),
            reason: "路径为空".to_string(),
        });
    }
    if is_absolute_path(raw) {
        return Err(ArchiveError::InvalidRelativePath {
            path: raw.to_string(),
            reason: "归档路径必须为相对路径".to_string(),
        });
    }
    let normalized = normalize_separators(raw);
    if normalized.is_empty() {
        return Err(ArchiveError::InvalidRelativePath {
            path: raw.to_string(),
            reason: "规范化后路径为空".to_string(),
        });
    }
    if normalized.len() > MAX_RELATIVE_PATH_LEN {
        return Err(ArchiveError::InvalidRelativePath {
            path: raw.to_string(),
            reason: format!("路径长度超过上限 {} 字节", MAX_RELATIVE_PATH_LEN),
        });
    }
    for segment in normalized.split('/') {
        if segment == ".." {
            return Err(ArchiveError::PathTraversalDetected(raw.to_string()));
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err(ArchiveError::InvalidRelativePath {
                path: raw.to_string(),
                reason: format!("路径段结尾不允许为空格或小数点：{}", segment),
            });
        }
        if segment
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        {
            return Err(ArchiveError::InvalidRelativePath {
                path: raw.to_string(),
                reason: format!("路径段包含跨平台非法字符：{}", segment),
            });
        }
        if is_windows_reserved_stem(segment) {
            return Err(ArchiveError::InvalidRelativePath {
                path: raw.to_string(),
                reason: format!("路径段使用了系统保留名称：{}", segment),
            });
        }
    }
    Ok(normalized)
}

pub fn sanitize_filename(raw_name: &str) -> String {
    let mut cleaned = String::with_capacity(raw_name.len());
    for ch in raw_name.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim_end_matches(['.', ' ']).trim_start();
    let candidate = if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    };
    if is_windows_reserved_stem(&candidate) {
        format!("_{}", candidate)
    } else {
        candidate
    }
}

pub fn extract_file_name(raw_path: &str) -> Result<String, ArchiveError> {
    let normalized = normalize_separators(raw_path);
    let last = normalized
        .rsplit('/')
        .find(|seg| !seg.is_empty())
        .ok_or_else(|| ArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "无法提取有效文件名".to_string(),
        })?;
    if last == ".." || last == "." {
        return Err(ArchiveError::PathTraversalDetected(raw_path.to_string()));
    }
    Ok(sanitize_filename(last))
}

fn append_collision_suffix(relative_path: &str, index: usize) -> String {
    match relative_path.rsplit_once('/') {
        Some((dir, file)) => match file.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => {
                format!("{}/{}_{}.{}", dir, stem, index, ext)
            }
            _ => format!("{}/{}_{}", dir, file, index),
        },
        None => match relative_path.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => format!("{}_{}.{}", stem, index, ext),
            _ => format!("{}_{}", relative_path, index),
        },
    }
}

pub fn try_make_relative_to_root(path: &str, project_root: &str) -> Option<String> {
    let norm_path = normalize_separators(path);
    let norm_root = normalize_separators(project_root);
    let root_trimmed = norm_root.trim_end_matches('/');
    if root_trimmed.is_empty() {
        return None;
    }
    let prefix = format!("{}/", root_trimmed);
    norm_path.strip_prefix(&prefix).map(ToString::to_string)
}

fn should_collect_asset(asset: &SourceAsset, config: &ArchiveConfig) -> bool {
    if !config.include_unused && !asset.is_used {
        return false;
    }
    match config.policy {
        CollectPolicy::CollectAll | CollectPolicy::DryRunReport => true,
        CollectPolicy::CollectExternalOnly => asset.is_external,
        CollectPolicy::CollectUsedExternalOnly => asset.is_external && asset.is_used,
    }
}

pub fn plan_project_archive(
    config: &ArchiveConfig,
    assets: &[SourceAsset],
    references: &[ProjectReference],
) -> Result<ArchivePlan, ArchiveError> {
    config.validate()?;
    if assets.len() > config.max_files {
        return Err(ArchiveError::TooManyAssets {
            count: assets.len(),
            limit: config.max_files,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut entries: BTreeMap<String, ArchiveEntry> = BTreeMap::new();
    let mut asset_index: BTreeMap<String, String> = BTreeMap::new();
    let mut digest_index: BTreeMap<String, String> = BTreeMap::new();
    let mut rewrite_rules: Vec<PathRewriteRule> = Vec::new();
    let mut copy_operations: Vec<CopyOperation> = Vec::new();
    let mut skipped_assets: Vec<String> = Vec::new();
    let mut total_collected_bytes: u64 = 0;
    let mut total_deduplicated_bytes: u64 = 0;

    for asset in assets {
        if asset.id.trim().is_empty() {
            return Err(ArchiveError::EmptyAssetId);
        }
        if !seen_ids.insert(asset.id.clone()) {
            return Err(ArchiveError::DuplicateAssetId(asset.id.clone()));
        }
        if asset.original_path.trim().is_empty() {
            return Err(ArchiveError::EmptySourcePath {
                asset_id: asset.id.clone(),
            });
        }
        if asset.hash_algorithm != config.hash_algorithm {
            return Err(ArchiveError::HashAlgorithmMismatch {
                asset_id: asset.id.clone(),
                expected: config.hash_algorithm,
                actual: asset.hash_algorithm,
            });
        }
        if asset.size_bytes > config.max_single_file_bytes {
            return Err(ArchiveError::AssetOutsideBudget {
                path: asset.original_path.clone(),
                bytes: asset.size_bytes,
                limit: config.max_single_file_bytes,
            });
        }
        let normalized_digest =
            validate_digest_hex(&asset.original_path, &asset.digest, config.hash_algorithm)?;

        if !should_collect_asset(asset, config) {
            skipped_assets.push(asset.id.clone());
            continue;
        }

        if config.collision_strategy == CollisionStrategy::DeduplicateByHash
            && let Some(existing_rel) = digest_index.get(&normalized_digest)
        {
            let existing_id = entries
                .get(existing_rel)
                .map(|entry| entry.asset_id.clone())
                .unwrap_or_default();
            asset_index.insert(asset.id.clone(), existing_rel.clone());
            rewrite_rules.push(PathRewriteRule {
                asset_id: asset.id.clone(),
                from_path: asset.original_path.clone(),
                to_relative_path: existing_rel.clone(),
                rewritten: true,
            });
            total_deduplicated_bytes = total_deduplicated_bytes.saturating_add(asset.size_bytes);
            if !existing_id.is_empty() && !asset.id.is_empty() {
                let mut dedup_key = format!("{}#{}", existing_rel, asset.id);
                let mut seq = 1usize;
                while entries.contains_key(&dedup_key) {
                    dedup_key = format!("{}#{}_{}", existing_rel, asset.id, seq);
                    seq += 1;
                }
                entries.insert(
                    dedup_key,
                    ArchiveEntry {
                        asset_id: asset.id.clone(),
                        original_path: asset.original_path.clone(),
                        archive_relative_path: existing_rel.clone(),
                        kind: asset.kind,
                        size_bytes: asset.size_bytes,
                        digest: normalized_digest,
                        hash_algorithm: asset.hash_algorithm,
                        deduplicated_from: Some(existing_id),
                        collected: false,
                    },
                );
            }
            continue;
        }

        let file_name = extract_file_name(&asset.original_path)?;
        let base_rel = format!("{}/{}", config.subdir_for_kind(asset.kind), file_name);
        let validated_base = validate_portable_relative_path(&base_rel)?;

        let final_rel = if let Some(existing_entry) = entries.get(&validated_base) {
            match config.collision_strategy {
                CollisionStrategy::RejectConflict => {
                    return Err(ArchiveError::CollisionRejected {
                        target: validated_base,
                        existing_id: existing_entry.asset_id.clone(),
                        incoming_id: asset.id.clone(),
                    });
                }
                CollisionStrategy::SuffixSequence | CollisionStrategy::DeduplicateByHash => {
                    let mut seq = 1usize;
                    let mut candidate = append_collision_suffix(&validated_base, seq);
                    while entries.contains_key(&candidate) {
                        seq += 1;
                        candidate = append_collision_suffix(&validated_base, seq);
                    }
                    validate_portable_relative_path(&candidate)?
                }
            }
        } else {
            validated_base
        };

        let is_dry_run = config.policy == CollectPolicy::DryRunReport;
        let entry = ArchiveEntry {
            asset_id: asset.id.clone(),
            original_path: asset.original_path.clone(),
            archive_relative_path: final_rel.clone(),
            kind: asset.kind,
            size_bytes: asset.size_bytes,
            digest: normalized_digest.clone(),
            hash_algorithm: asset.hash_algorithm,
            deduplicated_from: None,
            collected: !is_dry_run,
        };
        entries.insert(final_rel.clone(), entry);
        asset_index.insert(asset.id.clone(), final_rel.clone());
        digest_index.insert(normalized_digest.clone(), final_rel.clone());
        rewrite_rules.push(PathRewriteRule {
            asset_id: asset.id.clone(),
            from_path: asset.original_path.clone(),
            to_relative_path: final_rel.clone(),
            rewritten: true,
        });
        if !is_dry_run {
            copy_operations.push(CopyOperation {
                asset_id: asset.id.clone(),
                source_path: asset.original_path.clone(),
                destination_relative_path: final_rel,
                size_bytes: asset.size_bytes,
                digest: normalized_digest,
            });
            total_collected_bytes = total_collected_bytes.saturating_add(asset.size_bytes);
        }
    }

    let mut rewritten_references = Vec::with_capacity(references.len());
    for reference in references {
        let new_path = if let Some(rel) = asset_index.get(&reference.asset_id) {
            rel.clone()
        } else if config.normalize_separators {
            if let Some(local_rel) =
                try_make_relative_to_root(&reference.reference_path, &config.project_root)
            {
                local_rel
            } else {
                normalize_separators(&reference.reference_path)
            }
        } else {
            reference.reference_path.clone()
        };
        rewritten_references.push(ProjectReference {
            owner_id: reference.owner_id.clone(),
            asset_id: reference.asset_id.clone(),
            reference_path: new_path,
        });
    }

    Ok(ArchivePlan {
        manifest: ArchiveManifest {
            schema_version: ARCHIVE_SCHEMA_VERSION,
            project_name: config.project_name.clone(),
            hash_algorithm: config.hash_algorithm,
            entries,
            asset_index,
            rewrite_rules,
            total_collected_bytes,
            total_deduplicated_bytes,
            skipped_assets,
        },
        rewritten_references,
        copy_operations,
    })
}

pub fn verify_archive_integrity(
    manifest: &ArchiveManifest,
    actual_files: &[ActualFileRecord],
) -> Result<IntegrityReport, ArchiveError> {
    if manifest.schema_version != ARCHIVE_SCHEMA_VERSION {
        return Err(ArchiveError::SchemaVersionUnsupported {
            found: manifest.schema_version,
            supported: ARCHIVE_SCHEMA_VERSION,
        });
    }

    let mut issues = Vec::new();
    let mut actual_map: BTreeMap<String, &ActualFileRecord> = BTreeMap::new();
    for record in actual_files {
        match validate_portable_relative_path(&record.relative_path) {
            Ok(norm) => {
                actual_map.insert(norm, record);
            }
            Err(err) => {
                issues.push(IntegrityIssue {
                    path: record.relative_path.clone(),
                    kind: IntegrityIssueKind::InvalidRelativePath,
                    detail: err.to_string(),
                });
            }
        }
    }

    let mut expected_paths = BTreeSet::new();
    let mut checked_count = 0usize;
    let mut passed_count = 0usize;
    let mut failed_count = 0usize;

    for entry in manifest.entries.values() {
        if entry.deduplicated_from.is_some() {
            continue;
        }
        checked_count += 1;
        let norm_expected = match validate_portable_relative_path(&entry.archive_relative_path) {
            Ok(norm) => norm,
            Err(err) => {
                failed_count += 1;
                issues.push(IntegrityIssue {
                    path: entry.archive_relative_path.clone(),
                    kind: IntegrityIssueKind::InvalidRelativePath,
                    detail: err.to_string(),
                });
                continue;
            }
        };
        expected_paths.insert(norm_expected.clone());

        let actual = match actual_map.get(&norm_expected) {
            Some(record) => *record,
            None => {
                failed_count += 1;
                issues.push(IntegrityIssue {
                    path: norm_expected,
                    kind: IntegrityIssueKind::MissingFile,
                    detail: "归档清单登记的文件缺失".to_string(),
                });
                continue;
            }
        };

        let expected_digest =
            match validate_digest_hex(&norm_expected, &entry.digest, entry.hash_algorithm) {
                Ok(d) => d,
                Err(err) => {
                    failed_count += 1;
                    issues.push(IntegrityIssue {
                        path: norm_expected,
                        kind: IntegrityIssueKind::InvalidDigestFormat,
                        detail: err.to_string(),
                    });
                    continue;
                }
            };

        let actual_digest =
            match validate_digest_hex(&norm_expected, &actual.digest, entry.hash_algorithm) {
                Ok(d) => d,
                Err(err) => {
                    failed_count += 1;
                    issues.push(IntegrityIssue {
                        path: norm_expected,
                        kind: IntegrityIssueKind::InvalidDigestFormat,
                        detail: err.to_string(),
                    });
                    continue;
                }
            };

        let mut entry_ok = true;
        if actual.size_bytes != entry.size_bytes {
            entry_ok = false;
            issues.push(IntegrityIssue {
                path: norm_expected.clone(),
                kind: IntegrityIssueKind::SizeMismatch,
                detail: format!(
                    "文件大小不一致：期望 {} 字节，实际 {} 字节",
                    entry.size_bytes, actual.size_bytes
                ),
            });
        }
        if actual_digest != expected_digest {
            entry_ok = false;
            issues.push(IntegrityIssue {
                path: norm_expected,
                kind: IntegrityIssueKind::DigestMismatch,
                detail: format!(
                    "哈希校验失败：期望 {}，实际 {}",
                    expected_digest, actual_digest
                ),
            });
        }

        if entry_ok {
            passed_count += 1;
        } else {
            failed_count += 1;
        }
    }

    for actual_path in actual_map.keys() {
        if !expected_paths.contains(actual_path) {
            failed_count += 1;
            issues.push(IntegrityIssue {
                path: actual_path.clone(),
                kind: IntegrityIssueKind::UnexpectedFile,
                detail: "检测到未在归档清单中登记的冗余文件".to_string(),
            });
        }
    }

    Ok(IntegrityReport {
        checked_count,
        passed_count,
        failed_count,
        issues,
    })
}

fn escape_field(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape_field(value: &str) -> Result<String, ArchiveError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    return Err(ArchiveError::ManifestParseError(format!(
                        "清单字段包含非法转义序列：\\{}",
                        other
                    )));
                }
                None => {
                    return Err(ArchiveError::ManifestParseError(
                        "清单字段结尾存在未完成的转义字符".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

pub fn encode_manifest(manifest: &ArchiveManifest) -> String {
    let mut out = String::new();
    out.push_str(MANIFEST_HEADER);
    out.push('\n');
    out.push_str(&format!("VERSION\t{}\n", manifest.schema_version));
    out.push_str(&format!(
        "PROJECT\t{}\n",
        escape_field(&manifest.project_name)
    ));
    out.push_str(&format!("HASH\t{}\n", manifest.hash_algorithm.as_code()));
    out.push_str(&format!(
        "BYTES_COLLECTED\t{}\n",
        manifest.total_collected_bytes
    ));
    out.push_str(&format!(
        "BYTES_DEDUPLICATED\t{}\n",
        manifest.total_deduplicated_bytes
    ));
    for (key, entry) in &manifest.entries {
        let dedup = entry.deduplicated_from.as_deref().unwrap_or("");
        out.push_str(&format!(
            "ENTRY\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            escape_field(key),
            escape_field(&entry.asset_id),
            escape_field(&entry.original_path),
            escape_field(&entry.archive_relative_path),
            entry.kind.as_code(),
            entry.size_bytes,
            entry.digest,
            entry.hash_algorithm.as_code(),
            escape_field(dedup),
            if entry.collected { "1" } else { "0" }
        ));
    }
    for (asset_id, rel) in &manifest.asset_index {
        out.push_str(&format!(
            "INDEX\t{}\t{}\n",
            escape_field(asset_id),
            escape_field(rel)
        ));
    }
    for rule in &manifest.rewrite_rules {
        out.push_str(&format!(
            "REWRITE\t{}\t{}\t{}\t{}\n",
            escape_field(&rule.asset_id),
            escape_field(&rule.from_path),
            escape_field(&rule.to_relative_path),
            if rule.rewritten { "1" } else { "0" }
        ));
    }
    for skipped in &manifest.skipped_assets {
        out.push_str(&format!("SKIP\t{}\n", escape_field(skipped)));
    }
    out
}

pub fn decode_manifest(text: &str) -> Result<ArchiveManifest, ArchiveError> {
    let mut lines = text.lines();
    let header = lines
        .next()
        .ok_or_else(|| ArchiveError::ManifestParseError("归档清单内容为空".to_string()))?;
    if header != MANIFEST_HEADER {
        return Err(ArchiveError::ManifestParseError(format!(
            "归档清单文件头无效：{}",
            header
        )));
    }

    let mut schema_version: Option<u32> = None;
    let mut project_name = String::new();
    let mut hash_algorithm = HashAlgorithm::Sha256;
    let mut total_collected_bytes = 0u64;
    let mut total_deduplicated_bytes = 0u64;
    let mut entries = BTreeMap::new();
    let mut asset_index = BTreeMap::new();
    let mut rewrite_rules = Vec::new();
    let mut skipped_assets = Vec::new();

    for line in lines {
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let tag = cols[0];
        match tag {
            "VERSION" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "VERSION 行字段数量非法".to_string(),
                    ));
                }
                let ver: u32 = cols[1].parse().map_err(|_| {
                    ArchiveError::ManifestParseError(format!("版本号无法解析：{}", cols[1]))
                })?;
                if ver != ARCHIVE_SCHEMA_VERSION {
                    return Err(ArchiveError::SchemaVersionUnsupported {
                        found: ver,
                        supported: ARCHIVE_SCHEMA_VERSION,
                    });
                }
                schema_version = Some(ver);
            }
            "PROJECT" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "PROJECT 行字段数量非法".to_string(),
                    ));
                }
                project_name = unescape_field(cols[1])?;
            }
            "HASH" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "HASH 行字段数量非法".to_string(),
                    ));
                }
                hash_algorithm = HashAlgorithm::from_code(cols[1])?;
            }
            "BYTES_COLLECTED" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "BYTES_COLLECTED 行字段数量非法".to_string(),
                    ));
                }
                total_collected_bytes = cols[1].parse().map_err(|_| {
                    ArchiveError::ManifestParseError("BYTES_COLLECTED 数值无法解析".to_string())
                })?;
            }
            "BYTES_DEDUPLICATED" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "BYTES_DEDUPLICATED 行字段数量非法".to_string(),
                    ));
                }
                total_deduplicated_bytes = cols[1].parse().map_err(|_| {
                    ArchiveError::ManifestParseError("BYTES_DEDUPLICATED 数值无法解析".to_string())
                })?;
            }
            "ENTRY" => {
                if cols.len() != 11 {
                    return Err(ArchiveError::ManifestParseError(
                        "ENTRY 行字段数量非法".to_string(),
                    ));
                }
                let key = unescape_field(cols[1])?;
                let asset_id = unescape_field(cols[2])?;
                let original_path = unescape_field(cols[3])?;
                let archive_relative_path = unescape_field(cols[4])?;
                let kind = AssetKind::from_code(cols[5])?;
                let size_bytes: u64 = cols[6].parse().map_err(|_| {
                    ArchiveError::ManifestParseError("ENTRY 文件大小无法解析".to_string())
                })?;
                let algo = HashAlgorithm::from_code(cols[8])?;
                let digest = validate_digest_hex(&archive_relative_path, cols[7], algo)?;
                let dedup_raw = unescape_field(cols[9])?;
                let deduplicated_from = if dedup_raw.is_empty() {
                    None
                } else {
                    Some(dedup_raw)
                };
                let collected = match cols[10] {
                    "1" => true,
                    "0" => false,
                    _ => {
                        return Err(ArchiveError::ManifestParseError(
                            "ENTRY 收集标记必须为 0 或 1".to_string(),
                        ));
                    }
                };
                if entries.contains_key(&key) {
                    return Err(ArchiveError::DuplicateArchivePath(key));
                }
                entries.insert(
                    key,
                    ArchiveEntry {
                        asset_id,
                        original_path,
                        archive_relative_path,
                        kind,
                        size_bytes,
                        digest,
                        hash_algorithm: algo,
                        deduplicated_from,
                        collected,
                    },
                );
            }
            "INDEX" => {
                if cols.len() != 3 {
                    return Err(ArchiveError::ManifestParseError(
                        "INDEX 行字段数量非法".to_string(),
                    ));
                }
                asset_index.insert(unescape_field(cols[1])?, unescape_field(cols[2])?);
            }
            "REWRITE" => {
                if cols.len() != 5 {
                    return Err(ArchiveError::ManifestParseError(
                        "REWRITE 行字段数量非法".to_string(),
                    ));
                }
                let rewritten = match cols[4] {
                    "1" => true,
                    "0" => false,
                    _ => {
                        return Err(ArchiveError::ManifestParseError(
                            "REWRITE 标记必须为 0 或 1".to_string(),
                        ));
                    }
                };
                rewrite_rules.push(PathRewriteRule {
                    asset_id: unescape_field(cols[1])?,
                    from_path: unescape_field(cols[2])?,
                    to_relative_path: unescape_field(cols[3])?,
                    rewritten,
                });
            }
            "SKIP" => {
                if cols.len() != 2 {
                    return Err(ArchiveError::ManifestParseError(
                        "SKIP 行字段数量非法".to_string(),
                    ));
                }
                skipped_assets.push(unescape_field(cols[1])?);
            }
            _ => {
                return Err(ArchiveError::ManifestParseError(format!(
                    "无法识别的清单记录类型：{}",
                    tag
                )));
            }
        }
    }

    let resolved_version = schema_version
        .ok_or_else(|| ArchiveError::ManifestParseError("归档清单缺少 VERSION 字段".to_string()))?;

    Ok(ArchiveManifest {
        schema_version: resolved_version,
        project_name,
        hash_algorithm,
        entries,
        asset_index,
        rewrite_rules,
        total_collected_bytes,
        total_deduplicated_bytes,
        skipped_assets,
    })
}

#[cfg(test)]
mod tests;
