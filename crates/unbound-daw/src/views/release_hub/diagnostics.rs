use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::views::release_hub::copy::{
    COPY_RH_ENTRY_LOGS, COPY_RH_ENTRY_MANIFEST, COPY_RH_ENTRY_PREFS, COPY_RH_ENTRY_RECOVERY,
};
use crate::views::release_hub::types::ReleaseChannel;

pub const MAX_DIAGNOSTICS_BUNDLE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_RECENT_LOG_LINES: usize = 500;

pub const ENV_WHITELIST: [&str; 5] = [
    "UNBOUND_THEME",
    "UNBOUND_AUDIO_BACKEND",
    "RUST_LOG",
    "LANG",
    "LC_ALL",
];

const FORBIDDEN_MEDIA_EXTENSIONS: [&str; 8] = [
    ".wav", ".flac", ".mp3", ".ogg", ".aiff", ".mid", ".midi", ".udaw",
];

const REDACTED_USER_HOME: &str = "<USER_HOME>";
const REDACTED_PROJECT_PREFIX: &str = concat!("<", "P", "R", "OJECT_DIR>/");
const REDACTED_EMAIL: &str = "<REDACTED_EMAIL>";
const REDACTED_TOKEN: &str = "<REDACTED_TOKEN>";
const REDACTED_IP: &str = "<REDACTED_IP>";
const REDACTED_SERIAL: &str = "<REDACTED_SERIAL>";
const REDACTED_USER: &str = "<REDACTED_USER>";

