use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    Periodic,
    PreOperation,
    CrashRecovery,
    ManualCheckpoint,
}

impl SnapshotKind {
    pub fn bypasses_debounce(self) -> bool {
        matches!(self, Self::CrashRecovery | Self::ManualCheckpoint)
    }

    pub fn protection_rank(self) -> u8 {
        match self {
            Self::Periodic => 0,
            Self::PreOperation => 1,
            Self::CrashRecovery => 2,
            Self::ManualCheckpoint => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotIntegrity {
    Pending,
    Verified,
    Corrupt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionReason {
    CorruptPurge,
    StaleTtl,
    RingSlotOverflow,
    QuotaPressure,
    DiskHeadroomPressure,
    HighWatermarkCompaction,
    EmergencyPinnedEviction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    DebounceInterval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetentionWarning {
    HighWatermarkReached { utilization_bps: u16 },
    LowDiskHeadroom { free_disk_bytes: u64 },
    EmergencyPinnedEvicted { slot_id: u64 },
    CorruptSnapshotsPresent { count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveSpecError {
    InvalidPolicy(String),
    InvalidRequest(String),
    SnapshotTooLarge {
        size_bytes: u64,
        max_snapshot_bytes: u64,
    },
    QuotaExceeded {
        required_bytes: u64,
        available_bytes: u64,
    },
    DiskSpaceExhausted {
        projected_free_bytes: u64,
        min_free_disk_bytes: u64,
    },
    PinnedLimitReached {
        current: usize,
        limit: usize,
    },
    NonMonotonicTimestamp {
        previous_ms: u64,
        incoming_ms: u64,
    },
    SnapshotNotFound(u64),
    SnapshotCorrupt(u64),
    ChecksumMismatch {
        slot_id: u64,
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for AutosaveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "自动保存配额策略无效：{msg}"),
            Self::InvalidRequest(msg) => write!(f, "自动保存快照请求无效：{msg}"),
            Self::SnapshotTooLarge {
                size_bytes,
                max_snapshot_bytes,
            } => write!(
                f,
                "单个快照大小 {size_bytes} 字节超过上限 {max_snapshot_bytes} 字节"
            ),
            Self::QuotaExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "自动保存磁盘配额不足：需要 {required_bytes} 字节，可用 {available_bytes} 字节"
            ),
            Self::DiskSpaceExhausted {
                projected_free_bytes,
                min_free_disk_bytes,
            } => write!(
                f,
                "磁盘剩余空间低于安全下限：预计剩余 {projected_free_bytes} 字节，下限 {min_free_disk_bytes} 字节"
            ),
            Self::PinnedLimitReached { current, limit } => {
                write!(f, "已固定快照数量达到上限：{current}/{limit}")
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                incoming_ms,
            } => write!(
                f,
                "快照时间戳非单调递增：上次 {previous_ms} 毫秒，本次 {incoming_ms} 毫秒"
            ),
            Self::SnapshotNotFound(slot_id) => write!(f, "未找到自动保存槽位：{slot_id}"),
            Self::SnapshotCorrupt(slot_id) => write!(f, "自动保存槽位已损坏：{slot_id}"),
            Self::ChecksumMismatch {
                slot_id,
                expected,
                actual,
            } => write!(
                f,
                "槽位 {slot_id} 校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
            ),
        }
    }
}

impl std::error::Error for AutosaveSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveQuotaPolicy {
    pub project_id: String,
    pub max_ring_slots: usize,
    pub max_total_bytes: u64,
    pub min_free_disk_bytes: u64,
    pub min_save_interval_ms: u64,
    pub pinned_quota_limit: usize,
    pub max_snapshot_bytes: u64,
    pub min_retained_recent: usize,
    pub stale_ttl_ms: u64,
    pub high_watermark_bps: u16,
    pub low_watermark_bps: u16,
    pub allow_evict_oldest_pinned_on_emergency: bool,
}

impl AutosaveQuotaPolicy {
    pub fn default_for_project(project_id: impl Into<String>) -> Self {
        Self {
            project_id: project_id.into(),
            max_ring_slots: 32,
            max_total_bytes: 512 * 1024 * 1024,
            min_free_disk_bytes: 128 * 1024 * 1024,
            min_save_interval_ms: 30_000,
            pinned_quota_limit: 8,
            max_snapshot_bytes: 128 * 1024 * 1024,
            min_retained_recent: 2,
            stale_ttl_ms: 0,
            high_watermark_bps: 8_500,
            low_watermark_bps: 6_500,
            allow_evict_oldest_pinned_on_emergency: false,
        }
    }

    pub fn validate(&self) -> Result<(), AutosaveSpecError> {
        if self.project_id.trim().is_empty() {
            return Err(AutosaveSpecError::InvalidPolicy(
                "工程标识不能为空".to_owned(),
            ));
        }
        if self.max_ring_slots == 0 || self.max_ring_slots > 10_000 {
            return Err(AutosaveSpecError::InvalidPolicy(
                "环形槽位上限必须在 1 到 10000 之间".to_owned(),
            ));
        }
        if self.max_total_bytes == 0 {
            return Err(AutosaveSpecError::InvalidPolicy(
                "自动保存总配额必须大于 0".to_owned(),
            ));
        }
        if self.max_snapshot_bytes == 0 || self.max_snapshot_bytes > self.max_total_bytes {
            return Err(AutosaveSpecError::InvalidPolicy(
                "单快照上限必须大于 0 且不超过总配额".to_owned(),
            ));
        }
        if self.min_retained_recent > self.max_ring_slots {
            return Err(AutosaveSpecError::InvalidPolicy(
                "最小近期保留数不能超过环形槽位上限".to_owned(),
            ));
        }
        if self.high_watermark_bps == 0 || self.high_watermark_bps > 10_000 {
            return Err(AutosaveSpecError::InvalidPolicy(
                "高水位阈值必须在 1 到 10000 基点之间".to_owned(),
            ));
        }
        if self.low_watermark_bps >= self.high_watermark_bps {
            return Err(AutosaveSpecError::InvalidPolicy(
                "低水位阈值必须小于高水位阈值".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn high_watermark_bytes(&self) -> u64 {
        scale_bps(self.max_total_bytes, self.high_watermark_bps)
    }

    pub fn low_watermark_bytes(&self) -> u64 {
        scale_bps(self.max_total_bytes, self.low_watermark_bps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveSnapshot {
    pub slot_id: u64,
    pub seq: u64,
    pub created_at_ms: u64,
    pub size_bytes: u64,
    pub kind: SnapshotKind,
    pub integrity: SnapshotIntegrity,
    pub pinned: bool,
    pub revision_tag: String,
    pub payload_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRequest {
    pub created_at_ms: u64,
    pub size_bytes: u64,
    pub kind: SnapshotKind,
    pub pinned: bool,
    pub force: bool,
    pub revision_tag: String,
    pub payload_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictedRecord {
    pub audit_seq: u64,
    pub slot_id: u64,
    pub seq: u64,
    pub size_bytes: u64,
    pub reason: EvictionReason,
    pub evicted_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordAccepted {
    pub snapshot: AutosaveSnapshot,
    pub evicted: Vec<EvictedRecord>,
    pub warnings: Vec<RetentionWarning>,
    pub quota: QuotaSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordOutcome {
    Accepted(RecordAccepted),
    Skipped {
        reason: SkipReason,
        next_eligible_at_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaSnapshot {
    pub used_bytes: u64,
    pub max_total_bytes: u64,
    pub utilization_bps: u16,
    pub ring_count: usize,
    pub max_ring_slots: usize,
    pub pinned_count: usize,
    pub pinned_quota_limit: usize,
    pub corrupt_count: usize,
    pub free_disk_bytes: u64,
    pub high_watermark_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionEntry {
    pub slot_id: u64,
    pub size_bytes: u64,
    pub reason: EvictionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionPlan {
    pub entries: Vec<CompactionEntry>,
    pub reclaim_bytes: u64,
    pub projected_used_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct AutosaveRingLedger {
    policy: AutosaveQuotaPolicy,
    slots: BTreeMap<u64, AutosaveSnapshot>,
    pinned_ids: BTreeSet<u64>,
    corrupt_ids: BTreeSet<u64>,
    eviction_log: Vec<EvictedRecord>,
    next_slot_id: u64,
    next_seq: u64,
    next_audit_seq: u64,
    last_saved_at_ms: Option<u64>,
    free_disk_bytes: u64,
    total_bytes: u64,
}

impl AutosaveRingLedger {
    pub fn new(
        policy: AutosaveQuotaPolicy,
        free_disk_bytes: u64,
    ) -> Result<Self, AutosaveSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            slots: BTreeMap::new(),
            pinned_ids: BTreeSet::new(),
            corrupt_ids: BTreeSet::new(),
            eviction_log: Vec::new(),
            next_slot_id: 1,
            next_seq: 1,
            next_audit_seq: 1,
            last_saved_at_ms: None,
            free_disk_bytes,
            total_bytes: 0,
        })
    }

    pub fn policy(&self) -> &AutosaveQuotaPolicy {
        &self.policy
    }

    pub fn update_free_disk_bytes(&mut self, free_disk_bytes: u64) {
        self.free_disk_bytes = free_disk_bytes;
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn snapshot(&self, slot_id: u64) -> Option<&AutosaveSnapshot> {
        self.slots.get(&slot_id)
    }

    pub fn snapshots(&self) -> impl Iterator<Item = &AutosaveSnapshot> {
        self.slots.values()
    }

    pub fn eviction_log(&self) -> &[EvictedRecord] {
        &self.eviction_log
    }

    pub fn should_accept_now(
        &self,
        created_at_ms: u64,
        force: bool,
    ) -> Result<bool, AutosaveSpecError> {
        if let Some(prev) = self.last_saved_at_ms {
            if created_at_ms < prev {
                return Err(AutosaveSpecError::NonMonotonicTimestamp {
                    previous_ms: prev,
                    incoming_ms: created_at_ms,
                });
            }
            if !force && created_at_ms.saturating_sub(prev) < self.policy.min_save_interval_ms {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn record_snapshot(
        &mut self,
        req: SnapshotRequest,
    ) -> Result<RecordOutcome, AutosaveSpecError> {
        if req.size_bytes == 0 {
            return Err(AutosaveSpecError::InvalidRequest(
                "快照大小必须大于 0 字节".to_owned(),
            ));
        }
        if req.revision_tag.trim().is_empty() {
            return Err(AutosaveSpecError::InvalidRequest(
                "快照修订标签不能为空".to_owned(),
            ));
        }
        if req.size_bytes > self.policy.max_snapshot_bytes {
            return Err(AutosaveSpecError::SnapshotTooLarge {
                size_bytes: req.size_bytes,
                max_snapshot_bytes: self.policy.max_snapshot_bytes,
            });
        }
        if let Some(prev) = self.last_saved_at_ms {
            if req.created_at_ms < prev {
                return Err(AutosaveSpecError::NonMonotonicTimestamp {
                    previous_ms: prev,
                    incoming_ms: req.created_at_ms,
                });
            }
            let bypass = req.force || req.kind.bypasses_debounce();
            let elapsed = req.created_at_ms.saturating_sub(prev);
            if !bypass && elapsed < self.policy.min_save_interval_ms {
                return Ok(RecordOutcome::Skipped {
                    reason: SkipReason::DebounceInterval,
                    next_eligible_at_ms: prev.saturating_add(self.policy.min_save_interval_ms),
                });
            }
        }

        let plan = self.build_write_eviction_plan(&req)?;
        let mut evicted = Vec::with_capacity(plan.len());
        let mut warnings = Vec::new();
        for (slot_id, reason) in plan {
            if let Some(rec) = self.evict_internal(slot_id, reason, req.created_at_ms) {
                if reason == EvictionReason::EmergencyPinnedEviction {
                    warnings.push(RetentionWarning::EmergencyPinnedEvicted { slot_id });
                }
                evicted.push(rec);
            }
        }

        let slot_id = self.next_slot_id;
        let seq = self.next_seq;
        self.next_slot_id = self.next_slot_id.saturating_add(1);
        self.next_seq = self.next_seq.saturating_add(1);

        let snap = AutosaveSnapshot {
            slot_id,
            seq,
            created_at_ms: req.created_at_ms,
            size_bytes: req.size_bytes,
            kind: req.kind,
            integrity: SnapshotIntegrity::Pending,
            pinned: req.pinned,
            revision_tag: req.revision_tag,
            payload_checksum: req.payload_checksum,
        };

        self.total_bytes = self.total_bytes.saturating_add(snap.size_bytes);
        self.free_disk_bytes = self.free_disk_bytes.saturating_sub(snap.size_bytes);
        self.last_saved_at_ms = Some(snap.created_at_ms);
        if snap.pinned {
            self.pinned_ids.insert(slot_id);
        }
        self.slots.insert(slot_id, snap.clone());

        let quota = self.quota_snapshot();
        if quota.high_watermark_active {
            warnings.push(RetentionWarning::HighWatermarkReached {
                utilization_bps: quota.utilization_bps,
            });
        }
        if self.free_disk_bytes < self.policy.min_free_disk_bytes.saturating_mul(2) {
            warnings.push(RetentionWarning::LowDiskHeadroom {
                free_disk_bytes: self.free_disk_bytes,
            });
        }
        if !self.corrupt_ids.is_empty() {
            warnings.push(RetentionWarning::CorruptSnapshotsPresent {
                count: self.corrupt_ids.len(),
            });
        }

        Ok(RecordOutcome::Accepted(RecordAccepted {
            snapshot: snap,
            evicted,
            warnings,
            quota,
        }))
    }

    pub fn mark_verified(
        &mut self,
        slot_id: u64,
        actual_checksum: u64,
    ) -> Result<(), AutosaveSpecError> {
        let snap = self
            .slots
            .get_mut(&slot_id)
            .ok_or(AutosaveSpecError::SnapshotNotFound(slot_id))?;
        if snap.payload_checksum != actual_checksum {
            snap.integrity = SnapshotIntegrity::Corrupt;
            self.corrupt_ids.insert(slot_id);
            return Err(AutosaveSpecError::ChecksumMismatch {
                slot_id,
                expected: snap.payload_checksum,
                actual: actual_checksum,
            });
        }
        snap.integrity = SnapshotIntegrity::Verified;
        self.corrupt_ids.remove(&slot_id);
        Ok(())
    }

    pub fn mark_corrupt(&mut self, slot_id: u64) -> Result<(), AutosaveSpecError> {
        let snap = self
            .slots
            .get_mut(&slot_id)
            .ok_or(AutosaveSpecError::SnapshotNotFound(slot_id))?;
        snap.integrity = SnapshotIntegrity::Corrupt;
        self.corrupt_ids.insert(slot_id);
        Ok(())
    }

    pub fn pin_snapshot(&mut self, slot_id: u64) -> Result<(), AutosaveSpecError> {
        let snap = self
            .slots
            .get(&slot_id)
            .ok_or(AutosaveSpecError::SnapshotNotFound(slot_id))?;
        if snap.integrity == SnapshotIntegrity::Corrupt {
            return Err(AutosaveSpecError::SnapshotCorrupt(slot_id));
        }
        if snap.pinned {
            return Ok(());
        }
        if self.pinned_ids.len() >= self.policy.pinned_quota_limit {
            return Err(AutosaveSpecError::PinnedLimitReached {
                current: self.pinned_ids.len(),
                limit: self.policy.pinned_quota_limit,
            });
        }
        if let Some(target) = self.slots.get_mut(&slot_id) {
            target.pinned = true;
            self.pinned_ids.insert(slot_id);
        }
        Ok(())
    }

    pub fn unpin_snapshot(&mut self, slot_id: u64) -> Result<(), AutosaveSpecError> {
        let snap = self
            .slots
            .get_mut(&slot_id)
            .ok_or(AutosaveSpecError::SnapshotNotFound(slot_id))?;
        snap.pinned = false;
        self.pinned_ids.remove(&slot_id);
        Ok(())
    }

    pub fn remove_snapshot(&mut self, slot_id: u64) -> Result<AutosaveSnapshot, AutosaveSpecError> {
        let snap = self
            .slots
            .remove(&slot_id)
            .ok_or(AutosaveSpecError::SnapshotNotFound(slot_id))?;
        self.pinned_ids.remove(&slot_id);
        self.corrupt_ids.remove(&slot_id);
        self.total_bytes = self.total_bytes.saturating_sub(snap.size_bytes);
        self.free_disk_bytes = self.free_disk_bytes.saturating_add(snap.size_bytes);
        Ok(snap)
    }

    pub fn plan_compaction(&self, now_ms: u64) -> CompactionPlan {
        let mut selected = BTreeSet::new();
        let mut entries = Vec::new();
        let mut projected_used = self.total_bytes;

        for &slot_id in &self.corrupt_ids {
            if let Some(snap) = self.slots.get(&slot_id)
                && !snap.pinned
                && selected.insert(slot_id)
            {
                entries.push(CompactionEntry {
                    slot_id,
                    size_bytes: snap.size_bytes,
                    reason: EvictionReason::CorruptPurge,
                });
                projected_used = projected_used.saturating_sub(snap.size_bytes);
            }
        }

        let unpinned_ordered = self.ordered_unpinned_ids(&selected);
        let protected_tail = self.policy.min_retained_recent.min(unpinned_ordered.len());
        let evictable_count = unpinned_ordered.len().saturating_sub(protected_tail);

        if self.policy.stale_ttl_ms > 0 {
            for &slot_id in unpinned_ordered.iter().take(evictable_count) {
                if let Some(snap) = self.slots.get(&slot_id)
                    && now_ms.saturating_sub(snap.created_at_ms) >= self.policy.stale_ttl_ms
                    && selected.insert(slot_id)
                {
                    entries.push(CompactionEntry {
                        slot_id,
                        size_bytes: snap.size_bytes,
                        reason: EvictionReason::StaleTtl,
                    });
                    projected_used = projected_used.saturating_sub(snap.size_bytes);
                }
            }
        }

        let high = self.policy.high_watermark_bytes();
        let low = self.policy.low_watermark_bytes();
        if projected_used >= high {
            let candidates = self.ordered_unpinned_ids(&selected);
            let keep = self.policy.min_retained_recent.min(candidates.len());
            let limit = candidates.len().saturating_sub(keep);
            for &slot_id in candidates.iter().take(limit) {
                if projected_used <= low {
                    break;
                }
                if let Some(snap) = self.slots.get(&slot_id)
                    && selected.insert(slot_id)
                {
                    entries.push(CompactionEntry {
                        slot_id,
                        size_bytes: snap.size_bytes,
                        reason: EvictionReason::HighWatermarkCompaction,
                    });
                    projected_used = projected_used.saturating_sub(snap.size_bytes);
                }
            }
        }

        let reclaim_bytes = self.total_bytes.saturating_sub(projected_used);
        CompactionPlan {
            entries,
            reclaim_bytes,
            projected_used_bytes: projected_used,
        }
    }

    pub fn apply_compaction(&mut self, now_ms: u64) -> Vec<EvictedRecord> {
        let plan = self.plan_compaction(now_ms);
        let mut out = Vec::with_capacity(plan.entries.len());
        for entry in plan.entries {
            if let Some(rec) = self.evict_internal(entry.slot_id, entry.reason, now_ms) {
                out.push(rec);
            }
        }
        out
    }

    pub fn latest_recoverable(&self) -> Option<&AutosaveSnapshot> {
        let mut latest_verified: Option<&AutosaveSnapshot> = None;
        let mut latest_pending: Option<&AutosaveSnapshot> = None;
        for snap in self.slots.values() {
            match snap.integrity {
                SnapshotIntegrity::Verified => {
                    if latest_verified.is_none_or(|cur| snap.seq > cur.seq) {
                        latest_verified = Some(snap);
                    }
                }
                SnapshotIntegrity::Pending => {
                    if latest_pending.is_none_or(|cur| snap.seq > cur.seq) {
                        latest_pending = Some(snap);
                    }
                }
                SnapshotIntegrity::Corrupt => {}
            }
        }
        latest_verified.or(latest_pending)
    }

    pub fn quota_snapshot(&self) -> QuotaSnapshot {
        let ring_count = self.slots.len().saturating_sub(self.pinned_ids.len());
        let utilization_bps = compute_bps(self.total_bytes, self.policy.max_total_bytes);
        QuotaSnapshot {
            used_bytes: self.total_bytes,
            max_total_bytes: self.policy.max_total_bytes,
            utilization_bps,
            ring_count,
            max_ring_slots: self.policy.max_ring_slots,
            pinned_count: self.pinned_ids.len(),
            pinned_quota_limit: self.policy.pinned_quota_limit,
            corrupt_count: self.corrupt_ids.len(),
            free_disk_bytes: self.free_disk_bytes,
            high_watermark_active: self.total_bytes >= self.policy.high_watermark_bytes(),
        }
    }

    pub fn deterministic_digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for snap in self.slots.values() {
            hash = fnv_mix(hash, snap.slot_id);
            hash = fnv_mix(hash, snap.seq);
            hash = fnv_mix(hash, snap.created_at_ms);
            hash = fnv_mix(hash, snap.size_bytes);
            hash = fnv_mix(hash, snap.kind.protection_rank() as u64);
            hash = fnv_mix(hash, snap.pinned as u64);
            hash = fnv_mix(hash, snap.payload_checksum);
            for b in snap.revision_tag.as_bytes() {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    fn build_write_eviction_plan(
        &self,
        req: &SnapshotRequest,
    ) -> Result<Vec<(u64, EvictionReason)>, AutosaveSpecError> {
        let mut planned = BTreeSet::new();
        let mut actions = Vec::new();
        let mut projected_used = self.total_bytes;
        let mut projected_free = self.free_disk_bytes;
        let mut projected_pinned = self.pinned_ids.len();

        for &slot_id in &self.corrupt_ids {
            if let Some(snap) = self.slots.get(&slot_id)
                && !snap.pinned
                && planned.insert(slot_id)
            {
                actions.push((slot_id, EvictionReason::CorruptPurge));
                projected_used = projected_used.saturating_sub(snap.size_bytes);
                projected_free = projected_free.saturating_add(snap.size_bytes);
            }
        }

        if self.policy.stale_ttl_ms > 0 {
            let candidates = self.ordered_unpinned_ids(&planned);
            let keep = self.policy.min_retained_recent.min(candidates.len());
            let limit = candidates.len().saturating_sub(keep);
            for &slot_id in candidates.iter().take(limit) {
                if let Some(snap) = self.slots.get(&slot_id)
                    && req.created_at_ms.saturating_sub(snap.created_at_ms)
                        >= self.policy.stale_ttl_ms
                    && planned.insert(slot_id)
                {
                    actions.push((slot_id, EvictionReason::StaleTtl));
                    projected_used = projected_used.saturating_sub(snap.size_bytes);
                    projected_free = projected_free.saturating_add(snap.size_bytes);
                }
            }
        }

        if req.pinned && projected_pinned >= self.policy.pinned_quota_limit {
            if !self.policy.allow_evict_oldest_pinned_on_emergency {
                return Err(AutosaveSpecError::PinnedLimitReached {
                    current: projected_pinned,
                    limit: self.policy.pinned_quota_limit,
                });
            }
            if let Some(oldest_pin) = self.oldest_pinned_id(&planned)
                && let Some(snap) = self.slots.get(&oldest_pin)
                && planned.insert(oldest_pin)
            {
                actions.push((oldest_pin, EvictionReason::EmergencyPinnedEviction));
                projected_used = projected_used.saturating_sub(snap.size_bytes);
                projected_free = projected_free.saturating_add(snap.size_bytes);
                projected_pinned = projected_pinned.saturating_sub(1);
            }
        }

        let mut projected_ring = self
            .slots
            .len()
            .saturating_sub(planned.len())
            .saturating_sub(projected_pinned);
        if !req.pinned {
            let candidates = self.ordered_unpinned_ids(&planned);
            let mut idx = 0usize;
            while projected_ring >= self.policy.max_ring_slots && idx < candidates.len() {
                let slot_id = candidates[idx];
                idx += 1;
                if let Some(snap) = self.slots.get(&slot_id)
                    && planned.insert(slot_id)
                {
                    actions.push((slot_id, EvictionReason::RingSlotOverflow));
                    projected_used = projected_used.saturating_sub(snap.size_bytes);
                    projected_free = projected_free.saturating_add(snap.size_bytes);
                    projected_ring = projected_ring.saturating_sub(1);
                }
            }
        }

        let candidates = self.ordered_unpinned_ids(&planned);
        let mut idx = 0usize;
        while projected_used.saturating_add(req.size_bytes) > self.policy.max_total_bytes
            && idx < candidates.len()
        {
            let slot_id = candidates[idx];
            idx += 1;
            if let Some(snap) = self.slots.get(&slot_id)
                && planned.insert(slot_id)
            {
                actions.push((slot_id, EvictionReason::QuotaPressure));
                projected_used = projected_used.saturating_sub(snap.size_bytes);
                projected_free = projected_free.saturating_add(snap.size_bytes);
            }
        }

        while projected_free
            < req
                .size_bytes
                .saturating_add(self.policy.min_free_disk_bytes)
            && idx < candidates.len()
        {
            let slot_id = candidates[idx];
            idx += 1;
            if let Some(snap) = self.slots.get(&slot_id)
                && planned.insert(slot_id)
            {
                actions.push((slot_id, EvictionReason::DiskHeadroomPressure));
                projected_used = projected_used.saturating_sub(snap.size_bytes);
                projected_free = projected_free.saturating_add(snap.size_bytes);
            }
        }

        if self.policy.allow_evict_oldest_pinned_on_emergency {
            while projected_used.saturating_add(req.size_bytes) > self.policy.max_total_bytes
                || projected_free
                    < req
                        .size_bytes
                        .saturating_add(self.policy.min_free_disk_bytes)
            {
                let Some(oldest_pin) = self.oldest_pinned_id(&planned) else {
                    break;
                };
                if let Some(snap) = self.slots.get(&oldest_pin)
                    && planned.insert(oldest_pin)
                {
                    actions.push((oldest_pin, EvictionReason::EmergencyPinnedEviction));
                    projected_used = projected_used.saturating_sub(snap.size_bytes);
                    projected_free = projected_free.saturating_add(snap.size_bytes);
                } else {
                    break;
                }
            }
        }

        if projected_used.saturating_add(req.size_bytes) > self.policy.max_total_bytes {
            return Err(AutosaveSpecError::QuotaExceeded {
                required_bytes: req.size_bytes,
                available_bytes: self.policy.max_total_bytes.saturating_sub(projected_used),
            });
        }
        if projected_free
            < req
                .size_bytes
                .saturating_add(self.policy.min_free_disk_bytes)
        {
            return Err(AutosaveSpecError::DiskSpaceExhausted {
                projected_free_bytes: projected_free.saturating_sub(req.size_bytes),
                min_free_disk_bytes: self.policy.min_free_disk_bytes,
            });
        }

        Ok(actions)
    }

    fn ordered_unpinned_ids(&self, excluded: &BTreeSet<u64>) -> Vec<u64> {
        let mut items: Vec<(u64, u8, u64)> = self
            .slots
            .values()
            .filter(|s| !s.pinned && !excluded.contains(&s.slot_id))
            .map(|s| (s.seq, s.kind.protection_rank(), s.slot_id))
            .collect();
        items.sort_by_key(|&(seq, rank, slot_id)| (seq, rank, slot_id));
        items.into_iter().map(|(_, _, slot_id)| slot_id).collect()
    }

    fn oldest_pinned_id(&self, excluded: &BTreeSet<u64>) -> Option<u64> {
        self.pinned_ids
            .iter()
            .filter(|id| !excluded.contains(id))
            .filter_map(|id| self.slots.get(id))
            .min_by_key(|s| (s.seq, s.slot_id))
            .map(|s| s.slot_id)
    }

    fn evict_internal(
        &mut self,
        slot_id: u64,
        reason: EvictionReason,
        evicted_at_ms: u64,
    ) -> Option<EvictedRecord> {
        let snap = self.slots.remove(&slot_id)?;
        self.pinned_ids.remove(&slot_id);
        self.corrupt_ids.remove(&slot_id);
        self.total_bytes = self.total_bytes.saturating_sub(snap.size_bytes);
        self.free_disk_bytes = self.free_disk_bytes.saturating_add(snap.size_bytes);
        let audit_seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        let rec = EvictedRecord {
            audit_seq,
            slot_id: snap.slot_id,
            seq: snap.seq,
            size_bytes: snap.size_bytes,
            reason,
            evicted_at_ms,
        };
        self.eviction_log.push(rec.clone());
        Some(rec)
    }
}

fn scale_bps(value: u64, bps: u16) -> u64 {
    ((u128::from(value) * u128::from(bps)) / 10_000u128) as u64
}

fn compute_bps(part: u64, whole: u64) -> u16 {
    if whole == 0 {
        return 0;
    }
    let raw = (u128::from(part) * 10_000u128) / u128::from(whole);
    raw.min(10_000u128) as u16
}

fn fnv_mix(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
