use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginId(String);

impl PluginId {
    pub fn new(raw: impl Into<String>) -> Result<Self, QuarantineError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(QuarantineError::InvalidPluginId(
                "插件标识不能为空".to_string(),
            ));
        }
        if trimmed.len() > 128 {
            return Err(QuarantineError::InvalidPluginId(
                "插件标识长度超过上限 128 字符".to_string(),
            ));
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginKind {
    CoreBuiltIn,
    FirstPartyOptional,
    ThirdParty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub id: PluginId,
    pub display_name: String,
    pub vendor: String,
    pub version: String,
    pub kind: PluginKind,
    pub fingerprint: String,
    pub critical_for_audio_engine: bool,
}

impl PluginDescriptor {
    pub fn validate(&self) -> Result<(), QuarantineError> {
        if self.display_name.trim().is_empty() {
            return Err(QuarantineError::InvalidDescriptor(format!(
                "插件 {} 的显示名称不能为空",
                self.id
            )));
        }
        if self.version.trim().is_empty() {
            return Err(QuarantineError::InvalidDescriptor(format!(
                "插件 {} 的版本号不能为空",
                self.id
            )));
        }
        if self.fingerprint.trim().is_empty() {
            return Err(QuarantineError::InvalidDescriptor(format!(
                "插件 {} 的校验指纹不能为空",
                self.id
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BootPhase {
    PreInit,
    PluginScan,
    PluginLoad,
    AudioGraphInit,
    SessionRestore,
    SteadyState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BootMode {
    Normal,
    SafeMode,
    BisectRecovery,
    ManualVerification,
    MinimalCoreOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuarantineStatus {
    Active,
    Quarantined,
    PendingManualVerification,
    PermanentlyBlocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuarantineReason {
    BootCrashThresholdExceeded,
    BisectCulpritIsolated,
    RepeatedRuntimeFault,
    ManualOperatorBlock,
    FingerprintTampered,
    RecoveryVerificationFailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuarantineEntry {
    pub plugin_id: PluginId,
    pub status: QuarantineStatus,
    pub reason: QuarantineReason,
    pub crash_count: u32,
    pub failed_recovery_count: u32,
    pub last_crash_phase: BootPhase,
    pub last_crash_at_secs: u64,
    pub quarantined_at_secs: u64,
    pub quarantined_version: String,
    pub fault_signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeModePolicy {
    pub consecutive_crash_threshold: u32,
    pub crash_window_secs: u64,
    pub auto_quarantine_fault_threshold: u32,
    pub max_bisect_rounds: u32,
    pub max_failed_recoveries: u32,
    pub verification_min_uptime_secs: u64,
    pub verification_min_audio_blocks: u64,
    pub allow_first_party_optional_in_safe_mode: bool,
}

impl Default for SafeModePolicy {
    fn default() -> Self {
        Self {
            consecutive_crash_threshold: 3,
            crash_window_secs: 600,
            auto_quarantine_fault_threshold: 2,
            max_bisect_rounds: 16,
            max_failed_recoveries: 3,
            verification_min_uptime_secs: 30,
            verification_min_audio_blocks: 256,
            allow_first_party_optional_in_safe_mode: false,
        }
    }
}

impl SafeModePolicy {
    pub fn validate(&self) -> Result<(), QuarantineError> {
        if self.consecutive_crash_threshold == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "连续启动崩溃阈值必须大于 0".to_string(),
            ));
        }
        if self.crash_window_secs == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "崩溃统计时间窗口必须大于 0 秒".to_string(),
            ));
        }
        if self.auto_quarantine_fault_threshold == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "自动隔离故障阈值必须大于 0".to_string(),
            ));
        }
        if self.max_bisect_rounds == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "二分定位最大轮次必须大于 0".to_string(),
            ));
        }
        if self.max_failed_recoveries == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "人工恢复最大失败次数必须大于 0".to_string(),
            ));
        }
        if self.verification_min_uptime_secs == 0 || self.verification_min_audio_blocks == 0 {
            return Err(QuarantineError::InvalidPolicy(
                "人工恢复验证的最小运行时长与最小音频块数均必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuarantineError {
    InvalidPluginId(String),
    InvalidDescriptor(String),
    InvalidPolicy(String),
    PluginNotFound(PluginId),
    DuplicatePlugin(PluginId),
    CoreBuiltInProtected(PluginId),
    CoreWhitelistFingerprintMismatch {
        plugin_id: PluginId,
        recorded: String,
        actual: String,
    },
    BootAlreadyInProgress(u64),
    NoActiveBootAttempt,
    BisectAlreadyActive,
    NoActiveBisectSession,
    BisectCandidatesEmpty,
    VerificationAlreadyActive(PluginId),
    NoActiveVerification,
    PluginNotQuarantined(PluginId),
    PluginPermanentlyBlocked(PluginId),
    InvalidOperator(String),
    VersionUnchangedForBlockedPlugin(PluginId),
}

impl fmt::Display for QuarantineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPluginId(msg) => write!(f, "无效插件标识：{}", msg),
            Self::InvalidDescriptor(msg) => write!(f, "无效插件描述：{}", msg),
            Self::InvalidPolicy(msg) => write!(f, "无效安全模式策略：{}", msg),
            Self::PluginNotFound(id) => write!(f, "未找到已注册插件：{}", id),
            Self::DuplicatePlugin(id) => write!(f, "插件已重复注册：{}", id),
            Self::CoreBuiltInProtected(id) => {
                write!(
                    f,
                    "核心内置白名单插件受保护，禁止隔离或加入二分排查：{}",
                    id
                )
            }
            Self::CoreWhitelistFingerprintMismatch {
                plugin_id,
                recorded,
                actual,
            } => write!(
                f,
                "核心内置插件 {} 指纹校验失败：白名单记录 {}，实际加载 {}",
                plugin_id, recorded, actual
            ),
            Self::BootAlreadyInProgress(attempt_id) => {
                write!(f, "当前已有未结束的启动会话，编号 {}", attempt_id)
            }
            Self::NoActiveBootAttempt => write!(f, "当前没有进行中的启动会话"),
            Self::BisectAlreadyActive => write!(f, "已存在进行中的可疑插件二分定位会话"),
            Self::NoActiveBisectSession => write!(f, "当前没有进行中的二分定位会话"),
            Self::BisectCandidatesEmpty => write!(f, "可用于二分定位的可疑第三方插件集合为空"),
            Self::VerificationAlreadyActive(id) => {
                write!(f, "当前已有插件处于人工恢复验证中：{}", id)
            }
            Self::NoActiveVerification => write!(f, "当前没有进行中的人工恢复验证任务"),
            Self::PluginNotQuarantined(id) => {
                write!(f, "插件当前未处于隔离区，无法发起恢复验证：{}", id)
            }
            Self::PluginPermanentlyBlocked(id) => {
                write!(
                    f,
                    "插件已被永久封禁，需先升级版本后才可申请人工恢复：{}",
                    id
                )
            }
            Self::InvalidOperator(msg) => write!(f, "操作人信息无效：{}", msg),
            Self::VersionUnchangedForBlockedPlugin(id) => {
                write!(f, "永久封禁插件 {} 尚未更新版本号，拒绝解除封禁", id)
            }
        }
    }
}

