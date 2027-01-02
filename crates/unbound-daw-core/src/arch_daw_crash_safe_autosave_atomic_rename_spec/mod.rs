use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_offset() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0000_0100_0000_01b3
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime = fnv1a_prime();
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_update(fnv1a_offset(), bytes)
}

fn manifest_magic() -> &'static str {
    "ARCH_DAW_AUTOSAVE_ATOMIC_RENAME_V1"
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutosaveError {
    EmptyPath,
    InvalidPath {
        path: String,
        reason_zh: String,
    },
    ActiveTxnExists {
        active_txn_id: u64,
    },
    TxnNotFound {
        txn_id: u64,
    },
    InvalidStateTransition {
        txn_id: u64,
        from: TxnState,
        to: TxnState,
    },
    PayloadTooLarge {
        actual_bytes: u64,
        max_bytes: u64,
    },
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },
    ClockRegression {
        previous_secs: u64,
        current_secs: u64,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    TempFileMissing {
        temp_name: String,
    },
    TempFileUnsynced {
        temp_name: String,
    },
    BackupMissing {
        backup_name: String,
    },
    JournalTampered {
        seq: u64,
        expected: u64,
        actual: u64,
    },
    PolicyInvalid {
        reason_zh: String,
    },
    ManifestInvalid {
        reason_zh: String,
    },
    RecoveryFailed {
        reason_zh: String,
    },
}

impl AutosaveError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyPath => "E_AUTOSAVE_EMPTY_PATH",
            Self::InvalidPath { .. } => "E_AUTOSAVE_INVALID_PATH",
            Self::ActiveTxnExists { .. } => "E_AUTOSAVE_ACTIVE_TXN",
            Self::TxnNotFound { .. } => "E_AUTOSAVE_TXN_NOT_FOUND",
            Self::InvalidStateTransition { .. } => "E_AUTOSAVE_INVALID_TRANSITION",
            Self::PayloadTooLarge { .. } => "E_AUTOSAVE_PAYLOAD_TOO_LARGE",
            Self::InsufficientDiskSpace { .. } => "E_AUTOSAVE_DISK_SPACE",
            Self::ClockRegression { .. } => "E_AUTOSAVE_CLOCK_REGRESSION",
            Self::ChecksumMismatch { .. } => "E_AUTOSAVE_CHECKSUM_MISMATCH",
            Self::TempFileMissing { .. } => "E_AUTOSAVE_TEMP_MISSING",
            Self::TempFileUnsynced { .. } => "E_AUTOSAVE_TEMP_UNSYNCED",
            Self::BackupMissing { .. } => "E_AUTOSAVE_BACKUP_MISSING",
            Self::JournalTampered { .. } => "E_AUTOSAVE_JOURNAL_TAMPERED",
            Self::PolicyInvalid { .. } => "E_AUTOSAVE_POLICY_INVALID",
            Self::ManifestInvalid { .. } => "E_AUTOSAVE_MANIFEST_INVALID",
            Self::RecoveryFailed { .. } => "E_AUTOSAVE_RECOVERY_FAILED",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyPath => String::from("自动保存目标路径不能为空"),
            Self::InvalidPath { path, reason_zh } => {
                format!("自动保存路径非法（{}）：{}", path, reason_zh)
            }
            Self::ActiveTxnExists { active_txn_id } => {
                format!("已存在进行中的自动保存事务 #{}", active_txn_id)
            }
            Self::TxnNotFound { txn_id } => {
                format!("未找到编号为 #{} 的自动保存事务", txn_id)
            }
            Self::InvalidStateTransition { txn_id, from, to } => {
                format!(
                    "事务 #{} 状态迁移非法：不能从「{}」迁移至「{}」",
                    txn_id,
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::PayloadTooLarge {
                actual_bytes,
                max_bytes,
            } => {
                format!(
                    "自动保存载荷超过上限：当前 {} 字节，最大允许 {} 字节",
                    actual_bytes, max_bytes
                )
            }
            Self::InsufficientDiskSpace {
                required_bytes,
                available_bytes,
            } => {
                format!(
                    "磁盘可用空间不足：需要 {} 字节，当前仅余 {} 字节",
                    required_bytes, available_bytes
                )
            }
            Self::ClockRegression {
                previous_secs,
                current_secs,
            } => {
                format!(
                    "事务时间戳发生回退：上一时刻 {} 秒，当前 {} 秒",
                    previous_secs, current_secs
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                format!(
                    "数据校验和不匹配：预期 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::TempFileMissing { temp_name } => {
                format!("缺少临时写入文件：{}", temp_name)
            }
            Self::TempFileUnsynced { temp_name } => {
                format!(
                    "临时文件尚未完成刷盘同步，拒绝执行原子重命名：{}",
                    temp_name
                )
            }
            Self::BackupMissing { backup_name } => {
                format!("未找到指定的备份文件：{}", backup_name)
            }
            Self::JournalTampered {
                seq,
                expected,
                actual,
            } => {
                format!(
                    "预写日志哈希链异常（序号 {}）：预期 {:#018x}，实际 {:#018x}",
                    seq, expected, actual
                )
            }
            Self::PolicyInvalid { reason_zh } => {
                format!("自动保存策略配置非法：{}", reason_zh)
            }
            Self::ManifestInvalid { reason_zh } => {
                format!("审计清单校验失败：{}", reason_zh)
            }
            Self::RecoveryFailed { reason_zh } => {
                format!("崩溃恢复执行失败：{}", reason_zh)
            }
        }
    }
}

impl fmt::Display for AutosaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for AutosaveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TxnState {
    Prepared,
    TempWritten,
    TempSynced,
    BackupRotated,
    Renamed,
    DirSynced,
    Committed,
    RolledBack,
    Failed,
    Recovered,
}

impl TxnState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Committed | Self::RolledBack | Self::Failed | Self::Recovered
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Prepared => "已准备",
            Self::TempWritten => "临时文件已写入",
            Self::TempSynced => "临时文件已刷盘",
            Self::BackupRotated => "旧备份已轮转",
            Self::Renamed => "已原子重命名",
            Self::DirSynced => "父目录已刷盘",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
            Self::Failed => "已失败",
            Self::Recovered => "已崩溃恢复",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Prepared, Self::TempWritten | Self::RolledBack | Self::Failed) => true,
            (
                Self::TempWritten,
                Self::TempWritten | Self::TempSynced | Self::RolledBack | Self::Failed,
            ) => true,
            (
                Self::TempSynced,
                Self::BackupRotated | Self::Renamed | Self::RolledBack | Self::Failed,
            ) => true,
            (Self::BackupRotated, Self::Renamed | Self::RolledBack | Self::Failed) => true,
            (Self::Renamed, Self::DirSynced | Self::Committed | Self::Failed) => true,
            (Self::DirSynced, Self::Committed | Self::Failed) => true,
            (Self::Failed, Self::Recovered | Self::RolledBack) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DurabilityLevel {
    OsBuffered,
    FileSyncOnly,
    FileAndDirSync,
    FullBarrierWithJournal,
}

impl DurabilityLevel {
    pub fn requires_file_sync(self) -> bool {
        !matches!(self, Self::OsBuffered)
    }

    pub fn requires_dir_sync(self) -> bool {
        matches!(self, Self::FileAndDirSync | Self::FullBarrierWithJournal)
    }

