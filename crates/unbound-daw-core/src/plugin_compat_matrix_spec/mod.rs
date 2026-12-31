use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_PLUGIN_ID_BYTES: usize = 96;
const MAX_RANGE_EXPR_BYTES: usize = 128;
const MAX_RANGE_GROUPS: usize = 8;
const MAX_RANGE_CLAUSES: usize = 8;
const MAX_PRERELEASE_BYTES: usize = 32;
const MAX_PARAMS_PER_SCHEMA: usize = 256;
const MAX_MAPPINGS_PER_RULE: usize = 256;
const MAX_MATRIX_ENTRIES: usize = 256;
const MAX_PARAM_KEY_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatError {
    InvalidSemVer { input: String },
    InvalidRange { input: String },
    RangeTooComplex,
    InvalidPluginId { plugin_id: String },
    DuplicateParamId { param_id: u32 },
    TooManyParams { count: usize },
    TooManyMappings { count: usize },
    TooManyEntries { count: usize },
    InvalidParamRange { param_id: u32 },
    InvalidDefaultValue { param_id: u32 },
    InvalidMappingRule { source_id: u32, target_id: u32 },
    ConflictingMapping { source_id: u32 },
    ConflictingTargetMapping { target_id: u32 },
    EmptyMatrix,
    IncompatibleHost { plugin_id: String },
    InvalidParamValue { param_id: u32 },
    FieldTooLong,
}

impl fmt::Display for CompatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSemVer { input } => write!(f, "版本号格式无效：{}", input),
            Self::InvalidRange { input } => write!(f, "版本范围表达式无效：{}", input),
            Self::RangeTooComplex => write!(f, "版本范围表达式过于复杂，超出允许上限"),
            Self::InvalidPluginId { plugin_id } => write!(f, "插件标识无效：{}", plugin_id),
            Self::DuplicateParamId { param_id } => write!(f, "参数编号重复：{}", param_id),
            Self::TooManyParams { count } => write!(f, "参数数量超出上限：{}", count),
            Self::TooManyMappings { count } => write!(f, "参数映射规则数量超出上限：{}", count),
            Self::TooManyEntries { count } => write!(f, "兼容性矩阵条目数量超出上限：{}", count),
            Self::InvalidParamRange { param_id } => {
                write!(f, "参数值范围无效，编号：{}", param_id)
            }
            Self::InvalidDefaultValue { param_id } => {
                write!(f, "参数默认值无效或越界，编号：{}", param_id)
            }
            Self::InvalidMappingRule {
                source_id,
                target_id,
            } => write!(f, "参数映射规则无效：{} -> {}", source_id, target_id),
            Self::ConflictingMapping { source_id } => {
                write!(f, "参数映射规则存在源冲突，源编号：{}", source_id)
            }
            Self::ConflictingTargetMapping { target_id } => {
                write!(f, "参数映射规则存在目标冲突，目标编号：{}", target_id)
            }
            Self::EmptyMatrix => write!(f, "兼容性矩阵为空，无法执行查询"),
            Self::IncompatibleHost { plugin_id } => {
                write!(f, "当前宿主版本与插件不兼容：{}", plugin_id)
            }
            Self::InvalidParamValue { param_id } => {
                write!(f, "参数值非有限数值，编号：{}", param_id)
            }
            Self::FieldTooLong => write!(f, "文本字段长度超出允许上限"),
        }
    }
}

impl Error for CompatError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
    pub pre_release: Option<String>,
}

fn is_valid_prerelease(pre: &str) -> bool {
    if pre.is_empty() || pre.len() > MAX_PRERELEASE_BYTES {
        return false;
    }
    for part in pre.split('.') {
        if part.is_empty() {
            return false;
        }
        if !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return false;
        }
    }
    true
}

fn cmp_prerelease_ident(lhs: &str, rhs: &str) -> std::cmp::Ordering {
    match (lhs.parse::<u64>(), rhs.parse::<u64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => lhs.cmp(rhs),
    }
}

