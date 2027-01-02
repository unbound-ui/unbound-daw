use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupRingError {
    InvalidSlotCapacity { capacity: usize },
    InvalidIntervalSeconds { seconds: u64 },
    InvalidRetentionWindow { max_age_secs: u64 },
    ClockRegression { previous_ms: u64, current_ms: u64 },
    SnapshotNotFound { slot_index: usize },
    CorruptSnapshotDigest { slot_index: usize },
    EmptyProjectKey,
    EmptyPayloadDigest,
    IncompatibleSchemaVersion { expected: u32, actual: u32 },
    MaxPinnedExceeded { max_pinned: usize, current: usize },
    AllSlotsPinned { capacity: usize },
    ProjectKeyMismatch { expected: String, actual: String },
    UnrecoverableState,
}

impl fmt::Display for BackupRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlotCapacity { capacity } => {
                write!(f, "环形槽位容量必须大于零，当前为 {capacity}")
            }
            Self::InvalidIntervalSeconds { seconds } => {
                write!(f, "自动备份定时间隔必须大于零秒，当前为 {seconds}")
            }
            Self::InvalidRetentionWindow { max_age_secs } => {
                write!(f, "快照保留窗口时长无效：{max_age_secs} 秒")
            }
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳发生回退：上一记录 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
            ),
            Self::SnapshotNotFound { slot_index } => {
                write!(f, "未找到槽位 {slot_index} 对应的自动备份快照")
            }
            Self::CorruptSnapshotDigest { slot_index } => {
                write!(f, "槽位 {slot_index} 的快照摘要校验失败，无法用于恢复")
            }
            Self::EmptyProjectKey => write!(f, "工程标识不能为空"),
            Self::EmptyPayloadDigest => write!(f, "快照内容摘要不能为空"),
            Self::IncompatibleSchemaVersion { expected, actual } => {
                write!(f, "快照架构版本不兼容：期望 {expected}，实际 {actual}")
            }
            Self::MaxPinnedExceeded {
                max_pinned,
                current,
            } => write!(
                f,
                "置顶保留快照数量超出上限：上限 {max_pinned}，当前 {current}"
            ),
            Self::AllSlotsPinned { capacity } => {
                write!(f, "全部 {capacity} 个环形槽位均已置顶，无法覆盖写入")
            }
            Self::ProjectKeyMismatch { expected, actual } => {
                write!(f, "工程标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::UnrecoverableState => {
                write!(f, "不存在满足完整性与版本约束的可恢复快照")
            }
        }
    }
}

impl Error for BackupRingError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoBackupRetentionConfig {
    pub slot_capacity: usize,
    pub interval_secs: u64,
    pub max_pinned_slots: usize,
    pub max_snapshot_age_secs: u64,
    pub expected_schema_version: u32,
    pub skip_when_clean: bool,
    pub skip_duplicate_digest: bool,
    pub defer_during_playback: bool,
}

impl Default for AutoBackupRetentionConfig {
    fn default() -> Self {
        Self {
            slot_capacity: 16,
            interval_secs: 180,
            max_pinned_slots: 4,
            max_snapshot_age_secs: 86_400,
            expected_schema_version: 1,
            skip_when_clean: true,
            skip_duplicate_digest: true,
            defer_during_playback: true,
        }
    }
}

impl AutoBackupRetentionConfig {
    pub fn validate(&self) -> Result<(), BackupRingError> {
        if self.slot_capacity == 0 {
            return Err(BackupRingError::InvalidSlotCapacity {
                capacity: self.slot_capacity,
            });
        }
        if self.interval_secs == 0 {
            return Err(BackupRingError::InvalidIntervalSeconds {
                seconds: self.interval_secs,
            });
        }
        if self.max_snapshot_age_secs == 0 {
            return Err(BackupRingError::InvalidRetentionWindow {
                max_age_secs: self.max_snapshot_age_secs,
            });
        }
        if self.max_pinned_slots > self.slot_capacity {
            return Err(BackupRingError::MaxPinnedExceeded {
                max_pinned: self.slot_capacity,
                current: self.max_pinned_slots,
            });
        }
        Ok(())
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_secs.saturating_mul(1_000)
    }

