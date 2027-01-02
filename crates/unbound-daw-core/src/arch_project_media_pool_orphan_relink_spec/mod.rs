use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MARKER_FREQ_HZ: u16 = 1000;
const DEFAULT_MARKER_GAIN_DB_TENTHS: i16 = -240;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct AssetId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ContentHash64(pub u64);

impl ContentHash64 {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut hash = FNV_OFFSET_BASIS;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Self(hash)
    }

    pub fn from_hex(hex: &str) -> Result<Self, OrphanRelinkError> {
        let trimmed = hex.trim();
        if trimmed.len() != 16 {
            return Err(OrphanRelinkError::InvalidHexHash(trimmed.to_string()));
        }
        let mut value: u64 = 0;
        for byte in trimmed.bytes() {
            let nibble = match byte {
                b'0'..=b'9' => u64::from(byte - b'0'),
                b'a'..=b'f' => u64::from(byte - b'a' + 10),
                b'A'..=b'F' => u64::from(byte - b'A' + 10),
                _ => return Err(OrphanRelinkError::InvalidHexHash(trimmed.to_string())),
            };
            value = (value << 4) | nibble;
        }
        Ok(Self(value))
    }

    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AudioFormatSignature {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub frame_count: u64,
}

impl AudioFormatSignature {
    pub fn validate(&self) -> Result<(), OrphanRelinkError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(OrphanRelinkError::InvalidAudioFormat(
                "采样率超出支持范围（8000 至 384000 赫兹）".to_string(),
            ));
        }
        if self.channels == 0 || self.channels > 128 {
            return Err(OrphanRelinkError::InvalidAudioFormat(
                "声道数必须在 1 至 128 之间".to_string(),
            ));
        }
        if !matches!(self.bit_depth, 8 | 16 | 24 | 32 | 64) {
            return Err(OrphanRelinkError::InvalidAudioFormat(
                "位深仅支持 8、16、24、32 或 64 位".to_string(),
            ));
        }
        if self.frame_count == 0 {
            return Err(OrphanRelinkError::InvalidAudioFormat(
                "音频帧数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn is_compatible_with(&self, other: &Self, max_frame_drift_pct: u8) -> bool {
        if self.sample_rate_hz != other.sample_rate_hz || self.channels != other.channels {
            return false;
        }
        let larger = self.frame_count.max(other.frame_count);
        let diff = self.frame_count.abs_diff(other.frame_count);
        if larger == 0 {
            return false;
        }
        let allowed = u128::from(larger) * u128::from(max_frame_drift_pct);
        u128::from(diff) * 100 <= allowed
    }

    pub fn is_exact_match(&self, other: &Self) -> bool {
        self.sample_rate_hz == other.sample_rate_hz
            && self.channels == other.channels
            && self.bit_depth == other.bit_depth
            && self.frame_count == other.frame_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MediaPoolState {
    Online,
    Offline,
    Relinked,
    PlaceholderActive,
    Quarantined,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CandidateSourceKind {
    ProjectMediaFolder,
    SiblingBackupFolder,
    UserSearchRoot,
    SharedLibraryPool,
    ExternalRemovableVolume,
}

impl CandidateSourceKind {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::ProjectMediaFolder => 1,
            Self::SiblingBackupFolder => 2,
            Self::UserSearchRoot => 3,
            Self::SharedLibraryPool => 4,
            Self::ExternalRemovableVolume => 5,
        }
    }

    pub fn source_bonus(self) -> u16 {
        match self {
            Self::ProjectMediaFolder => 40,
            Self::SiblingBackupFolder => 30,
            Self::UserSearchRoot => 20,
            Self::SharedLibraryPool => 10,
            Self::ExternalRemovableVolume => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MatchTier {
    ExactFullHash,
    PartialHashAndFormat,
    ExactPathAndSize,
    FileNameSizeAndDuration,
    FuzzyNameAndFormat,
}

impl MatchTier {
    pub fn base_score(self) -> u16 {
        match self {
            Self::ExactFullHash => 960,
            Self::PartialHashAndFormat => 800,
            Self::ExactPathAndSize => 680,
            Self::FileNameSizeAndDuration => 500,
            Self::FuzzyNameAndFormat => 300,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactFullHash => "完整内容哈希精确匹配",
            Self::PartialHashAndFormat => "头部局部哈希与格式匹配",
            Self::ExactPathAndSize => "原路径与文件大小一致",
            Self::FileNameSizeAndDuration => "文件名、大小与时长一致",
            Self::FuzzyNameAndFormat => "归一化文件名与格式近似匹配",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RelinkConfidence {
    AutoSafe,
    ManualReview,
    Rejected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaceholderStrategy {
    SilenceKeepDuration,
    OfflineMarkerTone,
    BypassClipMute,
    BlockExportFailFast,
}

impl PlaceholderStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SilenceKeepDuration => "静音占位并保留原始时长",
            Self::OfflineMarkerTone => "离线提示音占位并保留原始时长",
            Self::BypassClipMute => "静音旁路该素材片段",
            Self::BlockExportFailFast => "阻止离线导出直至补齐素材",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrphanAssetRecord {
    pub asset_id: AssetId,
    pub logical_name: String,
    pub original_path: String,
    pub file_size_bytes: u64,
    pub partial_hash: ContentHash64,
    pub full_hash: Option<ContentHash64>,
    pub format: AudioFormatSignature,
    pub project_ref_count: u32,
    pub last_known_epoch_ms: u64,
}

impl OrphanAssetRecord {
    pub fn validate(&self) -> Result<(), OrphanRelinkError> {
        if self.logical_name.trim().is_empty() {
            return Err(OrphanRelinkError::EmptyLogicalName);
        }
        let _ = normalize_media_path(&self.original_path)?;
        self.format.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateFileRecord {
    pub candidate_id: u64,
    pub source_kind: CandidateSourceKind,
    pub normalized_path: String,
    pub file_name: String,
    pub file_size_bytes: u64,
    pub partial_hash: ContentHash64,
    pub full_hash: Option<ContentHash64>,
    pub format: AudioFormatSignature,
    pub modified_epoch_ms: u64,
    pub readable: bool,
    pub is_symlink_escape: bool,
}

impl CandidateFileRecord {
    pub fn validate(&self) -> Result<(), OrphanRelinkError> {
        let _ = normalize_media_path(&self.normalized_path)?;
        if self.file_name.trim().is_empty() {
            return Err(OrphanRelinkError::EmptyPath);
        }
        self.format.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelinkPolicyConfig {
    pub allow_partial_hash_auto_relink: bool,
    pub allow_name_size_auto_relink: bool,
    pub require_format_compatibility: bool,
    pub reject_symlink_escape: bool,
    pub max_frame_count_drift_pct: u8,
    pub min_auto_score: u16,
    pub max_candidates_per_asset: usize,
    pub ambiguity_score_margin: u16,
    pub placeholder_fallback: PlaceholderStrategy,
}

impl Default for RelinkPolicyConfig {
    fn default() -> Self {
        Self {
            allow_partial_hash_auto_relink: true,
            allow_name_size_auto_relink: false,
            require_format_compatibility: true,
            reject_symlink_escape: true,
            max_frame_count_drift_pct: 1,
            min_auto_score: 800,
            max_candidates_per_asset: 16,
            ambiguity_score_margin: 5,
            placeholder_fallback: PlaceholderStrategy::SilenceKeepDuration,
        }
    }
}

impl RelinkPolicyConfig {
    pub fn validate(&self) -> Result<(), OrphanRelinkError> {
        if self.max_frame_count_drift_pct > 100 {
            return Err(OrphanRelinkError::InvalidPolicy(
                "允许的帧数偏差百分比不得超过 100".to_string(),
            ));
        }
        if self.min_auto_score > 1000 {
            return Err(OrphanRelinkError::InvalidPolicy(
                "自动重链接最低分不得超过 1000".to_string(),
            ));
        }
        if self.max_candidates_per_asset == 0 {
            return Err(OrphanRelinkError::InvalidPolicy(
                "每个素材的候选数量上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatchEvaluation {
    pub candidate_id: u64,
    pub normalized_path: String,
    pub tier: MatchTier,
    pub confidence: RelinkConfidence,
    pub source_kind: CandidateSourceKind,
    pub score: u16,
    pub modified_epoch_ms: u64,
    pub reason_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlaceholderDescriptor {
    pub asset_id: AssetId,
    pub strategy: PlaceholderStrategy,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub marker_freq_hz: u16,
    pub marker_gain_db_tenths: i16,
    pub blocks_offline_export: bool,
    pub status_label_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RelinkDecision {
    RelinkedAuto {
        asset_id: AssetId,
        candidate_id: u64,
        tier: MatchTier,
        score: u16,
        target_path: String,
        source_kind: CandidateSourceKind,
    },
    NeedsManualReview {
        asset_id: AssetId,
        candidates: Vec<MatchEvaluation>,
        ambiguous: bool,
    },
    MissingPlaceholder {
        asset_id: AssetId,
        placeholder: PlaceholderDescriptor,
    },
    QuarantinedConflict {
        asset_id: AssetId,
        reason_zh: String,
    },
}

impl RelinkDecision {
    pub fn resulting_state(&self) -> MediaPoolState {
        match self {
            Self::RelinkedAuto { .. } => MediaPoolState::Relinked,
            Self::NeedsManualReview { .. } => MediaPoolState::Offline,
            Self::MissingPlaceholder { .. } => MediaPoolState::PlaceholderActive,
            Self::QuarantinedConflict { .. } => MediaPoolState::Quarantined,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrphanRelinkReport {
    pub decisions: BTreeMap<AssetId, RelinkDecision>,
    pub auto_relinked_count: usize,
    pub manual_review_count: usize,
    pub placeholder_count: usize,
    pub quarantined_count: usize,
    pub rejected_symlink_count: usize,
    pub rejected_unreadable_count: usize,
    pub digest_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OrphanRelinkError {
    EmptyLogicalName,
    EmptyPath,
    InvalidHexHash(String),
    InvalidAudioFormat(String),
    InvalidPolicy(String),
    DuplicateAssetId(u64),
    DuplicateCandidateId(u64),
    SymlinkEscapeBlocked(String),
    CandidateUnreadable(String),
    AmbiguousMatch(u64),
    ExportBlockedByOfflineAssets(usize),
}

impl OrphanRelinkError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyLogicalName => "孤儿素材逻辑名称不能为空".to_string(),
            Self::EmptyPath => "素材文件路径不能为空".to_string(),
            Self::InvalidHexHash(raw) => format!("无效的十六进制内容哈希：{raw}"),
            Self::InvalidAudioFormat(reason) => format!("音频格式参数无效：{reason}"),
            Self::InvalidPolicy(reason) => format!("重链接策略配置无效：{reason}"),
            Self::DuplicateAssetId(id) => format!("存在重复的孤儿素材编号：{id}"),
            Self::DuplicateCandidateId(id) => format!("存在重复的候选文件编号：{id}"),
            Self::SymlinkEscapeBlocked(path) => format!("已拦截越界符号链接候选文件：{path}"),
            Self::CandidateUnreadable(path) => format!("候选文件不可读取：{path}"),
            Self::AmbiguousMatch(id) => format!("素材 {id} 存在多个分值相近的高置信候选"),
            Self::ExportBlockedByOfflineAssets(count) => {
                format!("仍有 {count} 个离线占位素材阻止导出")
            }
        }
    }
}

impl fmt::Display for OrphanRelinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for OrphanRelinkError {}

pub fn normalize_media_path(raw: &str) -> Result<String, OrphanRelinkError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(OrphanRelinkError::EmptyPath);
    }
    let replaced = trimmed.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    let absolute = replaced.starts_with('/');
    for segment in replaced.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if let Some(last) = parts.last()
                && *last != ".."
            {
                parts.pop();
                continue;
            }
            if !absolute {
                parts.push("..");
            }
            continue;
        }
        parts.push(segment);
    }
    let joined = parts.join("/");
    if absolute {
        Ok(format!("/{joined}"))
    } else if joined.is_empty() {
        Err(OrphanRelinkError::EmptyPath)
    } else {
        Ok(joined)
    }
}

pub fn extract_file_name(path: &str) -> String {
    match path.rsplit('/').next() {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => path.to_string(),
    }
}

fn normalize_stem(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    let stem = match lower.rsplit_once('.') {
        Some((prefix, _)) => prefix,
        None => lower.as_str(),
    };
    let mut out = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        }
    }
    out
}

pub fn evaluate_candidate(
    orphan: &OrphanAssetRecord,
    candidate: &CandidateFileRecord,
    policy: &RelinkPolicyConfig,
) -> Option<MatchEvaluation> {
    if !candidate.readable {
        return None;
    }
    if policy.reject_symlink_escape && candidate.is_symlink_escape {
        return None;
    }
    let orphan_path = normalize_media_path(&orphan.original_path).ok()?;
    let candidate_path = normalize_media_path(&candidate.normalized_path).ok()?;
    let format_compatible = orphan
        .format
        .is_compatible_with(&candidate.format, policy.max_frame_count_drift_pct);
    if policy.require_format_compatibility && !format_compatible {
        return None;
    }

    let tier = match (orphan.full_hash, candidate.full_hash) {
        (Some(expected), Some(actual)) if expected == actual => Some(MatchTier::ExactFullHash),
        _ if orphan.partial_hash == candidate.partial_hash && format_compatible => {
            Some(MatchTier::PartialHashAndFormat)
        }
        _ if orphan_path == candidate_path
            && orphan.file_size_bytes == candidate.file_size_bytes =>
        {
            Some(MatchTier::ExactPathAndSize)
        }
        _ => {
            let orphan_name = extract_file_name(&orphan_path).to_ascii_lowercase();
            let candidate_name = candidate.file_name.trim().to_ascii_lowercase();
            if orphan_name == candidate_name
                && orphan.file_size_bytes == candidate.file_size_bytes
                && format_compatible
            {
                Some(MatchTier::FileNameSizeAndDuration)
            } else if !normalize_stem(&orphan_name).is_empty()
                && normalize_stem(&orphan_name) == normalize_stem(&candidate_name)
                && format_compatible
            {
                Some(MatchTier::FuzzyNameAndFormat)
            } else {
                None
            }
        }
    }?;

    let mut score = tier
        .base_score()
        .saturating_add(candidate.source_kind.source_bonus());
    if orphan.format.is_exact_match(&candidate.format) && score < 1000 {
        score = score.min(1000);
    }
    if score > 1000 {
        score = 1000;
    }

    let confidence = match tier {
        MatchTier::ExactFullHash if score >= policy.min_auto_score => RelinkConfidence::AutoSafe,
        MatchTier::PartialHashAndFormat
            if policy.allow_partial_hash_auto_relink && score >= policy.min_auto_score =>
        {
            RelinkConfidence::AutoSafe
        }
        MatchTier::ExactPathAndSize | MatchTier::FileNameSizeAndDuration
            if policy.allow_name_size_auto_relink && score >= policy.min_auto_score =>
        {
            RelinkConfidence::AutoSafe
        }
        MatchTier::ExactFullHash
        | MatchTier::PartialHashAndFormat
        | MatchTier::ExactPathAndSize
        | MatchTier::FileNameSizeAndDuration
        | MatchTier::FuzzyNameAndFormat => RelinkConfidence::ManualReview,
    };

    Some(MatchEvaluation {
        candidate_id: candidate.candidate_id,
        normalized_path: candidate_path,
        tier,
        confidence,
        source_kind: candidate.source_kind,
        score,
        modified_epoch_ms: candidate.modified_epoch_ms,
        reason_zh: tier.label_zh().to_string(),
    })
}

pub fn rank_candidates(
    orphan: &OrphanAssetRecord,
    candidates: &[CandidateFileRecord],
    policy: &RelinkPolicyConfig,
) -> Vec<MatchEvaluation> {
    let mut ranked: Vec<MatchEvaluation> = candidates
        .iter()
        .filter_map(|candidate| evaluate_candidate(orphan, candidate, policy))
        .collect();
    ranked.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.tier.cmp(&right.tier))
            .then_with(|| {
                left.source_kind
                    .priority_rank()
                    .cmp(&right.source_kind.priority_rank())
            })
            .then_with(|| right.modified_epoch_ms.cmp(&left.modified_epoch_ms))
            .then_with(|| left.normalized_path.cmp(&right.normalized_path))
            .then_with(|| left.candidate_id.cmp(&right.candidate_id))
    });
    if ranked.len() > policy.max_candidates_per_asset {
        ranked.truncate(policy.max_candidates_per_asset);
    }
    ranked
}

pub fn build_placeholder(
    orphan: &OrphanAssetRecord,
    strategy: PlaceholderStrategy,
) -> Result<PlaceholderDescriptor, OrphanRelinkError> {
    orphan.format.validate()?;
    let (marker_freq_hz, marker_gain_db_tenths, blocks_offline_export) = match strategy {
        PlaceholderStrategy::SilenceKeepDuration => (0, -960, false),
        PlaceholderStrategy::OfflineMarkerTone => {
            (DEFAULT_MARKER_FREQ_HZ, DEFAULT_MARKER_GAIN_DB_TENTHS, false)
        }
        PlaceholderStrategy::BypassClipMute => (0, -960, false),
        PlaceholderStrategy::BlockExportFailFast => (0, -960, true),
    };
    Ok(PlaceholderDescriptor {
        asset_id: orphan.asset_id,
        strategy,
        sample_rate_hz: orphan.format.sample_rate_hz,
        channels: orphan.format.channels,
        frame_count: orphan.format.frame_count,
        marker_freq_hz,
        marker_gain_db_tenths,
        blocks_offline_export,
        status_label_zh: strategy.label_zh().to_string(),
    })
}

pub fn resolve_orphan_asset(
    orphan: &OrphanAssetRecord,
    candidates: &[CandidateFileRecord],
    policy: &RelinkPolicyConfig,
) -> Result<RelinkDecision, OrphanRelinkError> {
    orphan.validate()?;
    policy.validate()?;
    let ranked = rank_candidates(orphan, candidates, policy);
    let Some(best) = ranked.first() else {
        let placeholder = build_placeholder(orphan, policy.placeholder_fallback)?;
        return Ok(RelinkDecision::MissingPlaceholder {
            asset_id: orphan.asset_id,
            placeholder,
        });
    };
    if best.confidence == RelinkConfidence::AutoSafe {
        if let Some(second) = ranked.get(1)
            && second.confidence == RelinkConfidence::AutoSafe
            && best.score.saturating_sub(second.score) <= policy.ambiguity_score_margin
            && best.normalized_path != second.normalized_path
        {
            return Ok(RelinkDecision::NeedsManualReview {
                asset_id: orphan.asset_id,
                candidates: ranked,
                ambiguous: true,
            });
        }
        return Ok(RelinkDecision::RelinkedAuto {
            asset_id: orphan.asset_id,
            candidate_id: best.candidate_id,
            tier: best.tier,
            score: best.score,
            target_path: best.normalized_path.clone(),
            source_kind: best.source_kind,
        });
    }
    Ok(RelinkDecision::NeedsManualReview {
        asset_id: orphan.asset_id,
        candidates: ranked,
        ambiguous: false,
    })
}

fn compute_report_digest(decisions: &BTreeMap<AssetId, RelinkDecision>) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    let feed = |state: &mut u64, bytes: &[u8]| {
        for byte in bytes {
            *state ^= u64::from(*byte);
            *state = state.wrapping_mul(FNV_PRIME);
        }
    };
    for (asset_id, decision) in decisions {
        feed(&mut hash, &asset_id.0.to_le_bytes());
        match decision {
            RelinkDecision::RelinkedAuto {
                candidate_id,
                score,
                target_path,
                ..
            } => {
                feed(&mut hash, b"A");
                feed(&mut hash, &candidate_id.to_le_bytes());
                feed(&mut hash, &score.to_le_bytes());
                feed(&mut hash, target_path.as_bytes());
            }
            RelinkDecision::NeedsManualReview {
                candidates,
                ambiguous,
                ..
            } => {
                feed(&mut hash, if *ambiguous { b"M1" } else { b"M0" });
                feed(&mut hash, &(candidates.len() as u64).to_le_bytes());
            }
            RelinkDecision::MissingPlaceholder { placeholder, .. } => {
                feed(&mut hash, b"P");
                feed(&mut hash, placeholder.status_label_zh.as_bytes());
            }
            RelinkDecision::QuarantinedConflict { reason_zh, .. } => {
                feed(&mut hash, b"Q");
                feed(&mut hash, reason_zh.as_bytes());
            }
        }
    }
    format!("{hash:016x}")
}

pub fn plan_batch_relink(
    orphans: &[OrphanAssetRecord],
    candidates: &[CandidateFileRecord],
    policy: &RelinkPolicyConfig,
) -> Result<OrphanRelinkReport, OrphanRelinkError> {
    policy.validate()?;
    let mut seen_assets: BTreeSet<AssetId> = BTreeSet::new();
    for orphan in orphans {
        orphan.validate()?;
        if !seen_assets.insert(orphan.asset_id) {
            return Err(OrphanRelinkError::DuplicateAssetId(orphan.asset_id.0));
        }
    }
    let mut seen_candidates: BTreeSet<u64> = BTreeSet::new();
    let mut rejected_symlink_count: usize = 0;
    let mut rejected_unreadable_count: usize = 0;
    for candidate in candidates {
        candidate.validate()?;
        if !seen_candidates.insert(candidate.candidate_id) {
            return Err(OrphanRelinkError::DuplicateCandidateId(
                candidate.candidate_id,
            ));
        }
        if candidate.is_symlink_escape {
            rejected_symlink_count += 1;
        }
        if !candidate.readable {
            rejected_unreadable_count += 1;
        }
    }

    let mut decisions: BTreeMap<AssetId, RelinkDecision> = BTreeMap::new();
    let mut sorted_orphans: Vec<&OrphanAssetRecord> = orphans.iter().collect();
    sorted_orphans.sort_by_key(|record| record.asset_id);

    let mut auto_relinked_count: usize = 0;
    let mut manual_review_count: usize = 0;
    let mut placeholder_count: usize = 0;
    let mut quarantined_count: usize = 0;

    for orphan in sorted_orphans {
        let decision = resolve_orphan_asset(orphan, candidates, policy)?;
        match &decision {
            RelinkDecision::RelinkedAuto { .. } => auto_relinked_count += 1,
            RelinkDecision::NeedsManualReview { .. } => manual_review_count += 1,
            RelinkDecision::MissingPlaceholder { .. } => placeholder_count += 1,
            RelinkDecision::QuarantinedConflict { .. } => quarantined_count += 1,
        }
        decisions.insert(orphan.asset_id, decision);
    }

    let digest_hex = compute_report_digest(&decisions);
    Ok(OrphanRelinkReport {
        decisions,
        auto_relinked_count,
        manual_review_count,
        placeholder_count,
        quarantined_count,
        rejected_symlink_count,
        rejected_unreadable_count,
        digest_hex,
    })
}

pub fn validate_export_readiness(report: &OrphanRelinkReport) -> Result<(), OrphanRelinkError> {
    let blocking_count = report
        .decisions
        .values()
        .filter(|decision| match decision {
            RelinkDecision::MissingPlaceholder { placeholder, .. } => {
                placeholder.blocks_offline_export
            }
            RelinkDecision::QuarantinedConflict { .. } => true,
            RelinkDecision::RelinkedAuto { .. } | RelinkDecision::NeedsManualReview { .. } => false,
        })
        .count();
    if blocking_count > 0 {
        return Err(OrphanRelinkError::ExportBlockedByOfflineAssets(
            blocking_count,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