fn cmp_prerelease(lhs: &Option<String>, rhs: &Option<String>) -> std::cmp::Ordering {
    match (lhs, rhs) {
        (None, None) => std::cmp::Ordering::Equal,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(a), Some(b)) => {
            let mut left_parts = a.split('.');
            let mut right_parts = b.split('.');
            loop {
                match (left_parts.next(), right_parts.next()) {
                    (Some(l), Some(r)) => {
                        let ord = cmp_prerelease_ident(l, r);
                        if ord != std::cmp::Ordering::Equal {
                            return ord;
                        }
                    }
                    (None, Some(_)) => return std::cmp::Ordering::Less,
                    (Some(_), None) => return std::cmp::Ordering::Greater,
                    (None, None) => return std::cmp::Ordering::Equal,
                }
            }
        }
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| cmp_prerelease(&self.pre_release, &other.pre_release))
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pre_release {
            Some(pre) => write!(f, "{}.{}.{}-{}", self.major, self.minor, self.patch, pre),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl SemVer {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
            pre_release: None,
        }
    }

    pub fn with_pre_release(
        major: u16,
        minor: u16,
        patch: u16,
        pre_release: &str,
    ) -> Result<Self, CompatError> {
        if !is_valid_prerelease(pre_release) {
            return Err(CompatError::InvalidSemVer {
                input: pre_release.to_string(),
            });
        }
        Ok(Self {
            major,
            minor,
            patch,
            pre_release: Some(pre_release.to_string()),
        })
    }

    pub fn parse(raw: &str) -> Result<Self, CompatError> {
        let trimmed = raw.trim();
        let without_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
        let core_and_pre = match without_v.split_once('+') {
            Some((prefix, _)) => prefix,
            None => without_v,
        };
        let (core, pre_release) = match core_and_pre.split_once('-') {
            Some((c, p)) => {
                if !is_valid_prerelease(p) {
                    return Err(CompatError::InvalidSemVer {
                        input: raw.to_string(),
                    });
                }
                (c, Some(p.to_string()))
            }
            None => (core_and_pre, None),
        };
        let mut iter = core.split('.');
        let major_str = iter.next().ok_or_else(|| CompatError::InvalidSemVer {
            input: raw.to_string(),
        })?;
        let minor_str = iter.next().ok_or_else(|| CompatError::InvalidSemVer {
            input: raw.to_string(),
        })?;
        let patch_str = iter.next().ok_or_else(|| CompatError::InvalidSemVer {
            input: raw.to_string(),
        })?;
        if iter.next().is_some() {
            return Err(CompatError::InvalidSemVer {
                input: raw.to_string(),
            });
        }
        let major = parse_numeric_part(major_str, raw)?;
        let minor = parse_numeric_part(minor_str, raw)?;
        let patch = parse_numeric_part(patch_str, raw)?;
        Ok(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }
}