    pub fn requires_journal(self) -> bool {
        matches!(self, Self::FullBarrierWithJournal)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OsBuffered => "仅操作系统缓冲",
            Self::FileSyncOnly => "仅临时文件刷盘",
            Self::FileAndDirSync => "临时文件与父目录双刷盘",
            Self::FullBarrierWithJournal => "全屏障刷盘加预写日志",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenameSemantics {
    PosixAtomicReplace,
    WindowsReplaceFile,
    CopyFallbackNonAtomic,
}

impl RenameSemantics {
    pub fn is_atomic(self) -> bool {
        !matches!(self, Self::CopyFallbackNonAtomic)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PosixAtomicReplace => "POSIX 原子替换重命名",
            Self::WindowsReplaceFile => "Windows ReplaceFile 替换",
            Self::CopyFallbackNonAtomic => "非原子复制回退",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrashPoint {
    BeforeTempWrite,
    DuringTempWrite,
    AfterTempWrite,
    AfterTempSync,
    BeforeBackupRotate,
    AfterBackupRotate,
    BeforeRename,
    AfterRename,
    AfterDirSync,
}

impl CrashPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeforeTempWrite => "写入临时文件前",
            Self::DuringTempWrite => "写入临时文件中途",
            Self::AfterTempWrite => "写入临时文件后未刷盘",
            Self::AfterTempSync => "临时文件刷盘后",
            Self::BeforeBackupRotate => "备份轮转前",
            Self::AfterBackupRotate => "备份轮转后",
            Self::BeforeRename => "原子重命名前",
            Self::AfterRename => "原子重命名后未刷目录",
            Self::AfterDirSync => "父目录刷盘后未提交",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryAction {
    NoActionNeeded,
    DiscardIncompleteTemp,
    KeepOriginalDiscardTemp,
    PromoteVerifiedTemp,
    RestoreFromBackup,
    FinalizeCommittedRename,
    ManualInterventionRequired,
}

impl RecoveryAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoActionNeeded => "无需恢复",
            Self::DiscardIncompleteTemp => "丢弃未完成的临时文件",
            Self::KeepOriginalDiscardTemp => "保留原工程文件并清理临时文件",
            Self::PromoteVerifiedTemp => "提升已校验的完整临时文件",
            Self::RestoreFromBackup => "从最近有效备份恢复",
            Self::FinalizeCommittedRename => "补齐父目录刷盘并确认提交",
            Self::ManualInterventionRequired => "需要人工介入检查",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutosaveTrigger {
    PeriodicTimer,
    DirtyThreshold,
    BeforeRender,
    BeforePluginScan,
    ManualSnapshot,
    EmergencyShutdown,
}

impl AutosaveTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PeriodicTimer => "周期定时器",
            Self::DirtyThreshold => "脏操作计数阈值",
            Self::BeforeRender => "导出渲染前",
            Self::BeforePluginScan => "插件扫描前",
            Self::ManualSnapshot => "手动快照",
            Self::EmergencyShutdown => "紧急关闭保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalRecordKind {
    TxnBegin,
    TempCreated,
    PayloadWritten,
    TempSynced,
    BackupCreated,
    RenameCompleted,
    DirSynced,
    TxnCommitted,
    TxnRolledBack,
    CrashDetected,
    RecoveryApplied,
}

impl JournalRecordKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TxnBegin => "事务开始",
            Self::TempCreated => "临时文件已创建",
            Self::PayloadWritten => "载荷已写入",
            Self::TempSynced => "临时文件已刷盘",
            Self::BackupCreated => "备份已创建",
            Self::RenameCompleted => "原子重命名完成",
            Self::DirSynced => "父目录刷盘完成",
            Self::TxnCommitted => "事务已提交",
            Self::TxnRolledBack => "事务已回滚",
            Self::CrashDetected => "检测到异常中断",
            Self::RecoveryApplied => "已执行崩溃恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosavePolicy {
    pub interval_secs: u64,
    pub dirty_op_threshold: u32,
    pub max_backups: usize,
    pub min_free_bytes_reserve: u64,
    pub max_payload_bytes: u64,
    pub durability_level: DurabilityLevel,
    pub rename_semantics: RenameSemantics,
    pub verify_checksum_after_write: bool,
    pub require_backup_before_replace: bool,
    pub stale_temp_ttl_secs: u64,
}

impl AutosavePolicy {
    pub fn studio_strict() -> Self {
        Self {
            interval_secs: 60,
            dirty_op_threshold: 25,
            max_backups: 8,
            min_free_bytes_reserve: 64 * 1024 * 1024,
            max_payload_bytes: 512 * 1024 * 1024,
            durability_level: DurabilityLevel::FullBarrierWithJournal,
            rename_semantics: RenameSemantics::PosixAtomicReplace,
            verify_checksum_after_write: true,
            require_backup_before_replace: true,
            stale_temp_ttl_secs: 300,
        }
    }

    pub fn balanced_default() -> Self {
        Self {
            interval_secs: 180,
            dirty_op_threshold: 50,
            max_backups: 5,
            min_free_bytes_reserve: 32 * 1024 * 1024,
            max_payload_bytes: 256 * 1024 * 1024,
            durability_level: DurabilityLevel::FileAndDirSync,
            rename_semantics: RenameSemantics::PosixAtomicReplace,
            verify_checksum_after_write: true,
            require_backup_before_replace: true,
            stale_temp_ttl_secs: 600,
        }
    }

    pub fn fast_scratch() -> Self {
        Self {
            interval_secs: 30,
            dirty_op_threshold: 10,
            max_backups: 2,
            min_free_bytes_reserve: 8 * 1024 * 1024,
            max_payload_bytes: 128 * 1024 * 1024,
            durability_level: DurabilityLevel::FileSyncOnly,
            rename_semantics: RenameSemantics::WindowsReplaceFile,
            verify_checksum_after_write: false,
            require_backup_before_replace: false,
            stale_temp_ttl_secs: 180,
        }
    }

    pub fn validate(&self) -> Result<(), AutosaveError> {
        if self.interval_secs == 0 {
            return Err(AutosaveError::PolicyInvalid {
                reason_zh: String::from("自动保存周期必须大于 0 秒"),
            });
        }
        if self.dirty_op_threshold == 0 {
            return Err(AutosaveError::PolicyInvalid {
                reason_zh: String::from("脏操作阈值必须大于 0"),
            });
        }
        if self.max_payload_bytes == 0 {
            return Err(AutosaveError::PolicyInvalid {
                reason_zh: String::from("最大载荷字节数必须大于 0"),
            });
        }
        if self.require_backup_before_replace && self.max_backups == 0 {
            return Err(AutosaveError::PolicyInvalid {
                reason_zh: String::from("启用替换前备份时，最大备份保留数不能为 0"),
            });
        }
        if self.stale_temp_ttl_secs == 0 {
            return Err(AutosaveError::PolicyInvalid {
                reason_zh: String::from("陈旧临时文件过期时间必须大于 0 秒"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadDigest {
    pub fnv1a_64: u64,
    pub byte_len: u64,
    pub schema_version: u32,
}

impl PayloadDigest {
    pub fn from_bytes(bytes: &[u8], schema_version: u32) -> Self {
        Self {
            fnv1a_64: fnv1a_64(bytes),
            byte_len: bytes.len() as u64,
            schema_version,
        }
    }

    pub fn matches(&self, other: &Self) -> bool {
        self.fnv1a_64 == other.fnv1a_64 && self.byte_len == other.byte_len
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSpec {
    pub target_path: String,
    pub parent_dir: String,
    pub file_name: String,
    pub temp_name: String,
    pub backup_name: String,
    pub journal_name: String,
}

pub fn normalize_and_validate_path(raw: &str) -> Result<String, AutosaveError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AutosaveError::EmptyPath);
    }
    if trimmed.contains('\0') {
        return Err(AutosaveError::InvalidPath {
            path: trimmed.to_string(),
            reason_zh: String::from("路径包含空字节控制字符"),
        });
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(AutosaveError::InvalidPath {
            path: trimmed.to_string(),
            reason_zh: String::from("路径包含非法控制字符"),
        });
    }
    let unified = trimmed.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for segment in unified.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(AutosaveError::InvalidPath {
                path: trimmed.to_string(),
                reason_zh: String::from("禁止使用上级目录穿越片段 .."),
            });
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err(AutosaveError::InvalidPath {
                path: trimmed.to_string(),
                reason_zh: String::from("路径片段不能以点号或空格结尾"),
            });
        }
        parts.push(segment);
    }
    if parts.is_empty() {
        return Err(AutosaveError::InvalidPath {
            path: trimmed.to_string(),
            reason_zh: String::from("规范化后路径为空"),
        });
    }
    Ok(parts.join("/"))
}

impl PathSpec {
    pub fn build(raw_target: &str, txn_id: u64, backup_gen: u64) -> Result<Self, AutosaveError> {
        let normalized = normalize_and_validate_path(raw_target)?;
        let (parent_dir, file_name) = match normalized.rsplit_once('/') {
            Some((dir, name)) => (dir.to_string(), name.to_string()),
            None => (String::from("."), normalized.clone()),
        };
        let temp_name = format!("{}.tmp.{:06}", file_name, txn_id);
        let backup_name = format!("{}.bak.{:06}", file_name, backup_gen);
        let journal_name = format!("{}.autosave.wal", file_name);
        Ok(Self {
            target_path: normalized,
            parent_dir,
            file_name,
            temp_name,
            backup_name,
            journal_name,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualFile {
    pub name: String,
    pub bytes: Vec<u8>,
    pub digest: PayloadDigest,
    pub revision: u64,
    pub synced: bool,
    pub complete: bool,
    pub created_at_secs: u64,
    pub modified_at_secs: u64,
}

impl VirtualFile {
    pub fn new(name: String, bytes: Vec<u8>, revision: u64, now_secs: u64, complete: bool) -> Self {
        let digest = PayloadDigest::from_bytes(&bytes, 1);
        Self {
            name,
            bytes,
            digest,
            revision,
            synced: false,
            complete,
            created_at_secs: now_secs,
            modified_at_secs: now_secs,
        }
    }

    pub fn recompute_digest(&self) -> PayloadDigest {
        PayloadDigest::from_bytes(&self.bytes, self.digest.schema_version)
    }

    pub fn verify_integrity(&self) -> bool {
        self.complete && self.digest.matches(&self.recompute_digest())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub seq: u64,
    pub txn_id: u64,
    pub kind: JournalRecordKind,
    pub timestamp_secs: u64,
    pub target_path: String,
    pub detail_zh: String,
    pub prev_checksum: u64,
    pub entry_checksum: u64,
}

impl JournalEntry {
    pub fn compute_checksum(
        seq: u64,
        txn_id: u64,
        kind: JournalRecordKind,
        timestamp_secs: u64,
        target_path: &str,
        detail_zh: &str,
        prev_checksum: u64,
    ) -> u64 {
        let mut h = fnv1a_offset();
        h = fnv1a_update(h, &seq.to_le_bytes());
        h = fnv1a_update(h, &txn_id.to_le_bytes());
        h = fnv1a_update(h, kind.label_zh().as_bytes());
        h = fnv1a_update(h, &timestamp_secs.to_le_bytes());
        h = fnv1a_update(h, target_path.as_bytes());
        h = fnv1a_update(h, detail_zh.as_bytes());
        h = fnv1a_update(h, &prev_checksum.to_le_bytes());
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageSnapshot {
    pub targets: BTreeMap<String, VirtualFile>,
    pub temps: BTreeMap<String, VirtualFile>,
    pub backups: BTreeMap<u64, VirtualFile>,
    pub free_bytes: u64,
    pub dir_sync_epoch: u64,
    pub next_backup_gen: u64,
    pub journal: Vec<JournalEntry>,
}

impl StorageSnapshot {
    pub fn new(free_bytes: u64) -> Self {
        Self {
            targets: BTreeMap::new(),
            temps: BTreeMap::new(),
            backups: BTreeMap::new(),
            free_bytes,
            dir_sync_epoch: 0,
            next_backup_gen: 1,
            journal: Vec::new(),
        }
    }

    pub fn seed_target(
        &mut self,
        raw_path: &str,
        bytes: Vec<u8>,
        now_secs: u64,
    ) -> Result<(), AutosaveError> {
        let normalized = normalize_and_validate_path(raw_path)?;
        let mut file = VirtualFile::new(normalized.clone(), bytes, 1, now_secs, true);
        file.synced = true;
        self.targets.insert(normalized, file);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveTxn {
    pub txn_id: u64,
    pub trigger: AutosaveTrigger,
    pub path_spec: PathSpec,
    pub state: TxnState,
    pub expected_digest: PayloadDigest,
    pub previous_target_digest: Option<PayloadDigest>,
    pub durability_level: DurabilityLevel,
    pub rename_semantics: RenameSemantics,
    pub started_at_secs: u64,
    pub updated_at_secs: u64,
    pub bytes_written: u64,
    pub fsync_calls: u32,
    pub dir_sync_calls: u32,
    pub backup_created: Option<String>,
    pub failure_reason_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashRecoveryPlan {
    pub txn_id: Option<u64>,
    pub target_path: String,
    pub detected_crash_point: Option<CrashPoint>,
    pub action: RecoveryAction,
    pub reason_zh: String,
    pub target_preserved: bool,
    pub temp_candidates: Vec<String>,
    pub backup_candidates: Vec<String>,
    pub orphaned_temp_names: Vec<String>,
    pub verified_digest_match: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub path: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveAuditReport {
    pub total_txns: usize,
    pub committed_count: usize,
    pub rolled_back_count: usize,
    pub failed_count: usize,
    pub recovered_count: usize,
    pub orphaned_temps: usize,
    pub backup_count: usize,
    pub journal_valid: bool,
    pub chain_tip_checksum: u64,
    pub findings: Vec<AuditFinding>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TxnMetrics {
    pub total_bytes_written: u64,
    pub total_fsync_calls: u64,
    pub total_dir_sync_calls: u64,
    pub total_renames: u64,
    pub total_rollbacks: u64,
    pub total_recoveries: u64,
    pub peak_temp_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct AutosaveCoordinator {
    policy: AutosavePolicy,
    storage: StorageSnapshot,
    txns: BTreeMap<u64, AutosaveTxn>,
    active_txn_id: Option<u64>,
    next_txn_id: u64,
    next_journal_seq: u64,
    last_timestamp_secs: u64,
    metrics: TxnMetrics,
}

impl AutosaveCoordinator {
    pub fn new(policy: AutosavePolicy, storage: StorageSnapshot) -> Result<Self, AutosaveError> {
        policy.validate()?;
        Ok(Self {
            policy,
            storage,
            txns: BTreeMap::new(),
            active_txn_id: None,
            next_txn_id: 1,
            next_journal_seq: 1,
            last_timestamp_secs: 0,
            metrics: TxnMetrics::default(),
        })
    }

    pub fn policy(&self) -> &AutosavePolicy {
        &self.policy
    }

    pub fn storage(&self) -> &StorageSnapshot {
        &self.storage
    }

    pub fn storage_mut(&mut self) -> &mut StorageSnapshot {
        &mut self.storage
    }

    pub fn metrics(&self) -> &TxnMetrics {
        &self.metrics
    }

    pub fn txn(&self, txn_id: u64) -> Option<&AutosaveTxn> {
        self.txns.get(&txn_id)
    }

    pub fn active_txn_id(&self) -> Option<u64> {
        self.active_txn_id
    }

    fn check_clock(&mut self, now_secs: u64) -> Result<(), AutosaveError> {
        if now_secs < self.last_timestamp_secs {
            return Err(AutosaveError::ClockRegression {
                previous_secs: self.last_timestamp_secs,
                current_secs: now_secs,
            });
        }
        self.last_timestamp_secs = now_secs;
        Ok(())
    }

    fn append_journal(
        &mut self,
        txn_id: u64,
        kind: JournalRecordKind,
        timestamp_secs: u64,
        target_path: &str,
        detail_zh: String,
    ) {
        let prev_checksum = self
            .storage
            .journal
            .last()
            .map(|e| e.entry_checksum)
            .unwrap_or(fnv1a_offset());
        let seq = self.next_journal_seq;
        self.next_journal_seq = self.next_journal_seq.saturating_add(1);
        let entry_checksum = JournalEntry::compute_checksum(
            seq,
            txn_id,
            kind,
            timestamp_secs,
            target_path,
            &detail_zh,
            prev_checksum,
        );
        self.storage.journal.push(JournalEntry {
            seq,
            txn_id,
            kind,
            timestamp_secs,
            target_path: target_path.to_string(),
            detail_zh,
            prev_checksum,
            entry_checksum,
        });
    }

    fn transition(
        &mut self,
        txn_id: u64,
        next: TxnState,
        now_secs: u64,
    ) -> Result<(), AutosaveError> {
        let txn = self
            .txns
            .get_mut(&txn_id)
            .ok_or(AutosaveError::TxnNotFound { txn_id })?;
        if !txn.state.can_transition_to(next) {
            return Err(AutosaveError::InvalidStateTransition {
                txn_id,
                from: txn.state,
                to: next,
            });
        }
        txn.state = next;
        txn.updated_at_secs = now_secs;
        Ok(())
    }

    pub fn begin_txn(
        &mut self,
        raw_target_path: &str,
        trigger: AutosaveTrigger,
        expected_bytes: &[u8],
        now_secs: u64,
    ) -> Result<u64, AutosaveError> {
        if let Some(active) = self.active_txn_id {
            return Err(AutosaveError::ActiveTxnExists {
                active_txn_id: active,
            });
        }
        self.check_clock(now_secs)?;
        let payload_len = expected_bytes.len() as u64;
        if payload_len > self.policy.max_payload_bytes {
            return Err(AutosaveError::PayloadTooLarge {
                actual_bytes: payload_len,
                max_bytes: self.policy.max_payload_bytes,
            });
        }
        let required_bytes = payload_len.saturating_add(self.policy.min_free_bytes_reserve);
        if self.storage.free_bytes < required_bytes {
            return Err(AutosaveError::InsufficientDiskSpace {
                required_bytes,
                available_bytes: self.storage.free_bytes,
            });
        }
        let txn_id = self.next_txn_id;
        let backup_gen = self.storage.next_backup_gen;
        let path_spec = PathSpec::build(raw_target_path, txn_id, backup_gen)?;
        self.next_txn_id = self.next_txn_id.saturating_add(1);
        let previous_target_digest = self
            .storage
            .targets
            .get(&path_spec.target_path)
            .map(|f| f.digest.clone());
        let expected_digest = PayloadDigest::from_bytes(expected_bytes, 1);
        let target_copy = path_spec.target_path.clone();
        let txn = AutosaveTxn {
            txn_id,
            trigger,
            path_spec,
            state: TxnState::Prepared,
            expected_digest,
            previous_target_digest,
            durability_level: self.policy.durability_level,
            rename_semantics: self.policy.rename_semantics,
            started_at_secs: now_secs,
            updated_at_secs: now_secs,
            bytes_written: 0,
            fsync_calls: 0,
            dir_sync_calls: 0,
            backup_created: None,
            failure_reason_zh: None,
        };
        self.txns.insert(txn_id, txn);
        self.active_txn_id = Some(txn_id);
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::TxnBegin,
                now_secs,
                &target_copy,
                format!("启动自动保存事务，触发原因：{}", trigger.label_zh()),
            );
        }
        Ok(txn_id)
    }

    pub fn write_temp_chunk(
        &mut self,
        txn_id: u64,
        chunk: &[u8],
        is_final: bool,
        now_secs: u64,
    ) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let (temp_name, target_path, current_state, rev) = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            let next_rev = self
                .storage
                .targets
                .get(&txn.path_spec.target_path)
                .map(|f| f.revision.saturating_add(1))
                .unwrap_or(1);
            (
                txn.path_spec.temp_name.clone(),
                txn.path_spec.target_path.clone(),
                txn.state,
                next_rev,
            )
        };
        if !current_state.can_transition_to(TxnState::TempWritten) {
            return Err(AutosaveError::InvalidStateTransition {
                txn_id,
                from: current_state,
                to: TxnState::TempWritten,
            });
        }
        let is_new = !self.storage.temps.contains_key(&temp_name);
        let entry = self
            .storage
            .temps
            .entry(temp_name.clone())
            .or_insert_with(|| {
                VirtualFile::new(temp_name.clone(), Vec::new(), rev, now_secs, false)
            });
        entry.bytes.extend_from_slice(chunk);
        entry.digest = PayloadDigest::from_bytes(&entry.bytes, 1);
        entry.complete = is_final;
        entry.synced = false;
        entry.modified_at_secs = now_secs;
        let current_len = entry.bytes.len() as u64;
        if current_len > self.metrics.peak_temp_bytes {
            self.metrics.peak_temp_bytes = current_len;
        }
        self.metrics.total_bytes_written = self
            .metrics
            .total_bytes_written
            .saturating_add(chunk.len() as u64);
        if let Some(txn) = self.txns.get_mut(&txn_id) {
            txn.bytes_written = current_len;
            txn.state = TxnState::TempWritten;
            txn.updated_at_secs = now_secs;
        }
        if self.policy.durability_level.requires_journal() {
            if is_new {
                self.append_journal(
                    txn_id,
                    JournalRecordKind::TempCreated,
                    now_secs,
                    &target_path,
                    format!("创建临时文件：{}", temp_name),
                );
            }
            self.append_journal(
                txn_id,
                JournalRecordKind::PayloadWritten,
                now_secs,
                &target_path,
                format!("写入临时文件块 {} 字节（完成={}）", chunk.len(), is_final),
            );
        }
        Ok(())
    }

    pub fn sync_temp(&mut self, txn_id: u64, now_secs: u64) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let (temp_name, target_path, expected_digest) = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            (
                txn.path_spec.temp_name.clone(),
                txn.path_spec.target_path.clone(),
                txn.expected_digest.clone(),
            )
        };
        let verify = self.policy.verify_checksum_after_write;
        {
            let temp = self.storage.temps.get_mut(&temp_name).ok_or_else(|| {
                AutosaveError::TempFileMissing {
                    temp_name: temp_name.clone(),
                }
            })?;
            if verify {
                let actual = temp.recompute_digest();
                if !expected_digest.matches(&actual) {
                    return Err(AutosaveError::ChecksumMismatch {
                        expected: expected_digest.fnv1a_64,
                        actual: actual.fnv1a_64,
                    });
                }
            }
            temp.synced = true;
            temp.modified_at_secs = now_secs;
        }
        self.transition(txn_id, TxnState::TempSynced, now_secs)?;
        if self.policy.durability_level.requires_file_sync() {
            if let Some(txn) = self.txns.get_mut(&txn_id) {
                txn.fsync_calls = txn.fsync_calls.saturating_add(1);
            }
            self.metrics.total_fsync_calls = self.metrics.total_fsync_calls.saturating_add(1);
        }
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::TempSynced,
                now_secs,
                &target_path,
                format!("临时文件已完成校验与刷盘：{}", temp_name),
            );
        }
        Ok(())
    }

    pub fn rotate_backup(
        &mut self,
        txn_id: u64,
        now_secs: u64,
    ) -> Result<Option<String>, AutosaveError> {
        self.check_clock(now_secs)?;
        let (target_path, backup_name, current_state) = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            (
                txn.path_spec.target_path.clone(),
                txn.path_spec.backup_name.clone(),
                txn.state,
            )
        };
        if !current_state.can_transition_to(TxnState::BackupRotated) {
            return Err(AutosaveError::InvalidStateTransition {
                txn_id,
                from: current_state,
                to: TxnState::BackupRotated,
            });
        }
        let created_name = if let Some(existing) = self.storage.targets.get(&target_path) {
            let backup_gen = self.storage.next_backup_gen;
            self.storage.next_backup_gen = self.storage.next_backup_gen.saturating_add(1);
            let mut backup = existing.clone();
            backup.name = backup_name.clone();
            backup.synced = true;
            backup.modified_at_secs = now_secs;
            self.storage.backups.insert(backup_gen, backup);
            Some(backup_name.clone())
        } else {
            None
        };
        if let Some(txn) = self.txns.get_mut(&txn_id) {
            txn.backup_created = created_name.clone();
            txn.state = TxnState::BackupRotated;
            txn.updated_at_secs = now_secs;
        }
        if self.policy.durability_level.requires_journal() {
            let detail = match &created_name {
                Some(name) => format!("已轮转旧版本备份：{}", name),
                None => String::from("目标文件首次创建，无需备份轮转"),
            };
            self.append_journal(
                txn_id,
                JournalRecordKind::BackupCreated,
                now_secs,
                &target_path,
                detail,
            );
        }
        let _ = self.prune_backups(now_secs)?;
        Ok(created_name)
    }

    pub fn atomic_rename(&mut self, txn_id: u64, now_secs: u64) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let (target_path, temp_name, current_state) = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            (
                txn.path_spec.target_path.clone(),
                txn.path_spec.temp_name.clone(),
                txn.state,
            )
        };
        if !current_state.can_transition_to(TxnState::Renamed) {
            return Err(AutosaveError::InvalidStateTransition {
                txn_id,
                from: current_state,
                to: TxnState::Renamed,
            });
        }
        if self.policy.durability_level.requires_file_sync() {
            let temp = self.storage.temps.get(&temp_name).ok_or_else(|| {
                AutosaveError::TempFileMissing {
                    temp_name: temp_name.clone(),
                }
            })?;
            if !temp.synced {
                return Err(AutosaveError::TempFileUnsynced { temp_name });
            }
        }
        let mut temp = self.storage.temps.remove(&temp_name).ok_or_else(|| {
            AutosaveError::TempFileMissing {
                temp_name: temp_name.clone(),
            }
        })?;
        temp.name = target_path.clone();
        temp.modified_at_secs = now_secs;
        self.storage.targets.insert(target_path.clone(), temp);
        self.metrics.total_renames = self.metrics.total_renames.saturating_add(1);
        self.transition(txn_id, TxnState::Renamed, now_secs)?;
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::RenameCompleted,
                now_secs,
                &target_path,
                format!(
                    "已使用「{}」完成原子替换",
                    self.policy.rename_semantics.label_zh()
                ),
            );
        }
        Ok(())
    }

    pub fn sync_parent_dir(&mut self, txn_id: u64, now_secs: u64) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let target_path = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            txn.path_spec.target_path.clone()
        };
        self.transition(txn_id, TxnState::DirSynced, now_secs)?;
        if self.policy.durability_level.requires_dir_sync() {
            self.storage.dir_sync_epoch = self.storage.dir_sync_epoch.saturating_add(1);
            if let Some(txn) = self.txns.get_mut(&txn_id) {
                txn.dir_sync_calls = txn.dir_sync_calls.saturating_add(1);
            }
            self.metrics.total_dir_sync_calls = self.metrics.total_dir_sync_calls.saturating_add(1);
        }
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::DirSynced,
                now_secs,
                &target_path,
                format!("父目录刷盘完成，当前纪元 {}", self.storage.dir_sync_epoch),
            );
        }
        Ok(())
    }

    pub fn commit_txn(&mut self, txn_id: u64, now_secs: u64) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let target_path = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            txn.path_spec.target_path.clone()
        };
        self.transition(txn_id, TxnState::Committed, now_secs)?;
        if self.active_txn_id == Some(txn_id) {
            self.active_txn_id = None;
        }
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::TxnCommitted,
                now_secs,
                &target_path,
                format!("自动保存事务 #{} 已安全提交", txn_id),
            );
        }
        Ok(())
    }

    pub fn execute_full_save(
        &mut self,
        raw_target_path: &str,
        trigger: AutosaveTrigger,
        payload_bytes: &[u8],
        now_secs: u64,
    ) -> Result<u64, AutosaveError> {
        let txn_id = self.begin_txn(raw_target_path, trigger, payload_bytes, now_secs)?;
        self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
        self.sync_temp(txn_id, now_secs)?;
        if self.policy.require_backup_before_replace {
            let _ = self.rotate_backup(txn_id, now_secs)?;
        }
        self.atomic_rename(txn_id, now_secs)?;
        if self.policy.durability_level.requires_dir_sync() {
            self.sync_parent_dir(txn_id, now_secs)?;
        }
        self.commit_txn(txn_id, now_secs)?;
        Ok(txn_id)
    }

    pub fn rollback_txn(
        &mut self,
        txn_id: u64,
        reason_zh: &str,
        now_secs: u64,
    ) -> Result<(), AutosaveError> {
        self.check_clock(now_secs)?;
        let (temp_name, target_path) = {
            let txn = self
                .txns
                .get(&txn_id)
                .ok_or(AutosaveError::TxnNotFound { txn_id })?;
            (
                txn.path_spec.temp_name.clone(),
                txn.path_spec.target_path.clone(),
            )
        };
        self.storage.temps.remove(&temp_name);
        self.transition(txn_id, TxnState::RolledBack, now_secs)?;
        if let Some(txn) = self.txns.get_mut(&txn_id) {
            txn.failure_reason_zh = Some(reason_zh.to_string());
        }
        if self.active_txn_id == Some(txn_id) {
            self.active_txn_id = None;
        }
        self.metrics.total_rollbacks = self.metrics.total_rollbacks.saturating_add(1);
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::TxnRolledBack,
                now_secs,
                &target_path,
                format!("事务已回滚：{}", reason_zh),
            );
        }
        Ok(())
    }

    pub fn simulate_crash_at(
        &mut self,
        raw_target_path: &str,
        trigger: AutosaveTrigger,
        payload_bytes: &[u8],
        crash_point: CrashPoint,
        now_secs: u64,
    ) -> Result<u64, AutosaveError> {
        let txn_id = self.begin_txn(raw_target_path, trigger, payload_bytes, now_secs)?;
        let target_path = self
            .txns
            .get(&txn_id)
            .ok_or(AutosaveError::TxnNotFound { txn_id })?
            .path_spec
            .target_path
            .clone();
        match crash_point {
            CrashPoint::BeforeTempWrite => {}
            CrashPoint::DuringTempWrite => {
                let half = payload_bytes.len() / 2;
                let partial = payload_bytes.get(..half).unwrap_or(payload_bytes);
                self.write_temp_chunk(txn_id, partial, false, now_secs)?;
            }
            CrashPoint::AfterTempWrite => {
                self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
            }
            CrashPoint::AfterTempSync | CrashPoint::BeforeBackupRotate => {
                self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
                self.sync_temp(txn_id, now_secs)?;
            }
            CrashPoint::AfterBackupRotate | CrashPoint::BeforeRename => {
                self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
                self.sync_temp(txn_id, now_secs)?;
                let _ = self.rotate_backup(txn_id, now_secs)?;
            }
            CrashPoint::AfterRename => {
                self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
                self.sync_temp(txn_id, now_secs)?;
                let _ = self.rotate_backup(txn_id, now_secs)?;
                self.atomic_rename(txn_id, now_secs)?;
            }
            CrashPoint::AfterDirSync => {
                self.write_temp_chunk(txn_id, payload_bytes, true, now_secs)?;
                self.sync_temp(txn_id, now_secs)?;
                let _ = self.rotate_backup(txn_id, now_secs)?;
                self.atomic_rename(txn_id, now_secs)?;
                self.sync_parent_dir(txn_id, now_secs)?;
            }
        }
        self.transition(txn_id, TxnState::Failed, now_secs)?;
        if let Some(txn) = self.txns.get_mut(&txn_id) {
            txn.failure_reason_zh = Some(format!("模拟崩溃节点：{}", crash_point.label_zh()));
        }
        if self.active_txn_id == Some(txn_id) {
            self.active_txn_id = None;
        }
        if self.policy.durability_level.requires_journal() {
            self.append_journal(
                txn_id,
                JournalRecordKind::CrashDetected,
                now_secs,
                &target_path,
                format!("检测到模拟崩溃：{}", crash_point.label_zh()),
            );
        }
        Ok(txn_id)
    }

    pub fn plan_recovery(&self, raw_target_path: &str) -> Result<CrashRecoveryPlan, AutosaveError> {
        let target_path = normalize_and_validate_path(raw_target_path)?;
        let journal_ok = self.verify_journal_chain().is_ok();
        let target_file = self.storage.targets.get(&target_path);
        let target_ok = target_file.map(|f| f.verify_integrity()).unwrap_or(false);
        let file_name = target_path
            .rsplit_once('/')
            .map(|(_, n)| n)
            .unwrap_or(target_path.as_str());
        let temp_prefix = format!("{}.tmp.", file_name);
        let backup_prefix = format!("{}.bak.", file_name);
        let temp_candidates: Vec<String> = self
            .storage
            .temps
            .keys()
            .filter(|k| k.starts_with(&temp_prefix))
            .cloned()
            .collect();
        let backup_candidates: Vec<String> = self
            .storage
            .backups
            .values()
            .filter(|f| f.name.starts_with(&backup_prefix) && f.verify_integrity())
            .map(|f| f.name.clone())
            .collect();
        let failed_txn = self
            .txns
            .values()
            .rev()
            .find(|t| t.path_spec.target_path == target_path && t.state == TxnState::Failed);

        if !journal_ok {
            return Ok(CrashRecoveryPlan {
                txn_id: failed_txn.map(|t| t.txn_id),
                target_path,
                detected_crash_point: None,
                action: RecoveryAction::ManualInterventionRequired,
                reason_zh: String::from("预写日志哈希链已损坏，无法安全自动恢复，请人工介入"),
                target_preserved: target_ok,
                temp_candidates,
                backup_candidates,
                orphaned_temp_names: Vec::new(),
                verified_digest_match: false,
            });
        }

        if let Some(txn) = failed_txn {
            if let Some(temp) = self.storage.temps.get(&txn.path_spec.temp_name) {
                let verified = temp.synced
                    && temp.verify_integrity()
                    && temp.digest.matches(&txn.expected_digest);
                if verified {
                    return Ok(CrashRecoveryPlan {
                        txn_id: Some(txn.txn_id),
                        target_path,
                        detected_crash_point: Some(CrashPoint::AfterTempSync),
                        action: RecoveryAction::PromoteVerifiedTemp,
                        reason_zh: String::from("检测到已刷盘且校验一致的完整临时文件，可安全提升"),
                        target_preserved: target_ok,
                        temp_candidates,
                        backup_candidates,
                        orphaned_temp_names: Vec::new(),
                        verified_digest_match: true,
                    });
                }
                if target_ok {
                    return Ok(CrashRecoveryPlan {
                        txn_id: Some(txn.txn_id),
                        target_path,
                        detected_crash_point: Some(CrashPoint::DuringTempWrite),
                        action: RecoveryAction::KeepOriginalDiscardTemp,
                        reason_zh: String::from(
                            "临时文件未完成或未刷盘，原目标完好，保留原件并清理临时文件",
                        ),
                        target_preserved: true,
                        orphaned_temp_names: vec![txn.path_spec.temp_name.clone()],
                        temp_candidates,
                        backup_candidates,
                        verified_digest_match: false,
                    });
                }
                if !backup_candidates.is_empty() {
                    return Ok(CrashRecoveryPlan {
                        txn_id: Some(txn.txn_id),
                        target_path,
                        detected_crash_point: Some(CrashPoint::DuringTempWrite),
                        action: RecoveryAction::RestoreFromBackup,
                        reason_zh: String::from(
                            "临时文件损坏且原目标缺失或受损，将从最近有效备份恢复",
                        ),
                        target_preserved: false,
                        orphaned_temp_names: vec![txn.path_spec.temp_name.clone()],
                        temp_candidates,
                        backup_candidates,
                        verified_digest_match: false,
                    });
                }
                return Ok(CrashRecoveryPlan {
                    txn_id: Some(txn.txn_id),
                    target_path,
                    detected_crash_point: Some(CrashPoint::DuringTempWrite),
                    action: RecoveryAction::ManualInterventionRequired,
                    reason_zh: String::from("临时文件损坏且无可用原件或备份，请人工介入"),
                    target_preserved: false,
                    orphaned_temp_names: vec![txn.path_spec.temp_name.clone()],
                    temp_candidates,
                    backup_candidates,
                    verified_digest_match: false,
                });
            }
            if target_ok {
                return Ok(CrashRecoveryPlan {
                    txn_id: Some(txn.txn_id),
                    target_path,
                    detected_crash_point: Some(CrashPoint::AfterRename),
                    action: RecoveryAction::FinalizeCommittedRename,
                    reason_zh: String::from("目标文件已原子替换且完整性通过，仅需补齐目录刷盘"),
                    target_preserved: true,
                    temp_candidates,
                    backup_candidates,
                    orphaned_temp_names: Vec::new(),
                    verified_digest_match: target_file
                        .map(|f| f.digest.matches(&txn.expected_digest))
                        .unwrap_or(false),
                });
            }
        }

        if !target_ok && !backup_candidates.is_empty() {
            return Ok(CrashRecoveryPlan {
                txn_id: failed_txn.map(|t| t.txn_id),
                target_path,
                detected_crash_point: None,
                action: RecoveryAction::RestoreFromBackup,
                reason_zh: String::from("原目标文件损坏或缺失，检测到可用备份可恢复"),
                target_preserved: false,
                temp_candidates: temp_candidates.clone(),
                backup_candidates,
                orphaned_temp_names: temp_candidates,
                verified_digest_match: false,
            });
        }

        if !temp_candidates.is_empty() {
            return Ok(CrashRecoveryPlan {
                txn_id: failed_txn.map(|t| t.txn_id),
                target_path,
                detected_crash_point: Some(CrashPoint::AfterTempWrite),
                action: RecoveryAction::DiscardIncompleteTemp,
                reason_zh: String::from("发现孤立临时文件，原目标状态正常，执行清理"),
                target_preserved: target_ok,
                temp_candidates: temp_candidates.clone(),
                backup_candidates,
                orphaned_temp_names: temp_candidates,
                verified_digest_match: false,
            });
        }

        Ok(CrashRecoveryPlan {
            txn_id: None,
            target_path,
            detected_crash_point: None,
            action: RecoveryAction::NoActionNeeded,
            reason_zh: String::from("目标工程与临时目录状态正常，无需恢复"),
            target_preserved: target_ok,
            temp_candidates,
            backup_candidates,
            orphaned_temp_names: Vec::new(),
            verified_digest_match: target_ok,
        })
    }

    pub fn apply_recovery(
        &mut self,
        plan: &CrashRecoveryPlan,
        now_secs: u64,
    ) -> Result<bool, AutosaveError> {
        self.check_clock(now_secs)?;
        match plan.action {
            RecoveryAction::NoActionNeeded => Ok(false),
            RecoveryAction::DiscardIncompleteTemp | RecoveryAction::KeepOriginalDiscardTemp => {
                for name in &plan.orphaned_temp_names {
                    self.storage.temps.remove(name);
                }
                if let Some(txn_id) = plan.txn_id {
                    let _ = self.transition(txn_id, TxnState::Recovered, now_secs);
                }
                self.metrics.total_recoveries = self.metrics.total_recoveries.saturating_add(1);
                if self.policy.durability_level.requires_journal() {
                    self.append_journal(
                        plan.txn_id.unwrap_or(0),
                        JournalRecordKind::RecoveryApplied,
                        now_secs,
                        &plan.target_path,
                        format!("执行恢复动作：{}", plan.action.label_zh()),
                    );
                }
                Ok(true)
            }
            RecoveryAction::PromoteVerifiedTemp => {
                let txn_id = plan.txn_id.ok_or_else(|| AutosaveError::RecoveryFailed {
                    reason_zh: String::from("提升临时文件需要关联失败事务编号"),
                })?;
                let temp_name = self
                    .txns
                    .get(&txn_id)
                    .ok_or(AutosaveError::TxnNotFound { txn_id })?
                    .path_spec
                    .temp_name
                    .clone();
                let mut temp = self
                    .storage
                    .temps
                    .remove(&temp_name)
                    .ok_or_else(|| AutosaveError::TempFileMissing { temp_name })?;
                temp.name = plan.target_path.clone();
                temp.modified_at_secs = now_secs;
                self.storage.targets.insert(plan.target_path.clone(), temp);
                self.storage.dir_sync_epoch = self.storage.dir_sync_epoch.saturating_add(1);
                self.transition(txn_id, TxnState::Recovered, now_secs)?;
                self.metrics.total_recoveries = self.metrics.total_recoveries.saturating_add(1);
                self.metrics.total_dir_sync_calls =
                    self.metrics.total_dir_sync_calls.saturating_add(1);
                if self.policy.durability_level.requires_journal() {
                    self.append_journal(
                        txn_id,
                        JournalRecordKind::RecoveryApplied,
                        now_secs,
                        &plan.target_path,
                        String::from("已将校验通过的临时文件原子提升为目标工程"),
                    );
                }
                Ok(true)
            }
            RecoveryAction::RestoreFromBackup => {
                let latest_key = self
                    .storage
                    .backups
                    .iter()
                    .rev()
                    .find(|(_, f)| plan.backup_candidates.contains(&f.name))
                    .map(|(k, _)| *k)
                    .ok_or_else(|| AutosaveError::RecoveryFailed {
                        reason_zh: String::from("未找到可用于恢复的完整备份"),
                    })?;
                let mut restored =
                    self.storage
                        .backups
                        .get(&latest_key)
                        .cloned()
                        .ok_or_else(|| AutosaveError::RecoveryFailed {
                            reason_zh: String::from("读取备份快照失败"),
                        })?;
                restored.name = plan.target_path.clone();
                restored.modified_at_secs = now_secs;
                self.storage
                    .targets
                    .insert(plan.target_path.clone(), restored);
                for name in &plan.orphaned_temp_names {
                    self.storage.temps.remove(name);
                }
                self.storage.dir_sync_epoch = self.storage.dir_sync_epoch.saturating_add(1);
                if let Some(txn_id) = plan.txn_id {
                    let _ = self.transition(txn_id, TxnState::Recovered, now_secs);
                }
                self.metrics.total_recoveries = self.metrics.total_recoveries.saturating_add(1);
                if self.policy.durability_level.requires_journal() {
                    self.append_journal(
                        plan.txn_id.unwrap_or(0),
                        JournalRecordKind::RecoveryApplied,
                        now_secs,
                        &plan.target_path,
                        String::from("已从最近有效备份恢复目标工程"),
                    );
                }
                Ok(true)
            }
            RecoveryAction::FinalizeCommittedRename => {
                self.storage.dir_sync_epoch = self.storage.dir_sync_epoch.saturating_add(1);
                self.metrics.total_dir_sync_calls =
                    self.metrics.total_dir_sync_calls.saturating_add(1);
                if let Some(txn_id) = plan.txn_id {
                    self.transition(txn_id, TxnState::Recovered, now_secs)?;
                }
                self.metrics.total_recoveries = self.metrics.total_recoveries.saturating_add(1);
                if self.policy.durability_level.requires_journal() {
                    self.append_journal(
                        plan.txn_id.unwrap_or(0),
                        JournalRecordKind::RecoveryApplied,
                        now_secs,
                        &plan.target_path,
                        String::from("已补齐父目录刷盘并完成提交确认"),
                    );
                }
                Ok(true)
            }
            RecoveryAction::ManualInterventionRequired => Err(AutosaveError::RecoveryFailed {
                reason_zh: plan.reason_zh.clone(),
            }),
        }
    }

    pub fn prune_backups(&mut self, _now_secs: u64) -> Result<usize, AutosaveError> {
        let mut removed = 0usize;
        while self.storage.backups.len() > self.policy.max_backups {
            let oldest = match self.storage.backups.keys().next().copied() {
                Some(k) => k,
                None => break,
            };
            self.storage.backups.remove(&oldest);
            removed = removed.saturating_add(1);
        }
        Ok(removed)
    }

    pub fn cleanup_stale_temps(&mut self, now_secs: u64) -> Result<usize, AutosaveError> {
        self.check_clock(now_secs)?;
        let active_temp = self
            .active_txn_id
            .and_then(|id| self.txns.get(&id))
            .map(|t| t.path_spec.temp_name.clone());
        let ttl = self.policy.stale_temp_ttl_secs;
        let stale_keys: Vec<String> = self
            .storage
            .temps
            .iter()
            .filter(|(k, f)| {
                Some((*k).clone()) != active_temp
                    && now_secs.saturating_sub(f.modified_at_secs) >= ttl
            })
            .map(|(k, _)| k.clone())
            .collect();
        let count = stale_keys.len();
        for key in stale_keys {
            self.storage.temps.remove(&key);
        }
        Ok(count)
    }

    pub fn verify_journal_chain(&self) -> Result<u64, AutosaveError> {
        let mut expected_prev = fnv1a_offset();
        for entry in &self.storage.journal {
            if entry.prev_checksum != expected_prev {
                return Err(AutosaveError::JournalTampered {
                    seq: entry.seq,
                    expected: expected_prev,
                    actual: entry.prev_checksum,
                });
            }
            let recomputed = JournalEntry::compute_checksum(
                entry.seq,
                entry.txn_id,
                entry.kind,
                entry.timestamp_secs,
                &entry.target_path,
                &entry.detail_zh,
                entry.prev_checksum,
            );
            if entry.entry_checksum != recomputed {
                return Err(AutosaveError::JournalTampered {
                    seq: entry.seq,
                    expected: recomputed,
                    actual: entry.entry_checksum,
                });
            }
            expected_prev = entry.entry_checksum;
        }
        Ok(expected_prev)
    }

    pub fn audit(&self, now_secs: u64) -> AutosaveAuditReport {
        let mut committed_count = 0usize;
        let mut rolled_back_count = 0usize;
        let mut failed_count = 0usize;
        let mut recovered_count = 0usize;
        let mut findings: Vec<AuditFinding> = Vec::new();
        for txn in self.txns.values() {
            match txn.state {
                TxnState::Committed => committed_count += 1,
                TxnState::RolledBack => rolled_back_count += 1,
                TxnState::Failed => {
                    failed_count += 1;
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Critical,
                        code: String::from("AUDIT_TXN_FAILED"),
                        path: txn.path_spec.target_path.clone(),
                        message_zh: format!(
                            "事务 #{} 处于失败状态：{}",
                            txn.txn_id,
                            txn.failure_reason_zh.as_deref().unwrap_or("未记录具体原因")
                        ),
                    });
                }
                TxnState::Recovered => recovered_count += 1,
                _ => {}
            }
        }
        let active_temps: BTreeSet<String> = self
            .active_txn_id
            .and_then(|id| self.txns.get(&id))
            .map(|t| t.path_spec.temp_name.clone())
            .into_iter()
            .collect();
        let mut orphaned_temps = 0usize;
        for (name, file) in &self.storage.temps {
            if !active_temps.contains(name) {
                orphaned_temps += 1;
                let age = now_secs.saturating_sub(file.modified_at_secs);
                let severity = if age >= self.policy.stale_temp_ttl_secs {
                    AuditSeverity::Warning
                } else {
                    AuditSeverity::Info
                };
                findings.push(AuditFinding {
                    severity,
                    code: String::from("AUDIT_ORPHAN_TEMP"),
                    path: name.clone(),
                    message_zh: format!("发现孤立临时文件（已存在 {} 秒）", age),
                });
            }
        }
        let (journal_valid, chain_tip_checksum) = match self.verify_journal_chain() {
            Ok(tip) => (true, tip),
            Err(err) => {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: String::from("AUDIT_JOURNAL_BROKEN"),
                    path: String::from("journal"),
                    message_zh: err.message_zh(),
                });
                (false, 0)
            }
        };
        let summary_zh = format!(
            "事务总计 {}（已提交 {}、已回滚 {}、失败 {}、已恢复 {}），孤立临时文件 {}，备份 {}，日志链{}",
            self.txns.len(),
            committed_count,
            rolled_back_count,
            failed_count,
            recovered_count,
            orphaned_temps,
            self.storage.backups.len(),
            if journal_valid { "完好" } else { "损坏" }
        );
        AutosaveAuditReport {
            total_txns: self.txns.len(),
            committed_count,
            rolled_back_count,
            failed_count,
            recovered_count,
            orphaned_temps,
            backup_count: self.storage.backups.len(),
            journal_valid,
            chain_tip_checksum,
            findings,
            summary_zh,
        }
    }

    pub fn export_manifest(&self) -> String {
        let mut body = String::new();
        body.push_str(manifest_magic());
        body.push('\n');
        for txn in self.txns.values() {
            body.push_str(&format!(
                "TXN\t{}\t{}\t{}\t{}\t{}\t{}\n",
                txn.txn_id,
                txn.path_spec.target_path,
                txn.state.label_zh(),
                txn.trigger.label_zh(),
                txn.bytes_written,
                txn.expected_digest.fnv1a_64
            ));
        }
        let checksum = fnv1a_64(body.as_bytes());
        body.push_str(&format!("CHECKSUM\t{:#018x}\n", checksum));
        body
    }

    pub fn verify_manifest_integrity(manifest: &str) -> Result<u64, AutosaveError> {
        let lines: Vec<&str> = manifest.lines().collect();
        if lines.len() < 2 {
            return Err(AutosaveError::ManifestInvalid {
                reason_zh: String::from("清单行数不足，缺少头标识或校验和"),
            });
        }
        if lines[0] != manifest_magic() {
            return Err(AutosaveError::ManifestInvalid {
                reason_zh: String::from("清单魔数头不匹配"),
            });
        }
        let last = lines[lines.len() - 1];
        let hex =
            last.strip_prefix("CHECKSUM\t0x")
                .ok_or_else(|| AutosaveError::ManifestInvalid {
                    reason_zh: String::from("清单末尾缺少合法 CHECKSUM 记录"),
                })?;
        let recorded =
            u64::from_str_radix(hex, 16).map_err(|_| AutosaveError::ManifestInvalid {
                reason_zh: String::from("清单校验和不是合法十六进制整数"),
            })?;
        let mut body = String::new();
        for line in &lines[..lines.len() - 1] {
            body.push_str(line);
            body.push('\n');
        }
        let computed = fnv1a_64(body.as_bytes());
        if computed != recorded {
            return Err(AutosaveError::ManifestInvalid {
                reason_zh: format!(
                    "清单校验和被篡改：预期 {:#018x}，实际 {:#018x}",
                    recorded, computed
                ),
            });
        }
        Ok(computed)
    }
}

#[cfg(test)]
mod tests;
