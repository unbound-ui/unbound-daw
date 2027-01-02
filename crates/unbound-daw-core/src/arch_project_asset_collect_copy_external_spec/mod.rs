use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectError {
    EmptyProjectRoot,
    EmptyMediaDirName,
    EmptyAssetId,
    EmptySourcePath,
    InvalidDigestLength {
        asset_id: String,
        actual: usize,
    },
    InvalidDigestChar {
        asset_id: String,
        ch: char,
    },
    DuplicateAssetId {
        asset_id: String,
    },
    PathTraversalDetected {
        raw_path: String,
    },
    MissingAssetReference {
        ref_id: String,
        asset_id: String,
    },
    ZeroSizeExternalAsset {
        asset_id: String,
    },
    InvalidConflictSuffixLimit {
        limit: u32,
    },
    InvalidShortHashLen {
        len: usize,
    },
    ConflictResolutionExhausted {
        stem: String,
        limit: u32,
    },
    SourceMissing {
        asset_id: String,
        source_path: String,
    },
    QuotaExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
    PlanIntegrityViolation {
        detail: String,
    },
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectRoot => write!(f, "工程根目录路径不能为空"),
            Self::EmptyMediaDirName => write!(f, "归集媒体子目录名称不能为空"),
            Self::EmptyAssetId => write!(f, "音频资产标识不能为空"),
            Self::EmptySourcePath => write!(f, "音频资产源路径不能为空"),
            Self::InvalidDigestLength { asset_id, actual } => write!(
                f,
                "资产 {asset_id} 的哈希摘要长度非法，期望 64 位十六进制字符，实际 {actual} 位"
            ),
            Self::InvalidDigestChar { asset_id, ch } => {
                write!(f, "资产 {asset_id} 的哈希摘要包含非法字符 '{ch}'")
            }
            Self::DuplicateAssetId { asset_id } => write!(f, "存在重复的音频资产标识：{asset_id}"),
            Self::PathTraversalDetected { raw_path } => {
                write!(f, "检测到非法路径越界片段：{raw_path}")
            }
            Self::MissingAssetReference { ref_id, asset_id } => {
                write!(f, "工程引用 {ref_id} 指向不存在的资产标识：{asset_id}")
            }
            Self::ZeroSizeExternalAsset { asset_id } => {
                write!(f, "外部音频资产 {asset_id} 文件大小为 0 字节，拒绝归集")
            }
            Self::InvalidConflictSuffixLimit { limit } => {
                write!(f, "冲突重命名最大尝试次数非法：{limit}，必须大于 0")
            }
            Self::InvalidShortHashLen { len } => {
                write!(f, "冲突短哈希长度非法：{len}，必须在 4 到 64 之间")
            }
            Self::ConflictResolutionExhausted { stem, limit } => {
                write!(f, "文件 {stem} 的冲突消解尝试已达到上限 {limit} 次")
            }
            Self::SourceMissing {
                asset_id,
                source_path,
            } => write!(f, "外部音频资产 {asset_id} 源文件不存在：{source_path}"),
            Self::QuotaExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "目标磁盘空间不足：归集需要 {required_bytes} 字节，可用仅 {available_bytes} 字节"
            ),
            Self::PlanIntegrityViolation { detail } => {
                write!(f, "归集计划完整性校验失败：{detail}")
            }
        }
    }
}

