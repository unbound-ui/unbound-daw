#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const REDLINE_AUDIT_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_SPEC_NAME: &str = "商业级 DAW 源码红线审计规范";

const PAT_COMMENT_LINE: &str = concat!("/", "/");
const PAT_COMMENT_BLOCK_START: &str = concat!("/", "*");
const PAT_COMMENT_BLOCK_END: &str = concat!("*", "/");
const PAT_UNSAFE: &str = concat!("un", "safe");
const PAT_EXTERN: &str = concat!("ex", "tern");
const PAT_HASH_MAP: &str = concat!("Hash", "Map");
const PAT_UNWRAP: &str = concat!("un", "wrap");
const PAT_EXPECT: &str = concat!("ex", "pect");
const PAT_PANIC_MACRO: &str = concat!("pa", "nic", "!");
const PAT_GEN: &str = concat!("g", "en");
const PAT_RAW_RGBA: &str = concat!("Draw2dColor", "::", "Rgba");

const ALLOW_SAFETY: &str = concat!("/", "/ ", "SAFETY:");
const ALLOW_UI_COPY_OK: &str = concat!("/", "/ ", "ui-copy-ok:");
const ALLOW_TEMPLATE_START: &str = concat!("/", "/ ", "PENGJ_TEMPLATE_START");
const ALLOW_TEMPLATE_END: &str = concat!("/", "/ ", "PENGJ_TEMPLATE_END");
const ALLOW_SPDX: &str = concat!("/", "/ ", "SPDX-License-Identifier:");

pub const DEFAULT_ALLOWED_COMMENT_PREFIXES: &[&str] = &[
    ALLOW_SAFETY,
    ALLOW_UI_COPY_OK,
    ALLOW_TEMPLATE_START,
    ALLOW_TEMPLATE_END,
    ALLOW_SPDX,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuditError {
    EmptyFilePath,
    InvalidPath { path: String },
    EmptyRuleId,
    DuplicateRuleId { id: String },
    EmptyPattern { id: String },
    EmptyExemptionPath,
    EmptyExemptionRuleId { path: String },
    EmptyExemptionOwner { path: String },
    EmptyExemptionReason { path: String },
    DuplicateExemption { path: String, rule_id: String },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFilePath => write!(f, "待审计文件路径不能为空"),
            Self::InvalidPath { path } => write!(f, "待审计文件路径非法或包含禁止段：{path}"),
            Self::EmptyRuleId => write!(f, "红线规则编号不能为空"),
            Self::DuplicateRuleId { id } => write!(f, "红线规则编号重复：{id}"),
            Self::EmptyPattern { id } => write!(f, "红线规则 {id} 的匹配词元不能为空"),
            Self::EmptyExemptionPath => write!(f, "豁免白名单路径前缀不能为空"),
            Self::EmptyExemptionRuleId { path } => {
                write!(f, "豁免路径 {path} 必须指定规则编号或通配符 *")
            }
            Self::EmptyExemptionOwner { path } => {
                write!(f, "豁免路径 {path} 必须填写责任人")
            }
            Self::EmptyExemptionReason { path } => {
                write!(f, "豁免路径 {path} 必须填写豁免原因")
            }
            Self::DuplicateExemption { path, rule_id } => {
                write!(f, "豁免白名单存在重复条目：路径={path}，规则={rule_id}")
            }
        }
    }
}

impl Error for AuditError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RedlineRuleKind {
    Comment,
    UnsafeKeyword,
    ExternKeyword,
    HashMapType,
    UnwrapCall,
    ExpectCall,
    PanicMacro,
    GenKeyword,
    RawRgbaColor,
}

impl RedlineRuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::UnsafeKeyword => PAT_UNSAFE,
            Self::ExternKeyword => PAT_EXTERN,
            Self::HashMapType => "hash_map",
            Self::UnwrapCall => PAT_UNWRAP,
            Self::ExpectCall => PAT_EXPECT,
            Self::PanicMacro => "panic_macro",
            Self::GenKeyword => "gen_keyword",
            Self::RawRgbaColor => "draw2d_color_rgba",
        }
    }
}

