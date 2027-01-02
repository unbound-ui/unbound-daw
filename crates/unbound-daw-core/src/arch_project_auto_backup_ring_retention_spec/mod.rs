use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MANIFEST_HEADER_PREFIX: &str = "UNBOUND_DAW_BACKUP_INDEX";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupRetentionError {
    InvalidConfig(String),
    InvalidStateTransition {
        from: BackupLifecycleState,
        to: BackupLifecycleState,
    },
    InsufficientDiskSpace {
        available_bytes: u64,
        required_bytes: u64,
    },
    ChecksumMismatch {
        snapshot_id: u64,
        declared: u64,
        actual: u64,
    },
    SizeMismatch {
        snapshot_id: u64,
        declared: u64,
        actual: u64,
    },
    DuplicateSnapshotId(u64),
    SnapshotNotFound(u64),
    ProjectMismatch {
        declared: String,
        actual: String,
    },
    ManifestCorrupted(String),
    ClockRegression {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for BackupRetentionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "备份策略配置无效：{msg}"),
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法的备份状态转移：从 {from} 到 {to}")
            }
            Self::InsufficientDiskSpace {
                available_bytes,
                required_bytes,
            } => write!(
                f,
                "磁盘剩余空间不足：可用 {available_bytes} 字节，至少需要 {required_bytes} 字节"
            ),
            Self::ChecksumMismatch {
                snapshot_id,
                declared,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 校验和不匹配：期望 {declared:#018x}，实际 {actual:#018x}"
            ),
            Self::SizeMismatch {
                snapshot_id,
                declared,
                actual,
            } => write!(
                f,
                "快照 {snapshot_id} 字节长度不匹配：期望 {declared}，实际 {actual}"
            ),
            Self::DuplicateSnapshotId(id) => write!(f, "快照索引中已存在重复编号：{id}"),
            Self::SnapshotNotFound(id) => write!(f, "未找到编号为 {id} 的备份快照"),
            Self::ProjectMismatch { declared, actual } => {
                write!(f, "工程标识不匹配：期望 {declared}，实际 {actual}")
            }
            Self::ManifestCorrupted(msg) => write!(f, "备份清单损坏：{msg}"),
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "检测到时钟回退：上次时间戳 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
            ),
        }
    }
}

impl Error for BackupRetentionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BackupLifecycleState {
    Idle,
    DirtyPending,
    Debouncing,
    WritingSnapshot,
    VerifyingManifest,
    Committed,
    PrunePending,
    DiskProtected,
    RecoveryScanning,
    Recovered,
    Faulted,
}

impl BackupLifecycleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::DirtyPending => "dirty_pending",
            Self::Debouncing => "debouncing",
            Self::WritingSnapshot => "writing_snapshot",
            Self::VerifyingManifest => "verifying_manifest",
            Self::Committed => "committed",
            Self::PrunePending => "prune_pending",
            Self::DiskProtected => "disk_protected",
            Self::RecoveryScanning => "recovery_scanning",
            Self::Recovered => "recovered",
            Self::Faulted => "faulted",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        match self {
            Self::Idle => matches!(
                next,
                Self::DirtyPending | Self::RecoveryScanning | Self::DiskProtected | Self::Faulted
            ),
            Self::DirtyPending => matches!(
                next,
                Self::Debouncing
                    | Self::WritingSnapshot
                    | Self::Idle
                    | Self::DiskProtected
                    | Self::Faulted
            ),
            Self::Debouncing => matches!(
                next,
                Self::WritingSnapshot
                    | Self::DirtyPending
                    | Self::Idle
                    | Self::DiskProtected
                    | Self::Faulted
            ),
            Self::WritingSnapshot => matches!(
                next,
                Self::VerifyingManifest | Self::DiskProtected | Self::Faulted
            ),
            Self::VerifyingManifest => matches!(next, Self::Committed | Self::Faulted),
            Self::Committed => matches!(
                next,
                Self::PrunePending | Self::Idle | Self::DirtyPending | Self::Faulted
            ),
            Self::PrunePending => {
                matches!(next, Self::Idle | Self::DirtyPending | Self::Faulted)
            }
            Self::DiskProtected => matches!(
                next,
                Self::Idle | Self::DirtyPending | Self::RecoveryScanning | Self::Faulted
            ),
            Self::RecoveryScanning => matches!(next, Self::Recovered | Self::Idle | Self::Faulted),
            Self::Recovered => matches!(next, Self::Idle | Self::DirtyPending | Self::Faulted),
            Self::Faulted => matches!(next, Self::Idle | Self::RecoveryScanning),
        }
    }
}

impl fmt::Display for BackupLifecycleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetentionTier {
    Cold,
    Warm,
    Hot,
}

impl RetentionTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hot => "hot",
            Self::Warm => "warm",
            Self::Cold => "cold",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, BackupRetentionError> {
        match tag {
            "hot" => Ok(Self::Hot),
            "warm" => Ok(Self::Warm),
            "cold" => Ok(Self::Cold),
            _ => Err(BackupRetentionError::ManifestCorrupted(format!(
                "未知的保留层级：{tag}"
            ))),
        }
    }
}