impl Error for QuarantineError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootAttempt {
    pub attempt_id: u64,
    pub mode: BootMode,
    pub started_at_secs: u64,
    pub current_phase: BootPhase,
    pub loaded_plugins: BTreeSet<PluginId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootPlan {
    pub mode: BootMode,
    pub consecutive_crash_count: u32,
    pub allowed_plugins: BTreeSet<PluginId>,
    pub whitelisted_core_plugins: BTreeSet<PluginId>,
    pub skipped_quarantined_plugins: BTreeSet<PluginId>,
    pub deferred_plugins: BTreeSet<PluginId>,
    pub verification_target: Option<PluginId>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BisectRoundOutcome {
    Passed,
    Crashed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BisectRoundRecord {
    pub round_index: u32,
    pub active_batch: BTreeSet<PluginId>,
    pub deferred_batch: BTreeSet<PluginId>,
    pub outcome: BisectRoundOutcome,
    pub recorded_at_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BisectStepResult {
    ContinueNextRound {
        round_index: u32,
        next_active_batch: BTreeSet<PluginId>,
        next_deferred_batch: BTreeSet<PluginId>,
    },
    CulpritIsolated {
        culprit: PluginId,
        rounds_executed: u32,
    },
    NoReproInCandidates {
        cleared_plugins: BTreeSet<PluginId>,
        rounds_executed: u32,
    },
    BudgetExhausted {
        remaining_suspects: BTreeSet<PluginId>,
        rounds_executed: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BisectSession {
    pub session_id: u64,
    pub started_at_secs: u64,
    pub max_rounds: u32,
    pub rounds_executed: u32,
    pub candidates: BTreeSet<PluginId>,
    pub active_batch: BTreeSet<PluginId>,
    pub deferred_batch: BTreeSet<PluginId>,
    pub cleared_plugins: BTreeSet<PluginId>,
    pub history: Vec<BisectRoundRecord>,
}

impl BisectSession {
    fn split_candidates(
        candidates: &BTreeSet<PluginId>,
    ) -> (BTreeSet<PluginId>, BTreeSet<PluginId>) {
        let total = candidates.len();
        let active_len = if total <= 1 { total } else { total.div_ceil(2) };
        let mut active = BTreeSet::new();
        let mut deferred = BTreeSet::new();
        for (idx, plugin_id) in candidates.iter().enumerate() {
            if idx < active_len {
                active.insert(plugin_id.clone());
            } else {
                deferred.insert(plugin_id.clone());
            }
        }
        (active, deferred)
    }

    fn new(
        session_id: u64,
        started_at_secs: u64,
        max_rounds: u32,
        candidates: BTreeSet<PluginId>,
    ) -> Self {
        let (active_batch, deferred_batch) = Self::split_candidates(&candidates);
        Self {
            session_id,
            started_at_secs,
            max_rounds,
            rounds_executed: 0,
            candidates,
            active_batch,
            deferred_batch,
            cleared_plugins: BTreeSet::new(),
            history: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryVerificationTicket {
    pub ticket_id: u64,
    pub plugin_id: PluginId,
    pub operator_id: String,
    pub requested_at_secs: u64,
    pub candidate_version: String,
    pub min_uptime_secs: u64,
    pub min_audio_blocks: u64,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationProbeReport {
    pub uptime_secs: u64,
    pub audio_blocks_processed: u64,
    pub fault_count: u32,
    pub crashed: bool,
    pub fault_signature: Option<String>,
    pub reported_at_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryVerificationOutcome {
    RestoredToActive {
        ticket_id: u64,
        plugin_id: PluginId,
    },
    ReQuarantined {
        ticket_id: u64,
        plugin_id: PluginId,
        permanently_blocked: bool,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub timestamp_secs: u64,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrchestratorSnapshot {
    pub consecutive_boot_crashes: u32,
    pub safe_mode_active: bool,
    pub total_registered_plugins: usize,
    pub whitelisted_core_count: usize,
    pub quarantined_count: usize,
    pub permanently_blocked_count: usize,
    pub bisect_active: bool,
    pub verification_active: bool,
    pub audit_event_count: usize,
}

#[derive(Clone, Debug)]
pub struct BootOrchestrator {
    policy: SafeModePolicy,
    plugins: BTreeMap<PluginId, PluginDescriptor>,
    core_whitelist: BTreeMap<PluginId, String>,
    quarantine_table: BTreeMap<PluginId, QuarantineEntry>,
    plugin_fault_counts: BTreeMap<PluginId, u32>,
    consecutive_boot_crashes: u32,
    last_boot_crash_at_secs: Option<u64>,
    safe_mode_latched: bool,
    active_boot: Option<BootAttempt>,
    next_attempt_id: u64,
    active_bisect: Option<BisectSession>,
    next_bisect_session_id: u64,
    active_verification: Option<RecoveryVerificationTicket>,
    next_ticket_id: u64,
    audit_log: Vec<AuditEvent>,
}

impl BootOrchestrator {
    pub fn new(policy: SafeModePolicy) -> Result<Self, QuarantineError> {
        policy.validate()?;
        Ok(Self {
            policy,
            plugins: BTreeMap::new(),
            core_whitelist: BTreeMap::new(),
            quarantine_table: BTreeMap::new(),
            plugin_fault_counts: BTreeMap::new(),
            consecutive_boot_crashes: 0,
            last_boot_crash_at_secs: None,
            safe_mode_latched: false,
            active_boot: None,
            next_attempt_id: 1,
            active_bisect: None,
            next_bisect_session_id: 1,
            active_verification: None,
            next_ticket_id: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &SafeModePolicy {
        &self.policy
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn active_boot(&self) -> Option<&BootAttempt> {
        self.active_boot.as_ref()
    }

    pub fn active_bisect(&self) -> Option<&BisectSession> {
        self.active_bisect.as_ref()
    }

    pub fn active_verification(&self) -> Option<&RecoveryVerificationTicket> {
        self.active_verification.as_ref()
    }

    pub fn quarantine_entry(&self, plugin_id: &PluginId) -> Option<&QuarantineEntry> {
        self.quarantine_table.get(plugin_id)
    }

    pub fn quarantine_entries(&self) -> &BTreeMap<PluginId, QuarantineEntry> {
        &self.quarantine_table
    }

    pub fn snapshot(&self) -> OrchestratorSnapshot {
        let mut quarantined_count = 0usize;
        let mut permanently_blocked_count = 0usize;
        for entry in self.quarantine_table.values() {
            match entry.status {
                QuarantineStatus::Quarantined | QuarantineStatus::PendingManualVerification => {
                    quarantined_count += 1;
                }
                QuarantineStatus::PermanentlyBlocked => {
                    permanently_blocked_count += 1;
                }
                QuarantineStatus::Active => {}
            }
        }
        OrchestratorSnapshot {
            consecutive_boot_crashes: self.consecutive_boot_crashes,
            safe_mode_active: self.safe_mode_latched,
            total_registered_plugins: self.plugins.len(),
            whitelisted_core_count: self.core_whitelist.len(),
            quarantined_count,
            permanently_blocked_count,
            bisect_active: self.active_bisect.is_some(),
            verification_active: self.active_verification.is_some(),
            audit_event_count: self.audit_log.len(),
        }
    }

    pub fn register_core_whitelist_entry(
        &mut self,
        plugin_id: PluginId,
        trusted_fingerprint: impl Into<String>,
        now_secs: u64,
    ) -> Result<(), QuarantineError> {
        let fp = trusted_fingerprint.into().trim().to_string();
        if fp.is_empty() {
            return Err(QuarantineError::InvalidDescriptor(format!(
                "核心内置白名单插件 {} 的可信指纹不能为空",
                plugin_id
            )));
        }
        self.core_whitelist.insert(plugin_id.clone(), fp);
        self.push_audit(now_secs, format!("已登记核心内置白名单插件 {}", plugin_id));
        Ok(())
    }

    pub fn register_plugin(
        &mut self,
        descriptor: PluginDescriptor,
        now_secs: u64,
    ) -> Result<(), QuarantineError> {
        descriptor.validate()?;
        if self.plugins.contains_key(&descriptor.id) {
            return Err(QuarantineError::DuplicatePlugin(descriptor.id));
        }
        if descriptor.kind == PluginKind::CoreBuiltIn
            && let Some(recorded_fp) = self.core_whitelist.get(&descriptor.id)
            && recorded_fp != &descriptor.fingerprint
        {
            return Err(QuarantineError::CoreWhitelistFingerprintMismatch {
                plugin_id: descriptor.id,
                recorded: recorded_fp.clone(),
                actual: descriptor.fingerprint,
            });
        }
        let plugin_id = descriptor.id.clone();
        self.plugins.insert(plugin_id.clone(), descriptor);
        self.push_audit(now_secs, format!("已注册插件 {}", plugin_id));
        Ok(())
    }

    pub fn update_plugin_version(
        &mut self,
        plugin_id: &PluginId,
        new_version: impl Into<String>,
        new_fingerprint: impl Into<String>,
        now_secs: u64,
    ) -> Result<(), QuarantineError> {
        let version = new_version.into().trim().to_string();
        let fingerprint = new_fingerprint.into().trim().to_string();
        if version.is_empty() || fingerprint.is_empty() {
            return Err(QuarantineError::InvalidDescriptor(format!(
                "插件 {} 更新后的版本号与校验指纹均不能为空",
                plugin_id
            )));
        }
        let Some(desc) = self.plugins.get_mut(plugin_id) else {
            return Err(QuarantineError::PluginNotFound(plugin_id.clone()));
        };
        if desc.kind == PluginKind::CoreBuiltIn
            && let Some(recorded_fp) = self.core_whitelist.get(plugin_id)
            && recorded_fp != &fingerprint
        {
            return Err(QuarantineError::CoreWhitelistFingerprintMismatch {
                plugin_id: plugin_id.clone(),
                recorded: recorded_fp.clone(),
                actual: fingerprint,
            });
        }
        desc.version = version.clone();
        desc.fingerprint = fingerprint;
        self.push_audit(
            now_secs,
            format!("已更新插件 {} 版本至 {}", plugin_id, version),
        );
        Ok(())
    }

    pub fn is_verified_core_whitelisted(&self, plugin_id: &PluginId) -> bool {
        let Some(desc) = self.plugins.get(plugin_id) else {
            return false;
        };
        if desc.kind != PluginKind::CoreBuiltIn {
            return false;
        }
        match self.core_whitelist.get(plugin_id) {
            Some(trusted_fp) => trusted_fp == &desc.fingerprint,
            None => false,
        }
    }

    pub fn plan_next_boot(
        &self,
        now_secs: u64,
        force_safe_mode: bool,
    ) -> Result<BootPlan, QuarantineError> {
        let mut diagnostics = Vec::new();
        let mut whitelisted_core_plugins = BTreeSet::new();
        let mut skipped_quarantined_plugins = BTreeSet::new();
        let mut allowed_plugins = BTreeSet::new();
        let mut deferred_plugins = BTreeSet::new();

        for (plugin_id, desc) in &self.plugins {
            if desc.kind == PluginKind::CoreBuiltIn {
                if self.is_verified_core_whitelisted(plugin_id) {
                    whitelisted_core_plugins.insert(plugin_id.clone());
                    allowed_plugins.insert(plugin_id.clone());
                } else {
                    deferred_plugins.insert(plugin_id.clone());
                    diagnostics.push(format!(
                        "核心插件 {} 未通过白名单指纹校验，已拒绝放行",
                        plugin_id
                    ));
                }
            }
        }

        let effective_crashes = self.effective_consecutive_crashes(now_secs);
        let threshold_triggered =
            self.safe_mode_latched || effective_crashes >= self.policy.consecutive_crash_threshold;

        let mode = if force_safe_mode {
            diagnostics.push("用户或启动参数强制要求进入安全模式".to_string());
            BootMode::SafeMode
        } else if let Some(ticket) = &self.active_verification {
            diagnostics.push(format!(
                "当前处于人工恢复验证模式，仅放行核心白名单与待验证插件 {}",
                ticket.plugin_id
            ));
            BootMode::ManualVerification
        } else if let Some(session) = &self.active_bisect {
            diagnostics.push(format!(
                "当前处于可疑插件二分定位模式，第 {} 轮待测批次数 {}",
                session.rounds_executed + 1,
                session.active_batch.len()
            ));
            BootMode::BisectRecovery
        } else if threshold_triggered {
            diagnostics.push(format!(
                "连续启动崩溃计数达到 {}（阈值 {}），已自动降级至安全模式",
                effective_crashes, self.policy.consecutive_crash_threshold
            ));
            BootMode::SafeMode
        } else {
            BootMode::Normal
        };

        let verification_target = self
            .active_verification
            .as_ref()
            .map(|t| t.plugin_id.clone());

        for (plugin_id, desc) in &self.plugins {
            if desc.kind == PluginKind::CoreBuiltIn {
                continue;
            }
            let status = match self.quarantine_table.get(plugin_id) {
                Some(entry) => entry.status,
                None => QuarantineStatus::Active,
            };

            match status {
                QuarantineStatus::Quarantined | QuarantineStatus::PermanentlyBlocked => {
                    skipped_quarantined_plugins.insert(plugin_id.clone());
                    continue;
                }
                QuarantineStatus::PendingManualVerification => {
                    if mode == BootMode::ManualVerification
                        && verification_target.as_ref() == Some(plugin_id)
                    {
                        allowed_plugins.insert(plugin_id.clone());
                    } else {
                        skipped_quarantined_plugins.insert(plugin_id.clone());
                    }
                    continue;
                }
                QuarantineStatus::Active => {}
            }

            match mode {
                BootMode::Normal => {
                    allowed_plugins.insert(plugin_id.clone());
                }
                BootMode::SafeMode => {
                    if desc.kind == PluginKind::FirstPartyOptional
                        && self.policy.allow_first_party_optional_in_safe_mode
                    {
                        allowed_plugins.insert(plugin_id.clone());
                    } else {
                        deferred_plugins.insert(plugin_id.clone());
                    }
                }
                BootMode::MinimalCoreOnly => {
                    deferred_plugins.insert(plugin_id.clone());
                }
                BootMode::ManualVerification => {
                    deferred_plugins.insert(plugin_id.clone());
                }
                BootMode::BisectRecovery => {
                    if let Some(session) = &self.active_bisect {
                        if session.active_batch.contains(plugin_id) {
                            allowed_plugins.insert(plugin_id.clone());
                        } else {
                            deferred_plugins.insert(plugin_id.clone());
                        }
                    } else {
                        deferred_plugins.insert(plugin_id.clone());
                    }
                }
            }
        }

        Ok(BootPlan {
            mode,
            consecutive_crash_count: effective_crashes,
            allowed_plugins,
            whitelisted_core_plugins,
            skipped_quarantined_plugins,
            deferred_plugins,
            verification_target,
            diagnostics,
        })
    }

    pub fn begin_boot(
        &mut self,
        now_secs: u64,
        force_safe_mode: bool,
    ) -> Result<BootPlan, QuarantineError> {
        if let Some(existing) = &self.active_boot {
            return Err(QuarantineError::BootAlreadyInProgress(existing.attempt_id));
        }
        let plan = self.plan_next_boot(now_secs, force_safe_mode)?;
        let attempt_id = self.next_attempt_id;
        self.next_attempt_id += 1;
        self.active_boot = Some(BootAttempt {
            attempt_id,
            mode: plan.mode,
            started_at_secs: now_secs,
            current_phase: BootPhase::PreInit,
            loaded_plugins: plan.allowed_plugins.clone(),
        });
        self.push_audit(
            now_secs,
            format!(
                "启动会话 {} 开始，模式 {:?}，放行插件 {} 个",
                attempt_id,
                plan.mode,
                plan.allowed_plugins.len()
            ),
        );
        Ok(plan)
    }

    pub fn advance_boot_phase(&mut self, phase: BootPhase) -> Result<(), QuarantineError> {
        let Some(attempt) = self.active_boot.as_mut() else {
            return Err(QuarantineError::NoActiveBootAttempt);
        };
        attempt.current_phase = phase;
        Ok(())
    }

    pub fn mark_boot_succeeded(&mut self, now_secs: u64) -> Result<BootMode, QuarantineError> {
        let Some(attempt) = self.active_boot.take() else {
            return Err(QuarantineError::NoActiveBootAttempt);
        };
        if attempt.mode == BootMode::Normal {
            self.consecutive_boot_crashes = 0;
            self.last_boot_crash_at_secs = None;
            self.safe_mode_latched = false;
        }
        self.push_audit(
            now_secs,
            format!(
                "启动会话 {} 成功进入稳态，模式 {:?}",
                attempt.attempt_id, attempt.mode
            ),
        );
        Ok(attempt.mode)
    }

    pub fn record_boot_crash(
        &mut self,
        now_secs: u64,
        suspected_plugin: Option<&PluginId>,
        fault_signature: impl Into<String>,
    ) -> Result<bool, QuarantineError> {
        let Some(attempt) = self.active_boot.take() else {
            return Err(QuarantineError::NoActiveBootAttempt);
        };
        let sig = fault_signature.into();
        let within_window = match self.last_boot_crash_at_secs {
            Some(prev) => now_secs.saturating_sub(prev) <= self.policy.crash_window_secs,
            None => true,
        };
        if within_window {
            self.consecutive_boot_crashes = self.consecutive_boot_crashes.saturating_add(1);
        } else {
            self.consecutive_boot_crashes = 1;
        }
        self.last_boot_crash_at_secs = Some(now_secs);

        if self.consecutive_boot_crashes >= self.policy.consecutive_crash_threshold {
            self.safe_mode_latched = true;
        }

        if let Some(plugin_id) = suspected_plugin
            && self.plugins.contains_key(plugin_id)
            && !self.is_verified_core_whitelisted(plugin_id)
        {
            let count_entry = self
                .plugin_fault_counts
                .entry(plugin_id.clone())
                .or_insert(0);
            *count_entry = count_entry.saturating_add(1);
            let total_faults = *count_entry;
            if total_faults >= self.policy.auto_quarantine_fault_threshold {
                self.insert_quarantine_internal(
                    plugin_id,
                    QuarantineReason::BootCrashThresholdExceeded,
                    attempt.current_phase,
                    now_secs,
                    sig.clone(),
                )?;
            }
        }

        self.push_audit(
            now_secs,
            format!(
                "启动会话 {} 在阶段 {:?} 崩溃，连续崩溃计数 {}，安全模式触发状态 {}",
                attempt.attempt_id,
                attempt.current_phase,
                self.consecutive_boot_crashes,
                self.safe_mode_latched
            ),
        );
        Ok(self.safe_mode_latched)
    }

    pub fn clear_safe_mode_latch(&mut self, now_secs: u64) {
        self.safe_mode_latched = false;
        self.consecutive_boot_crashes = 0;
        self.last_boot_crash_at_secs = None;
        self.push_audit(
            now_secs,
            "已重置安全模式锁定状态与连续启动崩溃计数".to_string(),
        );
    }

    pub fn quarantine_plugin(
        &mut self,
        plugin_id: &PluginId,
        reason: QuarantineReason,
        phase: BootPhase,
        now_secs: u64,
        fault_signature: impl Into<String>,
    ) -> Result<(), QuarantineError> {
        if !self.plugins.contains_key(plugin_id) {
            return Err(QuarantineError::PluginNotFound(plugin_id.clone()));
        }
        if self.is_verified_core_whitelisted(plugin_id) {
            return Err(QuarantineError::CoreBuiltInProtected(plugin_id.clone()));
        }
        self.insert_quarantine_internal(plugin_id, reason, phase, now_secs, fault_signature.into())
    }

    pub fn start_bisect_session(
        &mut self,
        now_secs: u64,
        explicit_candidates: Option<BTreeSet<PluginId>>,
    ) -> Result<BisectSession, QuarantineError> {
        if self.active_bisect.is_some() {
            return Err(QuarantineError::BisectAlreadyActive);
        }
        if let Some(ticket) = &self.active_verification {
            return Err(QuarantineError::VerificationAlreadyActive(
                ticket.plugin_id.clone(),
            ));
        }

        let mut candidates = BTreeSet::new();
        match explicit_candidates {
            Some(requested) => {
                for plugin_id in requested {
                    if !self.plugins.contains_key(&plugin_id) {
                        return Err(QuarantineError::PluginNotFound(plugin_id));
                    }
                    if self.is_verified_core_whitelisted(&plugin_id) {
                        return Err(QuarantineError::CoreBuiltInProtected(plugin_id));
                    }
                    if !self.is_quarantined_or_blocked(&plugin_id) {
                        candidates.insert(plugin_id);
                    }
                }
            }
            None => {
                for (plugin_id, desc) in &self.plugins {
                    if desc.kind == PluginKind::ThirdParty
                        && !self.is_quarantined_or_blocked(plugin_id)
                    {
                        candidates.insert(plugin_id.clone());
                    }
                }
            }
        }

        if candidates.is_empty() {
            return Err(QuarantineError::BisectCandidatesEmpty);
        }

        let session_id = self.next_bisect_session_id;
        self.next_bisect_session_id += 1;
        let session = BisectSession::new(
            session_id,
            now_secs,
            self.policy.max_bisect_rounds,
            candidates,
        );
        self.active_bisect = Some(session.clone());
        self.push_audit(
            now_secs,
            format!(
                "启动可疑插件二分定位会话 {}，候选插件 {} 个",
                session_id,
                session.candidates.len()
            ),
        );
        Ok(session)
    }

    pub fn record_bisect_round(
        &mut self,
        outcome: BisectRoundOutcome,
        now_secs: u64,
        fault_signature: impl Into<String>,
    ) -> Result<BisectStepResult, QuarantineError> {
        let Some(mut session) = self.active_bisect.take() else {
            return Err(QuarantineError::NoActiveBisectSession);
        };
        let sig = fault_signature.into();
        session.rounds_executed = session.rounds_executed.saturating_add(1);
        let round_index = session.rounds_executed;
        session.history.push(BisectRoundRecord {
            round_index,
            active_batch: session.active_batch.clone(),
            deferred_batch: session.deferred_batch.clone(),
            outcome,
            recorded_at_secs: now_secs,
        });

        let next_candidates = match outcome {
            BisectRoundOutcome::Crashed => session.active_batch.clone(),
            BisectRoundOutcome::Passed => {
                for cleared in &session.active_batch {
                    session.cleared_plugins.insert(cleared.clone());
                }
                session.deferred_batch.clone()
            }
        };

        if outcome == BisectRoundOutcome::Crashed && next_candidates.len() == 1 {
            if let Some(culprit) = next_candidates.iter().next().cloned() {
                self.insert_quarantine_internal(
                    &culprit,
                    QuarantineReason::BisectCulpritIsolated,
                    BootPhase::PluginLoad,
                    now_secs,
                    if sig.trim().is_empty() {
                        "二分定位确认故障插件".to_string()
                    } else {
                        sig
                    },
                )?;
                self.push_audit(
                    now_secs,
                    format!(
                        "二分定位会话 {} 在第 {} 轮精准定位并隔离可疑插件 {}",
                        session.session_id, round_index, culprit
                    ),
                );
                return Ok(BisectStepResult::CulpritIsolated {
                    culprit,
                    rounds_executed: round_index,
                });
            }
        }

        if next_candidates.is_empty() {
            let cleared = session.cleared_plugins.clone();
            self.push_audit(
                now_secs,
                format!(
                    "二分定位会话 {} 在第 {} 轮结束，候选插件均未复现崩溃",
                    session.session_id, round_index
                ),
            );
            return Ok(BisectStepResult::NoReproInCandidates {
                cleared_plugins: cleared,
                rounds_executed: round_index,
            });
        }

        if session.rounds_executed >= session.max_rounds {
            self.push_audit(
                now_secs,
                format!(
                    "二分定位会话 {} 达到最大轮次上限 {}，剩余嫌疑插件 {} 个",
                    session.session_id,
                    session.max_rounds,
                    next_candidates.len()
                ),
            );
            return Ok(BisectStepResult::BudgetExhausted {
                remaining_suspects: next_candidates,
                rounds_executed: round_index,
            });
        }

        let (next_active, next_deferred) = BisectSession::split_candidates(&next_candidates);
        session.candidates = next_candidates;
        session.active_batch = next_active.clone();
        session.deferred_batch = next_deferred.clone();
        self.active_bisect = Some(session);

        Ok(BisectStepResult::ContinueNextRound {
            round_index,
            next_active_batch: next_active,
            next_deferred_batch: next_deferred,
        })
    }

    pub fn cancel_bisect_session(&mut self, now_secs: u64) -> Result<(), QuarantineError> {
        let Some(session) = self.active_bisect.take() else {
            return Err(QuarantineError::NoActiveBisectSession);
        };
        self.push_audit(
            now_secs,
            format!("已人工中止二分定位会话 {}", session.session_id),
        );
        Ok(())
    }

    pub fn request_manual_recovery_verification(
        &mut self,
        plugin_id: &PluginId,
        operator_id: impl Into<String>,
        note: impl Into<String>,
        now_secs: u64,
    ) -> Result<RecoveryVerificationTicket, QuarantineError> {
        let operator = operator_id.into().trim().to_string();
        if operator.is_empty() {
            return Err(QuarantineError::InvalidOperator(
                "人工恢复操作人标识不能为空".to_string(),
            ));
        }
        if let Some(existing) = &self.active_verification {
            return Err(QuarantineError::VerificationAlreadyActive(
                existing.plugin_id.clone(),
            ));
        }
        if self.active_bisect.is_some() {
            return Err(QuarantineError::BisectAlreadyActive);
        }
        let Some(desc) = self.plugins.get(plugin_id) else {
            return Err(QuarantineError::PluginNotFound(plugin_id.clone()));
        };
        let current_version = desc.version.clone();
        let Some(entry) = self.quarantine_table.get_mut(plugin_id) else {
            return Err(QuarantineError::PluginNotQuarantined(plugin_id.clone()));
        };

        match entry.status {
            QuarantineStatus::Active => {
                return Err(QuarantineError::PluginNotQuarantined(plugin_id.clone()));
            }
            QuarantineStatus::PendingManualVerification => {
                return Err(QuarantineError::VerificationAlreadyActive(
                    plugin_id.clone(),
                ));
            }
            QuarantineStatus::PermanentlyBlocked => {
                if current_version == entry.quarantined_version {
                    return Err(QuarantineError::VersionUnchangedForBlockedPlugin(
                        plugin_id.clone(),
                    ));
                }
            }
            QuarantineStatus::Quarantined => {}
        }

        entry.status = QuarantineStatus::PendingManualVerification;
        let ticket_id = self.next_ticket_id;
        self.next_ticket_id += 1;
        let ticket = RecoveryVerificationTicket {
            ticket_id,
            plugin_id: plugin_id.clone(),
            operator_id: operator.clone(),
            requested_at_secs: now_secs,
            candidate_version: current_version,
            min_uptime_secs: self.policy.verification_min_uptime_secs,
            min_audio_blocks: self.policy.verification_min_audio_blocks,
            note: note.into(),
        };
        self.active_verification = Some(ticket.clone());
        self.push_audit(
            now_secs,
            format!(
                "操作人 {} 发起插件 {} 人工恢复验证单 {}",
                operator, plugin_id, ticket_id
            ),
        );
        Ok(ticket)
    }

    pub fn submit_recovery_verification_report(
        &mut self,
        report: VerificationProbeReport,
    ) -> Result<RecoveryVerificationOutcome, QuarantineError> {
        let Some(ticket) = self.active_verification.take() else {
            return Err(QuarantineError::NoActiveVerification);
        };
        let passed = !report.crashed
            && report.fault_count == 0
            && report.uptime_secs >= ticket.min_uptime_secs
            && report.audio_blocks_processed >= ticket.min_audio_blocks;

        if passed {
            self.quarantine_table.remove(&ticket.plugin_id);
            self.plugin_fault_counts.remove(&ticket.plugin_id);
            self.push_audit(
                report.reported_at_secs,
                format!(
                    "验证单 {} 通过：插件 {} 已移出隔离区恢复启用",
                    ticket.ticket_id, ticket.plugin_id
                ),
            );
            return Ok(RecoveryVerificationOutcome::RestoredToActive {
                ticket_id: ticket.ticket_id,
                plugin_id: ticket.plugin_id,
            });
        }

        let failure_reason = if report.crashed {
            "隔离试运行期间发生崩溃".to_string()
        } else if report.fault_count > 0 {
            format!("隔离试运行期间检测到 {} 次异常故障", report.fault_count)
        } else if report.uptime_secs < ticket.min_uptime_secs {
            format!(
                "试运行时长 {} 秒不足最低要求 {} 秒",
                report.uptime_secs, ticket.min_uptime_secs
            )
        } else {
            format!(
                "已处理音频块 {} 不足最低要求 {}",
                report.audio_blocks_processed, ticket.min_audio_blocks
            )
        };

        let mut permanently_blocked = false;
        if let Some(entry) = self.quarantine_table.get_mut(&ticket.plugin_id) {
            entry.failed_recovery_count = entry.failed_recovery_count.saturating_add(1);
            entry.reason = QuarantineReason::RecoveryVerificationFailed;
            entry.last_crash_at_secs = report.reported_at_secs;
            entry.quarantined_version = ticket.candidate_version.clone();
            if let Some(sig) = report.fault_signature {
                entry.fault_signature = sig;
            }
            if entry.failed_recovery_count >= self.policy.max_failed_recoveries {
                entry.status = QuarantineStatus::PermanentlyBlocked;
                permanently_blocked = true;
            } else {
                entry.status = QuarantineStatus::Quarantined;
            }
        }

        self.push_audit(
            report.reported_at_secs,
            format!(
                "验证单 {} 未通过：插件 {} 重新回退隔离（{}，永久封禁={}）",
                ticket.ticket_id, ticket.plugin_id, failure_reason, permanently_blocked
            ),
        );

        Ok(RecoveryVerificationOutcome::ReQuarantined {
            ticket_id: ticket.ticket_id,
            plugin_id: ticket.plugin_id,
            permanently_blocked,
            reason: failure_reason,
        })
    }

    pub fn cancel_manual_recovery_verification(
        &mut self,
        now_secs: u64,
    ) -> Result<PluginId, QuarantineError> {
        let Some(ticket) = self.active_verification.take() else {
            return Err(QuarantineError::NoActiveVerification);
        };
        if let Some(entry) = self.quarantine_table.get_mut(&ticket.plugin_id) {
            if entry.failed_recovery_count >= self.policy.max_failed_recoveries {
                entry.status = QuarantineStatus::PermanentlyBlocked;
            } else {
                entry.status = QuarantineStatus::Quarantined;
            }
        }
        self.push_audit(
            now_secs,
            format!(
                "已取消验证单 {}，插件 {} 保持隔离状态",
                ticket.ticket_id, ticket.plugin_id
            ),
        );
        Ok(ticket.plugin_id)
    }

    fn effective_consecutive_crashes(&self, now_secs: u64) -> u32 {
        match self.last_boot_crash_at_secs {
            Some(prev) if now_secs.saturating_sub(prev) > self.policy.crash_window_secs => 0,
            _ => self.consecutive_boot_crashes,
        }
    }

    fn is_quarantined_or_blocked(&self, plugin_id: &PluginId) -> bool {
        matches!(
            self.quarantine_table.get(plugin_id).map(|e| e.status),
            Some(
                QuarantineStatus::Quarantined
                    | QuarantineStatus::PendingManualVerification
                    | QuarantineStatus::PermanentlyBlocked
            )
        )
    }

    fn insert_quarantine_internal(
        &mut self,
        plugin_id: &PluginId,
        reason: QuarantineReason,
        phase: BootPhase,
        now_secs: u64,
        fault_signature: String,
    ) -> Result<(), QuarantineError> {
        let version = match self.plugins.get(plugin_id) {
            Some(desc) => desc.version.clone(),
            None => return Err(QuarantineError::PluginNotFound(plugin_id.clone())),
        };
        let entry = self
            .quarantine_table
            .entry(plugin_id.clone())
            .or_insert_with(|| QuarantineEntry {
                plugin_id: plugin_id.clone(),
                status: QuarantineStatus::Quarantined,
                reason: reason.clone(),
                crash_count: 0,
                failed_recovery_count: 0,
                last_crash_phase: phase,
                last_crash_at_secs: now_secs,
                quarantined_at_secs: now_secs,
                quarantined_version: version.clone(),
                fault_signature: fault_signature.clone(),
            });
        entry.crash_count = entry.crash_count.saturating_add(1);
        entry.reason = reason;
        entry.last_crash_phase = phase;
        entry.last_crash_at_secs = now_secs;
        entry.quarantined_version = version;
        entry.fault_signature = fault_signature;
        if entry.status != QuarantineStatus::PermanentlyBlocked {
            entry.status = QuarantineStatus::Quarantined;
        }
        let crash_count = entry.crash_count;
        self.push_audit(
            now_secs,
            format!(
                "插件 {} 已移入隔离区，累计崩溃 {} 次",
                plugin_id, crash_count
            ),
        );
        Ok(())
    }

    fn push_audit(&mut self, timestamp_secs: u64, summary: String) {
        let seq = (self.audit_log.len() as u64) + 1;
        self.audit_log.push(AuditEvent {
            seq,
            timestamp_secs,
            summary,
        });
    }
}

#[cfg(test)]
mod tests;