impl fmt::Display for RedlineRuleKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleSeverity {
    Warning,
    Error,
    Blocker,
}

impl RuleSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Blocker => "blocker",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "告警",
            Self::Error => "错误",
            Self::Blocker => "阻断",
        }
    }
}

impl fmt::Display for RuleSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditScope {
    All,
    ProductionOnly,
}

impl AuditScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::ProductionOnly => "production_only",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateExitDecision {
    Pass,
    FailWithWarnings,
    FailWithViolations,
}

impl GateExitDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::FailWithWarnings => "fail_with_warnings",
            Self::FailWithViolations => "fail_with_violations",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::FailWithWarnings => "因告警阻断",
            Self::FailWithViolations => "因红线违规阻断",
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::Pass => 0,
            Self::FailWithViolations => 1,
            Self::FailWithWarnings => 2,
        }
    }

    pub fn is_pass(self) -> bool {
        matches!(self, Self::Pass)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedlineRule {
    pub id: &'static str,
    pub kind: RedlineRuleKind,
    pub severity: RuleSeverity,
    pub scope: AuditScope,
    pub title: &'static str,
    pub description: &'static str,
    pub remediation: &'static str,
    pub token_pattern: &'static str,
}

pub fn default_redline_rules() -> Vec<RedlineRule> {
    vec![
        RedlineRule {
            id: "RL-COMMENT-001",
            kind: RedlineRuleKind::Comment,
            severity: RuleSeverity::Blocker,
            scope: AuditScope::All,
            title: "禁止解释性源码注释",
            description: "源码禁止包含未获白名单放行的行注释、块注释与文档注释",
            remediation: "删除解释性注释，通过清晰命名与类型契约让代码自解释；仅保留白名单标记",
            token_pattern: PAT_COMMENT_LINE,
        },
        RedlineRule {
            id: "RL-UNSAFE-001",
            kind: RedlineRuleKind::UnsafeKeyword,
            severity: RuleSeverity::Blocker,
            scope: AuditScope::All,
            title: "禁止使用不安全代码块",
            description: "全量 Rust 模块禁止引入不安全关键字或裸指针越界操作",
            remediation: "改用安全 Rust 抽象或将必须的底层封装收敛至独立受审模块并登记豁免",
            token_pattern: PAT_UNSAFE,
        },
        RedlineRule {
            id: "RL-EXTERN-001",
            kind: RedlineRuleKind::ExternKeyword,
            severity: RuleSeverity::Blocker,
            scope: AuditScope::All,
            title: "禁止未受控外部链接声明",
            description: "禁止在纯核心规范与业务逻辑中出现外部 ABI 或外部块声明",
            remediation: "将外部接口交互隔离至专用绑定层并在白名单中明确责任人与原因",
            token_pattern: PAT_EXTERN,
        },
        RedlineRule {
            id: "RL-HASHMAP-001",
            kind: RedlineRuleKind::HashMapType,
            severity: RuleSeverity::Error,
            scope: AuditScope::All,
            title: "禁止非确定性哈希映射",
            description: "为保障音频工程、序列化与审计报告的跨平台确定性，禁止使用无序哈希映射",
            remediation: "改用 BTreeMap、有序切片或稳定索引表",
            token_pattern: PAT_HASH_MAP,
        },
        RedlineRule {
            id: "RL-UNWRAP-001",
            kind: RedlineRuleKind::UnwrapCall,
            severity: RuleSeverity::Error,
            scope: AuditScope::ProductionOnly,
            title: "禁止生产代码直接解包",
            description: "直接解包在异常输入或边界条件下会触发进程崩溃",
            remediation: "改用 ? 传播错误、模式匹配或返回显式 Result",
            token_pattern: PAT_UNWRAP,
        },
        RedlineRule {
            id: "RL-EXPECT-001",
            kind: RedlineRuleKind::ExpectCall,
            severity: RuleSeverity::Error,
            scope: AuditScope::ProductionOnly,
            title: "禁止生产代码断言解包",
            description: "带消息的断言解包同样会在运行期触发崩溃，违背零崩溃底线",
            remediation: "改用显式错误枚举并向上层返回可恢复的中文错误信息",
            token_pattern: PAT_EXPECT,
        },
        RedlineRule {
            id: "RL-PANIC-001",
            kind: RedlineRuleKind::PanicMacro,
            severity: RuleSeverity::Error,
            scope: AuditScope::ProductionOnly,
            title: "禁止生产代码显式恐慌宏",
            description: "显式触发恐慌会中断音频线程与宿主桌面进程",
            remediation: "改为返回带上下文的 Err 或在类型层约束前置条件",
            token_pattern: PAT_PANIC_MACRO,
        },
        RedlineRule {
            id: "RL-GEN-001",
            kind: RedlineRuleKind::GenKeyword,
            severity: RuleSeverity::Error,
            scope: AuditScope::All,
            title: "禁止使用保留字命名标识符",
            description: "Rust 2024 版本已将相关词元保留为关键字，禁止作为变量或字段名",
            remediation: "重命名为具业务语义的完整标识符，例如 generator 或 generation",
            token_pattern: PAT_GEN,
        },
        RedlineRule {
            id: "RL-COLOR-001",
            kind: RedlineRuleKind::RawRgbaColor,
            severity: RuleSeverity::Error,
            scope: AuditScope::All,
            title: "禁止硬编码裸色值构造",
            description: "禁止绕过主题令牌直接构造原始 RGBA 颜色值",
            remediation: "统一引用主题语义色令牌，保障深浅模式与无障碍对比度一致",
            token_pattern: PAT_RAW_RGBA,
        },
    ]
}

pub fn validate_rule_table(rules: &[RedlineRule]) -> Result<(), AuditError> {
    let mut seen = BTreeMap::new();
    for rule in rules {
        if rule.id.trim().is_empty() {
            return Err(AuditError::EmptyRuleId);
        }
        if rule.token_pattern.is_empty() {
            return Err(AuditError::EmptyPattern {
                id: rule.id.to_string(),
            });
        }
        if seen.insert(rule.id, ()).is_some() {
            return Err(AuditError::DuplicateRuleId {
                id: rule.id.to_string(),
            });
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExemptionEntry {
    pub path_prefix: String,
    pub rule_id: String,
    pub owner: String,
    pub reason: String,
    pub ticket: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExemptionAllowlist {
    entries: Vec<ExemptionEntry>,
}

impl ExemptionAllowlist {
    pub fn new(mut entries: Vec<ExemptionEntry>) -> Result<Self, AuditError> {
        let mut seen = BTreeMap::new();
        for entry in &mut entries {
            let normalized_path = normalize_path(&entry.path_prefix);
            if normalized_path.is_empty() {
                return Err(AuditError::EmptyExemptionPath);
            }
            if entry.rule_id.trim().is_empty() {
                return Err(AuditError::EmptyExemptionRuleId {
                    path: normalized_path,
                });
            }
            if entry.owner.trim().is_empty() {
                return Err(AuditError::EmptyExemptionOwner {
                    path: normalized_path,
                });
            }
            if entry.reason.trim().is_empty() {
                return Err(AuditError::EmptyExemptionReason {
                    path: normalized_path,
                });
            }
            entry.path_prefix = normalized_path;
            let key = (entry.path_prefix.clone(), entry.rule_id.clone());
            if seen.insert(key.clone(), ()).is_some() {
                return Err(AuditError::DuplicateExemption {
                    path: key.0,
                    rule_id: key.1,
                });
            }
        }
        entries.sort_by(|a, b| {
            a.path_prefix
                .cmp(&b.path_prefix)
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });
        Ok(Self { entries })
    }

    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[ExemptionEntry] {
        &self.entries
    }

    pub fn match_entry(&self, path: &str, rule_id: &str) -> Option<&ExemptionEntry> {
        let normalized = normalize_path(path);
        self.entries.iter().find(|entry| {
            let path_matches = normalized == entry.path_prefix
                || normalized.starts_with(&format!("{}/", entry.path_prefix))
                || normalized.starts_with(&entry.path_prefix) && entry.path_prefix.ends_with('/');
            let rule_matches = entry.rule_id == "*" || entry.rule_id == rule_id;
            path_matches && rule_matches
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFileInput {
    pub path: String,
    pub content: String,
}

impl SourceFileInput {
    pub fn new(path: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditConfig {
    pub spec_name: String,
    pub fail_on_warning: bool,
    pub scan_tests_for_prod_rules: bool,
    pub allowed_comment_prefixes: Vec<String>,
}

impl AuditConfig {
    pub fn strict_default() -> Self {
        Self {
            spec_name: DEFAULT_SPEC_NAME.to_string(),
            fail_on_warning: false,
            scan_tests_for_prod_rules: false,
            allowed_comment_prefixes: DEFAULT_ALLOWED_COMMENT_PREFIXES
                .iter()
                .map(|prefix| (*prefix).to_string())
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub rule_id: String,
    pub rule_kind: RedlineRuleKind,
    pub severity: RuleSeverity,
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub snippet: String,
    pub message: String,
    pub remediation: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExemptedHit {
    pub rule_id: String,
    pub path: String,
    pub line: usize,
    pub owner: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditSummary {
    pub scanned_files: usize,
    pub scanned_lines: usize,
    pub total_violations: usize,
    pub blocker_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub exempted_count: usize,
    pub by_rule: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditReport {
    pub schema_version: u32,
    pub spec_name: String,
    pub decision: GateExitDecision,
    pub exit_code: i32,
    pub summary: AuditSummary,
    pub violations: Vec<Violation>,
    pub exempted: Vec<ExemptedHit>,
}

impl AuditReport {
    pub fn format_chinese_summary(&self) -> String {
        format!(
            "规范={} | 门禁结果={}（退出码={}）| 文件={} | 违规={}（阻断={}，错误={}，告警={}）| 豁免={}",
            self.spec_name,
            self.decision.label_zh(),
            self.exit_code,
            self.summary.scanned_files,
            self.summary.total_violations,
            self.summary.blocker_count,
            self.summary.error_count,
            self.summary.warning_count,
            self.summary.exempted_count,
        )
    }

    pub fn to_deterministic_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_json_kv_u64(
            &mut out,
            "schema_version",
            u64::from(self.schema_version),
            true,
        );
        push_json_kv_str(&mut out, "spec_name", &self.spec_name, false);
        push_json_kv_str(&mut out, "decision", self.decision.as_str(), false);
        push_json_kv_i64(&mut out, "exit_code", i64::from(self.exit_code), false);

        out.push_str(",\"summary\":{");
        push_json_kv_u64(
            &mut out,
            "scanned_files",
            self.summary.scanned_files as u64,
            true,
        );
        push_json_kv_u64(
            &mut out,
            "scanned_lines",
            self.summary.scanned_lines as u64,
            false,
        );
        push_json_kv_u64(
            &mut out,
            "total_violations",
            self.summary.total_violations as u64,
            false,
        );
        push_json_kv_u64(
            &mut out,
            "blocker_count",
            self.summary.blocker_count as u64,
            false,
        );
        push_json_kv_u64(
            &mut out,
            "error_count",
            self.summary.error_count as u64,
            false,
        );
        push_json_kv_u64(
            &mut out,
            "warning_count",
            self.summary.warning_count as u64,
            false,
        );
        push_json_kv_u64(
            &mut out,
            "exempted_count",
            self.summary.exempted_count as u64,
            false,
        );
        out.push_str(",\"by_rule\":{");
        for (idx, (rule_id, count)) in self.summary.by_rule.iter().enumerate() {
            push_json_kv_u64(&mut out, rule_id, *count as u64, idx == 0);
        }
        out.push_str("}}");

        out.push_str(",\"violations\":[");
        for (idx, v) in self.violations.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_json_kv_str(&mut out, "rule_id", &v.rule_id, true);
            push_json_kv_str(&mut out, "rule_kind", v.rule_kind.as_str(), false);
            push_json_kv_str(&mut out, "severity", v.severity.as_str(), false);
            push_json_kv_str(&mut out, "path", &v.path, false);
            push_json_kv_u64(&mut out, "line", v.line as u64, false);
            push_json_kv_u64(&mut out, "column", v.column as u64, false);
            push_json_kv_str(&mut out, "snippet", &v.snippet, false);
            push_json_kv_str(&mut out, "message", &v.message, false);
            push_json_kv_str(&mut out, "remediation", &v.remediation, false);
            out.push('}');
        }
        out.push(']');

        out.push_str(",\"exempted\":[");
        for (idx, e) in self.exempted.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_json_kv_str(&mut out, "rule_id", &e.rule_id, true);
            push_json_kv_str(&mut out, "path", &e.path, false);
            push_json_kv_u64(&mut out, "line", e.line as u64, false);
            push_json_kv_str(&mut out, "owner", &e.owner, false);
            push_json_kv_str(&mut out, "reason", &e.reason, false);
            out.push('}');
        }
        out.push(']');

        out.push('}');
        out
    }
}

pub struct RedlineAuditor {
    rules: Vec<RedlineRule>,
    allowlist: ExemptionAllowlist,
    config: AuditConfig,
}

impl RedlineAuditor {
    pub fn new(
        rules: Vec<RedlineRule>,
        allowlist: ExemptionAllowlist,
        config: AuditConfig,
    ) -> Result<Self, AuditError> {
        validate_rule_table(&rules)?;
        Ok(Self {
            rules,
            allowlist,
            config,
        })
    }

    pub fn with_defaults() -> Result<Self, AuditError> {
        Self::new(
            default_redline_rules(),
            ExemptionAllowlist::empty(),
            AuditConfig::strict_default(),
        )
    }

    pub fn rules(&self) -> &[RedlineRule] {
        &self.rules
    }

    pub fn audit(&self, files: &[SourceFileInput]) -> Result<AuditReport, AuditError> {
        let mut sorted_files = files.to_vec();
        for file in &mut sorted_files {
            file.path = validate_and_normalize_file_path(&file.path)?;
        }
        sorted_files.sort_by(|a, b| a.path.cmp(&b.path));

        let mut violations = Vec::new();
        let mut exempted = Vec::new();
        let mut scanned_lines = 0usize;

        for file in &sorted_files {
            let is_test_file = is_test_source_path(&file.path);
            let mut lexer_state = LexerState::default();
            let mut safety_continuation_indent: Option<usize> = None;

            for (line_idx, raw_line) in file.content.lines().enumerate() {
                scanned_lines += 1;
                let line_no = line_idx + 1;
                let trimmed = raw_line.trim_start();
                let indent = raw_line.len() - trimmed.len();

                let is_safety_continuation = safety_continuation_indent == Some(indent)
                    && trimmed.starts_with(PAT_COMMENT_LINE);

                if !is_safety_continuation {
                    safety_continuation_indent = None;
                }

                let scan = scan_line_code_and_comment(raw_line, &mut lexer_state);
                let in_test_context = is_test_file || scan.is_cfg_test_attr;

                if let Some(comment_col) = scan.comment_col {
                    let comment_text = raw_line.get(comment_col..).unwrap_or_default().trim_end();
                    let allowed = self
                        .config
                        .allowed_comment_prefixes
                        .iter()
                        .any(|prefix| comment_text.starts_with(prefix))
                        || is_safety_continuation;
                    if comment_text.starts_with(ALLOW_SAFETY) {
                        safety_continuation_indent = Some(indent);
                    }
                    if !allowed {
                        self.record_finding(
                            RedlineRuleKind::Comment,
                            &file.path,
                            line_no,
                            comment_col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                } else if scan.opened_block_comment {
                    self.record_finding(
                        RedlineRuleKind::Comment,
                        &file.path,
                        line_no,
                        scan.block_comment_col.unwrap_or(0) + 1,
                        raw_line,
                        in_test_context,
                        &mut violations,
                        &mut exempted,
                    );
                }

                let code = &scan.code_only;
                if !code.is_empty() {
                    if let Some(col) = find_keyword(code, PAT_UNSAFE) {
                        self.record_finding(
                            RedlineRuleKind::UnsafeKeyword,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_keyword(code, PAT_EXTERN) {
                        self.record_finding(
                            RedlineRuleKind::ExternKeyword,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_keyword(code, PAT_HASH_MAP) {
                        self.record_finding(
                            RedlineRuleKind::HashMapType,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_method_call(code, PAT_UNWRAP) {
                        self.record_finding(
                            RedlineRuleKind::UnwrapCall,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_method_call(code, PAT_EXPECT) {
                        self.record_finding(
                            RedlineRuleKind::ExpectCall,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_macro_call(code, PAT_PANIC_MACRO) {
                        self.record_finding(
                            RedlineRuleKind::PanicMacro,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = find_keyword(code, PAT_GEN) {
                        self.record_finding(
                            RedlineRuleKind::GenKeyword,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                    if let Some(col) = code.find(PAT_RAW_RGBA) {
                        self.record_finding(
                            RedlineRuleKind::RawRgbaColor,
                            &file.path,
                            line_no,
                            col + 1,
                            raw_line,
                            in_test_context,
                            &mut violations,
                            &mut exempted,
                        );
                    }
                }
            }
        }

        violations.sort_by(|a, b| {
            a.path
                .cmp(&b.path)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.column.cmp(&b.column))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });

        exempted.sort_by(|a, b| {
            a.path
                .cmp(&b.path)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });

        let mut blocker_count = 0usize;
        let mut error_count = 0usize;
        let mut warning_count = 0usize;
        let mut by_rule: BTreeMap<String, usize> = BTreeMap::new();

        for v in &violations {
            match v.severity {
                RuleSeverity::Blocker => blocker_count += 1,
                RuleSeverity::Error => error_count += 1,
                RuleSeverity::Warning => warning_count += 1,
            }
            *by_rule.entry(v.rule_id.clone()).or_insert(0) += 1;
        }

        let decision = evaluate_gate_exit(
            blocker_count,
            error_count,
            warning_count,
            self.config.fail_on_warning,
        );

        let summary = AuditSummary {
            scanned_files: sorted_files.len(),
            scanned_lines,
            total_violations: violations.len(),
            blocker_count,
            error_count,
            warning_count,
            exempted_count: exempted.len(),
            by_rule,
        };

        Ok(AuditReport {
            schema_version: REDLINE_AUDIT_SCHEMA_VERSION,
            spec_name: self.config.spec_name.clone(),
            decision,
            exit_code: decision.exit_code(),
            summary,
            violations,
            exempted,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn record_finding(
        &self,
        kind: RedlineRuleKind,
        path: &str,
        line: usize,
        column: usize,
        raw_line: &str,
        in_test_context: bool,
        violations: &mut Vec<Violation>,
        exempted: &mut Vec<ExemptedHit>,
    ) {
        let Some(rule) = self.rules.iter().find(|r| r.kind == kind) else {
            return;
        };
        if rule.scope == AuditScope::ProductionOnly
            && in_test_context
            && !self.config.scan_tests_for_prod_rules
        {
            return;
        }
        if let Some(entry) = self.allowlist.match_entry(path, rule.id) {
            exempted.push(ExemptedHit {
                rule_id: rule.id.to_string(),
                path: path.to_string(),
                line,
                owner: entry.owner.clone(),
                reason: entry.reason.clone(),
            });
            return;
        }
        let message = format!(
            "命中红线规则 {}（{}）：{}",
            rule.id,
            rule.severity.label_zh(),
            rule.title
        );
        violations.push(Violation {
            rule_id: rule.id.to_string(),
            rule_kind: rule.kind,
            severity: rule.severity,
            path: path.to_string(),
            line,
            column,
            snippet: truncate_chars(raw_line.trim(), 120),
            message,
            remediation: rule.remediation.to_string(),
        });
    }
}

pub fn evaluate_gate_exit(
    blocker_count: usize,
    error_count: usize,
    warning_count: usize,
    fail_on_warning: bool,
) -> GateExitDecision {
    if blocker_count > 0 || error_count > 0 {
        GateExitDecision::FailWithViolations
    } else if fail_on_warning && warning_count > 0 {
        GateExitDecision::FailWithWarnings
    } else {
        GateExitDecision::Pass
    }
}

#[derive(Default)]
struct LexerState {
    block_comment_depth: usize,
    in_string: bool,
    raw_string_hashes: Option<usize>,
}

struct LineScanResult {
    code_only: String,
    comment_col: Option<usize>,
    opened_block_comment: bool,
    block_comment_col: Option<usize>,
    is_cfg_test_attr: bool,
}

fn scan_line_code_and_comment(line: &str, state: &mut LexerState) -> LineScanResult {
    let bytes = line.as_bytes();
    let mut code = String::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut comment_col = None;
    let mut opened_block_comment = false;
    let mut block_comment_col = None;

    while i < bytes.len() {
        if state.block_comment_depth > 0 {
            if i + 1 < bytes.len()
                && bytes[i] == PAT_COMMENT_BLOCK_START.as_bytes()[0]
                && bytes[i + 1] == PAT_COMMENT_BLOCK_START.as_bytes()[1]
            {
                state.block_comment_depth += 1;
                i += 2;
            } else if i + 1 < bytes.len()
                && bytes[i] == PAT_COMMENT_BLOCK_END.as_bytes()[0]
                && bytes[i + 1] == PAT_COMMENT_BLOCK_END.as_bytes()[1]
            {
                state.block_comment_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }

        if let Some(hashes) = state.raw_string_hashes {
            if bytes[i] == b'"' {
                let mut matched = 0usize;
                while matched < hashes
                    && i + 1 + matched < bytes.len()
                    && bytes[i + 1 + matched] == b'#'
                {
                    matched += 1;
                }
                if matched == hashes {
                    state.raw_string_hashes = None;
                    i += 1 + hashes;
                    continue;
                }
            }
            i += 1;
            continue;
        }

        if state.in_string {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                state.in_string = false;
            }
            i += 1;
            continue;
        }

        if i + 1 < bytes.len()
            && bytes[i] == PAT_COMMENT_LINE.as_bytes()[0]
            && bytes[i + 1] == PAT_COMMENT_LINE.as_bytes()[1]
        {
            comment_col = Some(i);
            break;
        }

        if i + 1 < bytes.len()
            && bytes[i] == PAT_COMMENT_BLOCK_START.as_bytes()[0]
            && bytes[i + 1] == PAT_COMMENT_BLOCK_START.as_bytes()[1]
        {
            opened_block_comment = true;
            if block_comment_col.is_none() {
                block_comment_col = Some(i);
            }
            state.block_comment_depth = 1;
            i += 2;
            continue;
        }

        if bytes[i] == b'r'
            && (i == 0 || !is_ident_char(bytes[i - 1]))
            && let Some((hashes, after_quote)) = detect_raw_string_start(bytes, i + 1)
        {
            state.raw_string_hashes = Some(hashes);
            i = after_quote;
            continue;
        }

        if bytes[i] == b'\'' {
            if let Some(next_i) = skip_char_literal(bytes, i) {
                code.push(' ');
                i = next_i;
                continue;
            }
        }

        if bytes[i] == b'"' {
            state.in_string = true;
            code.push(' ');
            i += 1;
            continue;
        }

        if let Some(ch) = line.get(i..).and_then(|s| s.chars().next()) {
            code.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    let is_cfg_test_attr = line.trim_start().starts_with("#[cfg(test)]");
    LineScanResult {
        code_only: code,
        comment_col,
        opened_block_comment,
        block_comment_col,
        is_cfg_test_attr,
    }
}

fn detect_raw_string_start(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut i = start;
    let mut hashes = 0usize;
    while i < bytes.len() && bytes[i] == b'#' {
        hashes += 1;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'"' {
        Some((hashes, i + 1))
    } else {
        None
    }
}

fn skip_char_literal(bytes: &[u8], start: usize) -> Option<usize> {
    if start + 2 >= bytes.len() {
        return None;
    }
    if bytes[start + 1] == b'\\' {
        let mut i = start + 2;
        while i < bytes.len() && i <= start + 10 {
            if bytes[i] == b'\'' {
                return Some(i + 1);
            }
            i += 1;
        }
        None
    } else if bytes[start + 2] == b'\'' {
        Some(start + 3)
    } else {
        None
    }
}

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn find_keyword(code: &str, keyword: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let kw_len = keyword.len();
    let mut search_from = 0usize;
    while let Some(rel) = code.get(search_from..).and_then(|s| s.find(keyword)) {
        let pos = search_from + rel;
        let left_ok = pos == 0 || !is_ident_char(bytes[pos - 1]);
        let right_pos = pos + kw_len;
        let right_ok = right_pos >= bytes.len() || !is_ident_char(bytes[right_pos]);
        if left_ok && right_ok {
            return Some(pos);
        }
        search_from = pos + kw_len;
    }
    None
}

fn find_method_call(code: &str, method: &str) -> Option<usize> {
    let pattern = format!(".{method}");
    let bytes = code.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = code.get(search_from..).and_then(|s| s.find(&pattern)) {
        let pos = search_from + rel;
        let mut after = pos + pattern.len();
        while after < bytes.len() && bytes[after].is_ascii_whitespace() {
            after += 1;
        }
        if after < bytes.len() && bytes[after] == b'(' {
            return Some(pos + 1);
        }
        search_from = pos + pattern.len();
    }
    None
}

fn find_macro_call(code: &str, macro_with_bang: &str) -> Option<usize> {
    let bytes = code.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = code
        .get(search_from..)
        .and_then(|s| s.find(macro_with_bang))
    {
        let pos = search_from + rel;
        let left_ok = pos == 0 || !is_ident_char(bytes[pos - 1]);
        if left_ok {
            return Some(pos);
        }
        search_from = pos + macro_with_bang.len();
    }
    None
}

fn validate_and_normalize_file_path(path: &str) -> Result<String, AuditError> {
    let normalized = normalize_path(path);
    if normalized.is_empty() {
        return Err(AuditError::EmptyFilePath);
    }
    if normalized.starts_with('/')
        || normalized
            .split('/')
            .any(|seg| seg == ".." || seg.is_empty())
    {
        return Err(AuditError::InvalidPath {
            path: path.to_string(),
        });
    }
    Ok(normalized)
}

fn normalize_path(path: &str) -> String {
    let trimmed = path.trim().replace('\\', "/");
    trimmed
        .strip_prefix("./")
        .unwrap_or(&trimmed)
        .trim_end_matches('/')
        .to_string()
}

fn is_test_source_path(path: &str) -> bool {
    let normalized = normalize_path(path);
    normalized.ends_with("/tests.rs")
        || normalized == "tests.rs"
        || normalized.contains("/tests/")
        || normalized.starts_with("tests/")
        || normalized.ends_with("_tests.rs")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn push_json_kv_str(out: &mut String, key: &str, value: &str, is_first: bool) {
    if !is_first {
        out.push(',');
    }
    push_json_str(out, key);
    out.push(':');
    push_json_str(out, value);
}

fn push_json_kv_u64(out: &mut String, key: &str, value: u64, is_first: bool) {
    if !is_first {
        out.push(',');
    }
    push_json_str(out, key);
    out.push(':');
    out.push_str(&value.to_string());
}

fn push_json_kv_i64(out: &mut String, key: &str, value: i64, is_first: bool) {
    if !is_first {
        out.push(',');
    }
    push_json_str(out, key);
    out.push(':');
    out.push_str(&value.to_string());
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
