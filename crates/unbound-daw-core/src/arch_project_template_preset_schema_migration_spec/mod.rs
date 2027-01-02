use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_A: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_A: u64 = 0x0000_0100_0000_01b3;
const FNV_OFFSET_B: u64 = 0x8422_2325_cbf2_9ce4;
const FNV_PRIME_B: u64 = 0x0000_01b3_0000_0101;
const MIX_A: u64 = 0x9e37_79b9_7f4a_7c15;
const MIX_B: u64 = 0xbf58_476d_1ce4_e5b9;
const MIX_C: u64 = 0x94d0_49bb_1331_11eb;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationSpecError {
    InvalidSemVer(String, String),
    InvalidConstraint(String, String),
    InvalidSpec(String),
    CyclicDependency(Vec<String>),
    DependencyVersionConflict(String, Vec<String>),
    MissingRequiredDependency(String, DependencyKind, String),
    SchemaMismatch(String, String),
    MigrationPathNotFound(SchemaSemVer, SchemaSemVer, String),
    MigrationHopLimitExceeded(usize, usize),
    MigrationStepFailed(String, String),
    PayloadValidationFailed(usize, String),
    RollbackChecksumMismatch(String, String),
}

impl fmt::Display for MigrationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSemVer(raw, r) => write!(f, "语义化版本无效（{}）：{}", raw, r),
            Self::InvalidConstraint(raw, r) => write!(f, "版本约束无效（{}）：{}", raw, r),
            Self::InvalidSpec(msg) => write!(f, "规范定义无效：{}", msg),
            Self::CyclicDependency(path) => write!(f, "检测到循环依赖：{}", path.join(" -> ")),
            Self::DependencyVersionConflict(id, list) => {
                write!(f, "依赖 {} 版本冲突：[{}]", id, list.join("；"))
            }
            Self::MissingRequiredDependency(id, k, c) => {
                write!(f, "缺少必需{} {}（约束 {}）", k.label(), id, c)
            }
            Self::SchemaMismatch(a, b) => write!(f, "Schema 标识不匹配：{} 与 {}", a, b),
            Self::MigrationPathNotFound(a, b, r) => {
                write!(f, "无法求解 {} 到 {} 的升级路径：{}", a, b, r)
            }
            Self::MigrationHopLimitExceeded(h, l) => write!(f, "迁移跳数 {} 超过上限 {}", h, l),
            Self::MigrationStepFailed(id, d) => write!(f, "迁移步骤 {} 失败：{}", id, d),
            Self::PayloadValidationFailed(n, s) => write!(f, "载荷校验失败（{} 项）：{}", n, s),
            Self::RollbackChecksumMismatch(w, a) => {
                write!(f, "原子回滚校验和不匹配：目标 {}，实际 {}", w, a)
            }
        }
    }
}

impl std::error::Error for MigrationSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaSemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub pre_release: Option<String>,
}

impl SchemaSemVer {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            pre_release: None,
        }
    }

    pub fn parse(input: &str) -> Result<Self, MigrationSpecError> {
        let s = input.trim();
        let bad = |m: &str| MigrationSpecError::InvalidSemVer(input.to_string(), m.to_string());
        if s.is_empty() {
            return Err(bad("版本号为空"));
        }
        let no_build = match s.split_once('+') {
            Some((l, m)) if !m.is_empty() => l,
            Some(_) => return Err(bad("构建元数据为空")),
            None => s,
        };
        let (core, pre_release) = match no_build.split_once('-') {
            Some((l, r)) => {
                let bad_pre = r.is_empty()
                    || r.split('.').any(|seg| {
                        let digits = seg.chars().all(|c| c.is_ascii_digit());
                        seg.is_empty()
                            || (seg.len() > 1 && seg.starts_with('0') && digits)
                            || !seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    });
                if bad_pre {
                    return Err(bad("预发布标识非法"));
                }
                (l, Some(r.to_string()))
            }
            None => (no_build, None),
        };
        let p: Vec<&str> = core.split('.').collect();
        if p.len() != 3 {
            return Err(bad("必须由主、次、修订三段组成"));
        }
        let num = |seg: &str, lbl: &str| -> Result<u32, MigrationSpecError> {
            if seg.is_empty() || (seg.len() > 1 && seg.starts_with('0')) {
                return Err(bad(&format!("{}为空或含前导零", lbl)));
            }
            seg.parse::<u32>()
                .map_err(|_| bad(&format!("{}非整数", lbl)))
        };
        let (major, minor, patch) = (
            num(p[0], "主版本号")?,
            num(p[1], "次版本号")?,
            num(p[2], "修订号")?,
        );
        Ok(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }

    pub fn compatibility_with(&self, target: &Self) -> CompatibilityLevel {
        if self == target {
            CompatibilityLevel::Identical
        } else if target < self {
            CompatibilityLevel::DowngradeNotAllowed
        } else if self.major != target.major || (self.major == 0 && self.minor != target.minor) {
            CompatibilityLevel::BreakingMajor
        } else if self.pre_release.is_some() || target.pre_release.is_some() {
            if self.minor == target.minor && self.patch == target.patch {
                CompatibilityLevel::PreReleaseProgression
            } else {
                CompatibilityLevel::PreReleaseMismatch
            }
        } else if self.minor != target.minor {
            CompatibilityLevel::BackwardCompatibleMinor
        } else {
            CompatibilityLevel::PatchCompatible
        }
    }

    fn feed(&self, h: &mut ChecksumState) {
        for v in [self.major, self.minor, self.patch] {
            h.bytes(&v.to_le_bytes());
        }
        h.opt_str(&self.pre_release);
    }
}