fn parse_numeric_part(part: &str, raw: &str) -> Result<u16, CompatError> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CompatError::InvalidSemVer {
            input: raw.to_string(),
        });
    }
    if part.len() > 1 && part.starts_with('0') {
        return Err(CompatError::InvalidSemVer {
            input: raw.to_string(),
        });
    }
    part.parse::<u16>().map_err(|_| CompatError::InvalidSemVer {
        input: raw.to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeOp {
    Exact,
    Greater,
    GreaterEq,
    Less,
    LessEq,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionComparator {
    pub op: RangeOp,
    pub version: SemVer,
}

impl VersionComparator {
    pub fn matches(&self, candidate: &SemVer) -> bool {
        match self.op {
            RangeOp::Exact => candidate == &self.version,
            RangeOp::Greater => candidate > &self.version,
            RangeOp::GreaterEq => candidate >= &self.version,
            RangeOp::Less => candidate < &self.version,
            RangeOp::LessEq => candidate <= &self.version,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRange {
    pub groups: Vec<Vec<VersionComparator>>,
}

fn parse_single_token(token: &str, raw: &str) -> Result<Vec<VersionComparator>, CompatError> {
    if token == "*" {
        return Ok(vec![VersionComparator {
            op: RangeOp::GreaterEq,
            version: SemVer::new(0, 0, 0),
        }]);
    }
    if let Some(rest) = token.strip_prefix(">=") {
        let version = SemVer::parse(rest)?;
        return Ok(vec![VersionComparator {
            op: RangeOp::GreaterEq,
            version,
        }]);
    }
    if let Some(rest) = token.strip_prefix("<=") {
        let version = SemVer::parse(rest)?;
        return Ok(vec![VersionComparator {
            op: RangeOp::LessEq,
            version,
        }]);
    }
    if let Some(rest) = token.strip_prefix('>') {
        let version = SemVer::parse(rest)?;
        return Ok(vec![VersionComparator {
            op: RangeOp::Greater,
            version,
        }]);
    }
    if let Some(rest) = token.strip_prefix('<') {
        let version = SemVer::parse(rest)?;
        return Ok(vec![VersionComparator {
            op: RangeOp::Less,
            version,
        }]);
    }
    if let Some(rest) = token.strip_prefix('=') {
        let version = SemVer::parse(rest)?;
        return Ok(vec![VersionComparator {
            op: RangeOp::Exact,
            version,
        }]);
    }
    if let Some(rest) = token.strip_prefix('^') {
        let base = SemVer::parse(rest)?;
        let upper = if base.major > 0 {
            let next = base
                .major
                .checked_add(1)
                .ok_or_else(|| CompatError::InvalidRange {
                    input: raw.to_string(),
                })?;
            SemVer::new(next, 0, 0)
        } else if base.minor > 0 {
            let next = base
                .minor
                .checked_add(1)
                .ok_or_else(|| CompatError::InvalidRange {
                    input: raw.to_string(),
                })?;
            SemVer::new(0, next, 0)
        } else {
            let next = base
                .patch
                .checked_add(1)
                .ok_or_else(|| CompatError::InvalidRange {
                    input: raw.to_string(),
                })?;
            SemVer::new(0, 0, next)
        };
        return Ok(vec![
            VersionComparator {
                op: RangeOp::GreaterEq,
                version: base,
            },
            VersionComparator {
                op: RangeOp::Less,
                version: upper,
            },
        ]);
    }
    if let Some(rest) = token.strip_prefix('~') {
        let base = SemVer::parse(rest)?;
        let next_minor = base
            .minor
            .checked_add(1)
            .ok_or_else(|| CompatError::InvalidRange {
                input: raw.to_string(),
            })?;
        let upper = SemVer::new(base.major, next_minor, 0);
        return Ok(vec![
            VersionComparator {
                op: RangeOp::GreaterEq,
                version: base,
            },
            VersionComparator {
                op: RangeOp::Less,
                version: upper,
            },
        ]);
    }
    let version = SemVer::parse(token)?;
    Ok(vec![VersionComparator {
        op: RangeOp::Exact,
        version,
    }])
}

impl VersionRange {
    pub fn parse(raw: &str) -> Result<Self, CompatError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_RANGE_EXPR_BYTES {
            return Err(CompatError::InvalidRange {
                input: raw.to_string(),
            });
        }
        let mut groups = Vec::new();
        for group_raw in trimmed.split("||") {
            let group_trimmed = group_raw.trim();
            if group_trimmed.is_empty() {
                return Err(CompatError::InvalidRange {
                    input: raw.to_string(),
                });
            }
            if groups.len() >= MAX_RANGE_GROUPS {
                return Err(CompatError::RangeTooComplex);
            }
            let mut clauses = Vec::new();
            for chunk in group_trimmed.split([',', ' ', '\t']) {
                let token = chunk.trim();
                if token.is_empty() {
                    continue;
                }
                let parsed = parse_single_token(token, raw)?;
                for comp in parsed {
                    if clauses.len() >= MAX_RANGE_CLAUSES {
                        return Err(CompatError::RangeTooComplex);
                    }
                    clauses.push(comp);
                }
            }
            if clauses.is_empty() {
                return Err(CompatError::InvalidRange {
                    input: raw.to_string(),
                });
            }
            groups.push(clauses);
        }
        Ok(Self { groups })
    }

    pub fn matches(&self, version: &SemVer) -> bool {
        self.groups
            .iter()
            .any(|group| group.iter().all(|comp| comp.matches(version)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AbiChangeLevel {
    Identical,
    PatchCompatible,
    MinorAdditive,
    Deprecated,
    Breaking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbiChangeReport {
    pub from_version: SemVer,
    pub to_version: SemVer,
    pub level: AbiChangeLevel,
    pub requires_param_migration: bool,
    pub allows_direct_load: bool,
    pub summary_zh: String,
}

pub fn classify_abi_level(from: &SemVer, to: &SemVer) -> AbiChangeLevel {
    if from == to {
        return AbiChangeLevel::Identical;
    }
    if from.major != to.major {
        return AbiChangeLevel::Breaking;
    }
    if from.major == 0 && from.minor != to.minor {
        return AbiChangeLevel::Breaking;
    }
    if from.minor != to.minor {
        return AbiChangeLevel::MinorAdditive;
    }
    AbiChangeLevel::PatchCompatible
}

pub fn classify_abi_change(
    from: &SemVer,
    to: &SemVer,
    removed_params: usize,
    added_params: usize,
    deprecated_params: usize,
    remapped_params: usize,
) -> AbiChangeReport {
    let base_level = classify_abi_level(from, to);
    let level = if base_level == AbiChangeLevel::Breaking || removed_params > 0 {
        AbiChangeLevel::Breaking
    } else if deprecated_params > 0 {
        AbiChangeLevel::Deprecated
    } else if added_params > 0 || remapped_params > 0 {
        AbiChangeLevel::MinorAdditive.max(base_level)
    } else {
        base_level
    };
    let requires_param_migration = removed_params > 0 || added_params > 0 || remapped_params > 0;
    let allows_direct_load = level != AbiChangeLevel::Breaking;
    let summary_zh = match level {
        AbiChangeLevel::Identical => String::from("接口版本完全一致，可直接加载"),
        AbiChangeLevel::PatchCompatible => String::from("修订级兼容更新，可直接加载"),
        AbiChangeLevel::MinorAdditive => String::from("次版本增量变更，建议执行参数默认值回填"),
        AbiChangeLevel::Deprecated => String::from("存在已弃用接口或参数，仍可加载但建议尽快迁移"),
        AbiChangeLevel::Breaking => {
            String::from("存在破坏性接口变更，禁止直连加载，需执行降级或迁移")
        }
    };
    AbiChangeReport {
        from_version: from.clone(),
        to_version: to.clone(),
        level,
        requires_param_migration,
        allows_direct_load,
        summary_zh,
    }
}

fn is_valid_plugin_id(plugin_id: &str) -> bool {
    if plugin_id.is_empty() || plugin_id.len() > MAX_PLUGIN_ID_BYTES {
        return false;
    }
    if plugin_id.starts_with('.') || plugin_id.ends_with('.') || plugin_id.contains("..") {
        return false;
    }
    plugin_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub param_id: u32,
    pub stable_key: String,
    pub default_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub deprecated: bool,
}

impl ParamSpec {
    pub fn validate(&self) -> Result<(), CompatError> {
        if self.stable_key.is_empty() || self.stable_key.len() > MAX_PARAM_KEY_BYTES {
            return Err(CompatError::FieldTooLong);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(CompatError::InvalidParamRange {
                param_id: self.param_id,
            });
        }
        if !self.default_value.is_finite()
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(CompatError::InvalidDefaultValue {
                param_id: self.param_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginParamSchema {
    pub plugin_id: String,
    pub version: SemVer,
    pub params: BTreeMap<u32, ParamSpec>,
}

impl PluginParamSchema {
    pub fn from_vec(
        plugin_id: String,
        version: SemVer,
        specs: Vec<ParamSpec>,
    ) -> Result<Self, CompatError> {
        if !is_valid_plugin_id(&plugin_id) {
            return Err(CompatError::InvalidPluginId { plugin_id });
        }
        if specs.len() > MAX_PARAMS_PER_SCHEMA {
            return Err(CompatError::TooManyParams { count: specs.len() });
        }
        let mut params = BTreeMap::new();
        for spec in specs {
            spec.validate()?;
            if params.contains_key(&spec.param_id) {
                return Err(CompatError::DuplicateParamId {
                    param_id: spec.param_id,
                });
            }
            params.insert(spec.param_id, spec);
        }
        Ok(Self {
            plugin_id,
            version,
            params,
        })
    }

    pub fn validate(&self) -> Result<(), CompatError> {
        if !is_valid_plugin_id(&self.plugin_id) {
            return Err(CompatError::InvalidPluginId {
                plugin_id: self.plugin_id.clone(),
            });
        }
        if self.params.len() > MAX_PARAMS_PER_SCHEMA {
            return Err(CompatError::TooManyParams {
                count: self.params.len(),
            });
        }
        for (key_id, spec) in &self.params {
            if *key_id != spec.param_id {
                return Err(CompatError::DuplicateParamId { param_id: *key_id });
            }
            spec.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationDirection {
    Upgrade,
    Downgrade,
    SameVersion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamIdMappingRule {
    pub source_id: u32,
    pub target_id: u32,
    pub source_min: f32,
    pub source_max: f32,
    pub target_min: f32,
    pub target_max: f32,
}

impl ParamIdMappingRule {
    pub fn identity_range(source_id: u32, target_id: u32, min: f32, max: f32) -> Self {
        Self {
            source_id,
            target_id,
            source_min: min,
            source_max: max,
            target_min: min,
            target_max: max,
        }
    }

    pub fn invert(&self) -> Self {
        Self {
            source_id: self.target_id,
            target_id: self.source_id,
            source_min: self.target_min,
            source_max: self.target_max,
            target_min: self.source_min,
            target_max: self.source_max,
        }
    }

    pub fn map_value(&self, value: f32) -> Result<f32, CompatError> {
        if !value.is_finite() {
            return Err(CompatError::InvalidParamValue {
                param_id: self.source_id,
            });
        }
        let src_span = self.source_max - self.source_min;
        let dst_span = self.target_max - self.target_min;
        if !src_span.is_finite() || !dst_span.is_finite() || src_span <= 0.0 || dst_span <= 0.0 {
            return Err(CompatError::InvalidMappingRule {
                source_id: self.source_id,
                target_id: self.target_id,
            });
        }
        let norm = ((value - self.source_min) / src_span).clamp(0.0, 1.0);
        Ok((self.target_min + norm * dst_span).clamp(self.target_min, self.target_max))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMigrationPlan {
    pub source_version: SemVer,
    pub target_version: SemVer,
    pub direction: MigrationDirection,
    pub rules: Vec<ParamIdMappingRule>,
}

impl ParamMigrationPlan {
    pub fn new(
        source_version: SemVer,
        target_version: SemVer,
        rules: Vec<ParamIdMappingRule>,
    ) -> Result<Self, CompatError> {
        if rules.len() > MAX_MAPPINGS_PER_RULE {
            return Err(CompatError::TooManyMappings { count: rules.len() });
        }
        let direction = match source_version.cmp(&target_version) {
            std::cmp::Ordering::Less => MigrationDirection::Upgrade,
            std::cmp::Ordering::Greater => MigrationDirection::Downgrade,
            std::cmp::Ordering::Equal => MigrationDirection::SameVersion,
        };
        Ok(Self {
            source_version,
            target_version,
            direction,
            rules,
        })
    }

    pub fn validate(
        &self,
        source_schema: &PluginParamSchema,
        target_schema: &PluginParamSchema,
    ) -> Result<(), CompatError> {
        source_schema.validate()?;
        target_schema.validate()?;
        if self.rules.len() > MAX_MAPPINGS_PER_RULE {
            return Err(CompatError::TooManyMappings {
                count: self.rules.len(),
            });
        }
        let mut seen_sources = BTreeSet::new();
        let mut seen_targets = BTreeSet::new();
        for rule in &self.rules {
            if !source_schema.params.contains_key(&rule.source_id)
                || !target_schema.params.contains_key(&rule.target_id)
            {
                return Err(CompatError::InvalidMappingRule {
                    source_id: rule.source_id,
                    target_id: rule.target_id,
                });
            }
            if !seen_sources.insert(rule.source_id) {
                return Err(CompatError::ConflictingMapping {
                    source_id: rule.source_id,
                });
            }
            if !seen_targets.insert(rule.target_id) {
                return Err(CompatError::ConflictingTargetMapping {
                    target_id: rule.target_id,
                });
            }
            if !rule.source_min.is_finite()
                || !rule.source_max.is_finite()
                || !rule.target_min.is_finite()
                || !rule.target_max.is_finite()
                || rule.source_min >= rule.source_max
                || rule.target_min >= rule.target_max
            {
                return Err(CompatError::InvalidMappingRule {
                    source_id: rule.source_id,
                    target_id: rule.target_id,
                });
            }
        }
        Ok(())
    }
}

pub fn plan_downgrade_migration(
    newer_schema: &PluginParamSchema,
    older_schema: &PluginParamSchema,
    forward_rules: &[ParamIdMappingRule],
) -> Result<ParamMigrationPlan, CompatError> {
    let inverted: Vec<ParamIdMappingRule> = forward_rules
        .iter()
        .map(ParamIdMappingRule::invert)
        .collect();
    let plan = ParamMigrationPlan::new(
        newer_schema.version.clone(),
        older_schema.version.clone(),
        inverted,
    )?;
    plan.validate(newer_schema, older_schema)?;
    Ok(plan)
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationAction {
    Retained {
        param_id: u32,
        value: f32,
    },
    Remapped {
        from_id: u32,
        to_id: u32,
        old_value: f32,
        new_value: f32,
    },
    BackfilledDefault {
        param_id: u32,
        default_value: f32,
    },
    DroppedRemoved {
        param_id: u32,
        old_value: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMigrationResult {
    pub direction: MigrationDirection,
    pub values: BTreeMap<u32, f32>,
    pub actions: Vec<MigrationAction>,
    pub retained_count: usize,
    pub remapped_count: usize,
    pub backfilled_count: usize,
    pub dropped_count: usize,
}

pub fn migrate_param_values(
    source_schema: &PluginParamSchema,
    target_schema: &PluginParamSchema,
    current_values: &BTreeMap<u32, f32>,
    plan: &ParamMigrationPlan,
) -> Result<ParamMigrationResult, CompatError> {
    plan.validate(source_schema, target_schema)?;

    let mut rule_by_source: BTreeMap<u32, &ParamIdMappingRule> = BTreeMap::new();
    for rule in &plan.rules {
        rule_by_source.insert(rule.source_id, rule);
    }

    let mut values: BTreeMap<u32, f32> = BTreeMap::new();
    let mut actions = Vec::new();
    let mut retained_count = 0usize;
    let mut remapped_count = 0usize;
    let mut backfilled_count = 0usize;
    let mut dropped_count = 0usize;

    for (src_id, raw_val) in current_values {
        if !raw_val.is_finite() {
            return Err(CompatError::InvalidParamValue { param_id: *src_id });
        }
        if let Some(rule) = rule_by_source.get(src_id) {
            let mapped = rule.map_value(*raw_val)?;
            values.insert(rule.target_id, mapped);
            actions.push(MigrationAction::Remapped {
                from_id: *src_id,
                to_id: rule.target_id,
                old_value: *raw_val,
                new_value: mapped,
            });
            remapped_count += 1;
        } else if let Some(target_spec) = target_schema.params.get(src_id) {
            let clamped = raw_val.clamp(target_spec.min_value, target_spec.max_value);
            values.insert(*src_id, clamped);
            actions.push(MigrationAction::Retained {
                param_id: *src_id,
                value: clamped,
            });
            retained_count += 1;
        } else {
            actions.push(MigrationAction::DroppedRemoved {
                param_id: *src_id,
                old_value: *raw_val,
            });
            dropped_count += 1;
        }
    }

    for (target_id, target_spec) in &target_schema.params {
        if !values.contains_key(target_id) {
            values.insert(*target_id, target_spec.default_value);
            actions.push(MigrationAction::BackfilledDefault {
                param_id: *target_id,
                default_value: target_spec.default_value,
            });
            backfilled_count += 1;
        }
    }

    Ok(ParamMigrationResult {
        direction: plan.direction,
        values,
        actions,
        retained_count,
        remapped_count,
        backfilled_count,
        dropped_count,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCompatEntry {
    pub plugin_id: String,
    pub host_range: VersionRange,
    pub min_abi_version: SemVer,
    pub max_abi_version: SemVer,
    pub plugin_version: SemVer,
    pub safe_bypass_recommended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatDecision {
    Compatible,
    CompatibleWithMigration,
    DeprecatedLoad,
    SafeBypassRequired,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatEvaluation {
    pub plugin_id: String,
    pub decision: CompatDecision,
    pub abi_level: AbiChangeLevel,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginCompatMatrix {
    pub entries: BTreeMap<String, PluginCompatEntry>,
}

impl PluginCompatMatrix {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert_entry(&mut self, entry: PluginCompatEntry) -> Result<(), CompatError> {
        if !is_valid_plugin_id(&entry.plugin_id) {
            return Err(CompatError::InvalidPluginId {
                plugin_id: entry.plugin_id,
            });
        }
        if entry.min_abi_version > entry.max_abi_version {
            return Err(CompatError::IncompatibleHost {
                plugin_id: entry.plugin_id,
            });
        }
        if !self.entries.contains_key(&entry.plugin_id) && self.entries.len() >= MAX_MATRIX_ENTRIES
        {
            return Err(CompatError::TooManyEntries {
                count: self.entries.len() + 1,
            });
        }
        self.entries.insert(entry.plugin_id.clone(), entry);
        Ok(())
    }

    pub fn evaluate(
        &self,
        plugin_id: &str,
        host_version: &SemVer,
        host_abi: &SemVer,
    ) -> Result<CompatEvaluation, CompatError> {
        let entry = self
            .entries
            .get(plugin_id)
            .ok_or_else(|| CompatError::InvalidPluginId {
                plugin_id: plugin_id.to_string(),
            })?;

        let host_ok = entry.host_range.matches(host_version);
        let abi_level = classify_abi_level(&entry.min_abi_version, host_abi);
        let abi_in_bounds =
            host_abi >= &entry.min_abi_version && host_abi <= &entry.max_abi_version;

        let (decision, reason_zh) = if !host_ok {
            if entry.safe_bypass_recommended {
                (
                    CompatDecision::SafeBypassRequired,
                    String::from("当前宿主版本不在声明范围内，建议启用安全旁通加载"),
                )
            } else {
                (
                    CompatDecision::Rejected,
                    String::from("当前宿主版本不在插件兼容范围内，已拒绝加载"),
                )
            }
        } else if !abi_in_bounds {
            if abi_level == AbiChangeLevel::Breaking {
                if entry.safe_bypass_recommended {
                    (
                        CompatDecision::SafeBypassRequired,
                        String::from("接口主版本不兼容，建议安全旁通或降级扩展版本"),
                    )
                } else {
                    (
                        CompatDecision::Rejected,
                        String::from("接口主版本存在破坏性差异，已拒绝加载"),
                    )
                }
            } else {
                (
                    CompatDecision::CompatibleWithMigration,
                    String::from("接口版本超出上限但属非破坏性差异，需迁移参数后加载"),
                )
            }
        } else if abi_level == AbiChangeLevel::MinorAdditive {
            (
                CompatDecision::CompatibleWithMigration,
                String::from("接口次版本兼容，加载前建议执行参数迁移与默认值回填"),
            )
        } else if entry.safe_bypass_recommended {
            (
                CompatDecision::DeprecatedLoad,
                String::from("插件标记为建议旁通状态，可继续加载但建议安排升级"),
            )
        } else {
            (
                CompatDecision::Compatible,
                String::from("宿主版本与接口版本均完全兼容，可安全加载"),
            )
        };

        Ok(CompatEvaluation {
            plugin_id: entry.plugin_id.clone(),
            decision,
            abi_level,
            reason_zh,
        })
    }

    pub fn evaluate_all(
        &self,
        host_version: &SemVer,
        host_abi: &SemVer,
    ) -> Result<Vec<CompatEvaluation>, CompatError> {
        if self.entries.is_empty() {
            return Err(CompatError::EmptyMatrix);
        }
        let mut results = Vec::with_capacity(self.entries.len());
        for plugin_id in self.entries.keys() {
            results.push(self.evaluate(plugin_id, host_version, host_abi)?);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
