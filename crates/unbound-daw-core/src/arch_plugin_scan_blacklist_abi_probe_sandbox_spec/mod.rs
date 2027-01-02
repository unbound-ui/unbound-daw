use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginScanError {
    InvalidConfig(String),
    InvalidPluginId(String),
    InvalidBinaryPath(String),
    InvalidHashDigest(String),
    InvalidBinarySize,
    InvalidPointerWidth(u16),
    PluginAlreadyRegistered(String),
    PluginNotFound(String),
    PluginBlockedByBlacklist(String, String),
    InvalidStateTransition {
        plugin_id: String,
        from: PluginScanStatus,
        to: PluginScanStatus,
    },
    ConcurrentProbeLimitReached {
        active: usize,
        limit: usize,
    },
    ProbeNotActive(String),
    DuplicateProbeId(String),
    CooldownNotElapsed {
        plugin_id: String,
        remaining_ms: u64,
    },
    ManualOverrideRequired(String),
    ClockRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    EmptyDetail(String),
}

impl fmt::Display for PluginScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "沙箱配置无效: {msg}"),
            Self::InvalidPluginId(id) => write!(f, "插件标识无效: {id}"),
            Self::InvalidBinaryPath(path) => write!(f, "插件二进制路径无效: {path}"),
            Self::InvalidHashDigest(digest) => write!(f, "内容哈希摘要无效: {digest}"),
            Self::InvalidBinarySize => write!(f, "插件二进制大小必须大于零"),
            Self::InvalidPointerWidth(bits) => write!(f, "不支持的目标指针位宽: {bits}"),
            Self::PluginAlreadyRegistered(id) => write!(f, "插件已注册: {id}"),
            Self::PluginNotFound(id) => write!(f, "未找到指定插件: {id}"),
            Self::PluginBlockedByBlacklist(id, reason) => {
                write!(f, "插件已被黑名单拦截 ({id}): {reason}")
            }
            Self::InvalidStateTransition {
                plugin_id,
                from,
                to,
            } => write!(
                f,
                "插件状态迁移非法 ({plugin_id}): {} -> {}",
                from.label(),
                to.label()
            ),
            Self::ConcurrentProbeLimitReached { active, limit } => {
                write!(f, "子进程探针并发数已达上限: {active}/{limit}")
            }
            Self::ProbeNotActive(id) => write!(f, "插件当前没有活跃探针: {id}"),
            Self::DuplicateProbeId(probe_id) => write!(f, "探针标识重复: {probe_id}"),
            Self::CooldownNotElapsed {
                plugin_id,
                remaining_ms,
            } => write!(
                f,
                "插件重扫冷却时间未结束 ({plugin_id}): 剩余 {remaining_ms} 毫秒"
            ),
            Self::ManualOverrideRequired(id) => {
                write!(f, "插件处于人工封禁状态，重扫必须显式授权 ({id})")
            }
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳发生回退: 上次 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
            ),
            Self::EmptyDetail(field) => write!(f, "必填说明字段为空: {field}"),
        }
    }
}

impl Error for PluginScanError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    Au,
    Lv2,
}

