use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MIGRATION_SPEC_SCHEMA_VERSION: u32 = 1;
pub const EXTRA_KEY_PARAM_MIGRATION_SPEC: &str = "plugin_param_migration_spec_v1";
pub const MAX_PARAMS_PER_PRESET: usize = 512;
pub const MAX_MIGRATION_RULES: usize = 512;
pub const MAX_MIGRATION_STEPS_PER_PARAM: usize = 64;
pub const MAX_ENUM_VARIANTS: usize = 128;
pub const MAX_IDENTIFIER_BYTES: usize = 96;
pub const MAX_JSON_BYTES: usize = 1_048_576;
pub const MAX_JSON_DEPTH: usize = 32;

const PARAM_ID_DOMAIN_V1: &[u8] = b"UBDAW-PARAM-STABLE-ID-V1\0";
const REPORT_HASH_DOMAIN_V1: &[u8] = b"UBDAW-MIGRATION-REPORT-V1\0";
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SchemaVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    pub fn new(min: f64, max: f64) -> Result<Self, MigrationError> {
        let range = Self { min, max };
        if !range.is_valid() {
            return Err(MigrationError::InvalidValueRange {
                detail: format!("{min}..{max}"),
            });
        }
        Ok(range)
    }

    pub fn is_valid(&self) -> bool {
        self.min.is_finite() && self.max.is_finite() && self.min < self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamValue {
    Scalar(f64),
    EnumIndex(u32),
    Toggle(bool),
}

impl ParamValue {
    pub fn normalize(self) -> Result<Self, MigrationError> {
        match self {
            Self::Scalar(v) => {
                if !v.is_finite() {
                    return Err(MigrationError::NonFiniteNumber);
                }
                if v == 0.0 {
                    Ok(Self::Scalar(0.0))
                } else {
                    Ok(Self::Scalar(v))
                }
            }
            other => Ok(other),
        }
    }

    fn kind_tag(self) -> u8 {
        match self {
            Self::Scalar(_) => 1,
            Self::EnumIndex(_) => 2,
            Self::Toggle(_) => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationOp {
    Rename {
        target_key: String,
    },
    RemapRange {
        target_key: String,
        source_range: ValueRange,
        target_range: ValueRange,
        clamp: bool,
    },
    ReplaceEnum {
        target_key: String,
        mapping: BTreeMap<u32, u32>,
        fallback_index: Option<u32>,
    },
    Deprecate {
        fallback_value: ParamValue,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationRule {
    pub rule_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub source_key: String,
    pub op: MigrationOp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationSpec {
    pub schema_version: u32,
    pub extension_id: String,
    pub current_version: SchemaVersion,
    pub rules: Vec<MigrationRule>,
    pub defaults: BTreeMap<String, ParamValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub extension_id: String,
    pub version: SchemaVersion,
    pub values: BTreeMap<String, ParamValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MigrationChangeKind {
    Unchanged,
    Renamed,
    RangeRemapped,
    EnumReplaced,
    DeprecatedFallback,
    AddedDefault,
    MissingRule,
}

impl MigrationChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Renamed => "renamed",
            Self::RangeRemapped => "range_remapped",
            Self::EnumReplaced => "enum_replaced",
            Self::DeprecatedFallback => "deprecated_fallback",
            Self::AddedDefault => "added_default",
            Self::MissingRule => "missing_rule",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationDiagnosticEntry {
    pub source_key: String,
    pub target_key: String,
    pub stable_id_hex: String,
    pub kind: MigrationChangeKind,
    pub applied_rules: Vec<String>,
    pub before: Option<ParamValue>,
    pub after: Option<ParamValue>,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReport {
    pub extension_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub migrated_preset: PresetSnapshot,
    pub diagnostics: Vec<MigrationDiagnosticEntry>,
    pub report_hash_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationError {
    UnsupportedSchemaVersion {
        found: u32,
    },
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    TooManyRules {
        count: usize,
        limit: usize,
    },
    TooManyParams {
        count: usize,
        limit: usize,
    },
    TooManyEnumVariants {
        rule_id: String,
        count: usize,
    },
    DuplicateRuleId {
        rule_id: String,
    },
    DuplicateRuleSource {
        source_key: String,
        from_version: String,
    },
    InvalidVersionOrder {
        rule_id: String,
    },
    InvalidValueRange {
        detail: String,
    },
    NonFiniteNumber,
    CycleDetected {
        path: String,
    },
    StepLimitExceeded {
        source_key: String,
    },
    ExtensionMismatch {
        expected: String,
        found: String,
    },
    TargetVersionBehind {
        preset_version: String,
        target_version: String,
    },
    TypeMismatch {
        rule_id: String,
        source_key: String,
    },
    UnmappedEnumValue {
        rule_id: String,
        value: u32,
    },
    CodecError {
        message: String,
    },
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found } => {
                write!(f, "不支持的架构版本：{found}")
            }
            Self::InvalidIdentifier { field, value } => {
                write!(f, "标识符不合法（{field}）：{value}")
            }
            Self::TooManyRules { count, limit } => {
                write!(f, "迁移规则数量超过上限：{count} > {limit}")
            }
            Self::TooManyParams { count, limit } => {
                write!(f, "参数数量超过上限：{count} > {limit}")
            }
            Self::TooManyEnumVariants { rule_id, count } => {
                write!(f, "枚举映射项超过上限（规则 {rule_id}）：{count}")
            }
            Self::DuplicateRuleId { rule_id } => {
                write!(f, "迁移规则标识重复：{rule_id}")
            }
            Self::DuplicateRuleSource {
                source_key,
                from_version,
            } => {
                write!(
                    f,
                    "同一版本下重复定义来源参数规则：{source_key}@{from_version}"
                )
            }
            Self::InvalidVersionOrder { rule_id } => {
                write!(f, "迁移规则目标版本必须高于来源版本：{rule_id}")
            }
            Self::InvalidValueRange { detail } => {
                write!(f, "数值区间非法：{detail}")
            }
            Self::NonFiniteNumber => write!(f, "存在非有限浮点数"),
            Self::CycleDetected { path } => {
                write!(f, "检测到参数迁移环路：{path}")
            }
            Self::StepLimitExceeded { source_key } => {
                write!(f, "参数迁移链步数超过上限：{source_key}")
            }
            Self::ExtensionMismatch { expected, found } => {
                write!(f, "扩展标识不匹配：预期 {expected}，实际 {found}")
            }
            Self::TargetVersionBehind {
                preset_version,
                target_version,
            } => {
                write!(
                    f,
                    "预设版本高于目标规格版本：{preset_version} > {target_version}"
                )
            }
            Self::TypeMismatch {
                rule_id,
                source_key,
            } => {
                write!(
                    f,
                    "参数值类型与迁移规则不匹配（规则 {rule_id}，参数 {source_key}）"
                )
            }
            Self::UnmappedEnumValue { rule_id, value } => {
                write!(
                    f,
                    "枚举值缺少映射且未设置回退项（规则 {rule_id}，值 {value}）"
                )
            }
            Self::CodecError { message } => {
                write!(f, "文本编解码失败：{message}")
            }
        }
    }
}

impl std::error::Error for MigrationError {}

struct Fnv1aHasher {
    state: u64,
}

impl Fnv1aHasher {
    fn new(domain: &[u8]) -> Self {
        let mut hasher = Self {
            state: FNV1A_OFFSET_BASIS,
        };
        hasher.write_bytes(domain);
        hasher
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_str(&mut self, value: &str) {
        self.write_u64(value.len() as u64);
        self.write_bytes(value.as_bytes());
    }

    fn write_version(&mut self, version: SchemaVersion) {
        self.write_u16(version.major);
        self.write_u16(version.minor);
        self.write_u16(version.patch);
    }

    fn write_value(&mut self, value: ParamValue) {
        self.write_u8(value.kind_tag());
        match value {
            ParamValue::Scalar(v) => {
                let normalized = if v == 0.0 { 0.0f64 } else { v };
                self.write_u64(normalized.to_bits());
            }
            ParamValue::EnumIndex(idx) => self.write_u32(idx),
            ParamValue::Toggle(flag) => self.write_u8(u8::from(flag)),
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

fn is_valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_IDENTIFIER_BYTES {
        return false;
    }
    if value.starts_with('.') || value.ends_with('.') || value.contains("..") {
        return false;
    }
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn check_identifier(field: &'static str, value: &str) -> Result<(), MigrationError> {
    if !is_valid_identifier(value) {
        return Err(MigrationError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn compute_stable_param_id(
    extension_id: &str,
    canonical_key: &str,
) -> Result<u64, MigrationError> {
    check_identifier("扩展标识", extension_id)?;
    check_identifier("参数键", canonical_key)?;
    let mut hasher = Fnv1aHasher::new(PARAM_ID_DOMAIN_V1);
    hasher.write_str(extension_id);
    hasher.write_u8(0);
    hasher.write_str(canonical_key);
    Ok(hasher.finish())
}

pub fn format_stable_param_id_hex(id: u64) -> String {
    format!("{id:016x}")
}

pub fn compute_short_automation_id(
    extension_id: &str,
    canonical_key: &str,
) -> Result<u32, MigrationError> {
    let full = compute_stable_param_id(extension_id, canonical_key)?;
    let folded = (full as u32) ^ ((full >> 32) as u32);
    Ok(if folded == 0 { 1 } else { folded })
}

fn detect_key_cycles(rules: &[MigrationRule]) -> Result<(), MigrationError> {
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rule in rules {
        let target_opt = match &rule.op {
            MigrationOp::Rename { target_key } => {
                if target_key == &rule.source_key {
                    return Err(MigrationError::CycleDetected {
                        path: format!("{} -> {}", rule.source_key, target_key),
                    });
                }
                Some(target_key.as_str())
            }
            MigrationOp::RemapRange { target_key, .. }
            | MigrationOp::ReplaceEnum { target_key, .. } => {
                if target_key != &rule.source_key {
                    Some(target_key.as_str())
                } else {
                    None
                }
            }
            MigrationOp::Deprecate { .. } => None,
        };
        if let Some(target_key) = target_opt {
            adjacency
                .entry(rule.source_key.clone())
                .or_default()
                .insert(target_key.to_string());
        }
    }

    let mut colors: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();

    for node in adjacency.keys() {
        if colors.get(node).copied().unwrap_or(0) == 0 {
            dfs_cycle(node, &adjacency, &mut colors, &mut stack)?;
        }
    }
    Ok(())
}

fn dfs_cycle(
    node: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    colors: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
) -> Result<(), MigrationError> {
    colors.insert(node.to_string(), 1);
    stack.push(node.to_string());

    if let Some(neighbors) = adjacency.get(node) {
        for next in neighbors {
            let color = colors.get(next).copied().unwrap_or(0);
            if color == 1 {
                let start = stack.iter().position(|item| item == next).unwrap_or(0);
                let mut cycle: Vec<String> = stack[start..].to_vec();
                cycle.push(next.clone());
                return Err(MigrationError::CycleDetected {
                    path: cycle.join(" -> "),
                });
            }
            if color == 0 {
                dfs_cycle(next, adjacency, colors, stack)?;
            }
        }
    }

    stack.pop();
    colors.insert(node.to_string(), 2);
    Ok(())
}

pub fn validate_migration_spec(spec: &MigrationSpec) -> Result<(), MigrationError> {
    if spec.schema_version != MIGRATION_SPEC_SCHEMA_VERSION {
        return Err(MigrationError::UnsupportedSchemaVersion {
            found: spec.schema_version,
        });
    }
    check_identifier("扩展标识", &spec.extension_id)?;
    if spec.rules.len() > MAX_MIGRATION_RULES {
        return Err(MigrationError::TooManyRules {
            count: spec.rules.len(),
            limit: MAX_MIGRATION_RULES,
        });
    }
    if spec.defaults.len() > MAX_PARAMS_PER_PRESET {
        return Err(MigrationError::TooManyParams {
            count: spec.defaults.len(),
            limit: MAX_PARAMS_PER_PRESET,
        });
    }

    for (key, value) in &spec.defaults {
        check_identifier("默认参数键", key)?;
        let _ = value.normalize()?;
    }

    let mut seen_rule_ids = BTreeSet::new();
    let mut seen_sources = BTreeSet::new();

    for rule in &spec.rules {
        check_identifier("规则标识", &rule.rule_id)?;
        check_identifier("来源参数键", &rule.source_key)?;

        if !seen_rule_ids.insert(rule.rule_id.as_str()) {
            return Err(MigrationError::DuplicateRuleId {
                rule_id: rule.rule_id.clone(),
            });
        }
        if rule.from_version >= rule.to_version {
            return Err(MigrationError::InvalidVersionOrder {
                rule_id: rule.rule_id.clone(),
            });
        }
        if !seen_sources.insert((rule.source_key.as_str(), rule.from_version)) {
            return Err(MigrationError::DuplicateRuleSource {
                source_key: rule.source_key.clone(),
                from_version: rule.from_version.to_string(),
            });
        }

        match &rule.op {
            MigrationOp::Rename { target_key } => {
                check_identifier("目标参数键", target_key)?;
            }
            MigrationOp::RemapRange {
                target_key,
                source_range,
                target_range,
                ..
            } => {
                check_identifier("目标参数键", target_key)?;
                if !source_range.is_valid() {
                    return Err(MigrationError::InvalidValueRange {
                        detail: format!("{}..{}", source_range.min, source_range.max),
                    });
                }
                if !target_range.is_valid() {
                    return Err(MigrationError::InvalidValueRange {
                        detail: format!("{}..{}", target_range.min, target_range.max),
                    });
                }
            }
            MigrationOp::ReplaceEnum {
                target_key,
                mapping,
                ..
            } => {
                check_identifier("目标参数键", target_key)?;
                if mapping.len() > MAX_ENUM_VARIANTS {
                    return Err(MigrationError::TooManyEnumVariants {
                        rule_id: rule.rule_id.clone(),
                        count: mapping.len(),
                    });
                }
            }
            MigrationOp::Deprecate {
                fallback_value,
                reason_zh,
            } => {
                let _ = fallback_value.normalize()?;
                if reason_zh.len() > MAX_IDENTIFIER_BYTES * 2 {
                    return Err(MigrationError::InvalidIdentifier {
                        field: "弃用原因",
                        value: reason_zh.clone(),
                    });
                }
            }
        }
    }

    detect_key_cycles(&spec.rules)?;
    Ok(())
}

pub fn validate_preset(preset: &PresetSnapshot) -> Result<(), MigrationError> {
    check_identifier("扩展标识", &preset.extension_id)?;
    if preset.values.len() > MAX_PARAMS_PER_PRESET {
        return Err(MigrationError::TooManyParams {
            count: preset.values.len(),
            limit: MAX_PARAMS_PER_PRESET,
        });
    }
    for (key, value) in &preset.values {
        check_identifier("预设参数键", key)?;
        let _ = value.normalize()?;
    }
    Ok(())
}

fn find_next_rule<'a>(
    spec: &'a MigrationSpec,
    key: &str,
    version: SchemaVersion,
) -> Option<&'a MigrationRule> {
    spec.rules
        .iter()
        .filter(|rule| {
            rule.source_key == key
                && rule.from_version >= version
                && rule.to_version <= spec.current_version
        })
        .min_by_key(|rule| (rule.from_version, rule.to_version, rule.rule_id.as_str()))
}

fn apply_remap(
    value: f64,
    source_range: ValueRange,
    target_range: ValueRange,
    clamp: bool,
) -> Result<f64, MigrationError> {
    let ratio = (value - source_range.min) / (source_range.max - source_range.min);
    let mapped = target_range.min + ratio * (target_range.max - target_range.min);
    let result = if clamp {
        mapped.clamp(target_range.min, target_range.max)
    } else {
        mapped
    };
    if !result.is_finite() {
        return Err(MigrationError::NonFiniteNumber);
    }
    Ok(if result == 0.0 { 0.0 } else { result })
}

fn compute_report_hash(report: &MigrationReport) -> String {
    let mut hasher = Fnv1aHasher::new(REPORT_HASH_DOMAIN_V1);
    hasher.write_str(&report.extension_id);
    hasher.write_version(report.from_version);
    hasher.write_version(report.to_version);
    hasher.write_u64(report.migrated_preset.values.len() as u64);
    for (key, value) in &report.migrated_preset.values {
        hasher.write_str(key);
        hasher.write_value(*value);
    }
    hasher.write_u64(report.diagnostics.len() as u64);
    for entry in &report.diagnostics {
        hasher.write_str(&entry.source_key);
        hasher.write_str(&entry.target_key);
        hasher.write_str(&entry.stable_id_hex);
        hasher.write_str(entry.kind.as_str());
        hasher.write_u64(entry.applied_rules.len() as u64);
        for rule_id in &entry.applied_rules {
            hasher.write_str(rule_id);
        }
        match entry.before {
            Some(v) => {
                hasher.write_u8(1);
                hasher.write_value(v);
            }
            None => hasher.write_u8(0),
        }
        match entry.after {
            Some(v) => {
                hasher.write_u8(1);
                hasher.write_value(v);
            }
            None => hasher.write_u8(0),
        }
    }
    format_stable_param_id_hex(hasher.finish())
}

pub fn migrate_preset(
    spec: &MigrationSpec,
    preset: &PresetSnapshot,
) -> Result<MigrationReport, MigrationError> {
    validate_migration_spec(spec)?;
    validate_preset(preset)?;

    if preset.extension_id != spec.extension_id {
        return Err(MigrationError::ExtensionMismatch {
            expected: spec.extension_id.clone(),
            found: preset.extension_id.clone(),
        });
    }
    if preset.version > spec.current_version {
        return Err(MigrationError::TargetVersionBehind {
            preset_version: preset.version.to_string(),
            target_version: spec.current_version.to_string(),
        });
    }

    let mut migrated_values: BTreeMap<String, ParamValue> = BTreeMap::new();
    let mut diagnostics: Vec<MigrationDiagnosticEntry> = Vec::new();

    for (source_key, raw_value) in &preset.values {
        let before_value = raw_value.normalize()?;
        let mut current_key = source_key.clone();
        let mut current_version = preset.version;
        let mut current_value = before_value;
        let mut applied_rules: Vec<String> = Vec::new();
        let mut kind = MigrationChangeKind::Unchanged;
        let mut note_zh = String::from("参数保持不变");
        let mut steps = 0usize;

        while current_version < spec.current_version {
            let Some(rule) = find_next_rule(spec, &current_key, current_version) else {
                break;
            };
            steps += 1;
            if steps > MAX_MIGRATION_STEPS_PER_PARAM {
                return Err(MigrationError::StepLimitExceeded {
                    source_key: source_key.clone(),
                });
            }
            applied_rules.push(rule.rule_id.clone());
            match &rule.op {
                MigrationOp::Rename { target_key } => {
                    current_key = target_key.clone();
                    current_version = rule.to_version;
                    kind = MigrationChangeKind::Renamed;
                    note_zh = format!("参数已重命名并迁至版本 {}", rule.to_version);
                }
                MigrationOp::RemapRange {
                    target_key,
                    source_range,
                    target_range,
                    clamp,
                } => {
                    let ParamValue::Scalar(v) = current_value else {
                        return Err(MigrationError::TypeMismatch {
                            rule_id: rule.rule_id.clone(),
                            source_key: current_key,
                        });
                    };
                    let mapped = apply_remap(v, *source_range, *target_range, *clamp)?;
                    current_value = ParamValue::Scalar(mapped);
                    current_key = target_key.clone();
                    current_version = rule.to_version;
                    kind = MigrationChangeKind::RangeRemapped;
                    note_zh = format!("参数已完成区间重映射并迁至版本 {}", rule.to_version);
                }
                MigrationOp::ReplaceEnum {
                    target_key,
                    mapping,
                    fallback_index,
                } => {
                    let ParamValue::EnumIndex(idx) = current_value else {
                        return Err(MigrationError::TypeMismatch {
                            rule_id: rule.rule_id.clone(),
                            source_key: current_key,
                        });
                    };
                    let next_idx = if let Some(&mapped_idx) = mapping.get(&idx) {
                        mapped_idx
                    } else if let Some(fb) = fallback_index {
                        *fb
                    } else {
                        return Err(MigrationError::UnmappedEnumValue {
                            rule_id: rule.rule_id.clone(),
                            value: idx,
                        });
                    };
                    current_value = ParamValue::EnumIndex(next_idx);
                    current_key = target_key.clone();
                    current_version = rule.to_version;
                    kind = MigrationChangeKind::EnumReplaced;
                    note_zh = format!("枚举参数已完成替换并迁至版本 {}", rule.to_version);
                }
                MigrationOp::Deprecate {
                    fallback_value,
                    reason_zh,
                } => {
                    current_value = fallback_value.normalize()?;
                    current_version = rule.to_version;
                    kind = MigrationChangeKind::DeprecatedFallback;
                    note_zh = if reason_zh.is_empty() {
                        String::from("参数已弃用并回退至默认值")
                    } else {
                        format!("参数已弃用并回退至默认值：{reason_zh}")
                    };
                }
            }
        }

        if applied_rules.is_empty()
            && preset.version < spec.current_version
            && !spec.defaults.contains_key(&current_key)
        {
            kind = MigrationChangeKind::MissingRule;
            note_zh = String::from("未匹配到迁移规则，已保留原值");
        }

        let stable_id_hex =
            format_stable_param_id_hex(compute_stable_param_id(&spec.extension_id, &current_key)?);
        migrated_values.insert(current_key.clone(), current_value);
        diagnostics.push(MigrationDiagnosticEntry {
            source_key: source_key.clone(),
            target_key: current_key,
            stable_id_hex,
            kind,
            applied_rules,
            before: Some(before_value),
            after: Some(current_value),
            note_zh,
        });
    }

    for (default_key, default_value) in &spec.defaults {
        if !migrated_values.contains_key(default_key) {
            let normalized = default_value.normalize()?;
            let stable_id_hex = format_stable_param_id_hex(compute_stable_param_id(
                &spec.extension_id,
                default_key,
            )?);
            migrated_values.insert(default_key.clone(), normalized);
            diagnostics.push(MigrationDiagnosticEntry {
                source_key: default_key.clone(),
                target_key: default_key.clone(),
                stable_id_hex,
                kind: MigrationChangeKind::AddedDefault,
                applied_rules: Vec::new(),
                before: None,
                after: Some(normalized),
                note_zh: String::from("已补充目标版本默认参数值"),
            });
        }
    }

    diagnostics.sort_by(|a, b| {
        a.target_key
            .cmp(&b.target_key)
            .then_with(|| a.source_key.cmp(&b.source_key))
    });

    let migrated_preset = PresetSnapshot {
        extension_id: spec.extension_id.clone(),
        version: spec.current_version,
        values: migrated_values,
    };

    let mut report = MigrationReport {
        extension_id: spec.extension_id.clone(),
        from_version: preset.version,
        to_version: spec.current_version,
        migrated_preset,
        diagnostics,
        report_hash_hex: String::new(),
    };
    report.report_hash_hex = compute_report_hash(&report);
    Ok(report)
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

fn push_escaped_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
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

fn format_json_f64(value: f64) -> Result<String, MigrationError> {
    if !value.is_finite() {
        return Err(MigrationError::NonFiniteNumber);
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    Ok(format!("{normalized}"))
}

fn write_json_value(out: &mut String, value: &JsonValue) -> Result<(), MigrationError> {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => out.push_str(&format_json_f64(*n)?),
        JsonValue::String(s) => push_escaped_str(out, s),
        JsonValue::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_value(out, item)?;
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (idx, (key, item)) in map.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                push_escaped_str(out, key);
                out.push(':');
                write_json_value(out, item)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn codec_err(msg: &str) -> MigrationError {
        MigrationError::CodecError {
            message: msg.to_string(),
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\n' | b'\r' | b'\t' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn consume(&mut self, expected: u8) -> Result<(), MigrationError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(Self::codec_err("语法字符不匹配")),
        }
    }

    fn parse_root(mut self) -> Result<JsonValue, MigrationError> {
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(Self::codec_err("输入尾部存在多余内容"));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, MigrationError> {
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err(Self::codec_err("意外到达文本末尾"));
        };
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => Ok(JsonValue::String(self.parse_string()?)),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(Self::codec_err("无法识别的值起始字符")),
        }
    }

    fn parse_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, MigrationError> {
        if self.bytes.len().saturating_sub(self.pos) < expected.len() {
            return Err(Self::codec_err("字面量截断"));
        }
        if &self.bytes[self.pos..self.pos + expected.len()] != expected {
            return Err(Self::codec_err("字面量非法"));
        }
        self.pos += expected.len();
        Ok(value)
    }

    fn parse_hex4(&mut self) -> Result<u16, MigrationError> {
        if self.bytes.len().saturating_sub(self.pos) < 4 {
            return Err(Self::codec_err("转义编码不完整"));
        }
        let slice = &self.bytes[self.pos..self.pos + 4];
        let text = std::str::from_utf8(slice).map_err(|_| Self::codec_err("转义编码非法"))?;
        self.pos += 4;
        u16::from_str_radix(text, 16).map_err(|_| Self::codec_err("转义十六进制非法"))
    }

    fn parse_string(&mut self) -> Result<String, MigrationError> {
        self.consume(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(esc) = self.peek() else {
                    return Err(Self::codec_err("字符串转义未闭合"));
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xd800..=0xdbff).contains(&code) {
                            self.consume(b'\\')?;
                            self.consume(b'u')?;
                            let low = self.parse_hex4()?;
                            if !(0xdc00..=0xdfff).contains(&low) {
                                return Err(Self::codec_err("代理项编码非法"));
                            }
                            let combined = 0x10000
                                + (((u32::from(code) - 0xd800) << 10) | (u32::from(low) - 0xdc00));
                            let ch = char::from_u32(combined)
                                .ok_or_else(|| Self::codec_err("字符编码越界"))?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| Self::codec_err("字符编码越界"))?;
                            out.push(ch);
                        }
                    }
                    _ => return Err(Self::codec_err("不支持的转义字符")),
                }
            } else {
                let rest = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| Self::codec_err("字符串编码非法"))?;
                let Some(ch) = rest.chars().next() else {
                    return Err(Self::codec_err("字符串解析异常"));
                };
                if (ch as u32) < 0x20 {
                    return Err(Self::codec_err("字符串包含未转义控制字符"));
                }
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(Self::codec_err("字符串未闭合"))
    }

    fn parse_number(&mut self) -> Result<JsonValue, MigrationError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digit_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digit_start {
            return Err(Self::codec_err("数值缺少整数位"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(Self::codec_err("数值小数位非法"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(Self::codec_err("数值指数位非法"));
            }
        }
        let slice = &self.bytes[start..self.pos];
        let text = std::str::from_utf8(slice).map_err(|_| Self::codec_err("数值编码非法"))?;
        let parsed = text
            .parse::<f64>()
            .map_err(|_| Self::codec_err("数值解析失败"))?;
        if !parsed.is_finite() {
            return Err(MigrationError::NonFiniteNumber);
        }
        Ok(JsonValue::Number(if parsed == 0.0 { 0.0 } else { parsed }))
    }

    fn parse_array(&mut self) -> Result<JsonValue, MigrationError> {
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return Err(Self::codec_err("嵌套层级超过上限"));
        }
        self.consume(b'[')?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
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
                    self.depth -= 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(Self::codec_err("数组缺少分隔符或闭合符")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, MigrationError> {
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return Err(Self::codec_err("嵌套层级超过上限"));
        }
        self.consume(b'{')?;
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.consume(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(Self::codec_err("对象缺少分隔符或闭合符")),
            }
        }
    }
}

fn codec_err(msg: &str) -> MigrationError {
    MigrationError::CodecError {
        message: msg.to_string(),
    }
}

fn expect_obj(value: &JsonValue) -> Result<&BTreeMap<String, JsonValue>, MigrationError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(codec_err("预期为对象节点")),
    }
}

fn expect_arr(value: &JsonValue) -> Result<&[JsonValue], MigrationError> {
    match value {
        JsonValue::Array(arr) => Ok(arr.as_slice()),
        _ => Err(codec_err("预期为数组节点")),
    }
}

fn expect_str<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, MigrationError> {
    match map.get(key) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        _ => Err(codec_err("缺少或非法的字符串字段")),
    }
}

fn expect_f64(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<f64, MigrationError> {
    match map.get(key) {
        Some(JsonValue::Number(n)) if n.is_finite() => Ok(*n),
        _ => Err(codec_err("缺少或非法的数值字段")),
    }
}

fn expect_u32(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, MigrationError> {
    let n = expect_f64(map, key)?;
    if n < 0.0 || n > f64::from(u32::MAX) || n.fract() != 0.0 {
        return Err(codec_err("整数字段越界"));
    }
    Ok(n as u32)
}

fn expect_u16(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u16, MigrationError> {
    let n = expect_u32(map, key)?;
    u16::try_from(n).map_err(|_| codec_err("短整数字段越界"))
}

fn expect_bool(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, MigrationError> {
    match map.get(key) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        _ => Err(codec_err("缺少或非法的布尔字段")),
    }
}

fn version_to_json(v: SchemaVersion) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(String::from("major"), JsonValue::Number(f64::from(v.major)));
    map.insert(String::from("minor"), JsonValue::Number(f64::from(v.minor)));
    map.insert(String::from("patch"), JsonValue::Number(f64::from(v.patch)));
    JsonValue::Object(map)
}

fn version_from_json(value: &JsonValue) -> Result<SchemaVersion, MigrationError> {
    let map = expect_obj(value)?;
    Ok(SchemaVersion::new(
        expect_u16(map, "major")?,
        expect_u16(map, "minor")?,
        expect_u16(map, "patch")?,
    ))
}

fn range_to_json(range: ValueRange) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(String::from("min"), JsonValue::Number(range.min));
    map.insert(String::from("max"), JsonValue::Number(range.max));
    JsonValue::Object(map)
}

fn range_from_json(value: &JsonValue) -> Result<ValueRange, MigrationError> {
    let map = expect_obj(value)?;
    ValueRange::new(expect_f64(map, "min")?, expect_f64(map, "max")?)
}

fn param_value_to_json(value: ParamValue) -> JsonValue {
    let mut map = BTreeMap::new();
    match value {
        ParamValue::Scalar(v) => {
            map.insert(
                String::from("type"),
                JsonValue::String(String::from("scalar")),
            );
            map.insert(String::from("value"), JsonValue::Number(v));
        }
        ParamValue::EnumIndex(idx) => {
            map.insert(
                String::from("type"),
                JsonValue::String(String::from("enum")),
            );
            map.insert(String::from("value"), JsonValue::Number(f64::from(idx)));
        }
        ParamValue::Toggle(flag) => {
            map.insert(
                String::from("type"),
                JsonValue::String(String::from("toggle")),
            );
            map.insert(String::from("value"), JsonValue::Bool(flag));
        }
    }
    JsonValue::Object(map)
}

fn param_value_from_json(value: &JsonValue) -> Result<ParamValue, MigrationError> {
    let map = expect_obj(value)?;
    match expect_str(map, "type")? {
        "scalar" => ParamValue::Scalar(expect_f64(map, "value")?).normalize(),
        "enum" => Ok(ParamValue::EnumIndex(expect_u32(map, "value")?)),
        "toggle" => Ok(ParamValue::Toggle(expect_bool(map, "value")?)),
        _ => Err(codec_err("未知的参数值类型")),
    }
}

fn op_to_json(op: &MigrationOp) -> JsonValue {
    let mut map = BTreeMap::new();
    match op {
        MigrationOp::Rename { target_key } => {
            map.insert(
                String::from("op"),
                JsonValue::String(String::from("rename")),
            );
            map.insert(
                String::from("target_key"),
                JsonValue::String(target_key.clone()),
            );
        }
        MigrationOp::RemapRange {
            target_key,
            source_range,
            target_range,
            clamp,
        } => {
            map.insert(
                String::from("op"),
                JsonValue::String(String::from("remap_range")),
            );
            map.insert(
                String::from("target_key"),
                JsonValue::String(target_key.clone()),
            );
            map.insert(String::from("source_range"), range_to_json(*source_range));
            map.insert(String::from("target_range"), range_to_json(*target_range));
            map.insert(String::from("clamp"), JsonValue::Bool(*clamp));
        }
        MigrationOp::ReplaceEnum {
            target_key,
            mapping,
            fallback_index,
        } => {
            map.insert(
                String::from("op"),
                JsonValue::String(String::from("replace_enum")),
            );
            map.insert(
                String::from("target_key"),
                JsonValue::String(target_key.clone()),
            );
            let mut mapped = BTreeMap::new();
            for (&k, &v) in mapping {
                mapped.insert(k.to_string(), JsonValue::Number(f64::from(v)));
            }
            map.insert(String::from("mapping"), JsonValue::Object(mapped));
            map.insert(
                String::from("fallback_index"),
                match fallback_index {
                    Some(idx) => JsonValue::Number(f64::from(*idx)),
                    None => JsonValue::Null,
                },
            );
        }
        MigrationOp::Deprecate {
            fallback_value,
            reason_zh,
        } => {
            map.insert(
                String::from("op"),
                JsonValue::String(String::from("deprecate")),
            );
            map.insert(
                String::from("fallback_value"),
                param_value_to_json(*fallback_value),
            );
            map.insert(
                String::from("reason_zh"),
                JsonValue::String(reason_zh.clone()),
            );
        }
    }
    JsonValue::Object(map)
}

fn op_from_json(value: &JsonValue) -> Result<MigrationOp, MigrationError> {
    let map = expect_obj(value)?;
    match expect_str(map, "op")? {
        "rename" => Ok(MigrationOp::Rename {
            target_key: expect_str(map, "target_key")?.to_string(),
        }),
        "remap_range" => Ok(MigrationOp::RemapRange {
            target_key: expect_str(map, "target_key")?.to_string(),
            source_range: range_from_json(
                map.get("source_range")
                    .ok_or_else(|| codec_err("缺少来源区间字段"))?,
            )?,
            target_range: range_from_json(
                map.get("target_range")
                    .ok_or_else(|| codec_err("缺少目标区间字段"))?,
            )?,
            clamp: expect_bool(map, "clamp")?,
        }),
        "replace_enum" => {
            let mapping_obj = expect_obj(
                map.get("mapping")
                    .ok_or_else(|| codec_err("缺少枚举映射表字段"))?,
            )?;
            let mut mapping = BTreeMap::new();
            for (k, v) in mapping_obj {
                let key = k.parse::<u32>().map_err(|_| codec_err("枚举映射键非法"))?;
                let val_num = match v {
                    JsonValue::Number(n)
                        if n.is_finite()
                            && *n >= 0.0
                            && *n <= f64::from(u32::MAX)
                            && n.fract() == 0.0 =>
                    {
                        *n as u32
                    }
                    _ => return Err(codec_err("枚举映射值非法")),
                };
                mapping.insert(key, val_num);
            }
            let fallback_index = match map.get("fallback_index") {
                Some(JsonValue::Null) | None => None,
                Some(JsonValue::Number(n))
                    if n.is_finite()
                        && *n >= 0.0
                        && *n <= f64::from(u32::MAX)
                        && n.fract() == 0.0 =>
                {
                    Some(*n as u32)
                }
                _ => return Err(codec_err("枚举回退值非法")),
            };
            Ok(MigrationOp::ReplaceEnum {
                target_key: expect_str(map, "target_key")?.to_string(),
                mapping,
                fallback_index,
            })
        }
        "deprecate" => Ok(MigrationOp::Deprecate {
            fallback_value: param_value_from_json(
                map.get("fallback_value")
                    .ok_or_else(|| codec_err("缺少弃用回退值字段"))?,
            )?,
            reason_zh: expect_str(map, "reason_zh")?.to_string(),
        }),
        _ => Err(codec_err("未知的迁移操作类型")),
    }
}

pub fn encode_spec_json(spec: &MigrationSpec) -> Result<String, MigrationError> {
    validate_migration_spec(spec)?;
    let mut root = BTreeMap::new();
    root.insert(
        String::from("schema_version"),
        JsonValue::Number(f64::from(spec.schema_version)),
    );
    root.insert(
        String::from("extension_id"),
        JsonValue::String(spec.extension_id.clone()),
    );
    root.insert(
        String::from("current_version"),
        version_to_json(spec.current_version),
    );
    let mut rules_arr = Vec::with_capacity(spec.rules.len());
    for rule in &spec.rules {
        let mut r = BTreeMap::new();
        r.insert(
            String::from("rule_id"),
            JsonValue::String(rule.rule_id.clone()),
        );
        r.insert(
            String::from("from_version"),
            version_to_json(rule.from_version),
        );
        r.insert(String::from("to_version"), version_to_json(rule.to_version));
        r.insert(
            String::from("source_key"),
            JsonValue::String(rule.source_key.clone()),
        );
        r.insert(String::from("op"), op_to_json(&rule.op));
        rules_arr.push(JsonValue::Object(r));
    }
    root.insert(String::from("rules"), JsonValue::Array(rules_arr));

    let mut defaults_obj = BTreeMap::new();
    for (k, v) in &spec.defaults {
        defaults_obj.insert(k.clone(), param_value_to_json(*v));
    }
    root.insert(String::from("defaults"), JsonValue::Object(defaults_obj));

    let mut out = String::new();
    write_json_value(&mut out, &JsonValue::Object(root))?;
    Ok(out)
}

pub fn decode_spec_json(raw: &str) -> Result<MigrationSpec, MigrationError> {
    if raw.len() > MAX_JSON_BYTES {
        return Err(codec_err("输入文本超过大小上限"));
    }
    let root = JsonParser::new(raw).parse_root()?;
    let map = expect_obj(&root)?;
    let schema_version = expect_u32(map, "schema_version")?;
    let extension_id = expect_str(map, "extension_id")?.to_string();
    let current_version = version_from_json(
        map.get("current_version")
            .ok_or_else(|| codec_err("缺少当前版本字段"))?,
    )?;
    let rules_arr = expect_arr(
        map.get("rules")
            .ok_or_else(|| codec_err("缺少规则数组字段"))?,
    )?;
    let mut rules = Vec::with_capacity(rules_arr.len());
    for item in rules_arr {
        let r = expect_obj(item)?;
        rules.push(MigrationRule {
            rule_id: expect_str(r, "rule_id")?.to_string(),
            from_version: version_from_json(
                r.get("from_version")
                    .ok_or_else(|| codec_err("缺少规则来源版本字段"))?,
            )?,
            to_version: version_from_json(
                r.get("to_version")
                    .ok_or_else(|| codec_err("缺少规则目标版本字段"))?,
            )?,
            source_key: expect_str(r, "source_key")?.to_string(),
            op: op_from_json(r.get("op").ok_or_else(|| codec_err("缺少规则操作字段"))?)?,
        });
    }
    let defaults_obj = expect_obj(
        map.get("defaults")
            .ok_or_else(|| codec_err("缺少默认参数表字段"))?,
    )?;
    let mut defaults = BTreeMap::new();
    for (k, v) in defaults_obj {
        defaults.insert(k.clone(), param_value_from_json(v)?);
    }
    let spec = MigrationSpec {
        schema_version,
        extension_id,
        current_version,
        rules,
        defaults,
    };
    validate_migration_spec(&spec)?;
    Ok(spec)
}

pub fn encode_preset_json(preset: &PresetSnapshot) -> Result<String, MigrationError> {
    validate_preset(preset)?;
    let mut root = BTreeMap::new();
    root.insert(
        String::from("extension_id"),
        JsonValue::String(preset.extension_id.clone()),
    );
    root.insert(String::from("version"), version_to_json(preset.version));
    let mut values_obj = BTreeMap::new();
    for (k, v) in &preset.values {
        values_obj.insert(k.clone(), param_value_to_json(v.normalize()?));
    }
    root.insert(String::from("values"), JsonValue::Object(values_obj));
    let mut out = String::new();
    write_json_value(&mut out, &JsonValue::Object(root))?;
    Ok(out)
}

pub fn decode_preset_json(raw: &str) -> Result<PresetSnapshot, MigrationError> {
    if raw.len() > MAX_JSON_BYTES {
        return Err(codec_err("输入文本超过大小上限"));
    }
    let root = JsonParser::new(raw).parse_root()?;
    let map = expect_obj(&root)?;
    let extension_id = expect_str(map, "extension_id")?.to_string();
    let version = version_from_json(
        map.get("version")
            .ok_or_else(|| codec_err("缺少预设版本字段"))?,
    )?;
    let values_obj = expect_obj(
        map.get("values")
            .ok_or_else(|| codec_err("缺少预设值表字段"))?,
    )?;
    let mut values = BTreeMap::new();
    for (k, v) in values_obj {
        values.insert(k.clone(), param_value_from_json(v)?);
    }
    let preset = PresetSnapshot {
        extension_id,
        version,
        values,
    };
    validate_preset(&preset)?;
    Ok(preset)
}

pub fn encode_report_json(report: &MigrationReport) -> Result<String, MigrationError> {
    let mut root = BTreeMap::new();
    root.insert(
        String::from("extension_id"),
        JsonValue::String(report.extension_id.clone()),
    );
    root.insert(
        String::from("from_version"),
        version_to_json(report.from_version),
    );
    root.insert(
        String::from("to_version"),
        version_to_json(report.to_version),
    );
    root.insert(
        String::from("report_hash_hex"),
        JsonValue::String(report.report_hash_hex.clone()),
    );
    let mut diag_arr = Vec::with_capacity(report.diagnostics.len());
    for entry in &report.diagnostics {
        let mut d = BTreeMap::new();
        d.insert(
            String::from("source_key"),
            JsonValue::String(entry.source_key.clone()),
        );
        d.insert(
            String::from("target_key"),
            JsonValue::String(entry.target_key.clone()),
        );
        d.insert(
            String::from("stable_id_hex"),
            JsonValue::String(entry.stable_id_hex.clone()),
        );
        d.insert(
            String::from("kind"),
            JsonValue::String(entry.kind.as_str().to_string()),
        );
        d.insert(
            String::from("applied_rules"),
            JsonValue::Array(
                entry
                    .applied_rules
                    .iter()
                    .map(|r| JsonValue::String(r.clone()))
                    .collect(),
            ),
        );
        d.insert(
            String::from("before"),
            match entry.before {
                Some(v) => param_value_to_json(v),
                None => JsonValue::Null,
            },
        );
        d.insert(
            String::from("after"),
            match entry.after {
                Some(v) => param_value_to_json(v),
                None => JsonValue::Null,
            },
        );
        d.insert(
            String::from("note_zh"),
            JsonValue::String(entry.note_zh.clone()),
        );
        diag_arr.push(JsonValue::Object(d));
    }
    root.insert(String::from("diagnostics"), JsonValue::Array(diag_arr));
    let mut out = String::new();
    write_json_value(&mut out, &JsonValue::Object(root))?;
    Ok(out)
}

#[cfg(test)]
mod tests;
