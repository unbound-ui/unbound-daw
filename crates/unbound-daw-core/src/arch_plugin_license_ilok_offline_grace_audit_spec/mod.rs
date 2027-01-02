use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LicenseBackend {
    IlokCloud,
    IlokMachine,
    IlokUsbDongle,
    VendorKeyfile,
    OfflineChallengeResponse,
}

impl LicenseBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IlokCloud => "ilok_cloud",
            Self::IlokMachine => "ilok_machine",
            Self::IlokUsbDongle => "ilok_usb_dongle",
            Self::VendorKeyfile => "vendor_keyfile",
            Self::OfflineChallengeResponse => "offline_challenge_response",
        }
    }

    pub fn requires_dongle(self) -> bool {
        matches!(self, Self::IlokUsbDongle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OfflineGraceState {
    VerifiedOnline,
    InGracePeriod,
    GraceExpiringSoon,
    GraceExpired,
    ClockRollbackSuspected,
    Revoked,
}

impl OfflineGraceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedOnline => "verified_online",
            Self::InGracePeriod => "in_grace_period",
            Self::GraceExpiringSoon => "grace_expiring_soon",
            Self::GraceExpired => "grace_expired",
            Self::ClockRollbackSuspected => "clock_rollback_suspected",
            Self::Revoked => "revoked",
        }
    }

    pub fn allows_load(self) -> bool {
        matches!(
            self,
            Self::VerifiedOnline | Self::InGracePeriod | Self::GraceExpiringSoon
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Critical => "CRIT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditEventKind {
    PluginRegistered,
    HeartbeatSucceeded,
    GraceWindowEntered,
    GraceWarningEmitted,
    GraceExpiredBlocked,
    ClockRollbackDetected,
    EmergencyExtensionGranted,
    DongleStateChanged,
    OfflineBounceRecorded,
    LicenseRevoked,
}

impl AuditEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PluginRegistered => "plugin_registered",
            Self::HeartbeatSucceeded => "heartbeat_succeeded",
            Self::GraceWindowEntered => "grace_window_entered",
            Self::GraceWarningEmitted => "grace_warning_emitted",
            Self::GraceExpiredBlocked => "grace_expired_blocked",
            Self::ClockRollbackDetected => "clock_rollback_detected",
            Self::EmergencyExtensionGranted => "emergency_extension_granted",
            Self::DongleStateChanged => "dongle_state_changed",
            Self::OfflineBounceRecorded => "offline_bounce_recorded",
            Self::LicenseRevoked => "license_revoked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginLicenseError {
    EmptyPluginId,
    EmptyVendorId,
    EmptySeatId,
    InvalidGracePolicy(String),
    DuplicatePlugin(String),
    LicenseNotFound(String),
    ClockRollback {
        plugin_id: String,
        last_seen_epoch_s: u64,
        observed_epoch_s: u64,
    },
    GraceExpired {
        plugin_id: String,
        overdue_seconds: u64,
    },
    EmergencyExtensionDenied(String),
    LicenseRevoked(String),
    AuditLimitReached(usize),
    AuditIntegrityMismatch {
        sequence: u64,
    },
}

impl fmt::Display for PluginLicenseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyVendorId => write!(f, "厂商标识不能为空"),
            Self::EmptySeatId => write!(f, "授权席位标识不能为空"),
            Self::InvalidGracePolicy(msg) => write!(f, "离线宽限策略无效：{}", msg),
            Self::DuplicatePlugin(id) => write!(f, "插件授权记录已存在：{}", id),
            Self::LicenseNotFound(id) => write!(f, "未找到插件授权记录：{}", id),
            Self::ClockRollback {
                plugin_id,
                last_seen_epoch_s,
                observed_epoch_s,
            } => write!(
                f,
                "检测到系统时钟回拨：插件={}，上次记录={}，当前观测={}",
                plugin_id, last_seen_epoch_s, observed_epoch_s
            ),
            Self::GraceExpired {
                plugin_id,
                overdue_seconds,
            } => write!(
                f,
                "插件离线授权宽限期已过期：插件={}，超时秒数={}",
                plugin_id, overdue_seconds
            ),
            Self::EmergencyExtensionDenied(reason) => {
                write!(f, "拒绝应急宽限延期：{}", reason)
            }
            Self::LicenseRevoked(id) => write!(f, "插件授权已被吊销：{}", id),
            Self::AuditLimitReached(limit) => {
                write!(f, "审计日志已达到容量上限：{}", limit)
            }
            Self::AuditIntegrityMismatch { sequence } => {
                write!(f, "审计日志哈希链校验失败：序号={}", sequence)
            }
        }
    }
}