    pub fn max_snapshot_age_ms(&self) -> u64 {
        self.max_snapshot_age_secs.saturating_mul(1_000)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotHealth {
    Healthy,
    Suspect,
    Corrupt,
}

impl SnapshotHealth {
    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Suspect => "suspect",
            Self::Corrupt => "corrupt",
        }
    }

    fn recovery_weight(self) -> u64 {
        match self {
            Self::Healthy => 1_000_000,
            Self::Suspect => 200_000,
            Self::Corrupt => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotOrigin {
    PeriodicTimer,
    PreRiskOperation,
    ManualCheckpoint,
    CrashFlush,
}

impl SnapshotOrigin {
    fn bypasses_timer_gate(self) -> bool {
        !matches!(self, Self::PeriodicTimer)
    }

    fn bypasses_playback_defer(self) -> bool {
        matches!(
            self,
            Self::PreRiskOperation | Self::ManualCheckpoint | Self::CrashFlush
        )
    }

    fn recovery_weight(self) -> u64 {
        match self {
            Self::CrashFlush => 40_000,
            Self::PreRiskOperation => 30_000,
            Self::ManualCheckpoint => 20_000,
            Self::PeriodicTimer => 10_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    IntervalNotElapsed { remaining_ms: u64 },
    ProjectClean,
    DuplicateDigest { matching_slot: usize },
    SuspendedDuringPlayback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupTrigger {
    pub project_key: String,
    pub now_ms: u64,
    pub is_dirty: bool,
    pub is_transport_playing: bool,
    pub content_digest: String,
    pub schema_version: u32,
    pub payload_bytes: u64,
    pub origin: SnapshotOrigin,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupSnapshotMeta {
    pub slot_index: usize,
    pub sequence_no: u64,
    pub project_key: String,
    pub created_at_ms: u64,
    pub content_digest: String,
    pub schema_version: u32,
    pub payload_bytes: u64,
    pub origin: SnapshotOrigin,
    pub health: SnapshotHealth,
    pub pinned: bool,
    pub checksum_verified: bool,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupDecision {
    Written {
        slot_index: usize,
        sequence_no: u64,
        evicted_sequence: Option<u64>,
    },
    Skipped {
        reason: SkipReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryCandidate {
    pub slot_index: usize,
    pub sequence_no: u64,
    pub created_at_ms: u64,
    pub age_ms: u64,
    pub origin: SnapshotOrigin,
    pub health: SnapshotHealth,
    pub pinned: bool,
    pub payload_bytes: u64,
    pub content_digest: String,
    pub score: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashRecoverySelection {
    pub chosen: RecoveryCandidate,
    pub fallback_chain: Vec<RecoveryCandidate>,
    pub rejected_corrupt_slots: Vec<usize>,
    pub rejected_expired_slots: Vec<usize>,
    pub rejected_incompatible_slots: Vec<usize>,
    pub skipped_clean_baseline: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoBackupMetrics {
    pub total_triggers: u64,
    pub written_count: u64,
    pub skipped_clean_count: u64,
    pub skipped_duplicate_count: u64,
    pub skipped_interval_count: u64,
    pub skipped_playback_count: u64,
    pub evicted_count: u64,
    pub total_bytes_retained: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingAuditAction {
    SnapshotWritten {
        slot_index: usize,
        sequence_no: u64,
        evicted_sequence: Option<u64>,
    },
    SnapshotSkipped {
        reason: SkipReason,
    },
    SlotPinned {
        slot_index: usize,
    },
    SlotUnpinned {
        slot_index: usize,
    },
    SlotHealthChanged {
        slot_index: usize,
        health: SnapshotHealth,
        checksum_verified: bool,
    },
    ExpiredPruned {
        evicted_sequences: Vec<u64>,
    },
    CleanExitRecorded,
    UncleanStartMarked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingAuditEvent {
    pub timestamp_ms: Option<u64>,
    pub action: RingAuditAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoBackupRingLedger {
    config: AutoBackupRetentionConfig,
    project_key: String,
    slots: BTreeMap<usize, BackupSnapshotMeta>,
    next_cursor: usize,
    next_sequence: u64,
    last_written_ms: Option<u64>,
    last_observed_ms: Option<u64>,
    last_digest: Option<String>,
    metrics: AutoBackupMetrics,
    clean_exit_marker: bool,
    clean_exit_digest: Option<String>,
    audit_events: Vec<RingAuditEvent>,
}

impl AutoBackupRingLedger {
    pub fn new(
        project_key: impl Into<String>,
        config: AutoBackupRetentionConfig,
    ) -> Result<Self, BackupRingError> {
        let key = project_key.into();
        if key.trim().is_empty() {
            return Err(BackupRingError::EmptyProjectKey);
        }
        config.validate()?;
        Ok(Self {
            config,
            project_key: key,
            slots: BTreeMap::new(),
            next_cursor: 0,
            next_sequence: 1,
            last_written_ms: None,
            last_observed_ms: None,
            last_digest: None,
            metrics: AutoBackupMetrics::default(),
            clean_exit_marker: false,
            clean_exit_digest: None,
            audit_events: Vec::new(),
        })
    }

    pub fn config(&self) -> &AutoBackupRetentionConfig {
        &self.config
    }

    pub fn project_key(&self) -> &str {
        &self.project_key
    }

    pub fn metrics(&self) -> &AutoBackupMetrics {
        &self.metrics
    }

    pub fn audit_events(&self) -> &[RingAuditEvent] {
        &self.audit_events
    }

    pub fn active_slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn pinned_slot_count(&self) -> usize {
        self.slots.values().filter(|meta| meta.pinned).count()
    }

    pub fn snapshot_by_slot(&self, slot_index: usize) -> Option<&BackupSnapshotMeta> {
        self.slots.get(&slot_index)
    }

    pub fn ordered_snapshots_newest_first(&self) -> Vec<&BackupSnapshotMeta> {
        let mut items: Vec<&BackupSnapshotMeta> = self.slots.values().collect();
        items.sort_by(|a, b| b.sequence_no.cmp(&a.sequence_no));
        items
    }

    pub fn digest_index(&self) -> BTreeMap<String, Vec<usize>> {
        let mut index: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (slot_index, meta) in &self.slots {
            index
                .entry(meta.content_digest.clone())
                .or_default()
                .push(*slot_index);
        }
        index
    }

    pub fn health_histogram(&self) -> BTreeMap<String, usize> {
        let mut histogram: BTreeMap<String, usize> = BTreeMap::new();
        histogram.insert(SnapshotHealth::Healthy.label().to_string(), 0);
        histogram.insert(SnapshotHealth::Suspect.label().to_string(), 0);
        histogram.insert(SnapshotHealth::Corrupt.label().to_string(), 0);
        for meta in self.slots.values() {
            let entry = histogram
                .entry(meta.health.label().to_string())
                .or_insert(0);
            *entry = entry.saturating_add(1);
        }
        histogram
    }

    pub fn record_trigger(
        &mut self,
        trigger: BackupTrigger,
    ) -> Result<BackupDecision, BackupRingError> {
        if trigger.project_key != self.project_key {
            return Err(BackupRingError::ProjectKeyMismatch {
                expected: self.project_key.clone(),
                actual: trigger.project_key,
            });
        }
        if trigger.content_digest.trim().is_empty() {
            return Err(BackupRingError::EmptyPayloadDigest);
        }
        if trigger.schema_version != self.config.expected_schema_version {
            return Err(BackupRingError::IncompatibleSchemaVersion {
                expected: self.config.expected_schema_version,
                actual: trigger.schema_version,
            });
        }
        if let Some(prev_ms) = self.last_observed_ms
            && trigger.now_ms < prev_ms
        {
            return Err(BackupRingError::ClockRegression {
                previous_ms: prev_ms,
                current_ms: trigger.now_ms,
            });
        }

        self.last_observed_ms = Some(trigger.now_ms);
        self.metrics.total_triggers = self.metrics.total_triggers.saturating_add(1);

        if self.config.skip_when_clean && !trigger.is_dirty && !trigger.origin.bypasses_timer_gate()
        {
            self.metrics.skipped_clean_count = self.metrics.skipped_clean_count.saturating_add(1);
            let reason = SkipReason::ProjectClean;
            self.audit_events.push(RingAuditEvent {
                timestamp_ms: Some(trigger.now_ms),
                action: RingAuditAction::SnapshotSkipped {
                    reason: reason.clone(),
                },
            });
            return Ok(BackupDecision::Skipped { reason });
        }

        if self.config.defer_during_playback
            && trigger.is_transport_playing
            && !trigger.origin.bypasses_playback_defer()
        {
            self.metrics.skipped_playback_count =
                self.metrics.skipped_playback_count.saturating_add(1);
            let reason = SkipReason::SuspendedDuringPlayback;
            self.audit_events.push(RingAuditEvent {
                timestamp_ms: Some(trigger.now_ms),
                action: RingAuditAction::SnapshotSkipped {
                    reason: reason.clone(),
                },
            });
            return Ok(BackupDecision::Skipped { reason });
        }

        if !trigger.origin.bypasses_timer_gate()
            && let Some(last_ms) = self.last_written_ms
        {
            let elapsed = trigger.now_ms.saturating_sub(last_ms);
            let required = self.config.interval_ms();
            if elapsed < required {
                self.metrics.skipped_interval_count =
                    self.metrics.skipped_interval_count.saturating_add(1);
                let reason = SkipReason::IntervalNotElapsed {
                    remaining_ms: required.saturating_sub(elapsed),
                };
                self.audit_events.push(RingAuditEvent {
                    timestamp_ms: Some(trigger.now_ms),
                    action: RingAuditAction::SnapshotSkipped {
                        reason: reason.clone(),
                    },
                });
                return Ok(BackupDecision::Skipped { reason });
            }
        }

        if self.config.skip_duplicate_digest
            && self.last_digest.as_deref() == Some(trigger.content_digest.as_str())
            && !matches!(trigger.origin, SnapshotOrigin::CrashFlush)
            && let Some(matching_slot) = self.find_latest_slot_by_digest(&trigger.content_digest)
        {
            self.metrics.skipped_duplicate_count =
                self.metrics.skipped_duplicate_count.saturating_add(1);
            let reason = SkipReason::DuplicateDigest { matching_slot };
            self.audit_events.push(RingAuditEvent {
                timestamp_ms: Some(trigger.now_ms),
                action: RingAuditAction::SnapshotSkipped {
                    reason: reason.clone(),
                },
            });
            return Ok(BackupDecision::Skipped { reason });
        }

        let target_slot = self.find_next_writable_slot()?;
        let sequence_no = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.next_cursor = (target_slot.saturating_add(1)) % self.config.slot_capacity;

        let evicted_sequence = self.slots.remove(&target_slot).map(|old| {
            self.metrics.evicted_count = self.metrics.evicted_count.saturating_add(1);
            old.sequence_no
        });

        let meta = BackupSnapshotMeta {
            slot_index: target_slot,
            sequence_no,
            project_key: trigger.project_key,
            created_at_ms: trigger.now_ms,
            content_digest: trigger.content_digest.clone(),
            schema_version: trigger.schema_version,
            payload_bytes: trigger.payload_bytes,
            origin: trigger.origin,
            health: SnapshotHealth::Healthy,
            pinned: false,
            checksum_verified: true,
            note: trigger.note,
        };
        self.slots.insert(target_slot, meta);
        self.last_written_ms = Some(trigger.now_ms);
        self.last_digest = Some(trigger.content_digest);
        self.clean_exit_marker = false;
        self.metrics.written_count = self.metrics.written_count.saturating_add(1);
        self.recompute_retained_bytes();

        self.audit_events.push(RingAuditEvent {
            timestamp_ms: Some(trigger.now_ms),
            action: RingAuditAction::SnapshotWritten {
                slot_index: target_slot,
                sequence_no,
                evicted_sequence,
            },
        });

        Ok(BackupDecision::Written {
            slot_index: target_slot,
            sequence_no,
            evicted_sequence,
        })
    }

    pub fn pin_slot(&mut self, slot_index: usize) -> Result<(), BackupRingError> {
        let already_pinned = self
            .slots
            .get(&slot_index)
            .ok_or(BackupRingError::SnapshotNotFound { slot_index })?
            .pinned;
        if already_pinned {
            return Ok(());
        }
        let current = self.pinned_slot_count();
        if current >= self.config.max_pinned_slots {
            return Err(BackupRingError::MaxPinnedExceeded {
                max_pinned: self.config.max_pinned_slots,
                current,
            });
        }
        if let Some(meta) = self.slots.get_mut(&slot_index) {
            meta.pinned = true;
        }
        self.audit_events.push(RingAuditEvent {
            timestamp_ms: self.last_observed_ms,
            action: RingAuditAction::SlotPinned { slot_index },
        });
        Ok(())
    }

    pub fn unpin_slot(&mut self, slot_index: usize) -> Result<(), BackupRingError> {
        let meta = self
            .slots
            .get_mut(&slot_index)
            .ok_or(BackupRingError::SnapshotNotFound { slot_index })?;
        meta.pinned = false;
        self.audit_events.push(RingAuditEvent {
            timestamp_ms: self.last_observed_ms,
            action: RingAuditAction::SlotUnpinned { slot_index },
        });
        Ok(())
    }

    pub fn mark_slot_health(
        &mut self,
        slot_index: usize,
        health: SnapshotHealth,
        checksum_verified: bool,
    ) -> Result<(), BackupRingError> {
        let meta = self
            .slots
            .get_mut(&slot_index)
            .ok_or(BackupRingError::SnapshotNotFound { slot_index })?;
        meta.health = health;
        meta.checksum_verified = checksum_verified;
        self.audit_events.push(RingAuditEvent {
            timestamp_ms: self.last_observed_ms,
            action: RingAuditAction::SlotHealthChanged {
                slot_index,
                health,
                checksum_verified,
            },
        });
        Ok(())
    }

    pub fn mark_clean_exit(&mut self, digest: impl Into<String>) -> Result<(), BackupRingError> {
        let digest_value = digest.into();
        if digest_value.trim().is_empty() {
            return Err(BackupRingError::EmptyPayloadDigest);
        }
        self.clean_exit_marker = true;
        self.clean_exit_digest = Some(digest_value);
        self.audit_events.push(RingAuditEvent {
            timestamp_ms: self.last_observed_ms,
            action: RingAuditAction::CleanExitRecorded,
        });
        Ok(())
    }

    pub fn mark_unclean_start(&mut self) {
        self.clean_exit_marker = false;
        self.clean_exit_digest = None;
        self.audit_events.push(RingAuditEvent {
            timestamp_ms: self.last_observed_ms,
            action: RingAuditAction::UncleanStartMarked,
        });
    }

    pub fn prune_expired(&mut self, now_ms: u64) -> Result<Vec<u64>, BackupRingError> {
        if let Some(prev_ms) = self.last_observed_ms
            && now_ms < prev_ms
        {
            return Err(BackupRingError::ClockRegression {
                previous_ms: prev_ms,
                current_ms: now_ms,
            });
        }
        self.last_observed_ms = Some(now_ms);
        let max_age_ms = self.config.max_snapshot_age_ms();
        let expired_slots: Vec<usize> = self
            .slots
            .iter()
            .filter(|(_, meta)| {
                !meta.pinned && now_ms.saturating_sub(meta.created_at_ms) > max_age_ms
            })
            .map(|(slot, _)| *slot)
            .collect();

        let mut evicted_sequences = Vec::new();
        for slot in expired_slots {
            if let Some(removed) = self.slots.remove(&slot) {
                evicted_sequences.push(removed.sequence_no);
                self.metrics.evicted_count = self.metrics.evicted_count.saturating_add(1);
            }
        }
        if !evicted_sequences.is_empty() {
            self.recompute_retained_bytes();
            self.audit_events.push(RingAuditEvent {
                timestamp_ms: Some(now_ms),
                action: RingAuditAction::ExpiredPruned {
                    evicted_sequences: evicted_sequences.clone(),
                },
            });
        }
        Ok(evicted_sequences)
    }

    pub fn select_crash_recovery(
        &self,
        now_ms: u64,
        allow_suspect: bool,
    ) -> Result<CrashRecoverySelection, BackupRingError> {
        if let Some(prev_ms) = self.last_observed_ms
            && now_ms < prev_ms
        {
            return Err(BackupRingError::ClockRegression {
                previous_ms: prev_ms,
                current_ms: now_ms,
            });
        }

        let max_age_ms = self.config.max_snapshot_age_ms();
        let mut rejected_corrupt_slots = BTreeSet::new();
        let mut rejected_expired_slots = BTreeSet::new();
        let mut rejected_incompatible_slots = BTreeSet::new();
        let mut candidates = Vec::new();
        let mut skipped_clean_baseline = false;

        for meta in self.slots.values() {
            if meta.schema_version != self.config.expected_schema_version {
                rejected_incompatible_slots.insert(meta.slot_index);
                continue;
            }
            if meta.health == SnapshotHealth::Corrupt || !meta.checksum_verified {
                rejected_corrupt_slots.insert(meta.slot_index);
                continue;
            }
            if meta.health == SnapshotHealth::Suspect && !allow_suspect {
                rejected_corrupt_slots.insert(meta.slot_index);
                continue;
            }
            let age_ms = now_ms.saturating_sub(meta.created_at_ms);
            if !meta.pinned && age_ms > max_age_ms {
                rejected_expired_slots.insert(meta.slot_index);
                continue;
            }
            if self.clean_exit_marker
                && self.clean_exit_digest.as_deref() == Some(meta.content_digest.as_str())
            {
                skipped_clean_baseline = true;
                continue;
            }
            let pin_bonus = if meta.pinned { 50_000 } else { 0 };
            let score = meta
                .health
                .recovery_weight()
                .saturating_add(meta.origin.recovery_weight())
                .saturating_add(pin_bonus)
                .saturating_add(meta.sequence_no.min(9_999));

            candidates.push(RecoveryCandidate {
                slot_index: meta.slot_index,
                sequence_no: meta.sequence_no,
                created_at_ms: meta.created_at_ms,
                age_ms,
                origin: meta.origin,
                health: meta.health,
                pinned: meta.pinned,
                payload_bytes: meta.payload_bytes,
                content_digest: meta.content_digest.clone(),
                score,
            });
        }

        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.sequence_no.cmp(&a.sequence_no))
                .then_with(|| a.slot_index.cmp(&b.slot_index))
        });

        let Some(chosen) = candidates.first().cloned() else {
            return Err(BackupRingError::UnrecoverableState);
        };
        let fallback_chain = candidates.into_iter().skip(1).collect();

        Ok(CrashRecoverySelection {
            chosen,
            fallback_chain,
            rejected_corrupt_slots: rejected_corrupt_slots.into_iter().collect(),
            rejected_expired_slots: rejected_expired_slots.into_iter().collect(),
            rejected_incompatible_slots: rejected_incompatible_slots.into_iter().collect(),
            skipped_clean_baseline,
        })
    }

    pub fn verify_slot_for_restore(
        &self,
        slot_index: usize,
    ) -> Result<&BackupSnapshotMeta, BackupRingError> {
        let meta = self
            .slots
            .get(&slot_index)
            .ok_or(BackupRingError::SnapshotNotFound { slot_index })?;
        if meta.health == SnapshotHealth::Corrupt || !meta.checksum_verified {
            return Err(BackupRingError::CorruptSnapshotDigest { slot_index });
        }
        if meta.schema_version != self.config.expected_schema_version {
            return Err(BackupRingError::IncompatibleSchemaVersion {
                expected: self.config.expected_schema_version,
                actual: meta.schema_version,
            });
        }
        Ok(meta)
    }

    fn find_next_writable_slot(&self) -> Result<usize, BackupRingError> {
        let cap = self.config.slot_capacity;
        for offset in 0..cap {
            let candidate = (self.next_cursor.saturating_add(offset)) % cap;
            let is_pinned = self.slots.get(&candidate).is_some_and(|meta| meta.pinned);
            if !is_pinned {
                return Ok(candidate);
            }
        }
        Err(BackupRingError::AllSlotsPinned { capacity: cap })
    }

    fn find_latest_slot_by_digest(&self, digest: &str) -> Option<usize> {
        self.slots
            .values()
            .filter(|meta| meta.content_digest == digest)
            .max_by_key(|meta| meta.sequence_no)
            .map(|meta| meta.slot_index)
    }

    fn recompute_retained_bytes(&mut self) {
        self.metrics.total_bytes_retained = self
            .slots
            .values()
            .fold(0u64, |acc, meta| acc.saturating_add(meta.payload_bytes));
    }
}

#[cfg(test)]
mod tests;
