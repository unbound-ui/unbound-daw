use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SCHEMA_VERSION: u32 = 1;
const MAX_SCHEMA_VERSION: u32 = 4;
const MAX_BUNDLE_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;
const MAX_LOG_SECTION_BYTES: usize = 4 * 1024 * 1024;
const MAX_METADATA_SECTION_BYTES: usize = 256 * 1024;
const MAX_ENTRY_COUNT: usize = 1024;
const MAX_FIELD_KEY_LEN: usize = 128;
const MAX_FIELD_VALUE_LEN: usize = 4096;
const MAX_TRACK_COUNT: usize = 2048;
const MAX_PLUGIN_SLOT_COUNT: usize = 4096;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const SHA256_HEX_LEN: usize = 64;
const WARN_UTILIZATION_BPS: u32 = 8_500;
const REDACTED_MARKER: &str = "[已脱敏]";
const TRUNCATED_MARKER: &str = "[已截断]";
const ALLOWED_SAMPLE_RATES_HZ: [u32; 8] = [
    44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
];
const DROP_KEY_TOKENS: [&str; 12] = [
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "authorization",
    "cookie",
    "private_key",
    "credential",
    "raw_audio",
    "pcm_data",
];
const MASK_KEY_TOKENS: [&str; 9] = [
    "email",
    "phone",
    "username",
    "user_name",
    "user_home",
    "home_dir",
    "license_key",
    "serial_number",
    "abs_path",
];
const REQUIRED_SECTIONS: [BundleSectionKind; 4] = [
    BundleSectionKind::CrashHeader,
    BundleSectionKind::AudioDeviceState,
    BundleSectionKind::ProjectSnapshot,
    BundleSectionKind::SystemInfo,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashBundleSpecError {
    EmptyField {
        field: &'static str,
    },
    InvalidBundleId(String),
    InvalidTimestamp(u64),
    InvalidSchemaVersion {
        actual: u32,
        min_supported: u32,
        max_supported: u32,
    },
    InvalidAudioParam {
        field: &'static str,
        detail: String,
    },
    InvalidChecksumFormat(String),
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    DuplicateSectionId(String),
    MissingRequiredSection(BundleSectionKind),
    InvalidFieldKey(String),
    ControlCharDetected {
        field: String,
    },
    ForbiddenRawFieldLeak {
        key: String,
        reason: String,
    },
    SizeLimitExceeded {
        scope: String,
        actual_bytes: usize,
        limit_bytes: usize,
    },
    EntryCountExceeded {
        actual_count: usize,
        limit_count: usize,
    },
    InvalidBudgetPolicy(String),
}

impl fmt::Display for CrashBundleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => {
                write!(f, "必填字段“{field}”不能为空")
            }
            Self::InvalidBundleId(value) => {
                write!(
                    f,
                    "诊断包标识“{value}”格式非法，仅允许字母、数字、连字符与下划线"
                )
            }
            Self::InvalidTimestamp(ts) => {
                write!(f, "诊断包时间戳 {ts} 非法，必须大于 0")
            }
            Self::InvalidSchemaVersion {
                actual,
                min_supported,
                max_supported,
            } => {
                write!(
                    f,
                    "工程快照协议版本 {actual} 不受支持，有效范围为 {min_supported}..={max_supported}"
                )
            }
            Self::InvalidAudioParam { field, detail } => {
                write!(f, "音频参数“{field}”校验失败：{detail}")
            }
            Self::InvalidChecksumFormat(value) => {
                write!(
                    f,
                    "校验和“{value}”格式非法，必须为 {SHA256_HEX_LEN} 位十六进制字符串"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "工程快照校验和不匹配：期望 {expected}，实际 {actual}")
            }
            Self::DuplicateSectionId(id) => {
                write!(f, "诊断包存在重复分段标识“{id}”")
            }
            Self::MissingRequiredSection(kind) => {
                write!(f, "诊断包缺少必选分段“{}”", kind.label_zh())
            }
            Self::InvalidFieldKey(key) => {
                write!(
                    f,
                    "字段键名“{key}”非法，长度需在 1..={MAX_FIELD_KEY_LEN} 且不含空白"
                )
            }
            Self::ControlCharDetected { field } => {
                write!(f, "字段“{field}”包含非法控制字符")
            }
            Self::ForbiddenRawFieldLeak { key, reason } => {
                write!(f, "检测到未脱敏敏感字段“{key}”：{reason}")
            }
            Self::SizeLimitExceeded {
                scope,
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "诊断包“{scope}”体积超出上限：实际 {actual_bytes} 字节，上限 {limit_bytes} 字节"
                )
            }
            Self::EntryCountExceeded {
                actual_count,
                limit_count,
            } => {
                write!(
                    f,
                    "诊断包字段条目数超出上限：实际 {actual_count} 项，上限 {limit_count} 项"
                )
            }
            Self::InvalidBudgetPolicy(detail) => {
                write!(f, "体积预算策略配置无效：{detail}")
            }
        }
    }
}