impl fmt::Display for SchemaSemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pre_release {
            Some(p) => write!(f, "{}.{}.{}-{}", self.major, self.minor, self.patch, p),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl Ord for SchemaSemVer {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(o.major, o.minor, o.patch))
            .then_with(|| match (&self.pre_release, &o.pre_release) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => {
                    let (av, bv): (Vec<_>, Vec<_>) =
                        (a.split('.').collect(), b.split('.').collect());
                    for (sa, sb) in av.iter().zip(&bv) {
                        let ord = match (sa.parse::<u64>().ok(), sb.parse::<u64>().ok()) {
                            (Some(na), Some(nb)) => na.cmp(&nb),
                            (Some(_), None) => Ordering::Less,
                            (None, Some(_)) => Ordering::Greater,
                            (None, None) => sa.cmp(sb),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    av.len().cmp(&bv.len())
                }
            })
    }
}

impl PartialOrd for SchemaSemVer {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatibilityLevel {
    Identical,
    PatchCompatible,
    BackwardCompatibleMinor,
    PreReleaseProgression,
    PreReleaseMismatch,
    BreakingMajor,
    DowngradeNotAllowed,
}

impl CompatibilityLevel {
    pub fn is_auto_compatible(&self) -> bool {
        use CompatibilityLevel as C;
        matches!(
            self,
            C::Identical | C::PatchCompatible | C::BackwardCompatibleMinor
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionComparator {
    Exact(SchemaSemVer),
    AtLeast(SchemaSemVer),
    Below(SchemaSemVer),
    Caret(SchemaSemVer),
}

impl VersionComparator {
    pub fn matches(&self, v: &SchemaSemVer) -> bool {
        match self {
            Self::Exact(t) => v == t,
            Self::AtLeast(t) => v >= t,
            Self::Below(t) => v < t,
            Self::Caret(b) => {
                let up = match (b.major, b.minor) {
                    (m, _) if m > 0 => SchemaSemVer::new(m.saturating_add(1), 0, 0),
                    (_, n) if n > 0 => SchemaSemVer::new(0, n.saturating_add(1), 0),
                    _ => SchemaSemVer::new(0, 0, b.patch.saturating_add(1)),
                };
                v >= b && v < &up
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionConstraint {
    pub comparators: Vec<VersionComparator>,
}

impl VersionConstraint {
    pub fn parse(expr: &str) -> Result<Self, MigrationSpecError> {
        use VersionComparator as C;
        let s = expr.trim();
        let bad = |m: &str| MigrationSpecError::InvalidConstraint(expr.to_string(), m.to_string());
        if s.is_empty() {
            return Err(bad("约束为空"));
        }
        let mut comparators = Vec::new();
        for tok in s.split(',') {
            let p = tok.trim();
            if p.is_empty() {
                return Err(bad("存在空子约束"));
            }
            let c = if let Some(r) = p.strip_prefix(">=") {
                C::AtLeast(SchemaSemVer::parse(r)?)
            } else if let Some(r) = p.strip_prefix('^') {
                C::Caret(SchemaSemVer::parse(r)?)
            } else if let Some(r) = p.strip_prefix('<') {
                C::Below(SchemaSemVer::parse(r)?)
            } else if let Some(r) = p.strip_prefix('=') {
                C::Exact(SchemaSemVer::parse(r)?)
            } else {
                C::Exact(SchemaSemVer::parse(p)?)
            };
            comparators.push(c);
        }
        Ok(Self { comparators })
    }

    pub fn matches(&self, version: &SchemaSemVer) -> bool {
        self.comparators.iter().all(|c| c.matches(version))
    }
}

impl fmt::Display for VersionConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, c) in self.comparators.iter().enumerate() {
            if i > 0 {
                write!(f, ",")?;
            }
            match c {
                VersionComparator::Exact(v) => write!(f, "={}", v)?,
                VersionComparator::AtLeast(v) => write!(f, ">={}", v)?,
                VersionComparator::Below(v) => write!(f, "<{}", v)?,
                VersionComparator::Caret(v) => write!(f, "^{}", v)?,
            }
        }
        Ok(())
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactKind {
    ProjectTemplate = 1,
    PresetBank = 2,
    TrackChainPreset = 3,
    InstrumentPatch = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Integer,
    Float,
    Boolean,
    Text,
    AssetRef,
}

impl FieldType {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Integer => "整数",
            Self::Float => "浮点数",
            Self::Boolean => "布尔值",
            Self::Text => "文本",
            Self::AssetRef => "资源引用",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Text(String),
    AssetRef(String),
}

impl FieldValue {
    pub fn matches_type(&self, required: FieldType) -> bool {
        match (self, required) {
            (Self::Integer(_), FieldType::Integer)
            | (Self::Boolean(_), FieldType::Boolean)
            | (Self::Text(_), FieldType::Text) => true,
            (Self::Float(v), FieldType::Float) => v.is_finite(),
            (Self::AssetRef(s), FieldType::AssetRef) => !s.trim().is_empty(),
            _ => false,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Integer(v) => Some(*v as f64),
            Self::Float(v) if v.is_finite() => Some(*v),
            _ => None,
        }
    }

    fn feed(&self, h: &mut ChecksumState) {
        match self {
            Self::Integer(v) => h.tag_bytes(1, &v.to_le_bytes()),
            Self::Float(v) => {
                let bits = (if *v == 0.0 { 0.0_f64 } else { *v }).to_bits();
                h.tag_bytes(2, &bits.to_le_bytes());
            }
            Self::Boolean(b) => h.tag_bytes(3, &[u8::from(*b)]),
            Self::Text(s) => h.tag_str(4, s),
            Self::AssetRef(s) => h.tag_str(5, s),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSchemaSpec {
    pub name: String,
    pub field_type: FieldType,
    pub required: bool,
    pub default_value: Option<FieldValue>,
    pub introduced_in: SchemaSemVer,
    pub deprecated_in: Option<SchemaSemVer>,
    pub replacement_field: Option<String>,
    pub min_numeric: Option<f64>,
    pub max_numeric: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownFieldPolicy {
    StrictReject,
    PreserveForForwardCompat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchemaDefinition {
    pub schema_id: String,
    pub version: SchemaSemVer,
    pub artifact_kind: ArtifactKind,
    pub unknown_field_policy: UnknownFieldPolicy,
    pub fields: BTreeMap<String, FieldSchemaSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FieldCompatSeverity {
    Info,
    Warning,
    Breaking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldCompatIssue {
    pub field_name: String,
    pub severity: FieldCompatSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldCompatReport {
    pub older_version: SchemaSemVer,
    pub newer_version: SchemaSemVer,
    pub backward_compatible: bool,
    pub issues: Vec<FieldCompatIssue>,
}

pub fn check_schema_evolution(
    older: &SchemaDefinition,
    newer: &SchemaDefinition,
) -> Result<FieldCompatReport, MigrationSpecError> {
    use FieldCompatSeverity as S;
    if older.schema_id != newer.schema_id {
        let (a, b) = (older.schema_id.clone(), newer.schema_id.clone());
        return Err(MigrationSpecError::SchemaMismatch(a, b));
    }
    let mut issues = Vec::new();
    let mut add = |f: &str, s, m| {
        issues.push(FieldCompatIssue {
            field_name: f.to_string(),
            severity: s,
            message: m,
        });
    };
    for (n, o) in &older.fields {
        let Some(nw) = newer.fields.get(n) else {
            let sev = if o.required { S::Breaking } else { S::Warning };
            add(n, sev, format!("旧版字段 {} 已移除", n));
            continue;
        };
        if o.field_type != nw.field_type {
            let (a, b) = (o.field_type.label(), nw.field_type.label());
            add(
                n,
                S::Breaking,
                format!("字段 {} 类型由 {} 变为 {}", n, a, b),
            );
        }
        if !o.required && nw.required && nw.default_value.is_none() {
            add(n, S::Breaking, format!("字段 {} 收紧为必填且缺少默认值", n));
        }
        if let (Some(a), Some(b)) = (o.min_numeric, nw.min_numeric)
            && b > a
        {
            add(
                n,
                S::Breaking,
                format!("字段 {} 下界由 {} 收窄至 {}", n, a, b),
            );
        }
        if let (Some(a), Some(b)) = (o.max_numeric, nw.max_numeric)
            && b < a
        {
            add(
                n,
                S::Breaking,
                format!("字段 {} 上界由 {} 收窄至 {}", n, a, b),
            );
        }
        if o.deprecated_in.is_none()
            && let Some(v) = &nw.deprecated_in
        {
            add(n, S::Warning, format!("字段 {} 自 {} 起废弃", n, v));
        }
    }
    for (n, nw) in &newer.fields {
        if !older.fields.contains_key(n) {
            if nw.required && nw.default_value.is_none() {
                add(n, S::Breaking, format!("新增必填字段 {} 缺少默认值", n));
            } else {
                add(n, S::Info, format!("向后兼容新增字段 {}", n));
            }
        }
    }
    Ok(FieldCompatReport {
        older_version: older.version.clone(),
        newer_version: newer.version.clone(),
        backward_compatible: !issues.iter().any(|i| i.severity == S::Breaking),
        issues,
    })
}

pub fn validate_payload(
    schema: &SchemaDefinition,
    fields: &BTreeMap<String, FieldValue>,
    unknown_fields: &BTreeMap<String, FieldValue>,
) -> Vec<FieldCompatIssue> {
    use FieldCompatSeverity as S;
    let mut issues = Vec::new();
    let mut add = |f: &str, s, m| {
        issues.push(FieldCompatIssue {
            field_name: f.to_string(),
            severity: s,
            message: m,
        });
    };
    for (n, spec) in &schema.fields {
        let Some(val) = fields.get(n) else {
            if spec.required && spec.default_value.is_none() {
                add(n, S::Breaking, format!("缺少必填字段 {}", n));
            }
            continue;
        };
        if !val.matches_type(spec.field_type) {
            add(n, S::Breaking, format!("字段 {} 类型不匹配", n));
        }
        if let Some(num) = val.as_f64() {
            if let Some(lo) = spec.min_numeric
                && num < lo
            {
                add(
                    n,
                    S::Breaking,
                    format!("字段 {} 数值 {} 低于下界 {}", n, num, lo),
                );
            }
            if let Some(hi) = spec.max_numeric
                && num > hi
            {
                add(
                    n,
                    S::Breaking,
                    format!("字段 {} 数值 {} 超过上界 {}", n, num, hi),
                );
            }
        }
        if let Some(dv) = &spec.deprecated_in
            && &schema.version >= dv
        {
            add(n, S::Warning, format!("载荷仍在使用废弃字段 {}", n));
        }
    }
    let strict = schema.unknown_field_policy == UnknownFieldPolicy::StrictReject;
    for k in fields.keys().filter(|k| !schema.fields.contains_key(*k)) {
        if strict {
            add(k, S::Breaking, format!("严格模式禁止未知字段 {}", k));
        } else {
            add(k, S::Info, format!("保留前向兼容字段 {}", k));
        }
    }
    if strict {
        for k in unknown_fields.keys() {
            add(k, S::Breaking, format!("严格模式禁止透传扩展字段 {}", k));
        }
    }
    issues
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    AudioPlugin = 1,
    SamplePack = 2,
    ImpulseResponse = 3,
    SubTemplate = 4,
}

impl DependencyKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::AudioPlugin => "音频插件",
            Self::SamplePack => "采样音色包",
            Self::ImpulseResponse => "卷积脉冲响应",
            Self::SubTemplate => "子工程模板",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DependencySpec {
    pub dep_id: String,
    pub kind: DependencyKind,
    pub version_constraint: VersionConstraint,
    pub optional: bool,
    pub fallback_profile: Option<String>,
    pub captured_params: BTreeMap<String, FieldValue>,
}

impl DependencySpec {
    fn feed(&self, h: &mut ChecksumState) {
        h.str_val(&self.dep_id);
        h.byte(self.kind as u8);
        h.str_val(&self.version_constraint.to_string());
        h.byte(u8::from(self.optional));
        h.opt_str(&self.fallback_profile);
        h.field_map(&self.captured_params);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DependencyNode {
    pub node_id: String,
    pub kind: DependencyKind,
    pub version: SchemaSemVer,
    pub requires: Vec<DependencySpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyResolution {
    pub load_order: Vec<String>,
    pub external_requirements: BTreeMap<String, Vec<VersionConstraint>>,
}

#[derive(Debug, Clone, Default)]
pub struct DependencyGraph {
    nodes: BTreeMap<String, DependencyNode>,
}

impl DependencyGraph {
    pub fn add_node(&mut self, node: DependencyNode) -> Result<(), MigrationSpecError> {
        if node.node_id.trim().is_empty() || self.nodes.contains_key(&node.node_id) {
            let msg = format!("依赖节点无效或重复：{}", node.node_id);
            return Err(MigrationSpecError::InvalidSpec(msg));
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn resolve(&self) -> Result<DependencyResolution, MigrationSpecError> {
        let mut indeg: BTreeMap<String, usize> =
            self.nodes.keys().map(|k| (k.clone(), 0)).collect();
        let mut rev: BTreeMap<String, Vec<String>> =
            self.nodes.keys().map(|k| (k.clone(), Vec::new())).collect();
        let mut ext: BTreeMap<String, Vec<VersionConstraint>> = BTreeMap::new();

        for (nid, node) in &self.nodes {
            let mut seen = BTreeSet::new();
            for req in &node.requires {
                if let Some(t) = self.nodes.get(&req.dep_id) {
                    if !req.version_constraint.matches(&t.version) {
                        let d = vec![
                            format!("节点 {} 要求 {}", nid, req.version_constraint),
                            format!("已锁定版本 {}", t.version),
                        ];
                        return Err(MigrationSpecError::DependencyVersionConflict(
                            req.dep_id.clone(),
                            d,
                        ));
                    }
                    if seen.insert(req.dep_id.clone()) {
                        if let Some(d) = indeg.get_mut(nid) {
                            *d += 1;
                        }
                        if let Some(l) = rev.get_mut(&req.dep_id) {
                            l.push(nid.clone());
                        }
                    }
                } else {
                    ext.entry(req.dep_id.clone())
                        .or_default()
                        .push(req.version_constraint.clone());
                }
            }
        }

        let mut ready: BTreeSet<String> = indeg
            .iter()
            .filter_map(|(id, &d)| (d == 0).then(|| id.clone()))
            .collect();
        let mut load_order = Vec::with_capacity(self.nodes.len());
        while let Some(cur) = ready.pop_first() {
            load_order.push(cur.clone());
            for child in rev.get(&cur).into_iter().flatten() {
                if let Some(d) = indeg.get_mut(child) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        ready.insert(child.clone());
                    }
                }
            }
        }
        if load_order.len() != self.nodes.len() {
            return Err(MigrationSpecError::CyclicDependency(self.find_cycle()));
        }
        Ok(DependencyResolution {
            load_order,
            external_requirements: ext,
        })
    }

    fn find_cycle(&self) -> Vec<String> {
        let (mut state, mut stack) = (BTreeMap::new(), Vec::new());
        for id in self.nodes.keys() {
            if !state.contains_key(id)
                && let Some(c) = self.dfs_cycle(id, &mut state, &mut stack)
            {
                return c;
            }
        }
        Vec::new()
    }

    fn dfs_cycle(
        &self,
        cur: &str,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        state.insert(cur.to_string(), 1);
        stack.push(cur.to_string());
        for req in self.nodes.get(cur).into_iter().flat_map(|n| &n.requires) {
            if !self.nodes.contains_key(&req.dep_id) {
                continue;
            }
            if state.get(&req.dep_id) == Some(&1) {
                if let Some(pos) = stack.iter().position(|n| n == &req.dep_id) {
                    let mut c = stack[pos..].to_vec();
                    c.push(req.dep_id.clone());
                    return Some(c);
                }
            } else if !state.contains_key(&req.dep_id)
                && let Some(c) = self.dfs_cycle(&req.dep_id, state, stack)
            {
                return Some(c);
            }
        }
        stack.pop();
        state.insert(cur.to_string(), 2);
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledAsset {
    pub dep_id: String,
    pub kind: DependencyKind,
    pub version: SchemaSemVer,
    pub vendor: String,
}

#[derive(Debug, Clone, Default)]
pub struct InstalledInventory {
    assets: BTreeMap<String, Vec<InstalledAsset>>,
}

impl InstalledInventory {
    pub fn register(&mut self, asset: InstalledAsset) {
        self.assets
            .entry(asset.dep_id.clone())
            .or_default()
            .push(asset);
    }

    pub fn find_best_match(
        &self,
        dep_id: &str,
        kind: DependencyKind,
        constraint: &VersionConstraint,
    ) -> Option<&InstalledAsset> {
        self.assets
            .get(dep_id)?
            .iter()
            .filter(|a| a.kind == kind && constraint.matches(&a.version))
            .max_by(|a, b| a.version.cmp(&b.version))
    }

    pub fn installed_versions(&self, dep_id: &str) -> Vec<SchemaSemVer> {
        match self.assets.get(dep_id) {
            Some(list) => list.iter().map(|a| a.version.clone()).collect(),
            None => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradePolicy {
    StrictFailOnMissing,
    DegradeOptionalOnly,
    SoftDegradeAllMissing,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceholderKind {
    BypassPluginStub = 1,
    SilentSamplerStub = 2,
    LinearPhaseIrStub = 3,
    HollowSubTemplateStub = 4,
}

impl PlaceholderKind {
    pub fn for_dependency(kind: DependencyKind) -> Self {
        match kind {
            DependencyKind::AudioPlugin => Self::BypassPluginStub,
            DependencyKind::SamplePack => Self::SilentSamplerStub,
            DependencyKind::ImpulseResponse => Self::LinearPhaseIrStub,
            DependencyKind::SubTemplate => Self::HollowSubTemplateStub,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoftDegradePlaceholder {
    pub placeholder_id: String,
    pub original_dep_id: String,
    pub original_kind: DependencyKind,
    pub required_constraint: String,
    pub placeholder_kind: PlaceholderKind,
    pub bypass_audio_routing: bool,
    pub preserved_raw_params: BTreeMap<String, FieldValue>,
    pub degrade_reason: String,
    pub recovery_hint: String,
}

impl SoftDegradePlaceholder {
    fn feed(&self, h: &mut ChecksumState) {
        h.str_val(&self.placeholder_id);
        h.str_val(&self.original_dep_id);
        h.byte(self.original_kind as u8);
        h.str_val(&self.required_constraint);
        h.byte(self.placeholder_kind as u8);
        h.byte(u8::from(self.bypass_audio_routing));
        h.field_map(&self.preserved_raw_params);
        for s in [&self.degrade_reason, &self.recovery_hint] {
            h.str_val(s);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DegradePlan {
    pub resolved_versions: BTreeMap<String, SchemaSemVer>,
    pub placeholders: BTreeMap<String, SoftDegradePlaceholder>,
    pub audio_integrity_score: u8,
}

pub fn build_degrade_plan(
    dependencies: &[DependencySpec],
    inventory: &InstalledInventory,
    policy: DegradePolicy,
) -> Result<DegradePlan, MigrationSpecError> {
    let (mut resolved_versions, mut placeholders) = (BTreeMap::new(), BTreeMap::new());
    let (mut total_w, mut lost_w): (u32, u32) = (0, 0);

    for dep in dependencies {
        let weight = if dep.optional { 10 } else { 25 };
        total_w += weight;
        if let Some(asset) =
            inventory.find_best_match(&dep.dep_id, dep.kind, &dep.version_constraint)
        {
            resolved_versions.insert(dep.dep_id.clone(), asset.version.clone());
            continue;
        }
        let allow = matches!(policy, DegradePolicy::SoftDegradeAllMissing)
            || (matches!(policy, DegradePolicy::DegradeOptionalOnly) && dep.optional);
        if !allow {
            let c = dep.version_constraint.to_string();
            return Err(MigrationSpecError::MissingRequiredDependency(
                dep.dep_id.clone(),
                dep.kind,
                c,
            ));
        }
        lost_w += weight;
        let installed = inventory.installed_versions(&dep.dep_id);
        let base = if installed.is_empty() {
            format!("本地未安装{} {}", dep.kind.label(), dep.dep_id)
        } else {
            let vers: Vec<String> = installed.iter().map(|v| v.to_string()).collect();
            format!(
                "已安装版本 [{}] 不满足约束 {}",
                vers.join("、"),
                dep.version_constraint
            )
        };
        let note = match &dep.fallback_profile {
            Some(p) => format!("（降级档案：{}）", p),
            None => String::new(),
        };
        let hint = format!(
            "安装满足 {} 的{} {} 后重新载入即可无损恢复参数",
            dep.version_constraint,
            dep.kind.label(),
            dep.dep_id
        );
        let bypass = matches!(
            dep.kind,
            DependencyKind::AudioPlugin | DependencyKind::ImpulseResponse
        );
        placeholders.insert(
            dep.dep_id.clone(),
            SoftDegradePlaceholder {
                placeholder_id: format!("placeholder::{}", dep.dep_id),
                original_dep_id: dep.dep_id.clone(),
                original_kind: dep.kind,
                required_constraint: dep.version_constraint.to_string(),
                placeholder_kind: PlaceholderKind::for_dependency(dep.kind),
                bypass_audio_routing: bypass,
                preserved_raw_params: dep.captured_params.clone(),
                degrade_reason: format!("{}{}", base, note),
                recovery_hint: hint,
            },
        );
    }

    let audio_integrity_score = if total_w == 0 {
        100
    } else {
        (total_w.saturating_sub(lost_w).saturating_mul(100) / total_w) as u8
    };
    Ok(DegradePlan {
        resolved_versions,
        placeholders,
        audio_integrity_score,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationOp {
    RenameField {
        from_key: String,
        to_key: String,
    },
    AddFieldWithDefault {
        key: String,
        value: FieldValue,
    },
    RemoveDeprecatedField {
        key: String,
    },
    CoerceIntToFloat {
        key: String,
    },
    ScaleNumericField {
        key: String,
        factor: f64,
    },
    RewriteAssetPrefix {
        key: String,
        old_prefix: String,
        new_prefix: String,
    },
}

impl MigrationOp {
    pub fn apply(
        &self,
        fields: &mut BTreeMap<String, FieldValue>,
        step_id: &str,
    ) -> Result<(), MigrationSpecError> {
        let fail = |d: String| MigrationSpecError::MigrationStepFailed(step_id.to_string(), d);
        match self {
            Self::RenameField { from_key, to_key } => {
                let val = fields
                    .remove(from_key)
                    .ok_or_else(|| fail(format!("重命名源字段 {} 不存在", from_key)))?;
                if fields.contains_key(to_key) {
                    fields.insert(from_key.clone(), val);
                    return Err(fail(format!("重命名目标字段 {} 已存在", to_key)));
                }
                fields.insert(to_key.clone(), val);
            }
            Self::AddFieldWithDefault { key, value } => {
                fields.entry(key.clone()).or_insert_with(|| value.clone());
            }
            Self::RemoveDeprecatedField { key } => {
                fields.remove(key);
            }
            Self::CoerceIntToFloat { key } => match fields.get(key).cloned() {
                Some(FieldValue::Integer(n)) => {
                    fields.insert(key.clone(), FieldValue::Float(n as f64));
                }
                Some(FieldValue::Float(v)) if v.is_finite() => {}
                _ => return Err(fail(format!("字段 {} 不存在或无法提升为浮点", key))),
            },
            Self::ScaleNumericField { key, factor } => {
                let base = fields
                    .get(key)
                    .and_then(FieldValue::as_f64)
                    .ok_or_else(|| fail(format!("字段 {} 缺失或非数值", key)))?;
                let scaled = base * factor;
                if !factor.is_finite() || !scaled.is_finite() {
                    return Err(fail(format!("字段 {} 缩放无效或溢出", key)));
                }
                fields.insert(key.clone(), FieldValue::Float(scaled));
            }
            Self::RewriteAssetPrefix {
                key,
                old_prefix,
                new_prefix,
            } => match fields.get(key).cloned() {
                Some(FieldValue::AssetRef(path)) => {
                    let next = match path.strip_prefix(old_prefix) {
                        Some(r) => format!("{}{}", new_prefix, r),
                        None => path,
                    };
                    fields.insert(key.clone(), FieldValue::AssetRef(next));
                }
                _ => return Err(fail(format!("字段 {} 缺失或非资源引用", key))),
            },
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStepSpec {
    pub step_id: String,
    pub from_version: SchemaSemVer,
    pub to_version: SchemaSemVer,
    pub cost: u32,
    pub reversible: bool,
    pub lossy: bool,
    pub operations: Vec<MigrationOp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathPlanOptions {
    pub allow_lossy: bool,
    pub require_reversible: bool,
    pub max_hops: usize,
}

impl Default for PathPlanOptions {
    fn default() -> Self {
        Self {
            allow_lossy: true,
            require_reversible: false,
            max_hops: 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationPath {
    pub source_version: SchemaSemVer,
    pub target_version: SchemaSemVer,
    pub steps: Vec<MigrationStepSpec>,
    pub total_cost: u32,
    pub all_reversible: bool,
    pub has_lossy_step: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationGraphPlanner {
    steps: BTreeMap<String, MigrationStepSpec>,
}

impl MigrationGraphPlanner {
    pub fn register_step(&mut self, step: MigrationStepSpec) -> Result<(), MigrationSpecError> {
        if step.step_id.trim().is_empty() || self.steps.contains_key(&step.step_id) {
            let msg = format!("迁移步骤无效或重复：{}", step.step_id);
            return Err(MigrationSpecError::InvalidSpec(msg));
        }
        self.steps.insert(step.step_id.clone(), step);
        Ok(())
    }

    pub fn plan_path(
        &self,
        source: &SchemaSemVer,
        target: &SchemaSemVer,
        options: PathPlanOptions,
    ) -> Result<MigrationPath, MigrationSpecError> {
        let fail = |m: &str| {
            MigrationSpecError::MigrationPathNotFound(source.clone(), target.clone(), m.to_string())
        };
        if source == target {
            return Ok(MigrationPath {
                source_version: source.clone(),
                target_version: target.clone(),
                steps: Vec::new(),
                total_cost: 0,
                all_reversible: true,
                has_lossy_step: false,
            });
        }
        if target < source {
            return Err(fail("禁止直接降级"));
        }
        let mut adj: BTreeMap<SchemaSemVer, Vec<&MigrationStepSpec>> = BTreeMap::new();
        for s in self.steps.values() {
            if s.to_version > s.from_version
                && (options.allow_lossy || !s.lossy)
                && (!options.require_reversible || s.reversible)
            {
                adj.entry(s.from_version.clone()).or_default().push(s);
            }
        }
        let (mut dist, mut prev, mut pq) = (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
        dist.insert(source.clone(), (0_u32, 0_usize));
        pq.insert((0_u32, 0_usize, source.clone()));
        while let Some((c, h, cur)) = pq.pop_first() {
            if &cur == target {
                break;
            }
            if dist.get(&cur).is_some_and(|&(bc, bh)| (c, h) > (bc, bh)) {
                continue;
            }
            for e in adj.get(&cur).into_iter().flatten() {
                let (nc, nh) = (c.saturating_add(e.cost), h.saturating_add(1));
                if dist.get(&e.to_version).is_none_or(|&old| (nc, nh) < old) {
                    dist.insert(e.to_version.clone(), (nc, nh));
                    prev.insert(e.to_version.clone(), (cur.clone(), e.step_id.clone()));
                    pq.insert((nc, nh, e.to_version.clone()));
                }
            }
        }
        let Some(&(total_cost, hops)) = dist.get(target) else {
            return Err(fail("无可达升级链路"));
        };
        if hops > options.max_hops {
            return Err(MigrationSpecError::MigrationHopLimitExceeded(
                hops,
                options.max_hops,
            ));
        }
        let mut steps = Vec::with_capacity(hops);
        let mut cur = target.clone();
        while &cur != source {
            let (p, sid) = prev.get(&cur).ok_or_else(|| fail("路径回溯中断"))?;
            steps.push(
                self.steps
                    .get(sid)
                    .ok_or_else(|| fail("缺少步骤定义"))?
                    .clone(),
            );
            cur = p.clone();
        }
        steps.reverse();
        Ok(MigrationPath {
            source_version: source.clone(),
            target_version: target.clone(),
            all_reversible: steps.iter().all(|s| s.reversible),
            has_lossy_step: steps.iter().any(|s| s.lossy),
            steps,
            total_cost,
        })
    }
}

struct ChecksumState(u64, u64, u64);

impl ChecksumState {
    fn new() -> Self {
        Self(FNV_OFFSET_A, FNV_OFFSET_B, 0)
    }

    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u64::from(b)).wrapping_mul(FNV_PRIME_A);
        let s = u64::from(b).wrapping_add(self.2.wrapping_mul(31));
        self.1 = (self.1 ^ s).rotate_left(7).wrapping_mul(FNV_PRIME_B);
        self.2 = self.2.wrapping_add(1);
    }

    fn bytes(&mut self, data: &[u8]) {
        data.iter().for_each(|&b| self.byte(b));
    }

    fn tag_bytes(&mut self, tag: u8, data: &[u8]) {
        self.byte(tag);
        self.bytes(data);
    }

    fn tag_str(&mut self, tag: u8, s: &str) {
        self.byte(tag);
        self.str_val(s);
    }

    fn str_val(&mut self, s: &str) {
        self.bytes(&(s.len() as u64).to_le_bytes());
        self.bytes(s.as_bytes());
    }

    fn opt_str(&mut self, s: &Option<String>) {
        match s {
            Some(v) => self.tag_str(1, v),
            None => self.byte(0),
        }
    }

    fn field_map(&mut self, map: &BTreeMap<String, FieldValue>) {
        self.bytes(&(map.len() as u64).to_le_bytes());
        for (k, v) in map {
            self.str_val(k);
            v.feed(self);
        }
    }

    fn finish(self) -> StateChecksum {
        let mix = |mut x: u64| {
            x = x.wrapping_add(MIX_A);
            x = (x ^ (x >> 30)).wrapping_mul(MIX_B);
            x = (x ^ (x >> 27)).wrapping_mul(MIX_C);
            x ^ (x >> 31)
        };
        let lane_a = mix(self.0 ^ self.2);
        let lane_b = mix(self.1 ^ lane_a.rotate_right(19));
        StateChecksum { lane_a, lane_b }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StateChecksum {
    pub lane_a: u64,
    pub lane_b: u64,
}

impl StateChecksum {
    pub fn compute(bytes: &[u8]) -> Self {
        let mut h = ChecksumState::new();
        h.bytes(bytes);
        h.finish()
    }

    pub fn to_hex(&self) -> String {
        format!("{:016x}{:016x}", self.lane_a, self.lane_b)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectPackage {
    pub package_id: String,
    pub display_name: String,
    pub schema_id: String,
    pub artifact_kind: ArtifactKind,
    pub schema_version: SchemaSemVer,
    pub fields: BTreeMap<String, FieldValue>,
    pub unknown_fields: BTreeMap<String, FieldValue>,
    pub dependencies: Vec<DependencySpec>,
    pub placeholders: BTreeMap<String, SoftDegradePlaceholder>,
}

impl ProjectPackage {
    pub fn compute_checksum(&self) -> StateChecksum {
        let mut h = ChecksumState::new();
        for s in [&self.package_id, &self.display_name, &self.schema_id] {
            h.str_val(s);
        }
        h.byte(self.artifact_kind as u8);
        self.schema_version.feed(&mut h);
        h.field_map(&self.fields);
        h.field_map(&self.unknown_fields);
        h.bytes(&(self.dependencies.len() as u64).to_le_bytes());
        self.dependencies.iter().for_each(|d| d.feed(&mut h));
        h.bytes(&(self.placeholders.len() as u64).to_le_bytes());
        for (k, p) in &self.placeholders {
            h.str_val(k);
            p.feed(&mut h);
        }
        h.finish()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRecord {
    pub snapshot_seq: u64,
    pub pre_checksum: StateChecksum,
    pub saved_package: ProjectPackage,
}

impl SnapshotRecord {
    pub fn capture(snapshot_seq: u64, package: &ProjectPackage) -> Self {
        Self {
            snapshot_seq,
            pre_checksum: package.compute_checksum(),
            saved_package: package.clone(),
        }
    }

    pub fn restore_and_verify(
        &self,
        target: &mut ProjectPackage,
    ) -> Result<StateChecksum, MigrationSpecError> {
        *target = self.saved_package.clone();
        let actual = target.compute_checksum();
        if actual != self.pre_checksum {
            let (e, a) = (self.pre_checksum.to_hex(), actual.to_hex());
            return Err(MigrationSpecError::RollbackChecksumMismatch(e, a));
        }
        Ok(actual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationStatus {
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepChecksumTrace {
    pub step_id: String,
    pub from_version: SchemaSemVer,
    pub to_version: SchemaSemVer,
    pub post_step_checksum: StateChecksum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationExecutionReport {
    pub status: MigrationStatus,
    pub snapshot_seq: u64,
    pub pre_checksum: StateChecksum,
    pub final_checksum: StateChecksum,
    pub rollback_verified: bool,
    pub step_traces: Vec<StepChecksumTrace>,
    pub validation_issues: Vec<FieldCompatIssue>,
    pub degrade_plan: Option<DegradePlan>,
    pub failure_reason: Option<String>,
}

pub struct OfflineMigrationEngine {
    planner: MigrationGraphPlanner,
    next_snapshot_seq: u64,
}

impl OfflineMigrationEngine {
    pub fn new(planner: MigrationGraphPlanner) -> Self {
        Self {
            planner,
            next_snapshot_seq: 1,
        }
    }

    pub fn execute(
        &mut self,
        pkg: &mut ProjectPackage,
        target: &SchemaDefinition,
        inventory: &InstalledInventory,
        policy: DegradePolicy,
        opts: PathPlanOptions,
    ) -> Result<MigrationExecutionReport, MigrationSpecError> {
        if pkg.schema_id != target.schema_id {
            let (a, b) = (pkg.schema_id.clone(), target.schema_id.clone());
            return Err(MigrationSpecError::SchemaMismatch(a, b));
        }
        let seq = self.next_snapshot_seq;
        self.next_snapshot_seq = seq.saturating_add(1);
        let snap = SnapshotRecord::capture(seq, pkg);

        let path = match self
            .planner
            .plan_path(&pkg.schema_version, &target.version, opts)
        {
            Ok(p) => p,
            Err(e) => return Self::rollback(&snap, pkg, Vec::new(), Vec::new(), e.to_string()),
        };

        let mut traces = Vec::with_capacity(path.steps.len());
        for step in &path.steps {
            for op in &step.operations {
                if let Err(e) = op.apply(&mut pkg.fields, &step.step_id) {
                    return Self::rollback(&snap, pkg, traces, Vec::new(), e.to_string());
                }
            }
            pkg.schema_version = step.to_version.clone();
            traces.push(StepChecksumTrace {
                step_id: step.step_id.clone(),
                from_version: step.from_version.clone(),
                to_version: step.to_version.clone(),
                post_step_checksum: pkg.compute_checksum(),
            });
        }

        if target.unknown_field_policy == UnknownFieldPolicy::PreserveForForwardCompat {
            let extra: Vec<String> = pkg
                .fields
                .keys()
                .filter(|k| !target.fields.contains_key(*k))
                .cloned()
                .collect();
            for k in extra {
                if let Some(v) = pkg.fields.remove(&k) {
                    pkg.unknown_fields.insert(k, v);
                }
            }
        }
        for (name, spec) in &target.fields {
            if !pkg.fields.contains_key(name)
                && let Some(def) = &spec.default_value
            {
                pkg.fields.insert(name.clone(), def.clone());
            }
        }

        let issues = validate_payload(target, &pkg.fields, &pkg.unknown_fields);
        let bad: Vec<&str> = issues
            .iter()
            .filter(|i| i.severity == FieldCompatSeverity::Breaking)
            .map(|i| i.message.as_str())
            .collect();
        if !bad.is_empty() {
            let err = MigrationSpecError::PayloadValidationFailed(bad.len(), bad.join("；"));
            return Self::rollback(&snap, pkg, traces, issues, err.to_string());
        }

        let plan = match build_degrade_plan(&pkg.dependencies, inventory, policy) {
            Ok(p) => p,
            Err(e) => return Self::rollback(&snap, pkg, traces, issues, e.to_string()),
        };

        pkg.placeholders = plan.placeholders.clone();
        Ok(MigrationExecutionReport {
            status: MigrationStatus::Committed,
            snapshot_seq: seq,
            pre_checksum: snap.pre_checksum,
            final_checksum: pkg.compute_checksum(),
            rollback_verified: false,
            step_traces: traces,
            validation_issues: issues,
            degrade_plan: Some(plan),
            failure_reason: None,
        })
    }

    fn rollback(
        snapshot: &SnapshotRecord,
        package: &mut ProjectPackage,
        step_traces: Vec<StepChecksumTrace>,
        validation_issues: Vec<FieldCompatIssue>,
        reason: String,
    ) -> Result<MigrationExecutionReport, MigrationSpecError> {
        let restored = snapshot.restore_and_verify(package)?;
        Ok(MigrationExecutionReport {
            status: MigrationStatus::RolledBack,
            snapshot_seq: snapshot.snapshot_seq,
            pre_checksum: snapshot.pre_checksum.clone(),
            final_checksum: restored,
            rollback_verified: true,
            step_traces,
            validation_issues,
            degrade_plan: None,
            failure_reason: Some(reason),
        })
    }
}

#[cfg(test)]
mod tests;
