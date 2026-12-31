use std::collections::BTreeSet;
use std::fmt;

pub const POLICY_SPEC_VERSION: u32 = 1;
pub const DEFAULT_OFFLINE_GRACE_SECONDS: u64 = 7 * 24 * 3600;
pub const DEFAULT_EXPIRED_KEY_GRACE_SECONDS: u64 = 24 * 3600;
pub const MAX_SUBJECT_ID_LEN: usize = 128;
pub const MAX_VERSION_LEN: usize = 64;
pub const MAX_KEY_ID_LEN: usize = 128;
pub const MAX_FINDINGS: usize = 64;

pub const CAP_AUDIO_STEREO_IN: u32 = 1 << 0;
pub const CAP_AUDIO_STEREO_OUT: u32 = 1 << 1;
pub const CAP_SIDECHAIN_IN: u32 = 1 << 2;
pub const CAP_MIDI_IN: u32 = 1 << 3;
pub const CAP_MIDI_OUT: u32 = 1 << 4;
pub const CAP_BEAT_SYNC_READ: u32 = 1 << 5;
pub const CAP_DETERMINISTIC_STATE: u32 = 1 << 6;
pub const CAP_OFFLINE_RENDER_ONLY: u32 = 1 << 7;

pub const ALLOWED_CAPS_MASK: u32 = CAP_AUDIO_STEREO_IN
    | CAP_AUDIO_STEREO_OUT
    | CAP_SIDECHAIN_IN
    | CAP_MIDI_IN
    | CAP_MIDI_OUT
    | CAP_BEAT_SYNC_READ
    | CAP_DETERMINISTIC_STATE
    | CAP_OFFLINE_RENDER_ONLY;

pub const CAP_FORBIDDEN_FILESYSTEM: u32 = 1 << 16;
pub const CAP_FORBIDDEN_NETWORK: u32 = 1 << 17;
pub const CAP_FORBIDDEN_SUBPROCESS: u32 = 1 << 18;
pub const CAP_FORBIDDEN_DYNAMIC_LIBRARY: u32 = 1 << 19;
pub const CAP_FORBIDDEN_NON_DETERMINISTIC_RNG: u32 = 1 << 20;

pub const FORBIDDEN_CAPS_MASK: u32 = CAP_FORBIDDEN_FILESYSTEM
    | CAP_FORBIDDEN_NETWORK
    | CAP_FORBIDDEN_SUBPROCESS
    | CAP_FORBIDDEN_DYNAMIC_LIBRARY
    | CAP_FORBIDDEN_NON_DETERMINISTIC_RNG;

