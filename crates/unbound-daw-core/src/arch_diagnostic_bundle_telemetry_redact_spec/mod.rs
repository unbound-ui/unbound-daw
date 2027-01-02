use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticBundleError {
    InvalidConfig {
        field: String,
        reason: String,
    },
    DuplicateSegment {
        segment: SegmentKind,
    },
    DuplicateRuleId {
        rule_id: String,
    },
    InvalidRule {
        rule_id: String,
        reason: String,
    },
    EmptyInput,
    ResidualSensitiveLeak {
        segment: SegmentKind,
        line_index: usize,
        category: SensitiveCategory,
    },
    BudgetExceeded {
        required_bytes: usize,
        available_bytes: usize,
    },
    MissingMandatorySegment {
        segment: SegmentKind,
    },
    IntegrityMismatch {
        target: String,
        expected: String,
        actual: String,
    },
    ManifestDecodeFailed {
        line_number: usize,
        reason: String,
    },
}

impl fmt::Display for DiagnosticBundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置字段「{}」无效：{}", field, reason)
            }
            Self::DuplicateSegment { segment } => {
                write!(f, "存在重复的日志分段：{}", segment.display_name())
            }
            Self::DuplicateRuleId { rule_id } => {
                write!(f, "存在重复的脱敏规则标识：{}", rule_id)
            }
            Self::InvalidRule { rule_id, reason } => {
                write!(f, "脱敏规则「{}」配置无效：{}", rule_id, reason)
            }
            Self::EmptyInput => write!(f, "诊断包原始分段输入为空，无法构建诊断包"),
            Self::ResidualSensitiveLeak {
                segment,
                line_index,
                category,
            } => write!(
                f,
                "二次脱敏复核拦截到残留敏感信息：分段「{}」第 {} 行疑似包含{}",
                segment.display_name(),
                line_index + 1,
                category.display_name()
            ),
            Self::BudgetExceeded {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "诊断包字节预算不足：最低必需内容需要 {} 字节，但可用预算仅 {} 字节",
                required_bytes, available_bytes
            ),
            Self::MissingMandatorySegment { segment } => {
                write!(f, "缺少必需的诊断分段：{}", segment.display_name())
            }
            Self::IntegrityMismatch {
                target,
                expected,
                actual,
            } => write!(
                f,
                "诊断包完整性校验失败（{}）：期望 {}，实际 {}",
                target, expected, actual
            ),
            Self::ManifestDecodeFailed {
                line_number,
                reason,
            } => write!(f, "诊断清单第 {} 行解析失败：{}", line_number, reason),
        }
    }
}

impl Error for DiagnosticBundleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SegmentKind {
    CrashDump,
    AudioEngineLog,
    PluginHostLog,
    ProjectMetadata,
    SystemHardware,
    TelemetryMetrics,
    UserActionTrace,
}

impl SegmentKind {
    pub fn all() -> Vec<Self> {
        vec![
            Self::CrashDump,
            Self::AudioEngineLog,
            Self::PluginHostLog,
            Self::ProjectMetadata,
            Self::SystemHardware,
            Self::TelemetryMetrics,
            Self::UserActionTrace,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::CrashDump => "crash_dump",
            Self::AudioEngineLog => "audio_engine_log",
            Self::PluginHostLog => "plugin_host_log",
            Self::ProjectMetadata => "project_metadata",
            Self::SystemHardware => "system_hardware",
            Self::TelemetryMetrics => "telemetry_metrics",
            Self::UserActionTrace => "user_action_trace",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "crash_dump" => Some(Self::CrashDump),
            "audio_engine_log" => Some(Self::AudioEngineLog),
            "plugin_host_log" => Some(Self::PluginHostLog),
            "project_metadata" => Some(Self::ProjectMetadata),
            "system_hardware" => Some(Self::SystemHardware),
            "telemetry_metrics" => Some(Self::TelemetryMetrics),
            "user_action_trace" => Some(Self::UserActionTrace),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::CrashDump => "崩溃堆栈与信号转储",
            Self::AudioEngineLog => "音频引擎运行日志",
            Self::PluginHostLog => "插件宿主沙箱日志",
            Self::ProjectMetadata => "工程结构摘要",
            Self::SystemHardware => "系统与音频驱动概况",
            Self::TelemetryMetrics => "性能遥测指标",
            Self::UserActionTrace => "崩溃前操作轨迹",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::CrashDump => "01_crash_dump.log",
            Self::AudioEngineLog => "02_audio_engine.log",
            Self::PluginHostLog => "03_plugin_host.log",
            Self::ProjectMetadata => "04_project_meta.txt",
            Self::SystemHardware => "05_system_hw.txt",
            Self::TelemetryMetrics => "06_telemetry.txt",
            Self::UserActionTrace => "07_user_actions.log",
        }
    }

    pub fn default_priority(self) -> u8 {
        match self {
            Self::CrashDump => 100,
            Self::AudioEngineLog => 90,
            Self::PluginHostLog => 85,
            Self::SystemHardware => 75,
            Self::ProjectMetadata => 65,
            Self::TelemetryMetrics => 50,
            Self::UserActionTrace => 40,
        }
    }

    pub fn is_mandatory_default(self) -> bool {
        matches!(self, Self::CrashDump | Self::SystemHardware)
    }

