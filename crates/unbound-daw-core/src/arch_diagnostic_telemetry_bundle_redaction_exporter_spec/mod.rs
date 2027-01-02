use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const ARCHIVE_SCHEMA_V1: &str = "UNBOUND_DAW_TELEMETRY_ARCHIVE_V1";
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MIN_MANIFEST_RESERVE: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryExportError {
    InvalidMetadata(String),
    InvalidBudget(String),
    InvalidPolicy(String),
    ResidualLeakDetected {
        category: String,
        kind: String,
    },
    BudgetExceeded {
        required_bytes: usize,
        limit_bytes: usize,
    },
    EmptyBundle,
    MalformedArchive(String),
    UnsupportedSchemaVersion(String),
    ChecksumMismatch {
        target: String,
        expected: String,
        actual: String,
    },
    EntryCountMismatch {
        expected: usize,
        actual: usize,
    },
    ByteCountMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for TelemetryExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetadata(reason) => write!(f, "支持包元数据无效：{reason}"),
            Self::InvalidBudget(reason) => write!(f, "导出体积预算配置无效：{reason}"),
            Self::InvalidPolicy(reason) => write!(f, "隐私脱敏策略配置无效：{reason}"),
            Self::ResidualLeakDetected { category, kind } => {
                write!(
                    f,
                    "脱敏后仍检测到残留敏感信息，分类={category}，类型={kind}"
                )
            }
            Self::BudgetExceeded {
                required_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "支持包体积超出预算上限：需要 {required_bytes} 字节，上限 {limit_bytes} 字节"
                )
            }
            Self::EmptyBundle => write!(f, "无可导出的诊断遥测条目"),
            Self::MalformedArchive(reason) => write!(f, "离线支持包归档格式损坏：{reason}"),
            Self::UnsupportedSchemaVersion(ver) => write!(f, "不支持的离线归档协议版本：{ver}"),
            Self::ChecksumMismatch {
                target,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "完整性校验和不一致，对象={target}，预期={expected}，实际={actual}"
                )
            }
            Self::EntryCountMismatch { expected, actual } => {
                write!(f, "归档条目数量不一致：预期 {expected}，实际 {actual}")
            }
            Self::ByteCountMismatch { expected, actual } => {
                write!(f, "归档载荷总字节数不一致：预期 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for TelemetryExportError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrivacyLevel {
    Strict,
    Standard,
    FullLocal,
}

impl PrivacyLevel {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Standard => "standard",
            Self::FullLocal => "full_local",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, TelemetryExportError> {
        match code {
            "strict" => Ok(Self::Strict),
            "standard" => Ok(Self::Standard),
            "full_local" => Ok(Self::FullLocal),
            _ => Err(TelemetryExportError::MalformedArchive(format!(
                "未知隐私等级标识：{code}"
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Strict => "严格匿名",
            Self::Standard => "标准脱敏",
            Self::FullLocal => "本地排障（仍剥离凭据）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TelemetryCategory {
    CrashReport,
    AudioEngine,
    PluginHost,
    HardwareProfile,
    PerformanceMetric,
    EventTrace,
    UserNote,
}

impl TelemetryCategory {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::CrashReport => "crash_report",
            Self::AudioEngine => "audio_engine",
            Self::PluginHost => "plugin_host",
            Self::HardwareProfile => "hardware_profile",
            Self::PerformanceMetric => "performance_metric",
            Self::EventTrace => "event_trace",
            Self::UserNote => "user_note",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, TelemetryExportError> {
        match code {
            "crash_report" => Ok(Self::CrashReport),
            "audio_engine" => Ok(Self::AudioEngine),
            "plugin_host" => Ok(Self::PluginHost),
            "hardware_profile" => Ok(Self::HardwareProfile),
            "performance_metric" => Ok(Self::PerformanceMetric),
            "event_trace" => Ok(Self::EventTrace),
            "user_note" => Ok(Self::UserNote),
            _ => Err(TelemetryExportError::MalformedArchive(format!(
                "未知遥测分类标识：{code}"
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CrashReport => "崩溃报告",
            Self::AudioEngine => "音频引擎",
            Self::PluginHost => "插件宿主",
            Self::HardwareProfile => "硬件概况",
            Self::PerformanceMetric => "性能指标",
            Self::EventTrace => "事件轨迹",
            Self::UserNote => "用户备注",
        }
    }

    pub fn default_priority(self) -> u8 {
        match self {
            Self::CrashReport => 100,
            Self::AudioEngine => 90,
            Self::PluginHost => 80,
            Self::HardwareProfile => 70,
            Self::PerformanceMetric => 60,
            Self::EventTrace => 40,
            Self::UserNote => 50,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TelemetrySeverity {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl TelemetrySeverity {
    pub fn rank(self) -> u8 {
        match self {
            Self::Trace => 0,
            Self::Debug => 1,
            Self::Info => 2,
            Self::Warn => 3,
            Self::Error => 4,
            Self::Fatal => 5,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, TelemetryExportError> {
        match code {
            "trace" => Ok(Self::Trace),
            "debug" => Ok(Self::Debug),
            "info" => Ok(Self::Info),
            "warn" => Ok(Self::Warn),
            "error" => Ok(Self::Error),
            "fatal" => Ok(Self::Fatal),
            _ => Err(TelemetryExportError::MalformedArchive(format!(
                "未知日志严重等级：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentScope {
    pub include_crash_reports: bool,
    pub include_audio_engine: bool,
    pub include_plugin_host: bool,
    pub include_hardware_profile: bool,
    pub include_performance_metrics: bool,
    pub include_event_trace: bool,
    pub include_user_notes: bool,
}

impl ConsentScope {
    pub fn for_level(level: PrivacyLevel) -> Self {
        match level {
            PrivacyLevel::Strict => Self {
                include_crash_reports: true,
                include_audio_engine: true,
                include_plugin_host: false,
                include_hardware_profile: false,
                include_performance_metrics: true,
                include_event_trace: false,
                include_user_notes: false,
            },
            PrivacyLevel::Standard => Self {
                include_crash_reports: true,
                include_audio_engine: true,
                include_plugin_host: true,
                include_hardware_profile: true,
                include_performance_metrics: true,
                include_event_trace: true,
                include_user_notes: false,
            },
            PrivacyLevel::FullLocal => Self {
                include_crash_reports: true,
                include_audio_engine: true,
                include_plugin_host: true,
                include_hardware_profile: true,
                include_performance_metrics: true,
                include_event_trace: true,
                include_user_notes: true,
            },
        }
    }

    pub fn allows(&self, category: TelemetryCategory) -> bool {
        match category {
            TelemetryCategory::CrashReport => self.include_crash_reports,
            TelemetryCategory::AudioEngine => self.include_audio_engine,
            TelemetryCategory::PluginHost => self.include_plugin_host,
            TelemetryCategory::HardwareProfile => self.include_hardware_profile,
            TelemetryCategory::PerformanceMetric => self.include_performance_metrics,
            TelemetryCategory::EventTrace => self.include_event_trace,
            TelemetryCategory::UserNote => self.include_user_notes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RedactionKind {
    WindowsUserPath,
    PosixUserPath,
    EmailAddress,
    Ipv4Address,
    BearerToken,
    SecretKeyValue,
    LicenseKey,
    MacAddress,
    CustomLiteral,
}

impl RedactionKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::WindowsUserPath => "win_user_path",
            Self::PosixUserPath => "posix_user_path",
            Self::EmailAddress => "email",
            Self::Ipv4Address => "ipv4",
            Self::BearerToken => "bearer_token",
            Self::SecretKeyValue => "secret_kv",
            Self::LicenseKey => "license_key",
            Self::MacAddress => "mac_addr",
            Self::CustomLiteral => "custom_literal",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WindowsUserPath => "Windows用户路径",
            Self::PosixUserPath => "POSIX用户路径",
            Self::EmailAddress => "电子邮箱",
            Self::Ipv4Address => "IPv4地址",
            Self::BearerToken => "Bearer令牌",
            Self::SecretKeyValue => "敏感键值凭据",
            Self::LicenseKey => "授权序列号",
            Self::MacAddress => "MAC物理地址",
            Self::CustomLiteral => "自定义敏感字面量",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::WindowsUserPath => "<已脱敏:WIN路径>",
            Self::PosixUserPath => "<已脱敏:POSIX路径>",
            Self::EmailAddress => "<已脱敏:邮箱>",
            Self::Ipv4Address => "<已脱敏:IPv4>",
            Self::BearerToken => "<已脱敏:Bearer令牌>",
            Self::SecretKeyValue => "<已脱敏:凭据>",
            Self::LicenseKey => "<已脱敏:授权码>",
            Self::MacAddress => "<已脱敏:MAC地址>",
            Self::CustomLiteral => "<已脱敏:自定义>",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionStrategy {
    Placeholder,
    SaltedHash,
    KeepAffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionPolicy {
    pub strategy: RedactionStrategy,
    pub hash_salt: u64,
    pub redact_paths: bool,
    pub redact_emails: bool,
    pub redact_ipv4: bool,
    pub allow_loopback_ip: bool,
    pub redact_tokens: bool,
    pub redact_secrets: bool,
    pub redact_licenses: bool,
    pub redact_mac_addresses: bool,
    pub verify_no_residual_leak: bool,
    pub custom_literals: BTreeSet<String>,
}

impl RedactionPolicy {
    pub fn for_level(level: PrivacyLevel, hash_salt: u64) -> Self {
        match level {
            PrivacyLevel::Strict => Self {
                strategy: RedactionStrategy::Placeholder,
                hash_salt,
                redact_paths: true,
                redact_emails: true,
                redact_ipv4: true,
                allow_loopback_ip: false,
                redact_tokens: true,
                redact_secrets: true,
                redact_licenses: true,
                redact_mac_addresses: true,
                verify_no_residual_leak: true,
                custom_literals: BTreeSet::new(),
            },
            PrivacyLevel::Standard => Self {
                strategy: RedactionStrategy::SaltedHash,
                hash_salt,
                redact_paths: true,
                redact_emails: true,
                redact_ipv4: true,
                allow_loopback_ip: true,
                redact_tokens: true,
                redact_secrets: true,
                redact_licenses: true,
                redact_mac_addresses: true,
                verify_no_residual_leak: true,
                custom_literals: BTreeSet::new(),
            },
            PrivacyLevel::FullLocal => Self {
                strategy: RedactionStrategy::KeepAffix,
                hash_salt,
                redact_paths: false,
                redact_emails: true,
                redact_ipv4: false,
                allow_loopback_ip: true,
                redact_tokens: true,
                redact_secrets: true,
                redact_licenses: true,
                redact_mac_addresses: false,
                verify_no_residual_leak: true,
                custom_literals: BTreeSet::new(),
            },
        }
    }

    pub fn validate(&self) -> Result<(), TelemetryExportError> {
        if matches!(self.strategy, RedactionStrategy::SaltedHash) && self.hash_salt == 0 {
            return Err(TelemetryExportError::InvalidPolicy(
                "加盐哈希脱敏策略要求非零盐值".to_string(),
            ));
        }
        for literal in &self.custom_literals {
            if literal.is_empty() {
                return Err(TelemetryExportError::InvalidPolicy(
                    "自定义敏感字面量不能为空字符串".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionReport {
    pub sanitized: String,
    pub total_replacements: usize,
    pub counts_by_kind: BTreeMap<RedactionKind, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationPolicy {
    DropOldest,
    DropLowestSeverity,
    KeepHeadAndTail,
    RejectOnOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBudget {
    pub max_total_bytes: usize,
    pub max_entry_bytes: usize,
    pub max_entries_per_category: usize,
    pub reserved_manifest_bytes: usize,
    pub truncation_policy: TruncationPolicy,
}

impl ExportBudget {
    pub fn default_offline() -> Self {
        Self {
            max_total_bytes: 512 * 1024,
            max_entry_bytes: 16 * 1024,
            max_entries_per_category: 256,
            reserved_manifest_bytes: 1024,
            truncation_policy: TruncationPolicy::DropLowestSeverity,
        }
    }

    pub fn validate(&self) -> Result<(), TelemetryExportError> {
        if self.reserved_manifest_bytes < MIN_MANIFEST_RESERVE {
            return Err(TelemetryExportError::InvalidBudget(format!(
                "清单预留字节数不得小于 {MIN_MANIFEST_RESERVE}"
            )));
        }
        if self.max_total_bytes <= self.reserved_manifest_bytes {
            return Err(TelemetryExportError::InvalidBudget(
                "总字节预算必须严格大于清单预留字节数".to_string(),
            ));
        }
        if self.max_entry_bytes == 0 {
            return Err(TelemetryExportError::InvalidBudget(
                "单条记录字节上限必须大于零".to_string(),
            ));
        }
        if self.max_entries_per_category == 0 {
            return Err(TelemetryExportError::InvalidBudget(
                "单分类最大条目数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn payload_limit(&self) -> usize {
        self.max_total_bytes
            .saturating_sub(self.reserved_manifest_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleMetadata {
    pub bundle_id: String,
    pub app_version: String,
    pub platform: String,
    pub created_at_ms: u64,
    pub privacy_level: PrivacyLevel,
}

impl BundleMetadata {
    pub fn validate(&self) -> Result<(), TelemetryExportError> {
        if self.bundle_id.trim().is_empty() {
            return Err(TelemetryExportError::InvalidMetadata(
                "支持包编号不能为空".to_string(),
            ));
        }
        if self.app_version.trim().is_empty() {
            return Err(TelemetryExportError::InvalidMetadata(
                "应用版本号不能为空".to_string(),
            ));
        }
        if self.platform.trim().is_empty() {
            return Err(TelemetryExportError::InvalidMetadata(
                "运行平台标识不能为空".to_string(),
            ));
        }
        if self.bundle_id.contains('|') || self.bundle_id.contains('\n') {
            return Err(TelemetryExportError::InvalidMetadata(
                "支持包编号不得包含竖线或换行符".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryRecord {
    pub record_id: String,
    pub category: TelemetryCategory,
    pub severity: TelemetrySeverity,
    pub timestamp_ms: u64,
    pub payload: String,
    pub tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportBundleEntry {
    pub record_id: String,
    pub category: TelemetryCategory,
    pub severity: TelemetrySeverity,
    pub timestamp_ms: u64,
    pub payload: String,
    pub original_bytes: usize,
    pub redacted_bytes: usize,
    pub truncated: bool,
    pub checksum_hex: String,
    pub tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineBundleManifest {
    pub schema_version: String,
    pub bundle_id: String,
    pub app_version: String,
    pub platform: String,
    pub privacy_level: PrivacyLevel,
    pub created_at_ms: u64,
    pub entry_count: usize,
    pub dropped_by_consent: usize,
    pub dropped_by_budget: usize,
    pub redaction_total: usize,
    pub total_payload_bytes: usize,
    pub redactions_by_kind: BTreeMap<String, usize>,
    pub manifest_checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineBundleArchive {
    pub manifest: OfflineBundleManifest,
    pub entries: Vec<SupportBundleEntry>,
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn fnv1a64_salted(bytes: &[u8], salt: u64) -> u64 {
    let mut hash = FNV_OFFSET_BASIS ^ salt;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn checksum_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a64(bytes))
}

fn format_replacement(kind: RedactionKind, raw: &str, policy: &RedactionPolicy) -> String {
    match policy.strategy {
        RedactionStrategy::Placeholder => kind.tag().to_string(),
        RedactionStrategy::SaltedHash => {
            let digest = fnv1a64_salted(raw.as_bytes(), policy.hash_salt);
            format!("<已脱敏:{}:{:08x}>", kind.as_code(), digest & 0xffff_ffff)
        }
        RedactionStrategy::KeepAffix => {
            let chars: Vec<char> = raw.chars().collect();
            if chars.len() <= 4 {
                kind.tag().to_string()
            } else {
                let head: String = chars.iter().take(2).collect();
                let tail: String = chars.iter().rev().take(2).rev().collect();
                format!("<{head}***{tail}>")
            }
        }
    }
}

fn bump_count(counts: &mut BTreeMap<RedactionKind, usize>, kind: RedactionKind, delta: usize) {
    if delta == 0 {
        return;
    }
    let slot = counts.entry(kind).or_insert(0);
    *slot = slot.saturating_add(delta);
}

fn replace_custom_literals(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let mut output = input.to_string();
    let mut literals: Vec<&String> = policy.custom_literals.iter().collect();
    literals.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    for literal in literals {
        if output.contains(literal.as_str()) {
            let replacement = format_replacement(RedactionKind::CustomLiteral, literal, policy);
            let mut next = String::with_capacity(output.len());
            let mut rest = output.as_str();
            let mut hit = 0usize;
            while let Some(pos) = rest.find(literal.as_str()) {
                next.push_str(&rest[..pos]);
                next.push_str(&replacement);
                rest = &rest[pos + literal.len()..];
                hit = hit.saturating_add(1);
            }
            next.push_str(rest);
            output = next;
            bump_count(counts, RedactionKind::CustomLiteral, hit);
        }
    }
    output
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
}

fn is_path_segment_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')
}

fn is_secret_key(key_lower: &str) -> bool {
    matches!(
        key_lower,
        "password"
            | "passwd"
            | "pwd"
            | "secret"
            | "api_key"
            | "apikey"
            | "access_token"
            | "refresh_token"
            | "auth_token"
            | "token"
            | "license"
            | "license_key"
            | "private_key"
    )
}

fn redact_bearer_tokens(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let needle = b"bearer ";
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + needle.len() < bytes.len() && bytes[i..i + needle.len()].eq_ignore_ascii_case(needle)
        {
            let boundary_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if boundary_ok {
                let val_start = i + needle.len();
                let mut val_end = val_start;
                while val_end < bytes.len() && is_token_char(bytes[val_end]) {
                    val_end += 1;
                }
                if val_end > val_start && !input[val_start..val_end].starts_with("<已脱敏:") {
                    out.push_str(&input[i..val_start]);
                    let repl = format_replacement(
                        RedactionKind::BearerToken,
                        &input[val_start..val_end],
                        policy,
                    );
                    out.push_str(&repl);
                    bump_count(counts, RedactionKind::BearerToken, 1);
                    i = val_end;
                    continue;
                }
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_secret_kv(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let key_start = i;
            let mut key_end = i;
            while key_end < bytes.len()
                && (bytes[key_end].is_ascii_alphanumeric() || bytes[key_end] == b'_')
            {
                key_end += 1;
            }
            let boundary_before = key_start == 0
                || !(bytes[key_start - 1].is_ascii_alphanumeric() || bytes[key_start - 1] == b'_');
            if boundary_before && key_end < bytes.len() && matches!(bytes[key_end], b'=' | b':') {
                let key_lower = input[key_start..key_end].to_ascii_lowercase();
                if is_secret_key(&key_lower) {
                    let mut val_start = key_end + 1;
                    while val_start < bytes.len() && bytes[val_start] == b' ' {
                        val_start += 1;
                    }
                    let mut val_end = val_start;
                    if val_start < bytes.len() && matches!(bytes[val_start], b'"' | b'\'') {
                        let quote = bytes[val_start];
                        let inner_start = val_start + 1;
                        let mut inner_end = inner_start;
                        while inner_end < bytes.len() && bytes[inner_end] != quote {
                            inner_end += 1;
                        }
                        if inner_end > inner_start
                            && inner_end < bytes.len()
                            && !input[inner_start..inner_end].starts_with("<已脱敏:")
                        {
                            out.push_str(&input[key_start..inner_start]);
                            let repl = format_replacement(
                                RedactionKind::SecretKeyValue,
                                &input[inner_start..inner_end],
                                policy,
                            );
                            out.push_str(&repl);
                            out.push(quote as char);
                            bump_count(counts, RedactionKind::SecretKeyValue, 1);
                            i = inner_end + 1;
                            continue;
                        }
                    } else {
                        while val_end < bytes.len()
                            && !bytes[val_end].is_ascii_whitespace()
                            && !matches!(bytes[val_end], b',' | b';' | b')' | b']' | b'}' | b'&')
                        {
                            val_end += 1;
                        }
                        if val_end > val_start && !input[val_start..val_end].starts_with("<已脱敏:")
                        {
                            out.push_str(&input[key_start..val_start]);
                            let repl = format_replacement(
                                RedactionKind::SecretKeyValue,
                                &input[val_start..val_end],
                                policy,
                            );
                            out.push_str(&repl);
                            bump_count(counts, RedactionKind::SecretKeyValue, 1);
                            i = val_end;
                            continue;
                        }
                    }
                }
            }
            out.push_str(&input[key_start..key_end]);
            i = key_end;
            continue;
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_windows_paths(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 9 < bytes.len()
            && bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && bytes[i + 2] == b'\\'
            && bytes[i + 3..i + 9].eq_ignore_ascii_case(b"users\\")
        {
            let user_start = i + 9;
            let mut user_end = user_start;
            while user_end < bytes.len() && is_path_segment_char(bytes[user_end]) {
                user_end += 1;
            }
            if user_end > user_start {
                out.push_str(&input[i..user_start]);
                let repl = format_replacement(
                    RedactionKind::WindowsUserPath,
                    &input[user_start..user_end],
                    policy,
                );
                out.push_str(&repl);
                bump_count(counts, RedactionKind::WindowsUserPath, 1);
                i = user_end;
                continue;
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn redact_posix_paths(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let mut matched_prefix = 0usize;
        if i + 6 < bytes.len() && &bytes[i..i + 6] == b"/home/" {
            matched_prefix = 6;
        } else if i + 7 < bytes.len() && &bytes[i..i + 7] == b"/Users/" {
            matched_prefix = 7;
        }
        if matched_prefix > 0 {
            let boundary_ok =
                i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if boundary_ok {
                let user_start = i + matched_prefix;
                let mut user_end = user_start;
                while user_end < bytes.len() && is_path_segment_char(bytes[user_end]) {
                    user_end += 1;
                }
                if user_end > user_start {
                    out.push_str(&input[i..user_start]);
                    let repl = format_replacement(
                        RedactionKind::PosixUserPath,
                        &input[user_start..user_end],
                        policy,
                    );
                    out.push_str(&repl);
                    bump_count(counts, RedactionKind::PosixUserPath, 1);
                    i = user_end;
                    continue;
                }
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_email_local_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+')
}

fn is_email_domain_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn redact_emails(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if is_email_local_char(bytes[i]) {
            let start = i;
            let mut at = i;
            while at < bytes.len() && is_email_local_char(bytes[at]) {
                at += 1;
            }
            if at > start && at < bytes.len() && bytes[at] == b'@' {
                let domain_start = at + 1;
                let mut domain_end = domain_start;
                while domain_end < bytes.len() && is_email_domain_char(bytes[domain_end]) {
                    domain_end += 1;
                }
                if domain_end > domain_start {
                    let domain = &input[domain_start..domain_end];
                    if let Some(dot_pos) = domain.rfind('.') {
                        let tld = &domain[dot_pos + 1..];
                        if dot_pos > 0
                            && tld.len() >= 2
                            && tld.bytes().all(|b| b.is_ascii_alphabetic())
                        {
                            let raw = &input[start..domain_end];
                            let repl = format_replacement(RedactionKind::EmailAddress, raw, policy);
                            out.push_str(&repl);
                            bump_count(counts, RedactionKind::EmailAddress, 1);
                            i = domain_end;
                            continue;
                        }
                    }
                }
            }
            out.push_str(&input[start..at]);
            i = at;
            continue;
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_valid_license_key(bytes: &[u8]) -> bool {
    if bytes.len() != 19 {
        return false;
    }
    for (idx, b) in bytes.iter().enumerate() {
        if matches!(idx, 4 | 9 | 14) {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_alphanumeric() {
            return false;
        }
    }
    bytes.iter().any(|b| b.is_ascii_digit()) && bytes.iter().any(|b| b.is_ascii_alphabetic())
}

fn redact_licenses(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 19 <= bytes.len() {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_ok = i + 19 == bytes.len() || !bytes[i + 19].is_ascii_alphanumeric();
            if before_ok && after_ok && is_valid_license_key(&bytes[i..i + 19]) {
                let raw = &input[i..i + 19];
                let repl = format_replacement(RedactionKind::LicenseKey, raw, policy);
                out.push_str(&repl);
                bump_count(counts, RedactionKind::LicenseKey, 1);
                i += 19;
                continue;
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_valid_mac(bytes: &[u8]) -> bool {
    if bytes.len() != 17 {
        return false;
    }
    let sep = bytes[2];
    if !matches!(sep, b':' | b'-') {
        return false;
    }
    for (idx, b) in bytes.iter().enumerate() {
        if idx % 3 == 2 {
            if *b != sep {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn redact_mac_addresses(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 17 <= bytes.len() {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
            let after_ok = i + 17 == bytes.len() || !bytes[i + 17].is_ascii_hexdigit();
            if before_ok && after_ok && is_valid_mac(&bytes[i..i + 17]) {
                let raw = &input[i..i + 17];
                let repl = format_replacement(RedactionKind::MacAddress, raw, policy);
                out.push_str(&repl);
                bump_count(counts, RedactionKind::MacAddress, 1);
                i += 17;
                continue;
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_ipv4_at(bytes: &[u8], start: usize) -> Option<(usize, bool)> {
    let mut idx = start;
    let mut octets = [0u16; 4];
    for part in 0..4 {
        let seg_start = idx;
        let mut val: u16 = 0;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            val = val
                .saturating_mul(10)
                .saturating_add(u16::from(bytes[idx] - b'0'));
            idx += 1;
            if idx - seg_start > 3 {
                return None;
            }
        }
        if idx == seg_start || val > 255 {
            return None;
        }
        octets[part] = val;
        if part < 3 {
            if idx >= bytes.len() || bytes[idx] != b'.' {
                return None;
            }
            idx += 1;
        }
    }
    let before_ok = start == 0 || !(bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.');
    let after_ok = idx == bytes.len() || !(bytes[idx].is_ascii_digit() || bytes[idx] == b'.');
    if !before_ok || !after_ok {
        return None;
    }
    let is_loopback = octets == [127, 0, 0, 1];
    Some((idx, is_loopback))
}

fn redact_ipv4(
    input: &str,
    policy: &RedactionPolicy,
    counts: &mut BTreeMap<RedactionKind, usize>,
) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit()
            && let Some((end, is_loopback)) = parse_ipv4_at(bytes, i)
        {
            let raw = &input[i..end];
            if policy.allow_loopback_ip && is_loopback {
                out.push_str(raw);
            } else {
                let repl = format_replacement(RedactionKind::Ipv4Address, raw, policy);
                out.push_str(&repl);
                bump_count(counts, RedactionKind::Ipv4Address, 1);
            }
            i = end;
            continue;
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn redact_text(
    input: &str,
    policy: &RedactionPolicy,
) -> Result<RedactionReport, TelemetryExportError> {
    policy.validate()?;
    let mut counts = BTreeMap::new();
    let mut text = input.to_string();

    if !policy.custom_literals.is_empty() {
        text = replace_custom_literals(&text, policy, &mut counts);
    }
    if policy.redact_tokens {
        text = redact_bearer_tokens(&text, policy, &mut counts);
    }
    if policy.redact_secrets {
        text = redact_secret_kv(&text, policy, &mut counts);
    }
    if policy.redact_paths {
        text = redact_windows_paths(&text, policy, &mut counts);
        text = redact_posix_paths(&text, policy, &mut counts);
    }
    if policy.redact_emails {
        text = redact_emails(&text, policy, &mut counts);
    }
    if policy.redact_licenses {
        text = redact_licenses(&text, policy, &mut counts);
    }
    if policy.redact_mac_addresses {
        text = redact_mac_addresses(&text, policy, &mut counts);
    }
    if policy.redact_ipv4 {
        text = redact_ipv4(&text, policy, &mut counts);
    }

    let total_replacements = counts.values().copied().sum();
    Ok(RedactionReport {
        sanitized: text,
        total_replacements,
        counts_by_kind: counts,
    })
}

fn detect_residual_leak(text: &str, policy: &RedactionPolicy) -> Option<RedactionKind> {
    let probe_policy = RedactionPolicy {
        strategy: RedactionStrategy::Placeholder,
        hash_salt: 1,
        redact_paths: policy.redact_paths,
        redact_emails: policy.redact_emails,
        redact_ipv4: policy.redact_ipv4,
        allow_loopback_ip: policy.allow_loopback_ip,
        redact_tokens: policy.redact_tokens,
        redact_secrets: policy.redact_secrets,
        redact_licenses: policy.redact_licenses,
        redact_mac_addresses: policy.redact_mac_addresses,
        verify_no_residual_leak: false,
        custom_literals: policy.custom_literals.clone(),
    };
    if let Ok(report) = redact_text(text, &probe_policy)
        && report.total_replacements > 0
    {
        return report.counts_by_kind.keys().next().copied();
    }
    None
}

pub fn truncate_utf8_bytes(
    input: &str,
    max_bytes: usize,
    keep_head_and_tail: bool,
) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let marker = "...<已截断>...";
    if max_bytes <= marker.len() {
        let mut end = max_bytes;
        while end > 0 && !input.is_char_boundary(end) {
            end -= 1;
        }
        return (input[..end].to_string(), true);
    }
    if keep_head_and_tail {
        let remain = max_bytes - marker.len();
        let head_budget = remain / 2;
        let tail_budget = remain - head_budget;
        let mut head_end = head_budget;
        while head_end > 0 && !input.is_char_boundary(head_end) {
            head_end -= 1;
        }
        let mut tail_start = input.len().saturating_sub(tail_budget);
        while tail_start < input.len() && !input.is_char_boundary(tail_start) {
            tail_start += 1;
        }
        let mut out = String::with_capacity(max_bytes);
        out.push_str(&input[..head_end]);
        out.push_str(marker);
        out.push_str(&input[tail_start..]);
        (out, true)
    } else {
        let mut end = max_bytes - marker.len();
        while end > 0 && !input.is_char_boundary(end) {
            end -= 1;
        }
        let mut out = String::with_capacity(max_bytes);
        out.push_str(&input[..end]);
        out.push_str(marker);
        (out, true)
    }
}

pub struct SupportBundleExporter {
    metadata: BundleMetadata,
    consent: ConsentScope,
    policy: RedactionPolicy,
    budget: ExportBudget,
}

impl SupportBundleExporter {
    pub fn new(
        metadata: BundleMetadata,
        consent: ConsentScope,
        policy: RedactionPolicy,
        budget: ExportBudget,
    ) -> Result<Self, TelemetryExportError> {
        metadata.validate()?;
        policy.validate()?;
        budget.validate()?;
        Ok(Self {
            metadata,
            consent,
            policy,
            budget,
        })
    }

    pub fn export(
        &self,
        records: &[TelemetryRecord],
    ) -> Result<OfflineBundleArchive, TelemetryExportError> {
        let mut dropped_by_consent = 0usize;
        let mut dropped_by_budget = 0usize;
        let mut redactions_by_kind: BTreeMap<String, usize> = BTreeMap::new();
        let mut redaction_total = 0usize;

        let mut filtered: Vec<&TelemetryRecord> = Vec::new();
        for rec in records {
            if self.consent.allows(rec.category) {
                filtered.push(rec);
            } else {
                dropped_by_consent = dropped_by_consent.saturating_add(1);
            }
        }

        filtered.sort_by(|a, b| {
            b.severity
                .rank()
                .cmp(&a.severity.rank())
                .then_with(|| {
                    b.category
                        .default_priority()
                        .cmp(&a.category.default_priority())
                })
                .then_with(|| a.timestamp_ms.cmp(&b.timestamp_ms))
                .then_with(|| a.record_id.cmp(&b.record_id))
        });

        let mut per_category_count: BTreeMap<TelemetryCategory, usize> = BTreeMap::new();
        let mut entries: Vec<SupportBundleEntry> = Vec::new();

        for rec in filtered {
            let cat_count = per_category_count.entry(rec.category).or_insert(0);
            if *cat_count >= self.budget.max_entries_per_category {
                dropped_by_budget = dropped_by_budget.saturating_add(1);
                continue;
            }
            *cat_count = cat_count.saturating_add(1);

            let report = redact_text(&rec.payload, &self.policy)?;
            if self.policy.verify_no_residual_leak
                && let Some(kind) = detect_residual_leak(&report.sanitized, &self.policy)
            {
                return Err(TelemetryExportError::ResidualLeakDetected {
                    category: rec.category.as_code().to_string(),
                    kind: kind.label_zh().to_string(),
                });
            }

            redaction_total = redaction_total.saturating_add(report.total_replacements);
            for (kind, count) in report.counts_by_kind {
                let key = kind.as_code().to_string();
                let slot = redactions_by_kind.entry(key).or_insert(0);
                *slot = slot.saturating_add(count);
            }

            let mut sanitized_tags = BTreeMap::new();
            for (k, v) in &rec.tags {
                let tag_rep = redact_text(v, &self.policy)?;
                redaction_total = redaction_total.saturating_add(tag_rep.total_replacements);
                for (kind, count) in tag_rep.counts_by_kind {
                    let key = kind.as_code().to_string();
                    let slot = redactions_by_kind.entry(key).or_insert(0);
                    *slot = slot.saturating_add(count);
                }
                sanitized_tags.insert(k.clone(), tag_rep.sanitized);
            }

            let keep_both = matches!(
                self.budget.truncation_policy,
                TruncationPolicy::KeepHeadAndTail
            );
            let (payload, truncated) =
                truncate_utf8_bytes(&report.sanitized, self.budget.max_entry_bytes, keep_both);
            let redacted_bytes = payload.len();
            let digest = checksum_hex(payload.as_bytes());
            entries.push(SupportBundleEntry {
                record_id: rec.record_id.clone(),
                category: rec.category,
                severity: rec.severity,
                timestamp_ms: rec.timestamp_ms,
                payload,
                original_bytes: rec.payload.len(),
                redacted_bytes,
                truncated,
                checksum_hex: digest,
                tags: sanitized_tags,
            });
        }

        let limit = self.budget.payload_limit();
        let mut total_bytes: usize = entries.iter().map(|e| e.redacted_bytes).sum();

        if total_bytes > limit {
            match self.budget.truncation_policy {
                TruncationPolicy::RejectOnOverflow => {
                    return Err(TelemetryExportError::BudgetExceeded {
                        required_bytes: total_bytes,
                        limit_bytes: limit,
                    });
                }
                TruncationPolicy::DropOldest => {
                    entries.sort_by(|a, b| {
                        a.timestamp_ms
                            .cmp(&b.timestamp_ms)
                            .then_with(|| a.record_id.cmp(&b.record_id))
                    });
                    while total_bytes > limit && !entries.is_empty() {
                        let removed = entries.remove(0);
                        total_bytes = total_bytes.saturating_sub(removed.redacted_bytes);
                        dropped_by_budget = dropped_by_budget.saturating_add(1);
                    }
                }
                TruncationPolicy::DropLowestSeverity | TruncationPolicy::KeepHeadAndTail => {
                    entries.sort_by(|a, b| {
                        a.severity
                            .rank()
                            .cmp(&b.severity.rank())
                            .then_with(|| {
                                a.category
                                    .default_priority()
                                    .cmp(&b.category.default_priority())
                            })
                            .then_with(|| a.timestamp_ms.cmp(&b.timestamp_ms))
                    });
                    while total_bytes > limit && !entries.is_empty() {
                        let removed = entries.remove(0);
                        total_bytes = total_bytes.saturating_sub(removed.redacted_bytes);
                        dropped_by_budget = dropped_by_budget.saturating_add(1);
                    }
                }
            }
        }

        if entries.is_empty() {
            return Err(TelemetryExportError::EmptyBundle);
        }

        entries.sort_by(|a, b| {
            a.category
                .cmp(&b.category)
                .then_with(|| a.timestamp_ms.cmp(&b.timestamp_ms))
                .then_with(|| a.record_id.cmp(&b.record_id))
        });

        let total_payload_bytes: usize = entries.iter().map(|e| e.redacted_bytes).sum();
        let manifest_checksum_hex = compute_manifest_checksum(&self.metadata, &entries);

        let manifest = OfflineBundleManifest {
            schema_version: ARCHIVE_SCHEMA_V1.to_string(),
            bundle_id: self.metadata.bundle_id.clone(),
            app_version: self.metadata.app_version.clone(),
            platform: self.metadata.platform.clone(),
            privacy_level: self.metadata.privacy_level,
            created_at_ms: self.metadata.created_at_ms,
            entry_count: entries.len(),
            dropped_by_consent,
            dropped_by_budget,
            redaction_total,
            total_payload_bytes,
            redactions_by_kind,
            manifest_checksum_hex,
        };

        Ok(OfflineBundleArchive { manifest, entries })
    }
}

fn compute_manifest_checksum(metadata: &BundleMetadata, entries: &[SupportBundleEntry]) -> String {
    let mut acc = String::new();
    acc.push_str(ARCHIVE_SCHEMA_V1);
    acc.push('|');
    acc.push_str(&metadata.bundle_id);
    acc.push('|');
    acc.push_str(&metadata.app_version);
    acc.push('|');
    acc.push_str(&metadata.platform);
    acc.push('|');
    acc.push_str(metadata.privacy_level.as_code());
    acc.push('|');
    acc.push_str(&metadata.created_at_ms.to_string());
    for entry in entries {
        acc.push('\n');
        acc.push_str(&entry.record_id);
        acc.push('|');
        acc.push_str(entry.category.as_code());
        acc.push('|');
        acc.push_str(entry.severity.as_code());
        acc.push('|');
        acc.push_str(&entry.timestamp_ms.to_string());
        acc.push('|');
        acc.push_str(&entry.checksum_hex);
    }
    checksum_hex(acc.as_bytes())
}

fn escape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(input: &str) -> Result<String, TelemetryExportError> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    return Err(TelemetryExportError::MalformedArchive(format!(
                        "未知转义序列：\\{other}"
                    )));
                }
                None => {
                    return Err(TelemetryExportError::MalformedArchive(
                        "字段末尾存在未闭合的反斜杠".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn encode_tags(tags: &BTreeMap<String, String>) -> String {
    let mut parts = Vec::with_capacity(tags.len());
    for (k, v) in tags {
        parts.push(format!("{}={}", escape_field(k), escape_field(v)));
    }
    parts.join(",")
}

fn decode_tags(raw: &str) -> Result<BTreeMap<String, String>, TelemetryExportError> {
    let mut tags = BTreeMap::new();
    if raw.is_empty() {
        return Ok(tags);
    }
    for pair in raw.split(',') {
        let Some((k, v)) = pair.split_once('=') else {
            return Err(TelemetryExportError::MalformedArchive(format!(
                "标签项缺少等号分隔符：{pair}"
            )));
        };
        tags.insert(unescape_field(k)?, unescape_field(v)?);
    }
    Ok(tags)
}

fn encode_redaction_stats(stats: &BTreeMap<String, usize>) -> String {
    let mut parts = Vec::with_capacity(stats.len());
    for (k, v) in stats {
        parts.push(format!("{}={}", escape_field(k), v));
    }
    parts.join(",")
}

fn decode_redaction_stats(raw: &str) -> Result<BTreeMap<String, usize>, TelemetryExportError> {
    let mut map = BTreeMap::new();
    if raw.is_empty() {
        return Ok(map);
    }
    for pair in raw.split(',') {
        let Some((k, v)) = pair.split_once('=') else {
            return Err(TelemetryExportError::MalformedArchive(format!(
                "脱敏统计项格式无效：{pair}"
            )));
        };
        let count = v.parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive(format!("脱敏统计计数不是有效整数：{v}"))
        })?;
        map.insert(unescape_field(k)?, count);
    }
    Ok(map)
}

pub fn encode_archive(archive: &OfflineBundleArchive) -> String {
    let m = &archive.manifest;
    let mut lines = Vec::with_capacity(archive.entries.len() + 2);
    lines.push(m.schema_version.clone());
    lines.push(format!(
        "M|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        escape_field(&m.bundle_id),
        escape_field(&m.app_version),
        escape_field(&m.platform),
        m.privacy_level.as_code(),
        m.created_at_ms,
        m.entry_count,
        m.dropped_by_consent,
        m.dropped_by_budget,
        m.redaction_total,
        m.total_payload_bytes,
        encode_redaction_stats(&m.redactions_by_kind),
        escape_field(&m.manifest_checksum_hex),
    ));
    for e in &archive.entries {
        lines.push(format!(
            "E|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&e.record_id),
            e.category.as_code(),
            e.severity.as_code(),
            e.timestamp_ms,
            e.original_bytes,
            e.redacted_bytes,
            if e.truncated { "1" } else { "0" },
            escape_field(&e.checksum_hex),
            encode_tags(&e.tags),
            escape_field(&e.payload),
        ));
    }
    lines.join("\n")
}

pub fn decode_archive(raw: &str) -> Result<OfflineBundleArchive, TelemetryExportError> {
    let mut lines = raw.lines();
    let Some(header) = lines.next() else {
        return Err(TelemetryExportError::MalformedArchive(
            "归档文本为空".to_string(),
        ));
    };
    if header != ARCHIVE_SCHEMA_V1 {
        return Err(TelemetryExportError::UnsupportedSchemaVersion(
            header.to_string(),
        ));
    }
    let Some(manifest_line) = lines.next() else {
        return Err(TelemetryExportError::MalformedArchive(
            "归档缺少清单行".to_string(),
        ));
    };
    let m_parts: Vec<&str> = manifest_line.split('|').collect();
    if m_parts.len() != 13 || m_parts[0] != "M" {
        return Err(TelemetryExportError::MalformedArchive(
            "归档清单行字段数量不正确".to_string(),
        ));
    }
    let manifest = OfflineBundleManifest {
        schema_version: header.to_string(),
        bundle_id: unescape_field(m_parts[1])?,
        app_version: unescape_field(m_parts[2])?,
        platform: unescape_field(m_parts[3])?,
        privacy_level: PrivacyLevel::from_code(m_parts[4])?,
        created_at_ms: m_parts[5].parse::<u64>().map_err(|_| {
            TelemetryExportError::MalformedArchive("创建时间不是有效整数".to_string())
        })?,
        entry_count: m_parts[6].parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive("条目数量不是有效整数".to_string())
        })?,
        dropped_by_consent: m_parts[7].parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive("同意过滤丢弃数不是有效整数".to_string())
        })?,
        dropped_by_budget: m_parts[8].parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive("预算裁剪丢弃数不是有效整数".to_string())
        })?,
        redaction_total: m_parts[9].parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive("脱敏总数不是有效整数".to_string())
        })?,
        total_payload_bytes: m_parts[10].parse::<usize>().map_err(|_| {
            TelemetryExportError::MalformedArchive("总载荷字节数不是有效整数".to_string())
        })?,
        redactions_by_kind: decode_redaction_stats(m_parts[11])?,
        manifest_checksum_hex: unescape_field(m_parts[12])?,
    };

    let mut entries = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let e_parts: Vec<&str> = line.split('|').collect();
        if e_parts.len() != 11 || e_parts[0] != "E" {
            return Err(TelemetryExportError::MalformedArchive(
                "归档条目行字段数量不正确".to_string(),
            ));
        }
        let truncated = match e_parts[7] {
            "1" => true,
            "0" => false,
            other => {
                return Err(TelemetryExportError::MalformedArchive(format!(
                    "截断标记无效：{other}"
                )));
            }
        };
        entries.push(SupportBundleEntry {
            record_id: unescape_field(e_parts[1])?,
            category: TelemetryCategory::from_code(e_parts[2])?,
            severity: TelemetrySeverity::from_code(e_parts[3])?,
            timestamp_ms: e_parts[4].parse::<u64>().map_err(|_| {
                TelemetryExportError::MalformedArchive("条目时间戳不是有效整数".to_string())
            })?,
            original_bytes: e_parts[5].parse::<usize>().map_err(|_| {
                TelemetryExportError::MalformedArchive("原始字节数不是有效整数".to_string())
            })?,
            redacted_bytes: e_parts[6].parse::<usize>().map_err(|_| {
                TelemetryExportError::MalformedArchive("脱敏字节数不是有效整数".to_string())
            })?,
            truncated,
            checksum_hex: unescape_field(e_parts[8])?,
            tags: decode_tags(e_parts[9])?,
            payload: unescape_field(e_parts[10])?,
        });
    }

    let archive = OfflineBundleArchive { manifest, entries };
    verify_archive_integrity(&archive)?;
    Ok(archive)
}

pub fn verify_archive_integrity(
    archive: &OfflineBundleArchive,
) -> Result<(), TelemetryExportError> {
    if archive.manifest.schema_version != ARCHIVE_SCHEMA_V1 {
        return Err(TelemetryExportError::UnsupportedSchemaVersion(
            archive.manifest.schema_version.clone(),
        ));
    }
    if archive.entries.len() != archive.manifest.entry_count {
        return Err(TelemetryExportError::EntryCountMismatch {
            expected: archive.manifest.entry_count,
            actual: archive.entries.len(),
        });
    }
    let mut actual_total_bytes = 0usize;
    for entry in &archive.entries {
        let actual_hex = checksum_hex(entry.payload.as_bytes());
        if actual_hex != entry.checksum_hex {
            return Err(TelemetryExportError::ChecksumMismatch {
                target: entry.record_id.clone(),
                expected: entry.checksum_hex.clone(),
                actual: actual_hex,
            });
        }
        actual_total_bytes = actual_total_bytes.saturating_add(entry.payload.len());
    }
    if actual_total_bytes != archive.manifest.total_payload_bytes {
        return Err(TelemetryExportError::ByteCountMismatch {
            expected: archive.manifest.total_payload_bytes,
            actual: actual_total_bytes,
        });
    }
    let metadata = BundleMetadata {
        bundle_id: archive.manifest.bundle_id.clone(),
        app_version: archive.manifest.app_version.clone(),
        platform: archive.manifest.platform.clone(),
        created_at_ms: archive.manifest.created_at_ms,
        privacy_level: archive.manifest.privacy_level,
    };
    let expected_manifest_hex = compute_manifest_checksum(&metadata, &archive.entries);
    if expected_manifest_hex != archive.manifest.manifest_checksum_hex {
        return Err(TelemetryExportError::ChecksumMismatch {
            target: "manifest".to_string(),
            expected: archive.manifest.manifest_checksum_hex.clone(),
            actual: expected_manifest_hex,
        });
    }
    Ok(())
}

pub fn build_audit_summary(archive: &OfflineBundleArchive) -> String {
    let m = &archive.manifest;
    let mut by_category: BTreeMap<TelemetryCategory, usize> = BTreeMap::new();
    let mut truncated_count = 0usize;
    for entry in &archive.entries {
        let slot = by_category.entry(entry.category).or_insert(0);
        *slot = slot.saturating_add(1);
        if entry.truncated {
            truncated_count = truncated_count.saturating_add(1);
        }
    }
    let mut lines = Vec::new();
    lines.push(format!("支持包编号：{}", m.bundle_id));
    lines.push(format!(
        "应用版本：{}（平台：{}）",
        m.app_version, m.platform
    ));
    lines.push(format!("隐私等级：{}", m.privacy_level.label_zh()));
    lines.push(format!(
        "导出统计：保留 {} 条，同意过滤丢弃 {} 条，预算裁剪丢弃 {} 条，截断 {} 条",
        m.entry_count, m.dropped_by_consent, m.dropped_by_budget, truncated_count
    ));
    lines.push(format!(
        "脱敏统计：累计替换 {} 处，载荷总字节数 {} 字节",
        m.redaction_total, m.total_payload_bytes
    ));
    for (cat, count) in by_category {
        lines.push(format!("分类汇总：{} = {} 条", cat.label_zh(), count));
    }
    lines.push(format!("清单校验和：{}", m.manifest_checksum_hex));
    lines.join("\n")
}

#[cfg(test)]
mod tests;