impl fmt::Display for RetentionTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapshotTrigger {
    PeriodicTimer,
    DirtyDebounceFlush,
    MaxDeferForced,
    PreRiskyOperation,
    ManualCheckpoint,
    CrashRecoveryAnchor,
}

impl SnapshotTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PeriodicTimer => "periodic_timer",
            Self::DirtyDebounceFlush => "dirty_debounce_flush",
            Self::MaxDeferForced => "max_defer_forced",
            Self::PreRiskyOperation => "pre_risky_operation",
            Self::ManualCheckpoint => "manual_checkpoint",
            Self::CrashRecoveryAnchor => "crash_recovery_anchor",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, BackupRetentionError> {
        match tag {
            "periodic_timer" => Ok(Self::PeriodicTimer),
            "dirty_debounce_flush" => Ok(Self::DirtyDebounceFlush),
            "max_defer_forced" => Ok(Self::MaxDeferForced),
            "pre_risky_operation" => Ok(Self::PreRiskyOperation),
            "manual_checkpoint" => Ok(Self::ManualCheckpoint),
            "crash_recovery_anchor" => Ok(Self::CrashRecoveryAnchor),
            _ => Err(BackupRetentionError::ManifestCorrupted(format!(
                "未知的触发来源：{tag}"
            ))),
        }
    }

    pub fn priority_weight(self) -> u32 {
        match self {
            Self::PeriodicTimer => 10,
            Self::DirtyDebounceFlush => 20,
            Self::MaxDeferForced => 30,
            Self::PreRiskyOperation => 40,
            Self::ManualCheckpoint => 50,
            Self::CrashRecoveryAnchor => 60,
        }
    }
}

impl fmt::Display for SnapshotTrigger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapshotHealth {
    Verified,
    Unverified,
    ChecksumInvalid,
    MissingPayload,
    TruncatedPayload,
}

impl SnapshotHealth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified => "unverified",
            Self::ChecksumInvalid => "checksum_invalid",
            Self::MissingPayload => "missing_payload",
            Self::TruncatedPayload => "truncated_payload",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, BackupRetentionError> {
        match tag {
            "verified" => Ok(Self::Verified),
            "unverified" => Ok(Self::Unverified),
            "checksum_invalid" => Ok(Self::ChecksumInvalid),
            "missing_payload" => Ok(Self::MissingPayload),
            "truncated_payload" => Ok(Self::TruncatedPayload),
            _ => Err(BackupRetentionError::ManifestCorrupted(format!(
                "未知的快照健康状态：{tag}"
            ))),
        }
    }

    pub fn is_recoverable(self) -> bool {
        matches!(self, Self::Verified | Self::Unverified)
    }
}

impl fmt::Display for SnapshotHealth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRetentionPolicy {
    pub interval_ms: u64,
    pub debounce_window_ms: u64,
    pub max_debounce_defer_ms: u64,
    pub min_free_disk_bytes: u64,
    pub safety_margin_bytes: u64,
    pub hot_tier_capacity: usize,
    pub hot_tier_window_ms: u64,
    pub warm_tier_capacity: usize,
    pub warm_bucket_ms: u64,
    pub cold_tier_capacity: usize,
    pub cold_bucket_ms: u64,
    pub max_total_bytes: u64,
}

impl Default for BackupRetentionPolicy {
    fn default() -> Self {
        Self {
            interval_ms: 300_000,
            debounce_window_ms: 15_000,
            max_debounce_defer_ms: 600_000,
            min_free_disk_bytes: 512 * 1024 * 1024,
            safety_margin_bytes: 64 * 1024 * 1024,
            hot_tier_capacity: 8,
            hot_tier_window_ms: 3_600_000,
            warm_tier_capacity: 12,
            warm_bucket_ms: 1_800_000,
            cold_tier_capacity: 10,
            cold_bucket_ms: 86_400_000,
            max_total_bytes: 2 * 1024 * 1024 * 1024,
        }
    }
}

