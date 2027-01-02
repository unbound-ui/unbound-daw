use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaKind {
    Audio,
    Midi,
    ImpulseResponse,
    VideoProxy,
    AutomationCurve,
    PeakCache,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAsset {
    pub id: String,
    pub rel_path: String,
    pub size_bytes: u64,
    pub sha256_hex: String,
    pub kind: MediaKind,
    pub pinned: bool,
    pub external_link: bool,
    pub sample_rate_hz: Option<u32>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReferenceSourceKind {
    TimelineClip,
    CompTake,
    SamplerSlot,
    ConvolverIr,
    UndoSnapshot,
    BackupRevision,
    BounceOrigin,
    NestedSubproject,
}

impl ReferenceSourceKind {
    pub fn is_direct(self) -> bool {
        matches!(
            self,
            Self::TimelineClip
                | Self::CompTake
                | Self::SamplerSlot
                | Self::ConvolverIr
                | Self::BounceOrigin
                | Self::NestedSubproject
        )
    }

    pub fn is_snapshot(self) -> bool {
        matches!(self, Self::UndoSnapshot)
    }

    pub fn is_backup(self) -> bool {
        matches!(self, Self::BackupRevision)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaReference {
    pub media_id: String,
    pub source_kind: ReferenceSourceKind,
    pub owner_id: String,
    pub owner_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaDisposition {
    Active,
    ProtectedBySnapshot,
    Pinned,
    ExternalLink,
    OrphanCandidate,
    Quarantined,
    Purged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceAuditEntry {
    pub media_id: String,
    pub direct_ref_count: usize,
    pub snapshot_ref_count: usize,
    pub backup_ref_count: usize,
    pub effective_ref_count: usize,
    pub referencing_owners: BTreeSet<String>,
    pub pinned: bool,
    pub external_link: bool,
    pub disposition: MediaDisposition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub entries: BTreeMap<String, ReferenceAuditEntry>,
    pub dangling_references: BTreeSet<String>,
    pub orphan_ids: BTreeSet<String>,
    pub protected_ids: BTreeSet<String>,
    pub total_reclaimable_bytes: u64,
    pub audited_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuarantinePolicy {
    pub grace_period_ms: u64,
    pub max_quarantine_bytes: u64,
    pub protect_undo_snapshots: bool,
    pub protect_backup_revisions: bool,
    pub require_sha256_match_on_restore: bool,
    pub allow_external_unlink: bool,
}

impl Default for QuarantinePolicy {
    fn default() -> Self {
        Self {
            grace_period_ms: 604_800_000,
            max_quarantine_bytes: 10_737_418_240,
            protect_undo_snapshots: true,
            protect_backup_revisions: true,
            require_sha256_match_on_restore: true,
            allow_external_unlink: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineRecord {
    pub media_id: String,
    pub original_rel_path: String,
    pub quarantine_rel_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub quarantined_at_ms: u64,
    pub eligible_purge_at_ms: u64,
    pub reason: String,
    pub batch_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeTombstone {
    pub media_id: String,
    pub original_rel_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub purged_at_ms: u64,
    pub batch_id: String,
    pub verified_zero_ref: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuarantineSkipReason {
    ActiveReference,
    ProtectedBySnapshot,
    Pinned,
    ExternalLink,
    AlreadyQuarantined,
    AlreadyPurged,
    ExceedsQuarantineBudget,
    MissingAsset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinePlan {
    pub batch_id: String,
    pub planned_ids: Vec<String>,
    pub skipped_reasons: BTreeMap<String, QuarantineSkipReason>,
    pub estimated_bytes: u64,
    pub projected_quarantine_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineBatchResult {
    pub batch_id: String,
    pub quarantined_ids: Vec<String>,
    pub skipped_reasons: BTreeMap<String, QuarantineSkipReason>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreBatchResult {
    pub batch_id: String,
    pub restored_ids: Vec<String>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeBatchResult {
    pub batch_id: String,
    pub purged_ids: Vec<String>,
    pub reclaimed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineActionKind {
    Quarantine,
    Restore,
    Purge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineAction {
    pub batch_id: String,
    pub kind: QuarantineActionKind,
    pub media_ids: Vec<String>,
    pub timestamp_ms: u64,
    pub reason: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoRedoResult {
    pub action: QuarantineAction,
    pub affected_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineError {
    InvalidPolicy { reason: String },
    InvalidMediaId,
    InvalidRelativePath { path: String },
    InvalidSha256 { hash: String },
    DuplicateAsset { media_id: String },
    AssetNotFound { media_id: String },
    AssetQuarantined { media_id: String },
    AssetPurged { media_id: String },
    InvalidOwnerId,
    EmptyCandidateList,
    NotQuarantined { media_id: String },
    MissingRestoreHash { media_id: String },
    RestoreHashMismatch { media_id: String },
    EmptyUndoStack,
    EmptyRedoStack,
    IrreversiblePurge { batch_id: String },
    InvariantViolation { detail: String },
}

impl fmt::Display for QuarantineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { reason } => write!(f, "隔离策略无效：{}", reason),
            Self::InvalidMediaId => write!(f, "媒体标识不能为空或包含空白字符"),
            Self::InvalidRelativePath { path } => write!(f, "媒体相对路径不合法：{}", path),
            Self::InvalidSha256 { hash } => {
                write!(
                    f,
                    "媒体校验摘要不是有效的 64 位小写十六进制 SHA-256：{}",
                    hash
                )
            }
            Self::DuplicateAsset { media_id } => write!(f, "媒体资产已存在：{}", media_id),
            Self::AssetNotFound { media_id } => write!(f, "未找到指定媒体资产：{}", media_id),
            Self::AssetQuarantined { media_id } => {
                write!(
                    f,
                    "媒体资产当前处于隔离区，请先恢复后再建立引用：{}",
                    media_id
                )
            }
            Self::AssetPurged { media_id } => {
                write!(f, "媒体资产已永久清理，无法再次操作：{}", media_id)
            }
            Self::InvalidOwnerId => write!(f, "引用持有者标识不能为空"),
            Self::EmptyCandidateList => write!(f, "待处理媒体列表不能为空"),
            Self::NotQuarantined { media_id } => write!(f, "媒体资产不在隔离区中：{}", media_id),
            Self::MissingRestoreHash { media_id } => {
                write!(f, "恢复隔离媒体时缺少校验摘要：{}", media_id)
            }
            Self::RestoreHashMismatch { media_id } => {
                write!(
                    f,
                    "恢复隔离媒体时校验摘要不匹配，已中止整批操作：{}",
                    media_id
                )
            }
            Self::EmptyUndoStack => write!(f, "当前没有可撤销的隔离操作"),
            Self::EmptyRedoStack => write!(f, "当前没有可重做的隔离操作"),
            Self::IrreversiblePurge { batch_id } => {
                write!(f, "批次 {} 已执行永久清理，无法通过撤销恢复", batch_id)
            }
            Self::InvariantViolation { detail } => write!(f, "隔离区不变量校验失败：{}", detail),
        }
    }
}

impl std::error::Error for QuarantineError {}

fn validate_non_empty_id(value: &str) -> bool {
    !value.is_empty() && !value.chars().any(char::is_whitespace)
}

fn validate_relative_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\0') || path.contains('\\') {
        return false;
    }
    if path.starts_with('/') {
        return false;
    }
    if path.len() >= 2 && path.as_bytes()[1] == b':' {
        return false;
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
    }
    true
}

fn validate_sha256_hex(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn make_quarantine_rel_path(batch_id: &str, media_id: &str, original_rel_path: &str) -> String {
    let file_name = match original_rel_path.rsplit('/').next() {
        Some(name) if !name.is_empty() => name,
        _ => media_id,
    };
    format!(".quarantine/{}/{}-{}", batch_id, media_id, file_name)
}

#[derive(Debug, Clone)]
pub struct QuarantineEngine {
    policy: QuarantinePolicy,
    assets: BTreeMap<String, MediaAsset>,
    references: Vec<MediaReference>,
    quarantined: BTreeMap<String, QuarantineRecord>,
    tombstones: BTreeMap<String, PurgeTombstone>,
    undo_stack: Vec<QuarantineAction>,
    redo_stack: Vec<QuarantineAction>,
    next_batch_seq: u64,
}

impl QuarantineEngine {
    pub fn new(policy: QuarantinePolicy) -> Result<Self, QuarantineError> {
        if policy.max_quarantine_bytes == 0 {
            return Err(QuarantineError::InvalidPolicy {
                reason: String::from("隔离区容量上限必须大于零"),
            });
        }
        Ok(Self {
            policy,
            assets: BTreeMap::new(),
            references: Vec::new(),
            quarantined: BTreeMap::new(),
            tombstones: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_batch_seq: 1,
        })
    }

    pub fn policy(&self) -> QuarantinePolicy {
        self.policy
    }

    pub fn register_asset(&mut self, asset: MediaAsset) -> Result<(), QuarantineError> {
        if !validate_non_empty_id(&asset.id) {
            return Err(QuarantineError::InvalidMediaId);
        }
        if !validate_relative_path(&asset.rel_path) {
            return Err(QuarantineError::InvalidRelativePath {
                path: asset.rel_path,
            });
        }
        if !validate_sha256_hex(&asset.sha256_hex) {
            return Err(QuarantineError::InvalidSha256 {
                hash: asset.sha256_hex,
            });
        }
        if self.assets.contains_key(&asset.id) || self.tombstones.contains_key(&asset.id) {
            return Err(QuarantineError::DuplicateAsset { media_id: asset.id });
        }
        self.assets.insert(asset.id.clone(), asset);
        Ok(())
    }

    pub fn add_reference(&mut self, reference: MediaReference) -> Result<(), QuarantineError> {
        if !validate_non_empty_id(&reference.media_id) {
            return Err(QuarantineError::InvalidMediaId);
        }
        if !validate_non_empty_id(&reference.owner_id) {
            return Err(QuarantineError::InvalidOwnerId);
        }
        if self.tombstones.contains_key(&reference.media_id) {
            return Err(QuarantineError::AssetPurged {
                media_id: reference.media_id,
            });
        }
        if self.quarantined.contains_key(&reference.media_id) {
            return Err(QuarantineError::AssetQuarantined {
                media_id: reference.media_id,
            });
        }
        self.references.push(reference);
        Ok(())
    }

    pub fn remove_references_by_owner(&mut self, owner_id: &str) -> usize {
        let before = self.references.len();
        self.references.retain(|item| item.owner_id != owner_id);
        before.saturating_sub(self.references.len())
    }

    pub fn set_asset_pinned(
        &mut self,
        media_id: &str,
        pinned: bool,
    ) -> Result<(), QuarantineError> {
        if self.tombstones.contains_key(media_id) {
            return Err(QuarantineError::AssetPurged {
                media_id: media_id.to_owned(),
            });
        }
        match self.assets.get_mut(media_id) {
            Some(asset) => {
                asset.pinned = pinned;
                Ok(())
            }
            None => Err(QuarantineError::AssetNotFound {
                media_id: media_id.to_owned(),
            }),
        }
    }

    pub fn current_quarantine_bytes(&self) -> u64 {
        let mut total = 0u64;
        for record in self.quarantined.values() {
            total = total.saturating_add(record.size_bytes);
        }
        total
    }

    pub fn total_reclaimed_bytes(&self) -> u64 {
        let mut total = 0u64;
        for tombstone in self.tombstones.values() {
            total = total.saturating_add(tombstone.size_bytes);
        }
        total
    }

    pub fn quarantine_record(&self, media_id: &str) -> Option<&QuarantineRecord> {
        self.quarantined.get(media_id)
    }

    pub fn tombstone(&self, media_id: &str) -> Option<&PurgeTombstone> {
        self.tombstones.get(media_id)
    }

    pub fn can_undo(&self) -> bool {
        match self.undo_stack.last() {
            Some(action) => !matches!(action.kind, QuarantineActionKind::Purge),
            None => false,
        }
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn audit(&self, now_ms: u64) -> AuditReport {
        let mut direct_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut snapshot_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut backup_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut owners_by_media: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut dangling_references: BTreeSet<String> = BTreeSet::new();

        for reference in &self.references {
            if !self.assets.contains_key(&reference.media_id)
                && !self.tombstones.contains_key(&reference.media_id)
            {
                dangling_references.insert(reference.media_id.clone());
                continue;
            }
            if reference.source_kind.is_direct() {
                let entry = direct_counts.entry(reference.media_id.clone()).or_insert(0);
                *entry = entry.saturating_add(1);
            } else if reference.source_kind.is_snapshot() {
                let entry = snapshot_counts
                    .entry(reference.media_id.clone())
                    .or_insert(0);
                *entry = entry.saturating_add(1);
            } else if reference.source_kind.is_backup() {
                let entry = backup_counts.entry(reference.media_id.clone()).or_insert(0);
                *entry = entry.saturating_add(1);
            }
            owners_by_media
                .entry(reference.media_id.clone())
                .or_default()
                .insert(reference.owner_id.clone());
        }

        let mut entries: BTreeMap<String, ReferenceAuditEntry> = BTreeMap::new();
        let mut orphan_ids: BTreeSet<String> = BTreeSet::new();
        let mut protected_ids: BTreeSet<String> = BTreeSet::new();
        let mut total_reclaimable_bytes = 0u64;

        for (media_id, asset) in &self.assets {
            let direct_ref_count = match direct_counts.get(media_id) {
                Some(count) => *count,
                None => 0,
            };
            let snapshot_ref_count = match snapshot_counts.get(media_id) {
                Some(count) => *count,
                None => 0,
            };
            let backup_ref_count = match backup_counts.get(media_id) {
                Some(count) => *count,
                None => 0,
            };
            let protected_snapshot_count = if self.policy.protect_undo_snapshots {
                snapshot_ref_count
            } else {
                0
            };
            let protected_backup_count = if self.policy.protect_backup_revisions {
                backup_ref_count
            } else {
                0
            };
            let effective_ref_count = direct_ref_count
                .saturating_add(protected_snapshot_count)
                .saturating_add(protected_backup_count);
            let referencing_owners = match owners_by_media.remove(media_id) {
                Some(set) => set,
                None => BTreeSet::new(),
            };

            let disposition = if self.quarantined.contains_key(media_id) {
                MediaDisposition::Quarantined
            } else if direct_ref_count > 0 {
                MediaDisposition::Active
            } else if asset.pinned {
                MediaDisposition::Pinned
            } else if asset.external_link && !self.policy.allow_external_unlink {
                MediaDisposition::ExternalLink
            } else if protected_snapshot_count > 0 || protected_backup_count > 0 {
                MediaDisposition::ProtectedBySnapshot
            } else {
                MediaDisposition::OrphanCandidate
            };

            match disposition {
                MediaDisposition::OrphanCandidate => {
                    orphan_ids.insert(media_id.clone());
                    total_reclaimable_bytes =
                        total_reclaimable_bytes.saturating_add(asset.size_bytes);
                }
                MediaDisposition::Active
                | MediaDisposition::Pinned
                | MediaDisposition::ProtectedBySnapshot
                | MediaDisposition::ExternalLink => {
                    protected_ids.insert(media_id.clone());
                }
                MediaDisposition::Quarantined | MediaDisposition::Purged => {}
            }

            entries.insert(
                media_id.clone(),
                ReferenceAuditEntry {
                    media_id: media_id.clone(),
                    direct_ref_count,
                    snapshot_ref_count,
                    backup_ref_count,
                    effective_ref_count,
                    referencing_owners,
                    pinned: asset.pinned,
                    external_link: asset.external_link,
                    disposition,
                },
            );
        }

        for media_id in self.tombstones.keys() {
            entries.insert(
                media_id.clone(),
                ReferenceAuditEntry {
                    media_id: media_id.clone(),
                    direct_ref_count: 0,
                    snapshot_ref_count: 0,
                    backup_ref_count: 0,
                    effective_ref_count: 0,
                    referencing_owners: BTreeSet::new(),
                    pinned: false,
                    external_link: false,
                    disposition: MediaDisposition::Purged,
                },
            );
        }

        AuditReport {
            entries,
            dangling_references,
            orphan_ids,
            protected_ids,
            total_reclaimable_bytes,
            audited_at_ms: now_ms,
        }
    }

    fn peek_batch_id(&self) -> String {
        format!("qbatch-{:06}", self.next_batch_seq)
    }

    fn allocate_batch_id(&mut self) -> String {
        let id = self.peek_batch_id();
        self.next_batch_seq = self.next_batch_seq.saturating_add(1);
        id
    }

    pub fn plan_quarantine(&self, candidate_ids: &[String], now_ms: u64) -> QuarantinePlan {
        let report = self.audit(now_ms);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut planned_ids: Vec<String> = Vec::new();
        let mut skipped_reasons: BTreeMap<String, QuarantineSkipReason> = BTreeMap::new();
        let mut estimated_bytes = 0u64;
        let mut projected_quarantine_bytes = self.current_quarantine_bytes();

        for media_id in candidate_ids {
            if !seen.insert(media_id.clone()) {
                continue;
            }
            if self.tombstones.contains_key(media_id) {
                skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::AlreadyPurged);
                continue;
            }
            let asset = match self.assets.get(media_id) {
                Some(item) => item,
                None => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::MissingAsset);
                    continue;
                }
            };
            let entry = match report.entries.get(media_id) {
                Some(item) => item,
                None => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::MissingAsset);
                    continue;
                }
            };
            match entry.disposition {
                MediaDisposition::Active => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::ActiveReference);
                }
                MediaDisposition::ProtectedBySnapshot => {
                    skipped_reasons
                        .insert(media_id.clone(), QuarantineSkipReason::ProtectedBySnapshot);
                }
                MediaDisposition::Pinned => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::Pinned);
                }
                MediaDisposition::ExternalLink => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::ExternalLink);
                }
                MediaDisposition::Quarantined => {
                    skipped_reasons
                        .insert(media_id.clone(), QuarantineSkipReason::AlreadyQuarantined);
                }
                MediaDisposition::Purged => {
                    skipped_reasons.insert(media_id.clone(), QuarantineSkipReason::AlreadyPurged);
                }
                MediaDisposition::OrphanCandidate => {
                    let next_total = projected_quarantine_bytes.saturating_add(asset.size_bytes);
                    if next_total > self.policy.max_quarantine_bytes {
                        skipped_reasons.insert(
                            media_id.clone(),
                            QuarantineSkipReason::ExceedsQuarantineBudget,
                        );
                    } else {
                        planned_ids.push(media_id.clone());
                        estimated_bytes = estimated_bytes.saturating_add(asset.size_bytes);
                        projected_quarantine_bytes = next_total;
                    }
                }
            }
        }

        QuarantinePlan {
            batch_id: self.peek_batch_id(),
            planned_ids,
            skipped_reasons,
            estimated_bytes,
            projected_quarantine_bytes,
        }
    }

    pub fn execute_quarantine(
        &mut self,
        candidate_ids: &[String],
        now_ms: u64,
        reason: &str,
    ) -> Result<QuarantineBatchResult, QuarantineError> {
        if candidate_ids.is_empty() {
            return Err(QuarantineError::EmptyCandidateList);
        }
        let plan = self.plan_quarantine(candidate_ids, now_ms);
        if plan.planned_ids.is_empty() {
            return Ok(QuarantineBatchResult {
                batch_id: plan.batch_id,
                quarantined_ids: Vec::new(),
                skipped_reasons: plan.skipped_reasons,
                total_bytes: 0,
            });
        }

        let batch_id = self.allocate_batch_id();
        let eligible_purge_at_ms = now_ms.saturating_add(self.policy.grace_period_ms);
        let reason_text = if reason.is_empty() {
            String::from("未引用媒体安全隔离")
        } else {
            reason.to_owned()
        };

        for media_id in &plan.planned_ids {
            let asset = match self.assets.get(media_id) {
                Some(item) => item,
                None => {
                    return Err(QuarantineError::AssetNotFound {
                        media_id: media_id.clone(),
                    });
                }
            };
            let record = QuarantineRecord {
                media_id: media_id.clone(),
                original_rel_path: asset.rel_path.clone(),
                quarantine_rel_path: make_quarantine_rel_path(&batch_id, media_id, &asset.rel_path),
                sha256_hex: asset.sha256_hex.clone(),
                size_bytes: asset.size_bytes,
                quarantined_at_ms: now_ms,
                eligible_purge_at_ms,
                reason: reason_text.clone(),
                batch_id: batch_id.clone(),
            };
            self.quarantined.insert(media_id.clone(), record);
        }

        self.undo_stack.push(QuarantineAction {
            batch_id: batch_id.clone(),
            kind: QuarantineActionKind::Quarantine,
            media_ids: plan.planned_ids.clone(),
            timestamp_ms: now_ms,
            reason: reason_text,
            total_bytes: plan.estimated_bytes,
        });
        self.redo_stack.clear();

        Ok(QuarantineBatchResult {
            batch_id,
            quarantined_ids: plan.planned_ids,
            skipped_reasons: plan.skipped_reasons,
            total_bytes: plan.estimated_bytes,
        })
    }

    pub fn restore_from_quarantine(
        &mut self,
        media_ids: &[String],
        now_ms: u64,
        observed_hashes: &BTreeMap<String, String>,
    ) -> Result<RestoreBatchResult, QuarantineError> {
        if media_ids.is_empty() {
            return Err(QuarantineError::EmptyCandidateList);
        }

        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut unique_ids: Vec<String> = Vec::new();
        let mut total_bytes = 0u64;

        for media_id in media_ids {
            if !seen.insert(media_id.clone()) {
                continue;
            }
            if self.tombstones.contains_key(media_id) {
                return Err(QuarantineError::AssetPurged {
                    media_id: media_id.clone(),
                });
            }
            let record = match self.quarantined.get(media_id) {
                Some(item) => item,
                None => {
                    return Err(QuarantineError::NotQuarantined {
                        media_id: media_id.clone(),
                    });
                }
            };
            if self.policy.require_sha256_match_on_restore {
                let observed = match observed_hashes.get(media_id) {
                    Some(hash) => hash,
                    None => {
                        return Err(QuarantineError::MissingRestoreHash {
                            media_id: media_id.clone(),
                        });
                    }
                };
                if observed != &record.sha256_hex {
                    return Err(QuarantineError::RestoreHashMismatch {
                        media_id: media_id.clone(),
                    });
                }
            }
            total_bytes = total_reclaim_add(total_bytes, record.size_bytes);
            unique_ids.push(media_id.clone());
        }

        let batch_id = self.allocate_batch_id();
        for media_id in &unique_ids {
            self.quarantined.remove(media_id);
        }

        self.undo_stack.push(QuarantineAction {
            batch_id: batch_id.clone(),
            kind: QuarantineActionKind::Restore,
            media_ids: unique_ids.clone(),
            timestamp_ms: now_ms,
            reason: String::from("从隔离区恢复媒体"),
            total_bytes,
        });
        self.redo_stack.clear();

        Ok(RestoreBatchResult {
            batch_id,
            restored_ids: unique_ids,
            total_bytes,
        })
    }

    pub fn undo_last_action(
        &mut self,
        now_ms: u64,
        observed_hashes: &BTreeMap<String, String>,
    ) -> Result<UndoRedoResult, QuarantineError> {
        let action = match self.undo_stack.last() {
            Some(item) => item.clone(),
            None => return Err(QuarantineError::EmptyUndoStack),
        };

        match action.kind {
            QuarantineActionKind::Purge => Err(QuarantineError::IrreversiblePurge {
                batch_id: action.batch_id,
            }),
            QuarantineActionKind::Quarantine => {
                for media_id in &action.media_ids {
                    let record = match self.quarantined.get(media_id) {
                        Some(item) => item,
                        None => {
                            return Err(QuarantineError::NotQuarantined {
                                media_id: media_id.clone(),
                            });
                        }
                    };
                    if self.policy.require_sha256_match_on_restore {
                        let observed = match observed_hashes.get(media_id) {
                            Some(hash) => hash,
                            None => {
                                return Err(QuarantineError::MissingRestoreHash {
                                    media_id: media_id.clone(),
                                });
                            }
                        };
                        if observed != &record.sha256_hex {
                            return Err(QuarantineError::RestoreHashMismatch {
                                media_id: media_id.clone(),
                            });
                        }
                    }
                }
                for media_id in &action.media_ids {
                    self.quarantined.remove(media_id);
                }
                self.undo_stack.pop();
                self.redo_stack.push(action.clone());
                Ok(UndoRedoResult {
                    affected_ids: action.media_ids.clone(),
                    action,
                })
            }
            QuarantineActionKind::Restore => {
                let report = self.audit(now_ms);
                for media_id in &action.media_ids {
                    if let Some(entry) = report.entries.get(media_id)
                        && entry.disposition != MediaDisposition::OrphanCandidate
                    {
                        return Err(QuarantineError::InvariantViolation {
                            detail: format!("撤销恢复前媒体 {} 状态已变化，无法重新隔离", media_id),
                        });
                    }
                }
                let eligible_purge_at_ms = now_ms.saturating_add(self.policy.grace_period_ms);
                for media_id in &action.media_ids {
                    let asset = match self.assets.get(media_id) {
                        Some(item) => item,
                        None => {
                            return Err(QuarantineError::AssetNotFound {
                                media_id: media_id.clone(),
                            });
                        }
                    };
                    let record = QuarantineRecord {
                        media_id: media_id.clone(),
                        original_rel_path: asset.rel_path.clone(),
                        quarantine_rel_path: make_quarantine_rel_path(
                            &action.batch_id,
                            media_id,
                            &asset.rel_path,
                        ),
                        sha256_hex: asset.sha256_hex.clone(),
                        size_bytes: asset.size_bytes,
                        quarantined_at_ms: now_ms,
                        eligible_purge_at_ms,
                        reason: String::from("撤销恢复并重新隔离"),
                        batch_id: action.batch_id.clone(),
                    };
                    self.quarantined.insert(media_id.clone(), record);
                }
                self.undo_stack.pop();
                self.redo_stack.push(action.clone());
                Ok(UndoRedoResult {
                    affected_ids: action.media_ids.clone(),
                    action,
                })
            }
        }
    }

    pub fn redo_last_action(&mut self, now_ms: u64) -> Result<UndoRedoResult, QuarantineError> {
        let action = match self.redo_stack.last() {
            Some(item) => item.clone(),
            None => return Err(QuarantineError::EmptyRedoStack),
        };

        match action.kind {
            QuarantineActionKind::Purge => Err(QuarantineError::IrreversiblePurge {
                batch_id: action.batch_id,
            }),
            QuarantineActionKind::Quarantine => {
                let report = self.audit(now_ms);
                for media_id in &action.media_ids {
                    match report.entries.get(media_id) {
                        Some(entry) if entry.disposition == MediaDisposition::OrphanCandidate => {}
                        _ => {
                            return Err(QuarantineError::InvariantViolation {
                                detail: format!("重做隔离前媒体 {} 已不再满足孤立条件", media_id),
                            });
                        }
                    }
                }
                let eligible_purge_at_ms = now_ms.saturating_add(self.policy.grace_period_ms);
                for media_id in &action.media_ids {
                    let asset = match self.assets.get(media_id) {
                        Some(item) => item,
                        None => {
                            return Err(QuarantineError::AssetNotFound {
                                media_id: media_id.clone(),
                            });
                        }
                    };
                    let record = QuarantineRecord {
                        media_id: media_id.clone(),
                        original_rel_path: asset.rel_path.clone(),
                        quarantine_rel_path: make_quarantine_rel_path(
                            &action.batch_id,
                            media_id,
                            &asset.rel_path,
                        ),
                        sha256_hex: asset.sha256_hex.clone(),
                        size_bytes: asset.size_bytes,
                        quarantined_at_ms: now_ms,
                        eligible_purge_at_ms,
                        reason: action.reason.clone(),
                        batch_id: action.batch_id.clone(),
                    };
                    self.quarantined.insert(media_id.clone(), record);
                }
                self.redo_stack.pop();
                self.undo_stack.push(action.clone());
                Ok(UndoRedoResult {
                    affected_ids: action.media_ids.clone(),
                    action,
                })
            }
            QuarantineActionKind::Restore => {
                for media_id in &action.media_ids {
                    if !self.quarantined.contains_key(media_id) {
                        return Err(QuarantineError::NotQuarantined {
                            media_id: media_id.clone(),
                        });
                    }
                }
                for media_id in &action.media_ids {
                    self.quarantined.remove(media_id);
                }
                self.redo_stack.pop();
                self.undo_stack.push(action.clone());
                Ok(UndoRedoResult {
                    affected_ids: action.media_ids.clone(),
                    action,
                })
            }
        }
    }

    pub fn purge_expired(
        &mut self,
        now_ms: u64,
        bypass_grace_period: bool,
    ) -> Result<PurgeBatchResult, QuarantineError> {
        let mut eligible_ids: Vec<String> = Vec::new();
        for (media_id, record) in &self.quarantined {
            if bypass_grace_period || now_ms >= record.eligible_purge_at_ms {
                eligible_ids.push(media_id.clone());
            }
        }
        if eligible_ids.is_empty() {
            return Ok(PurgeBatchResult {
                batch_id: self.peek_batch_id(),
                purged_ids: Vec::new(),
                reclaimed_bytes: 0,
            });
        }

        let batch_id = self.allocate_batch_id();
        let mut reclaimed_bytes = 0u64;

        for media_id in &eligible_ids {
            let has_ref = self
                .references
                .iter()
                .any(|item| item.media_id == *media_id);
            if has_ref {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!("隔离媒体 {} 仍存在引用记录，禁止永久清理", media_id),
                });
            }
        }

        for media_id in &eligible_ids {
            if let Some(record) = self.quarantined.remove(media_id) {
                self.assets.remove(media_id);
                reclaimed_bytes = reclaimed_bytes.saturating_add(record.size_bytes);
                self.tombstones.insert(
                    media_id.clone(),
                    PurgeTombstone {
                        media_id: media_id.clone(),
                        original_rel_path: record.original_rel_path,
                        sha256_hex: record.sha256_hex,
                        size_bytes: record.size_bytes,
                        purged_at_ms: now_ms,
                        batch_id: batch_id.clone(),
                        verified_zero_ref: true,
                    },
                );
            }
        }

        self.undo_stack.push(QuarantineAction {
            batch_id: batch_id.clone(),
            kind: QuarantineActionKind::Purge,
            media_ids: eligible_ids.clone(),
            timestamp_ms: now_ms,
            reason: String::from("隔离区到期永久清理"),
            total_bytes: reclaimed_bytes,
        });
        self.redo_stack.clear();

        Ok(PurgeBatchResult {
            batch_id,
            purged_ids: eligible_ids,
            reclaimed_bytes,
        })
    }

    pub fn verify_invariants(&self) -> Result<(), QuarantineError> {
        for media_id in self.quarantined.keys() {
            if self.tombstones.contains_key(media_id) {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!("媒体 {} 同时存在于隔离区与清理墓碑中", media_id),
                });
            }
            if !self.assets.contains_key(media_id) {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!("隔离记录 {} 缺少对应的媒体资产元数据", media_id),
                });
            }
        }

        for media_id in self.tombstones.keys() {
            if self.assets.contains_key(media_id) {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!("已清理媒体 {} 仍残留在活跃资产表中", media_id),
                });
            }
        }

        for reference in &self.references {
            if self.quarantined.contains_key(&reference.media_id) {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!(
                        "隔离媒体 {} 仍被 {} 引用",
                        reference.media_id, reference.owner_id
                    ),
                });
            }
            if self.tombstones.contains_key(&reference.media_id) {
                return Err(QuarantineError::InvariantViolation {
                    detail: format!(
                        "已清理媒体 {} 仍被 {} 引用",
                        reference.media_id, reference.owner_id
                    ),
                });
            }
        }

        if self.current_quarantine_bytes() > self.policy.max_quarantine_bytes {
            return Err(QuarantineError::InvariantViolation {
                detail: String::from("隔离区总字节数超出策略容量上限"),
            });
        }

        Ok(())
    }
}

fn total_reclaim_add(base: u64, delta: u64) -> u64 {
    base.saturating_add(delta)
}

#[cfg(test)]
mod tests;
