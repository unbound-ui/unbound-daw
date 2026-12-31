use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DOMAIN_LEASE_V1: &[u8] = b"UBDAW-OFFLINE-LEASE-V1\0";
const DOMAIN_CRL_V1: &[u8] = b"UBDAW-CRL-SIGN-V1\0";
const MAX_ID_BYTES: usize = 128;
const MAX_REVOKED_ENTRIES: usize = 4096;
const MAX_TRUSTED_KEYS: usize = 256;
const MAX_FEATURE_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
const DEFAULT_MAX_GRACE_S: u64 = 7 * 86_400;
const DEFAULT_WARNING_THRESHOLD_S: u64 = 86_400;
const DEFAULT_MAX_CLOCK_ROLLBACK_S: u64 = 300;
const DEFAULT_MAX_CRL_AGE_S: u64 = 30 * 86_400;
const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LicenseTier {
    Trial,
    Standard,
    Studio,
    Enterprise,
}

impl LicenseTier {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Trial => "trial",
            Self::Standard => "standard",
            Self::Studio => "studio",
            Self::Enterprise => "enterprise",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Trial => "试用版",
            Self::Standard => "标准版",
            Self::Studio => "工作室版",
            Self::Enterprise => "企业版",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RevocationReason {
    KeyCompromised,
    LicenseRefunded,
    PolicyViolation,
    SupersededByRenewal,
    PluginBuildWithdrawn,
}

impl RevocationReason {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::KeyCompromised => "key_compromised",
            Self::LicenseRefunded => "license_refunded",
            Self::PolicyViolation => "policy_violation",
            Self::SupersededByRenewal => "superseded_by_renewal",
            Self::PluginBuildWithdrawn => "plugin_build_withdrawn",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::KeyCompromised => "签名密钥泄露",
            Self::LicenseRefunded => "授权已退款回收",
            Self::PolicyViolation => "违反授权合规策略",
            Self::SupersededByRenewal => "已被续期令牌替换",
            Self::PluginBuildWithdrawn => "插件版本已撤回",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineGraceState {
    Active,
    GracePeriod { remaining_grace_s: u64 },
    GraceWarning { remaining_grace_s: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfflineGraceError {
    EmptyIdentifier,
    IdentifierTooLong,
    InvalidIdentifierCharacter,
    InvalidHexLength,
    InvalidHexCharacter,
    InvalidTimeWindow,
    FeatureBitsOutOfRange,
    TrustedKeyCapacityExceeded,
    RevocationCapacityExceeded,
    UnknownSigningKey,
    SigningKeyRevoked,
    SigningKeyExpired,
    SigningKeyNotYetValid,
    InvalidTokenSignature,
    InvalidRevocationSignature,
    TokenRevoked { reason: RevocationReason },
    PluginDigestRevoked,
    RevocationListRollback,
    RevocationListExpired,
    RevocationListStale,
    ClockRollbackDetected,
    LeaseSequenceRollback,
    LeaseNotYetValid,
    OfflineGraceExhausted,
    InvalidPolicyBounds,
}

impl fmt::Display for OfflineGraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier => f.write_str("标识符不能为空"),
            Self::IdentifierTooLong => f.write_str("标识符长度超出安全上限"),
            Self::InvalidIdentifierCharacter => f.write_str("标识符包含非法字符"),
            Self::InvalidHexLength => f.write_str("摘要或签名十六进制长度不符合规范"),
            Self::InvalidHexCharacter => f.write_str("摘要或签名包含非法十六进制字符"),
            Self::InvalidTimeWindow => f.write_str("授权或吊销列表时间窗口无效"),
            Self::FeatureBitsOutOfRange => f.write_str("授权功能位掩码超出允许范围"),
            Self::TrustedKeyCapacityExceeded => f.write_str("受信任签名密钥数量超出上限"),
            Self::RevocationCapacityExceeded => f.write_str("吊销列表条目数量超出上限"),
            Self::UnknownSigningKey => f.write_str("未找到对应的受信任签名密钥"),
            Self::SigningKeyRevoked => f.write_str("签名密钥已被吊销"),
            Self::SigningKeyExpired => f.write_str("签名密钥已过期"),
            Self::SigningKeyNotYetValid => f.write_str("签名密钥尚未生效"),
            Self::InvalidTokenSignature => f.write_str("离线授权令牌签名校验失败"),
            Self::InvalidRevocationSignature => f.write_str("吊销列表签名校验失败"),
            Self::TokenRevoked { reason } => {
                write!(f, "离线授权令牌已被吊销：{}", reason.display_label())
            }
            Self::PluginDigestRevoked => f.write_str("插件摘要已被列入吊销黑名单"),
            Self::RevocationListRollback => f.write_str("检测到吊销列表序号回滚"),
            Self::RevocationListExpired => f.write_str("签名令牌吊销列表已过期"),
            Self::RevocationListStale => f.write_str("签名令牌吊销列表签发时间过旧"),
            Self::ClockRollbackDetected => f.write_str("检测到系统时钟异常回拨"),
            Self::LeaseSequenceRollback => f.write_str("检测到离线授权租约序号回滚"),
            Self::LeaseNotYetValid => f.write_str("离线授权令牌尚未到达生效时间"),
            Self::OfflineGraceExhausted => f.write_str("离线授权宽限期已耗尽，请联网重新签发"),
            Self::InvalidPolicyBounds => f.write_str("离线宽限期策略参数超出有效范围"),
        }
    }
}

impl std::error::Error for OfflineGraceError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineGracePolicy {
    pub max_grace_s: u64,
    pub warning_threshold_s: u64,
    pub max_clock_rollback_s: u64,
    pub max_crl_age_s: u64,
    pub require_monotonic_lease_seq: bool,
    pub allowed_feature_mask: u64,
}

impl Default for OfflineGracePolicy {
    fn default() -> Self {
        Self {
            max_grace_s: DEFAULT_MAX_GRACE_S,
            warning_threshold_s: DEFAULT_WARNING_THRESHOLD_S,
            max_clock_rollback_s: DEFAULT_MAX_CLOCK_ROLLBACK_S,
            max_crl_age_s: DEFAULT_MAX_CRL_AGE_S,
            require_monotonic_lease_seq: true,
            allowed_feature_mask: MAX_FEATURE_MASK,
        }
    }
}

impl OfflineGracePolicy {
    pub fn validate(&self) -> Result<(), OfflineGraceError> {
        if self.max_grace_s == 0 {
            return Err(OfflineGraceError::InvalidPolicyBounds);
        }
        if self.warning_threshold_s > self.max_grace_s {
            return Err(OfflineGraceError::InvalidPolicyBounds);
        }
        if self.max_crl_age_s == 0 {
            return Err(OfflineGraceError::InvalidPolicyBounds);
        }
        if (self.allowed_feature_mask & !MAX_FEATURE_MASK) != 0 {
            return Err(OfflineGraceError::FeatureBitsOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockAnchor {
    pub last_observed_unix_s: u64,
    pub last_lease_seq: u64,
    pub last_crl_seq: u64,
}

impl ClockAnchor {
    pub fn initial(now_unix_s: u64) -> Self {
        Self {
            last_observed_unix_s: now_unix_s,
            last_lease_seq: 0,
            last_crl_seq: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKeyEntry {
    pub key_id: String,
    pub shared_secret_hex: String,
    pub not_before_unix_s: u64,
    pub not_after_unix_s: u64,
    pub revoked: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedKeyStore {
    entries: BTreeMap<String, TrustedKeyEntry>,
}

impl TrustedKeyStore {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, entry: TrustedKeyEntry) -> Result<(), OfflineGraceError> {
        validate_identifier(&entry.key_id)?;
        validate_hex_len(&entry.shared_secret_hex, 64)?;
        if entry.not_after_unix_s <= entry.not_before_unix_s {
            return Err(OfflineGraceError::InvalidTimeWindow);
        }
        if !self.entries.contains_key(&entry.key_id) && self.entries.len() >= MAX_TRUSTED_KEYS {
            return Err(OfflineGraceError::TrustedKeyCapacityExceeded);
        }
        self.entries.insert(entry.key_id.clone(), entry);
        Ok(())
    }

    pub fn get(&self, key_id: &str) -> Option<&TrustedKeyEntry> {
        self.entries.get(key_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn revoke_key(&mut self, key_id: &str) -> bool {
        if let Some(entry) = self.entries.get_mut(key_id) {
            entry.revoked = true;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineLeaseToken {
    pub token_id: String,
    pub plugin_id: String,
    pub licensee_fingerprint_hex: String,
    pub key_id: String,
    pub tier: LicenseTier,
    pub issued_at_unix_s: u64,
    pub expires_at_unix_s: u64,
    pub lease_seq: u64,
    pub max_offline_grace_s: u64,
    pub feature_bits: u64,
    pub plugin_digest_hex: String,
    pub signature_hex: String,
}

impl OfflineLeaseToken {
    pub fn canonical_payload(&self) -> Vec<u8> {
        let text = format!(
            "feature_bits={}\nissued_at={}\nkey_id={}\nlease_seq={}\nlicensee={}\nmax_grace={}\nplugin_digest={}\nplugin_id={}\ntier={}\ntoken_id={}\nexpires_at={}",
            self.feature_bits,
            self.issued_at_unix_s,
            self.key_id,
            self.lease_seq,
            self.licensee_fingerprint_hex,
            self.max_offline_grace_s,
            self.plugin_digest_hex,
            self.plugin_id,
            self.tier.as_code(),
            self.token_id,
            self.expires_at_unix_s,
        );
        let mut bytes = Vec::with_capacity(DOMAIN_LEASE_V1.len() + text.len());
        bytes.extend_from_slice(DOMAIN_LEASE_V1);
        bytes.extend_from_slice(text.as_bytes());
        bytes
    }

    pub fn sign_with_key_hex(&mut self, secret_hex: &str) -> Result<(), OfflineGraceError> {
        let secret = decode_hex_fixed_32(secret_hex)?;
        let sig = hmac_sha256(&secret, &self.canonical_payload());
        self.signature_hex = encode_hex(&sig);
        Ok(())
    }

    pub fn validate_structure(&self, policy: &OfflineGracePolicy) -> Result<(), OfflineGraceError> {
        validate_identifier(&self.token_id)?;
        validate_identifier(&self.plugin_id)?;
        validate_identifier(&self.key_id)?;
        validate_hex_len(&self.licensee_fingerprint_hex, 64)?;
        validate_hex_len(&self.plugin_digest_hex, 64)?;
        validate_hex_len(&self.signature_hex, 64)?;
        if self.expires_at_unix_s <= self.issued_at_unix_s {
            return Err(OfflineGraceError::InvalidTimeWindow);
        }
        if (self.feature_bits & !MAX_FEATURE_MASK) != 0 {
            return Err(OfflineGraceError::FeatureBitsOutOfRange);
        }
        if (self.feature_bits & !policy.allowed_feature_mask) != 0 {
            return Err(OfflineGraceError::FeatureBitsOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevocationEntry {
    pub token_id: String,
    pub plugin_id: String,
    pub revoked_at_unix_s: u64,
    pub reason: RevocationReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenRevocationList {
    pub crl_seq: u64,
    pub issued_at_unix_s: u64,
    pub expires_at_unix_s: u64,
    pub signer_key_id: String,
    pub revoked_keys: BTreeSet<String>,
    pub revoked_tokens: BTreeMap<String, RevocationEntry>,
    pub revoked_plugin_digests: BTreeSet<String>,
    pub signature_hex: String,
}

impl TokenRevocationList {
    pub fn canonical_payload(&self) -> Vec<u8> {
        let mut text = format!(
            "crl_seq={}\nexpires_at={}\nissued_at={}\nsigner_key_id={}\n",
            self.crl_seq, self.expires_at_unix_s, self.issued_at_unix_s, self.signer_key_id,
        );
        for key in &self.revoked_keys {
            text.push_str("revoked_key=");
            text.push_str(key);
            text.push('\n');
        }
        for digest in &self.revoked_plugin_digests {
            text.push_str("revoked_digest=");
            text.push_str(digest);
            text.push('\n');
        }
        for (id, entry) in &self.revoked_tokens {
            text.push_str(&format!(
                "revoked_token={}:{}:{}:{}\n",
                id,
                entry.plugin_id,
                entry.revoked_at_unix_s,
                entry.reason.as_code()
            ));
        }
        let mut bytes = Vec::with_capacity(DOMAIN_CRL_V1.len() + text.len());
        bytes.extend_from_slice(DOMAIN_CRL_V1);
        bytes.extend_from_slice(text.as_bytes());
        bytes
    }

    pub fn sign_with_key_hex(&mut self, secret_hex: &str) -> Result<(), OfflineGraceError> {
        let secret = decode_hex_fixed_32(secret_hex)?;
        let sig = hmac_sha256(&secret, &self.canonical_payload());
        self.signature_hex = encode_hex(&sig);
        Ok(())
    }

    pub fn validate_structure(&self) -> Result<(), OfflineGraceError> {
        validate_identifier(&self.signer_key_id)?;
        validate_hex_len(&self.signature_hex, 64)?;
        if self.expires_at_unix_s <= self.issued_at_unix_s {
            return Err(OfflineGraceError::InvalidTimeWindow);
        }
        if self.revoked_keys.len() + self.revoked_tokens.len() + self.revoked_plugin_digests.len()
            > MAX_REVOKED_ENTRIES
        {
            return Err(OfflineGraceError::RevocationCapacityExceeded);
        }
        for key in &self.revoked_keys {
            validate_identifier(key)?;
        }
        for digest in &self.revoked_plugin_digests {
            validate_hex_len(digest, 64)?;
        }
        for (key, entry) in &self.revoked_tokens {
            validate_identifier(key)?;
            validate_identifier(&entry.token_id)?;
            validate_identifier(&entry.plugin_id)?;
            if key != &entry.token_id {
                return Err(OfflineGraceError::InvalidIdentifierCharacter);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineGraceReport {
    pub state: OfflineGraceState,
    pub token_id: String,
    pub plugin_id: String,
    pub tier: LicenseTier,
    pub remaining_lease_s: u64,
    pub remaining_grace_s: u64,
    pub effective_grace_window_s: u64,
    pub effective_feature_bits: u64,
    pub next_anchor: ClockAnchor,
    pub audit_digest_hex: String,
}

impl OfflineGraceReport {
    pub fn to_canonical_json(&self) -> String {
        let state_code = match self.state {
            OfflineGraceState::Active => "active",
            OfflineGraceState::GracePeriod { .. } => "grace_period",
            OfflineGraceState::GraceWarning { .. } => "grace_warning",
        };
        format!(
            "{{\"audit_digest_hex\":\"{}\",\"effective_feature_bits\":{},\"effective_grace_window_s\":{},\"last_crl_seq\":{},\"last_lease_seq\":{},\"last_observed_unix_s\":{},\"plugin_id\":\"{}\",\"remaining_grace_s\":{},\"remaining_lease_s\":{},\"state\":\"{}\",\"tier\":\"{}\",\"token_id\":\"{}\"}}",
            self.audit_digest_hex,
            self.effective_feature_bits,
            self.effective_grace_window_s,
            self.next_anchor.last_crl_seq,
            self.next_anchor.last_lease_seq,
            self.next_anchor.last_observed_unix_s,
            self.plugin_id,
            self.remaining_grace_s,
            self.remaining_lease_s,
            state_code,
            self.tier.as_code(),
            self.token_id,
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraceAuditSummary {
    pub total_checked: u64,
    pub active_count: u64,
    pub grace_period_count: u64,
    pub grace_warning_count: u64,
    pub rejected_count: u64,
    pub counts_by_tier: BTreeMap<String, u64>,
}

impl GraceAuditSummary {
    pub fn record_ok(&mut self, report: &OfflineGraceReport) {
        self.total_checked = self.total_checked.saturating_add(1);
        match report.state {
            OfflineGraceState::Active => {
                self.active_count = self.active_count.saturating_add(1);
            }
            OfflineGraceState::GracePeriod { .. } => {
                self.grace_period_count = self.grace_period_count.saturating_add(1);
            }
            OfflineGraceState::GraceWarning { .. } => {
                self.grace_warning_count = self.grace_warning_count.saturating_add(1);
            }
        }
        let slot = self
            .counts_by_tier
            .entry(report.tier.as_code().to_string())
            .or_insert(0);
        *slot = slot.saturating_add(1);
    }

    pub fn record_rejected(&mut self) {
        self.total_checked = self.total_checked.saturating_add(1);
        self.rejected_count = self.rejected_count.saturating_add(1);
    }
}

pub fn evaluate_offline_lease(
    token: &OfflineLeaseToken,
    crl: &TokenRevocationList,
    keys: &TrustedKeyStore,
    policy: &OfflineGracePolicy,
    anchor: &ClockAnchor,
    now_unix_s: u64,
) -> Result<OfflineGraceReport, OfflineGraceError> {
    policy.validate()?;
    token.validate_structure(policy)?;
    crl.validate_structure()?;

    if now_unix_s.saturating_add(policy.max_clock_rollback_s) < anchor.last_observed_unix_s {
        return Err(OfflineGraceError::ClockRollbackDetected);
    }

    if crl.crl_seq < anchor.last_crl_seq {
        return Err(OfflineGraceError::RevocationListRollback);
    }
    if now_unix_s > crl.expires_at_unix_s {
        return Err(OfflineGraceError::RevocationListExpired);
    }
    if now_unix_s.saturating_sub(crl.issued_at_unix_s) > policy.max_crl_age_s {
        return Err(OfflineGraceError::RevocationListStale);
    }

    let crl_key = verify_key_active(keys, &crl.signer_key_id, &crl.revoked_keys, now_unix_s)?;
    let crl_secret = decode_hex_fixed_32(&crl_key.shared_secret_hex)?;
    let expected_crl_sig = hmac_sha256(&crl_secret, &crl.canonical_payload());
    let actual_crl_sig = decode_hex_fixed_32(&crl.signature_hex)?;
    if !constant_time_eq(&expected_crl_sig, &actual_crl_sig) {
        return Err(OfflineGraceError::InvalidRevocationSignature);
    }

    let token_key = verify_key_active(keys, &token.key_id, &crl.revoked_keys, now_unix_s)?;
    let token_secret = decode_hex_fixed_32(&token_key.shared_secret_hex)?;
    let expected_token_sig = hmac_sha256(&token_secret, &token.canonical_payload());
    let actual_token_sig = decode_hex_fixed_32(&token.signature_hex)?;
    if !constant_time_eq(&expected_token_sig, &actual_token_sig) {
        return Err(OfflineGraceError::InvalidTokenSignature);
    }

    if let Some(entry) = crl.revoked_tokens.get(&token.token_id) {
        return Err(OfflineGraceError::TokenRevoked {
            reason: entry.reason,
        });
    }
    let normalized_digest = token.plugin_digest_hex.to_ascii_lowercase();
    if crl.revoked_plugin_digests.contains(&normalized_digest) {
        return Err(OfflineGraceError::PluginDigestRevoked);
    }

    if policy.require_monotonic_lease_seq && token.lease_seq < anchor.last_lease_seq {
        return Err(OfflineGraceError::LeaseSequenceRollback);
    }

    if now_unix_s.saturating_add(policy.max_clock_rollback_s) < token.issued_at_unix_s {
        return Err(OfflineGraceError::LeaseNotYetValid);
    }

    let effective_grace_window_s = policy.max_grace_s.min(token.max_offline_grace_s);
    let grace_deadline = token
        .expires_at_unix_s
        .saturating_add(effective_grace_window_s);
    if now_unix_s > grace_deadline {
        return Err(OfflineGraceError::OfflineGraceExhausted);
    }

    let remaining_lease_s = token.expires_at_unix_s.saturating_sub(now_unix_s);
    let remaining_grace_s = grace_deadline.saturating_sub(now_unix_s);
    let state = if now_unix_s <= token.expires_at_unix_s {
        OfflineGraceState::Active
    } else if remaining_grace_s <= policy.warning_threshold_s {
        OfflineGraceState::GraceWarning { remaining_grace_s }
    } else {
        OfflineGraceState::GracePeriod { remaining_grace_s }
    };

    let next_anchor = ClockAnchor {
        last_observed_unix_s: anchor.last_observed_unix_s.max(now_unix_s),
        last_lease_seq: anchor.last_lease_seq.max(token.lease_seq),
        last_crl_seq: anchor.last_crl_seq.max(crl.crl_seq),
    };

    let digest_input = format!(
        "{}|{}|{}|{}|{}|{}|{}",
        token.token_id,
        token.plugin_id,
        crl.crl_seq,
        now_unix_s,
        remaining_lease_s,
        remaining_grace_s,
        token.feature_bits & policy.allowed_feature_mask,
    );
    let audit_digest_hex = encode_hex(&sha256(digest_input.as_bytes()));

    Ok(OfflineGraceReport {
        state,
        token_id: token.token_id.clone(),
        plugin_id: token.plugin_id.clone(),
        tier: token.tier,
        remaining_lease_s,
        remaining_grace_s,
        effective_grace_window_s,
        effective_feature_bits: token.feature_bits & policy.allowed_feature_mask,
        next_anchor,
        audit_digest_hex,
    })
}

fn verify_key_active<'a>(
    keys: &'a TrustedKeyStore,
    key_id: &str,
    crl_revoked_keys: &BTreeSet<String>,
    now_unix_s: u64,
) -> Result<&'a TrustedKeyEntry, OfflineGraceError> {
    let entry = keys
        .get(key_id)
        .ok_or(OfflineGraceError::UnknownSigningKey)?;
    if entry.revoked || crl_revoked_keys.contains(key_id) {
        return Err(OfflineGraceError::SigningKeyRevoked);
    }
    if now_unix_s < entry.not_before_unix_s {
        return Err(OfflineGraceError::SigningKeyNotYetValid);
    }
    if now_unix_s > entry.not_after_unix_s {
        return Err(OfflineGraceError::SigningKeyExpired);
    }
    Ok(entry)
}

fn validate_identifier(value: &str) -> Result<(), OfflineGraceError> {
    if value.is_empty() {
        return Err(OfflineGraceError::EmptyIdentifier);
    }
    if value.len() > MAX_ID_BYTES {
        return Err(OfflineGraceError::IdentifierTooLong);
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return Err(OfflineGraceError::InvalidIdentifierCharacter);
    }
    Ok(())
}

fn validate_hex_len(value: &str, expected_len: usize) -> Result<(), OfflineGraceError> {
    if value.len() != expected_len {
        return Err(OfflineGraceError::InvalidHexLength);
    }
    if !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(OfflineGraceError::InvalidHexCharacter);
    }
    Ok(())
}

fn decode_hex_fixed_32(value: &str) -> Result<[u8; 32], OfflineGraceError> {
    validate_hex_len(value, 64)?;
    let mut out = [0u8; 32];
    let bytes = value.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8, OfflineGraceError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(OfflineGraceError::InvalidHexCharacter),
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let hi = b >> 4;
        let lo = b & 0x0f;
        out.push(nibble_char(hi));
        out.push(nibble_char(lo));
    }
    out
}

fn nibble_char(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => (b'a' + (n - 10)) as char,
    }
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn hmac_sha256(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..32 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&inner_hash);
    sha256(&outer)
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut buf = Vec::with_capacity(data.len() + 72);
    buf.extend_from_slice(data);
    buf.push(0x80);
    while (buf.len() % 64) != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in buf.chunks_exact(64) {
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let j = i * 4;
            *word = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests;