    pub fn default_truncation_mode(self) -> TruncationMode {
        match self {
            Self::CrashDump => TruncationMode::KeepHeadAndTail,
            Self::AudioEngineLog | Self::PluginHostLog | Self::UserActionTrace => {
                TruncationMode::KeepTail
            }
            Self::ProjectMetadata | Self::SystemHardware => TruncationMode::KeepHead,
            Self::TelemetryMetrics => TruncationMode::DropWholeSegment,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogSeverity {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl LogSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub severity: LogSeverity,
    pub subsystem: String,
    pub message: String,
    pub attributes: BTreeMap<String, String>,
}

impl LogRecord {
    pub fn new(
        sequence_id: u64,
        timestamp_ms: u64,
        severity: LogSeverity,
        subsystem: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            sequence_id,
            timestamp_ms,
            severity,
            subsystem: subsystem.into(),
            message: message.into(),
            attributes: BTreeMap::new(),
        }
    }

    pub fn with_attr(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawSegmentInput {
    pub kind: SegmentKind,
    pub source_label: String,
    pub records: Vec<LogRecord>,
    pub raw_lines: Vec<String>,
    pub collected_at_ms: u64,
    pub mandatory: bool,
    pub priority_override: Option<u8>,
}

impl RawSegmentInput {
    pub fn new(kind: SegmentKind, source_label: impl Into<String>, collected_at_ms: u64) -> Self {
        Self {
            kind,
            source_label: source_label.into(),
            records: Vec::new(),
            raw_lines: Vec::new(),
            collected_at_ms,
            mandatory: kind.is_mandatory_default(),
            priority_override: None,
        }
    }

    pub fn effective_priority(&self) -> u8 {
        self.priority_override
            .unwrap_or_else(|| self.kind.default_priority())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentCollectionPolicy {
    pub enabled_segments: BTreeSet<SegmentKind>,
    pub min_severity: LogSeverity,
    pub max_lines_per_segment: usize,
    pub max_attr_value_bytes: usize,
    pub keep_tail_records_on_limit: bool,
    pub priority_overrides: BTreeMap<SegmentKind, u8>,
    pub mandatory_segments: BTreeSet<SegmentKind>,
}

impl SegmentCollectionPolicy {
    pub fn standard() -> Self {
        let enabled_segments = SegmentKind::all().into_iter().collect();
        let mut mandatory_segments = BTreeSet::new();
        mandatory_segments.insert(SegmentKind::CrashDump);
        mandatory_segments.insert(SegmentKind::SystemHardware);
        Self {
            enabled_segments,
            min_severity: LogSeverity::Info,
            max_lines_per_segment: 2048,
            max_attr_value_bytes: 256,
            keep_tail_records_on_limit: true,
            priority_overrides: BTreeMap::new(),
            mandatory_segments,
        }
    }

    pub fn validate(&self) -> Result<(), DiagnosticBundleError> {
        if self.enabled_segments.is_empty() {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("enabled_segments"),
                reason: String::from("至少需要启用一个诊断分段"),
            });
        }
        if self.max_lines_per_segment == 0 {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("max_lines_per_segment"),
                reason: String::from("单分段最大行数必须大于 0"),
            });
        }
        if self.max_attr_value_bytes < 16 {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("max_attr_value_bytes"),
                reason: String::from("属性字段最大字节数不得小于 16"),
            });
        }
        for seg in &self.mandatory_segments {
            if !self.enabled_segments.contains(seg) {
                return Err(DiagnosticBundleError::InvalidConfig {
                    field: String::from("mandatory_segments"),
                    reason: format!("必需分段「{}」未在启用分段集合中", seg.display_name()),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectedSegment {
    pub kind: SegmentKind,
    pub source_label: String,
    pub collected_at_ms: u64,
    pub mandatory: bool,
    pub priority: u8,
    pub filtered_out_records: usize,
    pub dropped_by_line_cap: usize,
    pub lines: Vec<String>,
}

pub fn collect_and_format_segments(
    inputs: &[RawSegmentInput],
    policy: &SegmentCollectionPolicy,
) -> Result<BTreeMap<SegmentKind, CollectedSegment>, DiagnosticBundleError> {
    policy.validate()?;
    if inputs.is_empty() {
        return Err(DiagnosticBundleError::EmptyInput);
    }

    let mut seen = BTreeSet::new();
    let mut collected = BTreeMap::new();

    for input in inputs {
        if !seen.insert(input.kind) {
            return Err(DiagnosticBundleError::DuplicateSegment {
                segment: input.kind,
            });
        }
        if !policy.enabled_segments.contains(&input.kind) {
            continue;
        }
        if input.source_label.trim().is_empty() {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("source_label"),
                reason: format!("分段「{}」的来源标签不能为空", input.kind.display_name()),
            });
        }

        let mut filtered_out_records = 0usize;
        let mut sorted_records: Vec<&LogRecord> = Vec::new();
        for rec in &input.records {
            if rec.severity < policy.min_severity {
                filtered_out_records += 1;
            } else {
                sorted_records.push(rec);
            }
        }
        sorted_records.sort_by_key(|r| (r.timestamp_ms, r.sequence_id));

        let mut lines = Vec::new();
        for rec in sorted_records {
            let mut line = format!(
                "[{}][#{}][{}][{}] {}",
                rec.timestamp_ms,
                rec.sequence_id,
                rec.severity.label(),
                sanitize_single_line(&rec.subsystem),
                sanitize_single_line(&rec.message)
            );
            if !rec.attributes.is_empty() {
                line.push_str(" |");
                for (k, v) in &rec.attributes {
                    let clean_k = sanitize_single_line(k);
                    let clean_v = truncate_utf8_with_ellipsis(
                        &sanitize_single_line(v),
                        policy.max_attr_value_bytes,
                    );
                    line.push(' ');
                    line.push_str(&clean_k);
                    line.push('=');
                    line.push_str(&clean_v);
                }
            }
            lines.push(line);
        }

        for raw_line in &input.raw_lines {
            lines.push(sanitize_single_line(raw_line));
        }

        let mut dropped_by_line_cap = 0usize;
        if lines.len() > policy.max_lines_per_segment {
            dropped_by_line_cap = lines.len() - policy.max_lines_per_segment;
            if policy.keep_tail_records_on_limit {
                lines = lines.split_off(dropped_by_line_cap);
            } else {
                lines.truncate(policy.max_lines_per_segment);
            }
        }

        let priority = policy
            .priority_overrides
            .get(&input.kind)
            .copied()
            .unwrap_or_else(|| input.effective_priority());
        let mandatory = input.mandatory || policy.mandatory_segments.contains(&input.kind);

        collected.insert(
            input.kind,
            CollectedSegment {
                kind: input.kind,
                source_label: input.source_label.clone(),
                collected_at_ms: input.collected_at_ms,
                mandatory,
                priority,
                filtered_out_records,
                dropped_by_line_cap,
                lines,
            },
        );
    }

    for req in &policy.mandatory_segments {
        if !collected.contains_key(req) {
            return Err(DiagnosticBundleError::MissingMandatorySegment { segment: *req });
        }
    }

    if collected.is_empty() {
        return Err(DiagnosticBundleError::EmptyInput);
    }

    Ok(collected)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SensitiveCategory {
    WindowsUserPath,
    PosixUserPath,
    LicenseKey,
    BearerToken,
    EmailAddress,
    Ipv4Address,
    HostMachineName,
    CustomPattern,
}

impl SensitiveCategory {
    pub fn code(self) -> &'static str {
        match self {
            Self::WindowsUserPath => "windows_user_path",
            Self::PosixUserPath => "posix_user_path",
            Self::LicenseKey => "license_key",
            Self::BearerToken => "bearer_token",
            Self::EmailAddress => "email_address",
            Self::Ipv4Address => "ipv4_address",
            Self::HostMachineName => "host_machine_name",
            Self::CustomPattern => "custom_pattern",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::WindowsUserPath => "Windows 用户目录路径",
            Self::PosixUserPath => "POSIX 用户目录路径",
            Self::LicenseKey => "软件授权码",
            Self::BearerToken => "密钥或访问令牌",
            Self::EmailAddress => "电子邮箱地址",
            Self::Ipv4Address => "IPv4 网络地址",
            Self::HostMachineName => "主机设备名称",
            Self::CustomPattern => "自定义敏感模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedactionAction {
    ReplaceWithTag,
    HashPseudonym,
    PartialMask {
        keep_prefix: usize,
        keep_suffix: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternKind {
    WindowsUserPath,
    PosixUserPath,
    LicenseKeySegments {
        min_groups: usize,
        group_len: usize,
    },
    KeyValueSecret {
        key_names: Vec<String>,
    },
    EmailAddress,
    Ipv4Address {
        allow_loopback: bool,
    },
    LiteralExact {
        needle: String,
        case_insensitive: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionRule {
    pub rule_id: String,
    pub category: SensitiveCategory,
    pub pattern: PatternKind,
    pub action: RedactionAction,
    pub replacement_tag: String,
    pub enabled: bool,
    pub priority: u8,
}

impl RedactionRule {
    pub fn validate(&self) -> Result<(), DiagnosticBundleError> {
        if self.rule_id.trim().is_empty() {
            return Err(DiagnosticBundleError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason: String::from("规则标识不能为空"),
            });
        }
        if self.replacement_tag.trim().is_empty() {
            return Err(DiagnosticBundleError::InvalidRule {
                rule_id: self.rule_id.clone(),
                reason: String::from("脱敏替换标签不能为空"),
            });
        }
        match &self.pattern {
            PatternKind::LicenseKeySegments {
                min_groups,
                group_len,
            } => {
                if *min_groups < 3 || *group_len < 4 {
                    return Err(DiagnosticBundleError::InvalidRule {
                        rule_id: self.rule_id.clone(),
                        reason: String::from("授权码分段规则至少需要 3 段且每段长度不少于 4"),
                    });
                }
            }
            PatternKind::KeyValueSecret { key_names } => {
                if key_names.is_empty() || key_names.iter().any(|k| k.trim().is_empty()) {
                    return Err(DiagnosticBundleError::InvalidRule {
                        rule_id: self.rule_id.clone(),
                        reason: String::from("键值敏感规则的键名列表不能为空且不得含空白项"),
                    });
                }
            }
            PatternKind::LiteralExact { needle, .. } => {
                if needle.is_empty() {
                    return Err(DiagnosticBundleError::InvalidRule {
                        rule_id: self.rule_id.clone(),
                        reason: String::from("字面量匹配规则的目标串不能为空"),
                    });
                }
            }
            PatternKind::WindowsUserPath
            | PatternKind::PosixUserPath
            | PatternKind::EmailAddress
            | PatternKind::Ipv4Address { .. } => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionEngineConfig {
    pub rules: Vec<RedactionRule>,
    pub pseudonym_salt: u64,
    pub strict_residual_scan: bool,
    pub max_audit_records: usize,
}

impl RedactionEngineConfig {
    pub fn standard(pseudonym_salt: u64) -> Self {
        Self {
            rules: vec![
                RedactionRule {
                    rule_id: String::from("builtin_win_user_path"),
                    category: SensitiveCategory::WindowsUserPath,
                    pattern: PatternKind::WindowsUserPath,
                    action: RedactionAction::HashPseudonym,
                    replacement_tag: String::from("<WIN_USER>"),
                    enabled: true,
                    priority: 100,
                },
                RedactionRule {
                    rule_id: String::from("builtin_posix_user_path"),
                    category: SensitiveCategory::PosixUserPath,
                    pattern: PatternKind::PosixUserPath,
                    action: RedactionAction::HashPseudonym,
                    replacement_tag: String::from("<POSIX_USER>"),
                    enabled: true,
                    priority: 98,
                },
                RedactionRule {
                    rule_id: String::from("builtin_kv_secret"),
                    category: SensitiveCategory::BearerToken,
                    pattern: PatternKind::KeyValueSecret {
                        key_names: vec![
                            String::from("token"),
                            String::from("api_key"),
                            String::from("apikey"),
                            String::from("secret"),
                            String::from("password"),
                            String::from("license"),
                            String::from("auth_code"),
                            String::from("authorization"),
                        ],
                    },
                    action: RedactionAction::ReplaceWithTag,
                    replacement_tag: String::from("[已脱敏:密钥]"),
                    enabled: true,
                    priority: 95,
                },
                RedactionRule {
                    rule_id: String::from("builtin_license_key"),
                    category: SensitiveCategory::LicenseKey,
                    pattern: PatternKind::LicenseKeySegments {
                        min_groups: 4,
                        group_len: 4,
                    },
                    action: RedactionAction::PartialMask {
                        keep_prefix: 4,
                        keep_suffix: 4,
                    },
                    replacement_tag: String::from("[已脱敏:授权码]"),
                    enabled: true,
                    priority: 90,
                },
                RedactionRule {
                    rule_id: String::from("builtin_email"),
                    category: SensitiveCategory::EmailAddress,
                    pattern: PatternKind::EmailAddress,
                    action: RedactionAction::HashPseudonym,
                    replacement_tag: String::from("<EMAIL>"),
                    enabled: true,
                    priority: 80,
                },
                RedactionRule {
                    rule_id: String::from("builtin_ipv4"),
                    category: SensitiveCategory::Ipv4Address,
                    pattern: PatternKind::Ipv4Address {
                        allow_loopback: true,
                    },
                    action: RedactionAction::ReplaceWithTag,
                    replacement_tag: String::from("[已脱敏:IP]"),
                    enabled: true,
                    priority: 70,
                },
            ],
            pseudonym_salt,
            strict_residual_scan: true,
            max_audit_records: 4096,
        }
    }

    pub fn validate(&self) -> Result<(), DiagnosticBundleError> {
        if self.rules.is_empty() {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("rules"),
                reason: String::from("脱敏规则列表不能为空"),
            });
        }
        if self.max_audit_records == 0 {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("max_audit_records"),
                reason: String::from("脱敏审计最大记录数必须大于 0"),
            });
        }
        let mut ids = BTreeSet::new();
        for rule in &self.rules {
            if !ids.insert(rule.rule_id.clone()) {
                return Err(DiagnosticBundleError::DuplicateRuleId {
                    rule_id: rule.rule_id.clone(),
                });
            }
            rule.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionMatchRecord {
    pub segment: SegmentKind,
    pub line_index: usize,
    pub rule_id: String,
    pub category: SensitiveCategory,
    pub action: RedactionAction,
    pub original_byte_len: usize,
    pub redacted_byte_len: usize,
    pub replacement_preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionAuditSummary {
    pub total_redactions: usize,
    pub by_category: BTreeMap<SensitiveCategory, usize>,
    pub by_rule: BTreeMap<String, usize>,
    pub by_segment: BTreeMap<SegmentKind, usize>,
    pub residual_scan_passed: bool,
    pub residual_warnings: Vec<String>,
    pub records_truncated: bool,
    pub records: Vec<RedactionMatchRecord>,
}

#[derive(Debug, Clone)]
pub struct RedactionEngine {
    config: RedactionEngineConfig,
    ordered_rules: Vec<RedactionRule>,
}

impl RedactionEngine {
    pub fn new(config: RedactionEngineConfig) -> Result<Self, DiagnosticBundleError> {
        config.validate()?;
        let mut ordered_rules: Vec<RedactionRule> =
            config.rules.iter().filter(|r| r.enabled).cloned().collect();
        ordered_rules.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });
        Ok(Self {
            config,
            ordered_rules,
        })
    }

    pub fn redact_line(
        &self,
        segment: SegmentKind,
        line_index: usize,
        input: &str,
    ) -> (String, Vec<RedactionMatchRecord>) {
        let mut current = input.to_string();
        let mut matches = Vec::new();
        for rule in &self.ordered_rules {
            let (next, mut rule_matches) =
                self.apply_single_rule(segment, line_index, &current, rule);
            current = next;
            matches.append(&mut rule_matches);
        }
        (current, matches)
    }

    pub fn redact_segments(
        &self,
        collected: &BTreeMap<SegmentKind, CollectedSegment>,
    ) -> Result<
        (
            BTreeMap<SegmentKind, CollectedSegment>,
            RedactionAuditSummary,
        ),
        DiagnosticBundleError,
    > {
        let mut output_segments = BTreeMap::new();
        let mut by_category: BTreeMap<SensitiveCategory, usize> = BTreeMap::new();
        let mut by_rule: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_segment: BTreeMap<SegmentKind, usize> = BTreeMap::new();
        let mut records = Vec::new();
        let mut records_truncated = false;
        let mut total_redactions = 0usize;

        for (kind, seg) in collected {
            let mut new_lines = Vec::with_capacity(seg.lines.len());
            for (idx, line) in seg.lines.iter().enumerate() {
                let (redacted, line_matches) = self.redact_line(*kind, idx, line);
                for m in line_matches {
                    total_redactions += 1;
                    *by_category.entry(m.category).or_insert(0) += 1;
                    *by_rule.entry(m.rule_id.clone()).or_insert(0) += 1;
                    *by_segment.entry(m.segment).or_insert(0) += 1;
                    if records.len() < self.config.max_audit_records {
                        records.push(m);
                    } else {
                        records_truncated = true;
                    }
                }
                new_lines.push(redacted);
            }
            let mut cloned = seg.clone();
            cloned.lines = new_lines;
            output_segments.insert(*kind, cloned);
        }

        let mut residual_warnings = Vec::new();
        for (kind, seg) in &output_segments {
            for (idx, line) in seg.lines.iter().enumerate() {
                if let Some(cat) = detect_residual_leak(line) {
                    if self.config.strict_residual_scan {
                        return Err(DiagnosticBundleError::ResidualSensitiveLeak {
                            segment: *kind,
                            line_index: idx,
                            category: cat,
                        });
                    }
                    residual_warnings.push(format!(
                        "分段「{}」第 {} 行检测到疑似残留{}",
                        kind.display_name(),
                        idx + 1,
                        cat.display_name()
                    ));
                }
            }
        }

        let summary = RedactionAuditSummary {
            total_redactions,
            by_category,
            by_rule,
            by_segment,
            residual_scan_passed: residual_warnings.is_empty(),
            residual_warnings,
            records_truncated,
            records,
        };
        Ok((output_segments, summary))
    }

    fn apply_single_rule(
        &self,
        segment: SegmentKind,
        line_index: usize,
        text: &str,
        rule: &RedactionRule,
    ) -> (String, Vec<RedactionMatchRecord>) {
        let spans = find_pattern_spans(text, &rule.pattern);
        if spans.is_empty() {
            return (text.to_string(), Vec::new());
        }

        let mut result = String::with_capacity(text.len());
        let mut cursor = 0usize;
        let mut records = Vec::new();

        for (start, end) in spans {
            if start < cursor || end > text.len() || start >= end {
                continue;
            }
            result.push_str(&text[cursor..start]);
            let original = &text[start..end];
            let replacement = self.format_replacement(original, rule);
            result.push_str(&replacement);
            records.push(RedactionMatchRecord {
                segment,
                line_index,
                rule_id: rule.rule_id.clone(),
                category: rule.category,
                action: rule.action,
                original_byte_len: original.len(),
                redacted_byte_len: replacement.len(),
                replacement_preview: replacement,
            });
            cursor = end;
        }
        result.push_str(&text[cursor..]);
        (result, records)
    }

    fn format_replacement(&self, original: &str, rule: &RedactionRule) -> String {
        match rule.action {
            RedactionAction::ReplaceWithTag => rule.replacement_tag.clone(),
            RedactionAction::HashPseudonym => {
                let digest = fnv1a_64_salted(original.as_bytes(), self.config.pseudonym_salt);
                let short_hex = format!("{:08x}", (digest & 0xffff_ffff) as u32);
                format!("{}:{}", rule.replacement_tag, short_hex)
            }
            RedactionAction::PartialMask {
                keep_prefix,
                keep_suffix,
            } => {
                let chars: Vec<char> = original.chars().collect();
                if chars.len() <= keep_prefix.saturating_add(keep_suffix) + 2 {
                    rule.replacement_tag.clone()
                } else {
                    let prefix: String = chars[..keep_prefix].iter().collect();
                    let suffix: String = chars[chars.len() - keep_suffix..].iter().collect();
                    format!("{}****{}", prefix, suffix)
                }
            }
        }
    }
}

fn find_pattern_spans(text: &str, pattern: &PatternKind) -> Vec<(usize, usize)> {
    match pattern {
        PatternKind::WindowsUserPath => find_windows_user_spans(text),
        PatternKind::PosixUserPath => find_posix_user_spans(text),
        PatternKind::LicenseKeySegments {
            min_groups,
            group_len,
        } => find_license_key_spans(text, *min_groups, *group_len),
        PatternKind::KeyValueSecret { key_names } => find_key_value_secret_spans(text, key_names),
        PatternKind::EmailAddress => find_email_spans(text),
        PatternKind::Ipv4Address { allow_loopback } => find_ipv4_spans(text, *allow_loopback),
        PatternKind::LiteralExact {
            needle,
            case_insensitive,
        } => find_literal_spans(text, needle, *case_insensitive),
    }
}

fn find_windows_user_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i + 9 < bytes.len() {
        if bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
        {
            let sep = bytes[i + 2];
            let rest = &text[i + 3..];
            let lower_prefix: String = rest
                .chars()
                .take(6)
                .collect::<String>()
                .to_ascii_lowercase();
            let target = if sep == b'\\' { "users\\" } else { "users/" };
            if lower_prefix == target {
                let user_start = i + 3 + 6;
                let user_end = scan_path_segment_end(bytes, user_start);
                if user_end > user_start {
                    let seg_slice = &text[user_start..user_end];
                    if !seg_slice.starts_with('<') && !seg_slice.starts_with('[') {
                        spans.push((user_start, user_end));
                        i = user_end;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    spans
}

fn find_posix_user_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let prefixes: [&[u8]; 2] = [b"/Users/", b"/home/"];
    let mut i = 0usize;
    while i < bytes.len() {
        let mut matched = false;
        for prefix in prefixes {
            if i + prefix.len() < bytes.len()
                && &bytes[i..i + prefix.len()] == prefix
                && (i == 0 || is_path_boundary(bytes[i - 1]))
            {
                let user_start = i + prefix.len();
                let user_end = scan_path_segment_end(bytes, user_start);
                if user_end > user_start {
                    let seg_slice = &text[user_start..user_end];
                    if !seg_slice.starts_with('<') && !seg_slice.starts_with('[') {
                        spans.push((user_start, user_end));
                        i = user_end;
                        matched = true;
                        break;
                    }
                }
            }
        }
        if !matched {
            i += 1;
        }
    }
    spans
}

fn scan_path_segment_end(bytes: &[u8], start: usize) -> usize {
    let mut j = start;
    while j < bytes.len() {
        let b = bytes[j];
        if b == b'\\'
            || b == b'/'
            || b.is_ascii_whitespace()
            || b == b'"'
            || b == b'\''
            || b == b','
            || b == b';'
            || b == b')'
            || b == b']'
            || b == b'|'
        {
            break;
        }
        j += 1;
    }
    j
}

fn is_path_boundary(b: u8) -> bool {
    b.is_ascii_whitespace()
        || b == b'='
        || b == b':'
        || b == b'"'
        || b == b'\''
        || b == b'('
        || b == b'['
        || b == b','
        || b == b';'
        || b == b'|'
}

fn find_license_key_spans(text: &str, min_groups: usize, group_len: usize) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-') {
            i += 1;
            continue;
        }
        let mut cursor = i;
        let mut groups = 0usize;
        let mut has_digit = false;
        let mut has_alpha = false;
        while cursor + group_len <= bytes.len() {
            let chunk = &bytes[cursor..cursor + group_len];
            if !chunk
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            {
                break;
            }
            for b in chunk {
                if b.is_ascii_digit() {
                    has_digit = true;
                }
                if b.is_ascii_uppercase() {
                    has_alpha = true;
                }
            }
            groups += 1;
            cursor += group_len;
            if cursor < bytes.len() && bytes[cursor] == b'-' {
                cursor += 1;
            } else {
                break;
            }
        }
        if groups >= min_groups && has_digit && has_alpha {
            let end = if cursor > i && bytes[cursor - 1] == b'-' {
                cursor - 1
            } else {
                cursor
            };
            if end == bytes.len() || !bytes[end].is_ascii_alphanumeric() {
                spans.push((i, end));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    spans
}

fn find_key_value_secret_spans(text: &str, key_names: &[String]) -> Vec<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let orig_bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;

    while i < lower_bytes.len() {
        let mut matched_end: Option<usize> = None;
        for key in key_names {
            let key_lower = key.to_ascii_lowercase();
            let kb = key_lower.as_bytes();
            if i + kb.len() < lower_bytes.len()
                && &lower_bytes[i..i + kb.len()] == kb
                && (i == 0
                    || !lower_bytes[i - 1].is_ascii_alphanumeric() && lower_bytes[i - 1] != b'_')
            {
                let mut sep_pos = i + kb.len();
                while sep_pos < lower_bytes.len() && lower_bytes[sep_pos] == b' ' {
                    sep_pos += 1;
                }
                if sep_pos < lower_bytes.len()
                    && (lower_bytes[sep_pos] == b'=' || lower_bytes[sep_pos] == b':')
                {
                    let mut val_start = sep_pos + 1;
                    while val_start < orig_bytes.len() && orig_bytes[val_start] == b' ' {
                        val_start += 1;
                    }
                    if val_start < orig_bytes.len()
                        && (orig_bytes[val_start] == b'"' || orig_bytes[val_start] == b'\'')
                    {
                        val_start += 1;
                    }
                    let mut val_end = val_start;
                    while val_end < orig_bytes.len() {
                        let b = orig_bytes[val_end];
                        if b.is_ascii_whitespace()
                            || b == b','
                            || b == b';'
                            || b == b'"'
                            || b == b'\''
                            || b == b'|'
                            || b == b')'
                        {
                            break;
                        }
                        val_end += 1;
                    }
                    if val_end > val_start {
                        let val_str = &text[val_start..val_end];
                        if !val_str.starts_with('[') && !val_str.starts_with('<') {
                            spans.push((val_start, val_end));
                            matched_end = Some(val_end);
                            break;
                        }
                    }
                }
            }
        }
        if let Some(next_i) = matched_end {
            i = next_i;
        } else {
            i += 1;
        }
    }
    spans
}

fn find_email_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'@' && i > 0 && i + 3 < bytes.len() {
            let mut start = i;
            while start > 0 && is_email_local_byte(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < bytes.len() && is_email_domain_byte(bytes[end]) {
                end += 1;
            }
            let local_len = i - start;
            let domain = &text[i + 1..end];
            if local_len >= 1
                && domain.len() >= 3
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
            {
                spans.push((start, end));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    spans
}

fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-' || b == b'+'
}

fn is_email_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'-'
}

fn find_ipv4_spans(text: &str, allow_loopback: bool) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit()
            && (i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'.'))
        {
            let mut end = i;
            while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
                end += 1;
            }
            let cand = &text[i..end];
            if is_valid_ipv4(cand) {
                let is_loopback = cand == "127.0.0.1";
                if !(allow_loopback && is_loopback) {
                    spans.push((i, end));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    spans
}

fn is_valid_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    for p in parts {
        if p.is_empty() || p.len() > 3 || (p.len() > 1 && p.starts_with('0')) {
            return false;
        }
        if p.parse::<u8>().is_err() {
            return false;
        }
    }
    true
}

fn find_literal_spans(text: &str, needle: &str, case_insensitive: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    if !case_insensitive {
        let mut offset = 0usize;
        while let Some(pos) = text[offset..].find(needle) {
            let start = offset + pos;
            let end = start + needle.len();
            spans.push((start, end));
            offset = end;
        }
    } else if text.is_ascii() && needle.is_ascii() {
        let hay = text.to_ascii_lowercase();
        let ndl = needle.to_ascii_lowercase();
        let mut offset = 0usize;
        while let Some(pos) = hay[offset..].find(&ndl) {
            let start = offset + pos;
            let end = start + ndl.len();
            spans.push((start, end));
            offset = end;
        }
    } else {
        let mut offset = 0usize;
        while let Some(pos) = text[offset..].find(needle) {
            let start = offset + pos;
            let end = start + needle.len();
            spans.push((start, end));
            offset = end;
        }
    }
    spans
}

fn detect_residual_leak(line: &str) -> Option<SensitiveCategory> {
    if !find_windows_user_spans(line).is_empty() {
        return Some(SensitiveCategory::WindowsUserPath);
    }
    if !find_posix_user_spans(line).is_empty() {
        return Some(SensitiveCategory::PosixUserPath);
    }
    if !find_license_key_spans(line, 4, 4).is_empty() {
        return Some(SensitiveCategory::LicenseKey);
    }
    if !find_email_spans(line).is_empty() {
        return Some(SensitiveCategory::EmailAddress);
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruncationMode {
    KeepHead,
    KeepTail,
    KeepHeadAndTail,
    DropWholeSegment,
}

impl TruncationMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::KeepHead => "保留头部",
            Self::KeepTail => "保留尾部",
            Self::KeepHeadAndTail => "保留首尾",
            Self::DropWholeSegment => "整段舍弃",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SegmentTrimStatus {
    Untrimmed,
    Truncated,
    DroppedForBudget,
}

impl SegmentTrimStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Untrimmed => "untrimmed",
            Self::Truncated => "truncated",
            Self::DroppedForBudget => "dropped_for_budget",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "untrimmed" => Some(Self::Untrimmed),
            "truncated" => Some(Self::Truncated),
            "dropped_for_budget" => Some(Self::DroppedForBudget),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Untrimmed => "完整保留",
            Self::Truncated => "按配额截断",
            Self::DroppedForBudget => "因预算不足舍弃",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaBudgetConfig {
    pub total_max_bytes: usize,
    pub manifest_reserve_bytes: usize,
    pub per_segment_max_bytes: BTreeMap<SegmentKind, usize>,
    pub per_segment_min_bytes: BTreeMap<SegmentKind, usize>,
    pub segment_truncation_modes: BTreeMap<SegmentKind, TruncationMode>,
    pub allow_drop_optional_segments: bool,
}

impl QuotaBudgetConfig {
    pub fn standard(total_max_bytes: usize) -> Self {
        let manifest_reserve_bytes = (total_max_bytes / 10).clamp(256, 8192);
        let mut per_segment_max_bytes = BTreeMap::new();
        let mut per_segment_min_bytes = BTreeMap::new();
        let mut segment_truncation_modes = BTreeMap::new();
        for kind in SegmentKind::all() {
            segment_truncation_modes.insert(kind, kind.default_truncation_mode());
        }
        per_segment_max_bytes.insert(SegmentKind::CrashDump, total_max_bytes / 2);
        per_segment_max_bytes.insert(SegmentKind::AudioEngineLog, total_max_bytes / 3);
        per_segment_max_bytes.insert(SegmentKind::PluginHostLog, total_max_bytes / 3);
        per_segment_max_bytes.insert(SegmentKind::SystemHardware, total_max_bytes / 4);
        per_segment_max_bytes.insert(SegmentKind::ProjectMetadata, total_max_bytes / 4);
        per_segment_max_bytes.insert(SegmentKind::TelemetryMetrics, total_max_bytes / 5);
        per_segment_max_bytes.insert(SegmentKind::UserActionTrace, total_max_bytes / 5);

        per_segment_min_bytes.insert(SegmentKind::CrashDump, 128);
        per_segment_min_bytes.insert(SegmentKind::SystemHardware, 64);

        Self {
            total_max_bytes,
            manifest_reserve_bytes,
            per_segment_max_bytes,
            per_segment_min_bytes,
            segment_truncation_modes,
            allow_drop_optional_segments: true,
        }
    }

    pub fn available_content_bytes(&self) -> usize {
        self.total_max_bytes
            .saturating_sub(self.manifest_reserve_bytes)
    }

    pub fn validate(&self) -> Result<(), DiagnosticBundleError> {
        if self.total_max_bytes < 512 {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("total_max_bytes"),
                reason: String::from("诊断包总体积配额不得小于 512 字节"),
            });
        }
        if self.manifest_reserve_bytes >= self.total_max_bytes {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("manifest_reserve_bytes"),
                reason: String::from("清单预留字节数必须小于诊断包总体积配额"),
            });
        }
        for (kind, min_b) in &self.per_segment_min_bytes {
            if let Some(max_b) = self.per_segment_max_bytes.get(kind)
                && min_b > max_b
            {
                return Err(DiagnosticBundleError::InvalidConfig {
                    field: format!("per_segment_min_bytes.{}", kind.code()),
                    reason: format!(
                        "分段「{}」的最小保留字节数 {} 大于最大上限 {}",
                        kind.display_name(),
                        min_b,
                        max_b
                    ),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrimmedSegment {
    pub kind: SegmentKind,
    pub source_label: String,
    pub mandatory: bool,
    pub priority: u8,
    pub original_bytes: usize,
    pub final_bytes: usize,
    pub dropped_bytes: usize,
    pub original_line_count: usize,
    pub final_line_count: usize,
    pub status: SegmentTrimStatus,
    pub truncation_mode_used: TruncationMode,
    pub content: String,
    pub fnv1a64_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaAllocationReport {
    pub total_max_bytes: usize,
    pub manifest_reserve_bytes: usize,
    pub available_content_bytes: usize,
    pub original_total_bytes: usize,
    pub final_total_bytes: usize,
    pub saved_bytes: usize,
    pub utilization_per_mille: u16,
    pub segment_statuses: BTreeMap<SegmentKind, SegmentTrimStatus>,
}

pub fn apply_quota_budget(
    segments: &BTreeMap<SegmentKind, CollectedSegment>,
    quota: &QuotaBudgetConfig,
) -> Result<(BTreeMap<SegmentKind, TrimmedSegment>, QuotaAllocationReport), DiagnosticBundleError> {
    quota.validate()?;
    let available = quota.available_content_bytes();

    struct WorkingSeg {
        kind: SegmentKind,
        source_label: String,
        mandatory: bool,
        priority: u8,
        mode: TruncationMode,
        min_bytes: usize,
        original_content: String,
        original_line_count: usize,
        current_content: String,
        status: SegmentTrimStatus,
    }

    let mut working: BTreeMap<SegmentKind, WorkingSeg> = BTreeMap::new();
    let mut original_total_bytes = 0usize;

    for (kind, seg) in segments {
        let joined = seg.lines.join("\n");
        let orig_bytes = joined.len();
        original_total_bytes += orig_bytes;
        let mode = quota
            .segment_truncation_modes
            .get(kind)
            .copied()
            .unwrap_or_else(|| kind.default_truncation_mode());
        let min_bytes = quota
            .per_segment_min_bytes
            .get(kind)
            .copied()
            .unwrap_or(0)
            .min(orig_bytes);
        let max_bytes = quota
            .per_segment_max_bytes
            .get(kind)
            .copied()
            .unwrap_or(available);

        let (current_content, status) = if orig_bytes > max_bytes {
            let trimmed = truncate_content_to_budget(&joined, max_bytes, mode);
            let st = if trimmed.is_empty() && mode == TruncationMode::DropWholeSegment {
                SegmentTrimStatus::DroppedForBudget
            } else {
                SegmentTrimStatus::Truncated
            };
            (trimmed, st)
        } else {
            (joined.clone(), SegmentTrimStatus::Untrimmed)
        };

        working.insert(
            *kind,
            WorkingSeg {
                kind: *kind,
                source_label: seg.source_label.clone(),
                mandatory: seg.mandatory,
                priority: seg.priority,
                mode,
                min_bytes,
                original_content: joined,
                original_line_count: seg.lines.len(),
                current_content,
                status,
            },
        );
    }

    let mut total_current: usize = working.values().map(|w| w.current_content.len()).sum();

    if total_current > available {
        let mut optional_order: Vec<(u8, SegmentKind)> = working
            .values()
            .filter(|w| !w.mandatory)
            .map(|w| (w.priority, w.kind))
            .collect();
        optional_order.sort();

        for (_, kind) in &optional_order {
            if total_current <= available {
                break;
            }
            if let Some(w) = working.get_mut(kind) {
                let excess = total_current - available;
                let cur_len = w.current_content.len();
                let target_floor = if quota.allow_drop_optional_segments {
                    0
                } else {
                    w.min_bytes
                };
                if cur_len > target_floor {
                    let reducible = cur_len - target_floor;
                    let cut = excess.min(reducible);
                    let new_limit = cur_len - cut;
                    if new_limit == 0 && quota.allow_drop_optional_segments {
                        w.current_content.clear();
                        w.status = SegmentTrimStatus::DroppedForBudget;
                    } else {
                        w.current_content =
                            truncate_content_to_budget(&w.original_content, new_limit, w.mode);
                        w.status = if w.current_content.is_empty() {
                            SegmentTrimStatus::DroppedForBudget
                        } else {
                            SegmentTrimStatus::Truncated
                        };
                    }
                    total_current = total_current - cur_len + w.current_content.len();
                }
            }
        }
    }

    if total_current > available {
        let mut mandatory_order: Vec<(u8, SegmentKind)> = working
            .values()
            .filter(|w| w.mandatory)
            .map(|w| (w.priority, w.kind))
            .collect();
        mandatory_order.sort();

        for (_, kind) in &mandatory_order {
            if total_current <= available {
                break;
            }
            if let Some(w) = working.get_mut(kind) {
                let excess = total_current - available;
                let cur_len = w.current_content.len();
                if cur_len > w.min_bytes {
                    let reducible = cur_len - w.min_bytes;
                    let cut = excess.min(reducible);
                    let new_limit = cur_len - cut;
                    let safe_mode = if w.mode == TruncationMode::DropWholeSegment {
                        TruncationMode::KeepHead
                    } else {
                        w.mode
                    };
                    w.current_content =
                        truncate_content_to_budget(&w.original_content, new_limit, safe_mode);
                    w.status = SegmentTrimStatus::Truncated;
                    total_current = total_current - cur_len + w.current_content.len();
                }
            }
        }
    }

    if total_current > available {
        return Err(DiagnosticBundleError::BudgetExceeded {
            required_bytes: total_current,
            available_bytes: available,
        });
    }

    let mut trimmed_map = BTreeMap::new();
    let mut segment_statuses = BTreeMap::new();
    let mut final_total_bytes = 0usize;

    for (kind, w) in working {
        let orig_bytes = w.original_content.len();
        let final_bytes = w.current_content.len();
        final_total_bytes += final_bytes;
        let final_line_count = if w.current_content.is_empty() {
            0
        } else {
            w.current_content.lines().count()
        };
        let hash_hex = fnv1a_64_hex(w.current_content.as_bytes());
        segment_statuses.insert(kind, w.status);
        trimmed_map.insert(
            kind,
            TrimmedSegment {
                kind,
                source_label: w.source_label,
                mandatory: w.mandatory,
                priority: w.priority,
                original_bytes: orig_bytes,
                final_bytes,
                dropped_bytes: orig_bytes.saturating_sub(final_bytes),
                original_line_count: w.original_line_count,
                final_line_count,
                status: w.status,
                truncation_mode_used: w.mode,
                content: w.current_content,
                fnv1a64_hex: hash_hex,
            },
        );
    }

    let utilization_per_mille = if available == 0 {
        0
    } else {
        ((final_total_bytes.saturating_mul(1000)) / available).min(1000) as u16
    };

    let report = QuotaAllocationReport {
        total_max_bytes: quota.total_max_bytes,
        manifest_reserve_bytes: quota.manifest_reserve_bytes,
        available_content_bytes: available,
        original_total_bytes,
        final_total_bytes,
        saved_bytes: original_total_bytes.saturating_sub(final_total_bytes),
        utilization_per_mille,
        segment_statuses,
    };

    Ok((trimmed_map, report))
}

fn truncate_content_to_budget(content: &str, max_bytes: usize, mode: TruncationMode) -> String {
    if content.len() <= max_bytes {
        return content.to_string();
    }
    if max_bytes == 0 || mode == TruncationMode::DropWholeSegment {
        return String::new();
    }
    let marker = "\n...[按字节配额截断]...\n";
    if max_bytes <= marker.len() + 8 {
        return slice_utf8_prefix(content, max_bytes).to_string();
    }
    match mode {
        TruncationMode::KeepHead => {
            let suffix = "\n...[尾部已按配额截断]";
            if max_bytes <= suffix.len() {
                slice_utf8_prefix(content, max_bytes).to_string()
            } else {
                let keep = max_bytes - suffix.len();
                format!("{}{}", slice_utf8_prefix(content, keep), suffix)
            }
        }
        TruncationMode::KeepTail => {
            let prefix = "[头部已按配额截断]...\n";
            if max_bytes <= prefix.len() {
                slice_utf8_suffix(content, max_bytes).to_string()
            } else {
                let keep = max_bytes - prefix.len();
                format!("{}{}", prefix, slice_utf8_suffix(content, keep))
            }
        }
        TruncationMode::KeepHeadAndTail => {
            let remain = max_bytes - marker.len();
            let head_budget = remain / 2;
            let tail_budget = remain - head_budget;
            let head = slice_utf8_prefix(content, head_budget);
            let tail = slice_utf8_suffix(content, tail_budget);
            format!("{}{}{}", head, marker, tail)
        }
        TruncationMode::DropWholeSegment => String::new(),
    }
}

fn slice_utf8_prefix(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn slice_utf8_suffix(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut start = s.len() - max_bytes;
    while start < s.len() && !s.is_char_boundary(start) {
        start += 1;
    }
    &s[start..]
}

fn truncate_utf8_with_ellipsis(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let ellipsis = "...";
    if max_bytes <= ellipsis.len() {
        return slice_utf8_prefix(s, max_bytes).to_string();
    }
    let prefix = slice_utf8_prefix(s, max_bytes - ellipsis.len());
    format!("{}{}", prefix, ellipsis)
}

fn sanitize_single_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub segment_kind: SegmentKind,
    pub file_name: String,
    pub byte_size: usize,
    pub line_count: usize,
    pub fnv1a64_hex: String,
    pub trim_status: SegmentTrimStatus,
    pub redaction_count: usize,
    pub mandatory: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleManifest {
    pub bundle_id: String,
    pub schema_version: u32,
    pub created_at_ms: u64,
    pub app_version: String,
    pub platform_tag: String,
    pub entries: BTreeMap<SegmentKind, ManifestEntry>,
    pub total_payload_bytes: usize,
    pub manifest_checksum_hex: String,
}

impl BundleManifest {
    pub fn compute_checksum_hex(&self) -> String {
        let mut canonical = String::new();
        canonical.push_str(&self.bundle_id);
        canonical.push('|');
        canonical.push_str(&self.schema_version.to_string());
        canonical.push('|');
        canonical.push_str(&self.created_at_ms.to_string());
        canonical.push('|');
        canonical.push_str(&self.app_version);
        canonical.push('|');
        canonical.push_str(&self.platform_tag);
        canonical.push('|');
        canonical.push_str(&self.total_payload_bytes.to_string());
        for (kind, entry) in &self.entries {
            canonical.push('\n');
            canonical.push_str(kind.code());
            canonical.push('|');
            canonical.push_str(&entry.file_name);
            canonical.push('|');
            canonical.push_str(&entry.byte_size.to_string());
            canonical.push('|');
            canonical.push_str(&entry.line_count.to_string());
            canonical.push('|');
            canonical.push_str(&entry.fnv1a64_hex);
            canonical.push('|');
            canonical.push_str(entry.trim_status.code());
            canonical.push('|');
            canonical.push_str(&entry.redaction_count.to_string());
            canonical.push('|');
            canonical.push_str(if entry.mandatory { "1" } else { "0" });
        }
        fnv1a_64_hex(canonical.as_bytes())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleBuildMetadata {
    pub bundle_id: String,
    pub created_at_ms: u64,
    pub app_version: String,
    pub platform_tag: String,
}

impl BundleBuildMetadata {
    pub fn validate(&self) -> Result<(), DiagnosticBundleError> {
        if self.bundle_id.trim().is_empty() || self.bundle_id.contains('|') {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("bundle_id"),
                reason: String::from("诊断包标识不能为空且不得包含竖线分隔符"),
            });
        }
        if self.app_version.trim().is_empty() || self.app_version.contains('|') {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("app_version"),
                reason: String::from("应用版本号不能为空且不得包含竖线分隔符"),
            });
        }
        if self.platform_tag.trim().is_empty() || self.platform_tag.contains('|') {
            return Err(DiagnosticBundleError::InvalidConfig {
                field: String::from("platform_tag"),
                reason: String::from("平台标识不能为空且不得包含竖线分隔符"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticBundleArtifact {
    pub manifest: BundleManifest,
    pub segments: BTreeMap<SegmentKind, TrimmedSegment>,
    pub quota_report: QuotaAllocationReport,
    pub redaction_audit: RedactionAuditSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticBundlePipelineConfig {
    pub collection: SegmentCollectionPolicy,
    pub redaction: RedactionEngineConfig,
    pub quota: QuotaBudgetConfig,
}

impl DiagnosticBundlePipelineConfig {
    pub fn standard(total_max_bytes: usize, pseudonym_salt: u64) -> Self {
        Self {
            collection: SegmentCollectionPolicy::standard(),
            redaction: RedactionEngineConfig::standard(pseudonym_salt),
            quota: QuotaBudgetConfig::standard(total_max_bytes),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagnosticBundlePipeline {
    config: DiagnosticBundlePipelineConfig,
    redaction_engine: RedactionEngine,
}

impl DiagnosticBundlePipeline {
    pub fn new(config: DiagnosticBundlePipelineConfig) -> Result<Self, DiagnosticBundleError> {
        config.collection.validate()?;
        config.quota.validate()?;
        let redaction_engine = RedactionEngine::new(config.redaction.clone())?;
        Ok(Self {
            config,
            redaction_engine,
        })
    }

    pub fn build(
        &self,
        metadata: &BundleBuildMetadata,
        inputs: &[RawSegmentInput],
    ) -> Result<DiagnosticBundleArtifact, DiagnosticBundleError> {
        metadata.validate()?;
        let collected = collect_and_format_segments(inputs, &self.config.collection)?;
        let (redacted_segments, redaction_audit) =
            self.redaction_engine.redact_segments(&collected)?;
        let (trimmed_segments, quota_report) =
            apply_quota_budget(&redacted_segments, &self.config.quota)?;

        let mut entries = BTreeMap::new();
        let mut total_payload_bytes = 0usize;
        for (kind, seg) in &trimmed_segments {
            total_payload_bytes += seg.final_bytes;
            let redaction_count = redaction_audit.by_segment.get(kind).copied().unwrap_or(0);
            entries.insert(
                *kind,
                ManifestEntry {
                    segment_kind: *kind,
                    file_name: kind.file_name().to_string(),
                    byte_size: seg.final_bytes,
                    line_count: seg.final_line_count,
                    fnv1a64_hex: seg.fnv1a64_hex.clone(),
                    trim_status: seg.status,
                    redaction_count,
                    mandatory: seg.mandatory,
                },
            );
        }

        let mut manifest = BundleManifest {
            bundle_id: metadata.bundle_id.clone(),
            schema_version: 1,
            created_at_ms: metadata.created_at_ms,
            app_version: metadata.app_version.clone(),
            platform_tag: metadata.platform_tag.clone(),
            entries,
            total_payload_bytes,
            manifest_checksum_hex: String::new(),
        };
        manifest.manifest_checksum_hex = manifest.compute_checksum_hex();

        let artifact = DiagnosticBundleArtifact {
            manifest,
            segments: trimmed_segments,
            quota_report,
            redaction_audit,
        };
        verify_bundle_integrity(&artifact)?;
        Ok(artifact)
    }
}

pub fn verify_bundle_integrity(
    artifact: &DiagnosticBundleArtifact,
) -> Result<(), DiagnosticBundleError> {
    let expected_manifest_hash = artifact.manifest.compute_checksum_hex();
    if artifact.manifest.manifest_checksum_hex != expected_manifest_hash {
        return Err(DiagnosticBundleError::IntegrityMismatch {
            target: String::from("manifest_checksum"),
            expected: expected_manifest_hash,
            actual: artifact.manifest.manifest_checksum_hex.clone(),
        });
    }

    if artifact.manifest.entries.len() != artifact.segments.len() {
        return Err(DiagnosticBundleError::IntegrityMismatch {
            target: String::from("segment_count"),
            expected: artifact.manifest.entries.len().to_string(),
            actual: artifact.segments.len().to_string(),
        });
    }

    let mut actual_total = 0usize;
    for (kind, entry) in &artifact.manifest.entries {
        let seg = artifact.segments.get(kind).ok_or_else(|| {
            DiagnosticBundleError::IntegrityMismatch {
                target: format!("segment.{}", kind.code()),
                expected: String::from("存在"),
                actual: String::from("缺失"),
            }
        })?;
        if entry.mandatory && seg.status == SegmentTrimStatus::DroppedForBudget {
            return Err(DiagnosticBundleError::MissingMandatorySegment { segment: *kind });
        }
        if seg.content.len() != entry.byte_size {
            return Err(DiagnosticBundleError::IntegrityMismatch {
                target: format!("{}.byte_size", kind.code()),
                expected: entry.byte_size.to_string(),
                actual: seg.content.len().to_string(),
            });
        }
        let actual_lines = if seg.content.is_empty() {
            0
        } else {
            seg.content.lines().count()
        };
        if actual_lines != entry.line_count {
            return Err(DiagnosticBundleError::IntegrityMismatch {
                target: format!("{}.line_count", kind.code()),
                expected: entry.line_count.to_string(),
                actual: actual_lines.to_string(),
            });
        }
        let actual_hash = fnv1a_64_hex(seg.content.as_bytes());
        if actual_hash != entry.fnv1a64_hex {
            return Err(DiagnosticBundleError::IntegrityMismatch {
                target: format!("{}.fnv1a64", kind.code()),
                expected: entry.fnv1a64_hex.clone(),
                actual: actual_hash,
            });
        }
        actual_total += seg.content.len();
    }

    if actual_total != artifact.manifest.total_payload_bytes {
        return Err(DiagnosticBundleError::IntegrityMismatch {
            target: String::from("total_payload_bytes"),
            expected: artifact.manifest.total_payload_bytes.to_string(),
            actual: actual_total.to_string(),
        });
    }

    Ok(())
}

pub fn encode_manifest_text(manifest: &BundleManifest) -> String {
    let mut lines = Vec::new();
    lines.push(String::from("DIAG_MANIFEST_V1"));
    lines.push(format!("bundle_id={}", manifest.bundle_id));
    lines.push(format!("schema_version={}", manifest.schema_version));
    lines.push(format!("created_at_ms={}", manifest.created_at_ms));
    lines.push(format!("app_version={}", manifest.app_version));
    lines.push(format!("platform_tag={}", manifest.platform_tag));
    lines.push(format!(
        "total_payload_bytes={}",
        manifest.total_payload_bytes
    ));
    lines.push(format!(
        "manifest_checksum_hex={}",
        manifest.manifest_checksum_hex
    ));
    for entry in manifest.entries.values() {
        lines.push(format!(
            "entry={}|{}|{}|{}|{}|{}|{}|{}",
            entry.segment_kind.code(),
            entry.file_name,
            entry.byte_size,
            entry.line_count,
            entry.fnv1a64_hex,
            entry.trim_status.code(),
            entry.redaction_count,
            if entry.mandatory { "1" } else { "0" }
        ));
    }
    lines.join("\n")
}

pub fn decode_manifest_text(text: &str) -> Result<BundleManifest, DiagnosticBundleError> {
    let mut iter = text.lines().enumerate();
    let Some((_, header)) = iter.next() else {
        return Err(DiagnosticBundleError::ManifestDecodeFailed {
            line_number: 1,
            reason: String::from("清单内容为空"),
        });
    };
    if header.trim() != "DIAG_MANIFEST_V1" {
        return Err(DiagnosticBundleError::ManifestDecodeFailed {
            line_number: 1,
            reason: String::from("缺少或不支持的清单格式头"),
        });
    }

    let mut bundle_id: Option<String> = None;
    let mut schema_version: Option<u32> = None;
    let mut created_at_ms: Option<u64> = None;
    let mut app_version: Option<String> = None;
    let mut platform_tag: Option<String> = None;
    let mut total_payload_bytes: Option<usize> = None;
    let mut manifest_checksum_hex: Option<String> = None;
    let mut entries = BTreeMap::new();

    for (idx, raw_line) in iter {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            return Err(DiagnosticBundleError::ManifestDecodeFailed {
                line_number: line_no,
                reason: String::from("缺少键值分隔符"),
            });
        };
        match key {
            "bundle_id" => bundle_id = Some(val.to_string()),
            "schema_version" => {
                schema_version = Some(val.parse::<u32>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("schema_version 不是有效整数"),
                    }
                })?);
            }
            "created_at_ms" => {
                created_at_ms = Some(val.parse::<u64>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("created_at_ms 不是有效整数"),
                    }
                })?);
            }
            "app_version" => app_version = Some(val.to_string()),
            "platform_tag" => platform_tag = Some(val.to_string()),
            "total_payload_bytes" => {
                total_payload_bytes = Some(val.parse::<usize>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("total_payload_bytes 不是有效整数"),
                    }
                })?);
            }
            "manifest_checksum_hex" => manifest_checksum_hex = Some(val.to_string()),
            "entry" => {
                let parts: Vec<&str> = val.split('|').collect();
                if parts.len() != 8 {
                    return Err(DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("分段条目字段数量不正确"),
                    });
                }
                let kind = SegmentKind::from_code(parts[0]).ok_or_else(|| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: format!("未知的分段类型编码：{}", parts[0]),
                    }
                })?;
                let byte_size = parts[2].parse::<usize>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("分段字节数解析失败"),
                    }
                })?;
                let line_count = parts[3].parse::<usize>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("分段行数解析失败"),
                    }
                })?;
                let trim_status = SegmentTrimStatus::from_code(parts[5]).ok_or_else(|| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: format!("未知的裁剪状态编码：{}", parts[5]),
                    }
                })?;
                let redaction_count = parts[6].parse::<usize>().map_err(|_| {
                    DiagnosticBundleError::ManifestDecodeFailed {
                        line_number: line_no,
                        reason: String::from("脱敏次数解析失败"),
                    }
                })?;
                let mandatory = match parts[7] {
                    "1" => true,
                    "0" => false,
                    _ => {
                        return Err(DiagnosticBundleError::ManifestDecodeFailed {
                            line_number: line_no,
                            reason: String::from("必需标记必须为 0 或 1"),
                        });
                    }
                };
                if entries.contains_key(&kind) {
                    return Err(DiagnosticBundleError::DuplicateSegment { segment: kind });
                }
                entries.insert(
                    kind,
                    ManifestEntry {
                        segment_kind: kind,
                        file_name: parts[1].to_string(),
                        byte_size,
                        line_count,
                        fnv1a64_hex: parts[4].to_string(),
                        trim_status,
                        redaction_count,
                        mandatory,
                    },
                );
            }
            _ => {
                return Err(DiagnosticBundleError::ManifestDecodeFailed {
                    line_number: line_no,
                    reason: format!("存在未识别的清单字段：{}", key),
                });
            }
        }
    }

    let manifest = BundleManifest {
        bundle_id: bundle_id.ok_or_else(|| DiagnosticBundleError::ManifestDecodeFailed {
            line_number: 1,
            reason: String::from("缺少 bundle_id 字段"),
        })?,
        schema_version: schema_version.ok_or_else(|| {
            DiagnosticBundleError::ManifestDecodeFailed {
                line_number: 1,
                reason: String::from("缺少 schema_version 字段"),
            }
        })?,
        created_at_ms: created_at_ms.ok_or_else(|| {
            DiagnosticBundleError::ManifestDecodeFailed {
                line_number: 1,
                reason: String::from("缺少 created_at_ms 字段"),
            }
        })?,
        app_version: app_version.ok_or_else(|| DiagnosticBundleError::ManifestDecodeFailed {
            line_number: 1,
            reason: String::from("缺少 app_version 字段"),
        })?,
        platform_tag: platform_tag.ok_or_else(|| DiagnosticBundleError::ManifestDecodeFailed {
            line_number: 1,
            reason: String::from("缺少 platform_tag 字段"),
        })?,
        entries,
        total_payload_bytes: total_payload_bytes.ok_or_else(|| {
            DiagnosticBundleError::ManifestDecodeFailed {
                line_number: 1,
                reason: String::from("缺少 total_payload_bytes 字段"),
            }
        })?,
        manifest_checksum_hex: manifest_checksum_hex.ok_or_else(|| {
            DiagnosticBundleError::ManifestDecodeFailed {
                line_number: 1,
                reason: String::from("缺少 manifest_checksum_hex 字段"),
            }
        })?,
    };

    let expected = manifest.compute_checksum_hex();
    if manifest.manifest_checksum_hex != expected {
        return Err(DiagnosticBundleError::IntegrityMismatch {
            target: String::from("manifest_checksum"),
            expected,
            actual: manifest.manifest_checksum_hex,
        });
    }
    Ok(manifest)
}

pub fn format_audit_report_zh(artifact: &DiagnosticBundleArtifact) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "诊断包审计报告 | 编号：{} | 版本：{} | 平台：{}",
        artifact.manifest.bundle_id, artifact.manifest.app_version, artifact.manifest.platform_tag
    ));
    lines.push(format!(
        "体积配额：总配额 {} 字节，清单预留 {} 字节，原始载荷 {} 字节，最终载荷 {} 字节（节省 {} 字节，利用率 {:.1}%）",
        artifact.quota_report.total_max_bytes,
        artifact.quota_report.manifest_reserve_bytes,
        artifact.quota_report.original_total_bytes,
        artifact.quota_report.final_total_bytes,
        artifact.quota_report.saved_bytes,
        f64::from(artifact.quota_report.utilization_per_mille) / 10.0
    ));
    lines.push(format!(
        "脱敏统计：共执行 {} 次脱敏，二次泄漏复核：{}",
        artifact.redaction_audit.total_redactions,
        if artifact.redaction_audit.residual_scan_passed {
            "通过"
        } else {
            "存在告警"
        }
    ));
    for (cat, count) in &artifact.redaction_audit.by_category {
        lines.push(format!(
            "- 敏感类别「{}」：{} 次",
            cat.display_name(),
            count
        ));
    }
    for seg in artifact.segments.values() {
        lines.push(format!(
            "- 分段「{}」[{}]：{} -> {} 字节（{}），校验={}",
            seg.kind.display_name(),
            seg.truncation_mode_used.display_name(),
            seg.original_bytes,
            seg.final_bytes,
            seg.status.display_name(),
            seg.fnv1a64_hex
        ));
    }
    lines.push(format!(
        "清单总校验和：{}",
        artifact.manifest.manifest_checksum_hex
    ));
    lines.join("\n")
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn fnv1a_64_salted(data: &[u8], salt: u64) -> u64 {
    let mut buf = Vec::with_capacity(8 + data.len());
    buf.extend_from_slice(&salt.to_le_bytes());
    buf.extend_from_slice(data);
    fnv1a_64(&buf)
}

pub fn fnv1a_64_hex(data: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(data))
}
