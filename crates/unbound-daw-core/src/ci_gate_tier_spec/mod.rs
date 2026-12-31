use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const DEFAULT_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_POLICY_ID: &str = "unbound-daw-ci-gate-tier-v1";
pub const DEFAULT_VISUAL_MANIFEST_PATH: &str = ".github/visual-manifest.toml";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GatePathTier {
    Core,
    Dsp,
    Bridge,
    Ui,
    Release,
    DocsOrMeta,
}

impl GatePathTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Dsp => "dsp",
            Self::Bridge => "bridge",
            Self::Ui => "ui",
            Self::Release => "release",
            Self::DocsOrMeta => "docs_or_meta",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, GateTierError> {
        match code {
            "core" => Ok(Self::Core),
            "dsp" => Ok(Self::Dsp),
            "bridge" => Ok(Self::Bridge),
            "ui" => Ok(Self::Ui),
            "release" => Ok(Self::Release),
            "docs_or_meta" => Ok(Self::DocsOrMeta),
            other => Err(GateTierError::JsonError(format!(
                "未知路径分级标识：{other}"
            ))),
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Core => "核心模型层",
            Self::Dsp => "数字信号处理层",
            Self::Bridge => "音频与协议桥接层",
            Self::Ui => "界面与视觉表现层",
            Self::Release => "发布与构建配置层",
            Self::DocsOrMeta => "文档与门禁元数据层",
        }
    }

    pub fn requires_visual_by_default(self) -> bool {
        matches!(self, Self::Ui)
    }

    pub fn alternative_gates(self) -> Vec<String> {
        match self {
            Self::Core => vec!["unit_tests".to_string(), "serialization_compat".to_string()],
            Self::Dsp => vec![
                "deterministic_acoustic_gate".to_string(),
                "offline_rt_consistency".to_string(),
            ],
            Self::Bridge => vec![
                "rt_zero_alloc_assert".to_string(),
                "headless_bridge_regression".to_string(),
            ],
            Self::Ui => vec![
                "visual_evidence_step15".to_string(),
                "ui_layout_regression".to_string(),
            ],
            Self::Release => vec![
                "build_matrix_check".to_string(),
                "hakari_workspace_check".to_string(),
            ],
            Self::DocsOrMeta => vec!["metadata_schema_check".to_string()],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DiffChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl DiffChangeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::TypeChanged => "T",
        }
    }

    pub fn from_status_token(token: &str) -> Result<Self, GateTierError> {
        let first = token
            .chars()
            .next()
            .ok_or_else(|| GateTierError::InvalidDiffRange("变更状态码为空".to_string()))?;
        match first {
            'A' => Ok(Self::Added),
            'M' => Ok(Self::Modified),
            'D' => Ok(Self::Deleted),
            'R' => Ok(Self::Renamed),
            'C' => Ok(Self::Copied),
            'T' => Ok(Self::TypeChanged),
            other => Err(GateTierError::InvalidDiffRange(format!(
                "不支持的变更状态码：{other}"
            ))),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiffFileEntry {
    pub kind: DiffChangeKind,
    pub old_path: Option<String>,
    pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreeDotDiffSpec {
    pub base_ref: String,
    pub head_ref: String,
    pub entries: Vec<DiffFileEntry>,
}

impl ThreeDotDiffSpec {
    pub fn range_string(&self) -> String {
        format!("{}...{}", self.base_ref, self.head_ref)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TierPolicyRule {
    pub tier: GatePathTier,
    pub patterns: Vec<String>,
    pub rationale_zh: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogicExemptionEntry {
    pub path: String,
    pub tier_override: GatePathTier,
    pub rationale_zh: String,
    pub issue_ref: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateTierPolicy {
    pub schema_version: u32,
    pub policy_id: String,
    pub rules: Vec<TierPolicyRule>,
    pub exemptions: Vec<LogicExemptionEntry>,
    pub visual_manifest_path: String,
    pub enforce_zero_skip_marker: bool,
}

impl GateTierPolicy {
    pub fn default_daw_policy() -> Self {
        Self {
            schema_version: DEFAULT_SCHEMA_VERSION,
            policy_id: DEFAULT_POLICY_ID.to_string(),
            rules: vec![
                TierPolicyRule {
                    tier: GatePathTier::Core,
                    patterns: vec![concat!("crates/unbound-daw-core/", "**").to_string()],
                    rationale_zh: "核心数据模型与规格层，走单元测试与序列化兼容回归".to_string(),
                },
                TierPolicyRule {
                    tier: GatePathTier::Dsp,
                    patterns: vec![concat!("crates/unbound-daw-dsp/", "**").to_string()],
                    rationale_zh: "音频算法与离线渲染层，走确定性声学门禁校验".to_string(),
                },
                TierPolicyRule {
                    tier: GatePathTier::Bridge,
                    patterns: vec![
                        concat!("crates/unbound-daw-audio/", "**").to_string(),
                        concat!("crates/unbound-daw-mcp/", "**").to_string(),
                        concat!("crates/unbound-daw/src/control/", "**").to_string(),
                        concat!("crates/unbound-daw/src/app/bridge/", "**").to_string(),
                    ],
                    rationale_zh: "实时音频与外部控制桥接层，走零分配断言与无头回归".to_string(),
                },
                TierPolicyRule {
                    tier: GatePathTier::Ui,
                    patterns: vec![
                        concat!("crates/unbound-daw/src/views/", "**").to_string(),
                        concat!("crates/unbound-daw/src/theme/", "**").to_string(),
                        concat!("crates/unbound-daw/src/", "*.rs").to_string(),
                        concat!("crates/unbound-daw/src/app/", "**").to_string(),
                        concat!(".github/visual-scenarios/", "**").to_string(),
                        ".github/visual-manifest.toml".to_string(),
                    ],
                    rationale_zh: "界面视图与视觉场景清单，默认强制执行视觉证据门禁".to_string(),
                },
                TierPolicyRule {
                    tier: GatePathTier::Release,
                    patterns: vec![
                        ".github/workflows/release.yml".to_string(),
                        ".pengj-templates/release.toml".to_string(),
                        "Cargo.toml".to_string(),
                        "Cargo.lock".to_string(),
                        ".config/hakari.toml".to_string(),
                        ".config/nextest.toml".to_string(),
                    ],
                    rationale_zh: "工作区与发布流水线配置，走构建矩阵与依赖图校验".to_string(),
                },
                TierPolicyRule {
                    tier: GatePathTier::DocsOrMeta,
                    patterns: vec![
                        concat!("docs/", "**").to_string(),
                        "*.md".to_string(),
                        ".github/workflows/gate.yml".to_string(),
                        ".pengj-templates/gate.toml".to_string(),
                    ],
                    rationale_zh: "文档与门禁元数据文件，不触发渲染截图门禁".to_string(),
                },
            ],
            exemptions: vec![LogicExemptionEntry {
                path: "crates/unbound-daw/src/views/shortcuts.rs".to_string(),
                tier_override: GatePathTier::Core,
                rationale_zh: "快捷键绑定映射为纯逻辑模块，不包含直接绘制与布局代码".to_string(),
                issue_ref: "#1703".to_string(),
                enabled: true,
            }],
            visual_manifest_path: DEFAULT_VISUAL_MANIFEST_PATH.to_string(),
            enforce_zero_skip_marker: true,
        }
    }

    pub fn validate(&self) -> Result<(), GateTierError> {
        if self.schema_version == 0 {
            return Err(GateTierError::InvalidPolicy(
                "策略版本号必须大于零".to_string(),
            ));
        }
        if self.policy_id.trim().is_empty() {
            return Err(GateTierError::InvalidPolicy("策略标识不能为空".to_string()));
        }
        if self.rules.is_empty() {
            return Err(GateTierError::InvalidPolicy(
                "策略规则列表不能为空".to_string(),
            ));
        }
        let _ = normalize_repo_path(&self.visual_manifest_path)?;
        let mut seen_exemptions = BTreeSet::new();
        for entry in &self.exemptions {
            let norm = normalize_repo_path(&entry.path)?;
            if !seen_exemptions.insert(norm.clone()) {
                return Err(GateTierError::InvalidPolicy(format!(
                    "存在重复的纯逻辑豁免路径：{norm}"
                )));
            }
            if entry.rationale_zh.trim().is_empty() {
                return Err(GateTierError::InvalidPolicy(format!(
                    "豁免路径缺少中文理由：{norm}"
                )));
            }
            if entry.issue_ref.trim().is_empty() {
                return Err(GateTierError::InvalidPolicy(format!(
                    "豁免路径缺少关联议题编号：{norm}"
                )));
            }
            if entry.tier_override == GatePathTier::Ui {
                return Err(GateTierError::InvalidPolicy(format!(
                    "豁免路径的目标分级不能仍为界面层：{norm}"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClassifiedPathResult {
    pub path: String,
    pub raw_tier: GatePathTier,
    pub effective_tier: GatePathTier,
    pub exempted: bool,
    pub exemption_rationale_zh: Option<String>,
    pub triggers_visual_gate: bool,
    pub alternative_gates: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateTierAuditReport {
    pub schema_version: u32,
    pub policy_id: String,
    pub diff_range: String,
    pub total_files: usize,
    pub tier_counts: BTreeMap<String, usize>,
    pub visual_gate_required: bool,
    pub matched_ui_paths: Vec<String>,
    pub exempted_logic_paths: Vec<String>,
    pub required_alternative_gates: Vec<String>,
    pub classified_files: Vec<ClassifiedPathResult>,
    pub report_digest_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GateTierError {
    InvalidDiffRange(String),
    InvalidPath(String),
    ForbiddenSkipMarker(String),
    InvalidPolicy(String),
    JsonError(String),
}

impl fmt::Display for GateTierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDiffRange(msg) => write!(f, "三点差异范围无效：{msg}"),
            Self::InvalidPath(msg) => write!(f, "仓库路径无效：{msg}"),
            Self::ForbiddenSkipMarker(msg) => write!(f, "检测到禁止的视觉门禁跳过标记：{msg}"),
            Self::InvalidPolicy(msg) => write!(f, "分级策略无效：{msg}"),
            Self::JsonError(msg) => write!(f, "JSON 编解码失败：{msg}"),
        }
    }
}

impl Error for GateTierError {}

pub fn normalize_repo_path(raw: &str) -> Result<String, GateTierError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GateTierError::InvalidPath("路径不能为空".to_string()));
    }
    let replaced = trimmed.replace('\\', "/");
    if replaced.starts_with('/') {
        return Err(GateTierError::InvalidPath(format!(
            "不允许绝对路径：{replaced}"
        )));
    }
    let mut parts = Vec::new();
    for segment in replaced.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(GateTierError::InvalidPath(format!(
                "不允许路径穿越片段：{replaced}"
            )));
        }
        parts.push(segment);
    }
    if parts.is_empty() {
        return Err(GateTierError::InvalidPath("归一化后路径为空".to_string()));
    }
    Ok(parts.join("/"))
}

pub fn parse_diff_range_spec(raw: &str) -> Result<(String, String), GateTierError> {
    let trimmed = raw.trim();
    let Some((base, head)) = trimmed.split_once("...") else {
        if trimmed.contains("..") {
            return Err(GateTierError::InvalidDiffRange(format!(
                "必须使用三点差异语法 base...head，拒绝两点范围：{trimmed}"
            )));
        }
        return Err(GateTierError::InvalidDiffRange(format!(
            "缺少三点分隔符：{trimmed}"
        )));
    };
    if head.contains("...") {
        return Err(GateTierError::InvalidDiffRange(format!(
            "包含多余的三点分隔符：{trimmed}"
        )));
    }
    let base_ref = base.trim();
    let head_ref = head.trim();
    if base_ref.is_empty() || head_ref.is_empty() {
        return Err(GateTierError::InvalidDiffRange(format!(
            "基线或目标引用为空：{trimmed}"
        )));
    }
    Ok((base_ref.to_string(), head_ref.to_string()))
}

pub fn parse_name_status_lines(
    diff_range: &str,
    name_status: &str,
) -> Result<ThreeDotDiffSpec, GateTierError> {
    let (base_ref, head_ref) = parse_diff_range_spec(diff_range)?;
    let mut entries = Vec::new();
    for line in name_status.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = if trimmed.contains('\t') {
            trimmed.split('\t').collect()
        } else {
            trimmed.split_whitespace().collect()
        };
        if cols.len() < 2 {
            return Err(GateTierError::InvalidDiffRange(format!(
                "差异行缺少路径列：{trimmed}"
            )));
        }
        let kind = DiffChangeKind::from_status_token(cols[0])?;
        let entry = match kind {
            DiffChangeKind::Renamed | DiffChangeKind::Copied => {
                if cols.len() < 3 {
                    return Err(GateTierError::InvalidDiffRange(format!(
                        "重命名或复制记录缺少目标路径：{trimmed}"
                    )));
                }
                DiffFileEntry {
                    kind,
                    old_path: Some(normalize_repo_path(cols[1])?),
                    path: normalize_repo_path(cols[2])?,
                }
            }
            _ => DiffFileEntry {
                kind,
                old_path: None,
                path: normalize_repo_path(cols[1])?,
            },
        };
        entries.push(entry);
    }
    Ok(ThreeDotDiffSpec {
        base_ref,
        head_ref,
        entries,
    })
}

pub fn contains_forbidden_skip_marker(text: &str) -> bool {
    let needle = concat!("[skip-", "visual");
    let lower = text.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find(needle) {
        let after_idx = search_from + pos + needle.len();
        if lower[after_idx..].contains(']') {
            return true;
        }
        search_from = after_idx;
    }
    false
}

pub fn match_glob_pattern(pattern: &str, path: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix(concat!("/", "**")) {
        if path == prefix {
            return true;
        }
        return path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'));
    }
    if let Some(ext) = pattern.strip_prefix("*.") {
        return !path.contains('/') && path.ends_with(&format!(".{ext}"));
    }
    if let Some((dir, suffix)) = pattern.split_once(concat!("/", "*.")) {
        let Some(rest) = path.strip_prefix(dir) else {
            return false;
        };
        let Some(file_name) = rest.strip_prefix('/') else {
            return false;
        };
        return !file_name.contains('/') && file_name.ends_with(&format!(".{suffix}"));
    }
    pattern == path
}

fn classify_single_path(
    policy: &GateTierPolicy,
    raw_path: &str,
) -> Result<ClassifiedPathResult, GateTierError> {
    let path = normalize_repo_path(raw_path)?;
    let mut raw_tier = GatePathTier::DocsOrMeta;
    let mut matched = false;
    for rule in &policy.rules {
        if rule.patterns.iter().any(|p| match_glob_pattern(p, &path)) {
            if !matched {
                raw_tier = rule.tier;
                matched = true;
            } else if rule.tier == GatePathTier::Bridge && raw_tier == GatePathTier::Ui {
                raw_tier = GatePathTier::Bridge;
            } else if rule.tier == GatePathTier::Ui && raw_tier != GatePathTier::Bridge {
                raw_tier = GatePathTier::Ui;
            }
        }
    }

    let mut effective_tier = raw_tier;
    let mut exempted = false;
    let mut exemption_rationale_zh = None;

    for ex in &policy.exemptions {
        if !ex.enabled {
            continue;
        }
        if normalize_repo_path(&ex.path)? == path && raw_tier == GatePathTier::Ui {
            effective_tier = ex.tier_override;
            exempted = true;
            exemption_rationale_zh = Some(ex.rationale_zh.clone());
            break;
        }
    }

    let triggers_visual_gate = effective_tier.requires_visual_by_default();
    let alternative_gates = effective_tier.alternative_gates();
    Ok(ClassifiedPathResult {
        path,
        raw_tier,
        effective_tier,
        exempted,
        exemption_rationale_zh,
        triggers_visual_gate,
        alternative_gates,
    })
}

pub fn evaluate_changeset(
    policy: &GateTierPolicy,
    diff: &ThreeDotDiffSpec,
    commit_and_pr_texts: &[&str],
) -> Result<GateTierAuditReport, GateTierError> {
    policy.validate()?;
    let _ = parse_diff_range_spec(&diff.range_string())?;
    if policy.enforce_zero_skip_marker {
        for text in commit_and_pr_texts {
            if contains_forbidden_skip_marker(text) {
                return Err(GateTierError::ForbiddenSkipMarker(
                    "提交说明或合并请求文本中包含被禁止的跳过标记".to_string(),
                ));
            }
        }
    }

    let mut candidate_paths = BTreeSet::new();
    for entry in &diff.entries {
        if let Some(old) = &entry.old_path {
            candidate_paths.insert(normalize_repo_path(old)?);
        }
        candidate_paths.insert(normalize_repo_path(&entry.path)?);
    }

    let mut tier_counts = BTreeMap::new();
    let mut matched_ui_paths = Vec::new();
    let mut exempted_logic_paths = Vec::new();
    let mut alt_gate_set = BTreeSet::new();
    let mut classified_files = Vec::new();

    for path in candidate_paths {
        let result = classify_single_path(policy, &path)?;
        let key = result.effective_tier.as_str().to_string();
        let count = tier_counts.entry(key).or_insert(0);
        *count += 1;
        if result.triggers_visual_gate {
            matched_ui_paths.push(result.path.clone());
        }
        if result.exempted {
            exempted_logic_paths.push(result.path.clone());
        }
        for gate in &result.alternative_gates {
            alt_gate_set.insert(gate.clone());
        }
        classified_files.push(result);
    }

    let visual_gate_required = !matched_ui_paths.is_empty();
    let required_alternative_gates: Vec<String> = alt_gate_set.into_iter().collect();

    let mut report = GateTierAuditReport {
        schema_version: policy.schema_version,
        policy_id: policy.policy_id.clone(),
        diff_range: diff.range_string(),
        total_files: classified_files.len(),
        tier_counts,
        visual_gate_required,
        matched_ui_paths,
        exempted_logic_paths,
        required_alternative_gates,
        classified_files,
        report_digest_hex: String::new(),
    };
    let canonical = report.canonical_body_json();
    report.report_digest_hex = fnv1a_64_hex(canonical.as_bytes());
    Ok(report)
}

fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_write_string_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&json_escape(item));
    }
    out.push(']');
    out
}

impl ClassifiedPathResult {
    fn to_json(&self) -> String {
        let rationale = match &self.exemption_rationale_zh {
            Some(v) => json_escape(v),
            None => "null".to_string(),
        };
        format!(
            "{{\"alternative_gates\":{},\"effective_tier\":{},\"exempted\":{},\"exemption_rationale_zh\":{},\"path\":{},\"raw_tier\":{},\"triggers_visual_gate\":{}}}",
            json_write_string_array(&self.alternative_gates),
            json_escape(self.effective_tier.as_str()),
            self.exempted,
            rationale,
            json_escape(&self.path),
            json_escape(self.raw_tier.as_str()),
            self.triggers_visual_gate
        )
    }
}

impl GateTierAuditReport {
    fn canonical_body_json(&self) -> String {
        let mut counts_json = String::from("{");
        for (idx, (k, v)) in self.tier_counts.iter().enumerate() {
            if idx > 0 {
                counts_json.push(',');
            }
            counts_json.push_str(&json_escape(k));
            counts_json.push(':');
            counts_json.push_str(&v.to_string());
        }
        counts_json.push('}');

        let mut files_json = String::from("[");
        for (idx, item) in self.classified_files.iter().enumerate() {
            if idx > 0 {
                files_json.push(',');
            }
            files_json.push_str(&item.to_json());
        }
        files_json.push(']');

        format!(
            "\"classified_files\":{},\"diff_range\":{},\"exempted_logic_paths\":{},\"matched_ui_paths\":{},\"policy_id\":{},\"required_alternative_gates\":{},\"schema_version\":{},\"tier_counts\":{},\"total_files\":{},\"visual_gate_required\":{}",
            files_json,
            json_escape(&self.diff_range),
            json_write_string_array(&self.exempted_logic_paths),
            json_write_string_array(&self.matched_ui_paths),
            json_escape(&self.policy_id),
            json_write_string_array(&self.required_alternative_gates),
            self.schema_version,
            counts_json,
            self.total_files,
            self.visual_gate_required
        )
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{{0},\"report_digest_hex\":{1}}}",
            self.canonical_body_json(),
            json_escape(&self.report_digest_hex)
        )
    }

    pub fn verify_digest(&self) -> bool {
        let expected = fnv1a_64_hex(self.canonical_body_json().as_bytes());
        self.report_digest_hex == expected
    }

    pub fn from_json(input: &str) -> Result<Self, GateTierError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_value()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(GateTierError::JsonError(
                "JSON 末尾存在多余字符".to_string(),
            ));
        }
        let obj = value.as_object()?;
        let schema_version_u64 = get_required_u64(obj, "schema_version")?;
        let schema_version = u32::try_from(schema_version_u64)
            .map_err(|_| GateTierError::JsonError("schema_version 超出范围".to_string()))?;
        let policy_id = get_required_string(obj, "policy_id")?;
        let diff_range = get_required_string(obj, "diff_range")?;
        let total_files_u64 = get_required_u64(obj, "total_files")?;
        let total_files = usize::try_from(total_files_u64)
            .map_err(|_| GateTierError::JsonError("total_files 超出范围".to_string()))?;
        let visual_gate_required = get_required_bool(obj, "visual_gate_required")?;
        let matched_ui_paths = get_required_string_array(obj, "matched_ui_paths")?;
        let exempted_logic_paths = get_required_string_array(obj, "exempted_logic_paths")?;
        let required_alternative_gates =
            get_required_string_array(obj, "required_alternative_gates")?;
        let report_digest_hex = get_required_string(obj, "report_digest_hex")?;

        let counts_obj = obj
            .get("tier_counts")
            .ok_or_else(|| GateTierError::JsonError("缺少字段 tier_counts".to_string()))?
            .as_object()?;
        let mut tier_counts = BTreeMap::new();
        for (k, v) in counts_obj {
            let n = v.as_u64()?;
            let c = usize::try_from(n)
                .map_err(|_| GateTierError::JsonError("tier_counts 数值超出范围".to_string()))?;
            tier_counts.insert(k.clone(), c);
        }

        let files_arr = obj
            .get("classified_files")
            .ok_or_else(|| GateTierError::JsonError("缺少字段 classified_files".to_string()))?
            .as_array()?;
        let mut classified_files = Vec::with_capacity(files_arr.len());
        for item in files_arr {
            let item_obj = item.as_object()?;
            let path = get_required_string(item_obj, "path")?;
            let raw_tier = GatePathTier::from_code(&get_required_string(item_obj, "raw_tier")?)?;
            let effective_tier =
                GatePathTier::from_code(&get_required_string(item_obj, "effective_tier")?)?;
            let exempted = get_required_bool(item_obj, "exempted")?;
            let exemption_rationale_zh = match item_obj.get("exemption_rationale_zh") {
                Some(JsonValue::Null) | None => None,
                Some(v) => Some(v.as_string()?.to_string()),
            };
            let triggers_visual_gate = get_required_bool(item_obj, "triggers_visual_gate")?;
            let alternative_gates = get_required_string_array(item_obj, "alternative_gates")?;
            classified_files.push(ClassifiedPathResult {
                path,
                raw_tier,
                effective_tier,
                exempted,
                exemption_rationale_zh,
                triggers_visual_gate,
                alternative_gates,
            });
        }

        let report = Self {
            schema_version,
            policy_id,
            diff_range,
            total_files,
            tier_counts,
            visual_gate_required,
            matched_ui_paths,
            exempted_logic_paths,
            required_alternative_gates,
            classified_files,
            report_digest_hex,
        };
        if !report.verify_digest() {
            return Err(GateTierError::JsonError("审计报告摘要校验失败".to_string()));
        }
        Ok(report)
    }
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn as_object(&self) -> Result<&BTreeMap<String, JsonValue>, GateTierError> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(GateTierError::JsonError("期望 JSON 对象".to_string())),
        }
    }

    fn as_array(&self) -> Result<&[JsonValue], GateTierError> {
        match self {
            Self::Array(arr) => Ok(arr),
            _ => Err(GateTierError::JsonError("期望 JSON 数组".to_string())),
        }
    }

    fn as_string(&self) -> Result<&str, GateTierError> {
        match self {
            Self::String(s) => Ok(s),
            _ => Err(GateTierError::JsonError("期望 JSON 字符串".to_string())),
        }
    }

    fn as_bool(&self) -> Result<bool, GateTierError> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err(GateTierError::JsonError("期望 JSON 布尔值".to_string())),
        }
    }

    fn as_u64(&self) -> Result<u64, GateTierError> {
        match self {
            Self::Number(n) => Ok(*n),
            _ => Err(GateTierError::JsonError("期望非负 JSON 整数".to_string())),
        }
    }
}

