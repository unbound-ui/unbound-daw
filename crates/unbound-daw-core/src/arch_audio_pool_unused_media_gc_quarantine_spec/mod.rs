use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaLifecycleState {
    Active,
    UnreferencedCandidate,
    Quarantined,
    Purged,
}

impl MediaLifecycleState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "活跃引用中",
            Self::UnreferencedCandidate => "未引用候选",
            Self::Quarantined => "隔离区暂存",
            Self::Purged => "已永久清理",
        }
    }
}

impl fmt::Display for MediaLifecycleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReferenceSourceKind {
    TimelineClip,
    UndoRedoHistory,
    ActiveRecordingTake,
    FrozenTrackCache,
    SamplerInstrument,
    ProjectSnapshot,
    UserPin,
}

impl ReferenceSourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::TimelineClip => "时间轴片段",
            Self::UndoRedoHistory => "撤销重做历史",
            Self::ActiveRecordingTake => "活动录音轨次",
            Self::FrozenTrackCache => "冻结音轨缓存",
            Self::SamplerInstrument => "采样器乐器",
            Self::ProjectSnapshot => "工程快照",
            Self::UserPin => "用户置顶保护",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaReference {
    pub media_id: String,
    pub source_kind: ReferenceSourceKind,
    pub owner_id: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineRecord {
    pub quarantine_path: String,
    pub original_relative_path: String,
    pub quarantined_at_ms: u64,
    pub expires_at_ms: u64,
    pub expected_sha256_hex: String,
    pub size_bytes: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolMediaEntry {
    pub media_id: String,
    pub relative_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub duration_frames: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub created_at_ms: u64,
    pub last_accessed_ms: u64,
    pub lifecycle: MediaLifecycleState,
    pub pinned: bool,
    pub quarantine_record: Option<QuarantineRecord>,
}

impl PoolMediaEntry {
    pub fn new(
        media_id: impl Into<String>,
        relative_path: impl Into<String>,
        sha256_hex: impl Into<String>,
        size_bytes: u64,
        duration_frames: u64,
        sample_rate_hz: u32,
        channel_count: u16,
        created_at_ms: u64,
    ) -> Self {
        Self {
            media_id: media_id.into(),
            relative_path: relative_path.into(),
            sha256_hex: sha256_hex.into(),
            size_bytes,
            duration_frames,
            sample_rate_hz,
            channel_count,
            created_at_ms,
            last_accessed_ms: created_at_ms,
            lifecycle: MediaLifecycleState::Active,
            pinned: false,
            quarantine_record: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcPolicy {
    pub grace_period_ms: u64,
    pub quarantine_retention_ms: u64,
    pub protect_undo_history: bool,
    pub protect_project_snapshots: bool,
    pub protect_active_recordings: bool,
    pub protect_frozen_caches: bool,
    pub protect_pinned_assets: bool,
    pub max_quarantine_batch_size: usize,
    pub max_purge_batch_size: usize,
    pub quarantine_root_dir: String,
    pub require_checksum_on_restore: bool,
    pub dry_run: bool,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            grace_period_ms: 86_400_000,
            quarantine_retention_ms: 604_800_000,
            protect_undo_history: true,
            protect_project_snapshots: true,
            protect_active_recordings: true,
            protect_frozen_caches: true,
            protect_pinned_assets: true,
            max_quarantine_batch_size: 128,
            max_purge_batch_size: 64,
            quarantine_root_dir: String::from("pool/.quarantine"),
            require_checksum_on_restore: true,
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GcError {
    EmptyField {
        field: String,
    },
    InvalidRelativePath {
        path: String,
    },
    InvalidDigest {
        media_id: String,
        digest: String,
    },
    InvalidPolicy {
        reason: String,
    },
    DuplicateMediaId {
        media_id: String,
    },
    MediaNotFound {
        media_id: String,
    },
    InvalidStateTransition {
        media_id: String,
        from: MediaLifecycleState,
        to: MediaLifecycleState,
    },
    AssetStillReferenced {
        media_id: String,
        ref_count: usize,
    },
    AssetPinned {
        media_id: String,
    },
    AssetProtectedByGracePeriod {
        media_id: String,
        remaining_ms: u64,
    },
    QuarantineRetentionActive {
        media_id: String,
        remaining_ms: u64,
    },
    ChecksumMismatch {
        media_id: String,
        expected: String,
        actual: String,
    },
    RestorePathConflict {
        media_id: String,
        path: String,
    },
    QuarantineRecordMissing {
        media_id: String,
    },
    AlreadyPurged {
        media_id: String,
    },
}

impl fmt::Display for GcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段不能为空：{field}"),
            Self::InvalidRelativePath { path } => {
                write!(f, "无效的素材相对路径（禁止越界或绝对路径）：{path}")
            }
            Self::InvalidDigest { media_id, digest } => {
                write!(f, "素材 {media_id} 的摘要格式非法：{digest}")
            }
            Self::InvalidPolicy { reason } => write!(f, "垃圾回收策略无效：{reason}"),
            Self::DuplicateMediaId { media_id } => {
                write!(f, "素材标识重复，无法重复登记：{media_id}")
            }
            Self::MediaNotFound { media_id } => write!(f, "素材池中未找到素材：{media_id}"),
            Self::InvalidStateTransition { media_id, from, to } => {
                write!(f, "素材 {media_id} 状态流转非法：{from} -> {to}")
            }
            Self::AssetStillReferenced {
                media_id,
                ref_count,
            } => {
                write!(f, "素材 {media_id} 仍存在 {ref_count} 条有效引用，禁止回收")
            }
            Self::AssetPinned { media_id } => write!(f, "素材 {media_id} 已置顶保护，禁止回收"),
            Self::AssetProtectedByGracePeriod {
                media_id,
                remaining_ms,
            } => {
                write!(
                    f,
                    "素材 {media_id} 仍处于宽限保护期，剩余 {remaining_ms} 毫秒"
                )
            }
            Self::QuarantineRetentionActive {
                media_id,
                remaining_ms,
            } => {
                write!(
                    f,
                    "素材 {media_id} 隔离保留期尚未结束，剩余 {remaining_ms} 毫秒"
                )
            }
            Self::ChecksumMismatch {
                media_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "素材 {media_id} 校验和不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::RestorePathConflict { media_id, path } => {
                write!(f, "素材 {media_id} 恢复目标路径冲突：{path}")
            }
            Self::QuarantineRecordMissing { media_id } => {
                write!(f, "素材 {media_id} 缺少隔离区元数据记录")
            }
            Self::AlreadyPurged { media_id } => {
                write!(f, "素材 {media_id} 已永久清理，无法再次操作或恢复")
            }
        }
    }
}

impl Error for GcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GcAuditAction {
    Scanned,
    MarkedCandidate,
    ClearedCandidate,
    Quarantined,
    Restored,
    Purged,
    SkippedProtected,
    SkippedDryRun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcAuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub media_id: String,
    pub action: GcAuditAction,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcScanReport {
    pub timestamp_ms: u64,
    pub total_assets: usize,
    pub active_assets: usize,
    pub candidate_assets: usize,
    pub quarantined_assets: usize,
    pub purged_assets: usize,
    pub protected_assets: usize,
    pub reclaimable_bytes: u64,
    pub quarantined_bytes: u64,
    pub candidate_ids: BTreeSet<String>,
    pub purge_eligible_ids: BTreeSet<String>,
    pub protected_reasons: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcExecutionReport {
    pub dry_run: bool,
    pub quarantined_ids: Vec<String>,
    pub restored_ids: Vec<String>,
    pub purged_ids: Vec<String>,
    pub skipped_ids: BTreeMap<String, String>,
    pub quarantined_bytes: u64,
    pub purged_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GcPoolSummary {
    pub total_entries: usize,
    pub active_count: usize,
    pub candidate_count: usize,
    pub quarantined_count: usize,
    pub purged_count: usize,
    pub active_bytes: u64,
    pub candidate_bytes: u64,
    pub quarantined_bytes: u64,
    pub total_reclaimed_bytes: u64,
    pub audit_count: usize,
}

#[derive(Debug, Clone)]
pub struct AudioPoolGcLedger {
    policy: GcPolicy,
    assets: BTreeMap<String, PoolMediaEntry>,
    references: BTreeMap<String, Vec<MediaReference>>,
    audit_log: Vec<GcAuditEntry>,
    next_audit_sequence: u64,
    total_reclaimed_bytes: u64,
}

impl AudioPoolGcLedger {
    pub fn new(policy: GcPolicy) -> Result<Self, GcError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            assets: BTreeMap::new(),
            references: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_sequence: 1,
            total_reclaimed_bytes: 0,
        })
    }

    pub fn with_default_policy() -> Self {
        Self {
            policy: GcPolicy::default(),
            assets: BTreeMap::new(),
            references: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_sequence: 1,
            total_reclaimed_bytes: 0,
        }
    }

    pub fn policy(&self) -> &GcPolicy {
        &self.policy
    }

    pub fn update_policy(&mut self, policy: GcPolicy) -> Result<(), GcError> {
        validate_policy(&policy)?;
        self.policy = policy;
        Ok(())
    }

    pub fn register_asset(&mut self, entry: PoolMediaEntry) -> Result<(), GcError> {
        validate_non_empty(&entry.media_id, "media_id")?;
        validate_relative_path(&entry.relative_path)?;
        validate_sha256_hex(&entry.media_id, &entry.sha256_hex)?;
        if entry.sample_rate_hz == 0 {
            return Err(GcError::InvalidPolicy {
                reason: String::from("素材采样率必须大于 0"),
            });
        }
        if entry.channel_count == 0 {
            return Err(GcError::InvalidPolicy {
                reason: String::from("素材声道数必须大于 0"),
            });
        }
        if self.assets.contains_key(&entry.media_id) {
            return Err(GcError::DuplicateMediaId {
                media_id: entry.media_id,
            });
        }
        let media_id = entry.media_id.clone();
        self.assets.insert(media_id.clone(), entry);
        self.references.entry(media_id).or_default();
        Ok(())
    }

    pub fn touch_asset(&mut self, media_id: &str, now_ms: u64) -> Result<(), GcError> {
        let entry = self
            .assets
            .get_mut(media_id)
            .ok_or_else(|| GcError::MediaNotFound {
                media_id: String::from(media_id),
            })?;
        if entry.lifecycle == MediaLifecycleState::Purged {
            return Err(GcError::AlreadyPurged {
                media_id: String::from(media_id),
            });
        }
        if now_ms > entry.last_accessed_ms {
            entry.last_accessed_ms = now_ms;
        }
        Ok(())
    }

    pub fn set_pinned(&mut self, media_id: &str, pinned: bool, now_ms: u64) -> Result<(), GcError> {
        let entry = self
            .assets
            .get_mut(media_id)
            .ok_or_else(|| GcError::MediaNotFound {
                media_id: String::from(media_id),
            })?;
        if entry.lifecycle == MediaLifecycleState::Purged {
            return Err(GcError::AlreadyPurged {
                media_id: String::from(media_id),
            });
        }
        entry.pinned = pinned;
        if pinned && entry.lifecycle == MediaLifecycleState::UnreferencedCandidate {
            entry.lifecycle = MediaLifecycleState::Active;
            self.push_audit(
                now_ms,
                media_id,
                GcAuditAction::ClearedCandidate,
                "用户置顶保护，已取消未引用候选标记",
            );
        }
        Ok(())
    }

    pub fn add_reference(&mut self, reference: MediaReference) -> Result<(), GcError> {
        validate_non_empty(&reference.media_id, "media_id")?;
        validate_non_empty(&reference.owner_id, "owner_id")?;
        let entry =
            self.assets
                .get_mut(&reference.media_id)
                .ok_or_else(|| GcError::MediaNotFound {
                    media_id: reference.media_id.clone(),
                })?;
        if entry.lifecycle == MediaLifecycleState::Purged {
            return Err(GcError::AlreadyPurged {
                media_id: reference.media_id,
            });
        }
        let bucket = self
            .references
            .entry(reference.media_id.clone())
            .or_default();
        let exists = bucket.iter().any(|existing| {
            existing.source_kind == reference.source_kind && existing.owner_id == reference.owner_id
        });
        if !exists {
            let media_id = reference.media_id.clone();
            let created_at_ms = reference.created_at_ms;
            bucket.push(reference);
            if entry.lifecycle == MediaLifecycleState::UnreferencedCandidate {
                entry.lifecycle = MediaLifecycleState::Active;
                self.push_audit(
                    created_at_ms,
                    &media_id,
                    GcAuditAction::ClearedCandidate,
                    "新增有效引用，已恢复为活跃状态",
                );
            }
        }
        Ok(())
    }

    pub fn remove_reference(
        &mut self,
        media_id: &str,
        source_kind: ReferenceSourceKind,
        owner_id: &str,
    ) -> bool {
        let bucket = match self.references.get_mut(media_id) {
            Some(list) => list,
            None => return false,
        };
        let before = bucket.len();
        bucket.retain(|item| !(item.source_kind == source_kind && item.owner_id == owner_id));
        bucket.len() != before
    }

    pub fn remove_references_by_owner(
        &mut self,
        source_kind: ReferenceSourceKind,
        owner_id: &str,
    ) -> usize {
        let mut removed = 0usize;
        for bucket in self.references.values_mut() {
            let before = bucket.len();
            bucket.retain(|item| !(item.source_kind == source_kind && item.owner_id == owner_id));
            removed += before.saturating_sub(bucket.len());
        }
        removed
    }

    pub fn effective_references(&self, media_id: &str) -> Vec<&MediaReference> {
        let bucket = match self.references.get(media_id) {
            Some(list) => list,
            None => return Vec::new(),
        };
        bucket
            .iter()
            .filter(|item| self.is_reference_effective(item.source_kind))
            .collect()
    }

    pub fn is_protected(&self, media_id: &str, now_ms: u64) -> Result<Vec<String>, GcError> {
        let entry = self
            .assets
            .get(media_id)
            .ok_or_else(|| GcError::MediaNotFound {
                media_id: String::from(media_id),
            })?;
        let mut reasons = Vec::new();
        let active_refs = self.effective_references(media_id);
        if !active_refs.is_empty() {
            let mut kinds = BTreeSet::new();
            for item in active_refs {
                kinds.insert(item.source_kind.label());
            }
            for kind in kinds {
                reasons.push(format!("存在有效引用：{kind}"));
            }
        }
        if self.policy.protect_pinned_assets && entry.pinned {
            reasons.push(String::from("用户已置顶保护"));
        }
        if now_ms
            < entry
                .last_accessed_ms
                .saturating_add(self.policy.grace_period_ms)
        {
            let remaining_ms = entry
                .last_accessed_ms
                .saturating_add(self.policy.grace_period_ms)
                .saturating_sub(now_ms);
            reasons.push(format!("宽限保护期剩余 {remaining_ms} 毫秒"));
        }
        Ok(reasons)
    }

    pub fn scan_pool(&mut self, now_ms: u64) -> GcScanReport {
        let ids: Vec<String> = self.assets.keys().cloned().collect();
        let mut active_assets = 0usize;
        let mut candidate_assets = 0usize;
        let mut quarantined_assets = 0usize;
        let mut purged_assets = 0usize;
        let mut protected_assets = 0usize;
        let mut reclaimable_bytes = 0u64;
        let mut quarantined_bytes = 0u64;
        let mut candidate_ids = BTreeSet::new();
        let mut purge_eligible_ids = BTreeSet::new();
        let mut protected_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for media_id in ids {
            let current_state = match self.assets.get(&media_id) {
                Some(entry) => entry.lifecycle,
                None => continue,
            };
            match current_state {
                MediaLifecycleState::Purged => {
                    purged_assets += 1;
                }
                MediaLifecycleState::Quarantined => {
                    quarantined_assets += 1;
                    if let Some(entry) = self.assets.get(&media_id) {
                        quarantined_bytes = quarantined_bytes.saturating_add(entry.size_bytes);
                        if let Some(record) = &entry.quarantine_record
                            && now_ms >= record.expires_at_ms
                        {
                            purge_eligible_ids.insert(media_id.clone());
                        }
                    }
                }
                MediaLifecycleState::Active | MediaLifecycleState::UnreferencedCandidate => {
                    let reasons = match self.is_protected(&media_id, now_ms) {
                        Ok(list) => list,
                        Err(_) => continue,
                    };
                    if reasons.is_empty() {
                        if let Some(entry) = self.assets.get_mut(&media_id) {
                            let changed =
                                entry.lifecycle != MediaLifecycleState::UnreferencedCandidate;
                            entry.lifecycle = MediaLifecycleState::UnreferencedCandidate;
                            reclaimable_bytes = reclaimable_bytes.saturating_add(entry.size_bytes);
                            candidate_ids.insert(media_id.clone());
                            candidate_assets += 1;
                            if changed {
                                self.push_audit(
                                    now_ms,
                                    &media_id,
                                    GcAuditAction::MarkedCandidate,
                                    "扫描确认无有效引用且已过宽限期，标记为候选",
                                );
                            }
                        }
                    } else {
                        protected_assets += 1;
                        active_assets += 1;
                        protected_reasons.insert(media_id.clone(), reasons);
                        if let Some(entry) = self.assets.get_mut(&media_id)
                            && entry.lifecycle == MediaLifecycleState::UnreferencedCandidate
                        {
                            entry.lifecycle = MediaLifecycleState::Active;
                            self.push_audit(
                                now_ms,
                                &media_id,
                                GcAuditAction::ClearedCandidate,
                                "重新检测到保护条件，解除未引用候选标记",
                            );
                        }
                    }
                }
            }
        }

        self.push_audit(
            now_ms,
            "*",
            GcAuditAction::Scanned,
            &format!(
                "完成素材池扫描：活跃 {active_assets}，候选 {candidate_assets}，隔离 {quarantined_assets}，已清理 {purged_assets}"
            ),
        );

        GcScanReport {
            timestamp_ms: now_ms,
            total_assets: self.assets.len(),
            active_assets,
            candidate_assets,
            quarantined_assets,
            purged_assets,
            protected_assets,
            reclaimable_bytes,
            quarantined_bytes,
            candidate_ids,
            purge_eligible_ids,
            protected_reasons,
        }
    }

    pub fn quarantine_unused(&mut self, now_ms: u64) -> GcExecutionReport {
        let scan = self.scan_pool(now_ms);
        let dry_run = self.policy.dry_run;
        let max_batch = self.policy.max_quarantine_batch_size;
        let retention_ms = self.policy.quarantine_retention_ms;
        let root_dir = self.policy.quarantine_root_dir.clone();

        let mut quarantined_ids = Vec::new();
        let mut skipped_ids = BTreeMap::new();
        let mut quarantined_bytes = 0u64;

        for media_id in scan.candidate_ids {
            if quarantined_ids.len() >= max_batch {
                skipped_ids.insert(
                    media_id,
                    String::from("超出单次隔离批次上限，已延后至下轮处理"),
                );
                continue;
            }
            if dry_run {
                skipped_ids.insert(
                    media_id.clone(),
                    String::from("当前为演练模式，未实际移入隔离区"),
                );
                self.push_audit(
                    now_ms,
                    &media_id,
                    GcAuditAction::SkippedDryRun,
                    "演练模式跳过隔离移动",
                );
                continue;
            }
            let entry = match self.assets.get_mut(&media_id) {
                Some(item) => item,
                None => continue,
            };
            if entry.lifecycle != MediaLifecycleState::UnreferencedCandidate {
                skipped_ids.insert(media_id, String::from("素材状态已变更，跳过隔离"));
                continue;
            }
            let quarantine_path = format!(
                "{}/{}/{}",
                root_dir.trim_end_matches('/'),
                media_id,
                file_name_of(&entry.relative_path)
            );
            let record = QuarantineRecord {
                quarantine_path: quarantine_path.clone(),
                original_relative_path: entry.relative_path.clone(),
                quarantined_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(retention_ms),
                expected_sha256_hex: entry.sha256_hex.clone(),
                size_bytes: entry.size_bytes,
                reason: String::from("未引用且超过宽限期，移入隔离区等待恢复或清理"),
            };
            entry.lifecycle = MediaLifecycleState::Quarantined;
            entry.quarantine_record = Some(record);
            quarantined_bytes = quarantined_bytes.saturating_add(entry.size_bytes);
            quarantined_ids.push(media_id.clone());
            self.push_audit(
                now_ms,
                &media_id,
                GcAuditAction::Quarantined,
                &format!("已移入隔离区：{quarantine_path}"),
            );
        }

        for (media_id, reasons) in scan.protected_reasons {
            if !reasons.is_empty() {
                skipped_ids.insert(media_id, reasons.join("；"));
            }
        }

        GcExecutionReport {
            dry_run,
            quarantined_ids,
            restored_ids: Vec::new(),
            purged_ids: Vec::new(),
            skipped_ids,
            quarantined_bytes,
            purged_bytes: 0,
        }
    }

    pub fn restore_target_conflicts(&self, media_id: &str) -> Result<Option<String>, GcError> {
        let entry = self
            .assets
            .get(media_id)
            .ok_or_else(|| GcError::MediaNotFound {
                media_id: String::from(media_id),
            })?;
        let record =
            entry
                .quarantine_record
                .as_ref()
                .ok_or_else(|| GcError::QuarantineRecordMissing {
                    media_id: String::from(media_id),
                })?;
        for (other_id, other_entry) in &self.assets {
            if other_id != media_id
                && other_entry.lifecycle != MediaLifecycleState::Purged
                && other_entry.lifecycle != MediaLifecycleState::Quarantined
                && other_entry.relative_path == record.original_relative_path
            {
                return Ok(Some(other_id.clone()));
            }
        }
        Ok(None)
    }

    pub fn restore_from_quarantine(
        &mut self,
        media_id: &str,
        observed_sha256_hex: &str,
        now_ms: u64,
    ) -> Result<String, GcError> {
        let current_state = match self.assets.get(media_id) {
            Some(entry) => entry.lifecycle,
            None => {
                return Err(GcError::MediaNotFound {
                    media_id: String::from(media_id),
                });
            }
        };
        if current_state == MediaLifecycleState::Purged {
            return Err(GcError::AlreadyPurged {
                media_id: String::from(media_id),
            });
        }
        if current_state != MediaLifecycleState::Quarantined {
            return Err(GcError::InvalidStateTransition {
                media_id: String::from(media_id),
                from: current_state,
                to: MediaLifecycleState::Active,
            });
        }
        if let Some(conflict_id) = self.restore_target_conflicts(media_id)? {
            let conflict_path = match self.assets.get(&conflict_id) {
                Some(entry) => entry.relative_path.clone(),
                None => String::new(),
            };
            return Err(GcError::RestorePathConflict {
                media_id: String::from(media_id),
                path: conflict_path,
            });
        }
        if self.policy.require_checksum_on_restore {
            validate_sha256_hex(media_id, observed_sha256_hex)?;
            let expected = match self
                .assets
                .get(media_id)
                .and_then(|entry| entry.quarantine_record.as_ref())
            {
                Some(record) => record.expected_sha256_hex.clone(),
                None => {
                    return Err(GcError::QuarantineRecordMissing {
                        media_id: String::from(media_id),
                    });
                }
            };
            if expected != observed_sha256_hex {
                return Err(GcError::ChecksumMismatch {
                    media_id: String::from(media_id),
                    expected,
                    actual: String::from(observed_sha256_hex),
                });
            }
        }
        let restored_path = match self.assets.get_mut(media_id) {
            Some(entry) => {
                let record = entry.quarantine_record.take().ok_or_else(|| {
                    GcError::QuarantineRecordMissing {
                        media_id: String::from(media_id),
                    }
                })?;
                entry.relative_path = record.original_relative_path.clone();
                entry.last_accessed_ms = now_ms;
                entry.lifecycle = MediaLifecycleState::Active;
                record.original_relative_path
            }
            None => {
                return Err(GcError::MediaNotFound {
                    media_id: String::from(media_id),
                });
            }
        };
        self.push_audit(
            now_ms,
            media_id,
            GcAuditAction::Restored,
            &format!("校验通过，已从隔离区恢复至原路径：{restored_path}"),
        );
        Ok(restored_path)
    }

    pub fn purge_single_expired(&mut self, media_id: &str, now_ms: u64) -> Result<u64, GcError> {
        let entry = match self.assets.get(media_id) {
            Some(item) => item,
            None => {
                return Err(GcError::MediaNotFound {
                    media_id: String::from(media_id),
                });
            }
        };
        if entry.lifecycle == MediaLifecycleState::Purged {
            return Err(GcError::AlreadyPurged {
                media_id: String::from(media_id),
            });
        }
        if entry.lifecycle != MediaLifecycleState::Quarantined {
            return Err(GcError::InvalidStateTransition {
                media_id: String::from(media_id),
                from: entry.lifecycle,
                to: MediaLifecycleState::Purged,
            });
        }
        let active_refs = self.effective_references(media_id);
        if !active_refs.is_empty() {
            return Err(GcError::AssetStillReferenced {
                media_id: String::from(media_id),
                ref_count: active_refs.len(),
            });
        }
        if self.policy.protect_pinned_assets && entry.pinned {
            return Err(GcError::AssetPinned {
                media_id: String::from(media_id),
            });
        }
        let record =
            entry
                .quarantine_record
                .as_ref()
                .ok_or_else(|| GcError::QuarantineRecordMissing {
                    media_id: String::from(media_id),
                })?;
        if now_ms < record.expires_at_ms {
            return Err(GcError::QuarantineRetentionActive {
                media_id: String::from(media_id),
                remaining_ms: record.expires_at_ms.saturating_sub(now_ms),
            });
        }
        let reclaimed = match self.assets.get_mut(media_id) {
            Some(item) => {
                item.lifecycle = MediaLifecycleState::Purged;
                item.quarantine_record = None;
                item.size_bytes
            }
            None => {
                return Err(GcError::MediaNotFound {
                    media_id: String::from(media_id),
                });
            }
        };
        self.total_reclaimed_bytes = self.total_reclaimed_bytes.saturating_add(reclaimed);
        self.push_audit(
            now_ms,
            media_id,
            GcAuditAction::Purged,
            &format!("隔离保留期已满，已永久清理并回收 {reclaimed} 字节"),
        );
        Ok(reclaimed)
    }

    pub fn purge_expired_quarantine(&mut self, now_ms: u64) -> GcExecutionReport {
        let dry_run = self.policy.dry_run;
        let max_batch = self.policy.max_purge_batch_size;
        let ids: Vec<String> = self
            .assets
            .iter()
            .filter(|(_, entry)| entry.lifecycle == MediaLifecycleState::Quarantined)
            .map(|(id, _)| id.clone())
            .collect();
        let mut purged_ids = Vec::new();
        let mut skipped_ids = BTreeMap::new();
        let mut purged_bytes = 0u64;

        for media_id in ids {
            if purged_ids.len() >= max_batch {
                skipped_ids.insert(
                    media_id,
                    String::from("超出单次永久清理批次上限，已延后至下轮处理"),
                );
                continue;
            }
            if dry_run {
                let remaining = match self
                    .assets
                    .get(&media_id)
                    .and_then(|item| item.quarantine_record.as_ref())
                {
                    Some(record) => record.expires_at_ms.saturating_sub(now_ms),
                    None => 0,
                };
                if remaining > 0 {
                    skipped_ids.insert(
                        media_id,
                        format!("隔离保留期尚未结束，剩余 {remaining} 毫秒"),
                    );
                } else {
                    skipped_ids.insert(
                        media_id.clone(),
                        String::from("当前为演练模式，未实际永久清理"),
                    );
                    self.push_audit(
                        now_ms,
                        &media_id,
                        GcAuditAction::SkippedDryRun,
                        "演练模式跳过永久清理",
                    );
                }
                continue;
            }
            match self.purge_single_expired(&media_id, now_ms) {
                Ok(reclaimed) => {
                    purged_bytes = purged_bytes.saturating_add(reclaimed);
                    purged_ids.push(media_id);
                }
                Err(err) => {
                    let message = err.to_string();
                    skipped_ids.insert(media_id.clone(), message.clone());
                    self.push_audit(now_ms, &media_id, GcAuditAction::SkippedProtected, &message);
                }
            }
        }

        GcExecutionReport {
            dry_run,
            quarantined_ids: Vec::new(),
            restored_ids: Vec::new(),
            purged_ids,
            skipped_ids,
            quarantined_bytes: 0,
            purged_bytes,
        }
    }

    pub fn verify_quarantine_integrity(
        &self,
        observed_digests: &BTreeMap<String, String>,
    ) -> BTreeMap<String, Result<(), GcError>> {
        let mut results = BTreeMap::new();
        for (media_id, entry) in &self.assets {
            if entry.lifecycle != MediaLifecycleState::Quarantined {
                continue;
            }
            let record = match &entry.quarantine_record {
                Some(item) => item,
                None => {
                    results.insert(
                        media_id.clone(),
                        Err(GcError::QuarantineRecordMissing {
                            media_id: media_id.clone(),
                        }),
                    );
                    continue;
                }
            };
            match observed_digests.get(media_id) {
                None => {
                    results.insert(
                        media_id.clone(),
                        Err(GcError::MediaNotFound {
                            media_id: media_id.clone(),
                        }),
                    );
                }
                Some(actual) => {
                    if let Err(err) = validate_sha256_hex(media_id, actual) {
                        results.insert(media_id.clone(), Err(err));
                    } else if actual != &record.expected_sha256_hex {
                        results.insert(
                            media_id.clone(),
                            Err(GcError::ChecksumMismatch {
                                media_id: media_id.clone(),
                                expected: record.expected_sha256_hex.clone(),
                                actual: actual.clone(),
                            }),
                        );
                    } else {
                        results.insert(media_id.clone(), Ok(()));
                    }
                }
            }
        }
        results
    }

    pub fn summary(&self) -> GcPoolSummary {
        let mut active_count = 0usize;
        let mut candidate_count = 0usize;
        let mut quarantined_count = 0usize;
        let mut purged_count = 0usize;
        let mut active_bytes = 0u64;
        let mut candidate_bytes = 0u64;
        let mut quarantined_bytes = 0u64;

        for entry in self.assets.values() {
            match entry.lifecycle {
                MediaLifecycleState::Active => {
                    active_count += 1;
                    active_bytes = active_bytes.saturating_add(entry.size_bytes);
                }
                MediaLifecycleState::UnreferencedCandidate => {
                    candidate_count += 1;
                    candidate_bytes = candidate_bytes.saturating_add(entry.size_bytes);
                }
                MediaLifecycleState::Quarantined => {
                    quarantined_count += 1;
                    quarantined_bytes = quarantined_bytes.saturating_add(entry.size_bytes);
                }
                MediaLifecycleState::Purged => {
                    purged_count += 1;
                }
            }
        }

        GcPoolSummary {
            total_entries: self.assets.len(),
            active_count,
            candidate_count,
            quarantined_count,
            purged_count,
            active_bytes,
            candidate_bytes,
            quarantined_bytes,
            total_reclaimed_bytes: self.total_reclaimed_bytes,
            audit_count: self.audit_log.len(),
        }
    }

    pub fn asset(&self, media_id: &str) -> Option<&PoolMediaEntry> {
        self.assets.get(media_id)
    }

    pub fn audit_log(&self) -> &[GcAuditEntry] {
        &self.audit_log
    }

    fn is_reference_effective(&self, kind: ReferenceSourceKind) -> bool {
        match kind {
            ReferenceSourceKind::TimelineClip
            | ReferenceSourceKind::SamplerInstrument
            | ReferenceSourceKind::UserPin => true,
            ReferenceSourceKind::UndoRedoHistory => self.policy.protect_undo_history,
            ReferenceSourceKind::ActiveRecordingTake => self.policy.protect_active_recordings,
            ReferenceSourceKind::FrozenTrackCache => self.policy.protect_frozen_caches,
            ReferenceSourceKind::ProjectSnapshot => self.policy.protect_project_snapshots,
        }
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        media_id: &str,
        action: GcAuditAction,
        detail: &str,
    ) {
        let sequence = self.next_audit_sequence;
        self.next_audit_sequence = self.next_audit_sequence.saturating_add(1);
        self.audit_log.push(GcAuditEntry {
            sequence,
            timestamp_ms,
            media_id: String::from(media_id),
            action,
            detail: String::from(detail),
        });
    }
}

fn validate_non_empty(value: &str, field: &str) -> Result<(), GcError> {
    if value.trim().is_empty() {
        return Err(GcError::EmptyField {
            field: String::from(field),
        });
    }
    Ok(())
}

fn validate_relative_path(path: &str) -> Result<(), GcError> {
    if path.trim().is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains('\0')
        || path.contains(':')
    {
        return Err(GcError::InvalidRelativePath {
            path: String::from(path),
        });
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(GcError::InvalidRelativePath {
                path: String::from(path),
            });
        }
    }
    Ok(())
}

fn validate_sha256_hex(media_id: &str, digest: &str) -> Result<(), GcError> {
    if digest.len() != 64 {
        return Err(GcError::InvalidDigest {
            media_id: String::from(media_id),
            digest: String::from(digest),
        });
    }
    let valid = digest
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !valid {
        return Err(GcError::InvalidDigest {
            media_id: String::from(media_id),
            digest: String::from(digest),
        });
    }
    Ok(())
}

fn validate_policy(policy: &GcPolicy) -> Result<(), GcError> {
    validate_relative_path(&policy.quarantine_root_dir)?;
    if policy.max_quarantine_batch_size == 0 {
        return Err(GcError::InvalidPolicy {
            reason: String::from("单次隔离批次上限必须大于 0"),
        });
    }
    if policy.max_purge_batch_size == 0 {
        return Err(GcError::InvalidPolicy {
            reason: String::from("单次永久清理批次上限必须大于 0"),
        });
    }
    Ok(())
}

fn file_name_of(path: &str) -> &str {
    match path.rsplit('/').next() {
        Some(name) => name,
        None => path,
    }
}

#[cfg(test)]
mod tests;