impl BackupRetentionPolicy {
    pub fn validate(&self) -> Result<(), BackupRetentionError> {
        if self.interval_ms == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "定时自动备份周期必须大于 0".to_string(),
            ));
        }
        if self.debounce_window_ms == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "脏状态防抖窗口必须大于 0".to_string(),
            ));
        }
        if self.max_debounce_defer_ms < self.debounce_window_ms {
            return Err(BackupRetentionError::InvalidConfig(
                "最大防抖顺延上限不能小于防抖窗口".to_string(),
            ));
        }
        if self.hot_tier_capacity == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "近期高频层容量必须大于 0".to_string(),
            ));
        }
        if self.hot_tier_window_ms == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "近期高频时间窗口必须大于 0".to_string(),
            ));
        }
        if self.warm_tier_capacity > 0 && self.warm_bucket_ms == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "启用中期稀疏层时分桶间隔必须大于 0".to_string(),
            ));
        }
        if self.cold_tier_capacity > 0 && self.cold_bucket_ms == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "启用历史归档层时分桶间隔必须大于 0".to_string(),
            ));
        }
        if self.warm_bucket_ms > 0 && self.cold_bucket_ms > 0 {
            if self.cold_bucket_ms < self.warm_bucket_ms {
                return Err(BackupRetentionError::InvalidConfig(
                    "历史归档层分桶间隔不能小于中期稀疏层分桶间隔".to_string(),
                ));
            }
        }
        if self.max_total_bytes == 0 {
            return Err(BackupRetentionError::InvalidConfig(
                "备份总空间上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn required_disk_bytes(&self, estimated_snapshot_bytes: u64) -> u64 {
        self.min_free_disk_bytes
            .saturating_add(self.safety_margin_bytes)
            .saturating_add(estimated_snapshot_bytes)
    }

    pub fn check_disk_headroom(
        &self,
        available_bytes: u64,
        estimated_snapshot_bytes: u64,
    ) -> Result<(), BackupRetentionError> {
        let required_bytes = self.required_disk_bytes(estimated_snapshot_bytes);
        if available_bytes < required_bytes {
            return Err(BackupRetentionError::InsufficientDiskSpace {
                available_bytes,
                required_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRecord {
    pub snapshot_id: u64,
    pub project_id: String,
    pub created_at_ms: u64,
    pub edit_revision: u64,
    pub byte_size: u64,
    pub payload_checksum: u64,
    pub manifest_checksum: u64,
    pub trigger: SnapshotTrigger,
    pub tier: RetentionTier,
    pub health: SnapshotHealth,
    pub pinned: bool,
    pub clean_shutdown_after: bool,
    pub relative_path: String,
}

impl SnapshotRecord {
    pub fn seal(mut self) -> Self {
        self.manifest_checksum = compute_manifest_checksum(&self);
        self
    }

    pub fn canonical_manifest_payload(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{:016x}|{}|{}|{}|{}|{}|{}",
            self.snapshot_id,
            escape_field(&self.project_id),
            self.created_at_ms,
            self.edit_revision,
            self.byte_size,
            self.payload_checksum,
            self.trigger.as_str(),
            self.tier.as_str(),
            self.health.as_str(),
            if self.pinned { "1" } else { "0" },
            if self.clean_shutdown_after { "1" } else { "0" },
            escape_field(&self.relative_path),
        )
    }
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn compute_manifest_checksum(record: &SnapshotRecord) -> u64 {
    compute_fnv1a64(record.canonical_manifest_payload().as_bytes())
}

pub fn verify_snapshot_integrity(
    record: &SnapshotRecord,
    payload: &[u8],
) -> Result<(), BackupRetentionError> {
    let computed_manifest = compute_manifest_checksum(record);
    if record.manifest_checksum != computed_manifest {
        return Err(BackupRetentionError::ChecksumMismatch {
            snapshot_id: record.snapshot_id,
            declared: record.manifest_checksum,
            actual: computed_manifest,
        });
    }
    let actual_size = payload.len() as u64;
    if actual_size != record.byte_size {
        return Err(BackupRetentionError::SizeMismatch {
            snapshot_id: record.snapshot_id,
            declared: record.byte_size,
            actual: actual_size,
        });
    }
    let actual_checksum = compute_fnv1a64(payload);
    if actual_checksum != record.payload_checksum {
        return Err(BackupRetentionError::ChecksumMismatch {
            snapshot_id: record.snapshot_id,
            declared: record.payload_checksum,
            actual: actual_checksum,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleDecision {
    WaitClean,
    WaitInterval {
        remaining_ms: u64,
    },
    WaitDebounce {
        remaining_ms: u64,
    },
    TriggerBackup {
        trigger: SnapshotTrigger,
    },
    BlockedLowDisk {
        available_bytes: u64,
        required_bytes: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupScheduler {
    pub state: BackupLifecycleState,
    pub last_backup_ms: Option<u64>,
    pub first_dirty_ms: Option<u64>,
    pub last_dirty_ms: Option<u64>,
    pub dirty_revision: u64,
    pub last_backed_up_revision: u64,
    pub now_ms: u64,
    pub last_error: Option<String>,
}

impl BackupScheduler {
    pub fn new(start_ms: u64, initial_revision: u64) -> Self {
        Self {
            state: BackupLifecycleState::Idle,
            last_backup_ms: None,
            first_dirty_ms: None,
            last_dirty_ms: None,
            dirty_revision: initial_revision,
            last_backed_up_revision: initial_revision,
            now_ms: start_ms,
            last_error: None,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty_revision > self.last_backed_up_revision
    }

    fn advance_clock(&mut self, at_ms: u64) -> Result<(), BackupRetentionError> {
        if at_ms < self.now_ms {
            return Err(BackupRetentionError::ClockRegression {
                previous_ms: self.now_ms,
                current_ms: at_ms,
            });
        }
        self.now_ms = at_ms;
        Ok(())
    }

    pub fn transition_to(
        &mut self,
        next: BackupLifecycleState,
    ) -> Result<BackupLifecycleState, BackupRetentionError> {
        if !self.state.can_transition_to(next) {
            return Err(BackupRetentionError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(self.state)
    }

    pub fn mark_dirty(&mut self, at_ms: u64, revision: u64) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        if revision > self.dirty_revision {
            self.dirty_revision = revision;
        }
        if self.is_dirty() {
            if self.first_dirty_ms.is_none() {
                self.first_dirty_ms = Some(at_ms);
            }
            self.last_dirty_ms = Some(at_ms);
            if matches!(
                self.state,
                BackupLifecycleState::Idle
                    | BackupLifecycleState::Committed
                    | BackupLifecycleState::PrunePending
                    | BackupLifecycleState::DiskProtected
                    | BackupLifecycleState::Recovered
            ) {
                self.transition_to(BackupLifecycleState::DirtyPending)?;
            }
            if self.state == BackupLifecycleState::DirtyPending {
                self.transition_to(BackupLifecycleState::Debouncing)?;
            }
        }
        Ok(())
    }

    pub fn mark_clean_saved(
        &mut self,
        at_ms: u64,
        revision: u64,
    ) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        if revision >= self.dirty_revision {
            self.dirty_revision = revision;
            self.last_backed_up_revision = revision;
            self.first_dirty_ms = None;
            self.last_dirty_ms = None;
            if matches!(
                self.state,
                BackupLifecycleState::DirtyPending | BackupLifecycleState::Debouncing
            ) {
                self.transition_to(BackupLifecycleState::Idle)?;
            }
        }
        Ok(())
    }

    pub fn evaluate_schedule(
        &self,
        policy: &BackupRetentionPolicy,
        at_ms: u64,
        estimated_snapshot_bytes: u64,
        available_disk_bytes: u64,
    ) -> Result<ScheduleDecision, BackupRetentionError> {
        policy.validate()?;
        if at_ms < self.now_ms {
            return Err(BackupRetentionError::ClockRegression {
                previous_ms: self.now_ms,
                current_ms: at_ms,
            });
        }
        if !self.is_dirty() {
            return Ok(ScheduleDecision::WaitClean);
        }
        let required_bytes = policy.required_disk_bytes(estimated_snapshot_bytes);
        if available_disk_bytes < required_bytes {
            return Ok(ScheduleDecision::BlockedLowDisk {
                available_bytes: available_disk_bytes,
                required_bytes,
            });
        }

        let first_dirty = match self.first_dirty_ms {
            Some(ts) => ts,
            None => at_ms,
        };
        let last_dirty = match self.last_dirty_ms {
            Some(ts) => ts,
            None => at_ms,
        };
        let defer_elapsed = at_ms.saturating_sub(first_dirty);
        if defer_elapsed >= policy.max_debounce_defer_ms {
            return Ok(ScheduleDecision::TriggerBackup {
                trigger: SnapshotTrigger::MaxDeferForced,
            });
        }

        let debounce_elapsed = at_ms.saturating_sub(last_dirty);
        if debounce_elapsed < policy.debounce_window_ms {
            return Ok(ScheduleDecision::WaitDebounce {
                remaining_ms: policy.debounce_window_ms.saturating_sub(debounce_elapsed),
            });
        }

        if let Some(last_backup) = self.last_backup_ms {
            let interval_elapsed = at_ms.saturating_sub(last_backup);
            if interval_elapsed < policy.interval_ms {
                return Ok(ScheduleDecision::WaitInterval {
                    remaining_ms: policy.interval_ms.saturating_sub(interval_elapsed),
                });
            }
            return Ok(ScheduleDecision::TriggerBackup {
                trigger: SnapshotTrigger::PeriodicTimer,
            });
        }

        Ok(ScheduleDecision::TriggerBackup {
            trigger: SnapshotTrigger::DirtyDebounceFlush,
        })
    }

    pub fn begin_write(
        &mut self,
        policy: &BackupRetentionPolicy,
        at_ms: u64,
        estimated_snapshot_bytes: u64,
        available_disk_bytes: u64,
    ) -> Result<(), BackupRetentionError> {
        policy.validate()?;
        self.advance_clock(at_ms)?;
        if let Err(err) = policy.check_disk_headroom(available_disk_bytes, estimated_snapshot_bytes)
        {
            self.last_error = Some(err.to_string());
            let _ = self.transition_to(BackupLifecycleState::DiskProtected);
            return Err(err);
        }
        self.transition_to(BackupLifecycleState::WritingSnapshot)?;
        self.last_error = None;
        Ok(())
    }

    pub fn begin_verify(&mut self, at_ms: u64) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        self.transition_to(BackupLifecycleState::VerifyingManifest)?;
        Ok(())
    }

    pub fn commit_snapshot(
        &mut self,
        at_ms: u64,
        backed_up_revision: u64,
    ) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        self.transition_to(BackupLifecycleState::Committed)?;
        self.last_backup_ms = Some(at_ms);
        if backed_up_revision > self.last_backed_up_revision {
            self.last_backed_up_revision = backed_up_revision;
        }
        if !self.is_dirty() {
            self.first_dirty_ms = None;
            self.last_dirty_ms = None;
        }
        self.last_error = None;
        Ok(())
    }

    pub fn finish_prune(&mut self, at_ms: u64) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        self.transition_to(BackupLifecycleState::PrunePending)?;
        if self.is_dirty() {
            self.transition_to(BackupLifecycleState::DirtyPending)?;
        } else {
            self.transition_to(BackupLifecycleState::Idle)?;
        }
        Ok(())
    }

    pub fn record_fault(&mut self, at_ms: u64, reason: impl Into<String>) {
        if at_ms >= self.now_ms {
            self.now_ms = at_ms;
        }
        self.last_error = Some(reason.into());
        self.state = BackupLifecycleState::Faulted;
    }

    pub fn begin_recovery_scan(&mut self, at_ms: u64) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        self.transition_to(BackupLifecycleState::RecoveryScanning)?;
        Ok(())
    }

    pub fn complete_recovery(
        &mut self,
        at_ms: u64,
        restored_revision: u64,
    ) -> Result<(), BackupRetentionError> {
        self.advance_clock(at_ms)?;
        self.transition_to(BackupLifecycleState::Recovered)?;
        self.dirty_revision = restored_revision;
        self.last_backed_up_revision = restored_revision;
        self.first_dirty_ms = None;
        self.last_dirty_ms = None;
        self.last_error = None;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionPlan {
    pub keep_ids: BTreeSet<u64>,
    pub evict_ids: Vec<u64>,
    pub tier_assignments: BTreeMap<u64, RetentionTier>,
    pub retained_bytes: u64,
    pub reclaimed_bytes: u64,
}

fn candidate_better(a: &SnapshotRecord, b: &SnapshotRecord) -> bool {
    let a_verified = u8::from(a.health == SnapshotHealth::Verified);
    let b_verified = u8::from(b.health == SnapshotHealth::Verified);
    (
        a_verified,
        a.created_at_ms,
        a.edit_revision,
        a.trigger.priority_weight(),
        a.snapshot_id,
    ) > (
        b_verified,
        b.created_at_ms,
        b.edit_revision,
        b.trigger.priority_weight(),
        b.snapshot_id,
    )
}

pub fn plan_ring_retention(
    records: &[SnapshotRecord],
    policy: &BackupRetentionPolicy,
    now_ms: u64,
) -> Result<RetentionPlan, BackupRetentionError> {
    policy.validate()?;
    let mut by_id: BTreeMap<u64, &SnapshotRecord> = BTreeMap::new();
    for record in records {
        if by_id.insert(record.snapshot_id, record).is_some() {
            return Err(BackupRetentionError::DuplicateSnapshotId(
                record.snapshot_id,
            ));
        }
    }

    let mut keep_ids = BTreeSet::new();
    let mut tier_assignments = BTreeMap::new();
    let mut retained_bytes: u64 = 0;

    let mut hot_candidates: Vec<&SnapshotRecord> = Vec::new();
    let mut warm_buckets: BTreeMap<u64, &SnapshotRecord> = BTreeMap::new();
    let mut cold_buckets: BTreeMap<u64, &SnapshotRecord> = BTreeMap::new();

    for record in by_id.values().copied() {
        if record.pinned {
            keep_ids.insert(record.snapshot_id);
            tier_assignments.insert(record.snapshot_id, RetentionTier::Hot);
            retained_bytes = retained_bytes.saturating_add(record.byte_size);
            continue;
        }
        let age_ms = now_ms.saturating_sub(record.created_at_ms);
        if age_ms <= policy.hot_tier_window_ms {
            hot_candidates.push(record);
        } else if policy.warm_tier_capacity > 0 {
            let bucket = record.created_at_ms / policy.warm_bucket_ms;
            if let Some(existing) = warm_buckets.get(&bucket).copied() {
                if candidate_better(record, existing) {
                    warm_buckets.insert(bucket, record);
                }
            } else {
                warm_buckets.insert(bucket, record);
            }
        } else if policy.cold_tier_capacity > 0 {
            let bucket = record.created_at_ms / policy.cold_bucket_ms;
            if let Some(existing) = cold_buckets.get(&bucket).copied() {
                if candidate_better(record, existing) {
                    cold_buckets.insert(bucket, record);
                }
            } else {
                cold_buckets.insert(bucket, record);
            }
        }
    }

    hot_candidates.sort_by(|a, b| {
        (b.created_at_ms, b.edit_revision, b.snapshot_id).cmp(&(
            a.created_at_ms,
            a.edit_revision,
            a.snapshot_id,
        ))
    });

    for (idx, record) in hot_candidates.into_iter().enumerate() {
        if idx < policy.hot_tier_capacity {
            keep_ids.insert(record.snapshot_id);
            tier_assignments.insert(record.snapshot_id, RetentionTier::Hot);
            retained_bytes = retained_bytes.saturating_add(record.byte_size);
        } else if policy.warm_tier_capacity > 0 {
            let bucket = record.created_at_ms / policy.warm_bucket_ms;
            if let Some(existing) = warm_buckets.get(&bucket).copied() {
                if candidate_better(record, existing) {
                    warm_buckets.insert(bucket, record);
                }
            } else {
                warm_buckets.insert(bucket, record);
            }
        } else if policy.cold_tier_capacity > 0 {
            let bucket = record.created_at_ms / policy.cold_bucket_ms;
            if let Some(existing) = cold_buckets.get(&bucket).copied() {
                if candidate_better(record, existing) {
                    cold_buckets.insert(bucket, record);
                }
            } else {
                cold_buckets.insert(bucket, record);
            }
        }
    }

    let mut warm_selected: Vec<&SnapshotRecord> = warm_buckets.into_values().collect();
    warm_selected.sort_by(|a, b| {
        (b.created_at_ms, b.edit_revision, b.snapshot_id).cmp(&(
            a.created_at_ms,
            a.edit_revision,
            a.snapshot_id,
        ))
    });
    for (idx, record) in warm_selected.into_iter().enumerate() {
        if idx < policy.warm_tier_capacity {
            keep_ids.insert(record.snapshot_id);
            tier_assignments.insert(record.snapshot_id, RetentionTier::Warm);
            retained_bytes = retained_bytes.saturating_add(record.byte_size);
        } else if policy.cold_tier_capacity > 0 {
            let bucket = record.created_at_ms / policy.cold_bucket_ms;
            if let Some(existing) = cold_buckets.get(&bucket).copied() {
                if candidate_better(record, existing) {
                    cold_buckets.insert(bucket, record);
                }
            } else {
                cold_buckets.insert(bucket, record);
            }
        }
    }

    let mut cold_selected: Vec<&SnapshotRecord> = cold_buckets.into_values().collect();
    cold_selected.sort_by(|a, b| {
        (b.created_at_ms, b.edit_revision, b.snapshot_id).cmp(&(
            a.created_at_ms,
            a.edit_revision,
            a.snapshot_id,
        ))
    });
    for record in cold_selected.into_iter().take(policy.cold_tier_capacity) {
        keep_ids.insert(record.snapshot_id);
        tier_assignments.insert(record.snapshot_id, RetentionTier::Cold);
        retained_bytes = retained_bytes.saturating_add(record.byte_size);
    }

    if retained_bytes > policy.max_total_bytes {
        let mut trim_order: Vec<&SnapshotRecord> = keep_ids
            .iter()
            .filter_map(|id| by_id.get(id).copied())
            .filter(|rec| !rec.pinned)
            .collect();
        trim_order.sort_by(|a, b| {
            let ta = match tier_assignments.get(&a.snapshot_id) {
                Some(tier) => *tier,
                None => RetentionTier::Cold,
            };
            let tb = match tier_assignments.get(&b.snapshot_id) {
                Some(tier) => *tier,
                None => RetentionTier::Cold,
            };
            (ta, a.created_at_ms, a.edit_revision, a.snapshot_id).cmp(&(
                tb,
                b.created_at_ms,
                b.edit_revision,
                b.snapshot_id,
            ))
        });
        for rec in trim_order {
            if retained_bytes <= policy.max_total_bytes {
                break;
            }
            keep_ids.remove(&rec.snapshot_id);
            tier_assignments.remove(&rec.snapshot_id);
            retained_bytes = retained_bytes.saturating_sub(rec.byte_size);
        }
    }

    let mut evict_ids = Vec::new();
    let mut reclaimed_bytes: u64 = 0;
    for (id, rec) in &by_id {
        if !keep_ids.contains(id) {
            evict_ids.push(*id);
            reclaimed_bytes = reclaimed_bytes.saturating_add(rec.byte_size);
        }
    }

    Ok(RetentionPlan {
        keep_ids,
        evict_ids,
        tier_assignments,
        retained_bytes,
        reclaimed_bytes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryCandidate {
    pub snapshot_id: u64,
    pub created_at_ms: u64,
    pub edit_revision: u64,
    pub tier: RetentionTier,
    pub health: SnapshotHealth,
    pub trigger: SnapshotTrigger,
    pub newer_than_clean: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecoveryIndex {
    pub project_id: String,
    pub schema_version: u32,
    pub next_snapshot_id: u64,
    pub entries: BTreeMap<u64, SnapshotRecord>,
}

impl BackupRecoveryIndex {
    pub fn new(project_id: impl Into<String>) -> Result<Self, BackupRetentionError> {
        let project_id = project_id.into();
        if project_id.trim().is_empty() {
            return Err(BackupRetentionError::InvalidConfig(
                "工程标识不能为空".to_string(),
            ));
        }
        Ok(Self {
            project_id,
            schema_version: MANIFEST_SCHEMA_VERSION,
            next_snapshot_id: 1,
            entries: BTreeMap::new(),
        })
    }

    pub fn insert_verified(&mut self, record: SnapshotRecord) -> Result<(), BackupRetentionError> {
        if record.project_id != self.project_id {
            return Err(BackupRetentionError::ProjectMismatch {
                declared: self.project_id.clone(),
                actual: record.project_id,
            });
        }
        let computed_checksum = compute_manifest_checksum(&record);
        if record.manifest_checksum != computed_checksum {
            return Err(BackupRetentionError::ChecksumMismatch {
                snapshot_id: record.snapshot_id,
                declared: record.manifest_checksum,
                actual: computed_checksum,
            });
        }
        if self.entries.contains_key(&record.snapshot_id) {
            return Err(BackupRetentionError::DuplicateSnapshotId(
                record.snapshot_id,
            ));
        }
        if record.snapshot_id >= self.next_snapshot_id {
            self.next_snapshot_id = record.snapshot_id.saturating_add(1);
        }
        self.entries.insert(record.snapshot_id, record);
        Ok(())
    }

    pub fn remove(&mut self, snapshot_id: u64) -> Result<SnapshotRecord, BackupRetentionError> {
        self.entries
            .remove(&snapshot_id)
            .ok_or(BackupRetentionError::SnapshotNotFound(snapshot_id))
    }

    pub fn verify_all(
        &self,
        payloads: &BTreeMap<u64, Vec<u8>>,
    ) -> BTreeMap<u64, Result<(), BackupRetentionError>> {
        let mut results = BTreeMap::new();
        for (id, record) in &self.entries {
            let outcome = match payloads.get(id) {
                Some(bytes) => verify_snapshot_integrity(record, bytes),
                None => Err(BackupRetentionError::SnapshotNotFound(*id)),
            };
            results.insert(*id, outcome);
        }
        results
    }

    pub fn rank_recovery_candidates(&self, last_clean_revision: u64) -> Vec<RecoveryCandidate> {
        let mut records: Vec<&SnapshotRecord> = self
            .entries
            .values()
            .filter(|rec| rec.health.is_recoverable() && rec.byte_size > 0)
            .collect();

        records.sort_by(|a, b| {
            let a_verified = u8::from(a.health == SnapshotHealth::Verified);
            let b_verified = u8::from(b.health == SnapshotHealth::Verified);
            let a_newer = u8::from(a.edit_revision > last_clean_revision);
            let b_newer = u8::from(b.edit_revision > last_clean_revision);
            let a_dirty_crash = u8::from(!a.clean_shutdown_after);
            let b_dirty_crash = u8::from(!b.clean_shutdown_after);
            (
                b_verified,
                b_newer,
                b.edit_revision,
                b_dirty_crash,
                b.created_at_ms,
                b.trigger.priority_weight(),
                b.snapshot_id,
            )
                .cmp(&(
                    a_verified,
                    a_newer,
                    a.edit_revision,
                    a_dirty_crash,
                    a.created_at_ms,
                    a.trigger.priority_weight(),
                    a.snapshot_id,
                ))
        });

        records
            .into_iter()
            .map(|rec| {
                let newer_than_clean = rec.edit_revision > last_clean_revision;
                let reason = if rec.health == SnapshotHealth::Verified && newer_than_clean {
                    "已校验完整性且包含未保存修订".to_string()
                } else if rec.health == SnapshotHealth::Verified {
                    "已校验完整性的历史回退点".to_string()
                } else if newer_than_clean {
                    "未校验但包含较新修订，需恢复前二次核验".to_string()
                } else {
                    "未校验的历史备份候选".to_string()
                };
                RecoveryCandidate {
                    snapshot_id: rec.snapshot_id,
                    created_at_ms: rec.created_at_ms,
                    edit_revision: rec.edit_revision,
                    tier: rec.tier,
                    health: rec.health,
                    trigger: rec.trigger,
                    newer_than_clean,
                    reason,
                }
            })
            .collect()
    }

    pub fn apply_retention(
        &mut self,
        policy: &BackupRetentionPolicy,
        now_ms: u64,
    ) -> Result<RetentionPlan, BackupRetentionError> {
        let records: Vec<SnapshotRecord> = self.entries.values().cloned().collect();
        let plan = plan_ring_retention(&records, policy, now_ms)?;
        for evicted in &plan.evict_ids {
            self.entries.remove(evicted);
        }
        for (id, tier) in &plan.tier_assignments {
            if let Some(record) = self.entries.get_mut(id) {
                if record.tier != *tier {
                    record.tier = *tier;
                    record.manifest_checksum = compute_manifest_checksum(record);
                }
            }
        }
        Ok(plan)
    }

    pub fn serialize_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "{MANIFEST_HEADER_PREFIX}|{}|{}|{}",
            self.schema_version,
            escape_field(&self.project_id),
            self.next_snapshot_id
        ));
        for record in self.entries.values() {
            lines.push(format!(
                "ENTRY|{:016x}|{}",
                record.manifest_checksum,
                record.canonical_manifest_payload()
            ));
        }
        let body = lines.join("\n");
        let index_checksum = compute_fnv1a64(body.as_bytes());
        format!("{body}\nINDEX_CHECKSUM|{index_checksum:016x}")
    }

    pub fn parse_manifest(text: &str) -> Result<Self, BackupRetentionError> {
        let raw_lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
        if raw_lines.len() < 2 {
            return Err(BackupRetentionError::ManifestCorrupted(
                "清单行数不足".to_string(),
            ));
        }
        let checksum_line = raw_lines[raw_lines.len() - 1];
        let body_lines = &raw_lines[..raw_lines.len() - 1];
        let declared_index_hex =
            checksum_line
                .strip_prefix("INDEX_CHECKSUM|")
                .ok_or_else(|| {
                    BackupRetentionError::ManifestCorrupted("缺少清单总校验和".to_string())
                })?;
        let declared_index_checksum =
            u64::from_str_radix(declared_index_hex, 16).map_err(|_| {
                BackupRetentionError::ManifestCorrupted("清单总校验和格式非法".to_string())
            })?;
        let actual_index_checksum = compute_fnv1a64(body_lines.join("\n").as_bytes());
        if declared_index_checksum != actual_index_checksum {
            return Err(BackupRetentionError::ManifestCorrupted(
                "清单总校验和核验失败".to_string(),
            ));
        }

        let header_parts: Vec<&str> = body_lines[0].split('|').collect();
        if header_parts.len() != 4 || header_parts[0] != MANIFEST_HEADER_PREFIX {
            return Err(BackupRetentionError::ManifestCorrupted(
                "清单头格式非法".to_string(),
            ));
        }
        let schema_version: u32 = header_parts[1]
            .parse()
            .map_err(|_| BackupRetentionError::ManifestCorrupted("清单版本号非法".to_string()))?;
        if schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(BackupRetentionError::ManifestCorrupted(format!(
                "不支持的清单版本：{schema_version}"
            )));
        }
        let project_id = unescape_field(header_parts[2])?;
        let next_snapshot_id: u64 = header_parts[3].parse().map_err(|_| {
            BackupRetentionError::ManifestCorrupted("下一个快照编号非法".to_string())
        })?;

        let mut index = Self::new(project_id)?;
        index.next_snapshot_id = next_snapshot_id;

        for line in &body_lines[1..] {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 14 || parts[0] != "ENTRY" {
                return Err(BackupRetentionError::ManifestCorrupted(
                    "快照条目字段数量非法".to_string(),
                ));
            }
            let manifest_checksum = u64::from_str_radix(parts[1], 16).map_err(|_| {
                BackupRetentionError::ManifestCorrupted("条目校验和非法".to_string())
            })?;
            let snapshot_id: u64 = parts[2]
                .parse()
                .map_err(|_| BackupRetentionError::ManifestCorrupted("快照编号非法".to_string()))?;
            let entry_project_id = unescape_field(parts[3])?;
            let created_at_ms: u64 = parts[4].parse().map_err(|_| {
                BackupRetentionError::ManifestCorrupted("创建时间戳非法".to_string())
            })?;
            let edit_revision: u64 = parts[5]
                .parse()
                .map_err(|_| BackupRetentionError::ManifestCorrupted("修订号非法".to_string()))?;
            let byte_size: u64 = parts[6]
                .parse()
                .map_err(|_| BackupRetentionError::ManifestCorrupted("字节大小非法".to_string()))?;
            let payload_checksum = u64::from_str_radix(parts[7], 16).map_err(|_| {
                BackupRetentionError::ManifestCorrupted("载荷校验和非法".to_string())
            })?;
            let trigger = SnapshotTrigger::from_tag(parts[8])?;
            let tier = RetentionTier::from_tag(parts[9])?;
            let health = SnapshotHealth::from_tag(parts[10])?;
            let pinned = parse_bool_flag(parts[11], "固定标记")?;
            let clean_shutdown_after = parse_bool_flag(parts[12], "正常退出标记")?;
            let relative_path = unescape_field(parts[13])?;

            let record = SnapshotRecord {
                snapshot_id,
                project_id: entry_project_id,
                created_at_ms,
                edit_revision,
                byte_size,
                payload_checksum,
                manifest_checksum,
                trigger,
                tier,
                health,
                pinned,
                clean_shutdown_after,
                relative_path,
            };
            index.insert_verified(record)?;
        }

        if index.next_snapshot_id < next_snapshot_id {
            index.next_snapshot_id = next_snapshot_id;
        }
        Ok(index)
    }
}

fn parse_bool_flag(raw: &str, label: &str) -> Result<bool, BackupRetentionError> {
    match raw {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(BackupRetentionError::ManifestCorrupted(format!(
            "{label}值非法：{raw}"
        ))),
    }
}

fn escape_field(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('|', "\\p")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape_field(value: &str) -> Result<String, BackupRetentionError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                _ => {
                    return Err(BackupRetentionError::ManifestCorrupted(
                        "字段转义序列非法".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
