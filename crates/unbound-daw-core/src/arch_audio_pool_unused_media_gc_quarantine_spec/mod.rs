use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MediaAssetId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ContentHash(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ReferenceHolderId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct UndoTransactionId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct QuarantineTicketId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct GcSweepId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TimestampMs(pub u64);

impl TimestampMs {
    pub fn saturating_add(self, delta_ms: u64) -> Self {
        Self(self.0.saturating_add(delta_ms))
    }

    pub fn saturating_sub(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MediaFormatKind {
    WavPcm,
    FlacLossless,
    AiffPcm,
    BroadcastWav,
    PeakCache,
    TempRecording,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MediaOriginKind {
    ProjectInternal,
    ExternalLinked,
    ReadOnlyLibrary,
}

impl MediaOriginKind {
    pub fn is_purgeable_storage(self) -> bool {
        matches!(self, Self::ProjectInternal)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MediaAssetState {
    Active,
    UndoProtected,
    UnreferencedGrace,
    Quarantined,
    Purged,
    UnlinkedExternal,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ReferenceKind {
    ArrangementClip,
    TakeLaneComp,
    SamplerZone,
    TrackFreezeBackup,
    AutosaveSnapshot,
    UndoStackEntry,
    RedoStackEntry,
}

impl ReferenceKind {
    pub fn is_live_reference(self) -> bool {
        matches!(
            self,
            Self::ArrangementClip
                | Self::TakeLaneComp
                | Self::SamplerZone
                | Self::TrackFreezeBackup
                | Self::AutosaveSnapshot
        )
    }

    pub fn is_undo_history_reference(self) -> bool {
        matches!(self, Self::UndoStackEntry | Self::RedoStackEntry)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ReferenceKey {
    pub kind: ReferenceKind,
    pub holder_id: ReferenceHolderId,
}

impl ReferenceKey {
    pub fn new(kind: ReferenceKind, holder_id: ReferenceHolderId) -> Self {
        Self { kind, holder_id }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MediaAssetDescriptor {
    pub id: MediaAssetId,
    pub relative_path: String,
    pub content_hash: ContentHash,
    pub byte_size: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: MediaFormatKind,
    pub origin: MediaOriginKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MediaAssetRecord {
    pub id: MediaAssetId,
    pub relative_path: String,
    pub content_hash: ContentHash,
    pub byte_size: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: MediaFormatKind,
    pub origin: MediaOriginKind,
    pub state: MediaAssetState,
    pub created_at_ms: TimestampMs,
    pub last_referenced_at_ms: TimestampMs,
    pub zero_ref_since_ms: Option<TimestampMs>,
    pub pinned_by_user: bool,
    pub active_playback_locks: u32,
    pub active_render_locks: u32,
    pub quarantine_ticket: Option<QuarantineTicketId>,
}

impl MediaAssetRecord {
    pub fn has_runtime_locks(&self) -> bool {
        self.active_playback_locks > 0 || self.active_render_locks > 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum QuarantineReason {
    ZeroReferencesGraceElapsed,
    ManualUserCleanup,
    OrphanScanDetected,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantineTicket {
    pub ticket_id: QuarantineTicketId,
    pub asset_id: MediaAssetId,
    pub original_relative_path: String,
    pub quarantine_relative_path: String,
    pub content_hash: ContentHash,
    pub byte_size: u64,
    pub quarantined_at_ms: TimestampMs,
    pub earliest_purge_at_ms: TimestampMs,
    pub reason: QuarantineReason,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UndoStackEntryRecord {
    pub tx_id: UndoTransactionId,
    pub label: String,
    pub created_at_ms: TimestampMs,
    pub referenced_assets: BTreeSet<MediaAssetId>,
    pub checkpoint_protected: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PurgeBlocker {
    ActivePlaybackLock,
    ActiveRenderLock,
    LiveReferencesPresent,
    UndoStackProtected,
    UserPinned,
    ExternalOrLibraryAsset,
    ProjectHasUnsavedChanges,
    GracePeriodNotElapsed,
    RetentionNotElapsed,
    ChecksumMismatch,
    SweepFileBudgetExceeded,
    SweepByteBudgetExceeded,
    NotQuarantined,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum GcSweepMode {
    DryRun,
    QuarantineOnly,
    QuarantineAndPurge,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantinePolicy {
    pub unreferenced_grace_ms: u64,
    pub quarantine_retention_ms: u64,
    pub max_quarantine_bytes: u64,
    pub max_purge_bytes_per_sweep: u64,
    pub max_purge_files_per_sweep: usize,
    pub allow_purge_while_dirty_project: bool,
    pub require_checksum_verification: bool,
    pub max_undo_depth: usize,
    pub quarantine_dir_prefix: String,
}

impl QuarantinePolicy {
    pub fn default_policy() -> Self {
        Self {
            unreferenced_grace_ms: 30_000,
            quarantine_retention_ms: 86_400_000,
            max_quarantine_bytes: 2 * 1024 * 1024 * 1024,
            max_purge_bytes_per_sweep: 256 * 1024 * 1024,
            max_purge_files_per_sweep: 32,
            allow_purge_while_dirty_project: false,
            require_checksum_verification: true,
            max_undo_depth: 128,
            quarantine_dir_prefix: String::from(".unbound_quarantine"),
        }
    }

    pub fn validate(&self) -> Result<(), AudioPoolGcError> {
        if self.max_purge_files_per_sweep == 0 {
            return Err(AudioPoolGcError::InvalidPolicy(String::from(
                "单次清理最大文件数必须大于零",
            )));
        }
        if self.max_purge_bytes_per_sweep == 0 {
            return Err(AudioPoolGcError::InvalidPolicy(String::from(
                "单次清理最大字节配额必须大于零",
            )));
        }
        if self.max_undo_depth == 0 {
            return Err(AudioPoolGcError::InvalidPolicy(String::from(
                "撤销栈最大深度必须大于零",
            )));
        }
        if self.quarantine_dir_prefix.trim().is_empty() || self.quarantine_dir_prefix.contains("..")
        {
            return Err(AudioPoolGcError::InvalidPolicy(String::from(
                "隔离区目录前缀不能为空且禁止包含上级路径跳转",
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RefCountBreakdown {
    pub live_refs: usize,
    pub undo_refs: usize,
    pub redo_refs: usize,
}

impl RefCountBreakdown {
    pub fn total_history_refs(self) -> usize {
        self.undo_refs.saturating_add(self.redo_refs)
    }

    pub fn total_refs(self) -> usize {
        self.live_refs.saturating_add(self.total_history_refs())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GcSweepReport {
    pub sweep_id: GcSweepId,
    pub mode: GcSweepMode,
    pub executed_at_ms: TimestampMs,
    pub scanned_assets: usize,
    pub entered_grace: Vec<MediaAssetId>,
    pub moved_to_quarantine: Vec<MediaAssetId>,
    pub issued_tickets: Vec<QuarantineTicketId>,
    pub purged_assets: Vec<MediaAssetId>,
    pub unlinked_external_assets: Vec<MediaAssetId>,
    pub skipped_with_blockers: BTreeMap<MediaAssetId, Vec<PurgeBlocker>>,
    pub reclaimed_bytes: u64,
    pub quarantine_bytes_after: u64,
    pub quarantine_over_capacity: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AuditEventKind {
    AssetRegistered,
    ReferenceAcquired,
    ReferenceReleased,
    UndoPushed,
    UndoStepped,
    RedoStepped,
    UndoEvicted,
    UndoCleared,
    PinChanged,
    LockChanged,
    EnteredGrace,
    Quarantined,
    RestoredFromQuarantine,
    PurgeBlocked,
    Purged,
    ExternalUnlinked,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp_ms: TimestampMs,
    pub kind: AuditEventKind,
    pub asset_id: Option<MediaAssetId>,
    pub ticket_id: Option<QuarantineTicketId>,
    pub detail: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PoolHealthSummary {
    pub active_count: usize,
    pub undo_protected_count: usize,
    pub grace_count: usize,
    pub quarantined_count: usize,
    pub purged_count: usize,
    pub unlinked_external_count: usize,
    pub active_bytes: u64,
    pub undo_protected_bytes: u64,
    pub grace_bytes: u64,
    pub quarantined_bytes: u64,
    pub purged_bytes_cumulative: u64,
    pub runtime_locked_count: usize,
    pub pinned_count: usize,
    pub undo_stack_len: usize,
    pub redo_stack_len: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AudioPoolGcError {
    DuplicateAssetId(MediaAssetId),
    AssetNotFound(MediaAssetId),
    EmptyRelativePath,
    UnsafeRelativePath(String),
    InvalidAudioMetadata(String),
    DuplicateUndoTransaction(UndoTransactionId),
    UndoStackEmpty,
    RedoStackEmpty,
    ReferenceNotHeld(MediaAssetId, ReferenceKey),
    LockUnderflow(MediaAssetId),
    QuarantineTicketNotFound(QuarantineTicketId),
    AssetNotQuarantined(MediaAssetId),
    AssetAlreadyPurged(MediaAssetId),
    AssetAlreadyUnlinked(MediaAssetId),
    ExternalAssetCannotBePurged(MediaAssetId),
    PurgeBlocked(MediaAssetId, Vec<PurgeBlocker>),
    InvalidPolicy(String),
    InvariantViolation(String),
}

impl fmt::Display for AudioPoolGcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateAssetId(id) => {
                write!(f, "音频素材编号 {} 已存在，禁止重复注册", id.0)
            }
            Self::AssetNotFound(id) => {
                write!(f, "未找到编号为 {} 的音频素材记录", id.0)
            }
            Self::EmptyRelativePath => {
                write!(f, "音频素材相对路径不能为空")
            }
            Self::UnsafeRelativePath(path) => {
                write!(f, "音频素材路径不安全，禁止越权访问：{}", path)
            }
            Self::InvalidAudioMetadata(reason) => {
                write!(f, "音频素材元数据无效：{}", reason)
            }
            Self::DuplicateUndoTransaction(tx) => {
                write!(f, "撤销事务编号 {} 已存在，禁止重复压栈", tx.0)
            }
            Self::UndoStackEmpty => {
                write!(f, "撤销栈为空，无法执行撤销操作")
            }
            Self::RedoStackEmpty => {
                write!(f, "重做栈为空，无法执行重做操作")
            }
            Self::ReferenceNotHeld(id, key) => {
                write!(
                    f,
                    "素材 {} 未持有来自持有者 {} 的对应引用，无法释放",
                    id.0, key.holder_id.0
                )
            }
            Self::LockUnderflow(id) => {
                write!(f, "素材 {} 的运行时播放或渲染锁计数下溢", id.0)
            }
            Self::QuarantineTicketNotFound(ticket) => {
                write!(f, "未找到编号为 {} 的隔离区凭据", ticket.0)
            }
            Self::AssetNotQuarantined(id) => {
                write!(
                    f,
                    "素材 {} 当前未处于隔离区状态，无法执行隔离恢复或清理",
                    id.0
                )
            }
            Self::AssetAlreadyPurged(id) => {
                write!(f, "素材 {} 已被永久清除，无法再次引用或修改", id.0)
            }
            Self::AssetAlreadyUnlinked(id) => {
                write!(f, "外部素材 {} 已解除工程关联，无法继续操作", id.0)
            }
            Self::ExternalAssetCannotBePurged(id) => {
                write!(
                    f,
                    "素材 {} 属于外部链接或只读素材库，严禁执行隔离或物理删除",
                    id.0
                )
            }
            Self::PurgeBlocked(id, blockers) => {
                write!(
                    f,
                    "素材 {} 因存在 {} 项安全阻断条件而被禁止清理",
                    id.0,
                    blockers.len()
                )
            }
            Self::InvalidPolicy(reason) => {
                write!(f, "垃圾回收与隔离清理策略无效：{}", reason)
            }
            Self::InvariantViolation(reason) => {
                write!(f, "音频素材池一致性不变量校验失败：{}", reason)
            }
        }
    }
}

impl std::error::Error for AudioPoolGcError {}

#[derive(Clone, Debug)]
pub struct AudioPoolGcController {
    policy: QuarantinePolicy,
    project_dirty: bool,
    assets: BTreeMap<MediaAssetId, MediaAssetRecord>,
    asset_refs: BTreeMap<MediaAssetId, BTreeSet<ReferenceKey>>,
    holder_refs: BTreeMap<ReferenceKey, BTreeSet<MediaAssetId>>,
    undo_stack: Vec<UndoStackEntryRecord>,
    redo_stack: Vec<UndoStackEntryRecord>,
    seen_undo_txs: BTreeSet<UndoTransactionId>,
    quarantine_tickets: BTreeMap<QuarantineTicketId, QuarantineTicket>,
    disk_checksums: BTreeMap<MediaAssetId, ContentHash>,
    next_ticket_id: u64,
    next_sweep_id: u64,
    next_audit_seq: u64,
    purged_bytes_cumulative: u64,
    audit_log: Vec<AuditEntry>,
}

impl AudioPoolGcController {
    pub fn new(policy: QuarantinePolicy) -> Result<Self, AudioPoolGcError> {
        policy.validate()?;
        Ok(Self {
            policy,
            project_dirty: false,
            assets: BTreeMap::new(),
            asset_refs: BTreeMap::new(),
            holder_refs: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            seen_undo_txs: BTreeSet::new(),
            quarantine_tickets: BTreeMap::new(),
            disk_checksums: BTreeMap::new(),
            next_ticket_id: 1,
            next_sweep_id: 1,
            next_audit_seq: 1,
            purged_bytes_cumulative: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &QuarantinePolicy {
        &self.policy
    }

    pub fn update_policy(&mut self, policy: QuarantinePolicy) -> Result<(), AudioPoolGcError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn is_project_dirty(&self) -> bool {
        self.project_dirty
    }

    pub fn set_project_dirty(&mut self, dirty: bool) {
        self.project_dirty = dirty;
    }

    pub fn register_asset(
        &mut self,
        descriptor: MediaAssetDescriptor,
        now_ms: TimestampMs,
    ) -> Result<(), AudioPoolGcError> {
        if self.assets.contains_key(&descriptor.id) {
            return Err(AudioPoolGcError::DuplicateAssetId(descriptor.id));
        }
        let trimmed = descriptor.relative_path.trim();
        if trimmed.is_empty() {
            return Err(AudioPoolGcError::EmptyRelativePath);
        }
        if trimmed.contains("..") || trimmed.starts_with('/') || trimmed.starts_with('\\') {
            return Err(AudioPoolGcError::UnsafeRelativePath(
                descriptor.relative_path,
            ));
        }
        if descriptor.sample_rate_hz == 0 {
            return Err(AudioPoolGcError::InvalidAudioMetadata(String::from(
                "采样率必须大于零",
            )));
        }
        if descriptor.channels == 0 {
            return Err(AudioPoolGcError::InvalidAudioMetadata(String::from(
                "声道数必须大于零",
            )));
        }

        let id = descriptor.id;
        let hash = descriptor.content_hash;
        let record = MediaAssetRecord {
            id,
            relative_path: trimmed.to_string(),
            content_hash: hash,
            byte_size: descriptor.byte_size,
            sample_rate_hz: descriptor.sample_rate_hz,
            channels: descriptor.channels,
            format: descriptor.format,
            origin: descriptor.origin,
            state: MediaAssetState::Active,
            created_at_ms: now_ms,
            last_referenced_at_ms: now_ms,
            zero_ref_since_ms: None,
            pinned_by_user: false,
            active_playback_locks: 0,
            active_render_locks: 0,
            quarantine_ticket: None,
        };
        self.assets.insert(id, record);
        self.asset_refs.insert(id, BTreeSet::new());
        self.disk_checksums.insert(id, hash);
        self.record_audit(
            now_ms,
            AuditEventKind::AssetRegistered,
            Some(id),
            None,
            String::from("注册音频素材到素材池"),
        );
        Ok(())
    }

    pub fn set_simulated_disk_checksum(
        &mut self,
        asset_id: MediaAssetId,
        checksum: ContentHash,
    ) -> Result<(), AudioPoolGcError> {
        if !self.assets.contains_key(&asset_id) {
            return Err(AudioPoolGcError::AssetNotFound(asset_id));
        }
        self.disk_checksums.insert(asset_id, checksum);
        Ok(())
    }

    pub fn asset(&self, asset_id: MediaAssetId) -> Option<&MediaAssetRecord> {
        self.assets.get(&asset_id)
    }

    pub fn quarantine_ticket(&self, ticket_id: QuarantineTicketId) -> Option<&QuarantineTicket> {
        self.quarantine_tickets.get(&ticket_id)
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn ref_count_breakdown(
        &self,
        asset_id: MediaAssetId,
    ) -> Result<RefCountBreakdown, AudioPoolGcError> {
        let refs = self
            .asset_refs
            .get(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        let mut live_refs = 0usize;
        let mut undo_refs = 0usize;
        let mut redo_refs = 0usize;
        for key in refs {
            if key.kind.is_live_reference() {
                live_refs = live_refs.saturating_add(1);
            } else if key.kind == ReferenceKind::UndoStackEntry {
                undo_refs = undo_refs.saturating_add(1);
            } else if key.kind == ReferenceKind::RedoStackEntry {
                redo_refs = redo_refs.saturating_add(1);
            }
        }
        Ok(RefCountBreakdown {
            live_refs,
            undo_refs,
            redo_refs,
        })
    }

    pub fn acquire_reference(
        &mut self,
        asset_id: MediaAssetId,
        key: ReferenceKey,
        now_ms: TimestampMs,
    ) -> Result<bool, AudioPoolGcError> {
        let state = self
            .assets
            .get(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?
            .state;
        if state == MediaAssetState::Purged {
            return Err(AudioPoolGcError::AssetAlreadyPurged(asset_id));
        }
        if state == MediaAssetState::UnlinkedExternal {
            return Err(AudioPoolGcError::AssetAlreadyUnlinked(asset_id));
        }
        if state == MediaAssetState::Quarantined {
            self.restore_from_quarantine(asset_id, now_ms)?;
        }

        let inserted = match self.asset_refs.get_mut(&asset_id) {
            Some(set) => set.insert(key),
            None => return Err(AudioPoolGcError::AssetNotFound(asset_id)),
        };
        if inserted {
            self.holder_refs.entry(key).or_default().insert(asset_id);
            self.reconcile_asset_state(asset_id, now_ms)?;
            self.record_audit(
                now_ms,
                AuditEventKind::ReferenceAcquired,
                Some(asset_id),
                None,
                String::from("增加音频素材引用计数"),
            );
        }
        Ok(inserted)
    }

    pub fn release_reference(
        &mut self,
        asset_id: MediaAssetId,
        key: ReferenceKey,
        now_ms: TimestampMs,
    ) -> Result<(), AudioPoolGcError> {
        let removed = match self.asset_refs.get_mut(&asset_id) {
            Some(set) => set.remove(&key),
            None => return Err(AudioPoolGcError::AssetNotFound(asset_id)),
        };
        if !removed {
            return Err(AudioPoolGcError::ReferenceNotHeld(asset_id, key));
        }
        if let Some(assets_for_holder) = self.holder_refs.get_mut(&key) {
            assets_for_holder.remove(&asset_id);
            if assets_for_holder.is_empty() {
                self.holder_refs.remove(&key);
            }
        }
        self.reconcile_asset_state(asset_id, now_ms)?;
        self.record_audit(
            now_ms,
            AuditEventKind::ReferenceReleased,
            Some(asset_id),
            None,
            String::from("释放音频素材引用计数"),
        );
        Ok(())
    }

    pub fn release_all_for_holder(
        &mut self,
        key: ReferenceKey,
        now_ms: TimestampMs,
    ) -> Result<Vec<MediaAssetId>, AudioPoolGcError> {
        let affected: Vec<MediaAssetId> = match self.holder_refs.remove(&key) {
            Some(set) => set.into_iter().collect(),
            None => Vec::new(),
        };
        for asset_id in &affected {
            if let Some(refs) = self.asset_refs.get_mut(asset_id) {
                refs.remove(&key);
            }
            self.reconcile_asset_state(*asset_id, now_ms)?;
            self.record_audit(
                now_ms,
                AuditEventKind::ReferenceReleased,
                Some(*asset_id),
                None,
                String::from("按持有者批量释放音频素材引用"),
            );
        }
        Ok(affected)
    }

    pub fn set_user_pin(
        &mut self,
        asset_id: MediaAssetId,
        pinned: bool,
        now_ms: TimestampMs,
    ) -> Result<(), AudioPoolGcError> {
        let state = self
            .assets
            .get(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?
            .state;
        if state == MediaAssetState::Purged {
            return Err(AudioPoolGcError::AssetAlreadyPurged(asset_id));
        }
        if state == MediaAssetState::UnlinkedExternal {
            return Err(AudioPoolGcError::AssetAlreadyUnlinked(asset_id));
        }
        if let Some(rec) = self.assets.get_mut(&asset_id) {
            rec.pinned_by_user = pinned;
        }
        self.reconcile_asset_state(asset_id, now_ms)?;
        self.record_audit(
            now_ms,
            AuditEventKind::PinChanged,
            Some(asset_id),
            None,
            if pinned {
                String::from("用户已固定保护该音频素材")
            } else {
                String::from("用户已取消固定保护该音频素材")
            },
        );
        Ok(())
    }

    pub fn acquire_playback_lock(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<u32, AudioPoolGcError> {
        let rec = self
            .assets
            .get_mut(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.state == MediaAssetState::Purged {
            return Err(AudioPoolGcError::AssetAlreadyPurged(asset_id));
        }
        rec.active_playback_locks = rec.active_playback_locks.saturating_add(1);
        let locks = rec.active_playback_locks;
        self.record_audit(
            now_ms,
            AuditEventKind::LockChanged,
            Some(asset_id),
            None,
            String::from("获取音频引擎播放读锁"),
        );
        Ok(locks)
    }

    pub fn release_playback_lock(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<u32, AudioPoolGcError> {
        let rec = self
            .assets
            .get_mut(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.active_playback_locks == 0 {
            return Err(AudioPoolGcError::LockUnderflow(asset_id));
        }
        rec.active_playback_locks -= 1;
        let locks = rec.active_playback_locks;
        self.record_audit(
            now_ms,
            AuditEventKind::LockChanged,
            Some(asset_id),
            None,
            String::from("释放音频引擎播放读锁"),
        );
        Ok(locks)
    }

    pub fn acquire_render_lock(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<u32, AudioPoolGcError> {
        let rec = self
            .assets
            .get_mut(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.state == MediaAssetState::Purged {
            return Err(AudioPoolGcError::AssetAlreadyPurged(asset_id));
        }
        rec.active_render_locks = rec.active_render_locks.saturating_add(1);
        let locks = rec.active_render_locks;
        self.record_audit(
            now_ms,
            AuditEventKind::LockChanged,
            Some(asset_id),
            None,
            String::from("获取离线渲染与导出读锁"),
        );
        Ok(locks)
    }

    pub fn release_render_lock(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<u32, AudioPoolGcError> {
        let rec = self
            .assets
            .get_mut(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.active_render_locks == 0 {
            return Err(AudioPoolGcError::LockUnderflow(asset_id));
        }
        rec.active_render_locks -= 1;
        let locks = rec.active_render_locks;
        self.record_audit(
            now_ms,
            AuditEventKind::LockChanged,
            Some(asset_id),
            None,
            String::from("释放离线渲染与导出读锁"),
        );
        Ok(locks)
    }

    pub fn push_undo_transaction(
        &mut self,
        tx_id: UndoTransactionId,
        label: String,
        referenced_assets: BTreeSet<MediaAssetId>,
        checkpoint_protected: bool,
        now_ms: TimestampMs,
    ) -> Result<Vec<UndoTransactionId>, AudioPoolGcError> {
        if self.seen_undo_txs.contains(&tx_id) {
            return Err(AudioPoolGcError::DuplicateUndoTransaction(tx_id));
        }
        for asset_id in &referenced_assets {
            let rec = self
                .assets
                .get(asset_id)
                .ok_or(AudioPoolGcError::AssetNotFound(*asset_id))?;
            if rec.state == MediaAssetState::Purged {
                return Err(AudioPoolGcError::AssetAlreadyPurged(*asset_id));
            }
            if rec.state == MediaAssetState::UnlinkedExternal {
                return Err(AudioPoolGcError::AssetAlreadyUnlinked(*asset_id));
            }
        }

        let old_redo = std::mem::take(&mut self.redo_stack);
        for redo_entry in old_redo {
            let redo_key = ReferenceKey::new(
                ReferenceKind::RedoStackEntry,
                ReferenceHolderId(redo_entry.tx_id.0),
            );
            let _ = self.release_all_for_holder(redo_key, now_ms)?;
        }

        let undo_key = ReferenceKey::new(ReferenceKind::UndoStackEntry, ReferenceHolderId(tx_id.0));
        for asset_id in &referenced_assets {
            let _ = self.acquire_reference(*asset_id, undo_key, now_ms)?;
        }

        self.seen_undo_txs.insert(tx_id);
        self.undo_stack.push(UndoStackEntryRecord {
            tx_id,
            label,
            created_at_ms: now_ms,
            referenced_assets,
            checkpoint_protected,
        });
        self.record_audit(
            now_ms,
            AuditEventKind::UndoPushed,
            None,
            None,
            String::from("压入撤销事务并绑定素材撤销保护引用"),
        );

        let evicted = self.enforce_undo_depth_limit(now_ms)?;
        Ok(evicted)
    }

    pub fn step_undo(
        &mut self,
        now_ms: TimestampMs,
    ) -> Result<UndoTransactionId, AudioPoolGcError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(AudioPoolGcError::UndoStackEmpty)?;
        let tx_id = entry.tx_id;
        let undo_key = ReferenceKey::new(ReferenceKind::UndoStackEntry, ReferenceHolderId(tx_id.0));
        let redo_key = ReferenceKey::new(ReferenceKind::RedoStackEntry, ReferenceHolderId(tx_id.0));

        for asset_id in &entry.referenced_assets {
            let _ = self.acquire_reference(*asset_id, redo_key, now_ms)?;
        }
        let _ = self.release_all_for_holder(undo_key, now_ms)?;
        self.redo_stack.push(entry);
        self.record_audit(
            now_ms,
            AuditEventKind::UndoStepped,
            None,
            None,
            String::from("执行撤销并将素材保护引用转移至重做栈"),
        );
        Ok(tx_id)
    }

    pub fn step_redo(
        &mut self,
        now_ms: TimestampMs,
    ) -> Result<UndoTransactionId, AudioPoolGcError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(AudioPoolGcError::RedoStackEmpty)?;
        let tx_id = entry.tx_id;
        let redo_key = ReferenceKey::new(ReferenceKind::RedoStackEntry, ReferenceHolderId(tx_id.0));
        let undo_key = ReferenceKey::new(ReferenceKind::UndoStackEntry, ReferenceHolderId(tx_id.0));

        for asset_id in &entry.referenced_assets {
            let _ = self.acquire_reference(*asset_id, undo_key, now_ms)?;
        }
        let _ = self.release_all_for_holder(redo_key, now_ms)?;
        self.undo_stack.push(entry);
        self.record_audit(
            now_ms,
            AuditEventKind::RedoStepped,
            None,
            None,
            String::from("执行重做并将素材保护引用恢复至撤销栈"),
        );
        Ok(tx_id)
    }

    pub fn clear_undo_history(
        &mut self,
        keep_checkpoints: bool,
        now_ms: TimestampMs,
    ) -> Result<usize, AudioPoolGcError> {
        let mut cleared = 0usize;
        let old_redo = std::mem::take(&mut self.redo_stack);
        for entry in old_redo {
            if keep_checkpoints && entry.checkpoint_protected {
                self.redo_stack.push(entry);
            } else {
                let key = ReferenceKey::new(
                    ReferenceKind::RedoStackEntry,
                    ReferenceHolderId(entry.tx_id.0),
                );
                let _ = self.release_all_for_holder(key, now_ms)?;
                cleared = cleared.saturating_add(1);
            }
        }

        let old_undo = std::mem::take(&mut self.undo_stack);
        for entry in old_undo {
            if keep_checkpoints && entry.checkpoint_protected {
                self.undo_stack.push(entry);
            } else {
                let key = ReferenceKey::new(
                    ReferenceKind::UndoStackEntry,
                    ReferenceHolderId(entry.tx_id.0),
                );
                let _ = self.release_all_for_holder(key, now_ms)?;
                cleared = cleared.saturating_add(1);
            }
        }

        self.record_audit(
            now_ms,
            AuditEventKind::UndoCleared,
            None,
            None,
            String::from("清理撤销与重做历史并释放对应素材保护引用"),
        );
        Ok(cleared)
    }

    pub fn quarantine_asset(
        &mut self,
        asset_id: MediaAssetId,
        reason: QuarantineReason,
        now_ms: TimestampMs,
    ) -> Result<QuarantineTicketId, AudioPoolGcError> {
        let blockers = self.evaluate_quarantine_blockers(asset_id, now_ms, false)?;
        if !blockers.is_empty() {
            if blockers.contains(&PurgeBlocker::ExternalOrLibraryAsset) {
                return Err(AudioPoolGcError::ExternalAssetCannotBePurged(asset_id));
            }
            return Err(AudioPoolGcError::PurgeBlocked(asset_id, blockers));
        }
        self.move_asset_to_quarantine_unchecked(asset_id, reason, now_ms)
    }

    pub fn restore_from_quarantine(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<(), AudioPoolGcError> {
        let ticket_id = {
            let rec = self
                .assets
                .get(&asset_id)
                .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
            if rec.state != MediaAssetState::Quarantined {
                return Err(AudioPoolGcError::AssetNotQuarantined(asset_id));
            }
            rec.quarantine_ticket
                .ok_or(AudioPoolGcError::AssetNotQuarantined(asset_id))?
        };
        let removed = self.quarantine_tickets.remove(&ticket_id);
        if removed.is_none() {
            return Err(AudioPoolGcError::QuarantineTicketNotFound(ticket_id));
        }
        if let Some(rec) = self.assets.get_mut(&asset_id) {
            rec.quarantine_ticket = None;
            rec.state = MediaAssetState::Active;
            rec.zero_ref_since_ms = None;
            rec.last_referenced_at_ms = now_ms;
        }
        self.reconcile_asset_state(asset_id, now_ms)?;
        self.record_audit(
            now_ms,
            AuditEventKind::RestoredFromQuarantine,
            Some(asset_id),
            Some(ticket_id),
            String::from("从隔离区原子恢复音频素材"),
        );
        Ok(())
    }

    pub fn run_gc_sweep(
        &mut self,
        mode: GcSweepMode,
        now_ms: TimestampMs,
    ) -> Result<GcSweepReport, AudioPoolGcError> {
        let sweep_id = GcSweepId(self.next_sweep_id);
        self.next_sweep_id = self.next_sweep_id.saturating_add(1);

        let asset_ids: Vec<MediaAssetId> = self.assets.keys().copied().collect();
        let scanned_assets = asset_ids.len();

        let mut entered_grace = Vec::new();
        let mut moved_to_quarantine = Vec::new();
        let mut issued_tickets = Vec::new();
        let mut purged_assets = Vec::new();
        let mut unlinked_external_assets = Vec::new();
        let mut skipped_with_blockers: BTreeMap<MediaAssetId, Vec<PurgeBlocker>> = BTreeMap::new();
        let mut reclaimed_bytes = 0u64;

        for asset_id in &asset_ids {
            let Some(rec) = self.assets.get(asset_id) else {
                continue;
            };
            if rec.state == MediaAssetState::Purged
                || rec.state == MediaAssetState::UnlinkedExternal
                || rec.state == MediaAssetState::Quarantined
            {
                continue;
            }
            let breakdown = self.ref_count_breakdown(*asset_id)?;
            if breakdown.total_refs() > 0 || rec.pinned_by_user {
                continue;
            }

            if !rec.origin.is_purgeable_storage() {
                if rec.has_runtime_locks() {
                    let mut blockers = Vec::new();
                    if rec.active_playback_locks > 0 {
                        blockers.push(PurgeBlocker::ActivePlaybackLock);
                    }
                    if rec.active_render_locks > 0 {
                        blockers.push(PurgeBlocker::ActiveRenderLock);
                    }
                    skipped_with_blockers.insert(*asset_id, blockers);
                    continue;
                }
                unlinked_external_assets.push(*asset_id);
                if mode != GcSweepMode::DryRun {
                    if let Some(target) = self.assets.get_mut(asset_id) {
                        target.state = MediaAssetState::UnlinkedExternal;
                        target.zero_ref_since_ms = None;
                    }
                    self.record_audit(
                        now_ms,
                        AuditEventKind::ExternalUnlinked,
                        Some(*asset_id),
                        None,
                        String::from("外部或只读素材零引用，仅解除工程池索引且保留原文件"),
                    );
                }
                continue;
            }

            if rec.state == MediaAssetState::Active {
                entered_grace.push(*asset_id);
                if mode != GcSweepMode::DryRun {
                    if let Some(target) = self.assets.get_mut(asset_id) {
                        target.state = MediaAssetState::UnreferencedGrace;
                        target.zero_ref_since_ms = Some(now_ms);
                    }
                    self.record_audit(
                        now_ms,
                        AuditEventKind::EnteredGrace,
                        Some(*asset_id),
                        None,
                        String::from("未引用素材进入宽限等待期"),
                    );
                }
                continue;
            }

            if rec.state == MediaAssetState::UnreferencedGrace {
                let blockers = self.evaluate_quarantine_blockers(*asset_id, now_ms, true)?;
                if blockers.is_empty() {
                    moved_to_quarantine.push(*asset_id);
                    if mode != GcSweepMode::DryRun {
                        let ticket_id = self.move_asset_to_quarantine_unchecked(
                            *asset_id,
                            QuarantineReason::ZeroReferencesGraceElapsed,
                            now_ms,
                        )?;
                        issued_tickets.push(ticket_id);
                    }
                } else {
                    skipped_with_blockers.insert(*asset_id, blockers);
                }
            }
        }

        if mode != GcSweepMode::QuarantineOnly {
            let mut purge_candidates: Vec<(TimestampMs, MediaAssetId, QuarantineTicketId, u64)> =
                self.quarantine_tickets
                    .values()
                    .map(|t| (t.quarantined_at_ms, t.asset_id, t.ticket_id, t.byte_size))
                    .collect();
            purge_candidates.sort_by_key(|(ts, id, _, _)| (*ts, *id));

            let mut sweep_files_purged = 0usize;
            let mut sweep_bytes_purged = 0u64;

            for (_, asset_id, ticket_id, byte_size) in purge_candidates {
                let mut blockers = self.evaluate_purge_blockers(asset_id, ticket_id, now_ms)?;
                if blockers.is_empty() {
                    if sweep_files_purged >= self.policy.max_purge_files_per_sweep {
                        blockers.push(PurgeBlocker::SweepFileBudgetExceeded);
                    } else if sweep_bytes_purged.saturating_add(byte_size)
                        > self.policy.max_purge_bytes_per_sweep
                        && sweep_files_purged > 0
                    {
                        blockers.push(PurgeBlocker::SweepByteBudgetExceeded);
                    }
                }

                if !blockers.is_empty() {
                    if mode != GcSweepMode::DryRun {
                        self.record_audit(
                            now_ms,
                            AuditEventKind::PurgeBlocked,
                            Some(asset_id),
                            Some(ticket_id),
                            String::from("隔离区素材清理受安全条件阻断"),
                        );
                    }
                    skipped_with_blockers.insert(asset_id, blockers);
                    continue;
                }

                sweep_files_purged = sweep_files_purged.saturating_add(1);
                sweep_bytes_purged = sweep_bytes_purged.saturating_add(byte_size);
                reclaimed_bytes = reclaimed_bytes.saturating_add(byte_size);
                purged_assets.push(asset_id);

                if mode == GcSweepMode::QuarantineAndPurge {
                    self.quarantine_tickets.remove(&ticket_id);
                    if let Some(target) = self.assets.get_mut(&asset_id) {
                        target.state = MediaAssetState::Purged;
                        target.quarantine_ticket = None;
                        target.zero_ref_since_ms = None;
                    }
                    self.disk_checksums.remove(&asset_id);
                    self.purged_bytes_cumulative =
                        self.purged_bytes_cumulative.saturating_add(byte_size);
                    self.record_audit(
                        now_ms,
                        AuditEventKind::Purged,
                        Some(asset_id),
                        Some(ticket_id),
                        String::from("通过全部安全校验，永久清理隔离区音频素材"),
                    );
                }
            }
        }

        let quarantine_bytes_after = self.total_quarantine_bytes();
        let quarantine_over_capacity = quarantine_bytes_after > self.policy.max_quarantine_bytes;

        Ok(GcSweepReport {
            sweep_id,
            mode,
            executed_at_ms: now_ms,
            scanned_assets,
            entered_grace,
            moved_to_quarantine,
            issued_tickets,
            purged_assets,
            unlinked_external_assets,
            skipped_with_blockers,
            reclaimed_bytes,
            quarantine_bytes_after,
            quarantine_over_capacity,
        })
    }

    pub fn health_summary(&self) -> PoolHealthSummary {
        let mut summary = PoolHealthSummary {
            active_count: 0,
            undo_protected_count: 0,
            grace_count: 0,
            quarantined_count: 0,
            purged_count: 0,
            unlinked_external_count: 0,
            active_bytes: 0,
            undo_protected_bytes: 0,
            grace_bytes: 0,
            quarantined_bytes: 0,
            purged_bytes_cumulative: self.purged_bytes_cumulative,
            runtime_locked_count: 0,
            pinned_count: 0,
            undo_stack_len: self.undo_stack.len(),
            redo_stack_len: self.redo_stack.len(),
        };

        for rec in self.assets.values() {
            if rec.has_runtime_locks() {
                summary.runtime_locked_count = summary.runtime_locked_count.saturating_add(1);
            }
            if rec.pinned_by_user {
                summary.pinned_count = summary.pinned_count.saturating_add(1);
            }
            match rec.state {
                MediaAssetState::Active => {
                    summary.active_count = summary.active_count.saturating_add(1);
                    summary.active_bytes = summary.active_bytes.saturating_add(rec.byte_size);
                }
                MediaAssetState::UndoProtected => {
                    summary.undo_protected_count = summary.undo_protected_count.saturating_add(1);
                    summary.undo_protected_bytes =
                        summary.undo_protected_bytes.saturating_add(rec.byte_size);
                }
                MediaAssetState::UnreferencedGrace => {
                    summary.grace_count = summary.grace_count.saturating_add(1);
                    summary.grace_bytes = summary.grace_bytes.saturating_add(rec.byte_size);
                }
                MediaAssetState::Quarantined => {
                    summary.quarantined_count = summary.quarantined_count.saturating_add(1);
                    summary.quarantined_bytes =
                        summary.quarantined_bytes.saturating_add(rec.byte_size);
                }
                MediaAssetState::Purged => {
                    summary.purged_count = summary.purged_count.saturating_add(1);
                }
                MediaAssetState::UnlinkedExternal => {
                    summary.unlinked_external_count =
                        summary.unlinked_external_count.saturating_add(1);
                }
            }
        }
        summary
    }

    pub fn verify_invariants(&self) -> Result<(), AudioPoolGcError> {
        for (asset_id, rec) in &self.assets {
            let breakdown = self.ref_count_breakdown(*asset_id)?;
            if rec.state == MediaAssetState::Purged {
                if !rec.origin.is_purgeable_storage() {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "外部或只读素材不应进入永久清除状态",
                    )));
                }
                if breakdown.total_refs() > 0 {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "已永久清除的素材仍存在活跃或撤销引用",
                    )));
                }
                if rec.quarantine_ticket.is_some() {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "已永久清除的素材仍残留隔离区凭据",
                    )));
                }
            }
            if rec.state == MediaAssetState::Quarantined {
                let ticket_id = rec.quarantine_ticket.ok_or_else(|| {
                    AudioPoolGcError::InvariantViolation(String::from(
                        "隔离区状态素材缺少隔离区凭据",
                    ))
                })?;
                let ticket = self.quarantine_tickets.get(&ticket_id).ok_or_else(|| {
                    AudioPoolGcError::InvariantViolation(String::from(
                        "隔离区凭据索引与素材记录不一致",
                    ))
                })?;
                if ticket.asset_id != *asset_id {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "隔离区凭据归属素材编号不匹配",
                    )));
                }
                if breakdown.total_refs() > 0 {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "隔离区素材不应同时持有活跃或撤销引用",
                    )));
                }
            } else if rec.quarantine_ticket.is_some() {
                return Err(AudioPoolGcError::InvariantViolation(String::from(
                    "非隔离区状态素材不应关联隔离区凭据",
                )));
            }
            if rec.state == MediaAssetState::UndoProtected
                && (breakdown.live_refs > 0 || breakdown.total_history_refs() == 0)
            {
                return Err(AudioPoolGcError::InvariantViolation(String::from(
                    "撤销保护状态与实时引用或历史引用计数不匹配",
                )));
            }
        }

        for ticket in self.quarantine_tickets.values() {
            let rec = self.assets.get(&ticket.asset_id).ok_or_else(|| {
                AudioPoolGcError::InvariantViolation(String::from(
                    "存在悬空隔离区凭据指向不存在的素材",
                ))
            })?;
            if rec.state != MediaAssetState::Quarantined
                || rec.quarantine_ticket != Some(ticket.ticket_id)
            {
                return Err(AudioPoolGcError::InvariantViolation(String::from(
                    "隔离区凭据与素材状态双向映射断裂",
                )));
            }
        }

        for (holder, asset_set) in &self.holder_refs {
            for asset_id in asset_set {
                let refs = self.asset_refs.get(asset_id).ok_or_else(|| {
                    AudioPoolGcError::InvariantViolation(String::from(
                        "反向引用索引指向不存在的素材",
                    ))
                })?;
                if !refs.contains(holder) {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "正向引用表与反向持有者索引不一致",
                    )));
                }
            }
        }

        for (asset_id, refs) in &self.asset_refs {
            for holder in refs {
                let assets_for_holder = self.holder_refs.get(holder).ok_or_else(|| {
                    AudioPoolGcError::InvariantViolation(String::from(
                        "正向引用表缺少对应的反向持有者索引",
                    ))
                })?;
                if !assets_for_holder.contains(asset_id) {
                    return Err(AudioPoolGcError::InvariantViolation(String::from(
                        "反向持有者索引遗漏已登记的素材引用",
                    )));
                }
            }
        }

        Ok(())
    }

    fn total_quarantine_bytes(&self) -> u64 {
        let mut total = 0u64;
        for ticket in self.quarantine_tickets.values() {
            total = total.saturating_add(ticket.byte_size);
        }
        total
    }

    fn enforce_undo_depth_limit(
        &mut self,
        now_ms: TimestampMs,
    ) -> Result<Vec<UndoTransactionId>, AudioPoolGcError> {
        let mut evicted = Vec::new();
        while self.undo_stack.len() > self.policy.max_undo_depth {
            let remove_idx = self
                .undo_stack
                .iter()
                .position(|entry| !entry.checkpoint_protected);
            let Some(idx) = remove_idx else {
                break;
            };
            let entry = self.undo_stack.remove(idx);
            let key = ReferenceKey::new(
                ReferenceKind::UndoStackEntry,
                ReferenceHolderId(entry.tx_id.0),
            );
            let _ = self.release_all_for_holder(key, now_ms)?;
            evicted.push(entry.tx_id);
            self.record_audit(
                now_ms,
                AuditEventKind::UndoEvicted,
                None,
                None,
                String::from("超出撤销栈深度上限，淘汰最早非检查点撤销事务"),
            );
        }
        Ok(evicted)
    }

    fn reconcile_asset_state(
        &mut self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
    ) -> Result<(), AudioPoolGcError> {
        let breakdown = self.ref_count_breakdown(asset_id)?;
        let rec = self
            .assets
            .get_mut(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.state == MediaAssetState::Purged
            || rec.state == MediaAssetState::UnlinkedExternal
            || rec.state == MediaAssetState::Quarantined
        {
            return Ok(());
        }

        if breakdown.live_refs > 0 || rec.pinned_by_user {
            rec.state = MediaAssetState::Active;
            rec.last_referenced_at_ms = now_ms;
            rec.zero_ref_since_ms = None;
        } else if breakdown.total_history_refs() > 0 {
            rec.state = MediaAssetState::UndoProtected;
            rec.last_referenced_at_ms = now_ms;
            rec.zero_ref_since_ms = None;
        } else if rec.origin.is_purgeable_storage() {
            if rec.state != MediaAssetState::UnreferencedGrace {
                rec.state = MediaAssetState::UnreferencedGrace;
                rec.zero_ref_since_ms = Some(now_ms);
            }
        } else {
            rec.state = MediaAssetState::Active;
            rec.zero_ref_since_ms = None;
        }
        Ok(())
    }

    fn evaluate_quarantine_blockers(
        &self,
        asset_id: MediaAssetId,
        now_ms: TimestampMs,
        enforce_grace: bool,
    ) -> Result<Vec<PurgeBlocker>, AudioPoolGcError> {
        let rec = self
            .assets
            .get(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        if rec.state == MediaAssetState::Purged {
            return Err(AudioPoolGcError::AssetAlreadyPurged(asset_id));
        }
        if rec.state == MediaAssetState::UnlinkedExternal {
            return Err(AudioPoolGcError::AssetAlreadyUnlinked(asset_id));
        }

        let breakdown = self.ref_count_breakdown(asset_id)?;
        let mut blockers = Vec::new();
        if !rec.origin.is_purgeable_storage() {
            blockers.push(PurgeBlocker::ExternalOrLibraryAsset);
        }
        if rec.pinned_by_user {
            blockers.push(PurgeBlocker::UserPinned);
        }
        if breakdown.live_refs > 0 {
            blockers.push(PurgeBlocker::LiveReferencesPresent);
        }
        if breakdown.total_history_refs() > 0 {
            blockers.push(PurgeBlocker::UndoStackProtected);
        }
        if rec.active_playback_locks > 0 {
            blockers.push(PurgeBlocker::ActivePlaybackLock);
        }
        if rec.active_render_locks > 0 {
            blockers.push(PurgeBlocker::ActiveRenderLock);
        }
        if enforce_grace {
            let zero_since = match rec.zero_ref_since_ms {
                Some(ts) => ts,
                None => now_ms,
            };
            if now_ms.saturating_sub(zero_since) < self.policy.unreferenced_grace_ms {
                blockers.push(PurgeBlocker::GracePeriodNotElapsed);
            }
        }
        Ok(blockers)
    }

    fn evaluate_purge_blockers(
        &self,
        asset_id: MediaAssetId,
        ticket_id: QuarantineTicketId,
        now_ms: TimestampMs,
    ) -> Result<Vec<PurgeBlocker>, AudioPoolGcError> {
        let rec = self
            .assets
            .get(&asset_id)
            .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
        let ticket = self
            .quarantine_tickets
            .get(&ticket_id)
            .ok_or(AudioPoolGcError::QuarantineTicketNotFound(ticket_id))?;
        let breakdown = self.ref_count_breakdown(asset_id)?;

        let mut blockers = Vec::new();
        if rec.state != MediaAssetState::Quarantined {
            blockers.push(PurgeBlocker::NotQuarantined);
        }
        if !rec.origin.is_purgeable_storage() {
            blockers.push(PurgeBlocker::ExternalOrLibraryAsset);
        }
        if rec.pinned_by_user {
            blockers.push(PurgeBlocker::UserPinned);
        }
        if breakdown.live_refs > 0 {
            blockers.push(PurgeBlocker::LiveReferencesPresent);
        }
        if breakdown.total_history_refs() > 0 {
            blockers.push(PurgeBlocker::UndoStackProtected);
        }
        if rec.active_playback_locks > 0 {
            blockers.push(PurgeBlocker::ActivePlaybackLock);
        }
        if rec.active_render_locks > 0 {
            blockers.push(PurgeBlocker::ActiveRenderLock);
        }
        if self.project_dirty && !self.policy.allow_purge_while_dirty_project {
            blockers.push(PurgeBlocker::ProjectHasUnsavedChanges);
        }
        if now_ms < ticket.earliest_purge_at_ms {
            blockers.push(PurgeBlocker::RetentionNotElapsed);
        }
        if self.policy.require_checksum_verification {
            let disk_hash = self.disk_checksums.get(&asset_id).copied();
            if disk_hash != Some(ticket.content_hash) {
                blockers.push(PurgeBlocker::ChecksumMismatch);
            }
        }
        Ok(blockers)
    }

    fn move_asset_to_quarantine_unchecked(
        &mut self,
        asset_id: MediaAssetId,
        reason: QuarantineReason,
        now_ms: TimestampMs,
    ) -> Result<QuarantineTicketId, AudioPoolGcError> {
        let ticket_id = QuarantineTicketId(self.next_ticket_id);
        self.next_ticket_id = self.next_ticket_id.saturating_add(1);

        let (original_path, content_hash, byte_size) = {
            let rec = self
                .assets
                .get_mut(&asset_id)
                .ok_or(AudioPoolGcError::AssetNotFound(asset_id))?;
            rec.state = MediaAssetState::Quarantined;
            rec.quarantine_ticket = Some(ticket_id);
            rec.zero_ref_since_ms = None;
            (rec.relative_path.clone(), rec.content_hash, rec.byte_size)
        };

        let quarantine_path = format!(
            "{}/t{}_{}",
            self.policy.quarantine_dir_prefix, ticket_id.0, original_path
        );
        let ticket = QuarantineTicket {
            ticket_id,
            asset_id,
            original_relative_path: original_path,
            quarantine_relative_path: quarantine_path,
            content_hash,
            byte_size,
            quarantined_at_ms: now_ms,
            earliest_purge_at_ms: now_ms.saturating_add(self.policy.quarantine_retention_ms),
            reason,
        };
        self.quarantine_tickets.insert(ticket_id, ticket);
        self.record_audit(
            now_ms,
            AuditEventKind::Quarantined,
            Some(asset_id),
            Some(ticket_id),
            String::from("将未引用音频素材安全移入隔离区"),
        );
        Ok(ticket_id)
    }

    fn record_audit(
        &mut self,
        timestamp_ms: TimestampMs,
        kind: AuditEventKind,
        asset_id: Option<MediaAssetId>,
        ticket_id: Option<QuarantineTicketId>,
        detail: String,
    ) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            sequence,
            timestamp_ms,
            kind,
            asset_id,
            ticket_id,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