pub const KNOWN_CAPS_MASK: u32 = ALLOWED_CAPS_MASK | FORBIDDEN_CAPS_MASK;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditPolicyError {
    EmptyField(&'static str),
    FieldTooLong {
        field: &'static str,
        max_len: usize,
        actual_len: usize,
    },
    InvalidPolicyVersion(u32),
    InvalidTimestamp(&'static str),
    InvalidJson(String),
    MissingJsonField(&'static str),
    DuplicateJsonKey(String),
    InvalidEnumValue {
        field: &'static str,
        value: String,
    },
    IntegerOverflow(&'static str),
}

impl fmt::Display for AuditPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段不能为空：{field}"),
            Self::FieldTooLong {
                field,
                max_len,
                actual_len,
            } => write!(
                f,
                "字段长度超出上限：{field}（当前 {actual_len}，上限 {max_len}）"
            ),
            Self::InvalidPolicyVersion(ver) => write!(f, "不支持的策略版本：{ver}"),
            Self::InvalidTimestamp(field) => write!(f, "时间戳无效：{field}"),
            Self::InvalidJson(reason) => write!(f, "审计报告解析失败：{reason}"),
            Self::MissingJsonField(field) => write!(f, "审计报告缺少必需字段：{field}"),
            Self::DuplicateJsonKey(key) => write!(f, "审计报告存在重复键：{key}"),
            Self::InvalidEnumValue { field, value } => {
                write!(f, "字段枚举值无效：{field}={value}")
            }
            Self::IntegerOverflow(field) => write!(f, "字段整数溢出：{field}"),
        }
    }
}

impl std::error::Error for AuditPolicyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditTargetKind {
    WhiteboxExtension,
    ProjectArchiveUdawpkg,
}

impl AuditTargetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WhiteboxExtension => "whitebox_extension",
            Self::ProjectArchiveUdawpkg => "project_archive_udawpkg",
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "whitebox_extension" => Ok(Self::WhiteboxExtension),
            "project_archive_udawpkg" => Ok(Self::ProjectArchiveUdawpkg),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "目标类型",
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyTrustState {
    Trusted,
    Unknown,
    NotYetValid,
    Expired,
    Revoked,
}

impl KeyTrustState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trusted => "trusted",
            Self::Unknown => "unknown",
            Self::NotYetValid => "not_yet_valid",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "trusted" => Ok(Self::Trusted),
            "unknown" => Ok(Self::Unknown),
            "not_yet_valid" => Ok(Self::NotYetValid),
            "expired" => Ok(Self::Expired),
            "revoked" => Ok(Self::Revoked),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "密钥状态",
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OfflineExpiryAction {
    Deny,
    SafeBypass,
    ReadOnly,
}

impl OfflineExpiryAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Deny => "deny",
            Self::SafeBypass => "safe_bypass",
            Self::ReadOnly => "read_only",
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "deny" => Ok(Self::Deny),
            "safe_bypass" => Ok(Self::SafeBypass),
            "read_only" => Ok(Self::ReadOnly),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "离线宽限超时策略",
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低风险",
            Self::Medium => "中风险",
            Self::High => "高风险",
            Self::Critical => "严重风险",
        }
    }

    pub fn from_score(score: u8) -> Self {
        if score == 0 {
            Self::Low
        } else if score < 40 {
            Self::Medium
        } else if score < 75 {
            Self::High
        } else {
            Self::Critical
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "critical" => Ok(Self::Critical),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "风险等级",
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditAction {
    Allow,
    AllowWithWarning,
    ReadOnly,
    SafeBypass,
    Deny,
}

impl AuditAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::AllowWithWarning => "allow_with_warning",
            Self::ReadOnly => "read_only",
            Self::SafeBypass => "safe_bypass",
            Self::Deny => "deny",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Allow => "允许加载",
            Self::AllowWithWarning => "带警告允许",
            Self::ReadOnly => "只读审计模式",
            Self::SafeBypass => "安全旁通",
            Self::Deny => "拒绝加载",
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "allow" => Ok(Self::Allow),
            "allow_with_warning" => Ok(Self::AllowWithWarning),
            "read_only" => Ok(Self::ReadOnly),
            "safe_bypass" => Ok(Self::SafeBypass),
            "deny" => Ok(Self::Deny),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "审计处置动作",
                value: value.to_owned(),
            }),
        }
    }

    pub fn combine(self, other: Self) -> Self {
        if self >= other { self } else { other }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingCode {
    ForbiddenPrivilegeRequested,
    UnknownCapabilityBit,
    UndeclaredCapabilityEscalation,
    PolicyCapabilityCeilingExceeded,
    SignatureMissing,
    KeyUnknown,
    KeyNotYetValid,
    KeyRevoked,
    KeyExpiredHardDenied,
    KeyExpiredInGrace,
    KeyExpiredGraceExceeded,
    CrlSequenceRollback,
    OfflineGraceActive,
    OfflineGraceExceeded,
    RiskThresholdExceeded,
}

impl FindingCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ForbiddenPrivilegeRequested => "forbidden_privilege_requested",
            Self::UnknownCapabilityBit => "unknown_capability_bit",
            Self::UndeclaredCapabilityEscalation => "undeclared_capability_escalation",
            Self::PolicyCapabilityCeilingExceeded => "policy_capability_ceiling_exceeded",
            Self::SignatureMissing => "signature_missing",
            Self::KeyUnknown => "key_unknown",
            Self::KeyNotYetValid => "key_not_yet_valid",
            Self::KeyRevoked => "key_revoked",
            Self::KeyExpiredHardDenied => "key_expired_hard_denied",
            Self::KeyExpiredInGrace => "key_expired_in_grace",
            Self::KeyExpiredGraceExceeded => "key_expired_grace_exceeded",
            Self::CrlSequenceRollback => "crl_sequence_rollback",
            Self::OfflineGraceActive => "offline_grace_active",
            Self::OfflineGraceExceeded => "offline_grace_exceeded",
            Self::RiskThresholdExceeded => "risk_threshold_exceeded",
        }
    }

    pub fn from_str_value(value: &str) -> Result<Self, AuditPolicyError> {
        match value {
            "forbidden_privilege_requested" => Ok(Self::ForbiddenPrivilegeRequested),
            "unknown_capability_bit" => Ok(Self::UnknownCapabilityBit),
            "undeclared_capability_escalation" => Ok(Self::UndeclaredCapabilityEscalation),
            "policy_capability_ceiling_exceeded" => Ok(Self::PolicyCapabilityCeilingExceeded),
            "signature_missing" => Ok(Self::SignatureMissing),
            "key_unknown" => Ok(Self::KeyUnknown),
            "key_not_yet_valid" => Ok(Self::KeyNotYetValid),
            "key_revoked" => Ok(Self::KeyRevoked),
            "key_expired_hard_denied" => Ok(Self::KeyExpiredHardDenied),
            "key_expired_in_grace" => Ok(Self::KeyExpiredInGrace),
            "key_expired_grace_exceeded" => Ok(Self::KeyExpiredGraceExceeded),
            "crl_sequence_rollback" => Ok(Self::CrlSequenceRollback),
            "offline_grace_active" => Ok(Self::OfflineGraceActive),
            "offline_grace_exceeded" => Ok(Self::OfflineGraceExceeded),
            "risk_threshold_exceeded" => Ok(Self::RiskThresholdExceeded),
            _ => Err(AuditPolicyError::InvalidEnumValue {
                field: "审计发现编码",
                value: value.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: FindingCode,
    pub severity: RiskLevel,
    pub score_impact: u8,
    pub action: AuditAction,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditPolicy {
    pub policy_version: u32,
    pub max_allowed_caps: u32,
    pub allow_unsigned: bool,
    pub offline_grace_seconds: u64,
    pub expired_key_grace_seconds: u64,
    pub allow_expired_in_grace: bool,
    pub offline_expiry_action: OfflineExpiryAction,
    pub min_crl_seq: u64,
    pub block_on_unknown_caps: bool,
    pub block_on_risk_at_least: RiskLevel,
}

impl AuditPolicy {
    pub fn commercial_strict() -> Self {
        Self {
            policy_version: POLICY_SPEC_VERSION,
            max_allowed_caps: ALLOWED_CAPS_MASK,
            allow_unsigned: false,
            offline_grace_seconds: DEFAULT_OFFLINE_GRACE_SECONDS,
            expired_key_grace_seconds: 0,
            allow_expired_in_grace: false,
            offline_expiry_action: OfflineExpiryAction::Deny,
            min_crl_seq: 1,
            block_on_unknown_caps: true,
            block_on_risk_at_least: RiskLevel::High,
        }
    }

    pub fn studio_offline_friendly() -> Self {
        Self {
            policy_version: POLICY_SPEC_VERSION,
            max_allowed_caps: ALLOWED_CAPS_MASK,
            allow_unsigned: false,
            offline_grace_seconds: 30 * 24 * 3600,
            expired_key_grace_seconds: DEFAULT_EXPIRED_KEY_GRACE_SECONDS,
            allow_expired_in_grace: true,
            offline_expiry_action: OfflineExpiryAction::SafeBypass,
            min_crl_seq: 1,
            block_on_unknown_caps: true,
            block_on_risk_at_least: RiskLevel::Critical,
        }
    }

    pub fn validate(&self) -> Result<(), AuditPolicyError> {
        if self.policy_version != POLICY_SPEC_VERSION {
            return Err(AuditPolicyError::InvalidPolicyVersion(self.policy_version));
        }
        Ok(())
    }

    pub fn fingerprint_hex(&self) -> String {
        let mut h = Fnv1a::new();
        h.feed_u32(self.policy_version);
        h.feed_u32(self.max_allowed_caps);
        h.feed_u8(u8::from(self.allow_unsigned));
        h.feed_u64(self.offline_grace_seconds);
        h.feed_u64(self.expired_key_grace_seconds);
        h.feed_u8(u8::from(self.allow_expired_in_grace));
        h.feed_str(self.offline_expiry_action.as_str());
        h.feed_u64(self.min_crl_seq);
        h.feed_u8(u8::from(self.block_on_unknown_caps));
        h.feed_str(self.block_on_risk_at_least.as_str());
        h.finish_hex()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSubject {
    pub target_kind: AuditTargetKind,
    pub subject_id: String,
    pub version: String,
    pub declared_caps: u32,
    pub requested_caps: u32,
    pub is_signed: bool,
    pub key_id: String,
    pub key_state: KeyTrustState,
    pub key_expired_for_seconds: u64,
    pub crl_seq: u64,
    pub last_crl_sync_unix_s: u64,
    pub now_unix_s: u64,
}

impl AuditSubject {
    pub fn validate(&self) -> Result<(), AuditPolicyError> {
        validate_non_empty_bounded("对象标识", &self.subject_id, MAX_SUBJECT_ID_LEN)?;
        validate_non_empty_bounded("版本号", &self.version, MAX_VERSION_LEN)?;
        if self.is_signed {
            validate_non_empty_bounded("密钥标识", &self.key_id, MAX_KEY_ID_LEN)?;
        } else if self.key_id.len() > MAX_KEY_ID_LEN {
            return Err(AuditPolicyError::FieldTooLong {
                field: "密钥标识",
                max_len: MAX_KEY_ID_LEN,
                actual_len: self.key_id.len(),
            });
        }
        if self.now_unix_s == 0 {
            return Err(AuditPolicyError::InvalidTimestamp("当前时间不能为零"));
        }
        if self.last_crl_sync_unix_s > self.now_unix_s {
            return Err(AuditPolicyError::InvalidTimestamp(
                "上次吊销清单同步时间晚于当前时间",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub spec_version: u32,
    pub target_kind: AuditTargetKind,
    pub subject_id: String,
    pub version: String,
    pub policy_fingerprint: String,
    pub report_fingerprint: String,
    pub risk_score: u8,
    pub risk_level: RiskLevel,
    pub action: AuditAction,
    pub offline_elapsed_seconds: u64,
    pub findings: Vec<AuditFinding>,
}

impl AuditReport {
    pub fn compute_fingerprint(
        spec_version: u32,
        target_kind: AuditTargetKind,
        subject_id: &str,
        version: &str,
        policy_fingerprint: &str,
        risk_score: u8,
        risk_level: RiskLevel,
        action: AuditAction,
        offline_elapsed_seconds: u64,
        findings: &[AuditFinding],
    ) -> String {
        let mut h = Fnv1a::new();
        h.feed_u32(spec_version);
        h.feed_str(target_kind.as_str());
        h.feed_str(subject_id);
        h.feed_str(version);
        h.feed_str(policy_fingerprint);
        h.feed_u8(risk_score);
        h.feed_str(risk_level.as_str());
        h.feed_str(action.as_str());
        h.feed_u64(offline_elapsed_seconds);
        h.feed_u64(findings.len() as u64);
        for item in findings {
            h.feed_str(item.code.as_str());
            h.feed_str(item.severity.as_str());
            h.feed_u8(item.score_impact);
            h.feed_str(item.action.as_str());
            h.feed_str(&item.message_zh);
        }
        h.finish_hex()
    }

    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_kv_u64(&mut out, "spec_version", u64::from(self.spec_version), true);
        push_kv_str(&mut out, "target_kind", self.target_kind.as_str(), false);
        push_kv_str(&mut out, "subject_id", &self.subject_id, false);
        push_kv_str(&mut out, "version", &self.version, false);
        push_kv_str(
            &mut out,
            "policy_fingerprint",
            &self.policy_fingerprint,
            false,
        );
        push_kv_str(
            &mut out,
            "report_fingerprint",
            &self.report_fingerprint,
            false,
        );
        push_kv_u64(&mut out, "risk_score", u64::from(self.risk_score), false);
        push_kv_str(&mut out, "risk_level", self.risk_level.as_str(), false);
        push_kv_str(&mut out, "action", self.action.as_str(), false);
        push_kv_u64(
            &mut out,
            "offline_elapsed_seconds",
            self.offline_elapsed_seconds,
            false,
        );
        out.push_str(",\"findings\":[");
        for (idx, item) in self.findings.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "code", item.code.as_str(), true);
            push_kv_str(&mut out, "severity", item.severity.as_str(), false);
            push_kv_u64(
                &mut out,
                "score_impact",
                u64::from(item.score_impact),
                false,
            );
            push_kv_str(&mut out, "action", item.action.as_str(), false);
            push_kv_str(&mut out, "message_zh", &item.message_zh, false);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn from_json(input: &str) -> Result<Self, AuditPolicyError> {
        let mut parser = JsonParser::new(input);
        let obj = parser.parse_object()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(AuditPolicyError::InvalidJson(
                "文档末尾存在多余内容".to_owned(),
            ));
        }

        let spec_version = obj.require_u32("spec_version")?;
        if spec_version != POLICY_SPEC_VERSION {
            return Err(AuditPolicyError::InvalidPolicyVersion(spec_version));
        }
        let target_kind = AuditTargetKind::from_str_value(&obj.require_string("target_kind")?)?;
        let subject_id = obj.require_string("subject_id")?;
        validate_non_empty_bounded("对象标识", &subject_id, MAX_SUBJECT_ID_LEN)?;
        let version = obj.require_string("version")?;
        validate_non_empty_bounded("版本号", &version, MAX_VERSION_LEN)?;
        let policy_fingerprint = obj.require_string("policy_fingerprint")?;
        let report_fingerprint = obj.require_string("report_fingerprint")?;
        let risk_score_u32 = obj.require_u32("risk_score")?;
        if risk_score_u32 > 100 {
            return Err(AuditPolicyError::InvalidJson(
                "风险分值超出 0 到 100 范围".to_owned(),
            ));
        }
        let risk_score = risk_score_u32 as u8;
        let risk_level = RiskLevel::from_str_value(&obj.require_string("risk_level")?)?;
        let action = AuditAction::from_str_value(&obj.require_string("action")?)?;
        let offline_elapsed_seconds = obj.require_u64("offline_elapsed_seconds")?;
        let findings = obj.require_findings("findings")?;

        let expected = Self::compute_fingerprint(
            spec_version,
            target_kind,
            &subject_id,
            &version,
            &policy_fingerprint,
            risk_score,
            risk_level,
            action,
            offline_elapsed_seconds,
            &findings,
        );
        if expected != report_fingerprint {
            return Err(AuditPolicyError::InvalidJson(
                "审计报告指纹校验不匹配".to_owned(),
            ));
        }

        Ok(Self {
            spec_version,
            target_kind,
            subject_id,
            version,
            policy_fingerprint,
            report_fingerprint,
            risk_score,
            risk_level,
            action,
            offline_elapsed_seconds,
            findings,
        })
    }
}

pub fn evaluate_audit_policy(
    policy: &AuditPolicy,
    subject: &AuditSubject,
) -> Result<AuditReport, AuditPolicyError> {
    policy.validate()?;
    subject.validate()?;

    let mut findings: Vec<AuditFinding> = Vec::new();
    let mut action = AuditAction::Allow;
    let mut score: u16 = 0;

    let combined_caps = subject.declared_caps | subject.requested_caps;
    let forbidden_bits = combined_caps & FORBIDDEN_CAPS_MASK;
    if forbidden_bits != 0 {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::ForbiddenPrivilegeRequested,
            RiskLevel::Critical,
            85,
            AuditAction::Deny,
            format!("检测到被禁止的系统高危权限请求，掩码：0x{forbidden_bits:08x}"),
        );
    }

    let unknown_bits = combined_caps & !KNOWN_CAPS_MASK;
    if unknown_bits != 0 {
        let unknown_action = if policy.block_on_unknown_caps {
            AuditAction::Deny
        } else {
            AuditAction::SafeBypass
        };
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::UnknownCapabilityBit,
            RiskLevel::High,
            55,
            unknown_action,
            format!("检测到未识别的能力位，掩码：0x{unknown_bits:08x}"),
        );
    }

    let escalated_bits = subject.requested_caps & !subject.declared_caps;
    if escalated_bits != 0 {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::UndeclaredCapabilityEscalation,
            RiskLevel::Critical,
            75,
            AuditAction::Deny,
            format!("检测到越权请求未在清单声明的能力，掩码：0x{escalated_bits:08x}"),
        );
    }

    let policy_excess = combined_caps & !policy.max_allowed_caps & ALLOWED_CAPS_MASK;
    if policy_excess != 0 {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::PolicyCapabilityCeilingExceeded,
            RiskLevel::High,
            50,
            AuditAction::SafeBypass,
            format!("请求的能力超出当前安全策略允许上限，掩码：0x{policy_excess:08x}"),
        );
    }

    if !subject.is_signed {
        if policy.allow_unsigned {
            push_finding(
                &mut findings,
                &mut score,
                &mut action,
                FindingCode::SignatureMissing,
                RiskLevel::Medium,
                25,
                AuditAction::AllowWithWarning,
                "未提供数字签名，当前策略允许带警告加载".to_owned(),
            );
        } else {
            push_finding(
                &mut findings,
                &mut score,
                &mut action,
                FindingCode::SignatureMissing,
                RiskLevel::High,
                60,
                AuditAction::Deny,
                "缺少有效数字签名，已拒绝加载".to_owned(),
            );
        }
    } else {
        match subject.key_state {
            KeyTrustState::Trusted => {}
            KeyTrustState::Unknown => {
                push_finding(
                    &mut findings,
                    &mut score,
                    &mut action,
                    FindingCode::KeyUnknown,
                    RiskLevel::High,
                    65,
                    AuditAction::Deny,
                    "签名密钥不在受信账本中，已拒绝加载".to_owned(),
                );
            }
            KeyTrustState::NotYetValid => {
                push_finding(
                    &mut findings,
                    &mut score,
                    &mut action,
                    FindingCode::KeyNotYetValid,
                    RiskLevel::High,
                    55,
                    AuditAction::Deny,
                    "签名密钥尚未进入生效期，已拒绝加载".to_owned(),
                );
            }
            KeyTrustState::Revoked => {
                push_finding(
                    &mut findings,
                    &mut score,
                    &mut action,
                    FindingCode::KeyRevoked,
                    RiskLevel::Critical,
                    100,
                    AuditAction::Deny,
                    "签名密钥已被吊销，已强制拦截".to_owned(),
                );
            }
            KeyTrustState::Expired => {
                if !policy.allow_expired_in_grace {
                    push_finding(
                        &mut findings,
                        &mut score,
                        &mut action,
                        FindingCode::KeyExpiredHardDenied,
                        RiskLevel::High,
                        70,
                        AuditAction::Deny,
                        "签名密钥已过期，当前策略不允许宽限加载".to_owned(),
                    );
                } else if subject.key_expired_for_seconds <= policy.expired_key_grace_seconds {
                    push_finding(
                        &mut findings,
                        &mut score,
                        &mut action,
                        FindingCode::KeyExpiredInGrace,
                        RiskLevel::Medium,
                        30,
                        AuditAction::AllowWithWarning,
                        format!(
                            "签名密钥已过期 {} 秒，仍处于宽限期内，允许带警告运行",
                            subject.key_expired_for_seconds
                        ),
                    );
                } else {
                    push_finding(
                        &mut findings,
                        &mut score,
                        &mut action,
                        FindingCode::KeyExpiredGraceExceeded,
                        RiskLevel::High,
                        65,
                        AuditAction::SafeBypass,
                        format!(
                            "签名密钥已过期 {} 秒，超出宽限上限 {} 秒，已降级为安全旁通",
                            subject.key_expired_for_seconds, policy.expired_key_grace_seconds
                        ),
                    );
                }
            }
        }
    }

    if subject.crl_seq < policy.min_crl_seq {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::CrlSequenceRollback,
            RiskLevel::Critical,
            80,
            AuditAction::Deny,
            format!(
                "检测到吊销清单序号回滚（当前 {}，最低要求 {}）",
                subject.crl_seq, policy.min_crl_seq
            ),
        );
    }

    let offline_elapsed_seconds = subject
        .now_unix_s
        .saturating_sub(subject.last_crl_sync_unix_s);
    if offline_elapsed_seconds > policy.offline_grace_seconds {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::OfflineGraceExceeded,
            RiskLevel::High,
            55,
            offline_action_to_audit(policy.offline_expiry_action),
            format!(
                "离线时间 {offline_elapsed_seconds} 秒超出宽限窗口 {} 秒",
                policy.offline_grace_seconds
            ),
        );
    } else if offline_elapsed_seconds > policy.offline_grace_seconds / 2
        && offline_elapsed_seconds > 0
    {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::OfflineGraceActive,
            RiskLevel::Medium,
            15,
            AuditAction::AllowWithWarning,
            format!(
                "当前处于离线宽限窗口内（已离线 {offline_elapsed_seconds} 秒，上限 {} 秒）",
                policy.offline_grace_seconds
            ),
        );
    }

    let risk_score = score.min(100) as u8;
    let mut risk_level = RiskLevel::from_score(risk_score);
    if risk_level >= policy.block_on_risk_at_least && action < AuditAction::Deny {
        push_finding(
            &mut findings,
            &mut score,
            &mut action,
            FindingCode::RiskThresholdExceeded,
            risk_level,
            0,
            AuditAction::Deny,
            format!(
                "综合风险等级达到 {}，触发策略阻断阈值",
                risk_level.label_zh()
            ),
        );
        risk_level = RiskLevel::from_score(score.min(100) as u8);
    }

    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.message_zh.cmp(&b.message_zh))
    });
    if findings.len() > MAX_FINDINGS {
        findings.truncate(MAX_FINDINGS);
    }

    let policy_fingerprint = policy.fingerprint_hex();
    let report_fingerprint = AuditReport::compute_fingerprint(
        POLICY_SPEC_VERSION,
        subject.target_kind,
        &subject.subject_id,
        &subject.version,
        &policy_fingerprint,
        risk_score,
        risk_level,
        action,
        offline_elapsed_seconds,
        &findings,
    );

    Ok(AuditReport {
        spec_version: POLICY_SPEC_VERSION,
        target_kind: subject.target_kind,
        subject_id: subject.subject_id.clone(),
        version: subject.version.clone(),
        policy_fingerprint,
        report_fingerprint,
        risk_score,
        risk_level,
        action,
        offline_elapsed_seconds,
        findings,
    })
}

