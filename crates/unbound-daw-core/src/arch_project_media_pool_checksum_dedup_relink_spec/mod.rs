use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentDigest {
    algorithm: DigestAlgorithm,
    hex: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DigestAlgorithm {
    Sha256,
    Blake3,
    XxHash128,
}

impl DigestAlgorithm {
    pub fn expected_hex_len(self) -> usize {
        match self {
            Self::Sha256 => 64,
            Self::Blake3 => 64,
            Self::XxHash128 => 32,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Blake3 => "blake3",
            Self::XxHash128 => "xxhash128",
        }
    }
}

impl ContentDigest {
    pub fn new(algorithm: DigestAlgorithm, hex: &str) -> Result<Self, MediaPoolError> {
        let trimmed = hex.trim();
        let expected_len = algorithm.expected_hex_len();
        if trimmed.len() != expected_len {
            return Err(MediaPoolError::InvalidDigest(format!(
                "哈希算法 {} 需要 {} 位十六进制字符，实际为 {} 位",
                algorithm.label(),
                expected_len,
                trimmed.len()
            )));
        }
        let mut normalized = String::with_capacity(expected_len);
        for ch in trimmed.chars() {
            if !ch.is_ascii_hexdigit() {
                return Err(MediaPoolError::InvalidDigest(format!(
                    "哈希值包含非法十六进制字符 '{}'",
                    ch
                )));
            }
            normalized.push(ch.to_ascii_lowercase());
        }
        Ok(Self {
            algorithm,
            hex: normalized,
        })
    }

    pub fn algorithm(&self) -> DigestAlgorithm {
        self.algorithm
    }

    pub fn as_hex(&self) -> &str {
        &self.hex
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algorithm.label(), self.hex)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub duration_ms: u64,
    pub bit_depth: u16,
}

impl AudioSpec {
    pub fn validate(&self) -> Result<(), MediaPoolError> {
        if self.sample_rate_hz == 0 {
            return Err(MediaPoolError::InvalidAudioSpec(
                "采样率必须大于 0".to_string(),
            ));
        }
        if self.channels == 0 {
            return Err(MediaPoolError::InvalidAudioSpec(
                "声道数必须大于 0".to_string(),
            ));
        }
        if self.bit_depth == 0 {
            return Err(MediaPoolError::InvalidAudioSpec(
                "位深必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaStatus {
    Online,
    Offline,
    Archived,
    Quarantined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaAssetEntry {
    pub asset_id: String,
    pub file_name: String,
    pub current_path: String,
    pub byte_size: u64,
    pub digest: ContentDigest,
    pub spec: AudioSpec,
    pub modified_epoch_sec: u64,
    pub status: MediaStatus,
    pub ref_count: u64,
    pub owners: BTreeSet<String>,
    pub merged_aliases: BTreeSet<String>,
}

impl MediaAssetEntry {
    pub fn is_orphan(&self) -> bool {
        self.ref_count == 0 && self.owners.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaPoolError {
    EmptyIdentifier(String),
    InvalidDigest(String),
    InvalidAudioSpec(String),
    AssetAlreadyExists(String),
    AssetNotFound(String),
    DigestMismatch {
        asset_id: String,
        expected: String,
        actual: String,
    },
    DuplicateMergeSelf(String),
    OwnerNotBound {
        asset_id: String,
        owner_id: String,
    },
    InvalidWeights(String),
    UnresolvedConflict {
        asset_id: String,
        reason: String,
    },
    SnapshotNotFound(u64),
    RelinkTargetOccupied {
        asset_id: String,
        target_path: String,
        existing_asset_id: String,
    },
    InvalidThreshold(String),
}

impl fmt::Display for MediaPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空: {}", field),
            Self::InvalidDigest(msg) => write!(f, "无效内容哈希: {}", msg),
            Self::InvalidAudioSpec(msg) => write!(f, "无效音频规格: {}", msg),
            Self::AssetAlreadyExists(id) => write!(f, "素材已存在于媒体池: {}", id),
            Self::AssetNotFound(id) => write!(f, "未找到指定素材: {}", id),
            Self::DigestMismatch {
                asset_id,
                expected,
                actual,
            } => write!(
                f,
                "素材 {} 哈希不一致，预期 {}，实际 {}",
                asset_id, expected, actual
            ),
            Self::DuplicateMergeSelf(id) => write!(f, "不能将素材 {} 合并至自身", id),
            Self::OwnerNotBound { asset_id, owner_id } => {
                write!(f, "素材 {} 未绑定引用方 {}", asset_id, owner_id)
            }
            Self::InvalidWeights(msg) => write!(f, "无效重链评分权重: {}", msg),
            Self::UnresolvedConflict { asset_id, reason } => {
                write!(f, "素材 {} 存在未解决冲突: {}", asset_id, reason)
            }
            Self::SnapshotNotFound(id) => write!(f, "未找到回滚快照编号: {}", id),
            Self::RelinkTargetOccupied {
                asset_id,
                target_path,
                existing_asset_id,
            } => write!(
                f,
                "素材 {} 重链目标路径 {} 已被素材 {} 占用",
                asset_id, target_path, existing_asset_id
            ),
            Self::InvalidThreshold(msg) => write!(f, "无效重链评分阈值: {}", msg),
        }
    }
}

impl std::error::Error for MediaPoolError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DedupMergeRecord {
    pub primary_asset_id: String,
    pub duplicate_asset_id: String,
    pub digest: ContentDigest,
    pub reclaimed_bytes: u64,
    pub transferred_owners: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveCompactionPlan {
    pub orphan_asset_ids: BTreeSet<String>,
    pub archivable_bytes: u64,
    pub duplicate_groups: BTreeMap<ContentDigest, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateFileInfo {
    pub path: String,
    pub file_name: String,
    pub byte_size: u64,
    pub digest: Option<ContentDigest>,
    pub spec: Option<AudioSpec>,
    pub modified_epoch_sec: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkScoringWeights {
    pub checksum_match: u32,
    pub size_match: u32,
    pub audio_spec_match: u32,
    pub file_name_match: u32,
    pub directory_proximity: u32,
    pub timestamp_proximity: u32,
}

impl RelinkScoringWeights {
    pub fn standard() -> Self {
        Self {
            checksum_match: 500,
            size_match: 200,
            audio_spec_match: 120,
            file_name_match: 100,
            directory_proximity: 50,
            timestamp_proximity: 30,
        }
    }

    pub fn validate(&self) -> Result<(), MediaPoolError> {
        let total = u64::from(self.checksum_match)
            + u64::from(self.size_match)
            + u64::from(self.audio_spec_match)
            + u64::from(self.file_name_match)
            + u64::from(self.directory_proximity)
            + u64::from(self.timestamp_proximity);
        if total == 0 {
            return Err(MediaPoolError::InvalidWeights(
                "评分权重总和必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn max_score(&self) -> u32 {
        self.checksum_match
            .saturating_add(self.size_match)
            .saturating_add(self.audio_spec_match)
            .saturating_add(self.file_name_match)
            .saturating_add(self.directory_proximity)
            .saturating_add(self.timestamp_proximity)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreBreakdown {
    pub checksum_score: u32,
    pub size_score: u32,
    pub audio_spec_score: u32,
    pub file_name_score: u32,
    pub directory_score: u32,
    pub timestamp_score: u32,
    pub total_score: u32,
    pub digest_conflict: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoredCandidate {
    pub candidate: CandidateFileInfo,
    pub breakdown: ScoreBreakdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictKind {
    AmbiguousTopScore,
    ChecksumMismatch,
    TargetPathOccupied,
    SizeMismatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkConflict {
    pub asset_id: String,
    pub kind: ConflictKind,
    pub message: String,
    pub candidate_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    AutoBestScore,
    PreferNewest,
    PreferCanonicalPath,
    ManualSelect(String),
    Skip,
    Quarantine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelinkOutcome {
    Relinked {
        asset_id: String,
        old_path: String,
        new_path: String,
        score: u32,
    },
    Skipped {
        asset_id: String,
        reason: String,
    },
    Quarantined {
        asset_id: String,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelinkReport {
    pub snapshot_id: u64,
    pub outcomes: Vec<RelinkOutcome>,
    pub conflicts: Vec<RelinkConflict>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub assets: BTreeMap<String, MediaAssetEntry>,
    pub digest_index: BTreeMap<ContentDigest, BTreeSet<String>>,
    pub alias_map: BTreeMap<String, String>,
    pub path_index: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct ProjectMediaPool {
    assets: BTreeMap<String, MediaAssetEntry>,
    digest_index: BTreeMap<ContentDigest, BTreeSet<String>>,
    alias_map: BTreeMap<String, String>,
    path_index: BTreeMap<String, String>,
    merge_history: Vec<DedupMergeRecord>,
    snapshots: BTreeMap<u64, PoolSnapshot>,
    next_snapshot_id: u64,
}

impl ProjectMediaPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_asset(&mut self, mut entry: MediaAssetEntry) -> Result<(), MediaPoolError> {
        ensure_non_empty(&entry.asset_id, "asset_id")?;
        ensure_non_empty(&entry.file_name, "file_name")?;
        ensure_non_empty(&entry.current_path, "current_path")?;
        entry.spec.validate()?;

        if self.assets.contains_key(&entry.asset_id) || self.alias_map.contains_key(&entry.asset_id)
        {
            return Err(MediaPoolError::AssetAlreadyExists(entry.asset_id));
        }

        if let Some(existing) = self.path_index.get(&entry.current_path) {
            return Err(MediaPoolError::RelinkTargetOccupied {
                asset_id: entry.asset_id,
                target_path: entry.current_path,
                existing_asset_id: existing.clone(),
            });
        }

        if !entry.owners.is_empty() && entry.ref_count < entry.owners.len() as u64 {
            entry.ref_count = entry.owners.len() as u64;
        }

        let id = entry.asset_id.clone();
        let digest = entry.digest.clone();
        let path = entry.current_path.clone();

        self.digest_index
            .entry(digest)
            .or_default()
            .insert(id.clone());
        self.path_index.insert(path, id.clone());
        self.assets.insert(id, entry);
        Ok(())
    }

    pub fn resolve_asset_id<'a>(&'a self, asset_id: &'a str) -> Option<&'a str> {
        if self.assets.contains_key(asset_id) {
            return Some(asset_id);
        }
        let mut current = asset_id;
        let mut visited = BTreeSet::new();
        while let Some(next) = self.alias_map.get(current) {
            if !visited.insert(current) {
                return None;
            }
            if self.assets.contains_key(next.as_str()) {
                return Some(next.as_str());
            }
            current = next.as_str();
        }
        None
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&MediaAssetEntry> {
        let resolved = self.resolve_asset_id(asset_id)?;
        self.assets.get(resolved)
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn find_by_digest(&self, digest: &ContentDigest) -> Vec<&MediaAssetEntry> {
        let Some(ids) = self.digest_index.get(digest) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.assets.get(id)).collect()
    }

    pub fn find_duplicate_groups(&self) -> BTreeMap<ContentDigest, Vec<String>> {
        let mut groups = BTreeMap::new();
        for (digest, ids) in &self.digest_index {
            if ids.len() > 1 {
                groups.insert(digest.clone(), ids.iter().cloned().collect());
            }
        }
        groups
    }

    pub fn add_owner(&mut self, asset_id: &str, owner_id: &str) -> Result<u64, MediaPoolError> {
        ensure_non_empty(owner_id, "owner_id")?;
        let resolved = self
            .resolve_asset_id(asset_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?
            .to_string();
        let entry = self
            .assets
            .get_mut(&resolved)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?;
        if entry.owners.insert(owner_id.to_string()) {
            entry.ref_count = entry.ref_count.saturating_add(1);
        }
        Ok(entry.ref_count)
    }

    pub fn release_owner(&mut self, asset_id: &str, owner_id: &str) -> Result<u64, MediaPoolError> {
        let resolved = self
            .resolve_asset_id(asset_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?
            .to_string();
        let entry = self
            .assets
            .get_mut(&resolved)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?;
        if !entry.owners.remove(owner_id) {
            return Err(MediaPoolError::OwnerNotBound {
                asset_id: resolved,
                owner_id: owner_id.to_string(),
            });
        }
        entry.ref_count = entry.ref_count.saturating_sub(1);
        Ok(entry.ref_count)
    }

    pub fn merge_duplicate(
        &mut self,
        primary_id: &str,
        duplicate_id: &str,
    ) -> Result<DedupMergeRecord, MediaPoolError> {
        let resolved_primary = self
            .resolve_asset_id(primary_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(primary_id.to_string()))?
            .to_string();
        let resolved_dup = self
            .resolve_asset_id(duplicate_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(duplicate_id.to_string()))?
            .to_string();

        if resolved_primary == resolved_dup {
            return Err(MediaPoolError::DuplicateMergeSelf(resolved_primary));
        }

        let primary_digest = self
            .assets
            .get(&resolved_primary)
            .ok_or_else(|| MediaPoolError::AssetNotFound(resolved_primary.clone()))?
            .digest
            .clone();
        let dup_entry = self
            .assets
            .get(&resolved_dup)
            .ok_or_else(|| MediaPoolError::AssetNotFound(resolved_dup.clone()))?
            .clone();

        if primary_digest != dup_entry.digest {
            return Err(MediaPoolError::DigestMismatch {
                asset_id: resolved_dup,
                expected: primary_digest.to_string(),
                actual: dup_entry.digest.to_string(),
            });
        }

        self.assets.remove(&resolved_dup);
        self.path_index.remove(&dup_entry.current_path);
        if let Some(bucket) = self.digest_index.get_mut(&dup_entry.digest) {
            bucket.remove(&resolved_dup);
            if bucket.is_empty() {
                self.digest_index.remove(&dup_entry.digest);
            }
        }

        let primary = self
            .assets
            .get_mut(&resolved_primary)
            .ok_or_else(|| MediaPoolError::AssetNotFound(resolved_primary.clone()))?;

        let mut transferred_owners = BTreeSet::new();
        for owner in &dup_entry.owners {
            if primary.owners.insert(owner.clone()) {
                transferred_owners.insert(owner.clone());
            }
        }
        primary.ref_count = primary.owners.len() as u64;
        primary.merged_aliases.insert(resolved_dup.clone());
        for alias in &dup_entry.merged_aliases {
            primary.merged_aliases.insert(alias.clone());
            self.alias_map
                .insert(alias.clone(), resolved_primary.clone());
        }
        self.alias_map
            .insert(resolved_dup.clone(), resolved_primary.clone());

        let record = DedupMergeRecord {
            primary_asset_id: resolved_primary,
            duplicate_asset_id: resolved_dup,
            digest: primary_digest,
            reclaimed_bytes: dup_entry.byte_size,
            transferred_owners,
        };
        self.merge_history.push(record.clone());
        Ok(record)
    }

    pub fn deduplicate_all(&mut self) -> Result<Vec<DedupMergeRecord>, MediaPoolError> {
        let groups = self.find_duplicate_groups();
        let mut records = Vec::new();
        for (_digest, ids) in groups {
            let mut candidates: Vec<(bool, u64, String)> = ids
                .into_iter()
                .filter_map(|id| {
                    let entry = self.assets.get(&id)?;
                    Some((entry.status == MediaStatus::Online, entry.ref_count, id))
                })
                .collect();
            candidates.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
            if let Some((_, _, primary_id)) = candidates.first().cloned() {
                for (_, _, dup_id) in candidates.into_iter().skip(1) {
                    let rec = self.merge_duplicate(&primary_id, &dup_id)?;
                    records.push(rec);
                }
            }
        }
        Ok(records)
    }

    pub fn merge_history(&self) -> &[DedupMergeRecord] {
        &self.merge_history
    }

    pub fn build_archive_compaction_plan(&self) -> ArchiveCompactionPlan {
        let mut orphan_asset_ids = BTreeSet::new();
        let mut archivable_bytes = 0u64;
        for (id, entry) in &self.assets {
            if entry.is_orphan() && entry.status != MediaStatus::Archived {
                orphan_asset_ids.insert(id.clone());
                archivable_bytes = archivable_bytes.saturating_add(entry.byte_size);
            }
        }
        ArchiveCompactionPlan {
            orphan_asset_ids,
            archivable_bytes,
            duplicate_groups: self.find_duplicate_groups(),
        }
    }

    pub fn archive_orphans(&mut self) -> usize {
        let mut archived = 0usize;
        for entry in self.assets.values_mut() {
            if entry.is_orphan() && entry.status != MediaStatus::Archived {
                entry.status = MediaStatus::Archived;
                archived += 1;
            }
        }
        archived
    }

    pub fn mark_offline(&mut self, asset_id: &str) -> Result<(), MediaPoolError> {
        let resolved = self
            .resolve_asset_id(asset_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?
            .to_string();
        let entry = self
            .assets
            .get_mut(&resolved)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?;
        entry.status = MediaStatus::Offline;
        Ok(())
    }

    pub fn create_snapshot(&mut self, label: &str) -> u64 {
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let id = self.next_snapshot_id;
        let snapshot = PoolSnapshot {
            snapshot_id: id,
            label: label.to_string(),
            assets: self.assets.clone(),
            digest_index: self.digest_index.clone(),
            alias_map: self.alias_map.clone(),
            path_index: self.path_index.clone(),
        };
        self.snapshots.insert(id, snapshot);
        id
    }

    pub fn rollback_to_snapshot(&mut self, snapshot_id: u64) -> Result<(), MediaPoolError> {
        let snapshot = self
            .snapshots
            .get(&snapshot_id)
            .ok_or(MediaPoolError::SnapshotNotFound(snapshot_id))?
            .clone();
        self.assets = snapshot.assets;
        self.digest_index = snapshot.digest_index;
        self.alias_map = snapshot.alias_map;
        self.path_index = snapshot.path_index;
        Ok(())
    }

    pub fn score_candidates(
        &self,
        asset_id: &str,
        candidates: &[CandidateFileInfo],
        weights: &RelinkScoringWeights,
    ) -> Result<Vec<ScoredCandidate>, MediaPoolError> {
        weights.validate()?;
        let entry = self
            .get_asset(asset_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?;

        let mut scored = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            let breakdown = compute_score(entry, candidate, weights);
            scored.push(ScoredCandidate {
                candidate: candidate.clone(),
                breakdown,
            });
        }
        scored.sort_by(|a, b| {
            b.breakdown
                .total_score
                .cmp(&a.breakdown.total_score)
                .then_with(|| {
                    a.breakdown
                        .digest_conflict
                        .cmp(&b.breakdown.digest_conflict)
                })
                .then_with(|| a.candidate.path.cmp(&b.candidate.path))
        });
        Ok(scored)
    }

    pub fn relink_offline_assets(
        &mut self,
        candidates: &[CandidateFileInfo],
        weights: &RelinkScoringWeights,
        min_score: u32,
        resolution: &ConflictResolution,
        snapshot_label: &str,
    ) -> Result<RelinkReport, MediaPoolError> {
        weights.validate()?;
        if min_score > weights.max_score() {
            return Err(MediaPoolError::InvalidThreshold(format!(
                "最小阈值 {} 超过最大可能得分 {}",
                min_score,
                weights.max_score()
            )));
        }

        let snapshot_id = self.create_snapshot(snapshot_label);
        let offline_ids: Vec<String> = self
            .assets
            .iter()
            .filter(|(_, entry)| entry.status == MediaStatus::Offline)
            .map(|(id, _)| id.clone())
            .collect();

        let mut outcomes = Vec::new();
        let mut conflicts = Vec::new();

        for asset_id in offline_ids {
            let scored = self.score_candidates(&asset_id, candidates, weights)?;
            let qualifying: Vec<ScoredCandidate> = scored
                .into_iter()
                .filter(|item| item.breakdown.total_score >= min_score)
                .collect();

            if qualifying.is_empty() {
                outcomes.push(RelinkOutcome::Skipped {
                    asset_id,
                    reason: "没有达到最小评分阈值的候选路径".to_string(),
                });
                continue;
            }

            let top_score = qualifying[0].breakdown.total_score;
            let top_group: Vec<&ScoredCandidate> = qualifying
                .iter()
                .take_while(|item| item.breakdown.total_score == top_score)
                .collect();

            let mut detected_conflict: Option<RelinkConflict> = None;
            if top_group.len() > 1 {
                detected_conflict = Some(RelinkConflict {
                    asset_id: asset_id.clone(),
                    kind: ConflictKind::AmbiguousTopScore,
                    message: format!("存在 {} 个同分最高候选路径", top_group.len()),
                    candidate_paths: top_group
                        .iter()
                        .map(|item| item.candidate.path.clone())
                        .collect(),
                });
            } else if top_group[0].breakdown.digest_conflict {
                detected_conflict = Some(RelinkConflict {
                    asset_id: asset_id.clone(),
                    kind: ConflictKind::ChecksumMismatch,
                    message: "候选文件哈希与原素材记录不一致".to_string(),
                    candidate_paths: vec![top_group[0].candidate.path.clone()],
                });
            }

            if let Some(conflict) = detected_conflict {
                let is_digest_conflict = conflict.kind == ConflictKind::ChecksumMismatch;
                conflicts.push(conflict.clone());
                let selected_opt = match resolution {
                    ConflictResolution::AutoBestScore => {
                        if is_digest_conflict {
                            None
                        } else {
                            Some(top_group[0])
                        }
                    }
                    ConflictResolution::PreferNewest => {
                        if is_digest_conflict {
                            None
                        } else {
                            top_group
                                .iter()
                                .copied()
                                .max_by_key(|item| item.candidate.modified_epoch_sec)
                        }
                    }
                    ConflictResolution::PreferCanonicalPath => {
                        if is_digest_conflict {
                            None
                        } else {
                            top_group
                                .iter()
                                .copied()
                                .min_by(|a, b| a.candidate.path.cmp(&b.candidate.path))
                        }
                    }
                    ConflictResolution::ManualSelect(path) => {
                        qualifying.iter().find(|item| &item.candidate.path == path)
                    }
                    ConflictResolution::Skip => {
                        outcomes.push(RelinkOutcome::Skipped {
                            asset_id,
                            reason: conflict.message,
                        });
                        continue;
                    }
                    ConflictResolution::Quarantine => {
                        if let Some(entry) = self.assets.get_mut(&asset_id) {
                            entry.status = MediaStatus::Quarantined;
                        }
                        outcomes.push(RelinkOutcome::Quarantined {
                            asset_id,
                            reason: conflict.message,
                        });
                        continue;
                    }
                };

                let Some(selected) = selected_opt else {
                    if let Some(entry) = self.assets.get_mut(&asset_id) {
                        entry.status = MediaStatus::Quarantined;
                    }
                    outcomes.push(RelinkOutcome::Quarantined {
                        asset_id,
                        reason: "冲突无法按当前策略安全自动重链，已隔离".to_string(),
                    });
                    continue;
                };

                let outcome = self.apply_relink(&asset_id, selected, &mut conflicts)?;
                outcomes.push(outcome);
            } else {
                let outcome = self.apply_relink(&asset_id, top_group[0], &mut conflicts)?;
                outcomes.push(outcome);
            }
        }

        Ok(RelinkReport {
            snapshot_id,
            outcomes,
            conflicts,
        })
    }

    fn apply_relink(
        &mut self,
        asset_id: &str,
        selected: &ScoredCandidate,
        conflicts: &mut Vec<RelinkConflict>,
    ) -> Result<RelinkOutcome, MediaPoolError> {
        let target_path = selected.candidate.path.clone();
        if let Some(owner_asset) = self.path_index.get(&target_path)
            && owner_asset != asset_id
        {
            let msg = format!("目标路径 {} 已被素材 {} 占用", target_path, owner_asset);
            conflicts.push(RelinkConflict {
                asset_id: asset_id.to_string(),
                kind: ConflictKind::TargetPathOccupied,
                message: msg.clone(),
                candidate_paths: vec![target_path],
            });
            return Ok(RelinkOutcome::Skipped {
                asset_id: asset_id.to_string(),
                reason: msg,
            });
        }

        let entry = self
            .assets
            .get_mut(asset_id)
            .ok_or_else(|| MediaPoolError::AssetNotFound(asset_id.to_string()))?;
        let old_path = entry.current_path.clone();
        self.path_index.remove(&old_path);
        self.path_index
            .insert(target_path.clone(), asset_id.to_string());
        entry.current_path = target_path.clone();
        entry.file_name = selected.candidate.file_name.clone();
        entry.modified_epoch_sec = selected.candidate.modified_epoch_sec;
        entry.status = MediaStatus::Online;

        Ok(RelinkOutcome::Relinked {
            asset_id: asset_id.to_string(),
            old_path,
            new_path: target_path,
            score: selected.breakdown.total_score,
        })
    }
}

fn ensure_non_empty(value: &str, field_name: &str) -> Result<(), MediaPoolError> {
    if value.trim().is_empty() {
        return Err(MediaPoolError::EmptyIdentifier(field_name.to_string()));
    }
    Ok(())
}

fn compute_score(
    entry: &MediaAssetEntry,
    candidate: &CandidateFileInfo,
    weights: &RelinkScoringWeights,
) -> ScoreBreakdown {
    let mut digest_conflict = false;
    let checksum_score = match &candidate.digest {
        Some(cand_digest) if cand_digest == &entry.digest => weights.checksum_match,
        Some(_) => {
            digest_conflict = true;
            0
        }
        None => 0,
    };

    let size_score = if candidate.byte_size == entry.byte_size {
        weights.size_match
    } else {
        0
    };

    let audio_spec_score = match &candidate.spec {
        Some(cand_spec) if cand_spec == &entry.spec => weights.audio_spec_match,
        Some(cand_spec) => {
            let mut matched_parts = 0u32;
            if cand_spec.sample_rate_hz == entry.spec.sample_rate_hz {
                matched_parts += 1;
            }
            if cand_spec.channels == entry.spec.channels {
                matched_parts += 1;
            }
            if cand_spec.bit_depth == entry.spec.bit_depth {
                matched_parts += 1;
            }
            if cand_spec.duration_ms == entry.spec.duration_ms {
                matched_parts += 1;
            }
            weights.audio_spec_match.saturating_mul(matched_parts) / 4
        }
        None => 0,
    };

    let file_name_score = compute_name_similarity(
        &entry.file_name,
        &candidate.file_name,
        weights.file_name_match,
    );
    let directory_score = compute_directory_proximity(
        &entry.current_path,
        &candidate.path,
        weights.directory_proximity,
    );
    let timestamp_score = compute_timestamp_proximity(
        entry.modified_epoch_sec,
        candidate.modified_epoch_sec,
        weights.timestamp_proximity,
    );

    let total_score = checksum_score
        .saturating_add(size_score)
        .saturating_add(audio_spec_score)
        .saturating_add(file_name_score)
        .saturating_add(directory_score)
        .saturating_add(timestamp_score);

    ScoreBreakdown {
        checksum_score,
        size_score,
        audio_spec_score,
        file_name_score,
        directory_score,
        timestamp_score,
        total_score,
        digest_conflict,
    }
}

fn compute_name_similarity(expected: &str, actual: &str, max_points: u32) -> u32 {
    let e_lower = expected.to_ascii_lowercase();
    let a_lower = actual.to_ascii_lowercase();
    if e_lower == a_lower {
        return max_points;
    }
    let e_stem = strip_extension(&e_lower);
    let a_stem = strip_extension(&a_lower);
    if e_stem == a_stem {
        return max_points.saturating_mul(4) / 5;
    }
    if e_stem.contains(a_stem) || a_stem.contains(e_stem) {
        return max_points / 2;
    }
    0
}

fn strip_extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(idx) if idx > 0 => &name[..idx],
        _ => name,
    }
}

fn split_dir_segments(path: &str) -> Vec<String> {
    let normalized = path.replace('\\', "/");
    let mut parts: Vec<String> = normalized
        .split('/')
        .filter(|seg| !seg.is_empty())
        .map(|seg| seg.to_ascii_lowercase())
        .collect();
    if !parts.is_empty() {
        parts.pop();
    }
    parts
}

fn compute_directory_proximity(expected_path: &str, actual_path: &str, max_points: u32) -> u32 {
    let e_dirs = split_dir_segments(expected_path);
    let a_dirs = split_dir_segments(actual_path);
    if e_dirs.is_empty() && a_dirs.is_empty() {
        return max_points;
    }
    let max_len = e_dirs.len().max(a_dirs.len());
    let mut shared_prefix = 0usize;
    for (e, a) in e_dirs.iter().zip(a_dirs.iter()) {
        if e == a {
            shared_prefix += 1;
        } else {
            break;
        }
    }
    max_points.saturating_mul(shared_prefix as u32) / (max_len as u32)
}

fn compute_timestamp_proximity(expected_sec: u64, actual_sec: u64, max_points: u32) -> u32 {
    let diff = expected_sec.abs_diff(actual_sec);
    if diff == 0 {
        return max_points;
    }
    if diff <= 60 {
        return max_points.saturating_mul(4) / 5;
    }
    if diff <= 3_600 {
        return max_points / 2;
    }
    if diff <= 86_400 {
        return max_points / 5;
    }
    0
}

#[cfg(test)]
mod tests;
