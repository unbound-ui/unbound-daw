use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedactionError {
    EmptyField {
        field: &'static str,
    },
    InvalidBundleId(String),
    InvalidRuleId(String),
    InvalidSaltLength {
        actual: usize,
        min: usize,
    },
    DuplicateEntry {
        key: String,
    },
    EntryCountExceeded {
        actual: usize,
        limit: usize,
    },
    PayloadSizeExceeded {
        actual_bytes: usize,
        limit_bytes: usize,
    },
    RuleCountExceeded {
        actual: usize,
        limit: usize,
    },
    ResidualSensitiveData {
        category: &'static str,
        field: String,
    },
    PolicyViolation {
        detail: String,
    },
}

impl fmt::Display for RedactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "必填字段不能为空：{field}")
            }
            Self::InvalidBundleId(id) => {
                write!(f, "无效的遥测包标识：{id}")
            }
            Self::InvalidRuleId(id) => {
                write!(f, "无效的脱敏规则标识：{id}")
            }
            Self::InvalidSaltLength { actual, min } => {
                write!(
                    f,
                    "匿名化盐值长度不足：当前 {actual} 字节，至少需要 {min} 字节"
                )
            }
            Self::DuplicateEntry { key } => {
                write!(f, "遥测包存在重复键：{key}")
            }
            Self::EntryCountExceeded { actual, limit } => {
                write!(f, "遥测条目数量超出上限：当前 {actual}，上限 {limit}")
            }
            Self::PayloadSizeExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "遥测包负载超出上限：当前 {actual_bytes} 字节，上限 {limit_bytes} 字节"
                )
            }
            Self::RuleCountExceeded { actual, limit } => {
                write!(f, "自定义脱敏规则数量超出上限：当前 {actual}，上限 {limit}")
            }
            Self::ResidualSensitiveData { category, field } => {
                write!(
                    f,
                    "脱敏校验未通过：字段 {field} 仍残留敏感信息（{category}）"
                )
            }
            Self::PolicyViolation { detail } => {
                write!(f, "脱敏策略校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for RedactionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PrivacyLevel {
    Strict,
    Balanced,
    Diagnostic,
}

impl PrivacyLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Balanced => "balanced",
            Self::Diagnostic => "diagnostic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SensitiveCategory {
    ApiKey,
    BearerToken,
    PrivateKey,
    PasswordAssignment,
    EmailAddress,
    IpAddress,
    MacAddress,
    UserHomePath,
    WindowsUserPath,
    Hostname,
    Username,
    JwtToken,
    QuerySecret,
    HighRiskKey,
    CustomRule,
}

impl SensitiveCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ApiKey => "API密钥",
            Self::BearerToken => "认证令牌",
            Self::PrivateKey => "私钥块",
            Self::PasswordAssignment => "口令或密钥赋值",
            Self::EmailAddress => "电子邮箱",
            Self::IpAddress => "IP地址",
            Self::MacAddress => "MAC地址",
            Self::UserHomePath => "用户主目录路径",
            Self::WindowsUserPath => "Windows用户路径",
            Self::Hostname => "主机名",
            Self::Username => "用户名",
            Self::JwtToken => "JWT令牌",
            Self::QuerySecret => "URL查询敏感参数",
            Self::HighRiskKey => "高危敏感字段",
            Self::CustomRule => "自定义脱敏规则",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::ApiKey => "api_key",
            Self::BearerToken => "bearer_token",
            Self::PrivateKey => "private_key",
            Self::PasswordAssignment => "password_assignment",
            Self::EmailAddress => "email_address",
            Self::IpAddress => "ip_address",
            Self::MacAddress => "mac_address",
            Self::UserHomePath => "user_home_path",
            Self::WindowsUserPath => "windows_user_path",
            Self::Hostname => "hostname",
            Self::Username => "username",
            Self::JwtToken => "jwt_token",
            Self::QuerySecret => "query_secret",
            Self::HighRiskKey => "high_risk_key",
            Self::CustomRule => "custom_rule",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedactionAction {
    Mask,
    HashAlias,
    DropField,
    Placeholder,
}

