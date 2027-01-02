use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    Internal,
}

impl PluginFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::Clap => "clap",
            Self::AudioUnit => "au",
            Self::Lv2 => "lv2",
            Self::Internal => "internal",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
            Self::Internal => "内置插件",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "vst3" => Some(Self::Vst3),
            "clap" => Some(Self::Clap),
            "au" | "audiounit" => Some(Self::AudioUnit),
            "lv2" => Some(Self::Lv2),
            "internal" => Some(Self::Internal),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginArchitecture {
    X86_64,
    Aarch64,
    Universal2,
    X86,
}

impl PluginArchitecture {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::Universal2 => "universal2",
            Self::X86 => "x86",
        }
    }

    pub fn is_64bit(self) -> bool {
        !matches!(self, Self::X86)
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "x86_64" | "amd64" => Some(Self::X86_64),
            "aarch64" | "arm64" => Some(Self::Aarch64),
            "universal2" => Some(Self::Universal2),
            "x86" | "i686" => Some(Self::X86),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanStage {
    Discovery,
    DynamicLoad,
    SymbolResolve,
    FactoryCreate,
    PluginInit,
    DescriptorQuery,
    AudioProbe,
    StateRoundtrip,
    EditorOpen,
    Teardown,
}

impl ScanStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Discovery => "discovery",
            Self::DynamicLoad => "dynamic_load",
            Self::SymbolResolve => "symbol_resolve",
            Self::FactoryCreate => "factory_create",
            Self::PluginInit => "plugin_init",
            Self::DescriptorQuery => "descriptor_query",
            Self::AudioProbe => "audio_probe",
            Self::StateRoundtrip => "state_roundtrip",
            Self::EditorOpen => "editor_open",
            Self::Teardown => "teardown",
        }
    }

    pub fn stage_order(self) -> u8 {
        match self {
            Self::Discovery => 1,
            Self::DynamicLoad => 2,
            Self::SymbolResolve => 3,
            Self::FactoryCreate => 4,
            Self::PluginInit => 5,
            Self::DescriptorQuery => 6,
            Self::AudioProbe => 7,
            Self::StateRoundtrip => 8,
            Self::EditorOpen => 9,
            Self::Teardown => 10,
        }
    }

    pub fn is_runtime_sensitive(self) -> bool {
        matches!(
            self,
            Self::PluginInit | Self::AudioProbe | Self::StateRoundtrip | Self::EditorOpen
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScanOutcome {
    Verified,
    TimedOut,
    Crashed,
    AbiMismatch,
    MissingDependency,
    LicenseRequired,
    CorruptBinary,
    SkippedCached,
}

impl ScanOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::TimedOut => "timed_out",
            Self::Crashed => "crashed",
            Self::AbiMismatch => "abi_mismatch",
            Self::MissingDependency => "missing_dependency",
            Self::LicenseRequired => "license_required",
            Self::CorruptBinary => "corrupt_binary",
            Self::SkippedCached => "skipped_cached",
        }
    }

    pub fn is_success(self) -> bool {
        matches!(self, Self::Verified | Self::SkippedCached)
    }

    pub fn should_count_as_failure(self) -> bool {
        matches!(
            self,
            Self::TimedOut | Self::Crashed | Self::AbiMismatch | Self::CorruptBinary
        )
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "verified" => Some(Self::Verified),
            "timed_out" => Some(Self::TimedOut),
            "crashed" => Some(Self::Crashed),
            "abi_mismatch" => Some(Self::AbiMismatch),
            "missing_dependency" => Some(Self::MissingDependency),
            "license_required" => Some(Self::LicenseRequired),
            "corrupt_binary" => Some(Self::CorruptBinary),
            "skipped_cached" => Some(Self::SkippedCached),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrashSeverity {
    Recoverable,
    HostUnstable,
    FatalSignal,
    MemoryCorruption,
    InfiniteHang,
}

impl CrashSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recoverable => "recoverable",
            Self::HostUnstable => "host_unstable",
            Self::FatalSignal => "fatal_signal",
            Self::MemoryCorruption => "memory_corruption",
            Self::InfiniteHang => "infinite_hang",
        }
    }

    pub fn severity_weight(self) -> u32 {
        match self {
            Self::Recoverable => 1,
            Self::InfiniteHang => 2,
            Self::HostUnstable => 2,
            Self::FatalSignal => 3,
            Self::MemoryCorruption => 4,
        }
    }

    pub fn blocks_auto_retry(self) -> bool {
        matches!(self, Self::FatalSignal | Self::MemoryCorruption)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrashSignalKind {
    Segfault,
    Abort,
    IllegalInstruction,
    FloatingPointException,
    BusError,
    StackOverflow,
    WatchdogTimeout,
    InvalidHandle,
    OutOfMemory,
    UnknownSignal,
}

impl CrashSignalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Segfault => "sigsegv",
            Self::Abort => "sigabrt",
            Self::IllegalInstruction => "sigill",
            Self::FloatingPointException => "sigfpe",
            Self::BusError => "sigbus",
            Self::StackOverflow => "stack_overflow",
            Self::WatchdogTimeout => "watchdog_timeout",
            Self::InvalidHandle => "invalid_handle",
            Self::OutOfMemory => "out_of_memory",
            Self::UnknownSignal => "unknown_signal",
        }
    }

    pub fn default_severity(self) -> CrashSeverity {
        match self {
            Self::Segfault | Self::BusError | Self::StackOverflow => {
                CrashSeverity::MemoryCorruption
            }
            Self::Abort | Self::IllegalInstruction => CrashSeverity::FatalSignal,
            Self::WatchdogTimeout => CrashSeverity::InfiniteHang,
            Self::FloatingPointException | Self::InvalidHandle => CrashSeverity::HostUnstable,
            Self::OutOfMemory | Self::UnknownSignal => CrashSeverity::Recoverable,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuarantineState {
    Active,
    Probation,
    Quarantined,
    Blacklisted,
    Cleared,
    Superseded,
}

impl QuarantineState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Probation => "probation",
            Self::Quarantined => "quarantined",
            Self::Blacklisted => "blacklisted",
            Self::Cleared => "cleared",
            Self::Superseded => "superseded",
        }
    }

    pub fn is_blocked_from_normal_scan(self) -> bool {
        matches!(self, Self::Quarantined | Self::Blacklisted)
    }

    pub fn is_terminal_resolution(self) -> bool {
        matches!(self, Self::Cleared | Self::Superseded)
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        match self {
            Self::Active => matches!(
                target,
                Self::Quarantined | Self::Blacklisted | Self::Cleared
            ),
            Self::Quarantined => matches!(
                target,
                Self::Probation | Self::Blacklisted | Self::Cleared | Self::Superseded
            ),
            Self::Probation => matches!(
                target,
                Self::Active
                    | Self::Cleared
                    | Self::Quarantined
                    | Self::Blacklisted
                    | Self::Superseded
            ),
            Self::Blacklisted => matches!(
                target,
                Self::Probation | Self::Quarantined | Self::Cleared | Self::Superseded
            ),
            Self::Cleared => matches!(target, Self::Active | Self::Quarantined | Self::Superseded),
            Self::Superseded => matches!(target, Self::Active | Self::Quarantined),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlacklistScope {
    ExactBinaryHash,
    VersionAndArch,
    BundleIdentifier,
    VendorGlobal,
}

impl BlacklistScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExactBinaryHash => "exact_binary_hash",
            Self::VersionAndArch => "version_and_arch",
            Self::BundleIdentifier => "bundle_identifier",
            Self::VendorGlobal => "vendor_global",
        }
    }

    pub fn breadth_rank(self) -> u8 {
        match self {
            Self::ExactBinaryHash => 1,
            Self::VersionAndArch => 2,
            Self::BundleIdentifier => 3,
            Self::VendorGlobal => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryStrategy {
    ManualRescan,
    AutoRetryAfterUpgrade,
    SandboxSafeMode,
    BridgeProcessIsolation,
    RollbackPreviousVersion,
    IgnoreWithWarning,
}

impl RecoveryStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManualRescan => "manual_rescan",
            Self::AutoRetryAfterUpgrade => "auto_retry_after_upgrade",
            Self::SandboxSafeMode => "sandbox_safe_mode",
            Self::BridgeProcessIsolation => "bridge_process_isolation",
            Self::RollbackPreviousVersion => "rollback_previous_version",
            Self::IgnoreWithWarning => "ignore_with_warning",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CacheValidityStatus {
    FreshHit,
    ExpiredTtl,
    BinaryModified,
    MetadataMismatch,
    SchemaOutdated,
    MissingEntry,
    SignatureChanged,
    ForceInvalidated,
}

impl CacheValidityStatus {
    pub fn is_usable(self) -> bool {
        matches!(self, Self::FreshHit)
    }

    pub fn reason_label(self) -> &'static str {
        match self {
            Self::FreshHit => "缓存命中有效",
            Self::ExpiredTtl => "缓存已超过有效期",
            Self::BinaryModified => "二进制文件已修改",
            Self::MetadataMismatch => "插件元数据不一致",
            Self::SchemaOutdated => "缓存结构版本已过期",
            Self::MissingEntry => "未找到缓存记录",
            Self::SignatureChanged => "二进制摘要签名已变更",
            Self::ForceInvalidated => "缓存已被显式失效",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryGateDecision {
    AllowPromotion,
    HoldInProbation,
    KeepQuarantined,
    RequireUserOverride,
    PermanentBlock,
}

impl RecoveryGateDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllowPromotion => "allow_promotion",
            Self::HoldInProbation => "hold_in_probation",
            Self::KeepQuarantined => "keep_quarantined",
            Self::RequireUserOverride => "require_user_override",
            Self::PermanentBlock => "permanent_block",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditEventKind {
    InitialQuarantine,
    EscalatedToBlacklist,
    CooldownStarted,
    ProbationStarted,
    RecoveryProbePassed,
    RecoveryProbeFailed,
    UserOverrideGranted,
    UserOverrideRevoked,
    VersionUpgradeSuperseded,
    ManualReset,
    CacheInvalidated,
    CacheCompacted,
}

impl AuditEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InitialQuarantine => "initial_quarantine",
            Self::EscalatedToBlacklist => "escalated_to_blacklist",
            Self::CooldownStarted => "cooldown_started",
            Self::ProbationStarted => "probation_started",
            Self::RecoveryProbePassed => "recovery_probe_passed",
            Self::RecoveryProbeFailed => "recovery_probe_failed",
            Self::UserOverrideGranted => "user_override_granted",
            Self::UserOverrideRevoked => "user_override_revoked",
            Self::VersionUpgradeSuperseded => "version_upgrade_superseded",
            Self::ManualReset => "manual_reset",
            Self::CacheInvalidated => "cache_invalidated",
            Self::CacheCompacted => "cache_compacted",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecError {
    EmptyPluginId,
    EmptyPath,
    EmptyHash,
    InvalidSchemaVersion(u32),
    InvalidTimestamp(u64),
    InvalidTtl(u64),
    InvalidThreshold(String),
    InvalidBackoffFactor(u32),
    EntryNotFound(String),
    DuplicateEntry(String),
    InvalidStateTransition {
        plugin_id: String,
        from: QuarantineState,
        to: QuarantineState,
    },
    BudgetExceeded {
        resource: String,
        limit: usize,
        actual: usize,
    },
    CacheCorrupted {
        key: String,
        reason: String,
    },
    SignatureMismatch {
        plugin_id: String,
        expected: String,
        actual: String,
    },
    BlacklistProtected(String),
    RecoveryNotEligible {
        plugin_id: String,
        reason: String,
    },
    SnapshotFormatError {
        line_number: usize,
        detail: String,
    },
    InvalidPluginMetadata(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyPath => write!(f, "插件路径不能为空"),
            Self::EmptyHash => write!(f, "二进制摘要不能为空"),
            Self::InvalidSchemaVersion(v) => write!(f, "非法的缓存结构版本：{v}"),
            Self::InvalidTimestamp(ts) => write!(f, "非法的时间戳：{ts}"),
            Self::InvalidTtl(ttl) => write!(f, "非法的缓存有效期：{ttl}"),
            Self::InvalidThreshold(msg) => write!(f, "非法的阈值配置：{msg}"),
            Self::InvalidBackoffFactor(bps) => write!(f, "非法的退避倍率基点：{bps}"),
            Self::EntryNotFound(id) => write!(f, "未找到目标记录：{id}"),
            Self::DuplicateEntry(id) => write!(f, "记录已存在，禁止重复插入：{id}"),
            Self::InvalidStateTransition {
                plugin_id,
                from,
                to,
            } => write!(
                f,
                "插件 {plugin_id} 不允许从状态 {} 迁移到 {}",
                from.as_str(),
                to.as_str()
            ),
            Self::BudgetExceeded {
                resource,
                limit,
                actual,
            } => write!(
                f,
                "资源 {resource} 超出预算上限：当前 {actual}，上限 {limit}"
            ),
            Self::CacheCorrupted { key, reason } => {
                write!(f, "缓存记录 {key} 已损坏：{reason}")
            }
            Self::SignatureMismatch {
                plugin_id,
                expected,
                actual,
            } => write!(
                f,
                "插件 {plugin_id} 签名不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::BlacklistProtected(id) => {
                write!(f, "插件 {id} 处于受保护的黑名单状态，需要用户显式授权")
            }
            Self::RecoveryNotEligible { plugin_id, reason } => {
                write!(f, "插件 {plugin_id} 当前不满足恢复条件：{reason}")
            }
            Self::SnapshotFormatError {
                line_number,
                detail,
            } => write!(f, "快照格式解析失败（第 {line_number} 行）：{detail}"),
            Self::InvalidPluginMetadata(msg) => write!(f, "插件元数据无效：{msg}"),
        }
    }
}

impl Error for SpecError {}

pub type SpecResult<T> = Result<T, SpecError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginFingerprint {
    pub plugin_id: String,
    pub bundle_id: String,
    pub vendor: String,
    pub name: String,
    pub version: String,
    pub format: PluginFormat,
    pub arch: PluginArchitecture,
    pub normalized_path: String,
    pub binary_sha256: String,
    pub file_size_bytes: u64,
    pub modified_epoch_ms: u64,
    pub sdk_version: String,
}

impl PluginFingerprint {
    pub fn validate(&self) -> SpecResult<()> {
        if self.plugin_id.trim().is_empty() {
            return Err(SpecError::EmptyPluginId);
        }
        if self.normalized_path.trim().is_empty() {
            return Err(SpecError::EmptyPath);
        }
        if self.binary_sha256.trim().is_empty() {
            return Err(SpecError::EmptyHash);
        }
        if self.name.trim().is_empty() {
            return Err(SpecError::InvalidPluginMetadata(
                "插件名称不能为空".to_string(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(SpecError::InvalidPluginMetadata(
                "插件版本不能为空".to_string(),
            ));
        }
        if self.file_size_bytes == 0 {
            return Err(SpecError::InvalidPluginMetadata(
                "插件二进制大小必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn diff(&self, other: &Self) -> PluginBinaryDelta {
        PluginBinaryDelta {
            path_changed: self.normalized_path != other.normalized_path,
            hash_changed: self.binary_sha256 != other.binary_sha256,
            size_changed: self.file_size_bytes != other.file_size_bytes,
            mtime_changed: self.modified_epoch_ms != other.modified_epoch_ms,
            version_changed: self.version != other.version,
            sdk_changed: self.sdk_version != other.sdk_version,
            arch_changed: self.arch != other.arch,
            format_changed: self.format != other.format,
        }
    }

    pub fn matches_scope(&self, entry: &BlacklistEntry) -> bool {
        match entry.scope {
            BlacklistScope::ExactBinaryHash => self.binary_sha256 == entry.binary_sha256,
            BlacklistScope::VersionAndArch => {
                self.plugin_id == entry.plugin_id
                    && self.version == entry.version
                    && self.arch == entry.arch
            }
            BlacklistScope::BundleIdentifier => {
                !entry.bundle_id.is_empty() && self.bundle_id == entry.bundle_id
            }
            BlacklistScope::VendorGlobal => !entry.vendor.is_empty() && self.vendor == entry.vendor,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginBinaryDelta {
    pub path_changed: bool,
    pub hash_changed: bool,
    pub size_changed: bool,
    pub mtime_changed: bool,
    pub version_changed: bool,
    pub sdk_changed: bool,
    pub arch_changed: bool,
    pub format_changed: bool,
}

impl PluginBinaryDelta {
    pub fn is_identical(&self) -> bool {
        !self.path_changed
            && !self.hash_changed
            && !self.size_changed
            && !self.mtime_changed
            && !self.version_changed
            && !self.sdk_changed
            && !self.arch_changed
            && !self.format_changed
    }

    pub fn requires_full_rescan(&self) -> bool {
        self.hash_changed || self.size_changed || self.arch_changed || self.format_changed
    }

    pub fn requires_metadata_refresh(&self) -> bool {
        !self.requires_full_rescan()
            && (self.version_changed || self.sdk_changed || self.path_changed || self.mtime_changed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScanCacheKey {
    pub canonical_key: String,
}

impl ScanCacheKey {
    pub fn derive(fingerprint: &PluginFingerprint, schema_version: u32) -> SpecResult<Self> {
        fingerprint.validate()?;
        if schema_version == 0 {
            return Err(SpecError::InvalidSchemaVersion(schema_version));
        }
        let path_part = fingerprint.normalized_path.trim().replace('\\', "/");
        let raw = format!(
            "v{}|{}|{}|{}|{}",
            schema_version,
            fingerprint.format.as_str(),
            fingerprint.arch.as_str(),
            fingerprint.plugin_id.trim(),
            path_part
        );
        Ok(Self { canonical_key: raw })
    }

    pub fn as_str(&self) -> &str {
        &self.canonical_key
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanCacheEntry {
    pub key: ScanCacheKey,
    pub fingerprint: PluginFingerprint,
    pub outcome: ScanOutcome,
    pub scanned_at_ms: u64,
    pub expires_at_ms: u64,
    pub scan_duration_ms: u64,
    pub input_channels: u16,
    pub output_channels: u16,
    pub midi_inputs: u16,
    pub midi_outputs: u16,
    pub has_editor: bool,
    pub hit_count: u64,
    pub schema_version: u32,
    pub force_invalidated: bool,
    pub checksum: u64,
}

impl ScanCacheEntry {
    pub fn new(
        fingerprint: PluginFingerprint,
        outcome: ScanOutcome,
        scanned_at_ms: u64,
        ttl_ms: u64,
        scan_duration_ms: u64,
        schema_version: u32,
    ) -> SpecResult<Self> {
        if ttl_ms == 0 {
            return Err(SpecError::InvalidTtl(ttl_ms));
        }
        let key = ScanCacheKey::derive(&fingerprint, schema_version)?;
        let expires_at_ms = scanned_at_ms.saturating_add(ttl_ms);
        let mut entry = Self {
            key,
            fingerprint,
            outcome,
            scanned_at_ms,
            expires_at_ms,
            scan_duration_ms,
            input_channels: 2,
            output_channels: 2,
            midi_inputs: 0,
            midi_outputs: 0,
            has_editor: true,
            hit_count: 0,
            schema_version,
            force_invalidated: false,
            checksum: 0,
        };
        entry.checksum = entry.compute_checksum();
        Ok(entry)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
        let parts = [
            self.key.as_str(),
            self.fingerprint.plugin_id.as_str(),
            self.fingerprint.binary_sha256.as_str(),
            self.fingerprint.version.as_str(),
            self.fingerprint.format.as_str(),
            self.fingerprint.arch.as_str(),
            self.outcome.as_str(),
        ];
        for part in parts {
            for b in part.bytes() {
                acc ^= u64::from(b);
                acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
            }
            acc ^= 0xff;
            acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let nums = [
            self.fingerprint.file_size_bytes,
            self.fingerprint.modified_epoch_ms,
            self.scanned_at_ms,
            self.expires_at_ms,
            u64::from(self.schema_version),
            u64::from(self.input_channels),
            u64::from(self.output_channels),
            u64::from(self.has_editor),
        ];
        for n in nums {
            for b in n.to_le_bytes() {
                acc ^= u64::from(b);
                acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        acc
    }

    pub fn refresh_checksum(&mut self) {
        self.checksum = self.compute_checksum();
    }

    pub fn verify_integrity(&self) -> SpecResult<()> {
        let expected = self.compute_checksum();
        if self.checksum != expected {
            return Err(SpecError::CacheCorrupted {
                key: self.key.as_str().to_string(),
                reason: format!(
                    "校验和不匹配：期望 {expected:#x}，实际 {:#x}",
                    self.checksum
                ),
            });
        }
        Ok(())
    }

    pub fn evaluate_validity(
        &self,
        current: &PluginFingerprint,
        now_ms: u64,
        expected_schema: u32,
    ) -> CacheValidityStatus {
        if self.force_invalidated {
            return CacheValidityStatus::ForceInvalidated;
        }
        if self.schema_version != expected_schema {
            return CacheValidityStatus::SchemaOutdated;
        }
        if self.fingerprint.binary_sha256 != current.binary_sha256 {
            return CacheValidityStatus::SignatureChanged;
        }
        let delta = self.fingerprint.diff(current);
        if delta.requires_full_rescan() {
            return CacheValidityStatus::BinaryModified;
        }
        if delta.requires_metadata_refresh() {
            return CacheValidityStatus::MetadataMismatch;
        }
        if now_ms >= self.expires_at_ms {
            return CacheValidityStatus::ExpiredTtl;
        }
        CacheValidityStatus::FreshHit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuarantinePolicy {
    pub quarantine_after_crashes: u32,
    pub blacklist_after_crashes: u32,
    pub base_cooldown_ms: u64,
    pub max_cooldown_ms: u64,
    pub backoff_multiplier_bps: u32,
    pub probation_pass_threshold: u32,
    pub cache_ttl_ms: u64,
    pub schema_version: u32,
    pub max_cache_entries: usize,
    pub max_blacklist_entries: usize,
    pub max_audit_events_per_entry: usize,
    pub allow_fatal_signal_auto_retry: bool,
    pub allow_vendor_wide_blacklist: bool,
    pub timeout_ms_per_plugin: u64,
}

impl Default for QuarantinePolicy {
    fn default() -> Self {
        Self {
            quarantine_after_crashes: 1,
            blacklist_after_crashes: 3,
            base_cooldown_ms: 60_000,
            max_cooldown_ms: 86_400_000,
            backoff_multiplier_bps: 20_000,
            probation_pass_threshold: 2,
            cache_ttl_ms: 604_800_000,
            schema_version: 1,
            max_cache_entries: 4_096,
            max_blacklist_entries: 1_024,
            max_audit_events_per_entry: 64,
            allow_fatal_signal_auto_retry: false,
            allow_vendor_wide_blacklist: false,
            timeout_ms_per_plugin: 15_000,
        }
    }
}

impl QuarantinePolicy {
    pub fn validate(&self) -> SpecResult<()> {
        if self.quarantine_after_crashes == 0 {
            return Err(SpecError::InvalidThreshold(
                "隔离阈值必须大于零".to_string(),
            ));
        }
        if self.blacklist_after_crashes < self.quarantine_after_crashes {
            return Err(SpecError::InvalidThreshold(
                "黑名单阈值不能小于隔离阈值".to_string(),
            ));
        }
        if self.base_cooldown_ms == 0 || self.max_cooldown_ms < self.base_cooldown_ms {
            return Err(SpecError::InvalidThreshold("冷却时间范围无效".to_string()));
        }
        if self.backoff_multiplier_bps < 10_000 {
            return Err(SpecError::InvalidBackoffFactor(self.backoff_multiplier_bps));
        }
        if self.probation_pass_threshold == 0 {
            return Err(SpecError::InvalidThreshold(
                "观察期连续通过次数必须大于零".to_string(),
            ));
        }
        if self.cache_ttl_ms == 0 {
            return Err(SpecError::InvalidTtl(self.cache_ttl_ms));
        }
        if self.schema_version == 0 {
            return Err(SpecError::InvalidSchemaVersion(self.schema_version));
        }
        if self.max_cache_entries == 0 || self.max_blacklist_entries == 0 {
            return Err(SpecError::InvalidThreshold(
                "缓存与黑名单容量上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn compute_cooldown_ms(&self, consecutive_failures: u32) -> u64 {
        if consecutive_failures == 0 {
            return 0;
        }
        let mut current = self.base_cooldown_ms;
        let steps = consecutive_failures.saturating_sub(1);
        for _ in 0..steps {
            let scaled = u128::from(current)
                .saturating_mul(u128::from(self.backoff_multiplier_bps))
                / 10_000;
            let next = if scaled > u128::from(self.max_cooldown_ms) {
                self.max_cooldown_ms
            } else {
                scaled as u64
            };
            current = next;
            if current >= self.max_cooldown_ms {
                return self.max_cooldown_ms;
            }
        }
        current.min(self.max_cooldown_ms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashEvent {
    pub event_id: u64,
    pub fingerprint: PluginFingerprint,
    pub occurred_at_ms: u64,
    pub signal: CrashSignalKind,
    pub severity: CrashSeverity,
    pub stage: ScanStage,
    pub exit_code: Option<i32>,
    pub sandbox_mode: bool,
    pub detail_note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
    pub plugin_id: String,
    pub from_state: QuarantineState,
    pub to_state: QuarantineState,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlacklistEntry {
    pub entry_id: String,
    pub plugin_id: String,
    pub bundle_id: String,
    pub vendor: String,
    pub version: String,
    pub format: PluginFormat,
    pub arch: PluginArchitecture,
    pub binary_sha256: String,
    pub scope: BlacklistScope,
    pub state: QuarantineState,
    pub reason_code: String,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub crash_count: u32,
    pub consecutive_failures: u32,
    pub probation_passes: u32,
    pub cooldown_until_ms: u64,
    pub recovery_strategy: RecoveryStrategy,
    pub last_crash_signal: CrashSignalKind,
    pub last_crash_stage: ScanStage,
    pub last_severity: CrashSeverity,
    pub user_override_active: bool,
    pub user_pinned: bool,
    pub audit_trail: Vec<AuditRecord>,
}

impl BlacklistEntry {
    pub fn push_audit(
        &mut self,
        timestamp_ms: u64,
        kind: AuditEventKind,
        from_state: QuarantineState,
        to_state: QuarantineState,
        note: String,
        max_events: usize,
    ) {
        let sequence = self
            .audit_trail
            .last()
            .map(|r| r.sequence.saturating_add(1))
            .unwrap_or(1);
        self.audit_trail.push(AuditRecord {
            sequence,
            timestamp_ms,
            kind,
            plugin_id: self.plugin_id.clone(),
            from_state,
            to_state,
            note,
        });
        if max_events > 0 && self.audit_trail.len() > max_events {
            let overflow = self.audit_trail.len() - max_events;
            self.audit_trail.drain(0..overflow);
        }
    }

    pub fn remaining_cooldown_ms(&self, now_ms: u64) -> u64 {
        self.cooldown_until_ms.saturating_sub(now_ms)
    }

    pub fn is_in_cooldown(&self, now_ms: u64) -> bool {
        now_ms < self.cooldown_until_ms
    }

    pub fn recommend_strategy(&self) -> RecoveryStrategy {
        if self.last_severity == CrashSeverity::MemoryCorruption {
            return RecoveryStrategy::BridgeProcessIsolation;
        }
        if self.last_crash_signal == CrashSignalKind::WatchdogTimeout {
            return RecoveryStrategy::SandboxSafeMode;
        }
        if self.state == QuarantineState::Blacklisted {
            return RecoveryStrategy::AutoRetryAfterUpgrade;
        }
        RecoveryStrategy::ManualRescan
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncrementalScanPlan {
    pub cached_hits: Vec<String>,
    pub needs_full_scan: Vec<String>,
    pub needs_metadata_refresh: Vec<String>,
    pub skipped_blacklisted: Vec<String>,
    pub skipped_quarantined: Vec<String>,
    pub stale_keys: Vec<String>,
}

impl IncrementalScanPlan {
    pub fn total_discovered(&self) -> usize {
        self.cached_hits.len()
            + self.needs_full_scan.len()
            + self.needs_metadata_refresh.len()
            + self.skipped_blacklisted.len()
            + self.skipped_quarantined.len()
    }

    pub fn cache_hit_rate_bps(&self) -> u32 {
        let scannable =
            self.cached_hits.len() + self.needs_full_scan.len() + self.needs_metadata_refresh.len();
        if scannable == 0 {
            return 0;
        }
        ((self.cached_hits.len() as u64 * 10_000) / scannable as u64) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanCacheStats {
    pub total_entries: usize,
    pub verified_entries: usize,
    pub failed_entries: usize,
    pub invalidated_entries: usize,
    pub total_hits: u64,
    pub corrupted_entries: usize,
}

#[derive(Clone, Debug)]
pub struct ScanCacheStore {
    entries: BTreeMap<String, ScanCacheEntry>,
    schema_version: u32,
    default_ttl_ms: u64,
    max_entries: usize,
}

impl ScanCacheStore {
    pub fn new(schema_version: u32, default_ttl_ms: u64, max_entries: usize) -> SpecResult<Self> {
        if schema_version == 0 {
            return Err(SpecError::InvalidSchemaVersion(schema_version));
        }
        if default_ttl_ms == 0 {
            return Err(SpecError::InvalidTtl(default_ttl_ms));
        }
        if max_entries == 0 {
            return Err(SpecError::InvalidThreshold(
                "缓存容量上限必须大于零".to_string(),
            ));
        }
        Ok(Self {
            entries: BTreeMap::new(),
            schema_version,
            default_ttl_ms,
            max_entries,
        })
    }

    pub fn from_policy(policy: &QuarantinePolicy) -> SpecResult<Self> {
        policy.validate()?;
        Self::new(
            policy.schema_version,
            policy.cache_ttl_ms,
            policy.max_cache_entries,
        )
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn upsert(&mut self, mut entry: ScanCacheEntry) -> SpecResult<()> {
        entry.fingerprint.validate()?;
        entry.verify_integrity()?;
        let key_str = entry.key.as_str().to_string();
        if !self.entries.contains_key(&key_str) && self.entries.len() >= self.max_entries {
            self.evict_oldest_one()?;
        }
        entry.refresh_checksum();
        self.entries.insert(key_str, entry);
        Ok(())
    }

    pub fn record_verified_scan(
        &mut self,
        fingerprint: PluginFingerprint,
        now_ms: u64,
        scan_duration_ms: u64,
    ) -> SpecResult<ScanCacheEntry> {
        let entry = ScanCacheEntry::new(
            fingerprint,
            ScanOutcome::Verified,
            now_ms,
            self.default_ttl_ms,
            scan_duration_ms,
            self.schema_version,
        )?;
        self.upsert(entry.clone())?;
        Ok(entry)
    }

    pub fn get(&self, key: &str) -> Option<&ScanCacheEntry> {
        self.entries.get(key)
    }

    pub fn check_and_touch(
        &mut self,
        fingerprint: &PluginFingerprint,
        now_ms: u64,
    ) -> SpecResult<CacheValidityStatus> {
        let key = ScanCacheKey::derive(fingerprint, self.schema_version)?;
        let Some(entry) = self.entries.get_mut(key.as_str()) else {
            return Ok(CacheValidityStatus::MissingEntry);
        };
        if entry.verify_integrity().is_err() {
            entry.force_invalidated = true;
            return Ok(CacheValidityStatus::SignatureChanged);
        }
        let status = entry.evaluate_validity(fingerprint, now_ms, self.schema_version);
        if status.is_usable() {
            entry.hit_count = entry.hit_count.saturating_add(1);
        }
        Ok(status)
    }

    pub fn invalidate_plugin(&mut self, plugin_id: &str) -> usize {
        let mut count = 0usize;
        for entry in self.entries.values_mut() {
            if entry.fingerprint.plugin_id == plugin_id && !entry.force_invalidated {
                entry.force_invalidated = true;
                entry.refresh_checksum();
                count += 1;
            }
        }
        count
    }

    pub fn invalidate_key(&mut self, key: &str) -> bool {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.force_invalidated = true;
            entry.refresh_checksum();
            true
        } else {
            false
        }
    }

    pub fn prune_expired_and_invalid(&mut self, now_ms: u64) -> usize {
        let before = self.entries.len();
        let expected_schema = self.schema_version;
        self.entries.retain(|_, entry| {
            !entry.force_invalidated
                && entry.schema_version == expected_schema
                && entry.expires_at_ms > now_ms
                && entry.verify_integrity().is_ok()
        });
        before - self.entries.len()
    }

    pub fn compact_to_limit(&mut self, target_limit: usize) -> SpecResult<usize> {
        if target_limit == 0 {
            return Err(SpecError::InvalidThreshold(
                "压缩目标上限必须大于零".to_string(),
            ));
        }
        let mut removed = 0usize;
        while self.entries.len() > target_limit {
            self.evict_oldest_one()?;
            removed += 1;
        }
        Ok(removed)
    }

    fn evict_oldest_one(&mut self) -> SpecResult<()> {
        let victim = self
            .entries
            .iter()
            .min_by_key(|(_, entry)| (entry.hit_count, entry.scanned_at_ms, entry.key.as_str()))
            .map(|(k, _)| k.clone())
            .ok_or_else(|| SpecError::EntryNotFound("缓存为空，无法淘汰条目".to_string()))?;
        self.entries.remove(&victim);
        Ok(())
    }

    pub fn plan_incremental_scan(
        &self,
        discovered: &[PluginFingerprint],
        registry: &BlacklistQuarantineRegistry,
        now_ms: u64,
    ) -> SpecResult<IncrementalScanPlan> {
        let mut plan = IncrementalScanPlan {
            cached_hits: Vec::new(),
            needs_full_scan: Vec::new(),
            needs_metadata_refresh: Vec::new(),
            skipped_blacklisted: Vec::new(),
            skipped_quarantined: Vec::new(),
            stale_keys: Vec::new(),
        };
        let mut seen_keys = BTreeSet::new();

        for fp in discovered {
            fp.validate()?;
            let key = ScanCacheKey::derive(fp, self.schema_version)?;
            seen_keys.insert(key.as_str().to_string());

            if let Some(entry) = registry.match_blocking_entry(fp) {
                match entry.state {
                    QuarantineState::Blacklisted if !entry.user_override_active => {
                        plan.skipped_blacklisted.push(fp.plugin_id.clone());
                        continue;
                    }
                    QuarantineState::Quarantined if entry.is_in_cooldown(now_ms) => {
                        plan.skipped_quarantined.push(fp.plugin_id.clone());
                        continue;
                    }
                    _ => {}
                }
            }

            let Some(cached) = self.entries.get(key.as_str()) else {
                plan.needs_full_scan.push(fp.plugin_id.clone());
                continue;
            };
            if cached.verify_integrity().is_err() {
                plan.needs_full_scan.push(fp.plugin_id.clone());
                continue;
            }
            match cached.evaluate_validity(fp, now_ms, self.schema_version) {
                CacheValidityStatus::FreshHit if cached.outcome.is_success() => {
                    plan.cached_hits.push(fp.plugin_id.clone());
                }
                CacheValidityStatus::MetadataMismatch => {
                    plan.needs_metadata_refresh.push(fp.plugin_id.clone());
                }
                _ => {
                    plan.needs_full_scan.push(fp.plugin_id.clone());
                }
            }
        }

        for existing_key in self.entries.keys() {
            if !seen_keys.contains(existing_key) {
                plan.stale_keys.push(existing_key.clone());
            }
        }
        Ok(plan)
    }

    pub fn stats(&self) -> ScanCacheStats {
        let mut verified_entries = 0usize;
        let mut failed_entries = 0usize;
        let mut invalidated_entries = 0usize;
        let mut total_hits = 0u64;
        let mut corrupted_entries = 0usize;

        for entry in self.entries.values() {
            total_hits = total_hits.saturating_add(entry.hit_count);
            if entry.force_invalidated {
                invalidated_entries += 1;
            }
            if entry.verify_integrity().is_err() {
                corrupted_entries += 1;
            }
            if entry.outcome.is_success() {
                verified_entries += 1;
            } else {
                failed_entries += 1;
            }
        }

        ScanCacheStats {
            total_entries: self.entries.len(),
            verified_entries,
            failed_entries,
            invalidated_entries,
            total_hits,
            corrupted_entries,
        }
    }

    pub fn export_snapshot(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + 1);
        lines.push(format!(
            "CACHE_SNAPSHOT_V1|schema={}|ttl={}|max={}",
            self.schema_version, self.default_ttl_ms, self.max_entries
        ));
        for entry in self.entries.values() {
            let line = format!(
                "ENTRY|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                sanitize_field(&entry.fingerprint.plugin_id),
                sanitize_field(&entry.fingerprint.bundle_id),
                sanitize_field(&entry.fingerprint.vendor),
                sanitize_field(&entry.fingerprint.name),
                sanitize_field(&entry.fingerprint.version),
                entry.fingerprint.format.as_str(),
                entry.fingerprint.arch.as_str(),
                sanitize_field(&entry.fingerprint.normalized_path),
                sanitize_field(&entry.fingerprint.binary_sha256),
                entry.fingerprint.file_size_bytes,
                entry.fingerprint.modified_epoch_ms,
                sanitize_field(&entry.fingerprint.sdk_version),
                entry.outcome.as_str(),
                entry.scanned_at_ms,
                entry.expires_at_ms,
                entry.scan_duration_ms,
                u8::from(entry.force_invalidated),
            );
            lines.push(line);
        }
        lines.join("\n")
    }

    pub fn import_snapshot(payload: &str) -> SpecResult<Self> {
        let mut lines = payload.lines().enumerate();
        let (_, header) = lines.next().ok_or_else(|| SpecError::SnapshotFormatError {
            line_number: 1,
            detail: "缓存快照内容为空".to_string(),
        })?;
        let header_parts: Vec<&str> = header.split('|').collect();
        if header_parts.len() != 4 || header_parts[0] != "CACHE_SNAPSHOT_V1" {
            return Err(SpecError::SnapshotFormatError {
                line_number: 1,
                detail: "无效的缓存快照头".to_string(),
            });
        }
        let schema_version = parse_kv_u32(header_parts[1], "schema", 1)?;
        let default_ttl_ms = parse_kv_u64(header_parts[2], "ttl", 1)?;
        let max_entries = parse_kv_u64(header_parts[3], "max", 1)? as usize;

        let mut store = Self::new(schema_version, default_ttl_ms, max_entries)?;
        for (idx, line) in lines {
            let line_no = idx + 1;
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 18 || parts[0] != "ENTRY" {
                return Err(SpecError::SnapshotFormatError {
                    line_number: line_no,
                    detail: "缓存条目字段数量错误".to_string(),
                });
            }
            let format = PluginFormat::from_token(parts[6]).ok_or_else(|| {
                SpecError::SnapshotFormatError {
                    line_number: line_no,
                    detail: format!("未知插件格式：{}", parts[6]),
                }
            })?;
            let arch = PluginArchitecture::from_token(parts[7]).ok_or_else(|| {
                SpecError::SnapshotFormatError {
                    line_number: line_no,
                    detail: format!("未知处理器架构：{}", parts[7]),
                }
            })?;
            let outcome = ScanOutcome::from_token(parts[13]).ok_or_else(|| {
                SpecError::SnapshotFormatError {
                    line_number: line_no,
                    detail: format!("未知扫描结果：{}", parts[13]),
                }
            })?;
            let file_size_bytes = parse_u64_field(parts[10], line_no, "file_size_bytes")?;
            let modified_epoch_ms = parse_u64_field(parts[11], line_no, "modified_epoch_ms")?;
            let scanned_at_ms = parse_u64_field(parts[14], line_no, "scanned_at_ms")?;
            let expires_at_ms = parse_u64_field(parts[15], line_no, "expires_at_ms")?;
            let scan_duration_ms = parse_u64_field(parts[16], line_no, "scan_duration_ms")?;
            let invalidated_flag = parse_u64_field(parts[17], line_no, "force_invalidated")?;
            let ttl = expires_at_ms.saturating_sub(scanned_at_ms).max(1);

            let fingerprint = PluginFingerprint {
                plugin_id: parts[1].to_string(),
                bundle_id: parts[2].to_string(),
                vendor: parts[3].to_string(),
                name: parts[4].to_string(),
                version: parts[5].to_string(),
                format,
                arch,
                normalized_path: parts[8].to_string(),
                binary_sha256: parts[9].to_string(),
                file_size_bytes,
                modified_epoch_ms,
                sdk_version: parts[12].to_string(),
            };
            let mut entry = ScanCacheEntry::new(
                fingerprint,
                outcome,
                scanned_at_ms,
                ttl,
                scan_duration_ms,
                schema_version,
            )?;
            entry.force_invalidated = invalidated_flag != 0;
            entry.refresh_checksum();
            store.upsert(entry)?;
        }
        Ok(store)
    }
}

#[derive(Clone, Debug)]
pub struct BlacklistQuarantineRegistry {
    entries: BTreeMap<String, BlacklistEntry>,
    policy: QuarantinePolicy,
    next_event_id: u64,
}

impl BlacklistQuarantineRegistry {
    pub fn new(policy: QuarantinePolicy) -> SpecResult<Self> {
        policy.validate()?;
        Ok(Self {
            entries: BTreeMap::new(),
            policy,
            next_event_id: 1,
        })
    }

    pub fn policy(&self) -> &QuarantinePolicy {
        &self.policy
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, plugin_id: &str) -> Option<&BlacklistEntry> {
        self.entries.get(plugin_id)
    }

    pub fn entries(&self) -> &BTreeMap<String, BlacklistEntry> {
        &self.entries
    }

    pub fn match_blocking_entry(&self, fingerprint: &PluginFingerprint) -> Option<&BlacklistEntry> {
        self.entries.values().find(|entry| {
            entry.state.is_blocked_from_normal_scan() && fingerprint.matches_scope(entry)
        })
    }

    pub fn record_crash(
        &mut self,
        fingerprint: PluginFingerprint,
        signal: CrashSignalKind,
        stage: ScanStage,
        occurred_at_ms: u64,
        exit_code: Option<i32>,
        sandbox_mode: bool,
        detail_note: String,
    ) -> SpecResult<&BlacklistEntry> {
        fingerprint.validate()?;
        let severity = signal.default_severity();
        let event = CrashEvent {
            event_id: self.next_event_id,
            fingerprint: fingerprint.clone(),
            occurred_at_ms,
            signal,
            severity,
            stage,
            exit_code,
            sandbox_mode,
            detail_note: detail_note.clone(),
        };
        self.next_event_id = self.next_event_id.saturating_add(1);

        let key = fingerprint.plugin_id.clone();
        if !self.entries.contains_key(&key) {
            if self.entries.len() >= self.policy.max_blacklist_entries {
                return Err(SpecError::BudgetExceeded {
                    resource: "黑名单与隔离注册表".to_string(),
                    limit: self.policy.max_blacklist_entries,
                    actual: self.entries.len() + 1,
                });
            }
            let entry_id = format!("bl-{}", event.event_id);
            let mut new_entry = BlacklistEntry {
                entry_id,
                plugin_id: fingerprint.plugin_id.clone(),
                bundle_id: fingerprint.bundle_id.clone(),
                vendor: fingerprint.vendor.clone(),
                version: fingerprint.version.clone(),
                format: fingerprint.format,
                arch: fingerprint.arch,
                binary_sha256: fingerprint.binary_sha256.clone(),
                scope: BlacklistScope::ExactBinaryHash,
                state: QuarantineState::Active,
                reason_code: format!("{}_{}", signal.as_str(), stage.as_str()),
                first_seen_ms: occurred_at_ms,
                last_seen_ms: occurred_at_ms,
                crash_count: 0,
                consecutive_failures: 0,
                probation_passes: 0,
                cooldown_until_ms: 0,
                recovery_strategy: RecoveryStrategy::ManualRescan,
                last_crash_signal: signal,
                last_crash_stage: stage,
                last_severity: severity,
                user_override_active: false,
                user_pinned: false,
                audit_trail: Vec::new(),
            };
            Self::apply_crash_transition(&self.policy, &mut new_entry, &event);
            self.entries.insert(key.clone(), new_entry);
        } else if let Some(existing) = self.entries.get_mut(&key) {
            let hash_changed = existing.binary_sha256 != fingerprint.binary_sha256;
            if hash_changed {
                let prev = existing.state;
                existing.binary_sha256 = fingerprint.binary_sha256.clone();
                existing.version = fingerprint.version.clone();
                existing.arch = fingerprint.arch;
                existing.consecutive_failures = 0;
                existing.probation_passes = 0;
                existing.user_override_active = false;
                existing.state = QuarantineState::Active;
                existing.push_audit(
                    occurred_at_ms,
                    AuditEventKind::VersionUpgradeSuperseded,
                    prev,
                    QuarantineState::Active,
                    "检测到新二进制签名，重置历史隔离计数".to_string(),
                    self.policy.max_audit_events_per_entry,
                );
            }
            Self::apply_crash_transition(&self.policy, existing, &event);
        }
        self.entries
            .get(&key)
            .ok_or_else(|| SpecError::EntryNotFound(key))
    }

    fn apply_crash_transition(
        policy: &QuarantinePolicy,
        entry: &mut BlacklistEntry,
        event: &CrashEvent,
    ) {
        let prev_state = entry.state;
        entry.last_seen_ms = event.occurred_at_ms;
        entry.crash_count = entry.crash_count.saturating_add(1);
        entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
        entry.probation_passes = 0;
        entry.last_crash_signal = event.signal;
        entry.last_crash_stage = event.stage;
        entry.last_severity = event.severity;
        entry.reason_code = format!("{}_{}", event.signal.as_str(), event.stage.as_str());

        let cooldown_ms = policy.compute_cooldown_ms(entry.consecutive_failures);
        entry.cooldown_until_ms = event.occurred_at_ms.saturating_add(cooldown_ms);

        let target_state = if entry.consecutive_failures >= policy.blacklist_after_crashes
            || (event.severity == CrashSeverity::MemoryCorruption && entry.crash_count >= 2)
        {
            QuarantineState::Blacklisted
        } else if entry.consecutive_failures >= policy.quarantine_after_crashes {
            QuarantineState::Quarantined
        } else {
            QuarantineState::Active
        };

        entry.state = target_state;
        entry.recovery_strategy = entry.recommend_strategy();
        let kind = if target_state == QuarantineState::Blacklisted
            && prev_state != QuarantineState::Blacklisted
        {
            AuditEventKind::EscalatedToBlacklist
        } else if prev_state == QuarantineState::Probation {
            AuditEventKind::RecoveryProbeFailed
        } else {
            AuditEventKind::InitialQuarantine
        };
        entry.push_audit(
            event.occurred_at_ms,
            kind,
            prev_state,
            target_state,
            event.detail_note.clone(),
            policy.max_audit_events_per_entry,
        );
    }

    pub fn set_scope(
        &mut self,
        plugin_id: &str,
        scope: BlacklistScope,
        now_ms: u64,
    ) -> SpecResult<()> {
        if scope == BlacklistScope::VendorGlobal && !self.policy.allow_vendor_wide_blacklist {
            return Err(SpecError::InvalidThreshold(
                "当前策略禁止厂商级全局黑名单".to_string(),
            ));
        }
        let entry = self
            .entries
            .get_mut(plugin_id)
            .ok_or_else(|| SpecError::EntryNotFound(plugin_id.to_string()))?;
        entry.scope = scope;
        entry.last_seen_ms = now_ms;
        Ok(())
    }

    pub fn grant_user_override(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        note: String,
    ) -> SpecResult<()> {
        let entry = self
            .entries
            .get_mut(plugin_id)
            .ok_or_else(|| SpecError::EntryNotFound(plugin_id.to_string()))?;
        entry.user_override_active = true;
        entry.last_seen_ms = now_ms;
        let current = entry.state;
        entry.push_audit(
            now_ms,
            AuditEventKind::UserOverrideGranted,
            current,
            current,
            note,
            self.policy.max_audit_events_per_entry,
        );
        Ok(())
    }

    pub fn revoke_user_override(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        note: String,
    ) -> SpecResult<()> {
        let entry = self
            .entries
            .get_mut(plugin_id)
            .ok_or_else(|| SpecError::EntryNotFound(plugin_id.to_string()))?;
        entry.user_override_active = false;
        entry.last_seen_ms = now_ms;
        let current = entry.state;
        entry.push_audit(
            now_ms,
            AuditEventKind::UserOverrideRevoked,
            current,
            current,
            note,
            self.policy.max_audit_events_per_entry,
        );
        Ok(())
    }

    pub fn supersede_on_upgrade(
        &mut self,
        fingerprint: &PluginFingerprint,
        now_ms: u64,
    ) -> SpecResult<bool> {
        fingerprint.validate()?;
        let Some(entry) = self.entries.get_mut(&fingerprint.plugin_id) else {
            return Ok(false);
        };
        if entry.user_pinned {
            return Err(SpecError::BlacklistProtected(fingerprint.plugin_id.clone()));
        }
        if entry.binary_sha256 == fingerprint.binary_sha256 {
            return Ok(false);
        }
        let prev = entry.state;
        if !prev.can_transition_to(QuarantineState::Superseded) {
            return Err(SpecError::InvalidStateTransition {
                plugin_id: fingerprint.plugin_id.clone(),
                from: prev,
                to: QuarantineState::Superseded,
            });
        }
        entry.state = QuarantineState::Superseded;
        entry.binary_sha256 = fingerprint.binary_sha256.clone();
        entry.version = fingerprint.version.clone();
        entry.arch = fingerprint.arch;
        entry.consecutive_failures = 0;
        entry.probation_passes = 0;
        entry.cooldown_until_ms = 0;
        entry.user_override_active = false;
        entry.last_seen_ms = now_ms;
        entry.push_audit(
            now_ms,
            AuditEventKind::VersionUpgradeSuperseded,
            prev,
            QuarantineState::Superseded,
            "插件二进制版本升级，旧黑名单记录已作废".to_string(),
            self.policy.max_audit_events_per_entry,
        );
        Ok(true)
    }

    pub fn manual_reset(&mut self, plugin_id: &str, now_ms: u64, note: String) -> SpecResult<()> {
        let entry = self
            .entries
            .get_mut(plugin_id)
            .ok_or_else(|| SpecError::EntryNotFound(plugin_id.to_string()))?;
        let prev = entry.state;
        entry.state = QuarantineState::Cleared;
        entry.consecutive_failures = 0;
        entry.probation_passes = 0;
        entry.cooldown_until_ms = 0;
        entry.user_override_active = false;
        entry.user_pinned = false;
        entry.last_seen_ms = now_ms;
        entry.push_audit(
            now_ms,
            AuditEventKind::ManualReset,
            prev,
            QuarantineState::Cleared,
            note,
            self.policy.max_audit_events_per_entry,
        );
        Ok(())
    }

    pub fn list_by_state(&self, state: QuarantineState) -> Vec<&BlacklistEntry> {
        self.entries.values().filter(|e| e.state == state).collect()
    }

    pub fn build_diagnostics(&self, now_ms: u64) -> HealthDiagnosticReport {
        let mut by_state: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_signal: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_stage: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_scope: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_format: BTreeMap<String, usize> = BTreeMap::new();
        let mut cooldown_active_count = 0usize;
        let mut eligible_for_probation = 0usize;
        let mut user_overridden_count = 0usize;

        for entry in self.entries.values() {
            *by_state
                .entry(entry.state.as_str().to_string())
                .or_insert(0) += 1;
            *by_signal
                .entry(entry.last_crash_signal.as_str().to_string())
                .or_insert(0) += 1;
            *by_stage
                .entry(entry.last_crash_stage.as_str().to_string())
                .or_insert(0) += 1;
            *by_scope
                .entry(entry.scope.as_str().to_string())
                .or_insert(0) += 1;
            *by_format
                .entry(entry.format.as_str().to_string())
                .or_insert(0) += 1;

            if entry.is_in_cooldown(now_ms) {
                cooldown_active_count += 1;
            }
            if entry.user_override_active {
                user_overridden_count += 1;
            }
            let blocked = entry.state.is_blocked_from_normal_scan();
            let auto_allowed = !entry.last_severity.blocks_auto_retry()
                || self.policy.allow_fatal_signal_auto_retry;
            if blocked
                && !entry.is_in_cooldown(now_ms)
                && (auto_allowed || entry.user_override_active)
            {
                eligible_for_probation += 1;
            }
        }

        HealthDiagnosticReport {
            total_tracked: self.entries.len(),
            cooldown_active_count,
            eligible_for_probation,
            user_overridden_count,
            by_state,
            by_signal,
            by_stage,
            by_scope,
            by_format,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryProbeResult {
    pub plugin_id: String,
    pub binary_sha256: String,
    pub probed_at_ms: u64,
    pub sandbox_mode: bool,
    pub passed: bool,
    pub duration_ms: u64,
    pub stage_reached: ScanStage,
    pub crash_signal: Option<CrashSignalKind>,
    pub memory_peak_kb: u64,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryVerificationReport {
    pub plugin_id: String,
    pub previous_state: QuarantineState,
    pub new_state: QuarantineState,
    pub decision: RecoveryGateDecision,
    pub consecutive_passes: u32,
    pub required_passes: u32,
    pub remaining_cooldown_ms: u64,
    pub warnings: Vec<String>,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthDiagnosticReport {
    pub total_tracked: usize,
    pub cooldown_active_count: usize,
    pub eligible_for_probation: usize,
    pub user_overridden_count: usize,
    pub by_state: BTreeMap<String, usize>,
    pub by_signal: BTreeMap<String, usize>,
    pub by_stage: BTreeMap<String, usize>,
    pub by_scope: BTreeMap<String, usize>,
    pub by_format: BTreeMap<String, usize>,
}

pub struct SafeRecoveryVerifier;

impl SafeRecoveryVerifier {
    pub fn evaluate_eligibility(
        registry: &BlacklistQuarantineRegistry,
        plugin_id: &str,
        binary_sha256: &str,
        now_ms: u64,
    ) -> SpecResult<RecoveryGateDecision> {
        let entry = registry
            .get(plugin_id)
            .ok_or_else(|| SpecError::EntryNotFound(plugin_id.to_string()))?;
        if entry.binary_sha256 != binary_sha256 {
            return Err(SpecError::SignatureMismatch {
                plugin_id: plugin_id.to_string(),
                expected: entry.binary_sha256.clone(),
                actual: binary_sha256.to_string(),
            });
        }
        if entry.state.is_terminal_resolution() || entry.state == QuarantineState::Active {
            return Ok(RecoveryGateDecision::AllowPromotion);
        }
        if entry.user_pinned && !entry.user_override_active {
            return Ok(RecoveryGateDecision::PermanentBlock);
        }
        if entry.is_in_cooldown(now_ms) && !entry.user_override_active {
            return Ok(RecoveryGateDecision::KeepQuarantined);
        }
        if entry.last_severity.blocks_auto_retry()
            && !registry.policy().allow_fatal_signal_auto_retry
            && !entry.user_override_active
        {
            return Ok(RecoveryGateDecision::RequireUserOverride);
        }
        Ok(RecoveryGateDecision::HoldInProbation)
    }

    pub fn apply_probe_result(
        registry: &mut BlacklistQuarantineRegistry,
        cache: &mut ScanCacheStore,
        fingerprint: &PluginFingerprint,
        probe: &RecoveryProbeResult,
    ) -> SpecResult<RecoveryVerificationReport> {
        fingerprint.validate()?;
        if probe.plugin_id != fingerprint.plugin_id {
            return Err(SpecError::InvalidPluginMetadata(
                "探测结果与插件指纹标识不一致".to_string(),
            ));
        }
        if probe.binary_sha256 != fingerprint.binary_sha256 {
            return Err(SpecError::SignatureMismatch {
                plugin_id: fingerprint.plugin_id.clone(),
                expected: fingerprint.binary_sha256.clone(),
                actual: probe.binary_sha256.clone(),
            });
        }

        let required_passes = registry.policy().probation_pass_threshold;
        let max_audit = registry.policy().max_audit_events_per_entry;
        let timeout_limit = registry.policy().timeout_ms_per_plugin;
        let gate = Self::evaluate_eligibility(
            registry,
            &probe.plugin_id,
            &probe.binary_sha256,
            probe.probed_at_ms,
        )?;

        let mut warnings = Vec::new();
        if probe.duration_ms > timeout_limit {
            warnings.push(format!(
                "探测耗时 {}ms 超过单插件预算 {}ms",
                probe.duration_ms, timeout_limit
            ));
        }
        if !probe.sandbox_mode {
            warnings.push("探测未在隔离沙盒模式中运行，建议开启沙盒复检".to_string());
        }

        let (prev_state, new_state, consecutive_passes, remaining_cooldown_ms, decision, summary) = {
            if matches!(
                gate,
                RecoveryGateDecision::KeepQuarantined
                    | RecoveryGateDecision::RequireUserOverride
                    | RecoveryGateDecision::PermanentBlock
            ) {
                let entry = registry
                    .entries
                    .get(&probe.plugin_id)
                    .ok_or_else(|| SpecError::EntryNotFound(probe.plugin_id.clone()))?;
                let rem = entry.remaining_cooldown_ms(probe.probed_at_ms);
                let msg = match gate {
                    RecoveryGateDecision::KeepQuarantined => {
                        format!("插件仍处于冷却期，剩余 {rem}ms")
                    }
                    RecoveryGateDecision::RequireUserOverride => {
                        "历史崩溃属于致命信号，必须由用户显式授权后方可探测恢复".to_string()
                    }
                    _ => "插件被永久锁定在黑名单中".to_string(),
                };
                return Ok(RecoveryVerificationReport {
                    plugin_id: probe.plugin_id.clone(),
                    previous_state: entry.state,
                    new_state: entry.state,
                    decision: gate,
                    consecutive_passes: entry.probation_passes,
                    required_passes,
                    remaining_cooldown_ms: rem,
                    warnings,
                    summary: msg,
                });
            }

            let entry = registry
                .entries
                .get_mut(&probe.plugin_id)
                .ok_or_else(|| SpecError::EntryNotFound(probe.plugin_id.clone()))?;
            let prev = entry.state;

            if probe.passed && probe.duration_ms <= timeout_limit {
                entry.probation_passes = entry.probation_passes.saturating_add(1);
                entry.last_seen_ms = probe.probed_at_ms;
                if entry.probation_passes >= required_passes {
                    entry.state = QuarantineState::Cleared;
                    entry.consecutive_failures = 0;
                    entry.cooldown_until_ms = 0;
                    entry.user_override_active = false;
                    entry.push_audit(
                        probe.probed_at_ms,
                        AuditEventKind::RecoveryProbePassed,
                        prev,
                        QuarantineState::Cleared,
                        "观察期连续探测通过，已解除隔离".to_string(),
                        max_audit,
                    );
                    (
                        prev,
                        QuarantineState::Cleared,
                        entry.probation_passes,
                        0,
                        RecoveryGateDecision::AllowPromotion,
                        "连续恢复验证通过，已允许重新加入常规扫描".to_string(),
                    )
                } else {
                    entry.state = QuarantineState::Probation;
                    entry.push_audit(
                        probe.probed_at_ms,
                        AuditEventKind::ProbationStarted,
                        prev,
                        QuarantineState::Probation,
                        format!(
                            "恢复探测通过（{}/{}），继续保持观察期",
                            entry.probation_passes, required_passes
                        ),
                        max_audit,
                    );
                    (
                        prev,
                        QuarantineState::Probation,
                        entry.probation_passes,
                        0,
                        RecoveryGateDecision::HoldInProbation,
                        format!(
                            "当前通过 {}/{} 次，需继续观察复检",
                            entry.probation_passes, required_passes
                        ),
                    )
                }
            } else {
                let signal = probe
                    .crash_signal
                    .unwrap_or(CrashSignalKind::WatchdogTimeout);
                entry.probation_passes = 0;
                entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
                entry.crash_count = entry.crash_count.saturating_add(1);
                entry.last_crash_signal = signal;
                entry.last_crash_stage = probe.stage_reached;
                entry.last_severity = signal.default_severity();
                entry.last_seen_ms = probe.probed_at_ms;
                let cooldown = registry
                    .policy
                    .compute_cooldown_ms(entry.consecutive_failures);
                entry.cooldown_until_ms = probe.probed_at_ms.saturating_add(cooldown);
                let next_state =
                    if entry.consecutive_failures >= registry.policy.blacklist_after_crashes {
                        QuarantineState::Blacklisted
                    } else {
                        QuarantineState::Quarantined
                    };
                entry.state = next_state;
                entry.push_audit(
                    probe.probed_at_ms,
                    AuditEventKind::RecoveryProbeFailed,
                    prev,
                    next_state,
                    probe.note.clone(),
                    max_audit,
                );
                (
                    prev,
                    next_state,
                    0,
                    cooldown,
                    RecoveryGateDecision::KeepQuarantined,
                    format!("恢复探测失败，重新进入隔离状态并冷却 {cooldown}ms"),
                )
            }
        };

        if decision == RecoveryGateDecision::AllowPromotion {
            cache.record_verified_scan(
                fingerprint.clone(),
                probe.probed_at_ms,
                probe.duration_ms,
            )?;
        } else if !probe.passed {
            cache.invalidate_plugin(&probe.plugin_id);
        }

        Ok(RecoveryVerificationReport {
            plugin_id: probe.plugin_id.clone(),
            previous_state: prev_state,
            new_state,
            decision,
            consecutive_passes,
            required_passes,
            remaining_cooldown_ms,
            warnings,
            summary,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanSessionSummary {
    pub started_at_ms: u64,
    pub finished_at_ms: u64,
    pub discovered_count: usize,
    pub cache_hits: usize,
    pub full_scans_executed: usize,
    pub metadata_refreshes: usize,
    pub skipped_blacklisted: usize,
    pub skipped_quarantined: usize,
    pub new_crashes_recorded: usize,
    pub recoveries_promoted: usize,
    pub stale_entries_pruned: usize,
}

impl ScanSessionSummary {
    pub fn duration_ms(&self) -> u64 {
        self.finished_at_ms.saturating_sub(self.started_at_ms)
    }

    pub fn from_plan(plan: &IncrementalScanPlan, started_at_ms: u64) -> Self {
        Self {
            started_at_ms,
            finished_at_ms: started_at_ms,
            discovered_count: plan.total_discovered(),
            cache_hits: plan.cached_hits.len(),
            full_scans_executed: plan.needs_full_scan.len(),
            metadata_refreshes: plan.needs_metadata_refresh.len(),
            skipped_blacklisted: plan.skipped_blacklisted.len(),
            skipped_quarantined: plan.skipped_quarantined.len(),
            new_crashes_recorded: 0,
            recoveries_promoted: 0,
            stale_entries_pruned: 0,
        }
    }
}

fn sanitize_field(input: &str) -> String {
    input
        .replace('|', "_")
        .replace('\n', " ")
        .replace('\r', " ")
}

fn parse_kv_u32(field: &str, key: &str, line_number: usize) -> SpecResult<u32> {
    let val = parse_kv_u64(field, key, line_number)?;
    u32::try_from(val).map_err(|_| SpecError::SnapshotFormatError {
        line_number,
        detail: format!("字段 {key} 超出 u32 范围：{val}"),
    })
}

fn parse_kv_u64(field: &str, key: &str, line_number: usize) -> SpecResult<u64> {
    let prefix = format!("{key}=");
    let raw = field
        .strip_prefix(&prefix)
        .ok_or_else(|| SpecError::SnapshotFormatError {
            line_number,
            detail: format!("缺少字段前缀 {prefix}"),
        })?;
    parse_u64_field(raw, line_number, key)
}

fn parse_u64_field(raw: &str, line_number: usize, name: &str) -> SpecResult<u64> {
    raw.parse::<u64>()
        .map_err(|_| SpecError::SnapshotFormatError {
            line_number,
            detail: format!("字段 {name} 不是有效的无符号整数：{raw}"),
        })
}