fn offline_action_to_audit(value: OfflineExpiryAction) -> AuditAction {
    match value {
        OfflineExpiryAction::Deny => AuditAction::Deny,
        OfflineExpiryAction::SafeBypass => AuditAction::SafeBypass,
        OfflineExpiryAction::ReadOnly => AuditAction::ReadOnly,
    }
}

#[allow(clippy::too_many_arguments)]
fn push_finding(
    findings: &mut Vec<AuditFinding>,
    score: &mut u16,
    action: &mut AuditAction,
    code: FindingCode,
    severity: RiskLevel,
    score_impact: u8,
    item_action: AuditAction,
    message_zh: String,
) {
    *score = score.saturating_add(u16::from(score_impact));
    *action = action.combine(item_action);
    findings.push(AuditFinding {
        code,
        severity,
        score_impact,
        action: item_action,
        message_zh,
    });
}

fn validate_non_empty_bounded(
    field: &'static str,
    value: &str,
    max_len: usize,
) -> Result<(), AuditPolicyError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AuditPolicyError::EmptyField(field));
    }
    if value.len() > max_len {
        return Err(AuditPolicyError::FieldTooLong {
            field,
            max_len,
            actual_len: value.len(),
        });
    }
    Ok(())
}

struct Fnv1a(u64);

