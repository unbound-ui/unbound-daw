use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;
const MIX_CONSTANT_A: u64 = 0x9e3779b97f4a7c15;
const MIX_CONSTANT_B: u64 = 0xbf58476d1ce4e5b9;
const MIX_CONSTANT_C: u64 = 0x94d049bb133111eb;

const MIN_RING_SLOT_CAPACITY: usize = 3;
const MAX_RING_SLOT_CAPACITY: usize = 64;
const MIN_INTERVAL_MS: u64 = 5_000;
const MAX_INTERVAL_MS: u64 = 3_600_000;
const MIN_DISK_QUOTA_BYTES: u64 = 64 * 1024;
const MAX_RATIO_BPS: u32 = 10_000;
const MAX_HEALTH_SCORE: u32 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveRingError {
    InvalidPolicy(&'static str, String),
    TimestampRegression(u64, u64),
    TransactionStateError(u64, String),
    ChecksumMismatch(usize, u64, u64, u64),
    QuotaExceeded(u64, u64, bool),
    SlotOutOfBounds(usize, usize),
    ChainIntegrityViolation(u64, String),
    NoEvictableSlot(usize),
    EmptyRecoveryScan,
}

impl fmt::Display for AutosaveRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(k, d) => write!(f, "策略配置项 {k} 非法：{d}"),
            Self::TimestampRegression(a, b) => write!(f, "时间戳倒退：{a} -> {b}"),
            Self::TransactionStateError(id, d) => write!(f, "事务 {id} 状态错误：{d}"),
            Self::ChecksumMismatch(s, id, a, b) => {
                write!(
                    f,
                    "校验和不匹配（槽位 {s}，快照 {id}）：声明 {a:#018x}，实测 {b:#018x}"
                )
            }
            Self::QuotaExceeded(r, a, s) => {
                let k = if *s {
                    "单次写入上限"
                } else {
                    "快照环总配额"
                };
                write!(f, "{k}不足：需要 {r} 字节，可用 {a} 字节")
            }
            Self::SlotOutOfBounds(s, c) => write!(f, "槽位索引 {s} 超出容量 {c}"),
            Self::ChainIntegrityViolation(id, d) => write!(f, "快照 {id} 链路异常：{d}"),
            Self::NoEvictableSlot(c) => write!(f, "容量 {c} 的快照环无可安全覆写槽位"),
            Self::EmptyRecoveryScan => write!(f, "崩溃恢复扫描为空，无可用快照或主工程"),
        }
    }
}

