use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_RING_CAPACITY: usize = 64;
const MIN_INTERVAL_MS: u64 = 1_000;
const MAX_INTERVAL_MS: u64 = 3_600_000;
const DEFAULT_RING_CAPACITY: usize = 8;
const DEFAULT_INTERVAL_MS: u64 = 300_000;
const DEFAULT_MIN_FREE_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_MAX_SNAPSHOT_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveError {
    InvalidConfig(String),
    EmptyProjectId,
    EmptySnapshotPayload,
    ClockRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    RevisionRegression {
        previous: u64,
        current: u64,
    },
    SnapshotTooLarge {
        size_bytes: u64,
        max_bytes: u64,
    },
    InsufficientDiskSpace {
        available_bytes: u64,
        required_bytes: u64,
    },
    InvalidSlotIndex {
        slot: usize,
        capacity: usize,
    },
    CorruptedChecksum {
        slot: usize,
        expected: u64,
        actual: u64,
    },
    CorruptedSize {
        slot: usize,
        expected: u64,
        actual: u64,
    },
    NoValidSnapshot,
    SnapshotNotFound(usize),
}

impl fmt::Display for AutosaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(reason) => write!(f, "自动保存配置无效：{reason}"),
            Self::EmptyProjectId => write!(f, "工程标识不能为空"),
            Self::EmptySnapshotPayload => write!(f, "自动保存快照负载不能为空"),
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "检测到时钟回拨：上次时间戳 {previous_ms} 毫秒，当前时间戳 {current_ms} 毫秒"
            ),
            Self::RevisionRegression { previous, current } => {
                write!(f, "工程修订号回退：上次为 {previous}，当前为 {current}")
            }
            Self::SnapshotTooLarge {
                size_bytes,
                max_bytes,
            } => write!(
                f,
                "快照体积超出上限：当前 {size_bytes} 字节，上限 {max_bytes} 字节"
            ),
            Self::InsufficientDiskSpace {
                available_bytes,
                required_bytes,
            } => write!(
                f,
                "磁盘可用空间不足：当前可用 {available_bytes} 字节，至少需要 {required_bytes} 字节"
            ),
            Self::InvalidSlotIndex { slot, capacity } => {
                write!(f, "环形槽位索引越界：索引 {slot}，总容量 {capacity}")
            }
            Self::CorruptedChecksum {
                slot,
                expected,
                actual,
            } => write!(
                f,
                "槽位 {slot} 快照校验和损坏：期望 0x{expected:016x}，实际 0x{actual:016x}"
            ),
            Self::CorruptedSize {
                slot,
                expected,
                actual,
            } => write!(
                f,
                "槽位 {slot} 快照长度损坏：期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::NoValidSnapshot => write!(f, "环形缓冲中不存在可供恢复的有效快照"),
            Self::SnapshotNotFound(slot) => write!(f, "未找到槽位 {slot} 对应的自动保存快照"),
        }
    }
}

impl std::error::Error for AutosaveError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveConfig {
    pub ring_capacity: usize,
    pub interval_ms: u64,
    pub min_free_bytes: u64,
    pub max_snapshot_bytes: u64,
    pub skip_when_clean: bool,
    pub verify_after_write: bool,
    pub allow_pinned_slots: bool,
}

impl Default for AutosaveConfig {
    fn default() -> Self {
        Self {
            ring_capacity: DEFAULT_RING_CAPACITY,
            interval_ms: DEFAULT_INTERVAL_MS,
            min_free_bytes: DEFAULT_MIN_FREE_BYTES,
            max_snapshot_bytes: DEFAULT_MAX_SNAPSHOT_BYTES,
            skip_when_clean: true,
            verify_after_write: true,
            allow_pinned_slots: true,
        }
    }
}