fn get_required_string(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<String, GateTierError> {
    obj.get(key)
        .ok_or_else(|| GateTierError::JsonError(format!("缺少必填字段：{key}")))?
        .as_string()
        .map(str::to_string)
}

fn get_required_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, GateTierError> {
    obj.get(key)
        .ok_or_else(|| GateTierError::JsonError(format!("缺少必填字段：{key}")))?
        .as_bool()
}

fn get_required_u64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, GateTierError> {
    obj.get(key)
        .ok_or_else(|| GateTierError::JsonError(format!("缺少必填字段：{key}")))?
        .as_u64()
}

fn get_required_string_array(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Vec<String>, GateTierError> {
    let arr = obj
        .get(key)
        .ok_or_else(|| GateTierError::JsonError(format!("缺少必填字段：{key}")))?
        .as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        out.push(v.as_string()?.to_string());
    }
    Ok(out)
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

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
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

    fn expect_byte(&mut self, expected: u8, msg: &str) -> Result<(), GateTierError> {
        match self.bump() {
            Some(b) if b == expected => Ok(()),
            _ => Err(GateTierError::JsonError(msg.to_string())),
        }
    }

    fn parse_literal(&mut self, lit: &[u8]) -> Result<(), GateTierError> {
        if self.bytes.len().saturating_sub(self.pos) < lit.len() {
            return Err(GateTierError::JsonError("JSON 字面量不完整".to_string()));
        }
        if &self.bytes[self.pos..self.pos + lit.len()] != lit {
            return Err(GateTierError::JsonError("JSON 字面量无效".to_string()));
        }
        self.pos += lit.len();
        Ok(())
    }

    fn parse_value(&mut self) -> Result<JsonValue, GateTierError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b't') => {
                self.parse_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.parse_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.parse_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'0'..=b'9') => self.parse_u64(),
            Some(_) => Err(GateTierError::JsonError(
                "遇到无法识别的 JSON 字符".to_string(),
            )),
            None => Err(GateTierError::JsonError("JSON 内容意外结束".to_string())),
        }
    }

    fn parse_u64(&mut self) -> Result<JsonValue, GateTierError> {
        let start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| GateTierError::JsonError("JSON 整数编码无效".to_string()))?;
        let n = s
            .parse::<u64>()
            .map_err(|_| GateTierError::JsonError("JSON 整数解析失败".to_string()))?;
        Ok(JsonValue::Number(n))
    }

    fn parse_hex4(&mut self) -> Result<u32, GateTierError> {
        let mut val: u32 = 0;
        for _ in 0..4 {
            let b = self
                .bump()
                .ok_or_else(|| GateTierError::JsonError("Unicode 转义不完整".to_string()))?;
            let digit = match b {
                b'0'..=b'9' => u32::from(b - b'0'),
                b'a'..=b'f' => u32::from(b - b'a' + 10),
                b'A'..=b'F' => u32::from(b - b'A' + 10),
                _ => return Err(GateTierError::JsonError("Unicode 转义字符无效".to_string())),
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, GateTierError> {
        self.expect_byte(b'"', "期望字符串起始引号")?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .bump()
                    .ok_or_else(|| GateTierError::JsonError("字符串转义意外结束".to_string()))?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        let ch = char::from_u32(code).ok_or_else(|| {
                            GateTierError::JsonError("Unicode 码点无效".to_string())
                        })?;
                        out.push(ch);
                    }
                    _ => return Err(GateTierError::JsonError("不支持的转义字符".to_string())),
                }
            } else if b < 0x80 {
                self.pos += 1;
                out.push(b as char);
            } else {
                let rest = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| GateTierError::JsonError("字符串 UTF-8 编码无效".to_string()))?;
                let ch = rest
                    .chars()
                    .next()
                    .ok_or_else(|| GateTierError::JsonError("字符串编码异常".to_string()))?;
                self.pos += ch.len_utf8();
                out.push(ch);
            }
        }
        Err(GateTierError::JsonError("字符串缺少结束引号".to_string()))
    }

    fn parse_array(&mut self) -> Result<JsonValue, GateTierError> {
        self.expect_byte(b'[', "期望数组起始符")?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(GateTierError::JsonError("数组元素分隔符无效".to_string())),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, GateTierError> {
        self.expect_byte(b'{', "期望对象起始符")?;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':', "对象键值缺少冒号")?;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(GateTierError::JsonError("对象字段分隔符无效".to_string())),
            }
        }
    }
}