impl std::error::Error for AutosaveRingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    BaselineFull,
    DeltaPatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotLifecycleState {
    Empty,
    Active,
    Superseded,
    Corrupted,
    Evicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportActivityState {
    Stopped,
    Playing,
    Recording,
    LivePerformance,
    BouncingExport,
    ActiveGestureDrag,
}

impl TransportActivityState {
    pub fn is_realtime_critical(self) -> bool {
        matches!(self, Self::Recording | Self::LivePerformance)
    }

    pub fn blocks_immediate_write(self) -> bool {
        self.is_realtime_critical()
            || matches!(self, Self::BouncingExport | Self::ActiveGestureDrag)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiskPressureLevel {
    Normal,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirtyEditKind {
    ClipMove,
    MidiEdit,
    AutomationPoint,
    MixerRouting,
    PluginParameter,
    TrackStructure,
    TempoMapChange,
    MarkerEdit,
}

impl DirtyEditKind {
    pub fn edit_weight(self) -> u32 {
        match self {
            Self::TrackStructure | Self::TempoMapChange => 3,
            Self::MixerRouting | Self::ClipMove => 2,
            Self::MidiEdit | Self::AutomationPoint | Self::PluginParameter | Self::MarkerEdit => 1,
        }
    }

    pub fn default_estimated_bytes(self) -> u64 {
        match self {
            Self::TrackStructure => 16 * 1024,
            Self::PluginParameter => 8 * 1024,
            Self::MixerRouting => 6 * 1024,
            Self::MidiEdit => 4 * 1024,
            Self::AutomationPoint => 3 * 1024,
            Self::ClipMove | Self::TempoMapChange => 2 * 1024,
            Self::MarkerEdit => 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AtomicWritePhase {
    TempAllocated,
    PayloadVerified,
    Fsynced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeferralUrgency {
    Low,
    Medium,
    High,
    CriticalAudioProtected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotTriggerReason {
    IntervalElapsed,
    EditCountReached,
    PostDeferralFlush,
    ManualCheckpointRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BaselinePromotionReason {
    RingEmpty,
    ActiveBaselineUnavailable,
    DeltaChainLimitReached,
    DeltaRatioExceeded,
    StructuralRebuildRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CandidateHealthGrade {
    Optimal,
    Healthy,
    Stale,
    CorruptedUnusable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryDecisionKind {
    RestoreLatestComplete,
    FallbackToHealthyAncestor,
    FallbackToBaselineOnly,
    PreferMainProjectNewer,
    ManualInterventionRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRingPolicy {
    pub project_slug: String,
    pub interval_ms: u64,
    pub edit_count_threshold: u32,
    pub max_delta_chain_len: u32,
    pub delta_to_baseline_ratio_bps: u32,
    pub min_idle_after_gesture_ms: u64,
    pub post_transport_cooldown_ms: u64,
    pub min_write_spacing_ms: u64,
    pub max_deferral_ms: u64,
    pub allow_playing_flush_after_max_deferral: bool,
    pub io_throttle_bandwidth_kbps: u64,
    pub disk_pressure_backoff_ms: u64,
    pub ring_slot_capacity: usize,
    pub min_retained_baselines: usize,
    pub max_ring_disk_bytes: u64,
    pub max_single_write_bytes: u64,
    pub allow_partial_chain_rollback: bool,
    pub max_recovery_age_ms: u64,
    pub compare_against_main_project_mtime: bool,
}

impl AutosaveRingPolicy {
    pub fn standard_for_project(project_slug: &str) -> Result<Self, AutosaveRingError> {
        let policy = Self {
            project_slug: project_slug.to_string(),
            interval_ms: 60_000,
            edit_count_threshold: 25,
            max_delta_chain_len: 5,
            delta_to_baseline_ratio_bps: 6_500,
            min_idle_after_gesture_ms: 1_500,
            post_transport_cooldown_ms: 4_000,
            min_write_spacing_ms: 10_000,
            max_deferral_ms: 180_000,
            allow_playing_flush_after_max_deferral: true,
            io_throttle_bandwidth_kbps: 24 * 1024,
            disk_pressure_backoff_ms: 15_000,
            ring_slot_capacity: 12,
            min_retained_baselines: 1,
            max_ring_disk_bytes: 128 * 1024 * 1024,
            max_single_write_bytes: 32 * 1024 * 1024,
            allow_partial_chain_rollback: true,
            max_recovery_age_ms: 7 * 24 * 3_600 * 1_000,
            compare_against_main_project_mtime: true,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn live_stage_for_project(project_slug: &str) -> Result<Self, AutosaveRingError> {
        let mut p = Self::standard_for_project(project_slug)?;
        (
            p.interval_ms,
            p.post_transport_cooldown_ms,
            p.min_write_spacing_ms,
        ) = (120_000, 10_000, 20_000);
        (
            p.max_deferral_ms,
            p.allow_playing_flush_after_max_deferral,
            p.ring_slot_capacity,
        ) = (300_000, false, 8);
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), AutosaveRingError> {
        validate_project_slug(&self.project_slug)?;
        let cap = self.ring_slot_capacity;
        let err = |k, m: &str| Err(AutosaveRingError::InvalidPolicy(k, m.to_string()));
        if !(MIN_RING_SLOT_CAPACITY..=MAX_RING_SLOT_CAPACITY).contains(&cap) {
            return err("ring_slot_capacity", "槽位容量须在 3 至 64 之间");
        }
        if self.min_retained_baselines == 0 || self.min_retained_baselines >= cap {
            return err(
                "min_retained_baselines",
                "最少保留基线数须大于 0 且小于总容量",
            );
        }
        if self.max_delta_chain_len == 0 || (self.max_delta_chain_len as usize) >= cap {
            return err("max_delta_chain_len", "最大增量链长须大于 0 且小于总容量");
        }
        if !(MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&self.interval_ms) {
            return err("interval_ms", "定时自动保存间隔超出 5 秒至 1 小时");
        }
        if self.edit_count_threshold == 0 {
            return err("edit_count_threshold", "编辑计数触发阈值必须大于 0");
        }
        if !(1..=MAX_RATIO_BPS).contains(&self.delta_to_baseline_ratio_bps) {
            return err(
                "delta_to_baseline_ratio_bps",
                "增量占基线比例须在 1 至 10000 基点",
            );
        }
        if self.max_ring_disk_bytes < MIN_DISK_QUOTA_BYTES {
            return err("max_ring_disk_bytes", "磁盘配额不得低于 64 KiB");
        }
        if self.max_single_write_bytes == 0
            || self.max_single_write_bytes > self.max_ring_disk_bytes
        {
            return err(
                "max_single_write_bytes",
                "单次写盘上限须大于 0 且不超总配额",
            );
        }
        if self.io_throttle_bandwidth_kbps == 0 {
            return err("io_throttle_bandwidth_kbps", "写盘限速带宽必须大于 0");
        }
        if self.min_write_spacing_ms > self.max_deferral_ms {
            return err("max_deferral_ms", "最小写盘间隔不能大于最大延期窗口");
        }
        Ok(())
    }
}

pub fn validate_project_slug(slug: &str) -> Result<(), AutosaveRingError> {
    if slug.is_empty() || slug.len() > 64 {
        return Err(AutosaveRingError::InvalidPolicy(
            "project_slug",
            "工程标识长度须为 1 至 64 字符".into(),
        ));
    }
    if let Some(ch) = slug
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '-'))
    {
        return Err(AutosaveRingError::InvalidPolicy(
            "project_slug",
            format!("工程标识包含非法字符 '{ch}'"),
        ));
    }
    Ok(())
}

pub fn compute_payload_checksum(payload: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut rolling: u64 = 0x517cc1b727220a95;
    for (idx, &byte) in payload.iter().enumerate() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(FNV1A_64_PRIME);
        let lane = (u64::from(byte) ^ ((idx as u64).wrapping_mul(MIX_CONSTANT_A))).rotate_left(13);
        rolling = rolling.wrapping_add(lane).wrapping_mul(MIX_CONSTANT_B);
    }
    let mixed = (hash ^ rolling ^ (payload.len() as u64)).wrapping_mul(MIX_CONSTANT_C);
    mixed ^ (mixed >> 31)
}

pub fn compute_chain_digest(
    parent_chain_digest: Option<u64>,
    snapshot_id: u64,
    project_revision: u64,
    kind: SnapshotKind,
    payload_checksum: u64,
    payload_bytes: u64,
) -> u64 {
    let mut acc = parent_chain_digest.map_or(FNV1A_64_OFFSET_BASIS, |p| p ^ MIX_CONSTANT_A);
    let tag = if kind == SnapshotKind::BaselineFull {
        0x1010_0001
    } else {
        0x2020_0002
    };
    for w in [
        snapshot_id,
        project_revision,
        tag,
        payload_checksum,
        payload_bytes,
    ] {
        acc = (acc ^ w)
            .wrapping_mul(FNV1A_64_PRIME)
            .rotate_left(7)
            .wrapping_add(MIX_CONSTANT_B);
    }
    acc = (acc ^ (acc >> 29)).wrapping_mul(MIX_CONSTANT_C);
    acc ^ (acc >> 32)
}

fn digest_meta(parent: Option<u64>, m: &SnapshotMeta, checksum: u64) -> u64 {
    compute_chain_digest(
        parent,
        m.snapshot_id,
        m.project_revision,
        m.kind,
        checksum,
        m.payload_bytes,
    )
}

pub fn build_snapshot_file_name(
    slug: &str,
    slot: usize,
    id: u64,
    rev: u64,
    kind: SnapshotKind,
) -> String {
    let ext = if kind == SnapshotKind::BaselineFull {
        "udaw.base"
    } else {
        "udaw.delta"
    };
    format!("{slug}_slot{slot:02}_id{id:06}_rev{rev:06}.{ext}")
}

pub fn build_temp_file_name(slug: &str, slot: usize, tx_id: u64) -> String {
    format!(".{}_slot{:02}_tx{:06}.tmp", slug, slot, tx_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDirtyTracker {
    pub current_revision: u64,
    pub last_manual_save_revision: u64,
    pub last_manual_save_ms: u64,
    pub last_autosave_revision: u64,
    pub last_autosave_ms: u64,
    pub pending_edit_count: u32,
    pub pending_weighted_edits: u32,
    pub pending_estimated_bytes: u64,
    pub first_dirty_at_ms: Option<u64>,
    pub last_edit_at_ms: Option<u64>,
    pub edit_breakdown: BTreeMap<DirtyEditKind, u32>,
    pub force_baseline_next: bool,
}

impl ProjectDirtyTracker {
    pub fn new(initial_revision: u64, now_ms: u64) -> Self {
        Self {
            current_revision: initial_revision,
            last_manual_save_revision: initial_revision,
            last_manual_save_ms: now_ms,
            last_autosave_revision: initial_revision,
            last_autosave_ms: now_ms,
            pending_edit_count: 0,
            pending_weighted_edits: 0,
            pending_estimated_bytes: 0,
            first_dirty_at_ms: None,
            last_edit_at_ms: None,
            edit_breakdown: BTreeMap::new(),
            force_baseline_next: false,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.pending_edit_count > 0 || self.current_revision > self.last_autosave_revision
    }

    pub fn record_edit(
        &mut self,
        kind: DirtyEditKind,
        estimated_bytes: Option<u64>,
        now_ms: u64,
    ) -> Result<u64, AutosaveRingError> {
        if let Some(prev) = self.last_edit_at_ms
            && now_ms < prev
        {
            return Err(AutosaveRingError::TimestampRegression(prev, now_ms));
        }
        self.current_revision = self.current_revision.saturating_add(1);
        self.pending_edit_count = self.pending_edit_count.saturating_add(1);
        self.pending_weighted_edits = self
            .pending_weighted_edits
            .saturating_add(kind.edit_weight());
        let bytes = estimated_bytes.map_or_else(|| kind.default_estimated_bytes(), |v| v);
        self.pending_estimated_bytes = self.pending_estimated_bytes.saturating_add(bytes);
        self.first_dirty_at_ms.get_or_insert(now_ms);
        self.last_edit_at_ms = Some(now_ms);
        *self.edit_breakdown.entry(kind).or_insert(0) += 1;
        Ok(self.current_revision)
    }

    pub fn mark_autosave_committed(&mut self, saved_revision: u64, now_ms: u64) {
        self.last_autosave_revision = self.last_autosave_revision.max(saved_revision);
        self.last_autosave_ms = now_ms;
        (
            self.pending_edit_count,
            self.pending_weighted_edits,
            self.pending_estimated_bytes,
        ) = (0, 0, 0);
        (self.first_dirty_at_ms, self.force_baseline_next) = (None, false);
        self.edit_breakdown.clear();
    }

    pub fn mark_manual_save(&mut self, now_ms: u64) {
        self.last_manual_save_revision = self.current_revision;
        self.last_manual_save_ms = now_ms;
        self.mark_autosave_committed(self.current_revision, now_ms);
    }

    pub fn deferral_elapsed_ms(&self, now_ms: u64) -> u64 {
        self.first_dirty_at_ms
            .map_or(0, |s| now_ms.saturating_sub(s))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeThrottleContext {
    pub now_ms: u64,
    pub transport_state: TransportActivityState,
    pub last_realtime_exit_ms: Option<u64>,
    pub last_gesture_end_ms: Option<u64>,
    pub disk_pressure: DiskPressureLevel,
    pub manual_checkpoint_requested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThrottleDecision {
    SkipClean,
    AllowImmediate {
        snapshot_kind: SnapshotKind,
        trigger_reason: SnapshotTriggerReason,
        baseline_promotion: Option<BaselinePromotionReason>,
        estimated_io_budget_ms: u64,
    },
    DeferUntil {
        reason: String,
        earliest_retry_ms: u64,
        deferral_elapsed_ms: u64,
        urgency: DeferralUrgency,
    },
    BlockQuotaExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotMeta {
    pub slot_index: usize,
    pub snapshot_id: u64,
    pub project_revision: u64,
    pub kind: SnapshotKind,
    pub baseline_snapshot_id: u64,
    pub parent_snapshot_id: Option<u64>,
    pub chain_depth: u32,
    pub payload_bytes: u64,
    pub edit_count_covered: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingSlotEntry {
    pub meta: SnapshotMeta,
    pub created_at_ms: u64,
    pub payload_checksum: u64,
    pub chain_digest: u64,
    pub file_name: String,
    pub lifecycle: SlotLifecycleState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedWriteTransaction {
    pub transaction_id: u64,
    pub meta: SnapshotMeta,
    pub temp_file_name: String,
    pub target_file_name: String,
    pub computed_checksum: Option<u64>,
    pub computed_chain_digest: Option<u64>,
    pub phase: AtomicWritePhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrphanCleanupPlan {
    pub orphan_temp_files: Vec<String>,
    pub reclaimed_estimated_bytes: u64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomicCommitJournal {
    pub next_transaction_id: u64,
    pub active_transaction: Option<StagedWriteTransaction>,
    pub committed_count: u64,
    pub aborted_count: u64,
    pub known_orphan_temps: BTreeSet<String>,
    pub last_journal_digest: u64,
}

impl AtomicCommitJournal {
    fn tx_err(id: u64, d: impl Into<String>) -> AutosaveRingError {
        AutosaveRingError::TransactionStateError(id, d.into())
    }

    pub fn new() -> Self {
        Self {
            next_transaction_id: 1,
            active_transaction: None,
            committed_count: 0,
            aborted_count: 0,
            known_orphan_temps: BTreeSet::new(),
            last_journal_digest: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn begin_transaction(
        &mut self,
        project_slug: &str,
        meta: SnapshotMeta,
    ) -> Result<StagedWriteTransaction, AutosaveRingError> {
        if let Some(a) = &self.active_transaction {
            return Err(Self::tx_err(
                a.transaction_id,
                format!("槽位 {} 已存在未完成的活跃写盘事务", a.meta.slot_index),
            ));
        }
        let tx_id = self.next_transaction_id;
        self.next_transaction_id = self.next_transaction_id.saturating_add(1);
        let tx = StagedWriteTransaction {
            transaction_id: tx_id,
            temp_file_name: build_temp_file_name(project_slug, meta.slot_index, tx_id),
            target_file_name: build_snapshot_file_name(
                project_slug,
                meta.slot_index,
                meta.snapshot_id,
                meta.project_revision,
                meta.kind,
            ),
            meta,
            computed_checksum: None,
            computed_chain_digest: None,
            phase: AtomicWritePhase::TempAllocated,
        };
        self.active_transaction = Some(tx.clone());
        Ok(tx)
    }

    pub fn write_and_verify_staged(
        &mut self,
        transaction_id: u64,
        payload: &[u8],
        readback_payload: &[u8],
        parent_chain_digest: Option<u64>,
    ) -> Result<(u64, u64), AutosaveRingError> {
        let (declared, recomputed) = (
            compute_payload_checksum(payload),
            compute_payload_checksum(readback_payload),
        );
        let tx = self.require_phase_mut(transaction_id, AtomicWritePhase::TempAllocated)?;
        if recomputed != declared {
            let (slot, sid, temp) = (
                tx.meta.slot_index,
                tx.meta.snapshot_id,
                tx.temp_file_name.clone(),
            );
            self.known_orphan_temps.insert(temp);
            return Err(AutosaveRingError::ChecksumMismatch(
                slot, sid, declared, recomputed,
            ));
        }
        tx.meta.payload_bytes = payload.len() as u64;
        tx.computed_checksum = Some(declared);
        let digest = digest_meta(parent_chain_digest, &tx.meta, declared);
        tx.computed_chain_digest = Some(digest);
        tx.phase = AtomicWritePhase::PayloadVerified;
        Ok((declared, digest))
    }

    pub fn mark_fsynced(&mut self, transaction_id: u64) -> Result<(), AutosaveRingError> {
        self.require_phase_mut(transaction_id, AtomicWritePhase::PayloadVerified)?
            .phase = AtomicWritePhase::Fsynced;
        Ok(())
    }

    pub fn complete_atomic_rename(
        &mut self,
        transaction_id: u64,
        completed_at_ms: u64,
    ) -> Result<RingSlotEntry, AutosaveRingError> {
        let tx = self
            .require_phase_mut(transaction_id, AtomicWritePhase::Fsynced)?
            .clone();
        let (checksum, chain_digest) = match (tx.computed_checksum, tx.computed_chain_digest) {
            (Some(c), Some(d)) => (c, d),
            _ => return Err(Self::tx_err(transaction_id, "暂存事务缺少校验和或链路摘要")),
        };
        self.active_transaction = None;
        self.committed_count = self.committed_count.saturating_add(1);
        self.last_journal_digest = digest_meta(Some(self.last_journal_digest), &tx.meta, checksum);
        Ok(RingSlotEntry {
            meta: tx.meta,
            created_at_ms: completed_at_ms,
            payload_checksum: checksum,
            chain_digest,
            file_name: tx.target_file_name,
            lifecycle: SlotLifecycleState::Active,
        })
    }

    pub fn abort_transaction(&mut self, transaction_id: u64) -> Result<String, AutosaveRingError> {
        let temp = match &self.active_transaction {
            Some(a) if a.transaction_id == transaction_id => a.temp_file_name.clone(),
            _ => return Err(Self::tx_err(transaction_id, "未找到对应的活跃落盘事务")),
        };
        self.active_transaction = None;
        self.aborted_count = self.aborted_count.saturating_add(1);
        self.known_orphan_temps.insert(temp.clone());
        Ok(temp)
    }

    pub fn plan_orphan_cleanup(&self, discovered: &BTreeMap<String, u64>) -> OrphanCleanupPlan {
        let active = self
            .active_transaction
            .as_ref()
            .map(|t| t.temp_file_name.as_str());
        let mut files = Vec::new();
        let mut notes = Vec::new();
        let mut total = 0u64;
        for (name, &bytes) in discovered {
            if Some(name.as_str()) == active {
                notes.push(format!("保留活跃事务临时文件：{name}"));
            } else {
                files.push(name.clone());
                total = total.saturating_add(bytes);
            }
        }
        for k in &self.known_orphan_temps {
            if !discovered.contains_key(k) && Some(k.as_str()) != active {
                files.push(k.clone());
            }
        }
        if !files.is_empty() {
            notes.push(format!("检测到 {} 个遗留临时文件，建议清理", files.len()));
        }
        OrphanCleanupPlan {
            orphan_temp_files: files,
            reclaimed_estimated_bytes: total,
            notes,
        }
    }

    fn require_phase_mut(
        &mut self,
        transaction_id: u64,
        required: AtomicWritePhase,
    ) -> Result<&mut StagedWriteTransaction, AutosaveRingError> {
        let tx = match &mut self.active_transaction {
            Some(a) if a.transaction_id == transaction_id => a,
            _ => return Err(Self::tx_err(transaction_id, "未找到对应的活跃落盘事务")),
        };
        if tx.phase != required {
            return Err(Self::tx_err(
                transaction_id,
                format!("当前处于 {:?}，须先完成 {:?}", tx.phase, required),
            ));
        }
        Ok(tx)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveSnapshotRing {
    pub capacity: usize,
    pub slots: Vec<Option<RingSlotEntry>>,
    pub write_cursor: usize,
    pub next_snapshot_id: u64,
    pub latest_active_snapshot_id: Option<u64>,
    pub latest_active_baseline_id: Option<u64>,
}

impl AutosaveSnapshotRing {
    pub fn new(capacity: usize) -> Result<Self, AutosaveRingError> {
        if !(MIN_RING_SLOT_CAPACITY..=MAX_RING_SLOT_CAPACITY).contains(&capacity) {
            return Err(AutosaveRingError::InvalidPolicy(
                "ring_slot_capacity",
                "槽位容量须在 3 至 64 之间".to_string(),
            ));
        }
        Ok(Self {
            capacity,
            slots: vec![None; capacity],
            write_cursor: 0,
            next_snapshot_id: 1,
            latest_active_snapshot_id: None,
            latest_active_baseline_id: None,
        })
    }

    pub fn allocate_snapshot_id(&mut self) -> u64 {
        let id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        id
    }

    fn entries(&self) -> impl Iterator<Item = &RingSlotEntry> {
        self.slots.iter().flatten()
    }

    pub fn active_slot_count(&self) -> usize {
        self.entries()
            .filter(|e| e.lifecycle == SlotLifecycleState::Active)
            .count()
    }

    pub fn active_baseline_count(&self) -> usize {
        self.entries()
            .filter(|e| {
                e.lifecycle == SlotLifecycleState::Active
                    && e.meta.kind == SnapshotKind::BaselineFull
            })
            .count()
    }

    pub fn total_disk_bytes(&self) -> u64 {
        use SlotLifecycleState as S;
        self.entries()
            .filter(|e| matches!(e.lifecycle, S::Active | S::Superseded))
            .map(|e| e.meta.payload_bytes)
            .fold(0u64, u64::saturating_add)
    }

    pub fn find_by_snapshot_id(&self, snapshot_id: u64) -> Option<&RingSlotEntry> {
        self.entries().find(|e| e.meta.snapshot_id == snapshot_id)
    }

    pub fn latest_active_entry(&self) -> Option<&RingSlotEntry> {
        self.find_by_snapshot_id(self.latest_active_snapshot_id?)
            .filter(|e| e.lifecycle == SlotLifecycleState::Active)
    }

    pub fn latest_active_baseline(&self) -> Option<&RingSlotEntry> {
        self.find_by_snapshot_id(self.latest_active_baseline_id?)
            .filter(|e| {
                e.lifecycle == SlotLifecycleState::Active
                    && e.meta.kind == SnapshotKind::BaselineFull
            })
    }

    pub fn current_delta_chain_bytes(&self) -> u64 {
        let Some(bid) = self.latest_active_baseline_id else {
            return 0;
        };
        self.entries()
            .filter(|e| {
                e.lifecycle == SlotLifecycleState::Active
                    && e.meta.kind == SnapshotKind::DeltaPatch
                    && e.meta.baseline_snapshot_id == bid
            })
            .fold(0u64, |acc, e| acc.saturating_add(e.meta.payload_bytes))
    }

    pub fn current_delta_chain_depth(&self) -> u32 {
        self.latest_active_entry().map_or(0, |e| e.meta.chain_depth)
    }

    pub fn determine_next_snapshot_kind(
        &self,
        p: &AutosaveRingPolicy,
        est_delta: u64,
        force: bool,
    ) -> (SnapshotKind, Option<BaselinePromotionReason>) {
        use BaselinePromotionReason as B;
        use SnapshotKind as K;
        if force {
            return (K::BaselineFull, Some(B::StructuralRebuildRequested));
        }
        if self.active_slot_count() == 0 {
            return (K::BaselineFull, Some(B::RingEmpty));
        }
        let Some(base) = self.latest_active_baseline() else {
            return (K::BaselineFull, Some(B::ActiveBaselineUnavailable));
        };
        if self.current_delta_chain_depth() >= p.max_delta_chain_len {
            return (K::BaselineFull, Some(B::DeltaChainLimitReached));
        }
        let proj = self.current_delta_chain_bytes().saturating_add(est_delta);
        let lim = base
            .meta
            .payload_bytes
            .saturating_mul(u64::from(p.delta_to_baseline_ratio_bps))
            / u64::from(MAX_RATIO_BPS);
        if base.meta.payload_bytes > 0 && proj > lim {
            return (K::BaselineFull, Some(B::DeltaRatioExceeded));
        }
        (K::DeltaPatch, None)
    }

    pub fn active_chain_slot_indices(&self) -> BTreeSet<usize> {
        let mut protected = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut cursor = self.latest_active_snapshot_id;
        while let Some(id) = cursor
            && visited.insert(id)
        {
            match self.find_by_snapshot_id(id) {
                Some(e) if e.lifecycle == SlotLifecycleState::Active => {
                    protected.insert(e.meta.slot_index);
                    cursor = e.meta.parent_snapshot_id;
                }
                _ => break,
            }
        }
        protected
    }

    pub fn select_target_slot(
        &self,
        incoming_kind: SnapshotKind,
        policy: &AutosaveRingPolicy,
    ) -> Result<usize, AutosaveRingError> {
        use SlotLifecycleState as S;
        if let Some(idx) = (0..self.capacity)
            .map(|o| (self.write_cursor + o) % self.capacity)
            .find(|&i| {
                self.slots[i]
                    .as_ref()
                    .is_none_or(|e| matches!(e.lifecycle, S::Empty | S::Evicted | S::Corrupted))
            })
        {
            return Ok(idx);
        }
        self.pick_eviction_victim(incoming_kind, policy.min_retained_baselines, false)
            .map(|(slot, _)| slot)
            .ok_or(AutosaveRingError::NoEvictableSlot(self.capacity))
    }

    pub fn enforce_disk_quota(
        &mut self,
        incoming_bytes: u64,
        incoming_kind: SnapshotKind,
        policy: &AutosaveRingPolicy,
    ) -> Result<usize, AutosaveRingError> {
        if incoming_bytes > policy.max_single_write_bytes {
            return Err(AutosaveRingError::QuotaExceeded(
                incoming_bytes,
                policy.max_single_write_bytes,
                true,
            ));
        }
        let mut evicted = 0usize;
        while self.total_disk_bytes().saturating_add(incoming_bytes) > policy.max_ring_disk_bytes {
            let Some((slot, vid)) =
                self.pick_eviction_victim(incoming_kind, policy.min_retained_baselines, true)
            else {
                let avail = policy
                    .max_ring_disk_bytes
                    .saturating_sub(self.total_disk_bytes());
                return Err(AutosaveRingError::QuotaExceeded(
                    incoming_bytes,
                    avail,
                    false,
                ));
            };
            if let Some(e) = &mut self.slots[slot] {
                let is_base = e.meta.kind == SnapshotKind::BaselineFull;
                e.lifecycle = SlotLifecycleState::Evicted;
                evicted += 1;
                if is_base {
                    self.mark_children_superseded(vid, 0);
                }
            }
        }
        Ok(evicted)
    }

    pub fn install_committed_slot(
        &mut self,
        entry: RingSlotEntry,
    ) -> Result<Option<u64>, AutosaveRingError> {
        let slot = entry.meta.slot_index;
        if slot >= self.capacity {
            return Err(AutosaveRingError::SlotOutOfBounds(slot, self.capacity));
        }
        let replaced = self.slots[slot].as_ref().map(|o| {
            (
                o.meta.snapshot_id,
                o.meta.kind == SnapshotKind::BaselineFull,
            )
        });
        let (new_id, is_base) = (
            entry.meta.snapshot_id,
            entry.meta.kind == SnapshotKind::BaselineFull,
        );
        self.slots[slot] = Some(entry);
        self.write_cursor = (slot + 1) % self.capacity;
        self.latest_active_snapshot_id = Some(new_id);
        if is_base {
            self.latest_active_baseline_id = Some(new_id);
        }
        if let Some((old_id, true)) = replaced {
            self.mark_children_superseded(old_id, new_id);
        }
        Ok(replaced.map(|(id, _)| id))
    }

    pub fn mark_slot_corrupted(&mut self, slot_index: usize) -> Result<(), AutosaveRingError> {
        if slot_index >= self.capacity {
            return Err(AutosaveRingError::SlotOutOfBounds(
                slot_index,
                self.capacity,
            ));
        }
        if let Some(e) = &mut self.slots[slot_index] {
            e.lifecycle = SlotLifecycleState::Corrupted;
        }
        Ok(())
    }

    pub fn resolve_snapshot_chain(
        &self,
        target_snapshot_id: u64,
    ) -> Result<Vec<RingSlotEntry>, AutosaveRingError> {
        let by_id: BTreeMap<u64, &RingSlotEntry> =
            self.entries().map(|e| (e.meta.snapshot_id, e)).collect();
        verify_and_collect_chain(target_snapshot_id, &by_id)
    }

    fn pick_eviction_victim(
        &self,
        incoming_kind: SnapshotKind,
        min_baselines: usize,
        enforce_min: bool,
    ) -> Option<(usize, u64)> {
        use SlotLifecycleState as S;
        let prot = self.active_chain_slot_indices();
        let active_base = self.latest_active_baseline_id;
        let cur_bases = self.active_baseline_count();
        let is_delta = incoming_kind == SnapshotKind::DeltaPatch;
        self.entries()
            .filter(|e| matches!(e.lifecycle, S::Active | S::Superseded))
            .filter(|e| {
                let in_chain = prot.contains(&e.meta.slot_index);
                let is_base = Some(e.meta.snapshot_id) == active_base;
                if is_delta && (in_chain || is_base) {
                    return false;
                }
                !(enforce_min
                    && is_delta
                    && e.meta.kind == SnapshotKind::BaselineFull
                    && cur_bases <= min_baselines)
            })
            .min_by_key(|e| {
                (
                    prot.contains(&e.meta.slot_index),
                    Some(e.meta.snapshot_id) == active_base,
                    e.created_at_ms,
                    e.meta.snapshot_id,
                )
            })
            .map(|e| (e.meta.slot_index, e.meta.snapshot_id))
    }

    fn mark_children_superseded(&mut self, evicted_baseline_id: u64, skip_id: u64) {
        for other in self.slots.iter_mut().flatten() {
            if other.meta.baseline_snapshot_id == evicted_baseline_id
                && other.meta.snapshot_id != skip_id
                && other.lifecycle == SlotLifecycleState::Active
            {
                other.lifecycle = SlotLifecycleState::Superseded;
            }
        }
    }
}

fn chain_err(id: u64, d: impl Into<String>) -> AutosaveRingError {
    AutosaveRingError::ChainIntegrityViolation(id, d.into())
}

fn verify_and_collect_chain(
    target_id: u64,
    by_id: &BTreeMap<u64, &RingSlotEntry>,
) -> Result<Vec<RingSlotEntry>, AutosaveRingError> {
    let mut chain = Vec::new();
    let mut visited = BTreeSet::new();
    let mut cursor = Some(target_id);
    while let Some(id) = cursor {
        if !visited.insert(id) {
            return Err(chain_err(target_id, "增量链存在循环引用"));
        }
        let Some(&entry) = by_id.get(&id) else {
            return Err(chain_err(target_id, format!("缺失上游祖先快照 {}", id)));
        };
        chain.push(entry.clone());
        if entry.meta.kind == SnapshotKind::BaselineFull {
            break;
        }
        cursor = entry.meta.parent_snapshot_id;
    }
    chain.reverse();
    let root_id = match chain.first() {
        Some(f) if f.meta.kind == SnapshotKind::BaselineFull => f.meta.snapshot_id,
        _ => return Err(chain_err(target_id, "未能回溯至有效基线快照")),
    };
    let mut prev = None;
    for (depth, node) in chain.iter().enumerate() {
        if node.meta.baseline_snapshot_id != root_id || node.meta.chain_depth as usize != depth {
            return Err(chain_err(node.meta.snapshot_id, "基线归属或链深不连续"));
        }
        let d = digest_meta(prev, &node.meta, node.payload_checksum);
        if d != node.chain_digest {
            return Err(chain_err(
                node.meta.snapshot_id,
                format!(
                    "链路摘要断裂（声明 {:#018x}，重算 {:#018x}）",
                    node.chain_digest, d
                ),
            ));
        }
        prev = Some(d);
    }
    Ok(chain)
}

pub struct ThrottleEvaluator;

impl ThrottleEvaluator {
    pub fn evaluate(
        p: &AutosaveRingPolicy,
        ring: &AutosaveSnapshotRing,
        tr: &ProjectDirtyTracker,
        ctx: &RuntimeThrottleContext,
    ) -> ThrottleDecision {
        use DeferralUrgency as Du;
        use TransportActivityState as Tas;
        if !tr.is_dirty() && !ctx.manual_checkpoint_requested {
            return ThrottleDecision::SkipClean;
        }
        let now = ctx.now_ms;
        let el = tr.deferral_elapsed_ms(now);
        let since = now.saturating_sub(tr.last_autosave_ms);
        let d = |r: &str, retry: u64, urgency: Du| ThrottleDecision::DeferUntil {
            reason: r.to_string(),
            earliest_retry_ms: retry,
            deferral_elapsed_ms: el,
            urgency,
        };
        let trigger_reason = if ctx.manual_checkpoint_requested {
            SnapshotTriggerReason::ManualCheckpointRequest
        } else if tr.pending_edit_count >= p.edit_count_threshold
            || tr.pending_weighted_edits >= p.edit_count_threshold
        {
            SnapshotTriggerReason::EditCountReached
        } else if since >= p.interval_ms {
            SnapshotTriggerReason::IntervalElapsed
        } else if el >= p.max_deferral_ms {
            SnapshotTriggerReason::PostDeferralFlush
        } else {
            return d(
                "尚未达到定时或编辑计数触发阈值",
                tr.last_autosave_ms.saturating_add(p.interval_ms),
                Du::Low,
            );
        };
        let cool = now.saturating_add(p.post_transport_cooldown_ms);
        let gest = now.saturating_add(p.min_idle_after_gesture_ms);
        match ctx.transport_state {
            Tas::Recording | Tas::LivePerformance => {
                let msg = if ctx.transport_state == Tas::Recording {
                    "正在录音，严格禁止磁盘写盘以避免音频掉帧"
                } else {
                    "处于实时演出模式，严格禁止磁盘写盘以避免音频掉帧"
                };
                let urg = if el >= p.max_deferral_ms {
                    Du::CriticalAudioProtected
                } else {
                    Du::High
                };
                return d(msg, cool, urg);
            }
            Tas::BouncingExport => {
                return d("正在执行离线并轨导出，延后自动保存", cool, Du::Medium);
            }
            Tas::ActiveGestureDrag => {
                return d("正在执行高频拖拽绘制，等待手势静默窗口", gest, Du::Medium);
            }
            Tas::Stopped | Tas::Playing => {}
        }
        if !ctx.manual_checkpoint_requested {
            if let Some(t) = ctx.last_realtime_exit_ms {
                let end = t.saturating_add(p.post_transport_cooldown_ms);
                if now < end {
                    return d("录音或演出刚结束，处于冷却保护窗口", end, Du::Medium);
                }
            }
            if let Some(t) = ctx.last_gesture_end_ms {
                let end = t.saturating_add(p.min_idle_after_gesture_ms);
                if now < end {
                    return d("手势刚结束，等待静默防抖窗口", end, Du::Low);
                }
            }
            if ctx.transport_state == Tas::Playing {
                let over = el >= p.max_deferral_ms;
                if !over || !p.allow_playing_flush_after_max_deferral {
                    let urg = if over { Du::High } else { Du::Medium };
                    return d(
                        "工程正在回放，优先延后写盘",
                        now.saturating_add(p.min_write_spacing_ms),
                        urg,
                    );
                }
            }
            let (extra, msg, urg) = match ctx.disk_pressure {
                DiskPressureLevel::Normal => (0, "距离上次写盘过短，触发最小间距节流", Du::Low),
                DiskPressureLevel::Elevated => (
                    p.disk_pressure_backoff_ms,
                    "磁盘压力升高，自动延长退避周期",
                    Du::Medium,
                ),
                DiskPressureLevel::Critical => (
                    p.disk_pressure_backoff_ms.saturating_mul(3),
                    "磁盘处于高危压力状态，触发临界退避",
                    Du::High,
                ),
            };
            let req = p.min_write_spacing_ms.saturating_add(extra);
            if since < req {
                return d(msg, tr.last_autosave_ms.saturating_add(req), urg);
            }
        }
        let est = tr.pending_estimated_bytes.max(1024);
        let (snapshot_kind, baseline_promotion) =
            ring.determine_next_snapshot_kind(p, est, tr.force_baseline_next);
        let projected = match snapshot_kind {
            SnapshotKind::BaselineFull => ring
                .latest_active_baseline()
                .map_or(est.saturating_mul(2), |b| {
                    b.meta.payload_bytes.saturating_add(est)
                }),
            SnapshotKind::DeltaPatch => est,
        };
        if projected > p.max_single_write_bytes {
            return ThrottleDecision::BlockQuotaExceeded {
                required_bytes: projected,
                available_bytes: p.max_single_write_bytes,
            };
        }
        let bw = (p.io_throttle_bandwidth_kbps.saturating_mul(1024) / 1_000).max(1);
        let estimated_io_budget_ms = projected
            .saturating_add(bw.saturating_sub(1))
            .saturating_div(bw)
            .max(1);
        ThrottleDecision::AllowImmediate {
            snapshot_kind,
            trigger_reason,
            baseline_promotion,
            estimated_io_budget_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainProjectState {
    pub project_revision: u64,
    pub last_saved_at_ms: u64,
    pub is_readable_and_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredRingArtifact {
    pub entry: RingSlotEntry,
    pub observed_payload_checksum: Option<u64>,
    pub file_readable: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCandidateAssessment {
    pub snapshot_id: u64,
    pub project_revision: u64,
    pub kind: SnapshotKind,
    pub checksum_ok: bool,
    pub chain_complete: bool,
    pub newer_than_main_project: bool,
    pub within_max_age: bool,
    pub health_score: u32,
    pub health_grade: CandidateHealthGrade,
    pub replay_chain_ids: Vec<u64>,
    pub diagnostic_reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryReplayStep {
    pub step_order: usize,
    pub snapshot_id: u64,
    pub file_name: String,
    pub required_checksum: u64,
    pub required_chain_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryArbitrationReport {
    pub decision: RecoveryDecisionKind,
    pub selected_snapshot_id: Option<u64>,
    pub selected_revision: Option<u64>,
    pub dropped_corrupted_snapshot_ids: Vec<u64>,
    pub estimated_lost_edits: u32,
    pub replay_steps: Vec<RecoveryReplayStep>,
    pub assessments: Vec<RecoveryCandidateAssessment>,
    pub orphan_cleanup: OrphanCleanupPlan,
    pub summary: String,
}

pub struct CrashRecoveryArbiter;

impl CrashRecoveryArbiter {
    pub fn arbitrate(
        policy: &AutosaveRingPolicy,
        main: &MainProjectState,
        artifacts: &[DiscoveredRingArtifact],
        discovered_temp_files: &BTreeMap<String, u64>,
        now_ms: u64,
    ) -> Result<RecoveryArbitrationReport, AutosaveRingError> {
        use RecoveryDecisionKind as Rdk;
        if artifacts.is_empty() && !main.is_readable_and_valid {
            return Err(AutosaveRingError::EmptyRecoveryScan);
        }
        let orphan_cleanup = AtomicCommitJournal::new().plan_orphan_cleanup(discovered_temp_files);
        let by_id: BTreeMap<u64, &DiscoveredRingArtifact> = artifacts
            .iter()
            .map(|a| (a.entry.meta.snapshot_id, a))
            .collect();
        let healthy: BTreeMap<u64, &RingSlotEntry> = artifacts
            .iter()
            .filter(|a| Self::artifact_self_ok(a))
            .map(|a| (a.entry.meta.snapshot_id, &a.entry))
            .collect();
        let latest_obs = artifacts
            .iter()
            .max_by_key(|a| {
                (
                    a.entry.meta.project_revision,
                    a.entry.created_at_ms,
                    a.entry.meta.snapshot_id,
                )
            })
            .map(|a| a.entry.meta.snapshot_id);
        let mut assessments: Vec<_> = artifacts
            .iter()
            .map(|a| Self::assess_candidate(policy, main, a, &healthy, now_ms))
            .collect();
        let corrupted_ids: Vec<u64> = assessments
            .iter()
            .filter(|c| !c.checksum_ok || !c.chain_complete)
            .map(|c| c.snapshot_id)
            .collect();
        assessments.sort_by_key(|a| {
            let ok = a.health_grade != CandidateHealthGrade::CorruptedUnusable && a.within_max_age;
            Reverse((ok, a.project_revision, a.health_score, a.snapshot_id))
        });
        let best_opt = assessments
            .iter()
            .find(|c| c.checksum_ok && c.chain_complete)
            .cloned();
        let mut report = RecoveryArbitrationReport {
            decision: Rdk::ManualInterventionRequired,
            selected_snapshot_id: None,
            selected_revision: None,
            dropped_corrupted_snapshot_ids: corrupted_ids,
            estimated_lost_edits: 0,
            replay_steps: Vec::new(),
            assessments,
            orphan_cleanup,
            summary: String::new(),
        };
        match best_opt {
            None if main.is_readable_and_valid => {
                report.decision = Rdk::PreferMainProjectNewer;
                report.selected_revision = Some(main.project_revision);
                report.summary = "自动保存候选均不可用，回退至可读主工程".to_string();
            }
            None => {
                report.estimated_lost_edits = Self::sum_lost_edits(artifacts, 0);
                report.summary = "主工程与全部自动保存候选均已损坏，需要人工修复".to_string();
            }
            Some(best)
                if policy.compare_against_main_project_mtime
                    && main.is_readable_and_valid
                    && !best.newer_than_main_project =>
            {
                report.decision = Rdk::PreferMainProjectNewer;
                report.selected_revision = Some(main.project_revision);
                report.summary = format!(
                    "主工程（修订 {}）新于自动保存（修订 {}），直接加载主工程",
                    main.project_revision, best.project_revision
                );
            }
            Some(best) => {
                let intact = Some(best.snapshot_id) == latest_obs;
                if !intact && !policy.allow_partial_chain_rollback {
                    report.estimated_lost_edits = Self::sum_lost_edits(artifacts, 0);
                    report.summary = "最新链路损坏且禁止降级回退".to_string();
                } else {
                    report.selected_snapshot_id = Some(best.snapshot_id);
                    report.selected_revision = Some(best.project_revision);
                    let lost = if intact {
                        0
                    } else {
                        Self::sum_lost_edits(artifacts, best.project_revision)
                    };
                    report.estimated_lost_edits = lost;
                    report.replay_steps = best
                        .replay_chain_ids
                        .iter()
                        .enumerate()
                        .filter_map(|(i, id)| {
                            by_id.get(id).map(|a| RecoveryReplayStep {
                                step_order: i + 1,
                                snapshot_id: a.entry.meta.snapshot_id,
                                file_name: a.entry.file_name.clone(),
                                required_checksum: a.entry.payload_checksum,
                                required_chain_digest: a.entry.chain_digest,
                            })
                        })
                        .collect();
                    let sid = best.snapshot_id;
                    (report.decision, report.summary) = if intact {
                        (
                            Rdk::RestoreLatestComplete,
                            format!("最新快照 {sid} 完全健康，可执行完整恢复"),
                        )
                    } else if best.kind == SnapshotKind::BaselineFull {
                        (
                            Rdk::FallbackToBaselineOnly,
                            format!("增量链受损，降级回退至基线快照 {sid}，预计回退 {lost} 次编辑"),
                        )
                    } else {
                        (
                            Rdk::FallbackToHealthyAncestor,
                            format!(
                                "增量节点受损，降级回退至健康祖先 {sid}，预计回退 {lost} 次编辑"
                            ),
                        )
                    };
                }
            }
        }
        Ok(report)
    }

    fn artifact_self_ok(art: &DiscoveredRingArtifact) -> bool {
        art.file_readable
            && !art.truncated
            && art.entry.lifecycle != SlotLifecycleState::Corrupted
            && art.observed_payload_checksum == Some(art.entry.payload_checksum)
    }

    fn assess_candidate(
        policy: &AutosaveRingPolicy,
        main: &MainProjectState,
        art: &DiscoveredRingArtifact,
        healthy: &BTreeMap<u64, &RingSlotEntry>,
        now_ms: u64,
    ) -> RecoveryCandidateAssessment {
        let e = &art.entry;
        let mut reasons = Vec::new();
        let self_ok = Self::artifact_self_ok(art);
        let (chain_complete, replay_chain_ids) = if !self_ok {
            reasons.push("快照文件不可读、被截断或载荷校验和失败".to_string());
            (false, Vec::new())
        } else {
            match verify_and_collect_chain(e.meta.snapshot_id, healthy) {
                Ok(c) => (true, c.into_iter().map(|x| x.meta.snapshot_id).collect()),
                Err(err) => {
                    reasons.push(err.to_string());
                    (false, Vec::new())
                }
            }
        };
        let within_max_age = now_ms.saturating_sub(e.created_at_ms) <= policy.max_recovery_age_ms;
        if !within_max_age {
            reasons.push("超出最大恢复有效期".to_string());
        }
        let newer = (e.meta.project_revision, e.created_at_ms)
            > (main.project_revision, main.last_saved_at_ms);
        let (health_score, health_grade) = if !self_ok || !chain_complete {
            (0, CandidateHealthGrade::CorruptedUnusable)
        } else if !within_max_age {
            (180, CandidateHealthGrade::Stale)
        } else {
            let s = MAX_HEALTH_SCORE
                .saturating_sub(if newer { 30 } else { 150 })
                .saturating_sub(e.meta.chain_depth.saturating_mul(12));
            let g = if s >= 900 {
                CandidateHealthGrade::Optimal
            } else {
                CandidateHealthGrade::Healthy
            };
            (s, g)
        };
        RecoveryCandidateAssessment {
            snapshot_id: e.meta.snapshot_id,
            project_revision: e.meta.project_revision,
            kind: e.meta.kind,
            checksum_ok: self_ok,
            chain_complete,
            newer_than_main_project: newer,
            within_max_age,
            health_score,
            health_grade,
            replay_chain_ids,
            diagnostic_reasons: reasons,
        }
    }

    fn sum_lost_edits(artifacts: &[DiscoveredRingArtifact], floor_rev: u64) -> u32 {
        artifacts
            .iter()
            .filter(|a| a.entry.meta.project_revision > floor_rev)
            .map(|a| a.entry.meta.edit_count_covered)
            .fold(0u32, u32::saturating_add)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveTelemetrySnapshot {
    pub active_slots: usize,
    pub active_baselines: usize,
    pub current_delta_chain_depth: u32,
    pub total_disk_bytes: u64,
    pub committed_transactions: u64,
    pub aborted_transactions: u64,
    pub deferred_polls: u64,
    pub realtime_protected_deferrals: u64,
    pub quota_eviction_events: u64,
}

#[derive(Debug, Clone)]
pub struct AutosaveRingController {
    pub policy: AutosaveRingPolicy,
    pub ring: AutosaveSnapshotRing,
    pub tracker: ProjectDirtyTracker,
    pub journal: AtomicCommitJournal,
    pub transport_state: TransportActivityState,
    pub disk_pressure: DiskPressureLevel,
    pub last_realtime_exit_ms: Option<u64>,
    pub last_gesture_end_ms: Option<u64>,
    pub deferred_polls: u64,
    pub realtime_protected_deferrals: u64,
    pub quota_eviction_events: u64,
}

impl AutosaveRingController {
    pub fn new(
        policy: AutosaveRingPolicy,
        initial_revision: u64,
        now_ms: u64,
    ) -> Result<Self, AutosaveRingError> {
        policy.validate()?;
        let ring = AutosaveSnapshotRing::new(policy.ring_slot_capacity)?;
        Ok(Self {
            policy,
            ring,
            tracker: ProjectDirtyTracker::new(initial_revision, now_ms),
            journal: AtomicCommitJournal::new(),
            transport_state: TransportActivityState::Stopped,
            disk_pressure: DiskPressureLevel::Normal,
            last_realtime_exit_ms: None,
            last_gesture_end_ms: None,
            deferred_polls: 0,
            realtime_protected_deferrals: 0,
            quota_eviction_events: 0,
        })
    }

    pub fn update_transport_state(&mut self, next: TransportActivityState, now_ms: u64) {
        if self.transport_state.is_realtime_critical() && !next.is_realtime_critical() {
            self.last_realtime_exit_ms = Some(now_ms);
        }
        if self.transport_state == TransportActivityState::ActiveGestureDrag
            && next != TransportActivityState::ActiveGestureDrag
        {
            self.last_gesture_end_ms = Some(now_ms);
        }
        self.transport_state = next;
    }

    pub fn poll_autosave_decision(
        &mut self,
        now_ms: u64,
        manual_checkpoint_requested: bool,
    ) -> ThrottleDecision {
        let ctx = RuntimeThrottleContext {
            now_ms,
            transport_state: self.transport_state,
            last_realtime_exit_ms: self.last_realtime_exit_ms,
            last_gesture_end_ms: self.last_gesture_end_ms,
            disk_pressure: self.disk_pressure,
            manual_checkpoint_requested,
        };
        let dec = ThrottleEvaluator::evaluate(&self.policy, &self.ring, &self.tracker, &ctx);
        if let ThrottleDecision::DeferUntil { urgency, .. } = &dec {
            self.deferred_polls = self.deferred_polls.saturating_add(1);
            if *urgency == DeferralUrgency::CriticalAudioProtected
                || self.transport_state.is_realtime_critical()
            {
                self.realtime_protected_deferrals =
                    self.realtime_protected_deferrals.saturating_add(1);
            }
        }
        dec
    }

    pub fn execute_atomic_autosave(
        &mut self,
        payload: &[u8],
        readback_payload: &[u8],
        now_ms: u64,
        manual_checkpoint_requested: bool,
    ) -> Result<RingSlotEntry, AutosaveRingError> {
        let len = payload.len() as u64;
        let kind = match self.poll_autosave_decision(now_ms, manual_checkpoint_requested) {
            ThrottleDecision::AllowImmediate { snapshot_kind, .. } => snapshot_kind,
            ThrottleDecision::BlockQuotaExceeded {
                required_bytes: r,
                available_bytes: a,
            } => {
                return Err(AutosaveRingError::QuotaExceeded(r, a, true));
            }
            _ => {
                self.ring
                    .determine_next_snapshot_kind(
                        &self.policy,
                        len,
                        self.tracker.force_baseline_next,
                    )
                    .0
            }
        };
        if self.ring.enforce_disk_quota(len, kind, &self.policy)? > 0 {
            self.quota_eviction_events = self.quota_eviction_events.saturating_add(1);
        }
        let slot_index = self.ring.select_target_slot(kind, &self.policy)?;
        let snapshot_id = self.ring.allocate_snapshot_id();
        let (baseline_snapshot_id, parent_snapshot_id, chain_depth, parent_digest) = match kind {
            SnapshotKind::BaselineFull => (snapshot_id, None, 0, None),
            SnapshotKind::DeltaPatch => {
                let Some(p) = self.ring.latest_active_entry() else {
                    return Err(chain_err(snapshot_id, "缺少活跃基线全量快照"));
                };
                (
                    p.meta.baseline_snapshot_id,
                    Some(p.meta.snapshot_id),
                    p.meta.chain_depth.saturating_add(1),
                    Some(p.chain_digest),
                )
            }
        };
        let meta = SnapshotMeta {
            slot_index,
            snapshot_id,
            project_revision: self.tracker.current_revision,
            kind,
            baseline_snapshot_id,
            parent_snapshot_id,
            chain_depth,
            payload_bytes: len,
            edit_count_covered: self.tracker.pending_edit_count.max(1),
        };
        let tx_id = self
            .journal
            .begin_transaction(&self.policy.project_slug, meta)?
            .transaction_id;
        if let Err(err) =
            self.journal
                .write_and_verify_staged(tx_id, payload, readback_payload, parent_digest)
        {
            let _ = self.journal.abort_transaction(tx_id);
            return Err(err);
        }
        self.journal.mark_fsynced(tx_id)?;
        let committed = self.journal.complete_atomic_rename(tx_id, now_ms)?;
        self.ring.install_committed_slot(committed.clone())?;
        self.tracker
            .mark_autosave_committed(committed.meta.project_revision, now_ms);
        Ok(committed)
    }

    pub fn build_telemetry_snapshot(&self) -> AutosaveTelemetrySnapshot {
        AutosaveTelemetrySnapshot {
            active_slots: self.ring.active_slot_count(),
            active_baselines: self.ring.active_baseline_count(),
            current_delta_chain_depth: self.ring.current_delta_chain_depth(),
            total_disk_bytes: self.ring.total_disk_bytes(),
            committed_transactions: self.journal.committed_count,
            aborted_transactions: self.journal.aborted_count,
            deferred_polls: self.deferred_polls,
            realtime_protected_deferrals: self.realtime_protected_deferrals,
            quota_eviction_events: self.quota_eviction_events,
        }
    }

    pub fn simulate_crash_recovery(
        &self,
        main_project: &MainProjectState,
        corrupted: &BTreeSet<usize>,
        truncated: &BTreeSet<usize>,
        unreadable: &BTreeSet<usize>,
        temps: &BTreeMap<String, u64>,
        now_ms: u64,
    ) -> Result<RecoveryArbitrationReport, AutosaveRingError> {
        use SlotLifecycleState as S;
        let arts: Vec<_> = self
            .ring
            .entries()
            .filter(|e| !matches!(e.lifecycle, S::Empty | S::Evicted))
            .map(|e| {
                let s = e.meta.slot_index;
                let ok = !unreadable.contains(&s);
                let obs = if corrupted.contains(&s) {
                    Some(e.payload_checksum ^ 0x00ff_00ff_00ff_00ff)
                } else {
                    ok.then_some(e.payload_checksum)
                };
                DiscoveredRingArtifact {
                    entry: e.clone(),
                    observed_payload_checksum: obs,
                    file_readable: ok,
                    truncated: truncated.contains(&s),
                }
            })
            .collect();
        CrashRecoveryArbiter::arbitrate(&self.policy, main_project, &arts, temps, now_ms)
    }
}