impl std::error::Error for PluginLicenseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GracePolicy {
    pub base_grace_seconds: u64,
    pub warning_lead_seconds: u64,
    pub max_clock_drift_seconds: u64,
    pub max_emergency_extensions: u32,
    pub emergency_extension_seconds: u64,
    pub allow_offline_bounce: bool,
    pub strict_dongle_presence: bool,
}

impl Default for GracePolicy {
    fn default() -> Self {
        Self {
            base_grace_seconds: 14 * SECONDS_PER_DAY,
            warning_lead_seconds: 2 * SECONDS_PER_DAY,
            max_clock_drift_seconds: 300,
            max_emergency_extensions: 2,
            emergency_extension_seconds: 2 * SECONDS_PER_DAY,
            allow_offline_bounce: true,
            strict_dongle_presence: true,
        }
    }
}

impl GracePolicy {
    pub fn enterprise_default() -> Self {
        Self {
            base_grace_seconds: 30 * SECONDS_PER_DAY,
            warning_lead_seconds: 5 * SECONDS_PER_DAY,
            max_clock_drift_seconds: 120,
            max_emergency_extensions: 3,
            emergency_extension_seconds: 3 * SECONDS_PER_DAY,
            allow_offline_bounce: true,
            strict_dongle_presence: true,
        }
    }

    pub fn studio_airgapped() -> Self {
        Self {
            base_grace_seconds: 90 * SECONDS_PER_DAY,
            warning_lead_seconds: 14 * SECONDS_PER_DAY,
            max_clock_drift_seconds: 600,
            max_emergency_extensions: 4,
            emergency_extension_seconds: 7 * SECONDS_PER_DAY,
            allow_offline_bounce: true,
            strict_dongle_presence: false,
        }
    }