impl AutosaveConfig {
    pub fn validate(&self) -> Result<(), AutosaveError> {
        if self.ring_capacity == 0 || self.ring_capacity > MAX_RING_CAPACITY {
            return Err(AutosaveError::InvalidConfig(format!(
                "环形容量必须在 1 到 {MAX_RING_CAPACITY} 之间"
            )));
        }
        if self.interval_ms < MIN_INTERVAL_MS || self.interval_ms > MAX_INTERVAL_MS {
            return Err(AutosaveError::InvalidConfig(format!(
                "自动保存间隔必须在 {MIN_INTERVAL_MS} 到 {MAX_INTERVAL_MS} 毫秒之间"
            )));
        }
        if self.min_free_bytes == 0 {
            return Err(AutosaveError::InvalidConfig(
                "最小预留磁盘空间必须大于 0 字节".to_owned(),
            ));
        }
        if self.max_snapshot_bytes == 0 {
            return Err(AutosaveError::InvalidConfig(
                "单份快照体积上限必须大于 0 字节".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutosaveTrigger {
    Timer,
    ManualCheckpoint,
    BeforeRiskyAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveSkipReason {
    NotDirty,
    IntervalNotElapsed { remaining_ms: u64 },
    AlreadySavedRevision { revision: u64 },
    NoWritableSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveDecision {
    Write {
        slot: usize,
        replaces_revision: Option<u64>,
        estimated_disk_bytes: u64,
    },
    Skip(AutosaveSkipReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotIntegrity {
    Valid,
    ChecksumMismatch { expected: u64, actual: u64 },
    SizeMismatch { expected: u64, actual: u64 },
    MissingPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDirtyState {
    pub project_id: String,
    pub revision: u64,
    pub last_saved_revision: u64,
    pub dirty: bool,
    pub last_change_ms: u64,
    pub last_autosave_ms: Option<u64>,
    pub last_autosave_revision: Option<u64>,
}

impl ProjectDirtyState {
    pub fn new(
        project_id: impl Into<String>,
        initial_revision: u64,
        now_ms: u64,
    ) -> Result<Self, AutosaveError> {
        let project_id = project_id.into();
        if project_id.trim().is_empty() {
            return Err(AutosaveError::EmptyProjectId);
        }
        Ok(Self {
            project_id,
            revision: initial_revision,
            last_saved_revision: initial_revision,
            dirty: false,
            last_change_ms: now_ms,
            last_autosave_ms: None,
            last_autosave_revision: None,
        })
    }

    pub fn mark_dirty(&mut self, now_ms: u64) -> Result<(), AutosaveError> {
        if now_ms < self.last_change_ms {
            return Err(AutosaveError::ClockRegression {
                previous_ms: self.last_change_ms,
                current_ms: now_ms,
            });
        }
        self.revision = self.revision.saturating_add(1);
        self.dirty = true;
        self.last_change_ms = now_ms;
        Ok(())
    }

    pub fn mark_manual_saved(&mut self, now_ms: u64) -> Result<(), AutosaveError> {
        if now_ms < self.last_change_ms {
            return Err(AutosaveError::ClockRegression {
                previous_ms: self.last_change_ms,
                current_ms: now_ms,
            });
        }
        self.last_saved_revision = self.revision;
        self.dirty = false;
        self.last_change_ms = now_ms;
        Ok(())
    }

    pub fn is_effectively_dirty(&self) -> bool {
        self.dirty && self.revision > self.last_saved_revision
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveSlotRecord {
    pub slot: usize,
    pub sequence: u64,
    pub project_id: String,
    pub revision: u64,
    pub created_at_ms: u64,
    pub size_bytes: u64,
    pub checksum: u64,
    pub pinned: bool,
    pub corrupted: bool,
    pub corruption_reason: Option<String>,
    pub trigger: AutosaveTrigger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCandidate {
    pub slot: usize,
    pub sequence: u64,
    pub revision: u64,
    pub created_at_ms: u64,
    pub checksum: u64,
    pub size_bytes: u64,
    pub trigger: AutosaveTrigger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReport {
    pub total_slots: usize,
    pub occupied_slots: usize,
    pub valid_slots: usize,
    pub corrupted_slots: usize,
    pub pinned_slots: usize,
    pub healthy_ratio_permille: u16,
    pub latest_valid_slot: Option<usize>,
    pub latest_valid_revision: Option<u64>,
    pub corrupted_slot_indices: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRing {
    config: AutosaveConfig,
    slots: BTreeMap<usize, AutosaveSlotRecord>,
    next_cursor: usize,
    next_sequence: u64,
    last_recorded_ms: Option<u64>,
    last_recorded_revision: Option<u64>,
    total_writes: u64,
    total_skips: u64,
    total_corruptions: u64,
    last_skip_reason: Option<AutosaveSkipReason>,
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn fnv1a64_with_header(
    project_id: &str,
    revision: u64,
    created_at_ms: u64,
    payload: &[u8],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in project_id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0xff;
    hash = hash.wrapping_mul(FNV_PRIME);
    for byte in revision.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in created_at_ms.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in (payload.len() as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in payload {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn verify_snapshot_bytes(record: &AutosaveSlotRecord, payload: &[u8]) -> SnapshotIntegrity {
    let actual_size = payload.len() as u64;
    if actual_size != record.size_bytes {
        return SnapshotIntegrity::SizeMismatch {
            expected: record.size_bytes,
            actual: actual_size,
        };
    }
    let actual_checksum = fnv1a64_with_header(
        &record.project_id,
        record.revision,
        record.created_at_ms,
        payload,
    );
    if actual_checksum != record.checksum {
        return SnapshotIntegrity::ChecksumMismatch {
            expected: record.checksum,
            actual: actual_checksum,
        };
    }
    SnapshotIntegrity::Valid
}

pub fn format_slot_filename(
    project_id: &str,
    slot: usize,
    revision: u64,
) -> Result<String, AutosaveError> {
    if project_id.trim().is_empty() {
        return Err(AutosaveError::EmptyProjectId);
    }
    let mut sanitized = String::with_capacity(project_id.len());
    for ch in project_id.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            sanitized.push(ch);
        } else {
            sanitized.push('_');
        }
    }
    Ok(format!(
        "{sanitized}.autosave.slot{slot:02}.rev{revision}.ubdaw"
    ))
}

impl AutosaveRing {
    pub fn new(config: AutosaveConfig) -> Result<Self, AutosaveError> {
        config.validate()?;
        Ok(Self {
            config,
            slots: BTreeMap::new(),
            next_cursor: 0,
            next_sequence: 1,
            last_recorded_ms: None,
            last_recorded_revision: None,
            total_writes: 0,
            total_skips: 0,
            total_corruptions: 0,
            last_skip_reason: None,
        })
    }

    pub fn config(&self) -> &AutosaveConfig {
        &self.config
    }

    pub fn slots(&self) -> &BTreeMap<usize, AutosaveSlotRecord> {
        &self.slots
    }

    pub fn total_writes(&self) -> u64 {
        self.total_writes
    }

    pub fn total_skips(&self) -> u64 {
        self.total_skips
    }

    pub fn total_corruptions(&self) -> u64 {
        self.total_corruptions
    }

    pub fn last_skip_reason(&self) -> Option<&AutosaveSkipReason> {
        self.last_skip_reason.as_ref()
    }

    fn validate_slot_index(&self, slot: usize) -> Result<(), AutosaveError> {
        if slot >= self.config.ring_capacity {
            return Err(AutosaveError::InvalidSlotIndex {
                slot,
                capacity: self.config.ring_capacity,
            });
        }
        Ok(())
    }

    fn pick_writable_slot(&self) -> Option<usize> {
        let cap = self.config.ring_capacity;
        for offset in 0..cap {
            let idx = (self.next_cursor + offset) % cap;
            match self.slots.get(&idx) {
                None => return Some(idx),
                Some(rec) if rec.corrupted && !rec.pinned => return Some(idx),
                _ => {}
            }
        }
        for offset in 0..cap {
            let idx = (self.next_cursor + offset) % cap;
            if let Some(rec) = self.slots.get(&idx)
                && !rec.pinned
            {
                return Some(idx);
            }
        }
        None
    }

    pub fn plan_save(
        &self,
        state: &ProjectDirtyState,
        trigger: AutosaveTrigger,
        now_ms: u64,
        payload_bytes: u64,
        available_disk_bytes: u64,
    ) -> Result<AutosaveDecision, AutosaveError> {
        if state.project_id.trim().is_empty() {
            return Err(AutosaveError::EmptyProjectId);
        }
        if let Some(prev_ms) = self.last_recorded_ms
            && now_ms < prev_ms
        {
            return Err(AutosaveError::ClockRegression {
                previous_ms: prev_ms,
                current_ms: now_ms,
            });
        }
        if let Some(prev_rev) = self.last_recorded_revision
            && state.revision < prev_rev
        {
            return Err(AutosaveError::RevisionRegression {
                previous: prev_rev,
                current: state.revision,
            });
        }

        if trigger == AutosaveTrigger::Timer {
            if self.config.skip_when_clean && !state.is_effectively_dirty() {
                return Ok(AutosaveDecision::Skip(AutosaveSkipReason::NotDirty));
            }
            if state.last_autosave_revision == Some(state.revision) {
                return Ok(AutosaveDecision::Skip(
                    AutosaveSkipReason::AlreadySavedRevision {
                        revision: state.revision,
                    },
                ));
            }
            if let Some(last_ms) = state.last_autosave_ms {
                let elapsed = now_ms.saturating_sub(last_ms);
                if elapsed < self.config.interval_ms {
                    return Ok(AutosaveDecision::Skip(
                        AutosaveSkipReason::IntervalNotElapsed {
                            remaining_ms: self.config.interval_ms - elapsed,
                        },
                    ));
                }
            }
        } else if trigger == AutosaveTrigger::BeforeRiskyAction
            && self.config.skip_when_clean
            && !state.is_effectively_dirty()
        {
            return Ok(AutosaveDecision::Skip(AutosaveSkipReason::NotDirty));
        }

        if payload_bytes == 0 {
            return Err(AutosaveError::EmptySnapshotPayload);
        }
        if payload_bytes > self.config.max_snapshot_bytes {
            return Err(AutosaveError::SnapshotTooLarge {
                size_bytes: payload_bytes,
                max_bytes: self.config.max_snapshot_bytes,
            });
        }
        let required = self.config.min_free_bytes.saturating_add(payload_bytes);
        if available_disk_bytes < required {
            return Err(AutosaveError::InsufficientDiskSpace {
                available_bytes: available_disk_bytes,
                required_bytes: required,
            });
        }

        let Some(slot) = self.pick_writable_slot() else {
            return Ok(AutosaveDecision::Skip(AutosaveSkipReason::NoWritableSlot));
        };
        let replaces_revision = self.slots.get(&slot).map(|rec| rec.revision);
        Ok(AutosaveDecision::Write {
            slot,
            replaces_revision,
            estimated_disk_bytes: payload_bytes,
        })
    }

    pub fn commit_save(
        &mut self,
        state: &mut ProjectDirtyState,
        trigger: AutosaveTrigger,
        now_ms: u64,
        payload: &[u8],
        available_disk_bytes: u64,
    ) -> Result<AutosaveDecision, AutosaveError> {
        let decision = self.plan_save(
            state,
            trigger,
            now_ms,
            payload.len() as u64,
            available_disk_bytes,
        )?;
        match decision {
            AutosaveDecision::Skip(ref reason) => {
                self.total_skips = self.total_skips.saturating_add(1);
                self.last_skip_reason = Some(reason.clone());
                Ok(decision)
            }
            AutosaveDecision::Write { slot, .. } => {
                let checksum =
                    fnv1a64_with_header(&state.project_id, state.revision, now_ms, payload);
                let record = AutosaveSlotRecord {
                    slot,
                    sequence: self.next_sequence,
                    project_id: state.project_id.clone(),
                    revision: state.revision,
                    created_at_ms: now_ms,
                    size_bytes: payload.len() as u64,
                    checksum,
                    pinned: false,
                    corrupted: false,
                    corruption_reason: None,
                    trigger,
                };
                if self.config.verify_after_write {
                    match verify_snapshot_bytes(&record, payload) {
                        SnapshotIntegrity::Valid => {}
                        SnapshotIntegrity::ChecksumMismatch { expected, actual } => {
                            return Err(AutosaveError::CorruptedChecksum {
                                slot,
                                expected,
                                actual,
                            });
                        }
                        SnapshotIntegrity::SizeMismatch { expected, actual } => {
                            return Err(AutosaveError::CorruptedSize {
                                slot,
                                expected,
                                actual,
                            });
                        }
                        SnapshotIntegrity::MissingPayload => {
                            return Err(AutosaveError::EmptySnapshotPayload);
                        }
                    }
                }
                self.slots.insert(slot, record);
                self.next_cursor = (slot + 1) % self.config.ring_capacity;
                self.next_sequence = self.next_sequence.saturating_add(1);
                self.last_recorded_ms = Some(now_ms);
                self.last_recorded_revision = Some(state.revision);
                self.total_writes = self.total_writes.saturating_add(1);
                self.last_skip_reason = None;
                state.last_autosave_ms = Some(now_ms);
                state.last_autosave_revision = Some(state.revision);
                Ok(decision)
            }
        }
    }

    pub fn set_pinned(&mut self, slot: usize, pinned: bool) -> Result<(), AutosaveError> {
        self.validate_slot_index(slot)?;
        if pinned && !self.config.allow_pinned_slots {
            return Err(AutosaveError::InvalidConfig(
                "当前策略不允许固定保护槽位".to_owned(),
            ));
        }
        let Some(rec) = self.slots.get_mut(&slot) else {
            return Err(AutosaveError::SnapshotNotFound(slot));
        };
        rec.pinned = pinned;
        Ok(())
    }

    pub fn verify_slot(
        &mut self,
        slot: usize,
        payload: Option<&[u8]>,
    ) -> Result<SnapshotIntegrity, AutosaveError> {
        self.validate_slot_index(slot)?;
        let Some(rec) = self.slots.get_mut(&slot) else {
            return Err(AutosaveError::SnapshotNotFound(slot));
        };
        let integrity = match payload {
            None => SnapshotIntegrity::MissingPayload,
            Some(bytes) => verify_snapshot_bytes(rec, bytes),
        };
        match &integrity {
            SnapshotIntegrity::Valid => {
                rec.corrupted = false;
                rec.corruption_reason = None;
            }
            SnapshotIntegrity::ChecksumMismatch { expected, actual } => {
                if !rec.corrupted {
                    self.total_corruptions = self.total_corruptions.saturating_add(1);
                }
                rec.corrupted = true;
                rec.corruption_reason = Some(format!(
                    "校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}"
                ));
            }
            SnapshotIntegrity::SizeMismatch { expected, actual } => {
                if !rec.corrupted {
                    self.total_corruptions = self.total_corruptions.saturating_add(1);
                }
                rec.corrupted = true;
                rec.corruption_reason = Some(format!(
                    "文件长度不匹配：期望 {expected} 字节，实际 {actual} 字节"
                ));
            }
            SnapshotIntegrity::MissingPayload => {
                if !rec.corrupted {
                    self.total_corruptions = self.total_corruptions.saturating_add(1);
                }
                rec.corrupted = true;
                rec.corruption_reason = Some("快照文件负载缺失".to_owned());
            }
        }
        Ok(integrity)
    }

    pub fn audit_all(&mut self, payloads: &BTreeMap<usize, Vec<u8>>) -> HealthReport {
        let keys: Vec<usize> = self.slots.keys().copied().collect();
        for slot in keys {
            let payload = payloads.get(&slot).map(Vec::as_slice);
            let _ = self.verify_slot(slot, payload);
        }
        self.health_report()
    }

    pub fn select_recovery_candidate(&self) -> Result<RecoveryCandidate, AutosaveError> {
        self.slots
            .values()
            .filter(|rec| !rec.corrupted)
            .max_by_key(|rec| (rec.revision, rec.sequence))
            .map(|rec| RecoveryCandidate {
                slot: rec.slot,
                sequence: rec.sequence,
                revision: rec.revision,
                created_at_ms: rec.created_at_ms,
                checksum: rec.checksum,
                size_bytes: rec.size_bytes,
                trigger: rec.trigger,
            })
            .ok_or(AutosaveError::NoValidSnapshot)
    }

    pub fn purge_corrupted(&mut self) -> BTreeSet<usize> {
        let to_remove: BTreeSet<usize> = self
            .slots
            .iter()
            .filter_map(|(slot, rec)| if rec.corrupted { Some(*slot) } else { None })
            .collect();
        for slot in &to_remove {
            self.slots.remove(slot);
        }
        to_remove
    }

    pub fn health_report(&self) -> HealthReport {
        let occupied_slots = self.slots.len();
        let mut valid_slots = 0usize;
        let mut corrupted_slots = 0usize;
        let mut pinned_slots = 0usize;
        let mut corrupted_slot_indices = BTreeSet::new();
        for (slot, rec) in &self.slots {
            if rec.pinned {
                pinned_slots += 1;
            }
            if rec.corrupted {
                corrupted_slots += 1;
                corrupted_slot_indices.insert(*slot);
            } else {
                valid_slots += 1;
            }
        }
        let healthy_ratio_permille = if occupied_slots == 0 {
            1000
        } else {
            ((valid_slots as u64 * 1000) / occupied_slots as u64) as u16
        };
        let latest_valid = self.select_recovery_candidate().ok();
        HealthReport {
            total_slots: self.config.ring_capacity,
            occupied_slots,
            valid_slots,
            corrupted_slots,
            pinned_slots,
            healthy_ratio_permille,
            latest_valid_slot: latest_valid.as_ref().map(|c| c.slot),
            latest_valid_revision: latest_valid.as_ref().map(|c| c.revision),
            corrupted_slot_indices,
        }
    }
}

#[cfg(test)]
mod tests;