impl Error for CollectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetLocationKind {
    InternalMedia,
    ExternalAbsolute,
    ExternalRelative,
    NetworkShare,
    TempCache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetRole {
    AudioClip,
    FrozenBounce,
    SamplerInstrument,
    ImpulseResponse,
    StemExport,
}

impl AssetRole {
    pub fn subdir_tag(self) -> &'static str {
        match self {
            Self::AudioClip => "Clips",
            Self::FrozenBounce => "Freeze",
            Self::SamplerInstrument => "Samples",
            Self::ImpulseResponse => "Impulses",
            Self::StemExport => "Stems",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateDedupStrategy {
    DeduplicateByContentHash,
    DeduplicateByCanonicalPath,
    KeepSeparatePerReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashConflictPolicy {
    SuffixCounter,
    SuffixShortHash,
    PreserveParentFolder,
    RejectConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingAssetPolicy {
    FailFast,
    SkipAndReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectActionKind {
    KeepInPlace,
    CopyNew,
    ReuseExistingHashMatch,
    ReusePlannedCopy,
    SkipMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectConfig {
    pub project_root: String,
    pub media_subdir: String,
    pub dedup_strategy: DuplicateDedupStrategy,
    pub conflict_policy: HashConflictPolicy,
    pub missing_policy: MissingAssetPolicy,
    pub case_insensitive_fs: bool,
    pub short_hash_len: usize,
    pub max_conflict_attempts: u32,
    pub available_disk_bytes: Option<u64>,
    pub dry_run: bool,
}

impl CollectConfig {
    pub fn new(project_root: &str) -> Self {
        Self {
            project_root: project_root.to_string(),
            media_subdir: "Media".to_string(),
            dedup_strategy: DuplicateDedupStrategy::DeduplicateByContentHash,
            conflict_policy: HashConflictPolicy::SuffixShortHash,
            missing_policy: MissingAssetPolicy::FailFast,
            case_insensitive_fs: false,
            short_hash_len: 8,
            max_conflict_attempts: 999,
            available_disk_bytes: None,
            dry_run: false,
        }
    }

    pub fn validate(&self) -> Result<(String, String), CollectError> {
        if self.project_root.trim().is_empty() {
            return Err(CollectError::EmptyProjectRoot);
        }
        if self.media_subdir.trim().is_empty() {
            return Err(CollectError::EmptyMediaDirName);
        }
        if self.max_conflict_attempts == 0 {
            return Err(CollectError::InvalidConflictSuffixLimit {
                limit: self.max_conflict_attempts,
            });
        }
        if self.short_hash_len < 4 || self.short_hash_len > 64 {
            return Err(CollectError::InvalidShortHashLen {
                len: self.short_hash_len,
            });
        }
        let norm_root = normalize_posix_path(&self.project_root)?;
        let norm_media = sanitize_segment(&self.media_subdir);
        if norm_media.is_empty() {
            return Err(CollectError::EmptyMediaDirName);
        }
        Ok((norm_root, norm_media))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalAssetRecord {
    pub asset_id: String,
    pub source_path: String,
    pub role: AssetRole,
    pub content_sha256: String,
    pub size_bytes: u64,
    pub exists_on_disk: bool,
    pub modified_unix_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAssetRef {
    pub ref_id: String,
    pub track_name: String,
    pub asset_id: String,
    pub original_ref_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSlot {
    pub relative_path: String,
    pub content_sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectOperation {
    pub asset_id: String,
    pub source_path: String,
    pub target_relative_path: Option<String>,
    pub action: CollectActionKind,
    pub content_sha256: String,
    pub bytes_to_copy: u64,
    pub conflict_resolved: bool,
    pub conflict_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRewriteEntry {
    pub ref_id: String,
    pub asset_id: String,
    pub old_path: String,
    pub new_relative_path: String,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectSummary {
    pub total_assets: usize,
    pub kept_in_place: usize,
    pub copied_new: usize,
    pub dedup_reused: usize,
    pub conflicts_resolved: usize,
    pub skipped_missing: usize,
    pub total_bytes_to_copy: u64,
    pub saved_bytes_by_dedup: u64,
    pub savings_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectPlan {
    pub config_media_subdir: String,
    pub dry_run: bool,
    pub operations: Vec<CollectOperation>,
    pub rewrites: Vec<PathRewriteEntry>,
    pub missing_asset_ids: Vec<String>,
    pub warnings_zh: Vec<String>,
    pub summary: CollectSummary,
    pub plan_fingerprint_hex: String,
}

pub fn normalize_posix_path(raw: &str) -> Result<String, CollectError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CollectError::EmptySourcePath);
    }
    let replaced = trimmed.replace('\\', "/");
    let is_abs = replaced.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in replaced.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(CollectError::PathTraversalDetected {
                raw_path: raw.to_string(),
            });
        }
        parts.push(seg);
    }
    if is_abs {
        Ok(format!("/{}", parts.join("/")))
    } else {
        Ok(parts.join("/"))
    }
}

fn path_key(path: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        path.to_lowercase()
    } else {
        path.to_string()
    }
}

fn is_network_share(raw: &str) -> bool {
    let bytes = raw.trim().as_bytes();
    let double_backslash = bytes.len() >= 2 && bytes[0] == b'\\' && bytes[1] == b'\\';
    let double_slash = bytes.len() >= 2 && bytes[0] == b'/' && bytes[1] == b'/';
    double_backslash || double_slash || raw.trim().starts_with("smb:")
}

fn is_windows_drive_abs(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn is_temp_cache_path(norm: &str) -> bool {
    let lower = norm.to_lowercase();
    lower.starts_with("/tmp/")
        || lower.starts_with("/var/tmp/")
        || lower.contains("/appdata/local/temp/")
        || lower.contains("/caches/")
}

pub fn relative_to_root(
    project_root: &str,
    normalized_path: &str,
    case_insensitive: bool,
) -> Option<String> {
    let root_key = path_key(project_root.trim_end_matches('/'), case_insensitive);
    let cand_key = path_key(normalized_path, case_insensitive);
    if cand_key == root_key {
        return Some(String::new());
    }
    let prefix = format!("{root_key}/");
    if cand_key.starts_with(&prefix) {
        let root_len = project_root.trim_end_matches('/').len() + 1;
        normalized_path.get(root_len..).map(|s| s.to_string())
    } else {
        None
    }
}

pub fn classify_asset_location(
    project_root: &str,
    raw_path: &str,
    normalized_path: &str,
    case_insensitive: bool,
) -> AssetLocationKind {
    if is_network_share(raw_path) {
        return AssetLocationKind::NetworkShare;
    }
    if relative_to_root(project_root, normalized_path, case_insensitive).is_some() {
        return AssetLocationKind::InternalMedia;
    }
    if is_temp_cache_path(normalized_path) {
        return AssetLocationKind::TempCache;
    }
    if normalized_path.starts_with('/') || is_windows_drive_abs(normalized_path) {
        AssetLocationKind::ExternalAbsolute
    } else {
        AssetLocationKind::ExternalRelative
    }
}

pub fn sanitize_segment(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        let mapped = match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        };
        out.push(mapped);
    }
    out.trim_matches('.').trim().to_string()
}

pub fn split_file_name(path: &str) -> (String, String) {
    let name = match path.rsplit('/').next() {
        Some(n) => n,
        None => path,
    };
    if let Some(dot_idx) = name.rfind('.')
        && dot_idx > 0
        && dot_idx + 1 < name.len()
    {
        return (name[..dot_idx].to_string(), name[dot_idx..].to_string());
    }
    (name.to_string(), String::new())
}

pub fn parent_segment(path: &str) -> String {
    let mut iter = path.rsplit('/');
    let _file = iter.next();
    match iter.next() {
        Some(p) if !p.is_empty() && !p.ends_with(':') => sanitize_segment(p),
        _ => "External".to_string(),
    }
}

pub fn validate_sha256_hex(asset_id: &str, digest: &str) -> Result<String, CollectError> {
    let trimmed = digest.trim();
    if trimmed.len() != 64 {
        return Err(CollectError::InvalidDigestLength {
            asset_id: asset_id.to_string(),
            actual: trimmed.len(),
        });
    }
    let mut out = String::with_capacity(64);
    for ch in trimmed.chars() {
        if !ch.is_ascii_hexdigit() {
            return Err(CollectError::InvalidDigestChar {
                asset_id: asset_id.to_string(),
                ch,
            });
        }
        out.push(ch.to_ascii_lowercase());
    }
    Ok(out)
}

fn fnv1a_update(mut state: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for b in bytes {
        state ^= u64::from(*b);
        state = state.wrapping_mul(prime);
    }
    state
}

pub fn compute_plan_fingerprint(
    operations: &[CollectOperation],
    rewrites: &[PathRewriteEntry],
) -> String {
    let mut state: u64 = 0xcbf2_9ce4_8422_2325;
    for op in operations {
        state = fnv1a_update(state, op.asset_id.as_bytes());
        state = fnv1a_update(state, b"|");
        if let Some(target) = &op.target_relative_path {
            state = fnv1a_update(state, target.as_bytes());
        }
        state = fnv1a_update(state, b"|");
        state = fnv1a_update(state, op.content_sha256.as_bytes());
        state = fnv1a_update(state, b"\n");
    }
    for rw in rewrites {
        state = fnv1a_update(state, rw.ref_id.as_bytes());
        state = fnv1a_update(state, b"->");
        state = fnv1a_update(state, rw.new_relative_path.as_bytes());
        state = fnv1a_update(state, b"\n");
    }
    format!("{state:016x}")
}

fn build_candidate_path(
    media_subdir: &str,
    role: AssetRole,
    parent: Option<&str>,
    stem: &str,
    ext: &str,
    suffix: Option<&str>,
) -> String {
    let safe_stem = {
        let s = sanitize_segment(stem);
        if s.is_empty() {
            "audio_asset".to_string()
        } else {
            s
        }
    };
    let file_name = match suffix {
        Some(tag) => format!("{safe_stem}_{tag}{ext}"),
        None => format!("{safe_stem}{ext}"),
    };
    match parent {
        Some(p) if !p.is_empty() => format!("{media_subdir}/{}/{p}/{file_name}", role.subdir_tag()),
        _ => format!("{media_subdir}/{}/{file_name}", role.subdir_tag()),
    }
}

fn resolve_conflict_target(
    config: &CollectConfig,
    media_subdir: &str,
    asset: &ExternalAssetRecord,
    digest: &str,
    norm_source: &str,
    occupied_targets: &BTreeMap<String, String>,
) -> Result<(String, bool, Option<String>), CollectError> {
    let (stem, ext) = split_file_name(norm_source);
    let base_rel = build_candidate_path(media_subdir, asset.role, None, &stem, &ext, None);
    let base_key = path_key(&base_rel, config.case_insensitive_fs);

    match occupied_targets.get(&base_key) {
        None => Ok((base_rel, false, None)),
        Some(existing_digest) if existing_digest == digest => Ok((base_rel, false, None)),
        Some(_) => {
            let reason = format!("目标路径 {base_rel} 已存在不同内容哈希的文件");
            match config.conflict_policy {
                HashConflictPolicy::RejectConflict => Err(CollectError::PlanIntegrityViolation {
                    detail: format!("拒绝覆盖冲突目标：{reason}"),
                }),
                HashConflictPolicy::SuffixShortHash => {
                    let short_hash = &digest[..config.short_hash_len];
                    let cand = build_candidate_path(
                        media_subdir,
                        asset.role,
                        None,
                        &stem,
                        &ext,
                        Some(short_hash),
                    );
                    let cand_key = path_key(&cand, config.case_insensitive_fs);
                    if !occupied_targets.contains_key(&cand_key) {
                        return Ok((cand, true, Some(reason)));
                    }
                    if occupied_targets.get(&cand_key).map(String::as_str) == Some(digest) {
                        return Ok((cand, true, Some(reason)));
                    }
                    let mut idx: u32 = 2;
                    while idx <= config.max_conflict_attempts {
                        let tag = format!("{short_hash}_{idx}");
                        let fallback = build_candidate_path(
                            media_subdir,
                            asset.role,
                            None,
                            &stem,
                            &ext,
                            Some(&tag),
                        );
                        let key = path_key(&fallback, config.case_insensitive_fs);
                        if !occupied_targets.contains_key(&key) {
                            return Ok((fallback, true, Some(reason)));
                        }
                        idx += 1;
                    }
                    Err(CollectError::ConflictResolutionExhausted {
                        stem,
                        limit: config.max_conflict_attempts,
                    })
                }
                HashConflictPolicy::PreserveParentFolder => {
                    let parent = parent_segment(norm_source);
                    let cand = build_candidate_path(
                        media_subdir,
                        asset.role,
                        Some(&parent),
                        &stem,
                        &ext,
                        None,
                    );
                    let cand_key = path_key(&cand, config.case_insensitive_fs);
                    if !occupied_targets.contains_key(&cand_key)
                        || occupied_targets.get(&cand_key).map(String::as_str) == Some(digest)
                    {
                        return Ok((cand, true, Some(reason)));
                    }
                    let short_hash = &digest[..config.short_hash_len];
                    let fallback = build_candidate_path(
                        media_subdir,
                        asset.role,
                        Some(&parent),
                        &stem,
                        &ext,
                        Some(short_hash),
                    );
                    let key = path_key(&fallback, config.case_insensitive_fs);
                    if !occupied_targets.contains_key(&key) {
                        return Ok((fallback, true, Some(reason)));
                    }
                    Err(CollectError::ConflictResolutionExhausted {
                        stem,
                        limit: config.max_conflict_attempts,
                    })
                }
                HashConflictPolicy::SuffixCounter => {
                    let mut idx: u32 = 1;
                    while idx <= config.max_conflict_attempts {
                        let tag = idx.to_string();
                        let cand = build_candidate_path(
                            media_subdir,
                            asset.role,
                            None,
                            &stem,
                            &ext,
                            Some(&tag),
                        );
                        let key = path_key(&cand, config.case_insensitive_fs);
                        if !occupied_targets.contains_key(&key) {
                            return Ok((cand, true, Some(reason)));
                        }
                        if occupied_targets.get(&key).map(String::as_str) == Some(digest) {
                            return Ok((cand, true, Some(reason)));
                        }
                        idx += 1;
                    }
                    Err(CollectError::ConflictResolutionExhausted {
                        stem,
                        limit: config.max_conflict_attempts,
                    })
                }
            }
        }
    }
}

pub fn build_collect_plan(
    config: &CollectConfig,
    assets: &[ExternalAssetRecord],
    refs: &[ProjectAssetRef],
    existing_targets: &BTreeMap<String, TargetSlot>,
) -> Result<CollectPlan, CollectError> {
    let (norm_root, norm_media) = config.validate()?;

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut normalized_assets: Vec<(&ExternalAssetRecord, String, String)> =
        Vec::with_capacity(assets.len());

    for asset in assets {
        if asset.asset_id.trim().is_empty() {
            return Err(CollectError::EmptyAssetId);
        }
        if !seen_ids.insert(asset.asset_id.clone()) {
            return Err(CollectError::DuplicateAssetId {
                asset_id: asset.asset_id.clone(),
            });
        }
        let norm_src = normalize_posix_path(&asset.source_path)?;
        let digest = validate_sha256_hex(&asset.asset_id, &asset.content_sha256)?;
        normalized_assets.push((asset, norm_src, digest));
    }

    for r in refs {
        if !seen_ids.contains(&r.asset_id) {
            return Err(CollectError::MissingAssetReference {
                ref_id: r.ref_id.clone(),
                asset_id: r.asset_id.clone(),
            });
        }
    }

    let mut existing_by_hash: BTreeMap<String, String> = BTreeMap::new();
    let mut occupied_targets: BTreeMap<String, String> = BTreeMap::new();
    for slot in existing_targets.values() {
        let norm_rel = normalize_posix_path(&slot.relative_path)?;
        let digest = validate_sha256_hex(&norm_rel, &slot.content_sha256)?;
        existing_by_hash
            .entry(digest.clone())
            .or_insert_with(|| norm_rel.clone());
        occupied_targets.insert(path_key(&norm_rel, config.case_insensitive_fs), digest);
    }

    let mut planned_by_hash: BTreeMap<String, String> = BTreeMap::new();
    let mut planned_by_canonical_path: BTreeMap<String, String> = BTreeMap::new();
    let mut asset_target_map: BTreeMap<String, String> = BTreeMap::new();

    let mut operations: Vec<CollectOperation> = Vec::with_capacity(normalized_assets.len());
    let mut missing_asset_ids: Vec<String> = Vec::new();
    let mut warnings_zh: Vec<String> = Vec::new();

    let mut kept_in_place: usize = 0;
    let mut copied_new: usize = 0;
    let mut dedup_reused: usize = 0;
    let mut conflicts_resolved: usize = 0;
    let mut skipped_missing: usize = 0;
    let mut total_bytes_to_copy: u64 = 0;
    let mut saved_bytes_by_dedup: u64 = 0;

    for (asset, norm_src, digest) in &normalized_assets {
        let loc = classify_asset_location(
            &norm_root,
            &asset.source_path,
            norm_src,
            config.case_insensitive_fs,
        );

        if loc == AssetLocationKind::InternalMedia {
            let rel = match relative_to_root(&norm_root, norm_src, config.case_insensitive_fs) {
                Some(r) => r,
                None => norm_src.clone(),
            };
            existing_by_hash
                .entry(digest.clone())
                .or_insert_with(|| rel.clone());
            occupied_targets.insert(path_key(&rel, config.case_insensitive_fs), digest.clone());
            asset_target_map.insert(asset.asset_id.clone(), rel.clone());
            kept_in_place += 1;
            operations.push(CollectOperation {
                asset_id: asset.asset_id.clone(),
                source_path: norm_src.clone(),
                target_relative_path: Some(rel),
                action: CollectActionKind::KeepInPlace,
                content_sha256: digest.clone(),
                bytes_to_copy: 0,
                conflict_resolved: false,
                conflict_reason: None,
            });
            continue;
        }

        if !asset.exists_on_disk {
            match config.missing_policy {
                MissingAssetPolicy::FailFast => {
                    return Err(CollectError::SourceMissing {
                        asset_id: asset.asset_id.clone(),
                        source_path: asset.source_path.clone(),
                    });
                }
                MissingAssetPolicy::SkipAndReport => {
                    skipped_missing += 1;
                    missing_asset_ids.push(asset.asset_id.clone());
                    warnings_zh.push(format!(
                        "跳过缺失外部资产 {}（{}）",
                        asset.asset_id, asset.source_path
                    ));
                    operations.push(CollectOperation {
                        asset_id: asset.asset_id.clone(),
                        source_path: norm_src.clone(),
                        target_relative_path: None,
                        action: CollectActionKind::SkipMissing,
                        content_sha256: digest.clone(),
                        bytes_to_copy: 0,
                        conflict_resolved: false,
                        conflict_reason: None,
                    });
                    continue;
                }
            }
        }

        if asset.size_bytes == 0 {
            return Err(CollectError::ZeroSizeExternalAsset {
                asset_id: asset.asset_id.clone(),
            });
        }

        if loc == AssetLocationKind::TempCache {
            warnings_zh.push(format!(
                "资产 {} 位于临时缓存目录（{}），建议归集后清理引用",
                asset.asset_id, norm_src
            ));
        }

        let canonical_key = path_key(norm_src, config.case_insensitive_fs);

        if config.dedup_strategy == DuplicateDedupStrategy::DeduplicateByContentHash {
            if let Some(existing_rel) = existing_by_hash.get(digest) {
                asset_target_map.insert(asset.asset_id.clone(), existing_rel.clone());
                dedup_reused += 1;
                saved_bytes_by_dedup = saved_bytes_by_dedup.saturating_add(asset.size_bytes);
                operations.push(CollectOperation {
                    asset_id: asset.asset_id.clone(),
                    source_path: norm_src.clone(),
                    target_relative_path: Some(existing_rel.clone()),
                    action: CollectActionKind::ReuseExistingHashMatch,
                    content_sha256: digest.clone(),
                    bytes_to_copy: 0,
                    conflict_resolved: false,
                    conflict_reason: None,
                });
                continue;
            }
            if let Some(planned_rel) = planned_by_hash.get(digest) {
                asset_target_map.insert(asset.asset_id.clone(), planned_rel.clone());
                dedup_reused += 1;
                saved_bytes_by_dedup = saved_bytes_by_dedup.saturating_add(asset.size_bytes);
                operations.push(CollectOperation {
                    asset_id: asset.asset_id.clone(),
                    source_path: norm_src.clone(),
                    target_relative_path: Some(planned_rel.clone()),
                    action: CollectActionKind::ReusePlannedCopy,
                    content_sha256: digest.clone(),
                    bytes_to_copy: 0,
                    conflict_resolved: false,
                    conflict_reason: None,
                });
                continue;
            }
        } else if config.dedup_strategy == DuplicateDedupStrategy::DeduplicateByCanonicalPath
            && let Some(planned_rel) = planned_by_canonical_path.get(&canonical_key)
        {
            asset_target_map.insert(asset.asset_id.clone(), planned_rel.clone());
            dedup_reused += 1;
            saved_bytes_by_dedup = saved_bytes_by_dedup.saturating_add(asset.size_bytes);
            operations.push(CollectOperation {
                asset_id: asset.asset_id.clone(),
                source_path: norm_src.clone(),
                target_relative_path: Some(planned_rel.clone()),
                action: CollectActionKind::ReusePlannedCopy,
                content_sha256: digest.clone(),
                bytes_to_copy: 0,
                conflict_resolved: false,
                conflict_reason: None,
            });
            continue;
        }

        let (target_rel, conflict_resolved, conflict_reason) = resolve_conflict_target(
            config,
            &norm_media,
            asset,
            digest,
            norm_src,
            &occupied_targets,
        )?;
        if conflict_resolved {
            conflicts_resolved += 1;
            if let Some(r) = &conflict_reason {
                warnings_zh.push(format!(
                    "已消解冲突（资产 {}）：{r} -> {target_rel}",
                    asset.asset_id
                ));
            }
        }

        occupied_targets.insert(
            path_key(&target_rel, config.case_insensitive_fs),
            digest.clone(),
        );
        planned_by_hash.insert(digest.clone(), target_rel.clone());
        planned_by_canonical_path.insert(canonical_key, target_rel.clone());
        asset_target_map.insert(asset.asset_id.clone(), target_rel.clone());

        copied_new += 1;
        total_bytes_to_copy = total_bytes_to_copy.saturating_add(asset.size_bytes);
        operations.push(CollectOperation {
            asset_id: asset.asset_id.clone(),
            source_path: norm_src.clone(),
            target_relative_path: Some(target_rel),
            action: CollectActionKind::CopyNew,
            content_sha256: digest.clone(),
            bytes_to_copy: asset.size_bytes,
            conflict_resolved,
            conflict_reason,
        });
    }

    if let Some(avail) = config.available_disk_bytes
        && total_bytes_to_copy > avail
    {
        return Err(CollectError::QuotaExceeded {
            required_bytes: total_bytes_to_copy,
            available_bytes: avail,
        });
    }

    let mut rewrites: Vec<PathRewriteEntry> = Vec::with_capacity(refs.len());
    for r in refs {
        if let Some(new_rel) = asset_target_map.get(&r.asset_id) {
            let changed = path_key(&r.original_ref_path, config.case_insensitive_fs)
                != path_key(new_rel, config.case_insensitive_fs);
            rewrites.push(PathRewriteEntry {
                ref_id: r.ref_id.clone(),
                asset_id: r.asset_id.clone(),
                old_path: r.original_ref_path.clone(),
                new_relative_path: new_rel.clone(),
                changed,
            });
        }
    }

    let total_considered = total_bytes_to_copy.saturating_add(saved_bytes_by_dedup);
    let savings_bps = if total_considered == 0 {
        0
    } else {
        let ratio = (u128::from(saved_bytes_by_dedup) * 10_000u128) / u128::from(total_considered);
        ratio as u32
    };

    let fingerprint = compute_plan_fingerprint(&operations, &rewrites);

    let plan = CollectPlan {
        config_media_subdir: norm_media,
        dry_run: config.dry_run,
        operations,
        rewrites,
        missing_asset_ids,
        warnings_zh,
        summary: CollectSummary {
            total_assets: assets.len(),
            kept_in_place,
            copied_new,
            dedup_reused,
            conflicts_resolved,
            skipped_missing,
            total_bytes_to_copy,
            saved_bytes_by_dedup,
            savings_bps,
        },
        plan_fingerprint_hex: fingerprint,
    };

    verify_collect_plan_integrity(&plan, refs, config.case_insensitive_fs)?;
    Ok(plan)
}

pub fn verify_collect_plan_integrity(
    plan: &CollectPlan,
    refs: &[ProjectAssetRef],
    case_insensitive: bool,
) -> Result<(), CollectError> {
    let mut target_hash_map: BTreeMap<String, String> = BTreeMap::new();
    let mut missing_set: BTreeSet<&str> = BTreeSet::new();
    for mid in &plan.missing_asset_ids {
        missing_set.insert(mid.as_str());
    }

    for op in &plan.operations {
        if let Some(rel) = &op.target_relative_path {
            let key = path_key(rel, case_insensitive);
            if let Some(prev_hash) = target_hash_map.get(&key) {
                if prev_hash != &op.content_sha256 {
                    return Err(CollectError::PlanIntegrityViolation {
                        detail: format!("目标路径 {rel} 被映射到多个不同的哈希摘要"),
                    });
                }
            } else {
                target_hash_map.insert(key, op.content_sha256.clone());
            }
        }
    }

    let rewritten_ids: BTreeSet<&str> = plan.rewrites.iter().map(|r| r.ref_id.as_str()).collect();
    for r in refs {
        if !missing_set.contains(r.asset_id.as_str()) && !rewritten_ids.contains(r.ref_id.as_str())
        {
            return Err(CollectError::PlanIntegrityViolation {
                detail: format!("引用 {}（资产 {}）未在重写表中覆盖", r.ref_id, r.asset_id),
            });
        }
    }

    Ok(())
}

pub fn format_collect_summary_zh(plan: &CollectPlan) -> String {
    let s = &plan.summary;
    let mode = if plan.dry_run { "演练" } else { "执行" };
    format!(
        "[{mode}] 资产总数 {}，保留原位 {}，新复制 {}，哈希/路径去重复用 {}，冲突消解 {}，缺失跳过 {}，待复制 {} 字节，节省 {} 字节（{} bps），指纹 {}",
        s.total_assets,
        s.kept_in_place,
        s.copied_new,
        s.dedup_reused,
        s.conflicts_resolved,
        s.skipped_missing,
        s.total_bytes_to_copy,
        s.saved_bytes_by_dedup,
        s.savings_bps,
        plan.plan_fingerprint_hex
    )
}

#[cfg(test)]
mod tests;
