use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const WHITEBOX_SDK_API_VERSION: u32 = 1;
pub const MAX_EXTENSION_PARAMS: usize = 128;
pub const MAX_RT_DEVIATION_EPS: f32 = 1e-6;
pub const SHA256_HEX_LEN: usize = 64;
pub const ED25519_SIGNATURE_HEX_LEN: usize = 128;
pub const DEFAULT_MIN_CERT_SCORE: u8 = 80;
pub const MAX_EXTENSION_COUNT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExtensionParamCurve {
    Linear,
    Logarithmic,
    Stepped,
    Toggle,
}

impl ExtensionParamCurve {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic => "对数",
            Self::Stepped => "阶梯",
            Self::Toggle => "开关",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionParamDescriptor {
    pub id: u32,
    pub slug: String,
    pub label_zh_cn: String,
    pub unit: String,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub curve: ExtensionParamCurve,
    pub automatable: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionSignatureState {
    pub key_id: String,
    pub payload_sha256_hex: String,
    pub signature_hex: String,
    pub signature_verified: bool,
    pub key_revoked: bool,
    pub sdk_api_version: u32,
}

impl ExtensionSignatureState {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.signature_verified
            && !self.key_revoked
            && self.sdk_api_version == WHITEBOX_SDK_API_VERSION
            && !self.key_id.trim().is_empty()
            && is_hex_string_of_len(&self.payload_sha256_hex, SHA256_HEX_LEN)
            && is_hex_string_of_len(&self.signature_hex, ED25519_SIGNATURE_HEX_LEN)
    }

    #[must_use]
    pub fn badge_zh(&self) -> &'static str {
        if self.key_revoked {
            "密钥已吊销"
        } else if self.sdk_api_version != WHITEBOX_SDK_API_VERSION {
            "接口版本不兼容"
        } else if self.is_valid() {
            "签名已验证"
        } else {
            "签名未验证"
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExtensionCardStatus {
    VerifiedEnabled,
    VerifiedDisabled,
    Quarantined,
    SignatureInvalid,
}

impl ExtensionCardStatus {
    #[must_use]
    pub const fn is_alert(self) -> bool {
        matches!(self, Self::Quarantined | Self::SignatureInvalid)
    }

    #[must_use]
    pub const fn is_signature_valid(self) -> bool {
        !matches!(self, Self::SignatureInvalid)
    }

    #[must_use]
    pub const fn can_enable_directly(self) -> bool {
        matches!(self, Self::VerifiedDisabled | Self::VerifiedEnabled)
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::VerifiedEnabled => "已验证并启用",
            Self::VerifiedDisabled => "已验证未启用",
            Self::Quarantined => "已隔离待复验",
            Self::SignatureInvalid => "签名无效",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SandboxCertSummary {
    pub zero_nan_inf: bool,
    pub denormal_safe: bool,
    pub rt_vs_offline_max_delta: f32,
    pub peak_block_budget_ratio: f32,
    pub passed: bool,
    pub cert_score: u8,
}

impl SandboxCertSummary {
    #[must_use]
    pub const fn grade_zh(&self) -> &'static str {
        if !self.passed {
            "未通过"
        } else if self.cert_score >= 95 {
            "优秀"
        } else if self.cert_score >= 85 {
            "良好"
        } else {
            "合格"
        }
    }

    #[must_use]
    pub fn display_score_zh(&self) -> String {
        format!("{} 分（{}）", self.cert_score, self.grade_zh())
    }

    #[must_use]
    pub fn meets_threshold(&self, min_cert_score: u8) -> bool {
        self.passed
            && self.zero_nan_inf
            && self.denormal_safe
            && self.rt_vs_offline_max_delta.is_finite()
            && self.rt_vs_offline_max_delta <= MAX_RT_DEVIATION_EPS
            && self.peak_block_budget_ratio.is_finite()
            && self.peak_block_budget_ratio <= 1.0
            && self.cert_score >= min_cert_score
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhiteboxExtensionRecord {
    pub extension_id: String,
    pub display_name_zh_cn: String,
    pub version: String,
    pub author: String,
    pub status: ExtensionCardStatus,
    pub signature: ExtensionSignatureState,
    pub sandbox: SandboxCertSummary,
    pub param_count: u16,
    pub params: Vec<ExtensionParamDescriptor>,
    pub last_verified_epoch_secs: Option<u64>,
    pub quarantine_reason_zh: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionCardViewVm {
    pub extension_id: String,
    pub display_name: String,
    pub version: String,
    pub status: ExtensionCardStatus,
    pub status_label_zh: String,
    pub signature_badge_zh: String,
    pub cert_score: u8,
    pub cert_score_label_zh: String,
    pub param_count: u16,
    pub param_limit_label_zh: String,
    pub can_enable: bool,
    pub requires_reverify: bool,
    pub quarantine_reason_zh: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionBridgeSnapshotVm {
    pub telemetry_consent_enabled: bool,
    pub last_bundle_id: Option<String>,
    pub scrubbed_total_count: u32,
    pub integrity_ok: bool,
    pub total_count: usize,
    pub enabled_count: usize,
    pub disabled_count: usize,
    pub quarantined_count: usize,
    pub signature_invalid_count: usize,
    pub average_cert_score: u8,
    pub average_cert_label_zh: String,
    pub min_cert_score_gate: u8,
    pub extensions: Vec<ExtensionCardViewVm>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExtensionBridgeAction {
    EnableExtension(String),
    DisableExtension(String),
    QuarantineExtension {
        extension_id: String,
        reason_zh: String,
    },
    ReverifyExtension {
        extension_id: String,
        now_epoch_secs: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WhiteboxExtensionBridgeError {
    ExtensionRegistryFull {
        max_count: usize,
    },
    InvalidExtensionId {
        extension_id: String,
    },
    ExtensionNotFound {
        extension_id: String,
    },
    DuplicateExtension {
        extension_id: String,
    },
    SdkApiVersionMismatch {
        extension_id: String,
        expected: u32,
        actual: u32,
    },
    ParamLimitExceeded {
        extension_id: String,
        count: usize,
        limit: usize,
    },
    InvalidParamSpec {
        extension_id: String,
        reason_zh: String,
    },
    DuplicateParamId {
        extension_id: String,
        param_id: u32,
    },
    UnverifiedEnableForbidden {
        extension_id: String,
        status: ExtensionCardStatus,
    },
    SignatureVerificationFailed {
        extension_id: String,
        reason_zh: String,
    },
    KeyRevoked {
        extension_id: String,
        key_id: String,
    },
    SandboxCertificationFailed {
        extension_id: String,
        cert_score: u8,
        min_required: u8,
    },
}

impl fmt::Display for WhiteboxExtensionBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExtensionRegistryFull { max_count } => {
                write!(f, "扩展注册数量已达上限（最多 {max_count} 个）")
            }
            Self::InvalidExtensionId { extension_id } => {
                write!(f, "扩展标识无效：{extension_id}")
            }
            Self::ExtensionNotFound { extension_id } => {
                write!(f, "未找到指定扩展：{extension_id}")
            }
            Self::DuplicateExtension { extension_id } => {
                write!(f, "扩展已存在，禁止重复注册：{extension_id}")
            }
            Self::SdkApiVersionMismatch {
                extension_id,
                expected,
                actual,
            } => write!(
                f,
                "扩展 {extension_id} 的接口版本不兼容：期望 v{expected}，实际 v{actual}"
            ),
            Self::ParamLimitExceeded {
                extension_id,
                count,
                limit,
            } => write!(f, "扩展 {extension_id} 的参数数量 {count} 超过上限 {limit}"),
            Self::InvalidParamSpec {
                extension_id,
                reason_zh,
            } => write!(f, "扩展 {extension_id} 参数定义无效：{reason_zh}"),
            Self::DuplicateParamId {
                extension_id,
                param_id,
            } => write!(f, "扩展 {extension_id} 存在重复参数编号：{param_id}"),
            Self::UnverifiedEnableForbidden {
                extension_id,
                status,
            } => write!(
                f,
                "扩展 {extension_id} 当前状态为“{}”，未完成重新验签禁止启用",
                status.label_zh()
            ),
            Self::SignatureVerificationFailed {
                extension_id,
                reason_zh,
            } => write!(f, "扩展 {extension_id} 签名校验失败：{reason_zh}"),
            Self::KeyRevoked {
                extension_id,
                key_id,
            } => write!(f, "扩展 {extension_id} 使用的签名密钥已吊销：{key_id}"),
            Self::SandboxCertificationFailed {
                extension_id,
                cert_score,
                min_required,
            } => write!(
                f,
                "扩展 {extension_id} 沙箱认证未通过：当前 {cert_score} 分，最低要求 {min_required} 分"
            ),
        }
    }
}

impl std::error::Error for WhiteboxExtensionBridgeError {}

#[derive(Clone, Debug)]
pub struct WhiteboxExtensionBridge {
    extensions: BTreeMap<String, WhiteboxExtensionRecord>,
    trusted_key_ids: BTreeSet<String>,
    revoked_key_ids: BTreeSet<String>,
    min_cert_score: u8,
    telemetry_consent_enabled: bool,
    last_bundle_id: Option<String>,
    scrubbed_total_count: u32,
    integrity_ok: bool,
}

impl Default for WhiteboxExtensionBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl WhiteboxExtensionBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            extensions: BTreeMap::new(),
            trusted_key_ids: BTreeSet::new(),
            revoked_key_ids: BTreeSet::new(),
            min_cert_score: DEFAULT_MIN_CERT_SCORE,
            telemetry_consent_enabled: false,
            last_bundle_id: None,
            scrubbed_total_count: 0,
            integrity_ok: true,
        }
    }

    pub fn set_min_cert_score(&mut self, min_score: u8) {
        self.min_cert_score = min_score;
    }

    #[must_use]
    pub const fn min_cert_score(&self) -> u8 {
        self.min_cert_score
    }

    pub fn trust_key(&mut self, key_id: impl Into<String>) {
        let id = key_id.into();
        if !id.trim().is_empty() {
            self.revoked_key_ids.remove(&id);
            self.trusted_key_ids.insert(id);
        }
    }

    pub fn revoke_key(&mut self, key_id: impl Into<String>) {
        let id = key_id.into();
        if !id.trim().is_empty() {
            self.trusted_key_ids.remove(&id);
            self.revoked_key_ids.insert(id.clone());
            for record in self.extensions.values_mut() {
                if record.signature.key_id == id {
                    record.signature.key_revoked = true;
                    record.signature.signature_verified = false;
                    record.status = ExtensionCardStatus::SignatureInvalid;
                    record.quarantine_reason_zh =
                        Some("签名密钥已被吊销，已自动隔离并禁止运行".to_owned());
                }
            }
        }
    }

    pub fn update_diagnostic_summary(
        &mut self,
        telemetry_consent_enabled: bool,
        last_bundle_id: Option<String>,
        scrubbed_total_count: u32,
        integrity_ok: bool,
    ) {
        self.telemetry_consent_enabled = telemetry_consent_enabled;
        self.last_bundle_id = last_bundle_id;
        self.scrubbed_total_count = scrubbed_total_count;
        self.integrity_ok = integrity_ok;
    }

    pub fn register_extension(
        &mut self,
        mut record: WhiteboxExtensionRecord,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        if self.extensions.len() >= MAX_EXTENSION_COUNT {
            return Err(WhiteboxExtensionBridgeError::ExtensionRegistryFull {
                max_count: MAX_EXTENSION_COUNT,
            });
        }
        if !is_valid_extension_id(&record.extension_id) {
            return Err(WhiteboxExtensionBridgeError::InvalidExtensionId {
                extension_id: record.extension_id,
            });
        }
        if self.extensions.contains_key(&record.extension_id) {
            return Err(WhiteboxExtensionBridgeError::DuplicateExtension {
                extension_id: record.extension_id,
            });
        }
        validate_param_count_and_specs(&record.extension_id, record.param_count, &record.params)?;

        if self.revoked_key_ids.contains(&record.signature.key_id) {
            record.signature.key_revoked = true;
            record.signature.signature_verified = false;
        }

        let initial_status = if !record.signature.is_valid()
            || (!self.trusted_key_ids.is_empty()
                && !self.trusted_key_ids.contains(&record.signature.key_id))
        {
            record.quarantine_reason_zh = Some("注册时签名无效或密钥不受信任".to_owned());
            ExtensionCardStatus::SignatureInvalid
        } else if !record.sandbox.meets_threshold(self.min_cert_score) {
            record.quarantine_reason_zh = Some(format!(
                "沙箱认证未达标（{} 分，要求 >= {} 分）",
                record.sandbox.cert_score, self.min_cert_score
            ));
            ExtensionCardStatus::Quarantined
        } else if record.status == ExtensionCardStatus::VerifiedEnabled {
            ExtensionCardStatus::VerifiedEnabled
        } else if record.status == ExtensionCardStatus::Quarantined {
            ExtensionCardStatus::Quarantined
        } else {
            ExtensionCardStatus::VerifiedDisabled
        };

        record.status = initial_status;
        self.extensions.insert(record.extension_id.clone(), record);
        Ok(initial_status)
    }

    #[must_use]
    pub fn get_extension(&self, extension_id: &str) -> Option<&WhiteboxExtensionRecord> {
        self.extensions.get(extension_id)
    }

    #[must_use]
    pub fn extension_count(&self) -> usize {
        self.extensions.len()
    }

    pub fn enable_extension(
        &mut self,
        extension_id: &str,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        let record = self.extensions.get_mut(extension_id).ok_or_else(|| {
            WhiteboxExtensionBridgeError::ExtensionNotFound {
                extension_id: extension_id.to_owned(),
            }
        })?;

        if !record.status.can_enable_directly() {
            return Err(WhiteboxExtensionBridgeError::UnverifiedEnableForbidden {
                extension_id: record.extension_id.clone(),
                status: record.status,
            });
        }
        if record.signature.key_revoked || self.revoked_key_ids.contains(&record.signature.key_id) {
            record.signature.key_revoked = true;
            record.signature.signature_verified = false;
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("密钥已吊销，禁止启用".to_owned());
            return Err(WhiteboxExtensionBridgeError::KeyRevoked {
                extension_id: record.extension_id.clone(),
                key_id: record.signature.key_id.clone(),
            });
        }
        if !record.signature.is_valid() {
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("签名状态异常，已转入隔离区".to_owned());
            return Err(WhiteboxExtensionBridgeError::UnverifiedEnableForbidden {
                extension_id: record.extension_id.clone(),
                status: record.status,
            });
        }
        validate_param_count_and_specs(&record.extension_id, record.param_count, &record.params)?;
        if !record.sandbox.meets_threshold(self.min_cert_score) {
            record.status = ExtensionCardStatus::Quarantined;
            record.quarantine_reason_zh = Some("沙箱认证评分未达到启用阈值".to_owned());
            return Err(WhiteboxExtensionBridgeError::SandboxCertificationFailed {
                extension_id: record.extension_id.clone(),
                cert_score: record.sandbox.cert_score,
                min_required: self.min_cert_score,
            });
        }

        record.status = ExtensionCardStatus::VerifiedEnabled;
        record.quarantine_reason_zh = None;
        Ok(record.status)
    }

    pub fn disable_extension(
        &mut self,
        extension_id: &str,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        let record = self.extensions.get_mut(extension_id).ok_or_else(|| {
            WhiteboxExtensionBridgeError::ExtensionNotFound {
                extension_id: extension_id.to_owned(),
            }
        })?;
        if record.status == ExtensionCardStatus::VerifiedEnabled {
            record.status = ExtensionCardStatus::VerifiedDisabled;
        }
        Ok(record.status)
    }

    pub fn quarantine_extension(
        &mut self,
        extension_id: &str,
        reason_zh: impl Into<String>,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        let record = self.extensions.get_mut(extension_id).ok_or_else(|| {
            WhiteboxExtensionBridgeError::ExtensionNotFound {
                extension_id: extension_id.to_owned(),
            }
        })?;
        let reason = reason_zh.into();
        record.signature.signature_verified = false;
        record.status = ExtensionCardStatus::Quarantined;
        record.quarantine_reason_zh = Some(if reason.trim().is_empty() {
            "手动移入隔离区，待重新验签".to_owned()
        } else {
            reason
        });
        Ok(record.status)
    }

    pub fn reverify_extension(
        &mut self,
        extension_id: &str,
        signature: ExtensionSignatureState,
        sandbox: SandboxCertSummary,
        now_epoch_secs: u64,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        let record = self.extensions.get_mut(extension_id).ok_or_else(|| {
            WhiteboxExtensionBridgeError::ExtensionNotFound {
                extension_id: extension_id.to_owned(),
            }
        })?;

        if signature.sdk_api_version != WHITEBOX_SDK_API_VERSION {
            record.signature = signature;
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("接口版本不兼容，无法通过复验".to_owned());
            return Err(WhiteboxExtensionBridgeError::SdkApiVersionMismatch {
                extension_id: record.extension_id.clone(),
                expected: WHITEBOX_SDK_API_VERSION,
                actual: record.signature.sdk_api_version,
            });
        }
        if signature.key_revoked || self.revoked_key_ids.contains(&signature.key_id) {
            record.signature = signature;
            record.signature.key_revoked = true;
            record.signature.signature_verified = false;
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("签名密钥已被吊销，无法通过复验".to_owned());
            return Err(WhiteboxExtensionBridgeError::KeyRevoked {
                extension_id: record.extension_id.clone(),
                key_id: record.signature.key_id.clone(),
            });
        }
        if !self.trusted_key_ids.is_empty() && !self.trusted_key_ids.contains(&signature.key_id) {
            record.signature = signature;
            record.signature.signature_verified = false;
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("签名密钥不在受信任密钥环中".to_owned());
            return Err(WhiteboxExtensionBridgeError::SignatureVerificationFailed {
                extension_id: record.extension_id.clone(),
                reason_zh: "密钥不受信任".to_owned(),
            });
        }
        if !signature.is_valid() {
            record.signature = signature;
            record.status = ExtensionCardStatus::SignatureInvalid;
            record.quarantine_reason_zh = Some("摘要或签名格式校验未通过".to_owned());
            return Err(WhiteboxExtensionBridgeError::SignatureVerificationFailed {
                extension_id: record.extension_id.clone(),
                reason_zh: "摘要或签名字段无效".to_owned(),
            });
        }

        validate_param_count_and_specs(&record.extension_id, record.param_count, &record.params)?;

        if !sandbox.meets_threshold(self.min_cert_score) {
            record.signature = signature;
            record.sandbox = sandbox;
            record.status = ExtensionCardStatus::Quarantined;
            record.quarantine_reason_zh = Some(format!(
                "沙箱认证评分不足（{} 分，最低要求 {} 分）",
                record.sandbox.cert_score, self.min_cert_score
            ));
            return Err(WhiteboxExtensionBridgeError::SandboxCertificationFailed {
                extension_id: record.extension_id.clone(),
                cert_score: record.sandbox.cert_score,
                min_required: self.min_cert_score,
            });
        }

        record.signature = signature;
        record.sandbox = sandbox;
        record.last_verified_epoch_secs = Some(now_epoch_secs);
        record.quarantine_reason_zh = None;
        record.status = ExtensionCardStatus::VerifiedDisabled;
        Ok(record.status)
    }

    pub fn apply_action(
        &mut self,
        action: ExtensionBridgeAction,
    ) -> Result<ExtensionCardStatus, WhiteboxExtensionBridgeError> {
        match action {
            ExtensionBridgeAction::EnableExtension(id) => self.enable_extension(&id),
            ExtensionBridgeAction::DisableExtension(id) => self.disable_extension(&id),
            ExtensionBridgeAction::QuarantineExtension {
                extension_id,
                reason_zh,
            } => self.quarantine_extension(&extension_id, reason_zh),
            ExtensionBridgeAction::ReverifyExtension {
                extension_id,
                now_epoch_secs,
            } => {
                let current = self.extensions.get(&extension_id).cloned().ok_or_else(|| {
                    WhiteboxExtensionBridgeError::ExtensionNotFound {
                        extension_id: extension_id.clone(),
                    }
                })?;
                self.reverify_extension(
                    &extension_id,
                    current.signature,
                    current.sandbox,
                    now_epoch_secs,
                )
            }
        }
    }

    #[must_use]
    pub fn build_snapshot_vm(&self) -> ExtensionBridgeSnapshotVm {
        let mut enabled_count = 0usize;
        let mut disabled_count = 0usize;
        let mut quarantined_count = 0usize;
        let mut signature_invalid_count = 0usize;
        let mut score_sum = 0u64;
        let mut cards = Vec::with_capacity(self.extensions.len());

        for record in self.extensions.values() {
            match record.status {
                ExtensionCardStatus::VerifiedEnabled => enabled_count += 1,
                ExtensionCardStatus::VerifiedDisabled => disabled_count += 1,
                ExtensionCardStatus::Quarantined => quarantined_count += 1,
                ExtensionCardStatus::SignatureInvalid => signature_invalid_count += 1,
            }
            score_sum += u64::from(record.sandbox.cert_score);
            cards.push(ExtensionCardViewVm {
                extension_id: record.extension_id.clone(),
                display_name: record.display_name_zh_cn.clone(),
                version: record.version.clone(),
                status: record.status,
                status_label_zh: record.status.label_zh().to_owned(),
                signature_badge_zh: record.signature.badge_zh().to_owned(),
                cert_score: record.sandbox.cert_score,
                cert_score_label_zh: record.sandbox.display_score_zh(),
                param_count: record.param_count,
                param_limit_label_zh: format!("{} / {}", record.param_count, MAX_EXTENSION_PARAMS),
                can_enable: record.status.can_enable_directly()
                    && record.signature.is_valid()
                    && record.sandbox.meets_threshold(self.min_cert_score),
                requires_reverify: record.status.is_alert(),
                quarantine_reason_zh: record.quarantine_reason_zh.clone(),
            });
        }

        let total_count = self.extensions.len();
        let average_cert_score = if total_count == 0 {
            0
        } else {
            (score_sum / total_count as u64) as u8
        };
        let average_cert_label_zh = if total_count == 0 {
            "暂无扩展".to_owned()
        } else {
            format!("平均 {average_cert_score} 分")
        };

        ExtensionBridgeSnapshotVm {
            telemetry_consent_enabled: self.telemetry_consent_enabled,
            last_bundle_id: self.last_bundle_id.clone(),
            scrubbed_total_count: self.scrubbed_total_count,
            integrity_ok: self.integrity_ok,
            total_count,
            enabled_count,
            disabled_count,
            quarantined_count,
            signature_invalid_count,
            average_cert_score,
            average_cert_label_zh,
            min_cert_score_gate: self.min_cert_score,
            extensions: cards,
        }
    }
}

#[must_use]
pub fn is_hex_string_of_len(input: &str, expected_len: usize) -> bool {
    input.len() == expected_len && input.bytes().all(|b| b.is_ascii_hexdigit())
}

#[must_use]
pub fn is_valid_extension_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
}

pub fn validate_param_count_and_specs(
    extension_id: &str,
    declared_param_count: u16,
    specs: &[ExtensionParamDescriptor],
) -> Result<(), WhiteboxExtensionBridgeError> {
    let declared = usize::from(declared_param_count);
    if declared > MAX_EXTENSION_PARAMS {
        return Err(WhiteboxExtensionBridgeError::ParamLimitExceeded {
            extension_id: extension_id.to_owned(),
            count: declared,
            limit: MAX_EXTENSION_PARAMS,
        });
    }
    if specs.len() > MAX_EXTENSION_PARAMS {
        return Err(WhiteboxExtensionBridgeError::ParamLimitExceeded {
            extension_id: extension_id.to_owned(),
            count: specs.len(),
            limit: MAX_EXTENSION_PARAMS,
        });
    }
    if !specs.is_empty() && specs.len() != declared {
        return Err(WhiteboxExtensionBridgeError::InvalidParamSpec {
            extension_id: extension_id.to_owned(),
            reason_zh: format!(
                "声明参数数（{declared}）与实际参数描述数（{}）不一致",
                specs.len()
            ),
        });
    }

    let mut seen_ids = BTreeSet::new();
    for spec in specs {
        if !seen_ids.insert(spec.id) {
            return Err(WhiteboxExtensionBridgeError::DuplicateParamId {
                extension_id: extension_id.to_owned(),
                param_id: spec.id,
            });
        }
        if spec.slug.trim().is_empty() || spec.label_zh_cn.trim().is_empty() {
            return Err(WhiteboxExtensionBridgeError::InvalidParamSpec {
                extension_id: extension_id.to_owned(),
                reason_zh: format!("参数 {} 缺少标识或中文名称", spec.id),
            });
        }
        if !spec.min_value.is_finite()
            || !spec.max_value.is_finite()
            || !spec.default_value.is_finite()
        {
            return Err(WhiteboxExtensionBridgeError::InvalidParamSpec {
                extension_id: extension_id.to_owned(),
                reason_zh: format!("参数 {} 存在非有限数值", spec.id),
            });
        }
        if spec.min_value >= spec.max_value {
            return Err(WhiteboxExtensionBridgeError::InvalidParamSpec {
                extension_id: extension_id.to_owned(),
                reason_zh: format!("参数 {} 最小值必须小于最大值", spec.id),
            });
        }
        if spec.default_value < spec.min_value || spec.default_value > spec.max_value {
            return Err(WhiteboxExtensionBridgeError::InvalidParamSpec {
                extension_id: extension_id.to_owned(),
                reason_zh: format!("参数 {} 默认值超出允许区间", spec.id),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_sha256() -> String {
        "a".repeat(SHA256_HEX_LEN)
    }

    fn valid_signature_hex() -> String {
        "b".repeat(ED25519_SIGNATURE_HEX_LEN)
    }

    fn valid_sig_state(verified: bool) -> ExtensionSignatureState {
        ExtensionSignatureState {
            key_id: "key-release-2026".to_owned(),
            payload_sha256_hex: valid_sha256(),
            signature_hex: valid_signature_hex(),
            signature_verified: verified,
            key_revoked: false,
            sdk_api_version: WHITEBOX_SDK_API_VERSION,
        }
    }

    fn passing_sandbox(score: u8) -> SandboxCertSummary {
        SandboxCertSummary {
            zero_nan_inf: true,
            denormal_safe: true,
            rt_vs_offline_max_delta: 2e-7,
            peak_block_budget_ratio: 0.42,
            passed: true,
            cert_score: score,
        }
    }

    fn sample_param(id: u32) -> ExtensionParamDescriptor {
        ExtensionParamDescriptor {
            id,
            slug: format!("gain_{id}"),
            label_zh_cn: format!("增益 {id}"),
            unit: "dB".to_owned(),
            min_value: -24.0,
            max_value: 24.0,
            default_value: 0.0,
            curve: ExtensionParamCurve::Linear,
            automatable: true,
        }
    }

    fn sample_record(id: &str, name: &str) -> WhiteboxExtensionRecord {
        WhiteboxExtensionRecord {
            extension_id: id.to_owned(),
            display_name_zh_cn: name.to_owned(),
            version: "1.2.0".to_owned(),
            author: "未界音频".to_owned(),
            status: ExtensionCardStatus::VerifiedDisabled,
            signature: valid_sig_state(true),
            sandbox: passing_sandbox(96),
            param_count: 2,
            params: vec![sample_param(1), sample_param(2)],
            last_verified_epoch_secs: Some(1_798_000_000),
            quarantine_reason_zh: None,
        }
    }

    #[test]
    fn register_valid_extension_and_enable_disable_flow() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");

        let reg = bridge.register_extension(sample_record("org.unbound.eq", "白盒参量均衡"));
        assert_eq!(reg, Ok(ExtensionCardStatus::VerifiedDisabled));

        let enabled = bridge.enable_extension("org.unbound.eq");
        assert_eq!(enabled, Ok(ExtensionCardStatus::VerifiedEnabled));

        let disabled = bridge.disable_extension("org.unbound.eq");
        assert_eq!(disabled, Ok(ExtensionCardStatus::VerifiedDisabled));
    }

    #[test]
    fn quarantine_blocks_enable_until_reverified() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");

        let reg = bridge.register_extension(sample_record("org.unbound.comp", "母带压缩器"));
        assert_eq!(reg, Ok(ExtensionCardStatus::VerifiedDisabled));

        let quarantined = bridge.quarantine_extension("org.unbound.comp", "检测到哈希漂移");
        assert_eq!(quarantined, Ok(ExtensionCardStatus::Quarantined));

        let blocked = bridge.enable_extension("org.unbound.comp");
        assert_eq!(
            blocked,
            Err(WhiteboxExtensionBridgeError::UnverifiedEnableForbidden {
                extension_id: "org.unbound.comp".to_owned(),
                status: ExtensionCardStatus::Quarantined,
            })
        );

        let reverified = bridge.reverify_extension(
            "org.unbound.comp",
            valid_sig_state(true),
            passing_sandbox(92),
            1_798_100_000,
        );
        assert_eq!(reverified, Ok(ExtensionCardStatus::VerifiedDisabled));

        let enabled = bridge.enable_extension("org.unbound.comp");
        assert_eq!(enabled, Ok(ExtensionCardStatus::VerifiedEnabled));
    }

    #[test]
    fn invalid_signature_auto_marks_invalid_and_forbids_enable() {
        let mut bridge = WhiteboxExtensionBridge::new();
        let mut rec = sample_record("org.unbound.reverb", "厅堂混响");
        rec.signature.signature_verified = false;
        rec.status = ExtensionCardStatus::VerifiedEnabled;

        let reg = bridge.register_extension(rec);
        assert_eq!(reg, Ok(ExtensionCardStatus::SignatureInvalid));

        let enable = bridge.enable_extension("org.unbound.reverb");
        assert!(matches!(
            enable,
            Err(WhiteboxExtensionBridgeError::UnverifiedEnableForbidden {
                status: ExtensionCardStatus::SignatureInvalid,
                ..
            })
        ));
    }

    #[test]
    fn revoked_key_quarantines_existing_extensions() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");

        let reg = bridge.register_extension(sample_record("org.unbound.sat", "磁带饱和"));
        assert_eq!(reg, Ok(ExtensionCardStatus::VerifiedDisabled));
        assert_eq!(
            bridge.enable_extension("org.unbound.sat"),
            Ok(ExtensionCardStatus::VerifiedEnabled)
        );

        bridge.revoke_key("key-release-2026");
        let found = bridge.get_extension("org.unbound.sat");
        assert!(found.is_some());
        if let Some(record) = found {
            assert_eq!(record.status, ExtensionCardStatus::SignatureInvalid);
            assert!(record.signature.key_revoked);
            assert_eq!(record.signature.badge_zh(), "密钥已吊销");
        }

        let reverify = bridge.reverify_extension(
            "org.unbound.sat",
            valid_sig_state(true),
            passing_sandbox(98),
            1_798_200_000,
        );
        assert!(matches!(
            reverify,
            Err(WhiteboxExtensionBridgeError::KeyRevoked { .. })
        ));
    }

    #[test]
    fn param_limit_exceeded_is_rejected() {
        let mut bridge = WhiteboxExtensionBridge::new();
        let mut rec = sample_record("org.unbound.heavy", "超限扩展");
        rec.param_count = (MAX_EXTENSION_PARAMS + 1) as u16;
        rec.params.clear();

        let err = bridge.register_extension(rec);
        assert_eq!(
            err,
            Err(WhiteboxExtensionBridgeError::ParamLimitExceeded {
                extension_id: "org.unbound.heavy".to_owned(),
                count: MAX_EXTENSION_PARAMS + 1,
                limit: MAX_EXTENSION_PARAMS,
            })
        );
    }

    #[test]
    fn param_validation_rejects_duplicate_and_out_of_range_default() {
        let dup = validate_param_count_and_specs(
            "org.unbound.dup",
            2,
            &[sample_param(7), sample_param(7)],
        );
        assert_eq!(
            dup,
            Err(WhiteboxExtensionBridgeError::DuplicateParamId {
                extension_id: "org.unbound.dup".to_owned(),
                param_id: 7,
            })
        );

        let mut bad = sample_param(1);
        bad.default_value = 99.0;
        let out_of_range = validate_param_count_and_specs("org.unbound.range", 1, &[bad]);
        assert!(matches!(
            out_of_range,
            Err(WhiteboxExtensionBridgeError::InvalidParamSpec { .. })
        ));
    }

    #[test]
    fn param_validation_accepts_exact_upper_limit() {
        let params: Vec<ExtensionParamDescriptor> = (0..MAX_EXTENSION_PARAMS)
            .map(|i| sample_param(i as u32))
            .collect();
        let ok = validate_param_count_and_specs(
            "org.unbound.max128",
            MAX_EXTENSION_PARAMS as u16,
            &params,
        );
        assert_eq!(ok, Ok(()));
    }

    #[test]
    fn sandbox_cert_score_display_and_threshold_gate() {
        let excellent = passing_sandbox(96);
        assert_eq!(excellent.grade_zh(), "优秀");
        assert_eq!(excellent.display_score_zh(), "96 分（优秀）");
        assert!(excellent.meets_threshold(80));

        let good = passing_sandbox(88);
        assert_eq!(good.display_score_zh(), "88 分（良好）");

        let pass = passing_sandbox(80);
        assert_eq!(pass.display_score_zh(), "80 分（合格）");

        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.set_min_cert_score(85);
        let mut rec = sample_record("org.unbound.low", "低分扩展");
        rec.sandbox = passing_sandbox(72);

        let status = bridge.register_extension(rec);
        assert_eq!(status, Ok(ExtensionCardStatus::Quarantined));
        assert!(matches!(
            bridge.enable_extension("org.unbound.low"),
            Err(WhiteboxExtensionBridgeError::UnverifiedEnableForbidden { .. })
        ));
    }

    #[test]
    fn reverify_rejects_sdk_api_version_mismatch_and_untrusted_key() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");
        let _ = bridge.register_extension(sample_record("org.unbound.ver", "版本测试"));

        let mut bad_ver = valid_sig_state(true);
        bad_ver.sdk_api_version = WHITEBOX_SDK_API_VERSION + 1;
        assert!(matches!(
            bridge.reverify_extension("org.unbound.ver", bad_ver, passing_sandbox(95), 100),
            Err(WhiteboxExtensionBridgeError::SdkApiVersionMismatch { .. })
        ));

        let mut untrusted = valid_sig_state(true);
        untrusted.key_id = "key-unknown".to_owned();
        assert!(matches!(
            bridge.reverify_extension("org.unbound.ver", untrusted, passing_sandbox(95), 101),
            Err(WhiteboxExtensionBridgeError::SignatureVerificationFailed { .. })
        ));
    }

    #[test]
    fn snapshot_vm_aggregates_counts_and_chinese_labels() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");
        bridge.update_diagnostic_summary(true, Some("diag-20261231-01".to_owned()), 14, true);

        let mut r1 = sample_record("org.unbound.a", "扩展甲");
        r1.status = ExtensionCardStatus::VerifiedEnabled;
        r1.sandbox = passing_sandbox(96);

        let mut r2 = sample_record("org.unbound.b", "扩展乙");
        r2.status = ExtensionCardStatus::VerifiedDisabled;
        r2.sandbox = passing_sandbox(88);

        let mut r3 = sample_record("org.unbound.c", "扩展丙");
        r3.signature.signature_verified = false;
        r3.sandbox = passing_sandbox(50);

        let _ = bridge.register_extension(r1);
        let _ = bridge.register_extension(r2);
        let _ = bridge.register_extension(r3);

        let vm = bridge.build_snapshot_vm();
        assert_eq!(vm.total_count, 3);
        assert_eq!(vm.enabled_count, 1);
        assert_eq!(vm.disabled_count, 1);
        assert_eq!(vm.signature_invalid_count, 1);
        assert_eq!(vm.quarantined_count, 0);
        assert_eq!(vm.average_cert_score, 78);
        assert_eq!(vm.average_cert_label_zh, "平均 78 分");
        assert!(vm.telemetry_consent_enabled);
        assert_eq!(vm.last_bundle_id.as_deref(), Some("diag-20261231-01"));
        assert_eq!(vm.scrubbed_total_count, 14);
        assert!(vm.integrity_ok);
        assert_eq!(vm.extensions[0].param_limit_label_zh, "2 / 128");
        assert_eq!(vm.extensions[0].status_label_zh, "已验证并启用");
        assert_eq!(vm.extensions[2].status_label_zh, "签名无效");
        assert!(vm.extensions[2].requires_reverify);
        assert!(!vm.extensions[2].can_enable);
    }

    #[test]
    fn apply_action_routes_all_variants() {
        let mut bridge = WhiteboxExtensionBridge::new();
        bridge.trust_key("key-release-2026");
        let _ = bridge.register_extension(sample_record("org.unbound.act", "动作测试"));

        assert_eq!(
            bridge.apply_action(ExtensionBridgeAction::EnableExtension(
                "org.unbound.act".to_owned()
            )),
            Ok(ExtensionCardStatus::VerifiedEnabled)
        );
        assert_eq!(
            bridge.apply_action(ExtensionBridgeAction::DisableExtension(
                "org.unbound.act".to_owned()
            )),
            Ok(ExtensionCardStatus::VerifiedDisabled)
        );
        assert_eq!(
            bridge.apply_action(ExtensionBridgeAction::QuarantineExtension {
                extension_id: "org.unbound.act".to_owned(),
                reason_zh: "安全审计隔离".to_owned(),
            }),
            Ok(ExtensionCardStatus::Quarantined)
        );
        assert!(matches!(
            bridge.apply_action(ExtensionBridgeAction::ReverifyExtension {
                extension_id: "org.unbound.act".to_owned(),
                now_epoch_secs: 1_798_300_000,
            }),
            Err(WhiteboxExtensionBridgeError::SignatureVerificationFailed { .. })
        ));
    }

    #[test]
    fn extension_id_and_hex_helpers_reject_bad_inputs() {
        assert!(is_valid_extension_id("org.unbound.eq-v1_2"));
        assert!(!is_valid_extension_id(""));
        assert!(!is_valid_extension_id("org/unbound/eq"));
        assert!(is_hex_string_of_len(&valid_sha256(), SHA256_HEX_LEN));
        assert!(!is_hex_string_of_len("zz", 2));
        assert_eq!(ExtensionParamCurve::Logarithmic.label_zh(), "对数");
        assert_eq!(ExtensionParamCurve::Stepped.label_zh(), "阶梯");
        assert_eq!(ExtensionParamCurve::Toggle.label_zh(), "开关");
    }
}