impl Fnv1a {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed_u8(&mut self, byte: u8) {
        self.0 ^= u64::from(byte);
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }

    fn feed_u32(&mut self, value: u32) {
        for b in value.to_le_bytes() {
            self.feed_u8(b);
        }
    }

    fn feed_u64(&mut self, value: u64) {
        for b in value.to_le_bytes() {
            self.feed_u8(b);
        }
    }

    fn feed_str(&mut self, value: &str) {
        self.feed_u64(value.len() as u64);
        for b in value.as_bytes() {
            self.feed_u8(*b);
        }
    }

    fn finish_hex(self) -> String {
        format!("{:016x}", self.0)
    }
}

fn push_kv_u64(out: &mut String, key: &str, value: u64, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_str(out, key);
    out.push(':');
    out.push_str(&value.to_string());
}

fn push_kv_str(out: &mut String, key: &str, value: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_str(out, key);
    out.push(':');
    push_json_str(out, value);
}

fn push_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonObject {
    fields: std::collections::BTreeMap<String, JsonValue>,
}

impl JsonObject {
    fn require_string(&self, key: &'static str) -> Result<String, AuditPolicyError> {
        match self.fields.get(key) {
            Some(JsonValue::Str(s)) => Ok(s.clone()),
            Some(_) => Err(AuditPolicyError::InvalidJson(format!(
                "字段 {key} 应为字符串"
            ))),
            None => Err(AuditPolicyError::MissingJsonField(key)),
        }
    }