impl RedactionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mask => "mask",
            Self::HashAlias => "hash_alias",
            Self::DropField => "drop_field",
            Self::Placeholder => "placeholder",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRedactionRule {
    pub id: String,
    pub pattern_literal: String,
    pub case_insensitive: bool,
    pub category: SensitiveCategory,
    pub action: RedactionAction,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionPolicy {
    pub level: PrivacyLevel,
    pub hash_salt: String,
    pub hash_prefix_len: usize,
    pub anonymize_paths: bool,
    pub use_hash_path_alias: bool,
    pub scrub_credentials: bool,
    pub scrub_emails: bool,
    pub scrub_ips: bool,
    pub scrub_mac_addresses: bool,
    pub drop_high_risk_keys: bool,
    pub max_entries: usize,
    pub max_payload_bytes: usize,
    pub max_custom_rules: usize,
    pub known_usernames: BTreeSet<String>,
    pub known_hostnames: BTreeSet<String>,
    pub high_risk_keys: BTreeSet<String>,
    pub allowed_path_roots: BTreeSet<String>,
    pub custom_rules: BTreeMap<String, CustomRedactionRule>,
}

impl RedactionPolicy {
    pub fn strict(hash_salt: impl Into<String>) -> Self {
        Self {
            level: PrivacyLevel::Strict,
            hash_salt: hash_salt.into(),
            hash_prefix_len: 12,
            anonymize_paths: true,
            use_hash_path_alias: true,
            scrub_credentials: true,
            scrub_emails: true,
            scrub_ips: true,
            scrub_mac_addresses: true,
            drop_high_risk_keys: true,
            max_entries: 4096,
            max_payload_bytes: 2 * 1024 * 1024,
            max_custom_rules: 64,
            known_usernames: BTreeSet::new(),
            known_hostnames: BTreeSet::new(),
            high_risk_keys: default_high_risk_keys(),
            allowed_path_roots: BTreeSet::new(),
            custom_rules: BTreeMap::new(),
        }
    }

    pub fn balanced(hash_salt: impl Into<String>) -> Self {
        Self {
            level: PrivacyLevel::Balanced,
            hash_salt: hash_salt.into(),
            hash_prefix_len: 8,
            anonymize_paths: true,
            use_hash_path_alias: false,
            scrub_credentials: true,
            scrub_emails: true,
            scrub_ips: true,
            scrub_mac_addresses: true,
            drop_high_risk_keys: true,
            max_entries: 8192,
            max_payload_bytes: 4 * 1024 * 1024,
            max_custom_rules: 64,
            known_usernames: BTreeSet::new(),
            known_hostnames: BTreeSet::new(),
            high_risk_keys: default_high_risk_keys(),
            allowed_path_roots: BTreeSet::new(),
            custom_rules: BTreeMap::new(),
        }
    }

    pub fn diagnostic(hash_salt: impl Into<String>) -> Self {
        Self {
            level: PrivacyLevel::Diagnostic,
            hash_salt: hash_salt.into(),
            hash_prefix_len: 8,
            anonymize_paths: true,
            use_hash_path_alias: false,
            scrub_credentials: true,
            scrub_emails: true,
            scrub_ips: false,
            scrub_mac_addresses: true,
            drop_high_risk_keys: true,
            max_entries: 16384,
            max_payload_bytes: 8 * 1024 * 1024,
            max_custom_rules: 64,
            known_usernames: BTreeSet::new(),
            known_hostnames: BTreeSet::new(),
            high_risk_keys: default_high_risk_keys(),
            allowed_path_roots: BTreeSet::new(),
            custom_rules: BTreeMap::new(),
        }
    }

    pub fn add_custom_rule(&mut self, rule: CustomRedactionRule) -> Result<(), RedactionError> {
        if !is_valid_identifier(&rule.id) {
            return Err(RedactionError::InvalidRuleId(rule.id));
        }
        if rule.pattern_literal.trim().is_empty() {
            return Err(RedactionError::EmptyField {
                field: "custom_rule.pattern_literal",
            });
        }
        if self.custom_rules.contains_key(&rule.id) {
            return Err(RedactionError::DuplicateEntry { key: rule.id });
        }
        if self.custom_rules.len() >= self.max_custom_rules {
            return Err(RedactionError::RuleCountExceeded {
                actual: self.custom_rules.len() + 1,
                limit: self.max_custom_rules,
            });
        }
        self.custom_rules.insert(rule.id.clone(), rule);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), RedactionError> {
        let min_salt = 8;
        let salt_len = self.hash_salt.trim().len();
        if salt_len < min_salt {
            return Err(RedactionError::InvalidSaltLength {
                actual: salt_len,
                min: min_salt,
            });
        }
        if self.hash_prefix_len < 4 || self.hash_prefix_len > 32 {
            return Err(RedactionError::PolicyViolation {
                detail: String::from("匿名化哈希前缀长度必须位于 4 到 32 之间"),
            });
        }
        if self.max_entries == 0 || self.max_payload_bytes == 0 {
            return Err(RedactionError::PolicyViolation {
                detail: String::from("遥测包条目上限与字节上限必须大于 0"),
            });
        }
        if self.custom_rules.len() > self.max_custom_rules {
            return Err(RedactionError::RuleCountExceeded {
                actual: self.custom_rules.len(),
                limit: self.max_custom_rules,
            });
        }
        for (rule_id, rule) in &self.custom_rules {
            if !is_valid_identifier(rule_id) || rule_id != &rule.id {
                return Err(RedactionError::InvalidRuleId(rule_id.clone()));
            }
            if rule.pattern_literal.trim().is_empty() {
                return Err(RedactionError::EmptyField {
                    field: "custom_rule.pattern_literal",
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TelemetryEntryKind {
    LogMessage,
    FilePath,
    EnvVar,
    ConfigValue,
    StackFrame,
    DiagnosticMeta,
    NetworkEndpoint,
}

impl TelemetryEntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LogMessage => "log_message",
            Self::FilePath => "file_path",
            Self::EnvVar => "env_var",
            Self::ConfigValue => "config_value",
            Self::StackFrame => "stack_frame",
            Self::DiagnosticMeta => "diagnostic_meta",
            Self::NetworkEndpoint => "network_endpoint",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryEntry {
    pub key: String,
    pub kind: TelemetryEntryKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryBundleInput {
    pub bundle_id: String,
    pub schema_version: u32,
    pub created_epoch_ms: u64,
    pub entries: BTreeMap<String, TelemetryEntry>,
    pub attachments: BTreeMap<String, String>,
}

impl TelemetryBundleInput {
    pub fn new(
        bundle_id: impl Into<String>,
        schema_version: u32,
        created_epoch_ms: u64,
    ) -> Result<Self, RedactionError> {
        let id = bundle_id.into();
        if !is_valid_identifier(&id) {
            return Err(RedactionError::InvalidBundleId(id));
        }
        Ok(Self {
            bundle_id: id,
            schema_version,
            created_epoch_ms,
            entries: BTreeMap::new(),
            attachments: BTreeMap::new(),
        })
    }

    pub fn insert_entry(
        &mut self,
        key: impl Into<String>,
        kind: TelemetryEntryKind,
        value: impl Into<String>,
    ) -> Result<(), RedactionError> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err(RedactionError::EmptyField { field: "entry.key" });
        }
        if self.entries.contains_key(&key) {
            return Err(RedactionError::DuplicateEntry { key });
        }
        let value = value.into();
        self.entries
            .insert(key.clone(), TelemetryEntry { key, kind, value });
        Ok(())
    }

    pub fn insert_attachment(
        &mut self,
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Result<(), RedactionError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(RedactionError::EmptyField {
                field: "attachment.name",
            });
        }
        if self.attachments.contains_key(&name) {
            return Err(RedactionError::DuplicateEntry { key: name });
        }
        self.attachments.insert(name, content.into());
        Ok(())
    }

    pub fn total_payload_bytes(&self) -> usize {
        let entry_bytes: usize = self
            .entries
            .iter()
            .map(|(k, e)| k.len() + e.value.len())
            .sum();
        let attach_bytes: usize = self
            .attachments
            .iter()
            .map(|(k, v)| k.len() + v.len())
            .sum();
        entry_bytes + attach_bytes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionFinding {
    pub field_key: String,
    pub category: SensitiveCategory,
    pub action: RedactionAction,
    pub match_count: usize,
    pub redacted_preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionAuditReport {
    pub total_entries: usize,
    pub redacted_entries: usize,
    pub dropped_entries: usize,
    pub total_findings: usize,
    pub category_counts: BTreeMap<String, usize>,
    pub findings: Vec<RedactionFinding>,
    pub verified_clean: bool,
    pub residual_issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedTelemetryBundle {
    pub bundle_id: String,
    pub schema_version: u32,
    pub created_epoch_ms: u64,
    pub privacy_level: PrivacyLevel,
    pub entries: BTreeMap<String, TelemetryEntry>,
    pub attachments: BTreeMap<String, String>,
    pub bundle_digest_hex: String,
    pub audit: RedactionAuditReport,
}

#[derive(Debug, Clone)]
pub struct TelemetryPrivacyRedactor {
    policy: RedactionPolicy,
}

impl TelemetryPrivacyRedactor {
    pub fn new(policy: RedactionPolicy) -> Result<Self, RedactionError> {
        policy.validate()?;
        Ok(Self { policy })
    }

    pub fn policy(&self) -> &RedactionPolicy {
        &self.policy
    }

    pub fn anonymize_path(&self, raw_path: &str) -> (String, usize, bool) {
        anonymize_paths_in_text(raw_path, &self.policy)
    }

    pub fn scrub_text(&self, field_key: &str, raw: &str) -> (String, Vec<RedactionFinding>) {
        scrub_text_with_policy(field_key, raw, &self.policy)
    }

    pub fn redact_bundle(
        &self,
        input: &TelemetryBundleInput,
    ) -> Result<RedactedTelemetryBundle, RedactionError> {
        if !is_valid_identifier(&input.bundle_id) {
            return Err(RedactionError::InvalidBundleId(input.bundle_id.clone()));
        }
        let total_items = input.entries.len() + input.attachments.len();
        if total_items > self.policy.max_entries {
            return Err(RedactionError::EntryCountExceeded {
                actual: total_items,
                limit: self.policy.max_entries,
            });
        }
        let payload_bytes = input.total_payload_bytes();
        if payload_bytes > self.policy.max_payload_bytes {
            return Err(RedactionError::PayloadSizeExceeded {
                actual_bytes: payload_bytes,
                limit_bytes: self.policy.max_payload_bytes,
            });
        }

        let mut redacted_entries = BTreeMap::new();
        let mut redacted_attachments = BTreeMap::new();
        let mut findings = Vec::new();
        let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut redacted_entries_count = 0usize;
        let mut dropped_entries_count = 0usize;

        for (key, entry) in &input.entries {
            if self.policy.drop_high_risk_keys && is_high_risk_key(key, &self.policy.high_risk_keys)
            {
                dropped_entries_count += 1;
                let finding = RedactionFinding {
                    field_key: key.clone(),
                    category: SensitiveCategory::HighRiskKey,
                    action: RedactionAction::DropField,
                    match_count: 1,
                    redacted_preview: String::from("<DROPPED>"),
                };
                *category_counts
                    .entry(SensitiveCategory::HighRiskKey.code().to_string())
                    .or_insert(0) += 1;
                findings.push(finding);
                continue;
            }

            let (scrubbed_value, entry_findings) =
                scrub_text_with_policy(key, &entry.value, &self.policy);
            if !entry_findings.is_empty() {
                redacted_entries_count += 1;
                for f in entry_findings {
                    *category_counts
                        .entry(f.category.code().to_string())
                        .or_insert(0) += f.match_count;
                    findings.push(f);
                }
            }
            redacted_entries.insert(
                key.clone(),
                TelemetryEntry {
                    key: entry.key.clone(),
                    kind: entry.kind,
                    value: scrubbed_value,
                },
            );
        }

        for (name, content) in &input.attachments {
            let attach_field = format!("attachment:{name}");
            let (scrubbed_name, _, _) = anonymize_paths_in_text(name, &self.policy);
            let (scrubbed_content, attach_findings) =
                scrub_text_with_policy(&attach_field, content, &self.policy);
            if !attach_findings.is_empty() {
                redacted_entries_count += 1;
                for f in attach_findings {
                    *category_counts
                        .entry(f.category.code().to_string())
                        .or_insert(0) += f.match_count;
                    findings.push(f);
                }
            }
            redacted_attachments.insert(scrubbed_name, scrubbed_content);
        }

        let total_findings: usize = findings.iter().map(|f| f.match_count).sum();
        let digest = compute_bundle_digest(
            &self.policy.hash_salt,
            &input.bundle_id,
            input.schema_version,
            self.policy.level,
            &redacted_entries,
            &redacted_attachments,
        );

        let mut bundle = RedactedTelemetryBundle {
            bundle_id: input.bundle_id.clone(),
            schema_version: input.schema_version,
            created_epoch_ms: input.created_epoch_ms,
            privacy_level: self.policy.level,
            entries: redacted_entries,
            attachments: redacted_attachments,
            bundle_digest_hex: digest,
            audit: RedactionAuditReport {
                total_entries: total_items,
                redacted_entries: redacted_entries_count,
                dropped_entries: dropped_entries_count,
                total_findings,
                category_counts,
                findings,
                verified_clean: true,
                residual_issues: Vec::new(),
            },
        };

        let residuals = detect_residual_issues(&bundle, &self.policy);
        if !residuals.is_empty() {
            bundle.audit.verified_clean = false;
            bundle.audit.residual_issues = residuals
                .iter()
                .map(|(cat, field)| format!("{} ({})", field, cat.label_zh()))
                .collect();
        }

        Ok(bundle)
    }

    pub fn verify_bundle_clean(
        &self,
        bundle: &RedactedTelemetryBundle,
    ) -> Result<(), RedactionError> {
        let residuals = detect_residual_issues(bundle, &self.policy);
        if let Some((cat, field)) = residuals.into_iter().next() {
            return Err(RedactionError::ResidualSensitiveData {
                category: cat.label_zh(),
                field,
            });
        }
        Ok(())
    }

    pub fn export_canonical_manifest(&self, bundle: &RedactedTelemetryBundle) -> String {
        let mut out = String::new();
        out.push_str(&format!("bundle_id={}\n", bundle.bundle_id));
        out.push_str(&format!("schema_version={}\n", bundle.schema_version));
        out.push_str(&format!("created_epoch_ms={}\n", bundle.created_epoch_ms));
        out.push_str(&format!(
            "privacy_level={}\n",
            bundle.privacy_level.as_str()
        ));
        out.push_str(&format!("digest={}\n", bundle.bundle_digest_hex));
        out.push_str(&format!("verified_clean={}\n", bundle.audit.verified_clean));
        out.push_str(&format!("total_entries={}\n", bundle.audit.total_entries));
        out.push_str(&format!(
            "redacted_entries={}\n",
            bundle.audit.redacted_entries
        ));
        out.push_str(&format!(
            "dropped_entries={}\n",
            bundle.audit.dropped_entries
        ));
        out.push_str(&format!("total_findings={}\n", bundle.audit.total_findings));
        for (cat, count) in &bundle.audit.category_counts {
            out.push_str(&format!("category.{cat}={count}\n"));
        }
        for (key, entry) in &bundle.entries {
            out.push_str(&format!("entry.{}.kind={}\n", key, entry.kind.as_str()));
            out.push_str(&format!("entry.{}.value={}\n", key, entry.value));
        }
        for (name, content) in &bundle.attachments {
            out.push_str(&format!("attachment.{name}.len={}\n", content.len()));
        }
        out
    }
}

pub fn salted_token_hash(salt: &str, namespace: &str, input: &str, hex_len: usize) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    let feed = |state1: &mut u64, state2: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *state1 ^= u64::from(b);
            *state1 = state1.wrapping_mul(0x0100_0000_01b3);
            *state2 = state2.wrapping_add(u64::from(b) ^ (*state1 >> 17));
            *state2 = state2.rotate_left(13).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
    };
    feed(&mut h1, &mut h2, salt.as_bytes());
    feed(&mut h1, &mut h2, b":");
    feed(&mut h1, &mut h2, namespace.as_bytes());
    feed(&mut h1, &mut h2, b":");
    feed(&mut h1, &mut h2, input.as_bytes());
    let mut full = format!("{h1:016x}{h2:016x}");
    let target = hex_len.clamp(4, 32);
    full.truncate(target);
    full
}

fn default_high_risk_keys() -> BTreeSet<String> {
    [
        "password",
        "passwd",
        "secret",
        "api_key",
        "apikey",
        "access_token",
        "refresh_token",
        "private_key",
        "client_secret",
        "authorization",
        "cookie",
        "set-cookie",
        "aws_secret_access_key",
        "github_token",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

fn is_valid_identifier(id: &str) -> bool {
    if id.is_empty() || id.len() > 128 {
        return false;
    }
    id.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn is_high_risk_key(key: &str, high_risk_keys: &BTreeSet<String>) -> bool {
    let lower = key.to_ascii_lowercase();
    for hr in high_risk_keys {
        let hr_lower = hr.to_ascii_lowercase();
        if lower == hr_lower {
            return true;
        }
        if lower.ends_with(&format!(".{hr_lower}"))
            || lower.ends_with(&format!("_{hr_lower}"))
            || lower.ends_with(&format!("-{hr_lower}"))
            || lower.ends_with(&format!(":{hr_lower}"))
        {
            return true;
        }
    }
    false
}

fn preview_snippet(text: &str) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= 64 {
            out.push_str("...");
            break;
        }
        if ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn compute_bundle_digest(
    salt: &str,
    bundle_id: &str,
    schema_version: u32,
    level: PrivacyLevel,
    entries: &BTreeMap<String, TelemetryEntry>,
    attachments: &BTreeMap<String, String>,
) -> String {
    let mut material = String::new();
    material.push_str(bundle_id);
    material.push('|');
    material.push_str(&schema_version.to_string());
    material.push('|');
    material.push_str(level.as_str());
    for (k, e) in entries {
        material.push('|');
        material.push_str(k);
        material.push('=');
        material.push_str(e.kind.as_str());
        material.push(':');
        material.push_str(&e.value);
    }
    for (n, c) in attachments {
        material.push('|');
        material.push_str("att:");
        material.push_str(n);
        material.push('=');
        material.push_str(c);
    }
    salted_token_hash(salt, "bundle_digest", &material, 32)
}

fn anonymize_paths_in_text(text: &str, policy: &RedactionPolicy) -> (String, usize, bool) {
    if !policy.anonymize_paths {
        return (text.to_string(), 0, false);
    }
    let mut current = text.to_string();
    let mut count = 0usize;
    let mut had_windows = false;

    let (win_bs, c4) = replace_windows_user_paths(&current, '\\', policy);
    if c4 > 0 {
        had_windows = true;
    }
    current = win_bs;
    count += c4;

    let (win_fs, c5) = replace_windows_user_paths(&current, '/', policy);
    if c5 > 0 {
        had_windows = true;
    }
    current = win_fs;
    count += c5;

    let (unix_users, c1) =
        replace_path_prefix_segment(&current, "/Users/", "USER_HOME", policy, false);
    current = unix_users;
    count += c1;

    let (linux_home, c2) =
        replace_path_prefix_segment(&current, "/home/", "USER_HOME", policy, false);
    current = linux_home;
    count += c2;

    let (root_home, c3) = replace_simple_prefix(&current, "/root/", "<ROOT_HOME>/", policy);
    current = root_home;
    count += c3;

    (current, count, had_windows)
}

fn is_allowed_path(candidate: &str, allowed_roots: &BTreeSet<String>) -> bool {
    let normalized = candidate.replace('\\', "/");
    allowed_roots
        .iter()
        .any(|root| normalized.starts_with(&root.replace('\\', "/")))
}

fn is_path_delimiter(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t'
            | b'\n'
            | b'\r'
            | b'"'
            | b'\''
            | b','
            | b';'
            | b')'
            | b']'
            | b'}'
            | b'>'
            | b'|'
    )
}

fn replace_simple_prefix(
    input: &str,
    prefix: &str,
    replacement: &str,
    policy: &RedactionPolicy,
) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut count = 0usize;

    while cursor < input.len() {
        let slice = &input[cursor..];
        if let Some(rel) = slice.find(prefix) {
            let start = cursor + rel;
            let after_prefix = start + prefix.len();
            if is_allowed_path(&input[start..], &policy.allowed_path_roots) {
                out.push_str(&input[cursor..after_prefix]);
                cursor = after_prefix;
                continue;
            }
            out.push_str(&input[cursor..start]);
            out.push_str(replacement);
            count += 1;
            cursor = after_prefix;
        } else {
            out.push_str(slice);
            break;
        }
    }

    (out, count)
}

fn replace_path_prefix_segment(
    input: &str,
    prefix: &str,
    label: &str,
    policy: &RedactionPolicy,
    is_windows: bool,
) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut count = 0usize;

    while cursor < input.len() {
        let slice = &input[cursor..];
        if let Some(rel) = slice.find(prefix) {
            let start = cursor + rel;
            let user_start = start + prefix.len();
            if user_start >= input.len() {
                out.push_str(slice);
                break;
            }
            if is_allowed_path(&input[start..], &policy.allowed_path_roots) {
                out.push_str(&input[cursor..user_start]);
                cursor = user_start;
                continue;
            }
            let bytes = input.as_bytes();
            let mut user_end = user_start;
            while user_end < bytes.len()
                && bytes[user_end] != b'/'
                && bytes[user_end] != b'\\'
                && !is_path_delimiter(bytes[user_end])
            {
                user_end += 1;
            }
            let username = &input[user_start..user_end];
            if username.is_empty() || username.starts_with('<') {
                out.push_str(&input[cursor..user_end]);
                cursor = user_end;
                continue;
            }
            out.push_str(&input[cursor..start]);
            if policy.use_hash_path_alias {
                let alias = salted_token_hash(
                    &policy.hash_salt,
                    "user_path",
                    username,
                    policy.hash_prefix_len,
                );
                out.push_str(&format!("<{label}_{alias}>"));
            } else {
                out.push_str(&format!("<{label}>"));
            }
            if is_windows {
                if user_end < bytes.len() && bytes[user_end] == b'\\' {
                    out.push('/');
                    cursor = user_end + 1;
                } else {
                    cursor = user_end;
                }
            } else {
                cursor = user_end;
            }
            count += 1;
        } else {
            out.push_str(slice);
            break;
        }
    }

    (out, count)
}

fn replace_windows_user_paths(input: &str, sep: char, policy: &RedactionPolicy) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let sep_b = sep as u8;
    let marker = if sep == '\\' {
        ":\\Users\\"
    } else {
        ":/Users/"
    };
    let marker_lower = if sep == '\\' {
        ":\\users\\"
    } else {
        ":/users/"
    };
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if i + 1 + marker.len() <= bytes.len() && bytes[i].is_ascii_alphabetic() {
            let tail = &input[i + 1..i + 1 + marker.len()];
            if tail == marker || tail == marker_lower {
                let user_start = i + 1 + marker.len();
                if is_allowed_path(&input[i..], &policy.allowed_path_roots) {
                    out.push_str(&input[i..user_start]);
                    i = user_start;
                    continue;
                }
                let mut user_end = user_start;
                while user_end < bytes.len()
                    && bytes[user_end] != sep_b
                    && bytes[user_end] != b'/'
                    && bytes[user_end] != b'\\'
                    && !is_path_delimiter(bytes[user_end])
                {
                    user_end += 1;
                }
                let username = &input[user_start..user_end];
                if !username.is_empty() && !username.starts_with('<') {
                    if policy.use_hash_path_alias {
                        let alias = salted_token_hash(
                            &policy.hash_salt,
                            "win_user_path",
                            username,
                            policy.hash_prefix_len,
                        );
                        out.push_str(&format!("<USER_HOME_{alias}>"));
                    } else {
                        out.push_str("<USER_HOME>");
                    }
                    count += 1;
                    i = user_end;
                    continue;
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_text_with_policy(
    field_key: &str,
    raw: &str,
    policy: &RedactionPolicy,
) -> (String, Vec<RedactionFinding>) {
    let mut current = raw.to_string();
    let mut findings = Vec::new();

    if policy.scrub_credentials {
        let (next, c) = scrub_private_key_blocks(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::PrivateKey,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }

        let (next, c) = scrub_bearer_tokens(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::BearerToken,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }

        let (next, c) = scrub_jwt_tokens(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::JwtToken,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }

        let (next, c) = scrub_api_keys(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::ApiKey,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }

        let (next, c) = scrub_query_secrets(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::QuerySecret,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }

        let (next, c) = scrub_kv_secret_assignments(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::PasswordAssignment,
                RedactionAction::Mask,
                c,
                &next,
            ));
            current = next;
        }
    }

    if policy.anonymize_paths {
        let (next, c, had_windows) = anonymize_paths_in_text(&current, policy);
        if c > 0 {
            let category = if had_windows {
                SensitiveCategory::WindowsUserPath
            } else {
                SensitiveCategory::UserHomePath
            };
            let action = if policy.use_hash_path_alias {
                RedactionAction::HashAlias
            } else {
                RedactionAction::Placeholder
            };
            findings.push(make_finding(field_key, category, action, c, &next));
            current = next;
        }
    }

    if policy.scrub_emails {
        let (next, c) = scrub_email_addresses(&current, policy);
        if c > 0 {
            let action = if policy.level == PrivacyLevel::Strict {
                RedactionAction::HashAlias
            } else {
                RedactionAction::Placeholder
            };
            findings.push(make_finding(
                field_key,
                SensitiveCategory::EmailAddress,
                action,
                c,
                &next,
            ));
            current = next;
        }
    }

    if policy.scrub_mac_addresses {
        let (next, c) = scrub_mac_addresses(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::MacAddress,
                RedactionAction::Placeholder,
                c,
                &next,
            ));
            current = next;
        }
    }

    if policy.scrub_ips {
        let (next, c) = scrub_ipv4_addresses(&current);
        if c > 0 {
            findings.push(make_finding(
                field_key,
                SensitiveCategory::IpAddress,
                RedactionAction::Placeholder,
                c,
                &next,
            ));
            current = next;
        }
    }

    if !policy.known_usernames.is_empty() {
        let mut total = 0usize;
        for name in &policy.known_usernames {
            if name.trim().is_empty() {
                continue;
            }
            let alias = if policy.level == PrivacyLevel::Strict {
                format!(
                    "<USER_{}>",
                    salted_token_hash(&policy.hash_salt, "username", name, policy.hash_prefix_len)
                )
            } else {
                String::from("<USER>")
            };
            let (next, c) = replace_case_insensitive_literal(&current, name, &alias);
            current = next;
            total += c;
        }
        if total > 0 {
            let action = if policy.level == PrivacyLevel::Strict {
                RedactionAction::HashAlias
            } else {
                RedactionAction::Placeholder
            };
            findings.push(make_finding(
                field_key,
                SensitiveCategory::Username,
                action,
                total,
                &current,
            ));
        }
    }

    if !policy.known_hostnames.is_empty() {
        let mut total = 0usize;
        for host in &policy.known_hostnames {
            if host.trim().is_empty() {
                continue;
            }
            let alias = if policy.level == PrivacyLevel::Strict {
                format!(
                    "<HOST_{}>",
                    salted_token_hash(&policy.hash_salt, "hostname", host, policy.hash_prefix_len)
                )
            } else {
                String::from("<HOST>")
            };
            let (next, c) = replace_case_insensitive_literal(&current, host, &alias);
            current = next;
            total += c;
        }
        if total > 0 {
            let action = if policy.level == PrivacyLevel::Strict {
                RedactionAction::HashAlias
            } else {
                RedactionAction::Placeholder
            };
            findings.push(make_finding(
                field_key,
                SensitiveCategory::Hostname,
                action,
                total,
                &current,
            ));
        }
    }

    for rule in policy.custom_rules.values() {
        let (next, c) = if rule.case_insensitive {
            replace_case_insensitive_literal(&current, &rule.pattern_literal, &rule.replacement)
        } else {
            replace_literal(&current, &rule.pattern_literal, &rule.replacement)
        };
        if c > 0 {
            findings.push(make_finding(
                field_key,
                rule.category,
                rule.action,
                c,
                &next,
            ));
            current = next;
        }
    }

    (current, findings)
}

fn make_finding(
    field_key: &str,
    category: SensitiveCategory,
    action: RedactionAction,
    match_count: usize,
    redacted_text: &str,
) -> RedactionFinding {
    RedactionFinding {
        field_key: field_key.to_string(),
        category,
        action,
        match_count,
        redacted_preview: preview_snippet(redacted_text),
    }
}

fn scrub_private_key_blocks(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut count = 0usize;
    let begin_marker = "-----BEGIN ";
    let end_marker = "-----END ";

    while cursor < input.len() {
        let slice = &input[cursor..];
        if let Some(rel) = slice.find(begin_marker) {
            let start = cursor + rel;
            let header_slice = &input[start..];
            if let Some(header_end_rel) = header_slice.find("PRIVATE KEY-----") {
                out.push_str(&input[cursor..start]);
                out.push_str("<REDACTED_PRIVATE_KEY>");
                count += 1;
                let after_header = start + header_end_rel + "PRIVATE KEY-----".len();
                let tail = &input[after_header..];
                if let Some(end_rel) = tail.find(end_marker) {
                    let end_hdr = &tail[end_rel..];
                    if let Some(end_close) = end_hdr.find("PRIVATE KEY-----") {
                        cursor = after_header + end_rel + end_close + "PRIVATE KEY-----".len();
                        continue;
                    }
                }
                break;
            } else {
                let step = start + begin_marker.len();
                out.push_str(&input[cursor..step]);
                cursor = step;
            }
        } else {
            out.push_str(slice);
            break;
        }
    }

    (out, count)
}

fn scrub_bearer_tokens(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if starts_with_ignore_case(&input[i..], "bearer ")
            || starts_with_ignore_case(&input[i..], "basic ")
        {
            let scheme_len = if starts_with_ignore_case(&input[i..], "bearer ") {
                7
            } else {
                6
            };
            let scheme = &input[i..i + scheme_len];
            let token_start = i + scheme_len;
            let mut token_end = token_start;
            while token_end < bytes.len() && is_token_char(bytes[token_end]) {
                token_end += 1;
            }
            let tok = &input[token_start..token_end];
            if tok.len() >= 8 && !tok.starts_with("<REDACTED") {
                out.push_str(scheme);
                out.push_str("<REDACTED_TOKEN>");
                count += 1;
                i = token_end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_jwt_tokens(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if i + 12 <= bytes.len()
            && input[i..].starts_with("eyJ")
            && (i == 0 || !is_base64url_char(bytes[i - 1]))
        {
            let mut end = i;
            while end < bytes.len() && (is_base64url_char(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            let candidate = &input[i..end];
            let parts: Vec<&str> = candidate.split('.').collect();
            if parts.len() == 3 && parts[0].len() >= 8 && parts[1].len() >= 8 && parts[2].len() >= 8
            {
                out.push_str("<REDACTED_JWT>");
                count += 1;
                i = end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_api_keys(input: &str) -> (String, usize) {
    let prefixes = [
        ("github_pat_", 16usize),
        ("ghp_", 16usize),
        ("gho_", 16usize),
        ("ghu_", 16usize),
        ("xoxb-", 12usize),
        ("xoxp-", 12usize),
        ("AKIA", 16usize),
        ("AIza", 16usize),
        ("sk-", 16usize),
        ("pk_", 16usize),
    ];

    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        let mut matched_end = None;
        let boundary_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary_ok {
            let slice = &input[i..];
            for &(prefix, min_total) in &prefixes {
                if slice.starts_with(prefix) {
                    let mut end = i + prefix.len();
                    while end < bytes.len() && is_api_key_char(bytes[end]) {
                        end += 1;
                    }
                    if end - i >= min_total {
                        matched_end = Some(end);
                        break;
                    }
                }
            }
        }
        if let Some(end) = matched_end {
            out.push_str("<REDACTED_API_KEY>");
            count += 1;
            i = end;
            continue;
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_query_secrets(input: &str) -> (String, usize) {
    let keys = [
        "access_token=",
        "refresh_token=",
        "client_secret=",
        "api_key=",
        "apikey=",
        "signature=",
        "token=",
        "secret=",
        "sig=",
    ];
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'?' || bytes[i] == b'&' {
            let sep = bytes[i] as char;
            let rest = &input[i + 1..];
            let mut matched = None;
            for &key in &keys {
                if starts_with_ignore_case(rest, key) {
                    matched = Some(key.len());
                    break;
                }
            }
            if let Some(key_len) = matched {
                let val_start = i + 1 + key_len;
                let mut val_end = val_start;
                while val_end < bytes.len()
                    && bytes[val_end] != b'&'
                    && bytes[val_end] != b'#'
                    && !bytes[val_end].is_ascii_whitespace()
                    && bytes[val_end] != b'"'
                    && bytes[val_end] != b'\''
                {
                    val_end += 1;
                }
                let val = &input[val_start..val_end];
                if !val.is_empty() && !val.starts_with("<REDACTED") {
                    out.push(sep);
                    out.push_str(&input[i + 1..val_start]);
                    out.push_str("<REDACTED_SECRET>");
                    count += 1;
                    i = val_end;
                    continue;
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_kv_secret_assignments(input: &str) -> (String, usize) {
    let keys = [
        "aws_secret_access_key",
        "client_secret",
        "refresh_token",
        "access_token",
        "private_key",
        "authorization",
        "password",
        "passwd",
        "api_key",
        "apikey",
        "secret",
        "token",
    ];
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        let boundary_ok = i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
        if boundary_ok {
            let rest = &input[i..];
            let mut matched_key_len = None;
            for &key in &keys {
                if starts_with_ignore_case(rest, key) {
                    matched_key_len = Some(key.len());
                    break;
                }
            }
            if let Some(key_len) = matched_key_len {
                let mut pos = i + key_len;
                while pos < bytes.len() && bytes[pos] == b' ' {
                    pos += 1;
                }
                if pos < bytes.len() && (bytes[pos] == b'=' || bytes[pos] == b':') {
                    pos += 1;
                    while pos < bytes.len() && bytes[pos] == b' ' {
                        pos += 1;
                    }
                    let quote = if pos < bytes.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'')
                    {
                        let q = bytes[pos];
                        pos += 1;
                        Some(q)
                    } else {
                        None
                    };
                    let val_start = pos;
                    let mut val_end = val_start;
                    while val_end < bytes.len() {
                        let b = bytes[val_end];
                        if let Some(q) = quote {
                            if b == q {
                                break;
                            }
                        } else if b.is_ascii_whitespace()
                            || b == b','
                            || b == b';'
                            || b == b'&'
                            || b == b')'
                            || b == b'}'
                        {
                            break;
                        }
                        val_end += 1;
                    }
                    let val = &input[val_start..val_end];
                    if !val.is_empty() && !val.starts_with("<REDACTED") {
                        out.push_str(&input[i..val_start]);
                        out.push_str("<REDACTED_SECRET>");
                        if let Some(q) = quote
                            && val_end < bytes.len()
                            && bytes[val_end] == q
                        {
                            out.push(q as char);
                            val_end += 1;
                        }
                        count += 1;
                        i = val_end;
                        continue;
                    }
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_email_addresses(input: &str, policy: &RedactionPolicy) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if is_email_local_char(bytes[i]) && (i == 0 || !is_email_local_char(bytes[i - 1])) {
            let mut at_pos = i;
            while at_pos < bytes.len() && is_email_local_char(bytes[at_pos]) {
                at_pos += 1;
            }
            if at_pos > i && at_pos < bytes.len() && bytes[at_pos] == b'@' {
                let dom_start = at_pos + 1;
                let mut dom_end = dom_start;
                let mut has_dot = false;
                while dom_end < bytes.len() && is_email_domain_char(bytes[dom_end]) {
                    if bytes[dom_end] == b'.' {
                        has_dot = true;
                    }
                    dom_end += 1;
                }
                while dom_end > dom_start && bytes[dom_end - 1] == b'.' {
                    dom_end -= 1;
                }
                let domain = &input[dom_start..dom_end];
                if has_dot
                    && domain.len() >= 4
                    && !domain.starts_with('.')
                    && domain.contains('.')
                    && domain.rsplit('.').next().is_some_and(|tld| {
                        tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic())
                    })
                {
                    let email = &input[i..dom_end];
                    if policy.level == PrivacyLevel::Strict {
                        let alias = salted_token_hash(
                            &policy.hash_salt,
                            "email",
                            email,
                            policy.hash_prefix_len,
                        );
                        out.push_str(&format!("<EMAIL_{alias}>"));
                    } else {
                        out.push_str("<EMAIL>");
                    }
                    count += 1;
                    i = dom_end;
                    continue;
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_mac_addresses(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if i + 17 <= bytes.len() {
            let boundary_left = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
            let boundary_right = i + 17 == bytes.len() || !bytes[i + 17].is_ascii_hexdigit();
            if boundary_left && boundary_right && is_mac_slice(&bytes[i..i + 17]) {
                out.push_str("<MAC_ADDR>");
                count += 1;
                i += 17;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn scrub_ipv4_addresses(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        let boundary_left = i == 0 || (!bytes[i - 1].is_ascii_digit() && bytes[i - 1] != b'.');
        if boundary_left && bytes[i].is_ascii_digit() {
            let mut end = i;
            while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
                end += 1;
            }
            let boundary_right = end == bytes.len() || !bytes[end].is_ascii_digit();
            let candidate = &input[i..end];
            if boundary_right && is_valid_ipv4(candidate) {
                out.push_str("<IP_ADDR>");
                count += 1;
                i = end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, count)
}

fn detect_residual_issues(
    bundle: &RedactedTelemetryBundle,
    policy: &RedactionPolicy,
) -> Vec<(SensitiveCategory, String)> {
    let mut issues = Vec::new();
    for (key, entry) in &bundle.entries {
        if policy.drop_high_risk_keys && is_high_risk_key(key, &policy.high_risk_keys) {
            issues.push((SensitiveCategory::HighRiskKey, key.clone()));
            continue;
        }
        let (_, found) = scrub_text_with_policy(key, &entry.value, policy);
        for f in found {
            issues.push((f.category, key.clone()));
        }
    }
    for (name, content) in &bundle.attachments {
        let field = format!("attachment:{name}");
        let (_, found) = scrub_text_with_policy(&field, content, policy);
        for f in found {
            issues.push((f.category, field.clone()));
        }
    }
    issues
}

fn is_mac_slice(s: &[u8]) -> bool {
    if s.len() != 17 {
        return false;
    }
    let sep = s[2];
    if sep != b':' && sep != b'-' {
        return false;
    }
    for group in 0..6 {
        let idx = group * 3;
        if !s[idx].is_ascii_hexdigit() || !s[idx + 1].is_ascii_hexdigit() {
            return false;
        }
        if group < 5 && s[idx + 2] != sep {
            return false;
        }
    }
    true
}

fn is_valid_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    for part in parts {
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if part.parse::<u8>().is_err() {
            return false;
        }
    }
    true
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
}

fn is_base64url_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn is_api_key_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_email_local_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+')
}

fn is_email_domain_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'.'
}

fn starts_with_ignore_case(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if hb.len() < nb.len() {
        return false;
    }
    hb[..nb.len()]
        .iter()
        .zip(nb.iter())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

fn replace_literal(input: &str, needle: &str, replacement: &str) -> (String, usize) {
    if needle.is_empty() {
        return (input.to_string(), 0);
    }
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut count = 0usize;

    while let Some(rel) = input[cursor..].find(needle) {
        let start = cursor + rel;
        out.push_str(&input[cursor..start]);
        out.push_str(replacement);
        cursor = start + needle.len();
        count += 1;
    }
    out.push_str(&input[cursor..]);
    (out, count)
}

fn replace_case_insensitive_literal(
    input: &str,
    needle: &str,
    replacement: &str,
) -> (String, usize) {
    if needle.is_empty() {
        return (input.to_string(), 0);
    }
    let hb = input.as_bytes();
    let nb_len = needle.len();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;

    while i < hb.len() {
        if i + nb_len <= hb.len() && starts_with_ignore_case(&input[i..], needle) {
            out.push_str(replacement);
            i += nb_len;
            count += 1;
        } else if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    (out, count)
}

#[cfg(test)]
mod tests;