impl Error for CrashBundleSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BundleSectionKind {
    CrashHeader,
    AudioDeviceState,
    ProjectSnapshot,
    PluginInventory,
    RecentLogs,
    SystemInfo,
}

impl BundleSectionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CrashHeader => "崩溃头信息",
            Self::AudioDeviceState => "音频设备状态",
            Self::ProjectSnapshot => "工程快照",
            Self::PluginInventory => "插件清单",
            Self::RecentLogs => "近期日志",
            Self::SystemInfo => "系统信息",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityClass {
    Allowed,
    Mask,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionAction {
    Kept,
    Masked,
    Dropped,
    Truncated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedFieldRecord {
    pub key: String,
    pub original_len: usize,
    pub sanitized_value: String,
    pub action: RedactionAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RedactionSummary {
    pub kept_count: usize,
    pub masked_count: usize,
    pub dropped_count: usize,
    pub truncated_count: usize,
    pub records: Vec<RedactedFieldRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSnapshotHeader {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub track_count: usize,
    pub plugin_slot_count: usize,
    pub is_realtime_active: bool,
    pub checksum_hex: String,
    pub computed_checksum_hex: Option<String>,
    pub payload_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleSection {
    pub kind: BundleSectionKind,
    pub id: String,
    pub byte_size: usize,
    pub fields: BTreeMap<String, String>,
    pub checksum_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeBudgetPolicy {
    pub max_total_bytes: usize,
    pub max_snapshot_bytes: usize,
    pub max_log_section_bytes: usize,
    pub max_metadata_section_bytes: usize,
    pub max_entry_count: usize,
}

impl Default for SizeBudgetPolicy {
    fn default() -> Self {
        Self {
            max_total_bytes: MAX_BUNDLE_TOTAL_BYTES,
            max_snapshot_bytes: MAX_SNAPSHOT_BYTES,
            max_log_section_bytes: MAX_LOG_SECTION_BYTES,
            max_metadata_section_bytes: MAX_METADATA_SECTION_BYTES,
            max_entry_count: MAX_ENTRY_COUNT,
        }
    }
}

impl SizeBudgetPolicy {
    pub fn validate(&self) -> Result<(), CrashBundleSpecError> {
        if self.max_total_bytes == 0 {
            return Err(CrashBundleSpecError::InvalidBudgetPolicy(
                "总体积上限必须大于 0".to_string(),
            ));
        }
        if self.max_snapshot_bytes == 0 || self.max_snapshot_bytes > self.max_total_bytes {
            return Err(CrashBundleSpecError::InvalidBudgetPolicy(
                "工程快照体积上限必须大于 0 且不超过总体积上限".to_string(),
            ));
        }
        if self.max_log_section_bytes == 0 || self.max_log_section_bytes > self.max_total_bytes {
            return Err(CrashBundleSpecError::InvalidBudgetPolicy(
                "日志分段体积上限必须大于 0 且不超过总体积上限".to_string(),
            ));
        }
        if self.max_metadata_section_bytes == 0
            || self.max_metadata_section_bytes > self.max_total_bytes
        {
            return Err(CrashBundleSpecError::InvalidBudgetPolicy(
                "元数据分段体积上限必须大于 0 且不超过总体积上限".to_string(),
            ));
        }
        if self.max_entry_count == 0 {
            return Err(CrashBundleSpecError::InvalidBudgetPolicy(
                "字段条目数上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashBundleManifest {
    pub bundle_id: String,
    pub app_version: String,
    pub created_at_epoch_ms: u64,
    pub snapshot: ProjectSnapshotHeader,
    pub sections: Vec<BundleSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeAuditReport {
    pub total_bytes: usize,
    pub max_total_bytes: usize,
    pub section_bytes: BTreeMap<BundleSectionKind, usize>,
    pub entry_count: usize,
    pub utilization_bps: u32,
    pub within_budget: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleAuditReport {
    pub bundle_id: String,
    pub redaction_summary: RedactionSummary,
    pub size_audit: SizeAuditReport,
    pub snapshot_valid: bool,
    pub leaked_keys: Vec<String>,
    pub passed: bool,
    pub findings: Vec<String>,
}

pub fn classify_field_sensitivity(key: &str) -> SensitivityClass {
    let lower = key.to_ascii_lowercase();
    for token in DROP_KEY_TOKENS {
        if lower.contains(token) {
            return SensitivityClass::Drop;
        }
    }
    for token in MASK_KEY_TOKENS {
        if lower.contains(token) {
            return SensitivityClass::Mask;
        }
    }
    SensitivityClass::Allowed
}

pub fn is_valid_hex_digest(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_bundle_id(bundle_id: &str) -> Result<(), CrashBundleSpecError> {
    if bundle_id.is_empty() {
        return Err(CrashBundleSpecError::EmptyField { field: "bundle_id" });
    }
    let valid = bundle_id.len() <= 96
        && bundle_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !valid {
        return Err(CrashBundleSpecError::InvalidBundleId(bundle_id.to_string()));
    }
    Ok(())
}

fn validate_field_key(key: &str) -> Result<(), CrashBundleSpecError> {
    if key.is_empty()
        || key.len() > MAX_FIELD_KEY_LEN
        || key.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(CrashBundleSpecError::InvalidFieldKey(key.to_string()));
    }
    Ok(())
}

fn has_illegal_control_char(value: &str) -> bool {
    value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
}

fn contains_sensitive_value_pattern(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains("bearer ")
        || lower.contains("eyj")
        || lower.contains("/users/")
        || lower.contains("/home/")
        || lower.contains("c:\\users\\")
        || lower.contains("sk-")
        || lower.contains("ghp_")
    {
        return true;
    }
    looks_like_email(value)
}

fn looks_like_email(value: &str) -> bool {
    for part in value.split_whitespace() {
        let trimmed =
            part.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '@' && c != '.');
        let mut iter = trimmed.split('@');
        if let (Some(local), Some(domain), None) = (iter.next(), iter.next(), iter.next()) {
            if !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
            {
                return true;
            }
        }
    }
    false
}

fn truncate_utf8_with_marker(value: &str, max_bytes: usize) -> String {
    let marker_len = TRUNCATED_MARKER.len();
    if max_bytes <= marker_len {
        return TRUNCATED_MARKER.to_string();
    }
    let allowed = max_bytes - marker_len;
    let mut end = 0usize;
    for (idx, ch) in value.char_indices() {
        let next = idx + ch.len_utf8();
        if next > allowed {
            break;
        }
        end = next;
    }
    let mut out = String::with_capacity(end + marker_len);
    out.push_str(&value[..end]);
    out.push_str(TRUNCATED_MARKER);
    out
}

pub fn redact_value_text(value: &str) -> (String, bool) {
    if contains_sensitive_value_pattern(value) {
        return (REDACTED_MARKER.to_string(), true);
    }
    (value.to_string(), false)
}

pub fn sanitize_fields(
    fields: &BTreeMap<String, String>,
) -> Result<(BTreeMap<String, String>, RedactionSummary), CrashBundleSpecError> {
    let mut sanitized = BTreeMap::new();
    let mut summary = RedactionSummary::default();

    for (key, value) in fields {
        validate_field_key(key)?;
        if has_illegal_control_char(value) {
            return Err(CrashBundleSpecError::ControlCharDetected { field: key.clone() });
        }

        let original_len = value.len();
        match classify_field_sensitivity(key) {
            SensitivityClass::Drop => {
                summary.dropped_count += 1;
                summary.records.push(RedactedFieldRecord {
                    key: key.clone(),
                    original_len,
                    sanitized_value: String::new(),
                    action: RedactionAction::Dropped,
                });
            }
            SensitivityClass::Mask => {
                summary.masked_count += 1;
                sanitized.insert(key.clone(), REDACTED_MARKER.to_string());
                summary.records.push(RedactedFieldRecord {
                    key: key.clone(),
                    original_len,
                    sanitized_value: REDACTED_MARKER.to_string(),
                    action: RedactionAction::Masked,
                });
            }
            SensitivityClass::Allowed => {
                let (redacted, was_masked) = redact_value_text(value);
                if was_masked {
                    summary.masked_count += 1;
                    sanitized.insert(key.clone(), redacted.clone());
                    summary.records.push(RedactedFieldRecord {
                        key: key.clone(),
                        original_len,
                        sanitized_value: redacted,
                        action: RedactionAction::Masked,
                    });
                } else if redacted.len() > MAX_FIELD_VALUE_LEN {
                    let truncated = truncate_utf8_with_marker(&redacted, MAX_FIELD_VALUE_LEN);
                    summary.truncated_count += 1;
                    sanitized.insert(key.clone(), truncated.clone());
                    summary.records.push(RedactedFieldRecord {
                        key: key.clone(),
                        original_len,
                        sanitized_value: truncated,
                        action: RedactionAction::Truncated,
                    });
                } else {
                    summary.kept_count += 1;
                    sanitized.insert(key.clone(), redacted.clone());
                    summary.records.push(RedactedFieldRecord {
                        key: key.clone(),
                        original_len,
                        sanitized_value: redacted,
                        action: RedactionAction::Kept,
                    });
                }
            }
        }
    }

    Ok((sanitized, summary))
}

pub fn verify_no_forbidden_leak(
    fields: &BTreeMap<String, String>,
) -> Result<(), CrashBundleSpecError> {
    for (key, value) in fields {
        match classify_field_sensitivity(key) {
            SensitivityClass::Drop => {
                return Err(CrashBundleSpecError::ForbiddenRawFieldLeak {
                    key: key.clone(),
                    reason: "禁止保留凭据、令牌或原始音频数据字段".to_string(),
                });
            }
            SensitivityClass::Mask => {
                if value != REDACTED_MARKER {
                    return Err(CrashBundleSpecError::ForbiddenRawFieldLeak {
                        key: key.clone(),
                        reason: "敏感字段值未被脱敏占位符替换".to_string(),
                    });
                }
            }
            SensitivityClass::Allowed => {
                if contains_sensitive_value_pattern(value) {
                    return Err(CrashBundleSpecError::ForbiddenRawFieldLeak {
                        key: key.clone(),
                        reason: "字段值疑似包含路径、邮箱或密钥等敏感信息".to_string(),
                    });
                }
            }
        }
    }
    Ok(())
}

pub fn validate_project_snapshot(
    snapshot: &ProjectSnapshotHeader,
) -> Result<(), CrashBundleSpecError> {
    if snapshot.schema_version < MIN_SCHEMA_VERSION || snapshot.schema_version > MAX_SCHEMA_VERSION
    {
        return Err(CrashBundleSpecError::InvalidSchemaVersion {
            actual: snapshot.schema_version,
            min_supported: MIN_SCHEMA_VERSION,
            max_supported: MAX_SCHEMA_VERSION,
        });
    }
    if snapshot.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || snapshot.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        || !ALLOWED_SAMPLE_RATES_HZ.contains(&snapshot.sample_rate_hz)
    {
        return Err(CrashBundleSpecError::InvalidAudioParam {
            field: "sample_rate_hz",
            detail: format!("采样率 {} Hz 不在支持的标准档位内", snapshot.sample_rate_hz),
        });
    }
    if snapshot.buffer_frames < MIN_BUFFER_FRAMES
        || snapshot.buffer_frames > MAX_BUFFER_FRAMES
        || !snapshot.buffer_frames.is_power_of_two()
    {
        return Err(CrashBundleSpecError::InvalidAudioParam {
            field: "buffer_frames",
            detail: format!(
                "缓冲帧数 {} 必须为 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES} 的 2 的幂",
                snapshot.buffer_frames
            ),
        });
    }
    if snapshot.track_count > MAX_TRACK_COUNT {
        return Err(CrashBundleSpecError::InvalidAudioParam {
            field: "track_count",
            detail: format!(
                "音轨数 {} 超出审计上限 {MAX_TRACK_COUNT}",
                snapshot.track_count
            ),
        });
    }
    if snapshot.plugin_slot_count > MAX_PLUGIN_SLOT_COUNT {
        return Err(CrashBundleSpecError::InvalidAudioParam {
            field: "plugin_slot_count",
            detail: format!(
                "插件槽位数 {} 超出审计上限 {MAX_PLUGIN_SLOT_COUNT}",
                snapshot.plugin_slot_count
            ),
        });
    }
    if !is_valid_hex_digest(&snapshot.checksum_hex, SHA256_HEX_LEN) {
        return Err(CrashBundleSpecError::InvalidChecksumFormat(
            snapshot.checksum_hex.clone(),
        ));
    }
    if let Some(actual) = &snapshot.computed_checksum_hex {
        if !is_valid_hex_digest(actual, SHA256_HEX_LEN) {
            return Err(CrashBundleSpecError::InvalidChecksumFormat(actual.clone()));
        }
        if !actual.eq_ignore_ascii_case(&snapshot.checksum_hex) {
            return Err(CrashBundleSpecError::ChecksumMismatch {
                expected: snapshot.checksum_hex.clone(),
                actual: actual.clone(),
            });
        }
    }
    Ok(())
}

fn section_limit_bytes(kind: BundleSectionKind, policy: &SizeBudgetPolicy) -> usize {
    match kind {
        BundleSectionKind::ProjectSnapshot => policy.max_snapshot_bytes,
        BundleSectionKind::RecentLogs => policy.max_log_section_bytes,
        BundleSectionKind::CrashHeader
        | BundleSectionKind::AudioDeviceState
        | BundleSectionKind::PluginInventory
        | BundleSectionKind::SystemInfo => policy.max_metadata_section_bytes,
    }
}

fn compute_utilization_bps(total_bytes: usize, limit_bytes: usize) -> u32 {
    if limit_bytes == 0 {
        return u32::MAX;
    }
    let scaled = (total_bytes as u128).saturating_mul(10_000) / (limit_bytes as u128);
    if scaled > u128::from(u32::MAX) {
        u32::MAX
    } else {
        scaled as u32
    }
}

pub fn audit_bundle_size(
    manifest: &CrashBundleManifest,
    policy: &SizeBudgetPolicy,
) -> Result<SizeAuditReport, CrashBundleSpecError> {
    policy.validate()?;

    let mut section_bytes: BTreeMap<BundleSectionKind, usize> = BTreeMap::new();
    let mut entry_count = 0usize;
    let mut total_bytes = manifest.snapshot.payload_bytes;
    let mut warnings = Vec::new();

    if manifest.snapshot.payload_bytes > policy.max_snapshot_bytes {
        return Err(CrashBundleSpecError::SizeLimitExceeded {
            scope: "工程快照".to_string(),
            actual_bytes: manifest.snapshot.payload_bytes,
            limit_bytes: policy.max_snapshot_bytes,
        });
    }

    for section in &manifest.sections {
        let limit = section_limit_bytes(section.kind, policy);
        if section.byte_size > limit {
            return Err(CrashBundleSpecError::SizeLimitExceeded {
                scope: section.kind.label_zh().to_string(),
                actual_bytes: section.byte_size,
                limit_bytes: limit,
            });
        }
        *section_bytes.entry(section.kind).or_insert(0) += section.byte_size;
        total_bytes = total_bytes.saturating_add(section.byte_size);
        entry_count = entry_count.saturating_add(section.fields.len());
    }

    if entry_count > policy.max_entry_count {
        return Err(CrashBundleSpecError::EntryCountExceeded {
            actual_count: entry_count,
            limit_count: policy.max_entry_count,
        });
    }

    if total_bytes > policy.max_total_bytes {
        return Err(CrashBundleSpecError::SizeLimitExceeded {
            scope: "诊断包总计".to_string(),
            actual_bytes: total_bytes,
            limit_bytes: policy.max_total_bytes,
        });
    }

    let utilization_bps = compute_utilization_bps(total_bytes, policy.max_total_bytes);
    if utilization_bps >= WARN_UTILIZATION_BPS {
        warnings.push(format!(
            "诊断包体积已占用预算上限的 {:.2}%，建议裁剪历史日志分段",
            f64::from(utilization_bps) / 100.0
        ));
    }

    Ok(SizeAuditReport {
        total_bytes,
        max_total_bytes: policy.max_total_bytes,
        section_bytes,
        entry_count,
        utilization_bps,
        within_budget: true,
        warnings,
    })
}

fn validate_manifest_structure(manifest: &CrashBundleManifest) -> Result<(), CrashBundleSpecError> {
    validate_bundle_id(&manifest.bundle_id)?;
    if manifest.app_version.trim().is_empty() {
        return Err(CrashBundleSpecError::EmptyField {
            field: "app_version",
        });
    }
    if manifest.created_at_epoch_ms == 0 {
        return Err(CrashBundleSpecError::InvalidTimestamp(0));
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_kinds = BTreeSet::new();
    for section in &manifest.sections {
        if section.id.trim().is_empty() {
            return Err(CrashBundleSpecError::EmptyField {
                field: "section.id",
            });
        }
        if !seen_ids.insert(section.id.clone()) {
            return Err(CrashBundleSpecError::DuplicateSectionId(section.id.clone()));
        }
        if let Some(checksum) = &section.checksum_hex {
            if !is_valid_hex_digest(checksum, SHA256_HEX_LEN) {
                return Err(CrashBundleSpecError::InvalidChecksumFormat(
                    checksum.clone(),
                ));
            }
        }
        seen_kinds.insert(section.kind);
    }
    for required in REQUIRED_SECTIONS {
        if !seen_kinds.contains(&required) {
            return Err(CrashBundleSpecError::MissingRequiredSection(required));
        }
    }
    Ok(())
}

pub fn audit_crash_bundle(
    manifest: &CrashBundleManifest,
    policy: &SizeBudgetPolicy,
) -> Result<BundleAuditReport, CrashBundleSpecError> {
    validate_manifest_structure(manifest)?;
    validate_project_snapshot(&manifest.snapshot)?;
    let size_audit = audit_bundle_size(manifest, policy)?;

    let mut summary = RedactionSummary::default();
    let mut leaked_keys = Vec::new();
    let mut findings = Vec::new();

    for section in &manifest.sections {
        for (key, value) in &section.fields {
            validate_field_key(key)?;
            if has_illegal_control_char(value) {
                return Err(CrashBundleSpecError::ControlCharDetected { field: key.clone() });
            }
            match classify_field_sensitivity(key) {
                SensitivityClass::Drop => {
                    leaked_keys.push(key.clone());
                    findings.push(format!(
                        "分段“{}”存在禁留敏感字段“{key}”",
                        section.kind.label_zh()
                    ));
                }
                SensitivityClass::Mask => {
                    if value != REDACTED_MARKER {
                        leaked_keys.push(key.clone());
                        findings.push(format!(
                            "分段“{}”中的敏感字段“{key}”未脱敏",
                            section.kind.label_zh()
                        ));
                    } else {
                        summary.masked_count += 1;
                    }
                }
                SensitivityClass::Allowed => {
                    if contains_sensitive_value_pattern(value) {
                        leaked_keys.push(key.clone());
                        findings.push(format!(
                            "分段“{}”中的字段“{key}”疑似泄露路径、邮箱或密钥",
                            section.kind.label_zh()
                        ));
                    } else {
                        summary.kept_count += 1;
                    }
                }
            }
        }
    }

    findings.extend(size_audit.warnings.iter().cloned());
    let passed = leaked_keys.is_empty() && size_audit.within_budget;

    Ok(BundleAuditReport {
        bundle_id: manifest.bundle_id.clone(),
        redaction_summary: summary,
        size_audit,
        snapshot_valid: true,
        leaked_keys,
        passed,
        findings,
    })
}

pub fn sanitize_and_audit_bundle(
    manifest: &CrashBundleManifest,
    policy: &SizeBudgetPolicy,
) -> Result<(CrashBundleManifest, BundleAuditReport), CrashBundleSpecError> {
    validate_manifest_structure(manifest)?;
    validate_project_snapshot(&manifest.snapshot)?;

    let mut clean_sections = Vec::with_capacity(manifest.sections.len());
    let mut combined_summary = RedactionSummary::default();

    for section in &manifest.sections {
        let (clean_fields, sec_summary) = sanitize_fields(&section.fields)?;
        verify_no_forbidden_leak(&clean_fields)?;
        combined_summary.kept_count += sec_summary.kept_count;
        combined_summary.masked_count += sec_summary.masked_count;
        combined_summary.dropped_count += sec_summary.dropped_count;
        combined_summary.truncated_count += sec_summary.truncated_count;
        combined_summary.records.extend(sec_summary.records);

        clean_sections.push(BundleSection {
            kind: section.kind,
            id: section.id.clone(),
            byte_size: section.byte_size,
            fields: clean_fields,
            checksum_hex: section.checksum_hex.clone(),
        });
    }

    let clean_manifest = CrashBundleManifest {
        bundle_id: manifest.bundle_id.clone(),
        app_version: manifest.app_version.clone(),
        created_at_epoch_ms: manifest.created_at_epoch_ms,
        snapshot: manifest.snapshot.clone(),
        sections: clean_sections,
    };

    let size_audit = audit_bundle_size(&clean_manifest, policy)?;
    let findings = size_audit.warnings.clone();
    let report = BundleAuditReport {
        bundle_id: clean_manifest.bundle_id.clone(),
        redaction_summary: combined_summary,
        size_audit,
        snapshot_valid: true,
        leaked_keys: Vec::new(),
        passed: true,
        findings,
    };

    Ok((clean_manifest, report))
}

#[cfg(test)]
mod tests;