    fn require_u64(&self, key: &'static str) -> Result<u64, AuditPolicyError> {
        match self.fields.get(key) {
            Some(JsonValue::Num(n)) => Ok(*n),
            Some(_) => Err(AuditPolicyError::InvalidJson(format!(
                "字段 {key} 应为非负整数"
            ))),
            None => Err(AuditPolicyError::MissingJsonField(key)),
        }
    }

    fn require_u32(&self, key: &'static str) -> Result<u32, AuditPolicyError> {
        let value = self.require_u64(key)?;
        u32::try_from(value).map_err(|_| AuditPolicyError::IntegerOverflow(key))
    }

    fn require_findings(&self, key: &'static str) -> Result<Vec<AuditFinding>, AuditPolicyError> {
        let arr = match self.fields.get(key) {
            Some(JsonValue::Arr(items)) => items,
            Some(_) => {
                return Err(AuditPolicyError::InvalidJson(format!(
                    "字段 {key} 应为数组"
                )));
            }
            None => return Err(AuditPolicyError::MissingJsonField(key)),
        };
        if arr.len() > MAX_FINDINGS {
            return Err(AuditPolicyError::InvalidJson(
                "审计发现数量超出上限".to_owned(),
            ));
        }
        let mut out = Vec::with_capacity(arr.len());
        for entry in arr {
            let item = match entry {
                JsonValue::Obj(obj) => obj,
                _ => {
                    return Err(AuditPolicyError::InvalidJson(
                        "审计发现项应为对象".to_owned(),
                    ));
                }
            };
            let code = FindingCode::from_str_value(&item.require_string("code")?)?;
            let severity = RiskLevel::from_str_value(&item.require_string("severity")?)?;
            let impact_u32 = item.require_u32("score_impact")?;
            if impact_u32 > 100 {
                return Err(AuditPolicyError::InvalidJson(
                    "分值影响超出 0 到 100 范围".to_owned(),
                ));
            }
            let action = AuditAction::from_str_value(&item.require_string("action")?)?;
            let message_zh = item.require_string("message_zh")?;
            out.push(AuditFinding {
                code,
                severity,
                score_impact: impact_u32 as u8,
                action,
                message_zh,
            });
        }
        Ok(out)
    }
}