    pub fn validate(&self) -> Result<(), PluginLicenseError> {
        if self.base_grace_seconds == 0 {
            return Err(PluginLicenseError::InvalidGracePolicy(
                "基础宽限期必须大于零秒".to_string(),
            ));
        }
        if self.warning_lead_seconds >= self.base_grace_seconds {
            return Err(PluginLicenseError::InvalidGracePolicy(
                "预警提前时间必须小于基础宽限期".to_string(),
            ));
        }
        if self.max_emergency_extensions > 0 && self.emergency_extension_seconds == 0 {
            return Err(PluginLicenseError::InvalidGracePolicy(
                "允许应急延期时单次延期时长必须大于零秒".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_grace_seconds(&self, emergency_extensions_used: u32) -> u64 {
        let extra = self
            .emergency_extension_seconds
            .saturating_mul(u64::from(emergency_extensions_used));
        self.base_grace_seconds.saturating_add(extra)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseRecord {
    pub plugin_id: String,
    pub vendor_id: String,
    pub seat_id: String,
    pub backend: LicenseBackend,
    pub last_online_epoch_s: u64,
    pub last_observed_epoch_s: u64,
    pub emergency_extensions_used: u32,
    pub revoked: bool,
    pub dongle_attached: bool,
    pub policy: GracePolicy,
    pub tags: BTreeSet<String>,
}

impl LicenseRecord {
    pub fn validate(&self) -> Result<(), PluginLicenseError> {
        if self.plugin_id.trim().is_empty() {
            return Err(PluginLicenseError::EmptyPluginId);
        }
        if self.vendor_id.trim().is_empty() {
            return Err(PluginLicenseError::EmptyVendorId);
        }
        if self.seat_id.trim().is_empty() {
            return Err(PluginLicenseError::EmptySeatId);
        }
        self.policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceEvaluation {
    pub plugin_id: String,
    pub state: OfflineGraceState,
    pub elapsed_offline_seconds: u64,
    pub remaining_grace_seconds: u64,
    pub overdue_seconds: u64,
    pub can_load_plugin: bool,
    pub can_offline_bounce: bool,
    pub requires_prompt: bool,
    pub recommended_action: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub epoch_s: u64,
    pub plugin_id: String,
    pub kind: AuditEventKind,
    pub severity: AuditSeverity,
    pub detail: String,
    pub prev_digest: u64,
    pub entry_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub total_plugins: usize,
    pub verified_online: usize,
    pub in_grace: usize,
    pub expiring_soon: usize,
    pub expired: usize,
    pub clock_rollback: usize,
    pub revoked: usize,
    pub total_audit_entries: usize,
    pub audit_chain_valid: bool,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_audit_digest(
    prev_digest: u64,
    sequence: u64,
    epoch_s: u64,
    plugin_id: &str,
    kind: AuditEventKind,
    severity: AuditSeverity,
    detail: &str,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, &prev_digest.to_le_bytes());
    h = fnv1a_update(h, &sequence.to_le_bytes());
    h = fnv1a_update(h, &epoch_s.to_le_bytes());
    h = fnv1a_update(h, plugin_id.as_bytes());
    h = fnv1a_update(h, b"|");
    h = fnv1a_update(h, kind.as_str().as_bytes());
    h = fnv1a_update(h, b"|");
    h = fnv1a_update(h, severity.as_str().as_bytes());
    h = fnv1a_update(h, b"|");
    h = fnv1a_update(h, detail.as_bytes());
    h
}

pub struct OfflineGraceAuditor {
    records: BTreeMap<String, LicenseRecord>,
    audit_log: Vec<AuditEntry>,
    max_audit_entries: usize,
}

impl OfflineGraceAuditor {
    pub fn new(max_audit_entries: usize) -> Self {
        Self {
            records: BTreeMap::new(),
            audit_log: Vec::new(),
            max_audit_entries,
        }
    }

    pub fn register(
        &mut self,
        mut record: LicenseRecord,
        now_epoch_s: u64,
    ) -> Result<(), PluginLicenseError> {
        record.validate()?;
        if self.records.contains_key(&record.plugin_id) {
            return Err(PluginLicenseError::DuplicatePlugin(record.plugin_id));
        }
        if record.last_observed_epoch_s < record.last_online_epoch_s {
            record.last_observed_epoch_s = record.last_online_epoch_s;
        }
        let plugin_id = record.plugin_id.clone();
        let backend_name = record.backend.as_str();
        let detail = format!("注册插件授权，后端={}", backend_name);
        self.records.insert(plugin_id.clone(), record);
        self.append_audit(
            now_epoch_s,
            &plugin_id,
            AuditEventKind::PluginRegistered,
            AuditSeverity::Info,
            &detail,
        )?;
        Ok(())
    }

    pub fn record_online_heartbeat(
        &mut self,
        plugin_id: &str,
        now_epoch_s: u64,
    ) -> Result<GraceEvaluation, PluginLicenseError> {
        let (revoked, last_seen, max_drift) = {
            let record = self
                .records
                .get(plugin_id)
                .ok_or_else(|| PluginLicenseError::LicenseNotFound(plugin_id.to_string()))?;
            (
                record.revoked,
                record.last_observed_epoch_s,
                record.policy.max_clock_drift_seconds,
            )
        };
        if revoked {
            return Err(PluginLicenseError::LicenseRevoked(plugin_id.to_string()));
        }
        if now_epoch_s.saturating_add(max_drift) < last_seen {
            self.append_audit(
                now_epoch_s,
                plugin_id,
                AuditEventKind::ClockRollbackDetected,
                AuditSeverity::Critical,
                "在线心跳检测到系统时钟回拨",
            )?;
            return Err(PluginLicenseError::ClockRollback {
                plugin_id: plugin_id.to_string(),
                last_seen_epoch_s: last_seen,
                observed_epoch_s: now_epoch_s,
            });
        }
        if let Some(record) = self.records.get_mut(plugin_id) {
            record.last_online_epoch_s = now_epoch_s;
            if now_epoch_s > record.last_observed_epoch_s {
                record.last_observed_epoch_s = now_epoch_s;
            }
            record.emergency_extensions_used = 0;
        }
        self.append_audit(
            now_epoch_s,
            plugin_id,
            AuditEventKind::HeartbeatSucceeded,
            AuditSeverity::Info,
            "在线授权校验通过并重置宽限期",
        )?;
        self.evaluate(plugin_id, now_epoch_s)
    }

    pub fn evaluate(
        &self,
        plugin_id: &str,
        now_epoch_s: u64,
    ) -> Result<GraceEvaluation, PluginLicenseError> {
        let record = self
            .records
            .get(plugin_id)
            .ok_or_else(|| PluginLicenseError::LicenseNotFound(plugin_id.to_string()))?;

        if record.revoked {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::Revoked,
                elapsed_offline_seconds: now_epoch_s.saturating_sub(record.last_online_epoch_s),
                remaining_grace_seconds: 0,
                overdue_seconds: 0,
                can_load_plugin: false,
                can_offline_bounce: false,
                requires_prompt: true,
                recommended_action: "授权已吊销，请联系厂商或管理员重新分配席位",
            });
        }

        if now_epoch_s.saturating_add(record.policy.max_clock_drift_seconds)
            < record.last_observed_epoch_s
        {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::ClockRollbackSuspected,
                elapsed_offline_seconds: 0,
                remaining_grace_seconds: 0,
                overdue_seconds: 0,
                can_load_plugin: false,
                can_offline_bounce: false,
                requires_prompt: true,
                recommended_action: "检测到系统时间异常回拨，请校准系统时钟并联网验证",
            });
        }

        if record.backend.requires_dongle()
            && record.policy.strict_dongle_presence
            && !record.dongle_attached
        {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::GraceExpired,
                elapsed_offline_seconds: now_epoch_s.saturating_sub(record.last_online_epoch_s),
                remaining_grace_seconds: 0,
                overdue_seconds: 0,
                can_load_plugin: false,
                can_offline_bounce: false,
                requires_prompt: true,
                recommended_action: "未检测到硬件加密狗，请插入加密狗后重试",
            });
        }

        let elapsed = now_epoch_s.saturating_sub(record.last_online_epoch_s);
        let effective_grace = record
            .policy
            .effective_grace_seconds(record.emergency_extensions_used);

        if elapsed == 0 {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::VerifiedOnline,
                elapsed_offline_seconds: 0,
                remaining_grace_seconds: effective_grace,
                overdue_seconds: 0,
                can_load_plugin: true,
                can_offline_bounce: true,
                requires_prompt: false,
                recommended_action: "在线授权正常",
            });
        }

        if elapsed >= effective_grace {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::GraceExpired,
                elapsed_offline_seconds: elapsed,
                remaining_grace_seconds: 0,
                overdue_seconds: elapsed.saturating_sub(effective_grace),
                can_load_plugin: false,
                can_offline_bounce: false,
                requires_prompt: true,
                recommended_action: "离线宽限期已届满，请联网续期或申请应急延期",
            });
        }

        let remaining = effective_grace.saturating_sub(elapsed);
        if remaining <= record.policy.warning_lead_seconds {
            return Ok(GraceEvaluation {
                plugin_id: record.plugin_id.clone(),
                state: OfflineGraceState::GraceExpiringSoon,
                elapsed_offline_seconds: elapsed,
                remaining_grace_seconds: remaining,
                overdue_seconds: 0,
                can_load_plugin: true,
                can_offline_bounce: record.policy.allow_offline_bounce,
                requires_prompt: true,
                recommended_action: "离线宽限期即将到期，请尽快联网刷新授权",
            });
        }

        Ok(GraceEvaluation {
            plugin_id: record.plugin_id.clone(),
            state: OfflineGraceState::InGracePeriod,
            elapsed_offline_seconds: elapsed,
            remaining_grace_seconds: remaining,
            overdue_seconds: 0,
            can_load_plugin: true,
            can_offline_bounce: record.policy.allow_offline_bounce,
            requires_prompt: false,
            recommended_action: "当前处于离线宽限期内，可继续正常使用",
        })
    }

    pub fn evaluate_and_audit(
        &mut self,
        plugin_id: &str,
        now_epoch_s: u64,
    ) -> Result<GraceEvaluation, PluginLicenseError> {
        let eval = self.evaluate(plugin_id, now_epoch_s)?;
        if eval.state != OfflineGraceState::ClockRollbackSuspected
            && let Some(record) = self.records.get_mut(plugin_id)
            && now_epoch_s > record.last_observed_epoch_s
        {
            record.last_observed_epoch_s = now_epoch_s;
        }
        let (kind, severity, detail) = match eval.state {
            OfflineGraceState::VerifiedOnline => (
                AuditEventKind::HeartbeatSucceeded,
                AuditSeverity::Info,
                "评估确认处于在线已验证状态".to_string(),
            ),
            OfflineGraceState::InGracePeriod => (
                AuditEventKind::GraceWindowEntered,
                AuditSeverity::Info,
                format!("处于离线宽限期，剩余秒数={}", eval.remaining_grace_seconds),
            ),
            OfflineGraceState::GraceExpiringSoon => (
                AuditEventKind::GraceWarningEmitted,
                AuditSeverity::Warning,
                format!(
                    "离线宽限期临近到期，剩余秒数={}",
                    eval.remaining_grace_seconds
                ),
            ),
            OfflineGraceState::GraceExpired => (
                AuditEventKind::GraceExpiredBlocked,
                AuditSeverity::Critical,
                format!(
                    "离线宽限期已过期或加密狗缺失，超时秒数={}",
                    eval.overdue_seconds
                ),
            ),
            OfflineGraceState::ClockRollbackSuspected => (
                AuditEventKind::ClockRollbackDetected,
                AuditSeverity::Critical,
                "评估发现系统时钟疑似回拨".to_string(),
            ),
            OfflineGraceState::Revoked => (
                AuditEventKind::LicenseRevoked,
                AuditSeverity::Critical,
                "授权处于已吊销状态".to_string(),
            ),
        };
        self.append_audit(now_epoch_s, plugin_id, kind, severity, &detail)?;
        Ok(eval)
    }

    pub fn grant_emergency_extension(
        &mut self,
        plugin_id: &str,
        now_epoch_s: u64,
        reason: &str,
    ) -> Result<GraceEvaluation, PluginLicenseError> {
        if reason.trim().is_empty() {
            return Err(PluginLicenseError::EmergencyExtensionDenied(
                "必须提供非空的延期原因".to_string(),
            ));
        }
        let eval = self.evaluate(plugin_id, now_epoch_s)?;
        if eval.state == OfflineGraceState::Revoked {
            return Err(PluginLicenseError::LicenseRevoked(plugin_id.to_string()));
        }
        if eval.state == OfflineGraceState::ClockRollbackSuspected {
            return Err(PluginLicenseError::EmergencyExtensionDenied(
                "系统时钟疑似回拨时禁止授予应急延期".to_string(),
            ));
        }
        let used = {
            let record = self
                .records
                .get_mut(plugin_id)
                .ok_or_else(|| PluginLicenseError::LicenseNotFound(plugin_id.to_string()))?;
            if record.emergency_extensions_used >= record.policy.max_emergency_extensions {
                return Err(PluginLicenseError::EmergencyExtensionDenied(
                    "已达到最大应急延期次数上限".to_string(),
                ));
            }
            record.emergency_extensions_used = record.emergency_extensions_used.saturating_add(1);
            if now_epoch_s > record.last_observed_epoch_s {
                record.last_observed_epoch_s = now_epoch_s;
            }
            record.emergency_extensions_used
        };
        let detail = format!("授予第 {} 次应急延期，原因={}", used, reason.trim());
        self.append_audit(
            now_epoch_s,
            plugin_id,
            AuditEventKind::EmergencyExtensionGranted,
            AuditSeverity::Warning,
            &detail,
        )?;
        self.evaluate(plugin_id, now_epoch_s)
    }

    pub fn set_dongle_attached(
        &mut self,
        plugin_id: &str,
        attached: bool,
        now_epoch_s: u64,
    ) -> Result<GraceEvaluation, PluginLicenseError> {
        {
            let record = self
                .records
                .get_mut(plugin_id)
                .ok_or_else(|| PluginLicenseError::LicenseNotFound(plugin_id.to_string()))?;
            record.dongle_attached = attached;
            if now_epoch_s > record.last_observed_epoch_s {
                record.last_observed_epoch_s = now_epoch_s;
            }
        }
        let detail = if attached {
            "硬件加密狗已连接"
        } else {
            "硬件加密狗已拔出"
        };
        let severity = if attached {
            AuditSeverity::Info
        } else {
            AuditSeverity::Warning
        };
        self.append_audit(
            now_epoch_s,
            plugin_id,
            AuditEventKind::DongleStateChanged,
            severity,
            detail,
        )?;
        self.evaluate(plugin_id, now_epoch_s)
    }

    pub fn record_offline_bounce(
        &mut self,
        plugin_id: &str,
        now_epoch_s: u64,
    ) -> Result<bool, PluginLicenseError> {
        let eval = self.evaluate(plugin_id, now_epoch_s)?;
        if eval.state == OfflineGraceState::Revoked {
            return Err(PluginLicenseError::LicenseRevoked(plugin_id.to_string()));
        }
        if eval.state == OfflineGraceState::GraceExpired {
            return Err(PluginLicenseError::GraceExpired {
                plugin_id: plugin_id.to_string(),
                overdue_seconds: eval.overdue_seconds,
            });
        }
        let allowed = eval.can_offline_bounce;
        let detail = if allowed {
            "已放行离线并轨渲染"
        } else {
            "策略禁止离线并轨渲染"
        };
        let severity = if allowed {
            AuditSeverity::Info
        } else {
            AuditSeverity::Warning
        };
        self.append_audit(
            now_epoch_s,
            plugin_id,
            AuditEventKind::OfflineBounceRecorded,
            severity,
            detail,
        )?;
        Ok(allowed)
    }

    pub fn revoke(
        &mut self,
        plugin_id: &str,
        now_epoch_s: u64,
        reason: &str,
    ) -> Result<(), PluginLicenseError> {
        {
            let record = self
                .records
                .get_mut(plugin_id)
                .ok_or_else(|| PluginLicenseError::LicenseNotFound(plugin_id.to_string()))?;
            record.revoked = true;
            if now_epoch_s > record.last_observed_epoch_s {
                record.last_observed_epoch_s = now_epoch_s;
            }
        }
        let detail = format!("吊销授权，原因={}", reason.trim());
        self.append_audit(
            now_epoch_s,
            plugin_id,
            AuditEventKind::LicenseRevoked,
            AuditSeverity::Critical,
            &detail,
        )?;
        Ok(())
    }

    pub fn verify_audit_chain(&self) -> Result<(), PluginLicenseError> {
        let mut expected_prev = FNV_OFFSET_BASIS;
        for (idx, entry) in self.audit_log.iter().enumerate() {
            let expected_seq = (idx as u64).saturating_add(1);
            if entry.sequence != expected_seq || entry.prev_digest != expected_prev {
                return Err(PluginLicenseError::AuditIntegrityMismatch {
                    sequence: entry.sequence,
                });
            }
            let recomputed = compute_audit_digest(
                entry.prev_digest,
                entry.sequence,
                entry.epoch_s,
                &entry.plugin_id,
                entry.kind,
                entry.severity,
                &entry.detail,
            );
            if entry.entry_digest != recomputed {
                return Err(PluginLicenseError::AuditIntegrityMismatch {
                    sequence: entry.sequence,
                });
            }
            expected_prev = entry.entry_digest;
        }
        Ok(())
    }

    pub fn export_audit_tsv(&self) -> String {
        let mut out =
            String::from("sequence\tepoch_s\tplugin_id\tkind\tseverity\tdigest\tdetail\n");
        for entry in &self.audit_log {
            let clean_detail = entry.detail.replace(['\t', '\n', '\r'], " ");
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{:016x}\t{}\n",
                entry.sequence,
                entry.epoch_s,
                entry.plugin_id,
                entry.kind.as_str(),
                entry.severity.as_str(),
                entry.entry_digest,
                clean_detail
            ));
        }
        out
    }

    pub fn summary(&self, now_epoch_s: u64) -> AuditSummary {
        let mut verified_online = 0;
        let mut in_grace = 0;
        let mut expiring_soon = 0;
        let mut expired = 0;
        let mut clock_rollback = 0;
        let mut revoked = 0;

        for plugin_id in self.records.keys() {
            if let Ok(eval) = self.evaluate(plugin_id, now_epoch_s) {
                match eval.state {
                    OfflineGraceState::VerifiedOnline => verified_online += 1,
                    OfflineGraceState::InGracePeriod => in_grace += 1,
                    OfflineGraceState::GraceExpiringSoon => expiring_soon += 1,
                    OfflineGraceState::GraceExpired => expired += 1,
                    OfflineGraceState::ClockRollbackSuspected => clock_rollback += 1,
                    OfflineGraceState::Revoked => revoked += 1,
                }
            }
        }

        AuditSummary {
            total_plugins: self.records.len(),
            verified_online,
            in_grace,
            expiring_soon,
            expired,
            clock_rollback,
            revoked,
            total_audit_entries: self.audit_log.len(),
            audit_chain_valid: self.verify_audit_chain().is_ok(),
        }
    }

    pub fn plugin_ids(&self) -> Vec<String> {
        self.records.keys().cloned().collect()
    }

    pub fn audit_entries(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn tamper_audit_detail_for_test(&mut self, index: usize, new_detail: &str) -> bool {
        if let Some(entry) = self.audit_log.get_mut(index) {
            entry.detail = new_detail.to_string();
            return true;
        }
        false
    }

    fn append_audit(
        &mut self,
        epoch_s: u64,
        plugin_id: &str,
        kind: AuditEventKind,
        severity: AuditSeverity,
        detail: &str,
    ) -> Result<(), PluginLicenseError> {
        if self.audit_log.len() >= self.max_audit_entries {
            return Err(PluginLicenseError::AuditLimitReached(
                self.max_audit_entries,
            ));
        }
        let prev_digest = self
            .audit_log
            .last()
            .map_or(FNV_OFFSET_BASIS, |entry| entry.entry_digest);
        let sequence = (self.audit_log.len() as u64).saturating_add(1);
        let entry_digest = compute_audit_digest(
            prev_digest,
            sequence,
            epoch_s,
            plugin_id,
            kind,
            severity,
            detail,
        );
        self.audit_log.push(AuditEntry {
            sequence,
            epoch_s,
            plugin_id: plugin_id.to_string(),
            kind,
            severity,
            detail: detail.to_string(),
            prev_digest,
            entry_digest,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