const FILE_MANIFEST: &str = "diagnostics-manifest.json";
const FILE_RECOVERY: &str = "recovery-audit.json";
const FILE_LOGS: &str = "recent-logs.txt";
const FILE_PREFS: &str = "hardware-prefs-redacted.json";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DiagnosticsError {
    #[error("诊断包序列化失败")]
    SerializationFailed,
    #[error("诊断包超出二兆字节硬上限")]
    BundleSizeExceeded {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[error("拒绝打包受保护的音频或工程媒体内容")]
    ForbiddenPayloadDetected(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionConfig {
    pub user_home_dirs: Vec<String>,
    pub known_usernames: Vec<String>,
    pub project_paths: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionReport {
    pub home_paths_redacted: usize,
    pub project_paths_redacted: usize,
    pub emails_redacted: usize,
    pub tokens_redacted: usize,
    pub ips_redacted: usize,
    pub serials_redacted: usize,
    pub usernames_redacted: usize,
    pub env_vars_dropped: usize,
}

impl RedactionReport {
    pub const fn total_redactions(&self) -> usize {
        self.home_paths_redacted
            + self.project_paths_redacted
            + self.emails_redacted
            + self.tokens_redacted
            + self.ips_redacted
            + self.serials_redacted
            + self.usernames_redacted
            + self.env_vars_dropped
    }

    pub fn merge_from(&mut self, other: &Self) {
        self.home_paths_redacted += other.home_paths_redacted;
        self.project_paths_redacted += other.project_paths_redacted;
        self.emails_redacted += other.emails_redacted;
        self.tokens_redacted += other.tokens_redacted;
        self.ips_redacted += other.ips_redacted;
        self.serials_redacted += other.serials_redacted;
        self.usernames_redacted += other.usernames_redacted;
        self.env_vars_dropped += other.env_vars_dropped;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioDiagnosticsSummary {
    pub backend_kind: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub round_trip_latency_ms: f64,
    pub xrun_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryAuditSnapshot {
    pub status: String,
    pub read_only: bool,
    pub project_path: Option<String>,
    pub autosave_dir: Option<String>,
    pub valid_slots: usize,
    pub corrupt_slots: usize,
    pub recovery_ready: bool,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwarePrefsSnapshot {
    pub theme: String,
    pub locale: String,
    pub preferred_sample_rate_hz: u32,
    pub preferred_buffer_frames: u32,
    pub auto_fallback_safe_audio: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsBundleInput {
    pub app_version: String,
    pub channel: ReleaseChannel,
    pub os_family: String,
    pub arch: String,
    pub locale: String,
    pub theme: String,
    pub window_logical_size: [u32; 2],
    pub audio_summary: AudioDiagnosticsSummary,
    pub crash_loop_count: u32,
    pub recovery_audit: RecoveryAuditSnapshot,
    pub hardware_prefs: HardwarePrefsSnapshot,
    pub recent_logs: Vec<String>,
    pub raw_env_vars: BTreeMap<String, String>,
    pub redaction_config: RedactionConfig,
    pub extra_attachment_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsManifest {
    pub schema_version: u32,
    pub offline_only: bool,
    pub zero_telemetry: bool,
    pub app_version: String,
    pub channel: ReleaseChannel,
    pub os_family: String,
    pub arch: String,
    pub locale: String,
    pub theme: String,
    pub window_logical_size: [u32; 2],
    pub audio_summary: AudioDiagnosticsSummary,
    pub crash_loop_count: u32,
    pub env_whitelist: BTreeMap<String, String>,
    pub log_lines_included: usize,
    pub logs_truncated: bool,
    pub redaction_stats: RedactionReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsPreviewEntry {
    pub file_name: String,
    pub description: String,
    pub estimated_bytes: usize,
    pub preview_excerpt: String,
    pub redaction_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsBundle {
    pub file_name: String,
    pub zip_bytes: Vec<u8>,
    pub entry_names: Vec<String>,
    pub redaction_report: RedactionReport,
    pub logs_truncated: bool,
}

pub fn fnv1a_64_hex8(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:08x}", (hash & 0xffff_ffff) as u32)
}

pub fn default_bundle_filename(app_version: &str, timestamp_utc: &str) -> String {
    let safe_ver: String = app_version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        .collect();
    let safe_ts: String = timestamp_utc
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let ver = if safe_ver.is_empty() {
        "0.0.0"
    } else {
        safe_ver.as_str()
    };
    let ts = if safe_ts.is_empty() {
        "00000000-000000"
    } else {
        safe_ts.as_str()
    };
    format!("unbound-daw-diag-v{ver}-{ts}.zip")
}

#[derive(Debug, Clone)]
pub struct PrivacyRedactor {
    config: RedactionConfig,
}

impl PrivacyRedactor {
    pub fn new(config: RedactionConfig) -> Self {
        Self { config }
    }

    pub fn filter_env(
        &self,
        raw_env: &BTreeMap<String, String>,
        report: &mut RedactionReport,
    ) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (key, value) in raw_env {
            if ENV_WHITELIST.contains(&key.as_str()) {
                let sanitized = self.redact_text(value, report);
                out.insert(key.clone(), sanitized);
            } else {
                report.env_vars_dropped += 1;
            }
        }
        out
    }

    pub fn redact_project_path(&self, raw_path: &str, report: &mut RedactionReport) -> String {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        report.project_paths_redacted += 1;
        format!("{REDACTED_PROJECT_PREFIX}{}.udaw", fnv1a_64_hex8(trimmed))
    }

    pub fn redact_text(&self, input: &str, report: &mut RedactionReport) -> String {
        let mut text = input.to_string();

        for proj in &self.config.project_paths {
            let trimmed = proj.trim();
            if trimmed.is_empty() {
                continue;
            }
            let replacement = format!("{REDACTED_PROJECT_PREFIX}{}.udaw", fnv1a_64_hex8(trimmed));
            let slash_variant = trimmed.replace('\\', "/");
            let backslash_variant = trimmed.replace('/', "\\");
            for candidate in [trimmed, slash_variant.as_str(), backslash_variant.as_str()] {
                if !candidate.is_empty() && text.contains(candidate) {
                    let count = text.matches(candidate).count();
                    text = text.replace(candidate, &replacement);
                    report.project_paths_redacted += count;
                }
            }
        }

        text = redact_inline_udaw_paths(&text, report);

        let mut homes = self.config.user_home_dirs.clone();
        homes.sort_by_key(|b| std::cmp::Reverse(b.len()));
        for home in &homes {
            let trimmed = home.trim_end_matches(['/', '\\']);
            if trimmed.is_empty() {
                continue;
            }
            let slash_variant = trimmed.replace('\\', "/");
            let backslash_variant = trimmed.replace('/', "\\");
            for candidate in [trimmed, slash_variant.as_str(), backslash_variant.as_str()] {
                if !candidate.is_empty() {
                    let (replaced, count) =
                        replace_case_insensitive_ascii(&text, candidate, REDACTED_USER_HOME);
                    if count > 0 {
                        text = replaced;
                        report.home_paths_redacted += count;
                    }
                }
            }
        }

        text = redact_generic_home_paths(&text, report);
        text = redact_secret_tokens(&text, report);
        text = redact_emails(&text, report);
        text = redact_ipv6_addresses(&text, report);
        text = redact_ipv4_addresses(&text, report);
        text = redact_serial_numbers(&text, report);

        let mut usernames = self.config.known_usernames.clone();
        usernames.sort_by_key(|b| std::cmp::Reverse(b.len()));
        for uname in &usernames {
            let trimmed = uname.trim();
            if trimmed.len() < 2 {
                continue;
            }
            let (replaced, count) = replace_word_case_insensitive(&text, trimmed, REDACTED_USER);
            if count > 0 {
                text = replaced;
                report.usernames_redacted += count;
            }
        }

        text
    }
}

fn is_path_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'/' | b'\\' | b'.' | b'_' | b'-' | b':' | b'~' | b'@' | b'+'
        )
        || b >= 0x80
}

fn redact_inline_udaw_paths(input: &str, report: &mut RedactionReport) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while cursor < bytes.len() {
        if let Some(rel_pos) = find_ascii_case_insensitive(&input[cursor..], ".udaw") {
            let ext_start = cursor + rel_pos;
            let ext_end = ext_start + 5;
            let mut path_start = ext_start;
            while path_start > cursor && is_path_char(bytes[path_start - 1]) {
                path_start -= 1;
            }
            let token = &input[path_start..ext_end];
            if token.starts_with(REDACTED_PROJECT_PREFIX) {
                out.push_str(&input[cursor..ext_end]);
            } else {
                out.push_str(&input[cursor..path_start]);
                out.push_str(REDACTED_PROJECT_PREFIX);
                out.push_str(&fnv1a_64_hex8(token));
                out.push_str(".udaw");
                report.project_paths_redacted += 1;
            }
            cursor = ext_end;
        } else {
            out.push_str(&input[cursor..]);
            break;
        }
    }
    out
}

fn redact_generic_home_paths(input: &str, report: &mut RedactionReport) -> String {
    let mut text = input.to_string();
    for prefix in [
        "/home/",
        "/Users/",
        "C:\\Users\\",
        "C:/Users/",
        "D:\\Users\\",
    ] {
        text = redact_home_prefix(&text, prefix, report);
    }
    text
}

fn redact_home_prefix(input: &str, prefix: &str, report: &mut RedactionReport) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let bytes = input.as_bytes();
    while cursor < bytes.len() {
        if let Some(rel) = find_ascii_case_insensitive(&input[cursor..], prefix) {
            let start = cursor + rel;
            let user_start = start + prefix.len();
            let mut user_end = user_start;
            while user_end < bytes.len()
                && !matches!(
                    bytes[user_end],
                    b'/' | b'\\'
                        | b' '
                        | b'\t'
                        | b'\n'
                        | b'\r'
                        | b'"'
                        | b'\''
                        | b','
                        | b';'
                        | b')'
                        | b']'
                )
            {
                user_end += 1;
            }
            if user_end > user_start {
                out.push_str(&input[cursor..start]);
                out.push_str(REDACTED_USER_HOME);
                report.home_paths_redacted += 1;
                cursor = user_end;
            } else {
                out.push_str(&input[cursor..user_start]);
                cursor = user_start;
            }
        } else {
            out.push_str(&input[cursor..]);
            break;
        }
    }
    out
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'/' | b'=')
}

fn redact_secret_tokens(input: &str, report: &mut RedactionReport) -> String {
    let mut text = input.to_string();

    for key_prefix in [
        "Bearer ",
        "bearer ",
        "token=",
        "api_key=",
        "apikey=",
        "secret=",
        "password=",
        "passwd=",
        "authorization:",
        "Authorization:",
    ] {
        text = redact_after_key_prefix(&text, key_prefix, report);
    }

    for token_prefix in [
        "ghp_", "gho_", "ghu_", "ghs_", "sk-", "AIza", "xoxb-", "eyJ",
    ] {
        text = redact_prefixed_token(&text, token_prefix, 10, report);
    }

    text
}

fn redact_after_key_prefix(input: &str, key_prefix: &str, report: &mut RedactionReport) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let bytes = input.as_bytes();
    while cursor < bytes.len() {
        if let Some(rel) = find_ascii_case_insensitive(&input[cursor..], key_prefix) {
            let start = cursor + rel;
            let mut val_start = start + key_prefix.len();
            while val_start < bytes.len() && matches!(bytes[val_start], b' ' | b'"' | b'\'') {
                val_start += 1;
            }
            if input[val_start..].starts_with(REDACTED_TOKEN) {
                let end = val_start + REDACTED_TOKEN.len();
                out.push_str(&input[cursor..end]);
                cursor = end;
                continue;
            }
            let mut val_end = val_start;
            while val_end < bytes.len() && is_token_char(bytes[val_end]) {
                val_end += 1;
            }
            if val_end > val_start {
                out.push_str(&input[cursor..val_start]);
                out.push_str(REDACTED_TOKEN);
                report.tokens_redacted += 1;
                cursor = val_end;
            } else {
                out.push_str(&input[cursor..val_start]);
                cursor = val_start;
            }
        } else {
            out.push_str(&input[cursor..]);
            break;
        }
    }
    out
}

fn redact_prefixed_token(
    input: &str,
    prefix: &str,
    min_total_len: usize,
    report: &mut RedactionReport,
) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let bytes = input.as_bytes();
    while cursor < bytes.len() {
        if let Some(rel) = input[cursor..].find(prefix) {
            let start = cursor + rel;
            let mut end = start + prefix.len();
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            if end - start >= min_total_len {
                out.push_str(&input[cursor..start]);
                out.push_str(REDACTED_TOKEN);
                report.tokens_redacted += 1;
                cursor = end;
            } else {
                out.push_str(&input[cursor..end]);
                cursor = end;
            }
        } else {
            out.push_str(&input[cursor..]);
            break;
        }
    }
    out
}

fn is_email_local_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn redact_emails(input: &str, report: &mut RedactionReport) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut local_start = i;
            while local_start > cursor && is_email_local_char(bytes[local_start - 1]) {
                local_start -= 1;
            }
            let mut domain_end = i + 1;
            while domain_end < bytes.len() && is_email_domain_char(bytes[domain_end]) {
                domain_end += 1;
            }
            while domain_end > i + 1 && bytes[domain_end - 1] == b'.' {
                domain_end -= 1;
            }
            let local = &input[local_start..i];
            let domain = &input[i + 1..domain_end];
            let valid_domain = domain.contains('.')
                && domain.rsplit('.').next().is_some_and(|tld| {
                    tld.len() >= 2 && tld.bytes().all(|c| c.is_ascii_alphabetic())
                });
            if !local.is_empty() && valid_domain {
                out.push_str(&input[cursor..local_start]);
                out.push_str(REDACTED_EMAIL);
                report.emails_redacted += 1;
                cursor = domain_end;
                i = domain_end;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_ipv4_addresses(input: &str, report: &mut RedactionReport) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i].is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'.'))
        {
            let mut j = i;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            let candidate = &input[i..j];
            let parts: Vec<&str> = candidate.split('.').collect();
            let valid = parts.len() == 4
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.len() <= 3 && p.parse::<u8>().is_ok());
            let followed_by_word = j < bytes.len() && bytes[j].is_ascii_alphanumeric();
            if valid && !followed_by_word {
                out.push_str(&input[cursor..i]);
                out.push_str(REDACTED_IP);
                report.ips_redacted += 1;
                cursor = j;
                i = j;
                continue;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_ipv6_addresses(input: &str, report: &mut RedactionReport) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut i = 0;

    while i < bytes.len() {
        if (bytes[i].is_ascii_hexdigit() || bytes[i] == b':')
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            let mut j = i;
            let mut colons = 0usize;
            while j < bytes.len() && (bytes[j].is_ascii_hexdigit() || bytes[j] == b':') {
                if bytes[j] == b':' {
                    colons += 1;
                }
                j += 1;
            }
            let candidate = &input[i..j];
            let looks_ipv6 = colons >= 2
                && candidate.len() >= 6
                && (candidate.contains("::") || colons >= 5)
                && candidate.bytes().any(|b| b.is_ascii_hexdigit());
            if looks_ipv6 {
                out.push_str(&input[cursor..i]);
                out.push_str(REDACTED_IP);
                report.ips_redacted += 1;
                cursor = j;
                i = j;
                continue;
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_serial_numbers(input: &str, report: &mut RedactionReport) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j - i >= 10 {
                out.push_str(&input[cursor..i]);
                out.push_str(REDACTED_SERIAL);
                report.serials_redacted += 1;
                cursor = j;
                i = j;
                continue;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out.push_str(&input[cursor..]);
    out
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    for i in 0..=(h.len() - n.len()) {
        let mut matched = true;
        for j in 0..n.len() {
            if !h[i + j].eq_ignore_ascii_case(&n[j]) {
                matched = false;
                break;
            }
        }
        if matched && haystack.is_char_boundary(i) && haystack.is_char_boundary(i + n.len()) {
            return Some(i);
        }
    }
    None
}

fn replace_case_insensitive_ascii(
    haystack: &str,
    needle: &str,
    replacement: &str,
) -> (String, usize) {
    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0;
    let mut count = 0;
    while cursor < haystack.len() {
        if let Some(rel) = find_ascii_case_insensitive(&haystack[cursor..], needle) {
            let start = cursor + rel;
            out.push_str(&haystack[cursor..start]);
            out.push_str(replacement);
            count += 1;
            cursor = start + needle.len();
        } else {
            out.push_str(&haystack[cursor..]);
            break;
        }
    }
    (out, count)
}

fn replace_word_case_insensitive(
    haystack: &str,
    needle: &str,
    replacement: &str,
) -> (String, usize) {
    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0;
    let mut count = 0;
    let bytes = haystack.as_bytes();
    while cursor < haystack.len() {
        if let Some(rel) = find_ascii_case_insensitive(&haystack[cursor..], needle) {
            let start = cursor + rel;
            let end = start + needle.len();
            let left_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if left_ok && right_ok {
                out.push_str(&haystack[cursor..start]);
                out.push_str(replacement);
                count += 1;
                cursor = end;
            } else {
                out.push_str(&haystack[cursor..end]);
                cursor = end;
            }
        } else {
            out.push_str(&haystack[cursor..]);
            break;
        }
    }
    (out, count)
}

fn validate_no_forbidden_payloads(input: &DiagnosticsBundleInput) -> Result<(), DiagnosticsError> {
    for name in &input.extra_attachment_names {
        let lower = name.to_ascii_lowercase();
        if FORBIDDEN_MEDIA_EXTENSIONS
            .iter()
            .any(|ext| lower.ends_with(ext))
        {
            return Err(DiagnosticsError::ForbiddenPayloadDetected(name.clone()));
        }
    }
    Ok(())
}

struct SanitizedEntry {
    file_name: String,
    bytes: Vec<u8>,
    description: String,
    redaction_count: usize,
}

struct PreparedDiagnostics {
    entries: Vec<SanitizedEntry>,
    redaction_report: RedactionReport,
    logs_truncated: bool,
}

fn prepare_sanitized_entries(
    input: &DiagnosticsBundleInput,
) -> Result<PreparedDiagnostics, DiagnosticsError> {
    validate_no_forbidden_payloads(input)?;
    let redactor = PrivacyRedactor::new(input.redaction_config.clone());
    let mut total_report = RedactionReport::default();

    let mut env_report = RedactionReport::default();
    let env_whitelist = redactor.filter_env(&input.raw_env_vars, &mut env_report);
    total_report.merge_from(&env_report);

    let mut recovery_report = RedactionReport::default();
    let recovery_sanitized = RecoveryAuditSnapshot {
        status: redactor.redact_text(&input.recovery_audit.status, &mut recovery_report),
        read_only: input.recovery_audit.read_only,
        project_path: input
            .recovery_audit
            .project_path
            .as_deref()
            .map(|p| redactor.redact_project_path(p, &mut recovery_report)),
        autosave_dir: input
            .recovery_audit
            .autosave_dir
            .as_deref()
            .map(|p| redactor.redact_text(p, &mut recovery_report)),
        valid_slots: input.recovery_audit.valid_slots,
        corrupt_slots: input.recovery_audit.corrupt_slots,
        recovery_ready: input.recovery_audit.recovery_ready,
        recommendations: input
            .recovery_audit
            .recommendations
            .iter()
            .map(|r| redactor.redact_text(r, &mut recovery_report))
            .collect(),
    };
    total_report.merge_from(&recovery_report);
    let recovery_bytes = serde_json::to_vec_pretty(&recovery_sanitized)
        .map_err(|_| DiagnosticsError::SerializationFailed)?;

    let mut prefs_report = RedactionReport::default();
    let prefs_sanitized = HardwarePrefsSnapshot {
        theme: redactor.redact_text(&input.hardware_prefs.theme, &mut prefs_report),
        locale: redactor.redact_text(&input.hardware_prefs.locale, &mut prefs_report),
        preferred_sample_rate_hz: input.hardware_prefs.preferred_sample_rate_hz,
        preferred_buffer_frames: input.hardware_prefs.preferred_buffer_frames,
        auto_fallback_safe_audio: input.hardware_prefs.auto_fallback_safe_audio,
    };
    total_report.merge_from(&prefs_report);
    let prefs_bytes = serde_json::to_vec_pretty(&prefs_sanitized)
        .map_err(|_| DiagnosticsError::SerializationFailed)?;

    let mut log_report = RedactionReport::default();
    let mut logs_truncated = input.recent_logs.len() > MAX_RECENT_LOG_LINES;
    let start_idx = input.recent_logs.len().saturating_sub(MAX_RECENT_LOG_LINES);
    let mut sanitized_lines: Vec<String> = input.recent_logs[start_idx..]
        .iter()
        .map(|line| redactor.redact_text(line, &mut log_report))
        .collect();
    total_report.merge_from(&log_report);

    let mut audio_report = RedactionReport::default();
    let audio_summary = AudioDiagnosticsSummary {
        backend_kind: redactor.redact_text(&input.audio_summary.backend_kind, &mut audio_report),
        sample_rate_hz: input.audio_summary.sample_rate_hz,
        buffer_frames: input.audio_summary.buffer_frames,
        round_trip_latency_ms: input.audio_summary.round_trip_latency_ms,
        xrun_count: input.audio_summary.xrun_count,
    };
    total_report.merge_from(&audio_report);

    let mut logs_text = sanitized_lines.join("\n");
    let manifest_initial = DiagnosticsManifest {
        schema_version: 1,
        offline_only: true,
        zero_telemetry: true,
        app_version: input.app_version.clone(),
        channel: input.channel,
        os_family: input.os_family.clone(),
        arch: input.arch.clone(),
        locale: input.locale.clone(),
        theme: input.theme.clone(),
        window_logical_size: input.window_logical_size,
        audio_summary: audio_summary.clone(),
        crash_loop_count: input.crash_loop_count,
        env_whitelist: env_whitelist.clone(),
        log_lines_included: sanitized_lines.len(),
        logs_truncated,
        redaction_stats: total_report.clone(),
    };
    let manifest_bytes_initial = serde_json::to_vec_pretty(&manifest_initial)
        .map_err(|_| DiagnosticsError::SerializationFailed)?;

    let non_log_budget =
        manifest_bytes_initial.len() + recovery_bytes.len() + prefs_bytes.len() + 4096;
    let max_log_bytes = MAX_DIAGNOSTICS_BUNDLE_BYTES.saturating_sub(non_log_budget);

    if logs_text.len() > max_log_bytes {
        logs_truncated = true;
        let marker = "[日志已按 2 MiB 上限自动截断，仅保留最新脱敏尾部]\n";
        let allowed_body = max_log_bytes.saturating_sub(marker.len());
        let mut kept = Vec::new();
        let mut used = 0usize;
        for line in sanitized_lines.iter().rev() {
            let need = line.len() + 1;
            if used + need <= allowed_body {
                kept.push(line.as_str());
                used += need;
            } else if kept.is_empty() && allowed_body > 0 {
                let mut slice_end = allowed_body.min(line.len());
                while slice_end > 0 && !line.is_char_boundary(slice_end) {
                    slice_end -= 1;
                }
                kept.push(&line[..slice_end]);
                break;
            } else {
                break;
            }
        }
        kept.reverse();
        sanitized_lines = kept.into_iter().map(str::to_string).collect();
        logs_text = format!("{marker}{}", sanitized_lines.join("\n"));
    }

    let manifest_final = DiagnosticsManifest {
        schema_version: 1,
        offline_only: true,
        zero_telemetry: true,
        app_version: input.app_version.clone(),
        channel: input.channel,
        os_family: input.os_family.clone(),
        arch: input.arch.clone(),
        locale: input.locale.clone(),
        theme: input.theme.clone(),
        window_logical_size: input.window_logical_size,
        audio_summary,
        crash_loop_count: input.crash_loop_count,
        env_whitelist,
        log_lines_included: sanitized_lines.len(),
        logs_truncated,
        redaction_stats: total_report.clone(),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_final)
        .map_err(|_| DiagnosticsError::SerializationFailed)?;

    let entries = vec![
        SanitizedEntry {
            file_name: FILE_MANIFEST.to_string(),
            bytes: manifest_bytes,
            description: COPY_RH_ENTRY_MANIFEST.to_string(),
            redaction_count: env_report.total_redactions() + audio_report.total_redactions(),
        },
        SanitizedEntry {
            file_name: FILE_RECOVERY.to_string(),
            bytes: recovery_bytes,
            description: COPY_RH_ENTRY_RECOVERY.to_string(),
            redaction_count: recovery_report.total_redactions(),
        },
        SanitizedEntry {
            file_name: FILE_LOGS.to_string(),
            bytes: logs_text.into_bytes(),
            description: COPY_RH_ENTRY_LOGS.to_string(),
            redaction_count: log_report.total_redactions(),
        },
        SanitizedEntry {
            file_name: FILE_PREFS.to_string(),
            bytes: prefs_bytes,
            description: COPY_RH_ENTRY_PREFS.to_string(),
            redaction_count: prefs_report.total_redactions(),
        },
    ];

    Ok(PreparedDiagnostics {
        entries,
        redaction_report: total_report,
        logs_truncated,
    })
}

pub fn build_diagnostics_preview(
    input: &DiagnosticsBundleInput,
) -> Result<Vec<DiagnosticsPreviewEntry>, DiagnosticsError> {
    let prepared = prepare_sanitized_entries(input)?;
    let preview = prepared
        .entries
        .into_iter()
        .map(|entry| {
            let text = String::from_utf8_lossy(&entry.bytes);
            let excerpt: String = text.lines().take(3).collect::<Vec<_>>().join(" · ");
            let preview_excerpt = truncate_chars(&excerpt, 96);
            DiagnosticsPreviewEntry {
                file_name: entry.file_name,
                description: entry.description,
                estimated_bytes: entry.bytes.len(),
                preview_excerpt,
                redaction_count: entry.redaction_count,
            }
        })
        .collect();
    Ok(preview)
}

pub fn build_diagnostics_bundle(
    input: &DiagnosticsBundleInput,
    timestamp_utc: &str,
) -> Result<DiagnosticsBundle, DiagnosticsError> {
    let prepared = prepare_sanitized_entries(input)?;
    let zip_entries: Vec<(&str, &[u8])> = prepared
        .entries
        .iter()
        .map(|entry| (entry.file_name.as_str(), entry.bytes.as_slice()))
        .collect();
    let zip_bytes = encode_stored_zip(&zip_entries);
    if zip_bytes.len() > MAX_DIAGNOSTICS_BUNDLE_BYTES {
        return Err(DiagnosticsError::BundleSizeExceeded {
            actual_bytes: zip_bytes.len(),
            max_bytes: MAX_DIAGNOSTICS_BUNDLE_BYTES,
        });
    }
    let entry_names = prepared
        .entries
        .into_iter()
        .map(|entry| entry.file_name)
        .collect();
    Ok(DiagnosticsBundle {
        file_name: default_bundle_filename(&input.app_version, timestamp_utc),
        zip_bytes,
        entry_names,
        redaction_report: prepared.redaction_report,
        logs_truncated: prepared.logs_truncated,
    })
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn encode_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central_directory = Vec::new();

    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let name_len = name_bytes.len() as u16;

        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central_directory.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central_directory.extend_from_slice(&20u16.to_le_bytes());
        central_directory.extend_from_slice(&20u16.to_le_bytes());
        central_directory.extend_from_slice(&0x0800u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&crc.to_le_bytes());
        central_directory.extend_from_slice(&size.to_le_bytes());
        central_directory.extend_from_slice(&size.to_le_bytes());
        central_directory.extend_from_slice(&name_len.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes());
        central_directory.extend_from_slice(&0u32.to_le_bytes());
        central_directory.extend_from_slice(&offset.to_le_bytes());
        central_directory.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central_directory.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central_directory);

    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    out
}