impl PluginFormat {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::Clap => "clap",
            Self::Au => "au",
            Self::Lv2 => "lv2",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbiSignature {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
    pub host_pointer_bits: u16,
    pub calling_abi_tag: String,
    pub symbol_digest_hex: String,
}

impl AbiSignature {
    pub fn validate(&self) -> Result<(), PluginScanError> {
        if self.host_pointer_bits != 32 && self.host_pointer_bits != 64 {
            return Err(PluginScanError::InvalidPointerWidth(self.host_pointer_bits));
        }
        if self.calling_abi_tag.trim().is_empty() {
            return Err(PluginScanError::EmptyDetail("calling_abi_tag".to_string()));
        }
        validate_hex_digest(&self.symbol_digest_hex)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBinaryIdentity {
    pub plugin_id: String,
    pub format: PluginFormat,
    pub binary_path: String,
    pub version_label: String,
    pub file_size_bytes: u64,
    pub content_hash_hex: String,
    pub last_modified_ms: u64,
    pub expected_abi_major: u16,
}

impl PluginBinaryIdentity {
    pub fn validate(&self) -> Result<(), PluginScanError> {
        if self.plugin_id.trim().is_empty()
            || !self
                .plugin_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b':'))
        {
            return Err(PluginScanError::InvalidPluginId(self.plugin_id.clone()));
        }
        if self.binary_path.trim().is_empty() {
            return Err(PluginScanError::InvalidBinaryPath(self.binary_path.clone()));
        }
        if self.file_size_bytes == 0 {
            return Err(PluginScanError::InvalidBinarySize);
        }
        validate_hex_digest(&self.content_hash_hex)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxIsolationProfile {
    pub timeout_ms: u64,
    pub memory_limit_mb: u32,
    pub cpu_quota_percent: u8,
    pub max_open_fds: u32,
    pub allow_network: bool,
    pub allow_filesystem_write: bool,
    pub allow_child_processes: bool,
    pub strict_seccomp_mode: bool,
    pub env_allowlist: BTreeSet<String>,
}

impl Default for SandboxIsolationProfile {
    fn default() -> Self {
        let mut env_allowlist = BTreeSet::new();
        env_allowlist.insert("PATH".to_string());
        env_allowlist.insert("LANG".to_string());
        Self {
            timeout_ms: 8_000,
            memory_limit_mb: 512,
            cpu_quota_percent: 50,
            max_open_fds: 64,
            allow_network: false,
            allow_filesystem_write: false,
            allow_child_processes: false,
            strict_seccomp_mode: true,
            env_allowlist,
        }
    }
}

impl SandboxIsolationProfile {
    pub fn validate(&self) -> Result<(), PluginScanError> {
        if self.timeout_ms < 200 || self.timeout_ms > 60_000 {
            return Err(PluginScanError::InvalidConfig(
                "探针超时时间必须位于 200 到 60000 毫秒之间".to_string(),
            ));
        }
        if self.memory_limit_mb < 32 || self.memory_limit_mb > 4_096 {
            return Err(PluginScanError::InvalidConfig(
                "探针内存上限必须位于 32 到 4096 MB 之间".to_string(),
            ));
        }
        if self.cpu_quota_percent == 0 || self.cpu_quota_percent > 100 {
            return Err(PluginScanError::InvalidConfig(
                "CPU 配额百分比必须位于 1 到 100 之间".to_string(),
            ));
        }
        if self.max_open_fds < 8 || self.max_open_fds > 1_024 {
            return Err(PluginScanError::InvalidConfig(
                "最大文件描述符数量必须位于 8 到 1024 之间".to_string(),
            ));
        }
        if self.allow_network || self.allow_filesystem_write || self.allow_child_processes {
            return Err(PluginScanError::InvalidConfig(
                "ABI 探针沙箱必须禁用网络、文件系统写入和派生子进程".to_string(),
            ));
        }
        Ok(())
    }

    pub fn digest_hex(&self) -> String {
        let mut h = FnvHasher::new();
        h.write_u64(self.timeout_ms);
        h.write_u64(u64::from(self.memory_limit_mb));
        h.write_u64(u64::from(self.cpu_quota_percent));
        h.write_u64(u64::from(self.max_open_fds));
        h.write_u8(u8::from(self.strict_seccomp_mode));
        for key in &self.env_allowlist {
            h.write_str(key);
        }
        h.finish_hex()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeExecutionOutcome {
    Passed {
        abi_signature: AbiSignature,
        observed_latency_ms: u64,
        peak_memory_mb: u32,
        exported_plugin_count: u16,
    },
    TimedOut {
        elapsed_ms: u64,
    },
    Crashed {
        signal_code: i32,
        crash_reason: String,
    },
    AbiMismatch {
        expected_major: u16,
        actual_major: u16,
        detail: String,
    },
    MemoryExceeded {
        peak_memory_mb: u32,
        limit_mb: u32,
    },
    PolicyViolation {
        violation_code: String,
        detail: String,
    },
    LoadFailed {
        os_error_code: i32,
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbeVerdict {
    Verified,
    TransientFailure,
    FatalQuarantine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRecord {
    pub probe_id: String,
    pub plugin_id: String,
    pub content_hash_hex: String,
    pub attempt_index: u32,
    pub started_at_ms: u64,
    pub finished_at_ms: u64,
    pub profile_digest: String,
    pub outcome: ProbeExecutionOutcome,
    pub verdict: ProbeVerdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlacklistReason {
    RepeatedCrash,
    TimeoutExceeded,
    AbiIncompatible,
    MemoryLimitViolation,
    SandboxPolicyViolation,
    ManualBlock,
    LoadErrorExhausted,
}

impl BlacklistReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::RepeatedCrash => "连续崩溃",
            Self::TimeoutExceeded => "探针超时",
            Self::AbiIncompatible => "ABI不兼容",
            Self::MemoryLimitViolation => "超出内存上限",
            Self::SandboxPolicyViolation => "违反沙箱隔离策略",
            Self::ManualBlock => "人工封禁",
            Self::LoadErrorExhausted => "加载失败次数耗尽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlacklistScope {
    ExactBinaryHash,
    PluginIdVersion,
    PluginIdAllVersions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlacklistEntry {
    pub entry_id: String,
    pub plugin_id: String,
    pub format: PluginFormat,
    pub version_label: String,
    pub content_hash_hex: String,
    pub scope: BlacklistScope,
    pub reason: BlacklistReason,
    pub detail: String,
    pub failure_count: u32,
    pub blacklisted_at_ms: u64,
    pub cooldown_until_ms: u64,
    pub manual_override_required: bool,
    pub last_probe_id: Option<String>,
}

impl BlacklistEntry {
    pub fn matches_identity(&self, identity: &PluginBinaryIdentity) -> bool {
        if self.plugin_id != identity.plugin_id || self.format != identity.format {
            return false;
        }
        match self.scope {
            BlacklistScope::ExactBinaryHash => self.content_hash_hex == identity.content_hash_hex,
            BlacklistScope::PluginIdVersion => self.version_label == identity.version_label,
            BlacklistScope::PluginIdAllVersions => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginScanStatus {
    Unscanned,
    ProbeQueued,
    Probing,
    Verified,
    SuspendedRetryable,
    Blacklisted,
    RescanPending,
    UnbannedVerified,
}

impl PluginScanStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unscanned => "未扫描",
            Self::ProbeQueued => "探针排队中",
            Self::Probing => "子进程探测中",
            Self::Verified => "已验证",
            Self::SuspendedRetryable => "暂挂可重试",
            Self::Blacklisted => "已拉黑",
            Self::RescanPending => "等待重扫解封",
            Self::UnbannedVerified => "重扫已解封",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::Unscanned => matches!(next, Self::ProbeQueued | Self::Blacklisted),
            Self::ProbeQueued => matches!(next, Self::Probing | Self::Blacklisted),
            Self::Probing => matches!(
                next,
                Self::Verified
                    | Self::UnbannedVerified
                    | Self::SuspendedRetryable
                    | Self::Blacklisted
            ),
            Self::Verified => {
                matches!(
                    next,
                    Self::ProbeQueued | Self::RescanPending | Self::Blacklisted
                )
            }
            Self::SuspendedRetryable => matches!(next, Self::ProbeQueued | Self::Blacklisted),
            Self::Blacklisted => matches!(next, Self::RescanPending | Self::Blacklisted),
            Self::RescanPending => matches!(next, Self::Probing | Self::Blacklisted),
            Self::UnbannedVerified => {
                matches!(
                    next,
                    Self::ProbeQueued | Self::RescanPending | Self::Blacklisted
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPolicyConfig {
    pub max_consecutive_failures: u32,
    pub default_cooldown_ms: u64,
    pub max_backoff_ms: u64,
    pub max_concurrent_probes: usize,
    pub min_rescan_interval_ms: u64,
    pub auto_unban_on_hash_change: bool,
    pub max_history_per_plugin: usize,
    pub default_profile: SandboxIsolationProfile,
}

impl Default for SandboxPolicyConfig {
    fn default() -> Self {
        Self {
            max_consecutive_failures: 3,
            default_cooldown_ms: 60_000,
            max_backoff_ms: 3_600_000,
            max_concurrent_probes: 4,
            min_rescan_interval_ms: 5_000,
            auto_unban_on_hash_change: true,
            max_history_per_plugin: 16,
            default_profile: SandboxIsolationProfile::default(),
        }
    }
}

impl SandboxPolicyConfig {
    pub fn validate(&self) -> Result<(), PluginScanError> {
        if self.max_consecutive_failures == 0 || self.max_consecutive_failures > 20 {
            return Err(PluginScanError::InvalidConfig(
                "最大连续失败阈值必须位于 1 到 20 之间".to_string(),
            ));
        }
        if self.max_concurrent_probes == 0 || self.max_concurrent_probes > 64 {
            return Err(PluginScanError::InvalidConfig(
                "探针并发上限必须位于 1 到 64 之间".to_string(),
            ));
        }
        if self.default_cooldown_ms == 0 || self.max_backoff_ms < self.default_cooldown_ms {
            return Err(PluginScanError::InvalidConfig(
                "冷却时间配置无效，最大退避不得小于默认冷却时间".to_string(),
            ));
        }
        if self.max_history_per_plugin == 0 {
            return Err(PluginScanError::InvalidConfig(
                "每个插件保留的探针历史数量必须大于零".to_string(),
            ));
        }
        self.default_profile.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginScanRecord {
    pub identity: PluginBinaryIdentity,
    pub status: PluginScanStatus,
    pub consecutive_failures: u32,
    pub total_probes: u32,
    pub last_probe_at_ms: Option<u64>,
    pub last_status_change_ms: u64,
    pub active_probe: Option<ActiveProbeContext>,
    pub blacklist_entry: Option<BlacklistEntry>,
    pub was_blacklisted_before_rescan: bool,
    pub probe_history: Vec<ProbeRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveProbeContext {
    pub probe_id: String,
    pub started_at_ms: u64,
    pub profile: SandboxIsolationProfile,
    pub profile_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxScanSummary {
    pub total_plugins: usize,
    pub active_probes: usize,
    pub status_counts: BTreeMap<PluginScanStatus, usize>,
    pub blacklist_reason_counts: BTreeMap<BlacklistReason, usize>,
    pub rescan_eligible_count: usize,
    pub state_digest_hex: String,
}

#[derive(Debug, Clone)]
pub struct PluginScanSandboxManager {
    config: SandboxPolicyConfig,
    records: BTreeMap<String, PluginScanRecord>,
    seen_probe_ids: BTreeSet<String>,
    next_blacklist_seq: u64,
}

impl PluginScanSandboxManager {
    pub fn new(config: SandboxPolicyConfig) -> Result<Self, PluginScanError> {
        config.validate()?;
        Ok(Self {
            config,
            records: BTreeMap::new(),
            seen_probe_ids: BTreeSet::new(),
            next_blacklist_seq: 1,
        })
    }

    pub fn config(&self) -> &SandboxPolicyConfig {
        &self.config
    }

    pub fn get_record(&self, plugin_id: &str) -> Option<&PluginScanRecord> {
        self.records.get(plugin_id)
    }

    pub fn active_probe_count(&self) -> usize {
        self.records
            .values()
            .filter(|rec| rec.active_probe.is_some())
            .count()
    }

    pub fn register_plugin(
        &mut self,
        identity: PluginBinaryIdentity,
        now_ms: u64,
    ) -> Result<(), PluginScanError> {
        identity.validate()?;
        if self.records.contains_key(&identity.plugin_id) {
            return Err(PluginScanError::PluginAlreadyRegistered(identity.plugin_id));
        }
        let id = identity.plugin_id.clone();
        self.records.insert(
            id,
            PluginScanRecord {
                identity,
                status: PluginScanStatus::Unscanned,
                consecutive_failures: 0,
                total_probes: 0,
                last_probe_at_ms: None,
                last_status_change_ms: now_ms,
                active_probe: None,
                blacklist_entry: None,
                was_blacklisted_before_rescan: false,
                probe_history: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn queue_probe(&mut self, plugin_id: &str, now_ms: u64) -> Result<(), PluginScanError> {
        let rec = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(plugin_id.to_string()))?;
        ensure_monotonic(rec.last_status_change_ms, now_ms)?;
        if let Some(entry) = &rec.blacklist_entry
            && entry.matches_identity(&rec.identity)
        {
            return Err(PluginScanError::PluginBlockedByBlacklist(
                plugin_id.to_string(),
                entry.reason.label().to_string(),
            ));
        }
        transition_status(rec, PluginScanStatus::ProbeQueued, now_ms)?;
        Ok(())
    }

    pub fn begin_probe(
        &mut self,
        plugin_id: &str,
        probe_id: String,
        now_ms: u64,
        profile_override: Option<SandboxIsolationProfile>,
    ) -> Result<ActiveProbeContext, PluginScanError> {
        if probe_id.trim().is_empty() {
            return Err(PluginScanError::EmptyDetail("probe_id".to_string()));
        }
        if self.seen_probe_ids.contains(&probe_id) {
            return Err(PluginScanError::DuplicateProbeId(probe_id));
        }
        let active = self.active_probe_count();
        if active >= self.config.max_concurrent_probes {
            return Err(PluginScanError::ConcurrentProbeLimitReached {
                active,
                limit: self.config.max_concurrent_probes,
            });
        }
        let profile = match profile_override {
            Some(p) => {
                p.validate()?;
                p
            }
            None => self.config.default_profile.clone(),
        };
        let profile_digest = profile.digest_hex();
        let rec = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(plugin_id.to_string()))?;
        ensure_monotonic(rec.last_status_change_ms, now_ms)?;
        if rec.status == PluginScanStatus::Blacklisted {
            let reason = rec
                .blacklist_entry
                .as_ref()
                .map_or("未知原因", |e| e.reason.label());
            return Err(PluginScanError::PluginBlockedByBlacklist(
                plugin_id.to_string(),
                reason.to_string(),
            ));
        }
        if rec.status != PluginScanStatus::ProbeQueued
            && rec.status != PluginScanStatus::RescanPending
        {
            return Err(PluginScanError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: rec.status,
                to: PluginScanStatus::Probing,
            });
        }
        transition_status(rec, PluginScanStatus::Probing, now_ms)?;
        let ctx = ActiveProbeContext {
            probe_id: probe_id.clone(),
            started_at_ms: now_ms,
            profile,
            profile_digest,
        };
        rec.active_probe = Some(ctx.clone());
        rec.total_probes = rec.total_probes.saturating_add(1);
        rec.last_probe_at_ms = Some(now_ms);
        self.seen_probe_ids.insert(probe_id);
        Ok(ctx)
    }

    pub fn complete_probe(
        &mut self,
        plugin_id: &str,
        outcome: ProbeExecutionOutcome,
        finished_at_ms: u64,
    ) -> Result<ProbeRecord, PluginScanError> {
        let max_failures = self.config.max_consecutive_failures;
        let default_cooldown = self.config.default_cooldown_ms;
        let max_backoff = self.config.max_backoff_ms;
        let max_history = self.config.max_history_per_plugin;
        let next_seq = self.next_blacklist_seq;

        let rec = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(plugin_id.to_string()))?;
        let active = rec
            .active_probe
            .take()
            .ok_or_else(|| PluginScanError::ProbeNotActive(plugin_id.to_string()))?;
        if finished_at_ms < active.started_at_ms {
            rec.active_probe = Some(active);
            return Err(PluginScanError::ClockRegression {
                previous_ms: rec.last_status_change_ms,
                current_ms: finished_at_ms,
            });
        }

        let (verdict, immediate_blacklist_reason) =
            classify_outcome(&outcome, &rec.identity, &active.profile);
        let mut minted_blacklist = false;

        match verdict {
            ProbeVerdict::Verified => {
                rec.consecutive_failures = 0;
                rec.blacklist_entry = None;
                let target = if rec.was_blacklisted_before_rescan {
                    PluginScanStatus::UnbannedVerified
                } else {
                    PluginScanStatus::Verified
                };
                rec.was_blacklisted_before_rescan = false;
                transition_status(rec, target, finished_at_ms)?;
            }
            ProbeVerdict::TransientFailure => {
                rec.consecutive_failures = rec.consecutive_failures.saturating_add(1);
                if rec.consecutive_failures >= max_failures {
                    let reason = match &outcome {
                        ProbeExecutionOutcome::TimedOut { .. } => BlacklistReason::TimeoutExceeded,
                        ProbeExecutionOutcome::Crashed { .. } => BlacklistReason::RepeatedCrash,
                        _ => BlacklistReason::LoadErrorExhausted,
                    };
                    let cooldown = compute_backoff_ms(
                        default_cooldown,
                        max_backoff,
                        rec.consecutive_failures.saturating_sub(max_failures),
                    );
                    rec.blacklist_entry = Some(BlacklistEntry {
                        entry_id: format!("bl-{next_seq:06}"),
                        plugin_id: rec.identity.plugin_id.clone(),
                        format: rec.identity.format,
                        version_label: rec.identity.version_label.clone(),
                        content_hash_hex: rec.identity.content_hash_hex.clone(),
                        scope: BlacklistScope::ExactBinaryHash,
                        reason,
                        detail: format_outcome_detail(&outcome),
                        failure_count: rec.consecutive_failures,
                        blacklisted_at_ms: finished_at_ms,
                        cooldown_until_ms: finished_at_ms.saturating_add(cooldown),
                        manual_override_required: false,
                        last_probe_id: Some(active.probe_id.clone()),
                    });
                    minted_blacklist = true;
                    rec.was_blacklisted_before_rescan = false;
                    transition_status(rec, PluginScanStatus::Blacklisted, finished_at_ms)?;
                } else {
                    transition_status(rec, PluginScanStatus::SuspendedRetryable, finished_at_ms)?;
                }
            }
            ProbeVerdict::FatalQuarantine => {
                rec.consecutive_failures = rec.consecutive_failures.saturating_add(1);
                let reason =
                    immediate_blacklist_reason.unwrap_or(BlacklistReason::SandboxPolicyViolation);
                let cooldown = compute_backoff_ms(default_cooldown, max_backoff, 1);
                let manual_override_required = matches!(
                    reason,
                    BlacklistReason::SandboxPolicyViolation | BlacklistReason::ManualBlock
                );
                rec.blacklist_entry = Some(BlacklistEntry {
                    entry_id: format!("bl-{next_seq:06}"),
                    plugin_id: rec.identity.plugin_id.clone(),
                    format: rec.identity.format,
                    version_label: rec.identity.version_label.clone(),
                    content_hash_hex: rec.identity.content_hash_hex.clone(),
                    scope: BlacklistScope::ExactBinaryHash,
                    reason,
                    detail: format_outcome_detail(&outcome),
                    failure_count: rec.consecutive_failures,
                    blacklisted_at_ms: finished_at_ms,
                    cooldown_until_ms: finished_at_ms.saturating_add(cooldown),
                    manual_override_required,
                    last_probe_id: Some(active.probe_id.clone()),
                });
                minted_blacklist = true;
                rec.was_blacklisted_before_rescan = false;
                transition_status(rec, PluginScanStatus::Blacklisted, finished_at_ms)?;
            }
        }

        if minted_blacklist {
            self.next_blacklist_seq = self.next_blacklist_seq.saturating_add(1);
        }

        let probe_record = ProbeRecord {
            probe_id: active.probe_id,
            plugin_id: rec.identity.plugin_id.clone(),
            content_hash_hex: rec.identity.content_hash_hex.clone(),
            attempt_index: rec.total_probes,
            started_at_ms: active.started_at_ms,
            finished_at_ms,
            profile_digest: active.profile_digest,
            outcome,
            verdict,
        };
        rec.probe_history.push(probe_record.clone());
        if rec.probe_history.len() > max_history {
            let drain_count = rec.probe_history.len() - max_history;
            rec.probe_history.drain(0..drain_count);
        }
        Ok(probe_record)
    }

    pub fn request_rescan(
        &mut self,
        plugin_id: &str,
        now_ms: u64,
        manual_override: bool,
    ) -> Result<(), PluginScanError> {
        let min_interval = self.config.min_rescan_interval_ms;
        let rec = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(plugin_id.to_string()))?;
        ensure_monotonic(rec.last_status_change_ms, now_ms)?;
        match rec.status {
            PluginScanStatus::Blacklisted => {
                if let Some(entry) = &rec.blacklist_entry {
                    if entry.manual_override_required && !manual_override {
                        return Err(PluginScanError::ManualOverrideRequired(
                            plugin_id.to_string(),
                        ));
                    }
                    if !manual_override && now_ms < entry.cooldown_until_ms {
                        return Err(PluginScanError::CooldownNotElapsed {
                            plugin_id: plugin_id.to_string(),
                            remaining_ms: entry.cooldown_until_ms - now_ms,
                        });
                    }
                }
                rec.was_blacklisted_before_rescan = true;
                transition_status(rec, PluginScanStatus::RescanPending, now_ms)?;
                Ok(())
            }
            PluginScanStatus::Verified | PluginScanStatus::UnbannedVerified => {
                if !manual_override
                    && let Some(last_at) = rec.last_probe_at_ms
                    && now_ms.saturating_sub(last_at) < min_interval
                {
                    return Err(PluginScanError::CooldownNotElapsed {
                        plugin_id: plugin_id.to_string(),
                        remaining_ms: min_interval - now_ms.saturating_sub(last_at),
                    });
                }
                transition_status(rec, PluginScanStatus::RescanPending, now_ms)?;
                Ok(())
            }
            _ => Err(PluginScanError::InvalidStateTransition {
                plugin_id: plugin_id.to_string(),
                from: rec.status,
                to: PluginScanStatus::RescanPending,
            }),
        }
    }

    pub fn manual_blacklist(
        &mut self,
        plugin_id: &str,
        scope: BlacklistScope,
        detail: String,
        now_ms: u64,
    ) -> Result<BlacklistEntry, PluginScanError> {
        if detail.trim().is_empty() {
            return Err(PluginScanError::EmptyDetail("detail".to_string()));
        }
        let next_seq = self.next_blacklist_seq;
        let cooldown = self.config.default_cooldown_ms;
        let rec = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(plugin_id.to_string()))?;
        ensure_monotonic(rec.last_status_change_ms, now_ms)?;
        rec.active_probe = None;
        rec.was_blacklisted_before_rescan = false;
        let entry = BlacklistEntry {
            entry_id: format!("bl-{next_seq:06}"),
            plugin_id: rec.identity.plugin_id.clone(),
            format: rec.identity.format,
            version_label: rec.identity.version_label.clone(),
            content_hash_hex: rec.identity.content_hash_hex.clone(),
            scope,
            reason: BlacklistReason::ManualBlock,
            detail,
            failure_count: rec.consecutive_failures,
            blacklisted_at_ms: now_ms,
            cooldown_until_ms: now_ms.saturating_add(cooldown),
            manual_override_required: true,
            last_probe_id: None,
        };
        rec.blacklist_entry = Some(entry.clone());
        self.next_blacklist_seq = self.next_blacklist_seq.saturating_add(1);
        transition_status(rec, PluginScanStatus::Blacklisted, now_ms)?;
        Ok(entry)
    }

    pub fn update_binary_identity(
        &mut self,
        new_identity: PluginBinaryIdentity,
        now_ms: u64,
    ) -> Result<bool, PluginScanError> {
        new_identity.validate()?;
        let auto_unban = self.config.auto_unban_on_hash_change;
        let rec = self
            .records
            .get_mut(&new_identity.plugin_id)
            .ok_or_else(|| PluginScanError::PluginNotFound(new_identity.plugin_id.clone()))?;
        ensure_monotonic(rec.last_status_change_ms, now_ms)?;
        let hash_changed = rec.identity.content_hash_hex != new_identity.content_hash_hex;
        rec.identity = new_identity;

        if !hash_changed {
            return Ok(false);
        }

        if let Some(entry) = &rec.blacklist_entry {
            if entry.matches_identity(&rec.identity) {
                return Ok(false);
            }
            if auto_unban {
                rec.blacklist_entry = None;
                rec.consecutive_failures = 0;
                rec.was_blacklisted_before_rescan = true;
                transition_status(rec, PluginScanStatus::RescanPending, now_ms)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn check_blacklist_match(
        &self,
        identity: &PluginBinaryIdentity,
    ) -> Option<&BlacklistEntry> {
        let rec = self.records.get(&identity.plugin_id)?;
        let entry = rec.blacklist_entry.as_ref()?;
        if entry.matches_identity(identity) {
            Some(entry)
        } else {
            None
        }
    }

    pub fn build_summary(&self, now_ms: u64) -> SandboxScanSummary {
        let mut status_counts: BTreeMap<PluginScanStatus, usize> = BTreeMap::new();
        let mut blacklist_reason_counts: BTreeMap<BlacklistReason, usize> = BTreeMap::new();
        let mut active_probes = 0usize;
        let mut rescan_eligible_count = 0usize;

        for rec in self.records.values() {
            *status_counts.entry(rec.status).or_insert(0) += 1;
            if rec.active_probe.is_some() {
                active_probes += 1;
            }
            if let Some(entry) = &rec.blacklist_entry {
                *blacklist_reason_counts.entry(entry.reason).or_insert(0) += 1;
                if rec.status == PluginScanStatus::Blacklisted
                    && !entry.manual_override_required
                    && now_ms >= entry.cooldown_until_ms
                {
                    rescan_eligible_count += 1;
                }
            }
        }

        SandboxScanSummary {
            total_plugins: self.records.len(),
            active_probes,
            status_counts,
            blacklist_reason_counts,
            rescan_eligible_count,
            state_digest_hex: self.canonical_state_digest(),
        }
    }

    pub fn canonical_state_digest(&self) -> String {
        let mut h = FnvHasher::new();
        h.write_u64(self.next_blacklist_seq);
        for (plugin_id, rec) in &self.records {
            h.write_str(plugin_id);
            h.write_str(rec.identity.format.as_code());
            h.write_str(&rec.identity.content_hash_hex);
            h.write_str(rec.status.label());
            h.write_u64(u64::from(rec.consecutive_failures));
            h.write_u64(u64::from(rec.total_probes));
            if let Some(entry) = &rec.blacklist_entry {
                h.write_str(&entry.entry_id);
                h.write_str(entry.reason.label());
            }
        }
        h.finish_hex()
    }
}

fn classify_outcome(
    outcome: &ProbeExecutionOutcome,
    identity: &PluginBinaryIdentity,
    profile: &SandboxIsolationProfile,
) -> (ProbeVerdict, Option<BlacklistReason>) {
    match outcome {
        ProbeExecutionOutcome::Passed {
            abi_signature,
            observed_latency_ms,
            peak_memory_mb,
            exported_plugin_count,
        } => {
            if abi_signature.validate().is_err() {
                return (
                    ProbeVerdict::FatalQuarantine,
                    Some(BlacklistReason::AbiIncompatible),
                );
            }
            if abi_signature.major != identity.expected_abi_major {
                return (
                    ProbeVerdict::FatalQuarantine,
                    Some(BlacklistReason::AbiIncompatible),
                );
            }
            if *exported_plugin_count == 0 {
                return (
                    ProbeVerdict::TransientFailure,
                    Some(BlacklistReason::LoadErrorExhausted),
                );
            }
            if *observed_latency_ms > profile.timeout_ms {
                return (
                    ProbeVerdict::TransientFailure,
                    Some(BlacklistReason::TimeoutExceeded),
                );
            }
            if *peak_memory_mb > profile.memory_limit_mb {
                return (
                    ProbeVerdict::FatalQuarantine,
                    Some(BlacklistReason::MemoryLimitViolation),
                );
            }
            (ProbeVerdict::Verified, None)
        }
        ProbeExecutionOutcome::TimedOut { .. } => (
            ProbeVerdict::TransientFailure,
            Some(BlacklistReason::TimeoutExceeded),
        ),
        ProbeExecutionOutcome::Crashed { .. } => (
            ProbeVerdict::TransientFailure,
            Some(BlacklistReason::RepeatedCrash),
        ),
        ProbeExecutionOutcome::LoadFailed { .. } => (
            ProbeVerdict::TransientFailure,
            Some(BlacklistReason::LoadErrorExhausted),
        ),
        ProbeExecutionOutcome::AbiMismatch { .. } => (
            ProbeVerdict::FatalQuarantine,
            Some(BlacklistReason::AbiIncompatible),
        ),
        ProbeExecutionOutcome::MemoryExceeded { .. } => (
            ProbeVerdict::FatalQuarantine,
            Some(BlacklistReason::MemoryLimitViolation),
        ),
        ProbeExecutionOutcome::PolicyViolation { .. } => (
            ProbeVerdict::FatalQuarantine,
            Some(BlacklistReason::SandboxPolicyViolation),
        ),
    }
}

fn format_outcome_detail(outcome: &ProbeExecutionOutcome) -> String {
    match outcome {
        ProbeExecutionOutcome::Passed { .. } => "探针通过".to_string(),
        ProbeExecutionOutcome::TimedOut { elapsed_ms } => {
            format!("探针执行超时: {elapsed_ms} 毫秒")
        }
        ProbeExecutionOutcome::Crashed {
            signal_code,
            crash_reason,
        } => format!("子进程崩溃 (信号 {signal_code}): {crash_reason}"),
        ProbeExecutionOutcome::AbiMismatch {
            expected_major,
            actual_major,
            detail,
        } => format!("ABI 主版本不匹配 (期望 {expected_major}，实际 {actual_major}): {detail}"),
        ProbeExecutionOutcome::MemoryExceeded {
            peak_memory_mb,
            limit_mb,
        } => format!("峰值内存超限: {peak_memory_mb} MB / {limit_mb} MB"),
        ProbeExecutionOutcome::PolicyViolation {
            violation_code,
            detail,
        } => format!("违反沙箱策略 ({violation_code}): {detail}"),
        ProbeExecutionOutcome::LoadFailed {
            os_error_code,
            detail,
        } => format!("动态库加载失败 (系统错误 {os_error_code}): {detail}"),
    }
}

fn compute_backoff_ms(base_ms: u64, max_ms: u64, shift: u32) -> u64 {
    let clamped = shift.min(16);
    let factor = 1u64 << clamped;
    base_ms.saturating_mul(factor).min(max_ms)
}

fn transition_status(
    rec: &mut PluginScanRecord,
    next: PluginScanStatus,
    now_ms: u64,
) -> Result<(), PluginScanError> {
    if !rec.status.can_transition_to(next) {
        return Err(PluginScanError::InvalidStateTransition {
            plugin_id: rec.identity.plugin_id.clone(),
            from: rec.status,
            to: next,
        });
    }
    rec.status = next;
    rec.last_status_change_ms = now_ms;
    Ok(())
}

fn ensure_monotonic(previous_ms: u64, current_ms: u64) -> Result<(), PluginScanError> {
    if current_ms < previous_ms {
        return Err(PluginScanError::ClockRegression {
            previous_ms,
            current_ms,
        });
    }
    Ok(())
}

fn validate_hex_digest(value: &str) -> Result<(), PluginScanError> {
    if value.len() < 8 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PluginScanError::InvalidHashDigest(value.to_string()));
    }
    Ok(())
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(0x0100_0000_01b3);
    }

    fn write_u64(&mut self, value: u64) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, s: &str) {
        for b in s.as_bytes() {
            self.write_u8(*b);
        }
        self.write_u8(0xff);
    }

    fn finish_hex(self) -> String {
        format!("{:016x}", self.state)
    }
}
