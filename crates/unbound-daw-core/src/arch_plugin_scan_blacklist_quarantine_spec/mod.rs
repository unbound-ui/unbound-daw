use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const MIN_PROBE_TIMEOUT_MS: u64 = 500;
const MAX_PROBE_TIMEOUT_MS: u64 = 120_000;
const MIN_HARD_KILL_GRACE_MS: u64 = 100;
const MAX_HARD_KILL_GRACE_MS: u64 = 30_000;
const MIN_HEARTBEAT_INTERVAL_MS: u64 = 100;
const MAX_HEARTBEAT_INTERVAL_MS: u64 = 10_000;
const MIN_MEMORY_LIMIT_MB: u32 = 64;
const MAX_MEMORY_LIMIT_MB: u32 = 32_768;
const MAX_CONCURRENT_WORKERS_LIMIT: u16 = 64;
const MAX_HISTORY_PER_PLUGIN_LIMIT: usize = 64;
const MAX_QUARANTINED_ENTRIES_LIMIT: usize = 10_000;
const SHA256_HEX_LEN: usize = 64;
const HEADER_HASH_MIN_LEN: usize = 16;
const MAX_SCAN_BATCH_SIZE: usize = 8_192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    Clap,
    Au,
}

impl PluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::Au => "AU",
        }
    }

    pub fn canonical_extension(self) -> &'static str {
        match self {
            Self::Vst3 => ".vst3",
            Self::Clap => ".clap",
            Self::Au => ".component",
        }
    }

    pub fn is_bundle_directory(self) -> bool {
        match self {
            Self::Vst3 | Self::Au => true,
            Self::Clap => false,
        }
    }

    pub fn priority_weight(self) -> u8 {
        match self {
            Self::Clap => 1,
            Self::Vst3 => 2,
            Self::Au => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetArch {
    X86_64,
    Aarch64,
    Universal,
}

impl TargetArch {
    pub fn label(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::Universal => "universal",
        }
    }

    pub fn is_compatible_with(self, host_arch: TargetArch) -> bool {
        match (self, host_arch) {
            (Self::Universal, _) | (_, Self::Universal) => true,
            (lhs, rhs) => lhs == rhs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanTriggerSource {
    StartupIncremental,
    ManualFullRescan,
    BinaryUpgradeDetected,
    UserForcedRetest,
    WhitelistReverify,
    QuarantineRecoveryProbe,
}

impl ScanTriggerSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::StartupIncremental => "启动增量扫描",
            Self::ManualFullRescan => "手动全量重扫",
            Self::BinaryUpgradeDetected => "二进制升级触发重扫",
            Self::UserForcedRetest => "用户手动强制重测",
            Self::WhitelistReverify => "白名单复检",
            Self::QuarantineRecoveryProbe => "隔离期满恢复探测",
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::UserForcedRetest => 0,
            Self::BinaryUpgradeDetected => 1,
            Self::WhitelistReverify => 2,
            Self::QuarantineRecoveryProbe => 3,
            Self::ManualFullRescan => 4,
            Self::StartupIncremental => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IncrementalMatchMode {
    MtimeAndSizeFast,
    MtimeSizeAndHeaderHash,
    FullContentSha256,
    StrictMetadataAndContentHash,
}

impl IncrementalMatchMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::MtimeAndSizeFast => "修改时间与文件大小快速校验",
            Self::MtimeSizeAndHeaderHash => "时间大小与头部哈希混合校验",
            Self::FullContentSha256 => "全量内容SHA256哈希校验",
            Self::StrictMetadataAndContentHash => "严格元数据与全量哈希双重校验",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IncrementalDecision {
    SkipUnchangedCacheHit,
    RescanNewPlugin,
    RescanBinaryUpgraded,
    RescanMetadataDrifted,
    RescanHashMismatch,
    RescanHostAbiChanged,
    RescanForcedByUser,
    RescanQuarantineExpired,
    SkipPermanentBlacklisted,
    SkipActiveQuarantineCooldown,
}

impl IncrementalDecision {
    pub fn requires_scan(self) -> bool {
        match self {
            Self::SkipUnchangedCacheHit
            | Self::SkipPermanentBlacklisted
            | Self::SkipActiveQuarantineCooldown => false,
            Self::RescanNewPlugin
            | Self::RescanBinaryUpgraded
            | Self::RescanMetadataDrifted
            | Self::RescanHashMismatch
            | Self::RescanHostAbiChanged
            | Self::RescanForcedByUser
            | Self::RescanQuarantineExpired => true,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SkipUnchangedCacheHit => "缓存命中跳过",
            Self::RescanNewPlugin => "新插件首次扫描",
            Self::RescanBinaryUpgraded => "插件升级自动重扫",
            Self::RescanMetadataDrifted => "文件元数据漂移重扫",
            Self::RescanHashMismatch => "二进制哈希失配重扫",
            Self::RescanHostAbiChanged => "宿主ABI变更重扫",
            Self::RescanForcedByUser => "用户强制重测",
            Self::RescanQuarantineExpired => "隔离冷却期满重扫",
            Self::SkipPermanentBlacklisted => "永久黑名单跳过",
            Self::SkipActiveQuarantineCooldown => "自动隔离冷却中跳过",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrashSignalKind {
    SigSegv,
    SigAbrt,
    SigBus,
    SigIll,
    SigFpe,
    SigKill,
    AccessViolation,
    StackOverflow,
    IllegalInstruction,
    AbnormalExitCode(i32),
    UnknownSignal(i32),
}

impl CrashSignalKind {
    pub fn code_label(self) -> String {
        match self {
            Self::SigSegv => String::from("SIGSEGV(段错误)"),
            Self::SigAbrt => String::from("SIGABRT(异常中止)"),
            Self::SigBus => String::from("SIGBUS(总线错误)"),
            Self::SigIll => String::from("SIGILL(非法指令)"),
            Self::SigFpe => String::from("SIGFPE(浮点异常)"),
            Self::SigKill => String::from("SIGKILL(强制终止)"),
            Self::AccessViolation => String::from("ACCESS_VIOLATION(内存访问冲突)"),
            Self::StackOverflow => String::from("STACK_OVERFLOW(栈溢出)"),
            Self::IllegalInstruction => String::from("ILLEGAL_INSTRUCTION(非法指令异常)"),
            Self::AbnormalExitCode(code) => format!("ABNORMAL_EXIT(退出码:{})", code),
            Self::UnknownSignal(sig) => format!("UNKNOWN_SIGNAL(信号:{})", sig),
        }
    }

    pub fn is_severe_memory_fault(self) -> bool {
        matches!(
            self,
            Self::SigSegv
                | Self::SigBus
                | Self::SigIll
                | Self::AccessViolation
                | Self::StackOverflow
                | Self::IllegalInstruction
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanFailureKind {
    SubprocessTimeout,
    SubprocessSignalCrash(CrashSignalKind),
    IpcProtocolCorrupted,
    PluginEntryPointMissing,
    ArchitectureMismatch,
    InvalidDescriptorMetadata,
    LicenseOrDongleBlocked,
    SandboxedIoDenied,
    MemoryLimitExceeded,
    OutOfOrderHeartbeat,
}

impl ScanFailureKind {
    pub fn category_key(self) -> String {
        match self {
            Self::SubprocessTimeout => String::from("子进程扫描超时"),
            Self::SubprocessSignalCrash(sig) => format!("子进程信号崩溃:{}", sig.code_label()),
            Self::IpcProtocolCorrupted => String::from("IPC通信协议损坏"),
            Self::PluginEntryPointMissing => String::from("插件导出入口缺失"),
            Self::ArchitectureMismatch => String::from("目标指令集架构不匹配"),
            Self::InvalidDescriptorMetadata => String::from("插件描述符元数据非法"),
            Self::LicenseOrDongleBlocked => String::from("授权或加密狗校验受阻"),
            Self::SandboxedIoDenied => String::from("沙盒文件IO访问被拒绝"),
            Self::MemoryLimitExceeded => String::from("子进程内存配额超限"),
            Self::OutOfOrderHeartbeat => String::from("子进程心跳序列错乱"),
        }
    }

    pub fn is_crash_class(self) -> bool {
        matches!(
            self,
            Self::SubprocessSignalCrash(_) | Self::MemoryLimitExceeded | Self::IpcProtocolCorrupted
        )
    }

    pub fn is_timeout_class(self) -> bool {
        matches!(self, Self::SubprocessTimeout | Self::OutOfOrderHeartbeat)
    }

    pub fn recommended_severity(self) -> BlacklistSeverity {
        match self {
            Self::SubprocessSignalCrash(sig) if sig.is_severe_memory_fault() => {
                BlacklistSeverity::HardCrash
            }
            Self::SubprocessSignalCrash(_)
            | Self::MemoryLimitExceeded
            | Self::IpcProtocolCorrupted
            | Self::PluginEntryPointMissing
            | Self::ArchitectureMismatch => BlacklistSeverity::HardCrash,
            Self::SubprocessTimeout
            | Self::InvalidDescriptorMetadata
            | Self::LicenseOrDongleBlocked
            | Self::SandboxedIoDenied
            | Self::OutOfOrderHeartbeat => BlacklistSeverity::SoftTransient,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuarantineLifecycleState {
    Unknown,
    PendingScan,
    Scanning,
    VerifiedActive,
    ProbationRetest,
    QuarantinedAuto,
    QuarantinedPermanent,
    WhitelistedForced,
    RetiredMissing,
}

impl QuarantineLifecycleState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "未知状态",
            Self::PendingScan => "待扫描排队",
            Self::Scanning => "子进程扫描中",
            Self::VerifiedActive => "已验证可用",
            Self::ProbationRetest => "重测观察期",
            Self::QuarantinedAuto => "自动隔离黑名单",
            Self::QuarantinedPermanent => "永久隔离黑名单",
            Self::WhitelistedForced => "用户强制白名单",
            Self::RetiredMissing => "文件缺失已下线",
        }
    }

    pub fn is_loadable(self) -> bool {
        matches!(self, Self::VerifiedActive | Self::WhitelistedForced)
    }

    pub fn is_quarantined(self) -> bool {
        matches!(self, Self::QuarantinedAuto | Self::QuarantinedPermanent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlacklistSeverity {
    SoftTransient,
    HardCrash,
    PermanentBlocked,
}

impl BlacklistSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::SoftTransient => "软性瞬态隔离",
            Self::HardCrash => "硬性崩溃隔离",
            Self::PermanentBlocked => "永久封禁隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetestCommand {
    RequestUserForceRetest,
    PromoteToWhitelist,
    ApproveAfterCleanProbe,
    RevokeWhitelistToQuarantine,
    ResetFailureCounters,
    MarkBinaryMissing,
}

impl RetestCommand {
    pub fn label(self) -> &'static str {
        match self {
            Self::RequestUserForceRetest => "申请用户手动强制重测",
            Self::PromoteToWhitelist => "强制提升至白名单",
            Self::ApproveAfterCleanProbe => "洁净探测通过转正",
            Self::RevokeWhitelistToQuarantine => "撤销白名单并重新隔离",
            Self::ResetFailureCounters => "清零失败计数并重置待扫",
            Self::MarkBinaryMissing => "标记二进制缺失下线",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyField(String),
    InvalidRange {
        field: String,
        detail: String,
    },
    DuplicateEntry(String),
    EntryNotFound(String),
    InvalidStateTransition {
        plugin_key: String,
        from: QuarantineLifecycleState,
        action: String,
    },
    QuotaExceeded {
        resource: String,
        limit: usize,
    },
    InvalidHashFormat {
        field: String,
        detail: String,
    },
    InvalidPathFormat {
        path: String,
        detail: String,
    },
    PolicyConflict(String),
    BatchCapacityExceeded {
        actual: usize,
        limit: usize,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "必填字段为空：{}", field),
            Self::InvalidRange { field, detail } => {
                write!(f, "参数范围非法（{}）：{}", field, detail)
            }
            Self::DuplicateEntry(key) => write!(f, "检测到重复条目：{}", key),
            Self::EntryNotFound(key) => write!(f, "未找到指定插件记录：{}", key),
            Self::InvalidStateTransition {
                plugin_key,
                from,
                action,
            } => write!(
                f,
                "插件 {} 状态迁移非法：当前处于「{}」，不允许执行「{}」",
                plugin_key,
                from.label(),
                action
            ),
            Self::QuotaExceeded { resource, limit } => {
                write!(f, "资源配额已达上限（{}，最大允许 {}）", resource, limit)
            }
            Self::InvalidHashFormat { field, detail } => {
                write!(f, "哈希格式非法（{}）：{}", field, detail)
            }
            Self::InvalidPathFormat { path, detail } => {
                write!(f, "插件路径格式非法（{}）：{}", path, detail)
            }
            Self::PolicyConflict(detail) => write!(f, "扫描与隔离策略冲突：{}", detail),
            Self::BatchCapacityExceeded { actual, limit } => {
                write!(
                    f,
                    "单批扫描候选数量超限：当前 {} 项，上限 {} 项",
                    actual, limit
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryFingerprint {
    pub plugin_path: String,
    pub format: PluginFormat,
    pub arch: TargetArch,
    pub file_size_bytes: u64,
    pub mtime_epoch_ms: u64,
    pub header_hash_hex: String,
    pub content_sha256_hex: String,
    pub bundle_version: String,
    pub host_abi_revision: u32,
}

impl BinaryFingerprint {
    pub fn validate(&self) -> Result<(), SpecError> {
        let trimmed_path = self.plugin_path.trim();
        if trimmed_path.is_empty() {
            return Err(SpecError::EmptyField(String::from("plugin_path")));
        }
        if trimmed_path.contains('\0') {
            return Err(SpecError::InvalidPathFormat {
                path: self.plugin_path.clone(),
                detail: String::from("路径包含非法空字节"),
            });
        }
        let ext = self.format.canonical_extension();
        if !trimmed_path.to_ascii_lowercase().ends_with(ext) {
            return Err(SpecError::InvalidPathFormat {
                path: self.plugin_path.clone(),
                detail: format!("格式 {} 要求路径以 {} 结尾", self.format.label(), ext),
            });
        }
        if self.file_size_bytes == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("file_size_bytes"),
                detail: String::from("二进制文件大小必须大于 0 字节"),
            });
        }
        if self.mtime_epoch_ms == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("mtime_epoch_ms"),
                detail: String::from("修改时间戳必须大于 0"),
            });
        }
        validate_hex_digest(
            "header_hash_hex",
            &self.header_hash_hex,
            HEADER_HASH_MIN_LEN,
            SHA256_HEX_LEN,
        )?;
        validate_hex_digest(
            "content_sha256_hex",
            &self.content_sha256_hex,
            SHA256_HEX_LEN,
            SHA256_HEX_LEN,
        )?;
        if self.bundle_version.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("bundle_version")));
        }
        if self.host_abi_revision == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("host_abi_revision"),
                detail: String::from("宿主 ABI 版本号必须大于 0"),
            });
        }
        Ok(())
    }

    pub fn diff_against(&self, cached: &BinaryFingerprint) -> FingerprintDelta {
        FingerprintDelta {
            size_changed: self.file_size_bytes != cached.file_size_bytes,
            mtime_changed: self.mtime_epoch_ms != cached.mtime_epoch_ms,
            header_hash_changed: !self
                .header_hash_hex
                .eq_ignore_ascii_case(&cached.header_hash_hex),
            content_hash_changed: !self
                .content_sha256_hex
                .eq_ignore_ascii_case(&cached.content_sha256_hex),
            version_changed: self.bundle_version != cached.bundle_version,
            host_abi_changed: self.host_abi_revision != cached.host_abi_revision,
            arch_changed: self.arch != cached.arch,
        }
    }

    pub fn fingerprint_digest_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = fnv1a_update_str(h, &self.plugin_path);
        h = fnv1a_update_str(h, self.format.label());
        h = fnv1a_update_str(h, self.arch.label());
        h = fnv1a_update_u64(h, self.file_size_bytes);
        h = fnv1a_update_u64(h, self.mtime_epoch_ms);
        h = fnv1a_update_str(h, &self.header_hash_hex.to_ascii_lowercase());
        h = fnv1a_update_str(h, &self.content_sha256_hex.to_ascii_lowercase());
        h = fnv1a_update_str(h, &self.bundle_version);
        h = fnv1a_update_u64(h, u64::from(self.host_abi_revision));
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingerprintDelta {
    pub size_changed: bool,
    pub mtime_changed: bool,
    pub header_hash_changed: bool,
    pub content_hash_changed: bool,
    pub version_changed: bool,
    pub host_abi_changed: bool,
    pub arch_changed: bool,
}

impl FingerprintDelta {
    pub fn has_binary_upgrade(&self) -> bool {
        self.version_changed || self.content_hash_changed || self.arch_changed
    }

    pub fn is_exact_match(&self) -> bool {
        !self.size_changed
            && !self.mtime_changed
            && !self.header_hash_changed
            && !self.content_hash_changed
            && !self.version_changed
            && !self.host_abi_changed
            && !self.arch_changed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprocessGuardPolicy {
    pub probe_timeout_ms: u64,
    pub hard_kill_grace_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub max_missed_heartbeats: u32,
    pub memory_limit_mb: u32,
    pub max_concurrent_workers: u16,
    pub isolate_env_vars: bool,
    pub disable_gui_init_during_scan: bool,
    pub capture_crash_minidump: bool,
}

impl SubprocessGuardPolicy {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.probe_timeout_ms < MIN_PROBE_TIMEOUT_MS
            || self.probe_timeout_ms > MAX_PROBE_TIMEOUT_MS
        {
            return Err(SpecError::InvalidRange {
                field: String::from("probe_timeout_ms"),
                detail: format!(
                    "子进程探测超时必须在 {}–{} ms 之间",
                    MIN_PROBE_TIMEOUT_MS, MAX_PROBE_TIMEOUT_MS
                ),
            });
        }
        if self.hard_kill_grace_ms < MIN_HARD_KILL_GRACE_MS
            || self.hard_kill_grace_ms > MAX_HARD_KILL_GRACE_MS
        {
            return Err(SpecError::InvalidRange {
                field: String::from("hard_kill_grace_ms"),
                detail: format!(
                    "强制终止宽限期必须在 {}–{} ms 之间",
                    MIN_HARD_KILL_GRACE_MS, MAX_HARD_KILL_GRACE_MS
                ),
            });
        }
        if self.heartbeat_interval_ms < MIN_HEARTBEAT_INTERVAL_MS
            || self.heartbeat_interval_ms > MAX_HEARTBEAT_INTERVAL_MS
        {
            return Err(SpecError::InvalidRange {
                field: String::from("heartbeat_interval_ms"),
                detail: format!(
                    "心跳周期必须在 {}–{} ms 之间",
                    MIN_HEARTBEAT_INTERVAL_MS, MAX_HEARTBEAT_INTERVAL_MS
                ),
            });
        }
        if self.max_missed_heartbeats == 0 || self.max_missed_heartbeats > 20 {
            return Err(SpecError::InvalidRange {
                field: String::from("max_missed_heartbeats"),
                detail: String::from("允许丢失心跳次数必须在 1–20 之间"),
            });
        }
        let heartbeat_budget = self
            .heartbeat_interval_ms
            .saturating_mul(u64::from(self.max_missed_heartbeats));
        if heartbeat_budget > self.probe_timeout_ms {
            return Err(SpecError::PolicyConflict(String::from(
                "心跳超时预算不得超过子进程总探测超时",
            )));
        }
        if self.memory_limit_mb < MIN_MEMORY_LIMIT_MB || self.memory_limit_mb > MAX_MEMORY_LIMIT_MB
        {
            return Err(SpecError::InvalidRange {
                field: String::from("memory_limit_mb"),
                detail: format!(
                    "子进程内存上限必须在 {}–{} MB 之间",
                    MIN_MEMORY_LIMIT_MB, MAX_MEMORY_LIMIT_MB
                ),
            });
        }
        if self.max_concurrent_workers == 0
            || self.max_concurrent_workers > MAX_CONCURRENT_WORKERS_LIMIT
        {
            return Err(SpecError::InvalidRange {
                field: String::from("max_concurrent_workers"),
                detail: format!(
                    "并发扫描子进程数必须在 1–{} 之间",
                    MAX_CONCURRENT_WORKERS_LIMIT
                ),
            });
        }
        Ok(())
    }

    pub fn effective_deadline_ms(&self) -> u64 {
        self.probe_timeout_ms
            .saturating_add(self.hard_kill_grace_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinePolicy {
    pub auto_blacklist_crash_threshold: u32,
    pub auto_blacklist_timeout_threshold: u32,
    pub permanent_block_threshold: u32,
    pub soft_quarantine_cooldown_sec: u64,
    pub auto_rescan_on_upgrade: bool,
    pub allow_user_whitelist_override: bool,
    pub whitelist_requires_clean_probes: u32,
    pub max_failure_history_per_plugin: usize,
    pub max_quarantined_entries: usize,
}

impl QuarantinePolicy {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.auto_blacklist_crash_threshold == 0 || self.auto_blacklist_crash_threshold > 10 {
            return Err(SpecError::InvalidRange {
                field: String::from("auto_blacklist_crash_threshold"),
                detail: String::from("崩溃自动拉黑阈值必须在 1–10 之间"),
            });
        }
        if self.auto_blacklist_timeout_threshold == 0 || self.auto_blacklist_timeout_threshold > 10
        {
            return Err(SpecError::InvalidRange {
                field: String::from("auto_blacklist_timeout_threshold"),
                detail: String::from("超时自动拉黑阈值必须在 1–10 之间"),
            });
        }
        let max_auto = self
            .auto_blacklist_crash_threshold
            .max(self.auto_blacklist_timeout_threshold);
        if self.permanent_block_threshold < max_auto || self.permanent_block_threshold > 30 {
            return Err(SpecError::PolicyConflict(String::from(
                "永久封禁阈值必须大于等于自动拉黑阈值且不超过 30",
            )));
        }
        if self.soft_quarantine_cooldown_sec < 60 || self.soft_quarantine_cooldown_sec > 2_592_000 {
            return Err(SpecError::InvalidRange {
                field: String::from("soft_quarantine_cooldown_sec"),
                detail: String::from("软隔离冷却时长必须在 60–2592000 秒之间"),
            });
        }
        if self.whitelist_requires_clean_probes == 0 || self.whitelist_requires_clean_probes > 5 {
            return Err(SpecError::InvalidRange {
                field: String::from("whitelist_requires_clean_probes"),
                detail: String::from("白名单转正所需洁净探测次数必须在 1–5 之间"),
            });
        }
        if self.max_failure_history_per_plugin == 0
            || self.max_failure_history_per_plugin > MAX_HISTORY_PER_PLUGIN_LIMIT
        {
            return Err(SpecError::InvalidRange {
                field: String::from("max_failure_history_per_plugin"),
                detail: format!(
                    "单插件失败历史保留条数必须在 1–{} 之间",
                    MAX_HISTORY_PER_PLUGIN_LIMIT
                ),
            });
        }
        if self.max_quarantined_entries == 0
            || self.max_quarantined_entries > MAX_QUARANTINED_ENTRIES_LIMIT
        {
            return Err(SpecError::InvalidRange {
                field: String::from("max_quarantined_entries"),
                detail: format!(
                    "最大隔离黑名单容量必须在 1–{} 之间",
                    MAX_QUARANTINED_ENTRIES_LIMIT
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncrementalCachePolicy {
    pub match_mode: IncrementalMatchMode,
    pub mtime_skew_tolerance_ms: u64,
    pub require_host_abi_match: bool,
    pub max_cache_age_sec: u64,
    pub verify_missing_files_on_startup: bool,
}

impl IncrementalCachePolicy {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.mtime_skew_tolerance_ms > 10_000 {
            return Err(SpecError::InvalidRange {
                field: String::from("mtime_skew_tolerance_ms"),
                detail: String::from("文件修改时间容差不得超过 10000 ms"),
            });
        }
        if self.max_cache_age_sec < 300 || self.max_cache_age_sec > 31_536_000 {
            return Err(SpecError::InvalidRange {
                field: String::from("max_cache_age_sec"),
                detail: String::from("增量缓存最大有效时长必须在 300–31536000 秒之间"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginScanSpecConfig {
    pub spec_id: String,
    pub profile_name: String,
    pub host_arch: TargetArch,
    pub host_abi_revision: u32,
    pub enabled_formats: BTreeSet<PluginFormat>,
    pub subprocess_guard: SubprocessGuardPolicy,
    pub quarantine_policy: QuarantinePolicy,
    pub cache_policy: IncrementalCachePolicy,
}

impl PluginScanSpecConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.spec_id.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("spec_id")));
        }
        if self.profile_name.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("profile_name")));
        }
        if self.host_abi_revision == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("host_abi_revision"),
                detail: String::from("宿主 ABI 版本号必须大于 0"),
            });
        }
        if self.enabled_formats.is_empty() {
            return Err(SpecError::EmptyField(String::from("enabled_formats")));
        }
        self.subprocess_guard.validate()?;
        self.quarantine_policy.validate()?;
        self.cache_policy.validate()?;
        Ok(())
    }

    pub fn config_digest_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = fnv1a_update_str(h, &self.spec_id);
        h = fnv1a_update_str(h, &self.profile_name);
        h = fnv1a_update_str(h, self.host_arch.label());
        h = fnv1a_update_u64(h, u64::from(self.host_abi_revision));
        for fmt_item in &self.enabled_formats {
            h = fnv1a_update_str(h, fmt_item.label());
        }
        h = fnv1a_update_u64(h, self.subprocess_guard.probe_timeout_ms);
        h = fnv1a_update_u64(h, self.subprocess_guard.hard_kill_grace_ms);
        h = fnv1a_update_u64(h, u64::from(self.subprocess_guard.max_concurrent_workers));
        h = fnv1a_update_u64(
            h,
            u64::from(self.quarantine_policy.auto_blacklist_crash_threshold),
        );
        h = fnv1a_update_u64(
            h,
            u64::from(self.quarantine_policy.auto_blacklist_timeout_threshold),
        );
        h = fnv1a_update_u64(
            h,
            u64::from(self.quarantine_policy.permanent_block_threshold),
        );
        h = fnv1a_update_u64(h, self.quarantine_policy.soft_quarantine_cooldown_sec);
        h = fnv1a_update_str(h, self.cache_policy.match_mode.label());
        h = fnv1a_update_u64(h, self.cache_policy.mtime_skew_tolerance_ms);
        h
    }

    pub fn standard_studio_preset() -> Self {
        let mut enabled_formats = BTreeSet::new();
        enabled_formats.insert(PluginFormat::Vst3);
        enabled_formats.insert(PluginFormat::Clap);
        enabled_formats.insert(PluginFormat::Au);
        Self {
            spec_id: String::from("arch-w99-standard-studio"),
            profile_name: String::from("标准工作室均衡扫描规范"),
            host_arch: TargetArch::X86_64,
            host_abi_revision: 12,
            enabled_formats,
            subprocess_guard: SubprocessGuardPolicy {
                probe_timeout_ms: 8_000,
                hard_kill_grace_ms: 1_500,
                heartbeat_interval_ms: 1_000,
                max_missed_heartbeats: 4,
                memory_limit_mb: 2_048,
                max_concurrent_workers: 4,
                isolate_env_vars: true,
                disable_gui_init_during_scan: true,
                capture_crash_minidump: true,
            },
            quarantine_policy: QuarantinePolicy {
                auto_blacklist_crash_threshold: 1,
                auto_blacklist_timeout_threshold: 2,
                permanent_block_threshold: 4,
                soft_quarantine_cooldown_sec: 86_400,
                auto_rescan_on_upgrade: true,
                allow_user_whitelist_override: true,
                whitelist_requires_clean_probes: 2,
                max_failure_history_per_plugin: 16,
                max_quarantined_entries: 2_048,
            },
            cache_policy: IncrementalCachePolicy {
                match_mode: IncrementalMatchMode::MtimeSizeAndHeaderHash,
                mtime_skew_tolerance_ms: 2_000,
                require_host_abi_match: true,
                max_cache_age_sec: 2_592_000,
                verify_missing_files_on_startup: true,
            },
        }
    }

    pub fn strict_live_stage_preset() -> Self {
        let mut enabled_formats = BTreeSet::new();
        enabled_formats.insert(PluginFormat::Vst3);
        enabled_formats.insert(PluginFormat::Clap);
        Self {
            spec_id: String::from("arch-w99-strict-live-stage"),
            profile_name: String::from("现场演出零容忍严格隔离规范"),
            host_arch: TargetArch::Aarch64,
            host_abi_revision: 12,
            enabled_formats,
            subprocess_guard: SubprocessGuardPolicy {
                probe_timeout_ms: 5_000,
                hard_kill_grace_ms: 500,
                heartbeat_interval_ms: 500,
                max_missed_heartbeats: 3,
                memory_limit_mb: 1_024,
                max_concurrent_workers: 2,
                isolate_env_vars: true,
                disable_gui_init_during_scan: true,
                capture_crash_minidump: true,
            },
            quarantine_policy: QuarantinePolicy {
                auto_blacklist_crash_threshold: 1,
                auto_blacklist_timeout_threshold: 1,
                permanent_block_threshold: 2,
                soft_quarantine_cooldown_sec: 604_800,
                auto_rescan_on_upgrade: false,
                allow_user_whitelist_override: false,
                whitelist_requires_clean_probes: 3,
                max_failure_history_per_plugin: 32,
                max_quarantined_entries: 4_096,
            },
            cache_policy: IncrementalCachePolicy {
                match_mode: IncrementalMatchMode::StrictMetadataAndContentHash,
                mtime_skew_tolerance_ms: 0,
                require_host_abi_match: true,
                max_cache_age_sec: 604_800,
                verify_missing_files_on_startup: true,
            },
        }
    }

    pub fn fast_incremental_dev_preset() -> Self {
        let mut enabled_formats = BTreeSet::new();
        enabled_formats.insert(PluginFormat::Vst3);
        enabled_formats.insert(PluginFormat::Clap);
        enabled_formats.insert(PluginFormat::Au);
        Self {
            spec_id: String::from("arch-w99-fast-incremental-dev"),
            profile_name: String::from("开发调试极速增量缓存规范"),
            host_arch: TargetArch::Universal,
            host_abi_revision: 12,
            enabled_formats,
            subprocess_guard: SubprocessGuardPolicy {
                probe_timeout_ms: 15_000,
                hard_kill_grace_ms: 2_000,
                heartbeat_interval_ms: 1_500,
                max_missed_heartbeats: 5,
                memory_limit_mb: 4_096,
                max_concurrent_workers: 8,
                isolate_env_vars: false,
                disable_gui_init_during_scan: true,
                capture_crash_minidump: true,
            },
            quarantine_policy: QuarantinePolicy {
                auto_blacklist_crash_threshold: 2,
                auto_blacklist_timeout_threshold: 3,
                permanent_block_threshold: 6,
                soft_quarantine_cooldown_sec: 3_600,
                auto_rescan_on_upgrade: true,
                allow_user_whitelist_override: true,
                whitelist_requires_clean_probes: 1,
                max_failure_history_per_plugin: 24,
                max_quarantined_entries: 1_024,
            },
            cache_policy: IncrementalCachePolicy {
                match_mode: IncrementalMatchMode::MtimeAndSizeFast,
                mtime_skew_tolerance_ms: 5_000,
                require_host_abi_match: false,
                max_cache_age_sec: 7_776_000,
                verify_missing_files_on_startup: false,
            },
        }
    }

    pub fn forensic_audit_preset() -> Self {
        let mut enabled_formats = BTreeSet::new();
        enabled_formats.insert(PluginFormat::Vst3);
        enabled_formats.insert(PluginFormat::Clap);
        enabled_formats.insert(PluginFormat::Au);
        Self {
            spec_id: String::from("arch-w99-forensic-audit"),
            profile_name: String::from("全量哈希取证与崩溃审计规范"),
            host_arch: TargetArch::X86_64,
            host_abi_revision: 12,
            enabled_formats,
            subprocess_guard: SubprocessGuardPolicy {
                probe_timeout_ms: 20_000,
                hard_kill_grace_ms: 3_000,
                heartbeat_interval_ms: 1_000,
                max_missed_heartbeats: 6,
                memory_limit_mb: 2_048,
                max_concurrent_workers: 2,
                isolate_env_vars: true,
                disable_gui_init_during_scan: true,
                capture_crash_minidump: true,
            },
            quarantine_policy: QuarantinePolicy {
                auto_blacklist_crash_threshold: 1,
                auto_blacklist_timeout_threshold: 1,
                permanent_block_threshold: 3,
                soft_quarantine_cooldown_sec: 172_800,
                auto_rescan_on_upgrade: true,
                allow_user_whitelist_override: true,
                whitelist_requires_clean_probes: 3,
                max_failure_history_per_plugin: 64,
                max_quarantined_entries: 4_096,
            },
            cache_policy: IncrementalCachePolicy {
                match_mode: IncrementalMatchMode::FullContentSha256,
                mtime_skew_tolerance_ms: 0,
                require_host_abi_match: true,
                max_cache_age_sec: 86_400,
                verify_missing_files_on_startup: true,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureRecord {
    pub sequence_id: u64,
    pub timestamp_epoch_ms: u64,
    pub trigger: ScanTriggerSource,
    pub failure_kind: ScanFailureKind,
    pub elapsed_ms: u64,
    pub peak_memory_mb: u32,
    pub worker_pid: u32,
    pub bundle_version: String,
    pub content_sha256_hex: String,
    pub diagnostic_summary: String,
}

impl FailureRecord {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.sequence_id == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("sequence_id"),
                detail: String::from("失败记录序号必须大于 0"),
            });
        }
        if self.timestamp_epoch_ms == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("timestamp_epoch_ms"),
                detail: String::from("失败记录时间戳必须大于 0"),
            });
        }
        if self.worker_pid == 0 {
            return Err(SpecError::InvalidRange {
                field: String::from("worker_pid"),
                detail: String::from("扫描子进程 PID 必须大于 0"),
            });
        }
        if self.bundle_version.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("bundle_version")));
        }
        validate_hex_digest(
            "content_sha256_hex",
            &self.content_sha256_hex,
            SHA256_HEX_LEN,
            SHA256_HEX_LEN,
        )?;
        if self.diagnostic_summary.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("diagnostic_summary")));
        }
        Ok(())
    }

    pub fn is_hard_crash(&self) -> bool {
        self.failure_kind.is_crash_class()
    }

    pub fn is_timeout(&self) -> bool {
        self.failure_kind.is_timeout_class()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptorSummary {
    pub plugin_uid: String,
    pub display_name: String,
    pub vendor: String,
    pub category: String,
    pub audio_input_channels: u16,
    pub audio_output_channels: u16,
    pub supports_midi: bool,
    pub latency_samples: u32,
    pub is_64bit_float_capable: bool,
}

impl PluginDescriptorSummary {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.plugin_uid.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("plugin_uid")));
        }
        if self.display_name.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("display_name")));
        }
        if self.vendor.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("vendor")));
        }
        if self.category.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("category")));
        }
        if self.audio_input_channels == 0 && self.audio_output_channels == 0 && !self.supports_midi
        {
            return Err(SpecError::PolicyConflict(String::from(
                "插件必须至少声明音频通道或 MIDI 处理能力",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubprocessProbeOutcome {
    Succeeded {
        descriptor: PluginDescriptorSummary,
        elapsed_ms: u64,
        peak_memory_mb: u32,
        worker_pid: u32,
    },
    Failed {
        failure_kind: ScanFailureKind,
        elapsed_ms: u64,
        peak_memory_mb: u32,
        worker_pid: u32,
        diagnostic_summary: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCacheRecord {
    pub plugin_key: String,
    pub state: QuarantineLifecycleState,
    pub severity: Option<BlacklistSeverity>,
    pub fingerprint: BinaryFingerprint,
    pub descriptor: Option<PluginDescriptorSummary>,
    pub last_scan_epoch_ms: u64,
    pub quarantine_until_epoch_ms: Option<u64>,
    pub consecutive_crash_count: u32,
    pub consecutive_timeout_count: u32,
    pub total_failure_count: u32,
    pub clean_probe_streak: u32,
    pub whitelist_reason: Option<String>,
    pub failure_history: Vec<FailureRecord>,
    pub state_revision: u64,
}

impl PluginCacheRecord {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.plugin_key.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("plugin_key")));
        }
        self.fingerprint.validate()?;
        if let Some(desc) = &self.descriptor {
            desc.validate()?;
        }
        if self.state == QuarantineLifecycleState::VerifiedActive && self.descriptor.is_none() {
            return Err(SpecError::PolicyConflict(String::from(
                "已验证可用状态的插件必须携带有效描述符摘要",
            )));
        }
        if self.state.is_quarantined() && self.severity.is_none() {
            return Err(SpecError::PolicyConflict(String::from(
                "隔离状态插件必须标注黑名单严重级别",
            )));
        }
        for record in &self.failure_history {
            record.validate()?;
        }
        Ok(())
    }

    pub fn is_loadable_by_host(&self) -> bool {
        self.state.is_loadable() && self.descriptor.is_some()
    }

    pub fn is_in_quarantine(&self) -> bool {
        self.state.is_quarantined()
    }

    pub fn latest_failure(&self) -> Option<&FailureRecord> {
        self.failure_history.last()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionEvent {
    pub plugin_key: String,
    pub from_state: QuarantineLifecycleState,
    pub to_state: QuarantineLifecycleState,
    pub reason: String,
    pub timestamp_epoch_ms: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanPlanItem {
    pub plugin_key: String,
    pub decision: IncrementalDecision,
    pub trigger: ScanTriggerSource,
    pub priority_rank: u8,
    pub requires_isolated_worker: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanBatchSummary {
    pub total_candidates: usize,
    pub skipped_cache_hit: usize,
    pub scheduled_new: usize,
    pub scheduled_upgraded: usize,
    pub scheduled_forced: usize,
    pub scheduled_other: usize,
    pub blocked_permanent: usize,
    pub skipped_cooldown: usize,
    pub estimated_worst_case_ms: u64,
    pub deterministic_plan_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineAuditReport {
    pub total_plugins: usize,
    pub verified_active: usize,
    pub whitelisted_forced: usize,
    pub quarantined_auto: usize,
    pub quarantined_permanent: usize,
    pub probation_retest: usize,
    pub retired_missing: usize,
    pub scanning_in_flight: usize,
    pub format_breakdown: BTreeMap<PluginFormat, usize>,
    pub failure_kind_counts: BTreeMap<String, usize>,
    pub stale_quarantine_keys: BTreeSet<String>,
    pub config_digest: u64,
}

#[derive(Debug, Clone)]
pub struct PluginScanQuarantineEngine {
    config: PluginScanSpecConfig,
    records: BTreeMap<String, PluginCacheRecord>,
    transition_log: Vec<TransitionEvent>,
    next_failure_seq: u64,
    active_workers: BTreeMap<String, u64>,
}

impl PluginScanQuarantineEngine {
    pub fn new(config: PluginScanSpecConfig) -> Result<Self, SpecError> {
        config.validate()?;
        Ok(Self {
            config,
            records: BTreeMap::new(),
            transition_log: Vec::new(),
            next_failure_seq: 1,
            active_workers: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &PluginScanSpecConfig {
        &self.config
    }

    pub fn record(&self, plugin_key: &str) -> Option<&PluginCacheRecord> {
        self.records.get(plugin_key)
    }

    pub fn records(&self) -> &BTreeMap<String, PluginCacheRecord> {
        &self.records
    }

    pub fn transition_log(&self) -> &[TransitionEvent] {
        &self.transition_log
    }

    pub fn active_worker_count(&self) -> usize {
        self.active_workers.len()
    }

    pub fn seed_cached_record(&mut self, record: PluginCacheRecord) -> Result<(), SpecError> {
        record.validate()?;
        if self.records.contains_key(&record.plugin_key) {
            return Err(SpecError::DuplicateEntry(record.plugin_key));
        }
        if record.is_in_quarantine()
            && self.count_quarantined_records()
                >= self.config.quarantine_policy.max_quarantined_entries
        {
            return Err(SpecError::QuotaExceeded {
                resource: String::from("隔离黑名单容量"),
                limit: self.config.quarantine_policy.max_quarantined_entries,
            });
        }
        for failure in &record.failure_history {
            if failure.sequence_id >= self.next_failure_seq {
                self.next_failure_seq = failure.sequence_id.saturating_add(1);
            }
        }
        self.records.insert(record.plugin_key.clone(), record);
        Ok(())
    }

    pub fn evaluate_incremental_decision(
        &self,
        plugin_key: &str,
        candidate: &BinaryFingerprint,
        now_epoch_ms: u64,
        force_retest: bool,
    ) -> Result<IncrementalDecision, SpecError> {
        if plugin_key.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("plugin_key")));
        }
        candidate.validate()?;
        if !self.config.enabled_formats.contains(&candidate.format) {
            return Err(SpecError::PolicyConflict(format!(
                "当前规范未启用 {} 格式插件扫描",
                candidate.format.label()
            )));
        }

        let cached = match self.records.get(plugin_key) {
            Some(entry) => entry,
            None => return Ok(IncrementalDecision::RescanNewPlugin),
        };

        if force_retest {
            return Ok(IncrementalDecision::RescanForcedByUser);
        }

        let delta = candidate.diff_against(&cached.fingerprint);
        if delta.has_binary_upgrade() {
            if cached.state == QuarantineLifecycleState::QuarantinedPermanent
                && !self.config.quarantine_policy.auto_rescan_on_upgrade
            {
                return Ok(IncrementalDecision::SkipPermanentBlacklisted);
            }
            if self.config.quarantine_policy.auto_rescan_on_upgrade {
                return Ok(IncrementalDecision::RescanBinaryUpgraded);
            }
        }

        if cached.state == QuarantineLifecycleState::QuarantinedPermanent {
            return Ok(IncrementalDecision::SkipPermanentBlacklisted);
        }

        if cached.state == QuarantineLifecycleState::QuarantinedAuto {
            if let Some(until_ms) = cached.quarantine_until_epoch_ms {
                if now_epoch_ms >= until_ms {
                    return Ok(IncrementalDecision::RescanQuarantineExpired);
                }
            }
            return Ok(IncrementalDecision::SkipActiveQuarantineCooldown);
        }

        if cached.state == QuarantineLifecycleState::RetiredMissing
            || cached.state == QuarantineLifecycleState::PendingScan
            || cached.state == QuarantineLifecycleState::ProbationRetest
        {
            return Ok(IncrementalDecision::RescanNewPlugin);
        }

        if self.config.cache_policy.require_host_abi_match
            && candidate.host_abi_revision != self.config.host_abi_revision
        {
            return Ok(IncrementalDecision::RescanHostAbiChanged);
        }
        if self.config.cache_policy.require_host_abi_match && delta.host_abi_changed {
            return Ok(IncrementalDecision::RescanHostAbiChanged);
        }

        let cache_age_ms = now_epoch_ms.saturating_sub(cached.last_scan_epoch_ms);
        let max_age_ms = self
            .config
            .cache_policy
            .max_cache_age_sec
            .saturating_mul(1_000);
        if cache_age_ms > max_age_ms {
            return Ok(IncrementalDecision::RescanMetadataDrifted);
        }

        let mtime_drifted =
            abs_diff_u64(candidate.mtime_epoch_ms, cached.fingerprint.mtime_epoch_ms)
                > self.config.cache_policy.mtime_skew_tolerance_ms;

        match self.config.cache_policy.match_mode {
            IncrementalMatchMode::MtimeAndSizeFast => {
                if delta.size_changed || mtime_drifted {
                    Ok(IncrementalDecision::RescanMetadataDrifted)
                } else {
                    Ok(IncrementalDecision::SkipUnchangedCacheHit)
                }
            }
            IncrementalMatchMode::MtimeSizeAndHeaderHash => {
                if delta.header_hash_changed {
                    Ok(IncrementalDecision::RescanHashMismatch)
                } else if delta.size_changed || mtime_drifted {
                    Ok(IncrementalDecision::RescanMetadataDrifted)
                } else {
                    Ok(IncrementalDecision::SkipUnchangedCacheHit)
                }
            }
            IncrementalMatchMode::FullContentSha256 => {
                if delta.content_hash_changed {
                    Ok(IncrementalDecision::RescanHashMismatch)
                } else {
                    Ok(IncrementalDecision::SkipUnchangedCacheHit)
                }
            }
            IncrementalMatchMode::StrictMetadataAndContentHash => {
                if delta.content_hash_changed || delta.header_hash_changed {
                    Ok(IncrementalDecision::RescanHashMismatch)
                } else if delta.size_changed || mtime_drifted || delta.version_changed {
                    Ok(IncrementalDecision::RescanMetadataDrifted)
                } else {
                    Ok(IncrementalDecision::SkipUnchangedCacheHit)
                }
            }
        }
    }

    pub fn build_scan_plan(
        &self,
        candidates: &BTreeMap<String, BinaryFingerprint>,
        now_epoch_ms: u64,
        forced_keys: &BTreeSet<String>,
    ) -> Result<(Vec<ScanPlanItem>, ScanBatchSummary), SpecError> {
        if candidates.len() > MAX_SCAN_BATCH_SIZE {
            return Err(SpecError::BatchCapacityExceeded {
                actual: candidates.len(),
                limit: MAX_SCAN_BATCH_SIZE,
            });
        }

        let mut plan_items = Vec::new();
        let mut skipped_cache_hit = 0usize;
        let mut scheduled_new = 0usize;
        let mut scheduled_upgraded = 0usize;
        let mut scheduled_forced = 0usize;
        let mut scheduled_other = 0usize;
        let mut blocked_permanent = 0usize;
        let mut skipped_cooldown = 0usize;

        for (plugin_key, candidate) in candidates {
            let is_forced = forced_keys.contains(plugin_key);
            let decision =
                self.evaluate_incremental_decision(plugin_key, candidate, now_epoch_ms, is_forced)?;
            match decision {
                IncrementalDecision::SkipUnchangedCacheHit => {
                    skipped_cache_hit += 1;
                }
                IncrementalDecision::SkipPermanentBlacklisted => {
                    blocked_permanent += 1;
                }
                IncrementalDecision::SkipActiveQuarantineCooldown => {
                    skipped_cooldown += 1;
                }
                other => {
                    let trigger = match other {
                        IncrementalDecision::RescanForcedByUser => {
                            scheduled_forced += 1;
                            ScanTriggerSource::UserForcedRetest
                        }
                        IncrementalDecision::RescanBinaryUpgraded => {
                            scheduled_upgraded += 1;
                            ScanTriggerSource::BinaryUpgradeDetected
                        }
                        IncrementalDecision::RescanNewPlugin => {
                            scheduled_new += 1;
                            ScanTriggerSource::StartupIncremental
                        }
                        IncrementalDecision::RescanQuarantineExpired => {
                            scheduled_other += 1;
                            ScanTriggerSource::QuarantineRecoveryProbe
                        }
                        _ => {
                            scheduled_other += 1;
                            ScanTriggerSource::StartupIncremental
                        }
                    };
                    let priority_rank = trigger
                        .priority_rank()
                        .saturating_mul(10)
                        .saturating_add(candidate.format.priority_weight());
                    plan_items.push(ScanPlanItem {
                        plugin_key: plugin_key.clone(),
                        decision: other,
                        trigger,
                        priority_rank,
                        requires_isolated_worker: true,
                        reason: format!(
                            "{}（格式 {}，版本 {}）",
                            other.label(),
                            candidate.format.label(),
                            candidate.bundle_version
                        ),
                    });
                }
            }
        }

        plan_items.sort_by(|a, b| {
            a.priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.plugin_key.cmp(&b.plugin_key))
        });

        let workers = usize::from(self.config.subprocess_guard.max_concurrent_workers.max(1));
        let waves = if plan_items.is_empty() {
            0usize
        } else {
            plan_items.len().div_ceil(workers)
        };
        let estimated_worst_case_ms =
            (waves as u64).saturating_mul(self.config.subprocess_guard.effective_deadline_ms());

        let mut plan_hash = FNV_OFFSET_BASIS_64;
        for item in &plan_items {
            plan_hash = fnv1a_update_str(plan_hash, &item.plugin_key);
            plan_hash = fnv1a_update_str(plan_hash, item.decision.label());
            plan_hash = fnv1a_update_u64(plan_hash, u64::from(item.priority_rank));
        }

        let summary = ScanBatchSummary {
            total_candidates: candidates.len(),
            skipped_cache_hit,
            scheduled_new,
            scheduled_upgraded,
            scheduled_forced,
            scheduled_other,
            blocked_permanent,
            skipped_cooldown,
            estimated_worst_case_ms,
            deterministic_plan_hash: plan_hash,
        };

        Ok((plan_items, summary))
    }

    pub fn begin_subprocess_probe(
        &mut self,
        plugin_key: &str,
        candidate: BinaryFingerprint,
        trigger: ScanTriggerSource,
        now_epoch_ms: u64,
    ) -> Result<TransitionEvent, SpecError> {
        if plugin_key.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("plugin_key")));
        }
        candidate.validate()?;
        if !self.config.enabled_formats.contains(&candidate.format) {
            return Err(SpecError::PolicyConflict(format!(
                "当前规范未启用 {} 格式插件扫描",
                candidate.format.label()
            )));
        }
        if self.active_workers.contains_key(plugin_key) {
            return Err(SpecError::InvalidStateTransition {
                plugin_key: String::from(plugin_key),
                from: QuarantineLifecycleState::Scanning,
                action: String::from("重复启动子进程探测"),
            });
        }
        let worker_limit = usize::from(self.config.subprocess_guard.max_concurrent_workers);
        if self.active_workers.len() >= worker_limit {
            return Err(SpecError::QuotaExceeded {
                resource: String::from("并发扫描子进程槽位"),
                limit: worker_limit,
            });
        }

        let (from_state, new_revision) = match self.records.get_mut(plugin_key) {
            Some(existing) => {
                let prev = existing.state;
                let upgraded = candidate
                    .diff_against(&existing.fingerprint)
                    .has_binary_upgrade();
                if prev == QuarantineLifecycleState::QuarantinedPermanent
                    && trigger != ScanTriggerSource::UserForcedRetest
                    && !(upgraded && self.config.quarantine_policy.auto_rescan_on_upgrade)
                {
                    return Err(SpecError::InvalidStateTransition {
                        plugin_key: String::from(plugin_key),
                        from: prev,
                        action: String::from("非强制且未升级状态下扫描永久黑名单插件"),
                    });
                }
                if upgraded {
                    existing.consecutive_crash_count = 0;
                    existing.consecutive_timeout_count = 0;
                    existing.clean_probe_streak = 0;
                    existing.quarantine_until_epoch_ms = None;
                    existing.severity = None;
                }
                existing.fingerprint = candidate;
                existing.state = QuarantineLifecycleState::Scanning;
                existing.state_revision = existing.state_revision.saturating_add(1);
                (prev, existing.state_revision)
            }
            None => {
                let record = PluginCacheRecord {
                    plugin_key: String::from(plugin_key),
                    state: QuarantineLifecycleState::Scanning,
                    severity: None,
                    fingerprint: candidate,
                    descriptor: None,
                    last_scan_epoch_ms: now_epoch_ms,
                    quarantine_until_epoch_ms: None,
                    consecutive_crash_count: 0,
                    consecutive_timeout_count: 0,
                    total_failure_count: 0,
                    clean_probe_streak: 0,
                    whitelist_reason: None,
                    failure_history: Vec::new(),
                    state_revision: 1,
                };
                self.records.insert(String::from(plugin_key), record);
                (QuarantineLifecycleState::Unknown, 1)
            }
        };

        self.active_workers
            .insert(String::from(plugin_key), now_epoch_ms);

        let event = TransitionEvent {
            plugin_key: String::from(plugin_key),
            from_state,
            to_state: QuarantineLifecycleState::Scanning,
            reason: format!("启动隔离子进程探测（触发源：{}）", trigger.label()),
            timestamp_epoch_ms: now_epoch_ms,
            revision: new_revision,
        };
        self.transition_log.push(event.clone());
        Ok(event)
    }

    pub fn detect_timed_out_workers(&self, now_epoch_ms: u64) -> Vec<String> {
        let deadline = self.config.subprocess_guard.effective_deadline_ms();
        let mut timed_out = Vec::new();
        for (plugin_key, started_ms) in &self.active_workers {
            if now_epoch_ms.saturating_sub(*started_ms) >= deadline {
                timed_out.push(plugin_key.clone());
            }
        }
        timed_out
    }

    pub fn record_probe_outcome(
        &mut self,
        plugin_key: &str,
        outcome: SubprocessProbeOutcome,
        trigger: ScanTriggerSource,
        now_epoch_ms: u64,
    ) -> Result<TransitionEvent, SpecError> {
        let was_active = self.active_workers.remove(plugin_key).is_some();
        let record_exists = self.records.contains_key(plugin_key);
        if !record_exists {
            return Err(SpecError::EntryNotFound(String::from(plugin_key)));
        }
        if !was_active {
            let current_state = match self.records.get(plugin_key) {
                Some(r) => r.state,
                None => QuarantineLifecycleState::Unknown,
            };
            return Err(SpecError::InvalidStateTransition {
                plugin_key: String::from(plugin_key),
                from: current_state,
                action: String::from("回写未处于运行态的扫描子进程结果"),
            });
        }

        let quarantined_count_before = self.count_quarantined_records();
        let max_quarantined = self.config.quarantine_policy.max_quarantined_entries;
        let crash_threshold = self.config.quarantine_policy.auto_blacklist_crash_threshold;
        let timeout_threshold = self
            .config
            .quarantine_policy
            .auto_blacklist_timeout_threshold;
        let permanent_threshold = self.config.quarantine_policy.permanent_block_threshold;
        let cooldown_ms = self
            .config
            .quarantine_policy
            .soft_quarantine_cooldown_sec
            .saturating_mul(1_000);
        let required_clean_probes = self
            .config
            .quarantine_policy
            .whitelist_requires_clean_probes;
        let max_history = self.config.quarantine_policy.max_failure_history_per_plugin;
        let mem_limit = self.config.subprocess_guard.memory_limit_mb;
        let host_arch = self.config.host_arch;

        let record = match self.records.get_mut(plugin_key) {
            Some(r) => r,
            None => return Err(SpecError::EntryNotFound(String::from(plugin_key))),
        };

        let from_state = record.state;
        match outcome {
            SubprocessProbeOutcome::Succeeded {
                descriptor,
                elapsed_ms,
                peak_memory_mb,
                worker_pid,
            } => {
                descriptor.validate()?;
                if worker_pid == 0 {
                    return Err(SpecError::InvalidRange {
                        field: String::from("worker_pid"),
                        detail: String::from("子进程 PID 必须大于 0"),
                    });
                }
                if !record.fingerprint.arch.is_compatible_with(host_arch) {
                    let failure = FailureRecord {
                        sequence_id: self.next_failure_seq,
                        timestamp_epoch_ms: now_epoch_ms,
                        trigger,
                        failure_kind: ScanFailureKind::ArchitectureMismatch,
                        elapsed_ms,
                        peak_memory_mb,
                        worker_pid,
                        bundle_version: record.fingerprint.bundle_version.clone(),
                        content_sha256_hex: record.fingerprint.content_sha256_hex.clone(),
                        diagnostic_summary: format!(
                            "插件架构 {} 与宿主架构 {} 不兼容",
                            record.fingerprint.arch.label(),
                            host_arch.label()
                        ),
                    };
                    self.next_failure_seq = self.next_failure_seq.saturating_add(1);
                    record.last_scan_epoch_ms = now_epoch_ms;
                    record.total_failure_count = record.total_failure_count.saturating_add(1);
                    record.clean_probe_streak = 0;
                    record.severity = Some(BlacklistSeverity::HardCrash);
                    record.state = QuarantineLifecycleState::QuarantinedAuto;
                    record.quarantine_until_epoch_ms =
                        Some(now_epoch_ms.saturating_add(cooldown_ms));
                    push_bounded_failure(&mut record.failure_history, failure, max_history);
                    record.state_revision = record.state_revision.saturating_add(1);
                    let event = TransitionEvent {
                        plugin_key: String::from(plugin_key),
                        from_state,
                        to_state: record.state,
                        reason: String::from("探测阶段发现二进制指令集架构不兼容，已自动隔离"),
                        timestamp_epoch_ms: now_epoch_ms,
                        revision: record.state_revision,
                    };
                    self.transition_log.push(event.clone());
                    return Ok(event);
                }
                if peak_memory_mb > mem_limit {
                    let failure = FailureRecord {
                        sequence_id: self.next_failure_seq,
                        timestamp_epoch_ms: now_epoch_ms,
                        trigger,
                        failure_kind: ScanFailureKind::MemoryLimitExceeded,
                        elapsed_ms,
                        peak_memory_mb,
                        worker_pid,
                        bundle_version: record.fingerprint.bundle_version.clone(),
                        content_sha256_hex: record.fingerprint.content_sha256_hex.clone(),
                        diagnostic_summary: format!(
                            "子进程峰值内存 {} MB 超过上限 {} MB",
                            peak_memory_mb, mem_limit
                        ),
                    };
                    self.next_failure_seq = self.next_failure_seq.saturating_add(1);
                    record.last_scan_epoch_ms = now_epoch_ms;
                    record.consecutive_crash_count =
                        record.consecutive_crash_count.saturating_add(1);
                    record.total_failure_count = record.total_failure_count.saturating_add(1);
                    record.clean_probe_streak = 0;
                    record.severity = Some(BlacklistSeverity::HardCrash);
                    record.state = QuarantineLifecycleState::QuarantinedAuto;
                    record.quarantine_until_epoch_ms =
                        Some(now_epoch_ms.saturating_add(cooldown_ms));
                    push_bounded_failure(&mut record.failure_history, failure, max_history);
                    record.state_revision = record.state_revision.saturating_add(1);
                    let event = TransitionEvent {
                        plugin_key: String::from(plugin_key),
                        from_state,
                        to_state: record.state,
                        reason: format!(
                            "子进程峰值内存 {} MB 突破上限 {} MB，已自动拉黑隔离",
                            peak_memory_mb, mem_limit
                        ),
                        timestamp_epoch_ms: now_epoch_ms,
                        revision: record.state_revision,
                    };
                    self.transition_log.push(event.clone());
                    return Ok(event);
                }

                record.descriptor = Some(descriptor);
                record.last_scan_epoch_ms = now_epoch_ms;
                record.consecutive_crash_count = 0;
                record.consecutive_timeout_count = 0;
                record.clean_probe_streak = record.clean_probe_streak.saturating_add(1);
                record.quarantine_until_epoch_ms = None;

                let (next_state, reason) = if trigger == ScanTriggerSource::UserForcedRetest
                    && record.total_failure_count > 0
                    && record.clean_probe_streak < required_clean_probes
                {
                    (
                        QuarantineLifecycleState::ProbationRetest,
                        format!(
                            "强制重测洁净通过（{}/{}），进入重测观察期（耗时 {} ms）",
                            record.clean_probe_streak, required_clean_probes, elapsed_ms
                        ),
                    )
                } else {
                    record.severity = None;
                    (
                        QuarantineLifecycleState::VerifiedActive,
                        format!("子进程扫描通过并激活缓存（耗时 {} ms）", elapsed_ms),
                    )
                };

                record.state = next_state;
                record.state_revision = record.state_revision.saturating_add(1);
                let event = TransitionEvent {
                    plugin_key: String::from(plugin_key),
                    from_state,
                    to_state: next_state,
                    reason,
                    timestamp_epoch_ms: now_epoch_ms,
                    revision: record.state_revision,
                };
                self.transition_log.push(event.clone());
                Ok(event)
            }
            SubprocessProbeOutcome::Failed {
                failure_kind,
                elapsed_ms,
                peak_memory_mb,
                worker_pid,
                diagnostic_summary,
            } => {
                let failure = FailureRecord {
                    sequence_id: self.next_failure_seq,
                    timestamp_epoch_ms: now_epoch_ms,
                    trigger,
                    failure_kind,
                    elapsed_ms,
                    peak_memory_mb,
                    worker_pid,
                    bundle_version: record.fingerprint.bundle_version.clone(),
                    content_sha256_hex: record.fingerprint.content_sha256_hex.clone(),
                    diagnostic_summary: diagnostic_summary.clone(),
                };
                failure.validate()?;
                self.next_failure_seq = self.next_failure_seq.saturating_add(1);

                record.last_scan_epoch_ms = now_epoch_ms;
                record.clean_probe_streak = 0;
                record.total_failure_count = record.total_failure_count.saturating_add(1);
                if failure_kind.is_crash_class() {
                    record.consecutive_crash_count =
                        record.consecutive_crash_count.saturating_add(1);
                }
                if failure_kind.is_timeout_class() {
                    record.consecutive_timeout_count =
                        record.consecutive_timeout_count.saturating_add(1);
                }
                push_bounded_failure(&mut record.failure_history, failure, max_history);

                let should_permanent = record.total_failure_count >= permanent_threshold;
                let should_auto_quarantine = record.consecutive_crash_count >= crash_threshold
                    || record.consecutive_timeout_count >= timeout_threshold;

                let (next_state, severity, reason) = if should_permanent {
                    (
                        QuarantineLifecycleState::QuarantinedPermanent,
                        Some(BlacklistSeverity::PermanentBlocked),
                        format!(
                            "累计失败 {} 次达到永久封禁阈值（{}），原因：{}",
                            record.total_failure_count,
                            permanent_threshold,
                            failure_kind.category_key()
                        ),
                    )
                } else if should_auto_quarantine {
                    (
                        QuarantineLifecycleState::QuarantinedAuto,
                        Some(failure_kind.recommended_severity()),
                        format!(
                            "触发自动拉黑隔离（崩溃 {} 次 / 超时 {} 次），原因：{}",
                            record.consecutive_crash_count,
                            record.consecutive_timeout_count,
                            failure_kind.category_key()
                        ),
                    )
                } else {
                    (
                        QuarantineLifecycleState::PendingScan,
                        Some(BlacklistSeverity::SoftTransient),
                        format!(
                            "扫描失败但尚未达隔离阈值（累计 {} 次），等待重试：{}",
                            record.total_failure_count,
                            failure_kind.category_key()
                        ),
                    )
                };

                if next_state.is_quarantined()
                    && !from_state.is_quarantined()
                    && quarantined_count_before >= max_quarantined
                {
                    return Err(SpecError::QuotaExceeded {
                        resource: String::from("隔离黑名单容量"),
                        limit: max_quarantined,
                    });
                }

                record.state = next_state;
                record.severity = severity;
                record.quarantine_until_epoch_ms = match next_state {
                    QuarantineLifecycleState::QuarantinedAuto => {
                        Some(now_epoch_ms.saturating_add(cooldown_ms))
                    }
                    QuarantineLifecycleState::QuarantinedPermanent => None,
                    _ => None,
                };
                record.state_revision = record.state_revision.saturating_add(1);

                let event = TransitionEvent {
                    plugin_key: String::from(plugin_key),
                    from_state,
                    to_state: next_state,
                    reason,
                    timestamp_epoch_ms: now_epoch_ms,
                    revision: record.state_revision,
                };
                self.transition_log.push(event.clone());
                Ok(event)
            }
        }
    }

    pub fn apply_retest_command(
        &mut self,
        plugin_key: &str,
        command: RetestCommand,
        operator_note: &str,
        now_epoch_ms: u64,
    ) -> Result<TransitionEvent, SpecError> {
        if operator_note.trim().is_empty() {
            return Err(SpecError::EmptyField(String::from("operator_note")));
        }
        if self.active_workers.contains_key(plugin_key) {
            return Err(SpecError::InvalidStateTransition {
                plugin_key: String::from(plugin_key),
                from: QuarantineLifecycleState::Scanning,
                action: String::from(command.label()),
            });
        }

        let allow_whitelist = self.config.quarantine_policy.allow_user_whitelist_override;
        let required_clean = self
            .config
            .quarantine_policy
            .whitelist_requires_clean_probes;
        let cooldown_ms = self
            .config
            .quarantine_policy
            .soft_quarantine_cooldown_sec
            .saturating_mul(1_000);

        let record = match self.records.get_mut(plugin_key) {
            Some(r) => r,
            None => return Err(SpecError::EntryNotFound(String::from(plugin_key))),
        };
        let from_state = record.state;

        let (next_state, reason) = match command {
            RetestCommand::RequestUserForceRetest => match from_state {
                QuarantineLifecycleState::QuarantinedAuto
                | QuarantineLifecycleState::QuarantinedPermanent
                | QuarantineLifecycleState::RetiredMissing
                | QuarantineLifecycleState::VerifiedActive
                | QuarantineLifecycleState::ProbationRetest => {
                    record.quarantine_until_epoch_ms = None;
                    (
                        QuarantineLifecycleState::PendingScan,
                        format!("用户申请手动强制重测：{}", operator_note.trim()),
                    )
                }
                _ => {
                    return Err(SpecError::InvalidStateTransition {
                        plugin_key: String::from(plugin_key),
                        from: from_state,
                        action: String::from(command.label()),
                    });
                }
            },
            RetestCommand::PromoteToWhitelist => {
                if !allow_whitelist {
                    return Err(SpecError::PolicyConflict(String::from(
                        "当前规范禁止用户覆盖白名单放行隔离插件",
                    )));
                }
                if record.descriptor.is_none() {
                    return Err(SpecError::PolicyConflict(String::from(
                        "缺少有效插件描述符摘要，无法直接提升至强制白名单",
                    )));
                }
                match from_state {
                    QuarantineLifecycleState::QuarantinedAuto
                    | QuarantineLifecycleState::QuarantinedPermanent
                    | QuarantineLifecycleState::ProbationRetest => {
                        record.whitelist_reason = Some(String::from(operator_note.trim()));
                        record.quarantine_until_epoch_ms = None;
                        (
                            QuarantineLifecycleState::WhitelistedForced,
                            format!("用户强制加入白名单：{}", operator_note.trim()),
                        )
                    }
                    _ => {
                        return Err(SpecError::InvalidStateTransition {
                            plugin_key: String::from(plugin_key),
                            from: from_state,
                            action: String::from(command.label()),
                        });
                    }
                }
            }
            RetestCommand::ApproveAfterCleanProbe => {
                if from_state != QuarantineLifecycleState::ProbationRetest {
                    return Err(SpecError::InvalidStateTransition {
                        plugin_key: String::from(plugin_key),
                        from: from_state,
                        action: String::from(command.label()),
                    });
                }
                if record.clean_probe_streak < required_clean {
                    return Err(SpecError::PolicyConflict(format!(
                        "洁净探测次数不足：当前 {} 次，规范要求至少 {} 次",
                        record.clean_probe_streak, required_clean
                    )));
                }
                record.severity = None;
                record.quarantine_until_epoch_ms = None;
                (
                    QuarantineLifecycleState::VerifiedActive,
                    format!("重测观察期通过并正式转正：{}", operator_note.trim()),
                )
            }
            RetestCommand::RevokeWhitelistToQuarantine => {
                if from_state != QuarantineLifecycleState::WhitelistedForced {
                    return Err(SpecError::InvalidStateTransition {
                        plugin_key: String::from(plugin_key),
                        from: from_state,
                        action: String::from(command.label()),
                    });
                }
                record.whitelist_reason = None;
                record.severity = Some(BlacklistSeverity::HardCrash);
                record.quarantine_until_epoch_ms = Some(now_epoch_ms.saturating_add(cooldown_ms));
                (
                    QuarantineLifecycleState::QuarantinedAuto,
                    format!("撤销强制白名单并恢复隔离：{}", operator_note.trim()),
                )
            }
            RetestCommand::ResetFailureCounters => {
                record.consecutive_crash_count = 0;
                record.consecutive_timeout_count = 0;
                record.total_failure_count = 0;
                record.clean_probe_streak = 0;
                record.severity = None;
                record.quarantine_until_epoch_ms = None;
                record.whitelist_reason = None;
                (
                    QuarantineLifecycleState::PendingScan,
                    format!("清零失败计数并重置为待扫描：{}", operator_note.trim()),
                )
            }
            RetestCommand::MarkBinaryMissing => {
                record.quarantine_until_epoch_ms = None;
                (
                    QuarantineLifecycleState::RetiredMissing,
                    format!("标记磁盘二进制缺失并下线：{}", operator_note.trim()),
                )
            }
        };

        record.state = next_state;
        record.state_revision = record.state_revision.saturating_add(1);
        let event = TransitionEvent {
            plugin_key: String::from(plugin_key),
            from_state,
            to_state: next_state,
            reason,
            timestamp_epoch_ms: now_epoch_ms,
            revision: record.state_revision,
        };
        self.transition_log.push(event.clone());
        Ok(event)
    }

    pub fn reconcile_missing_binaries(
        &mut self,
        discovered_keys: &BTreeSet<String>,
        now_epoch_ms: u64,
    ) -> Vec<TransitionEvent> {
        let mut events = Vec::new();
        for (plugin_key, record) in &mut self.records {
            if discovered_keys.contains(plugin_key) {
                continue;
            }
            if record.state == QuarantineLifecycleState::RetiredMissing
                || record.state == QuarantineLifecycleState::Scanning
            {
                continue;
            }
            let from_state = record.state;
            record.state = QuarantineLifecycleState::RetiredMissing;
            record.quarantine_until_epoch_ms = None;
            record.state_revision = record.state_revision.saturating_add(1);
            let event = TransitionEvent {
                plugin_key: plugin_key.clone(),
                from_state,
                to_state: QuarantineLifecycleState::RetiredMissing,
                reason: String::from("启动目录核验未发现该插件文件，已自动下线归档"),
                timestamp_epoch_ms: now_epoch_ms,
                revision: record.state_revision,
            };
            self.transition_log.push(event.clone());
            events.push(event);
        }
        events
    }

    pub fn query_by_state(&self, state: QuarantineLifecycleState) -> BTreeSet<String> {
        let mut result = BTreeSet::new();
        for (key, record) in &self.records {
            if record.state == state {
                result.insert(key.clone());
            }
        }
        result
    }

    pub fn query_loadable_plugins(&self) -> BTreeMap<String, PluginDescriptorSummary> {
        let mut loadable = BTreeMap::new();
        for (key, record) in &self.records {
            if record.is_loadable_by_host() {
                if let Some(desc) = &record.descriptor {
                    loadable.insert(key.clone(), desc.clone());
                }
            }
        }
        loadable
    }

    pub fn quarantined_failure_reasons(&self) -> BTreeMap<String, String> {
        let mut reasons = BTreeMap::new();
        for (key, record) in &self.records {
            if record.is_in_quarantine() {
                let text = match record.latest_failure() {
                    Some(failure) => format!(
                        "[{}] {}：{}",
                        failure.bundle_version,
                        failure.failure_kind.category_key(),
                        failure.diagnostic_summary
                    ),
                    None => String::from("已处于隔离状态，暂无详细失败记录"),
                };
                reasons.insert(key.clone(), text);
            }
        }
        reasons
    }

    pub fn audit_report(&self, now_epoch_ms: u64) -> QuarantineAuditReport {
        let mut verified_active = 0usize;
        let mut whitelisted_forced = 0usize;
        let mut quarantined_auto = 0usize;
        let mut quarantined_permanent = 0usize;
        let mut probation_retest = 0usize;
        let mut retired_missing = 0usize;
        let mut scanning_in_flight = 0usize;
        let mut format_breakdown = BTreeMap::new();
        let mut failure_kind_counts = BTreeMap::new();
        let mut stale_quarantine_keys = BTreeSet::new();

        for (key, record) in &self.records {
            match record.state {
                QuarantineLifecycleState::VerifiedActive => verified_active += 1,
                QuarantineLifecycleState::WhitelistedForced => whitelisted_forced += 1,
                QuarantineLifecycleState::QuarantinedAuto => {
                    quarantined_auto += 1;
                    if let Some(until_ms) = record.quarantine_until_epoch_ms {
                        if now_epoch_ms >= until_ms {
                            stale_quarantine_keys.insert(key.clone());
                        }
                    }
                }
                QuarantineLifecycleState::QuarantinedPermanent => quarantined_permanent += 1,
                QuarantineLifecycleState::ProbationRetest => probation_retest += 1,
                QuarantineLifecycleState::RetiredMissing => retired_missing += 1,
                QuarantineLifecycleState::Scanning => scanning_in_flight += 1,
                QuarantineLifecycleState::Unknown | QuarantineLifecycleState::PendingScan => {}
            }

            let fmt_count = format_breakdown
                .entry(record.fingerprint.format)
                .or_insert(0);
            *fmt_count += 1;

            for failure in &record.failure_history {
                let category = failure.failure_kind.category_key();
                let count = failure_kind_counts.entry(category).or_insert(0);
                *count += 1;
            }
        }

        QuarantineAuditReport {
            total_plugins: self.records.len(),
            verified_active,
            whitelisted_forced,
            quarantined_auto,
            quarantined_permanent,
            probation_retest,
            retired_missing,
            scanning_in_flight,
            format_breakdown,
            failure_kind_counts,
            stale_quarantine_keys,
            config_digest: self.config.config_digest_u64(),
        }
    }

    fn count_quarantined_records(&self) -> usize {
        self.records
            .values()
            .filter(|r| r.is_in_quarantine())
            .count()
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpecRegistry {
    specs: BTreeMap<String, PluginScanSpecConfig>,
}

impl SpecRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn with_builtin_presets() -> Result<Self, SpecError> {
        let mut registry = Self::new();
        registry.register(PluginScanSpecConfig::standard_studio_preset())?;
        registry.register(PluginScanSpecConfig::strict_live_stage_preset())?;
        registry.register(PluginScanSpecConfig::fast_incremental_dev_preset())?;
        registry.register(PluginScanSpecConfig::forensic_audit_preset())?;
        Ok(registry)
    }

    pub fn register(&mut self, config: PluginScanSpecConfig) -> Result<(), SpecError> {
        config.validate()?;
        if self.specs.contains_key(&config.spec_id) {
            return Err(SpecError::DuplicateEntry(config.spec_id));
        }
        self.specs.insert(config.spec_id.clone(), config);
        Ok(())
    }

    pub fn get(&self, spec_id: &str) -> Option<&PluginScanSpecConfig> {
        self.specs.get(spec_id)
    }

    pub fn list_spec_ids(&self) -> BTreeSet<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn validate_all(&self) -> Result<(), SpecError> {
        for config in self.specs.values() {
            config.validate()?;
        }
        Ok(())
    }

    pub fn registry_digest_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        for (id, cfg) in &self.specs {
            h = fnv1a_update_str(h, id);
            h = fnv1a_update_u64(h, cfg.config_digest_u64());
        }
        h
    }
}

fn validate_hex_digest(
    field: &str,
    value: &str,
    min_len: usize,
    max_len: usize,
) -> Result<(), SpecError> {
    let trimmed = value.trim();
    if trimmed.len() < min_len || trimmed.len() > max_len {
        return Err(SpecError::InvalidHashFormat {
            field: String::from(field),
            detail: format!("长度必须在 {}–{} 个十六进制字符之间", min_len, max_len),
        });
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SpecError::InvalidHashFormat {
            field: String::from(field),
            detail: String::from("包含非十六进制字符"),
        });
    }
    Ok(())
}

fn push_bounded_failure(history: &mut Vec<FailureRecord>, failure: FailureRecord, max_len: usize) {
    if history.len() >= max_len && max_len > 0 {
        let overflow = history.len().saturating_sub(max_len).saturating_add(1);
        history.drain(0..overflow);
    }
    history.push(failure);
}

fn abs_diff_u64(lhs: u64, rhs: u64) -> u64 {
    lhs.abs_diff(rhs)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

fn fnv1a_update_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_update_bytes(hash, text.as_bytes());
    fnv1a_update_bytes(h, &[0xff])
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