enum JsonValue {
    Str(String),
    Num(u64),
    Arr(Vec<JsonValue>),
    Obj(JsonObject),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), AuditPolicyError> {
        self.skip_ws();
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(AuditPolicyError::InvalidJson(
                "语法结构不符合预期".to_owned(),
            )),
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, AuditPolicyError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b'[') => self.parse_array().map(JsonValue::Arr),
            Some(b'{') => self.parse_object().map(JsonValue::Obj),
            Some(b) if b.is_ascii_digit() => self.parse_u64().map(JsonValue::Num),
            _ => Err(AuditPolicyError::InvalidJson(
                "存在不支持的值类型".to_owned(),
            )),
        }
    }

    fn parse_object(&mut self) -> Result<JsonObject, AuditPolicyError> {
        self.expect_byte(b'{')?;
        let mut fields = std::collections::BTreeMap::new();
        let mut seen = BTreeSet::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonObject { fields });
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            if !seen.insert(key.clone()) {
                return Err(AuditPolicyError::DuplicateJsonKey(key));
            }
            self.expect_byte(b':')?;
            let value = self.parse_value()?;
            fields.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(AuditPolicyError::InvalidJson("对象分隔符无效".to_owned()));
                }
            }
        }
        Ok(JsonObject { fields })
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>, AuditPolicyError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(AuditPolicyError::InvalidJson("数组分隔符无效".to_owned()));
                }
            }
        }
        Ok(items)
    }

    fn parse_u64(&mut self) -> Result<u64, AuditPolicyError> {
        self.skip_ws();
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(AuditPolicyError::InvalidJson("数字格式无效".to_owned()));
        }
        let slice = &self.bytes[start..self.pos];
        let text = std::str::from_utf8(slice)
            .map_err(|_| AuditPolicyError::InvalidJson("数字编码无效".to_owned()))?;
        text.parse::<u64>()
            .map_err(|_| AuditPolicyError::IntegerOverflow("数值"))
    }

    fn parse_string(&mut self) -> Result<String, AuditPolicyError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = self
                    .peek()
                    .ok_or_else(|| AuditPolicyError::InvalidJson("转义序列不完整".to_owned()))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex_u16()?;
                        let ch = char::from_u32(u32::from(code)).ok_or_else(|| {
                            AuditPolicyError::InvalidJson("字符转义码点无效".to_owned())
                        })?;
                        out.push(ch);
                    }
                    _ => return Err(AuditPolicyError::InvalidJson("未知转义字符".to_owned())),
                }
            } else if b < 0x20 {
                return Err(AuditPolicyError::InvalidJson(
                    "字符串包含未转义控制字符".to_owned(),
                ));
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                let ch_start = self.pos - 1;
                let width = if b & 0xE0 == 0xC0 {
                    2
                } else if b & 0xF0 == 0xE0 {
                    3
                } else if b & 0xF8 == 0xF0 {
                    4
                } else {
                    return Err(AuditPolicyError::InvalidJson("无效字符编码前缀".to_owned()));
                };
                let ch_end = ch_start + width;
                if ch_end > self.bytes.len() {
                    return Err(AuditPolicyError::InvalidJson("多字节字符截断".to_owned()));
                }
                let s = std::str::from_utf8(&self.bytes[ch_start..ch_end])
                    .map_err(|_| AuditPolicyError::InvalidJson("多字节字符编码无效".to_owned()))?;
                out.push_str(s);
                self.pos = ch_end;
            }
        }
        Err(AuditPolicyError::InvalidJson("字符串未闭合".to_owned()))
    }

    fn parse_hex_u16(&mut self) -> Result<u16, AuditPolicyError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(AuditPolicyError::InvalidJson(
                "十六进制转义长度不足".to_owned(),
            ));
        }
        let slice = &self.bytes[self.pos..self.pos + 4];
        self.pos += 4;
        let text = std::str::from_utf8(slice)
            .map_err(|_| AuditPolicyError::InvalidJson("十六进制转义编码无效".to_owned()))?;
        u16::from_str_radix(text, 16)
            .map_err(|_| AuditPolicyError::InvalidJson("十六进制转义数值无效".to_owned()))
    }
}

#[cfg(test)]
mod tests;
