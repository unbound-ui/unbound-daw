use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SchemaSemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SchemaSemVer {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(input: &str) -> Result<Self, MigrationSpecError> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 3 {
            return Err(MigrationSpecError::InvalidSemVer(format!(
                "语义版本号格式非法，必须为三段式主次修订号：{}",
                trimmed
            )));
        }
        let major = parts[0].parse::<u32>().map_err(|_| {
            MigrationSpecError::InvalidSemVer(format!("语义版本号主版本号解析失败：{}", trimmed))
        })?;
        let minor = parts[1].parse::<u32>().map_err(|_| {
            MigrationSpecError::InvalidSemVer(format!("语义版本号次版本号解析失败：{}", trimmed))
        })?;
        let patch = parts[2].parse::<u32>().map_err(|_| {
            MigrationSpecError::InvalidSemVer(format!("语义版本号修订号解析失败：{}", trimmed))
        })?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for SchemaSemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MigrationSpecError {
    InvalidPluginUid(String),
    InvalidSemVer(String),
    ChecksumMismatch {
        recorded: u64,
        computed: u64,
    },
    PluginUidMismatch {
        target_uid: String,
        actual_uid: String,
    },
    InvalidTransformSpec(String),
    DuplicateStepId(String),
    CycleDetected(Vec<SchemaSemVer>),
    BrokenMigrationChain {
        from: SchemaSemVer,
        to: SchemaSemVer,
        reachable: Vec<SchemaSemVer>,
    },
    ValueTypeMismatch {
        param_id: String,
        required_type: String,
        actual_type: String,
    },
    UnmappedEnumVariant {
        param_id: String,
        variant: String,
    },
    NonFiniteFloat {
        param_id: String,
    },
    DowngradeNotAllowedByForwardMigration {
        chunk_version: SchemaSemVer,
        target_version: SchemaSemVer,
    },
}

impl fmt::Display for MigrationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPluginUid(msg) => write!(f, "插件唯一标识无效：{}", msg),
            Self::InvalidSemVer(msg) => write!(f, "语义版本错误：{}", msg),
            Self::ChecksumMismatch { recorded, computed } => write!(
                f,
                "状态块校验和不匹配：包头记录为 {:#018x}，实际计算为 {:#018x}",
                recorded, computed
            ),
            Self::PluginUidMismatch {
                target_uid,
                actual_uid,
            } => write!(
                f,
                "状态块插件标识不匹配：迁移图归属 {}，实际状态块为 {}",
                target_uid, actual_uid
            ),
            Self::InvalidTransformSpec(msg) => write!(f, "参数重映射规则配置非法：{}", msg),
            Self::DuplicateStepId(step_id) => {
                write!(f, "迁移步骤标识重复注册：{}", step_id)
            }
            Self::CycleDetected(cycle) => {
                let path: Vec<String> = cycle.iter().map(|v| v.to_string()).collect();
                write!(f, "迁移图存在闭环依赖：{}", path.join(" -> "))
            }
            Self::BrokenMigrationChain {
                from,
                to,
                reachable,
            } => {
                let frontier: Vec<String> = reachable.iter().map(|v| v.to_string()).collect();
                write!(
                    f,
                    "迁移链断裂，无法从版本 {} 迁移至 {}；当前可达版本集合：[{}]",
                    from,
                    to,
                    frontier.join(", ")
                )
            }
            Self::ValueTypeMismatch {
                param_id,
                required_type,
                actual_type,
            } => write!(
                f,
                "参数 {} 数值类型不匹配：需要 {}，实际为 {}",
                param_id, required_type, actual_type
            ),
            Self::UnmappedEnumVariant { param_id, variant } => write!(
                f,
                "参数 {} 的离散枚举值 {} 缺少映射项且未配置回退值",
                param_id, variant
            ),
            Self::NonFiniteFloat { param_id } => {
                write!(f, "参数 {} 包含非有限浮点数，已拒绝处理", param_id)
            }
            Self::DowngradeNotAllowedByForwardMigration {
                chunk_version,
                target_version,
            } => write!(
                f,
                "状态块版本 {} 高于目标版本 {}，禁止通过正向迁移隐式降级，请改用向后兼容降级审计流程",
                chunk_version, target_version
            ),
        }
    }
}

impl std::error::Error for MigrationSpecError {}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    Enum(String),
    Bytes(Vec<u8>),
}

impl ParamValue {
    pub fn type_label(&self) -> &'static str {
        match self {
            Self::Float(_) => "浮点型",
            Self::Int(_) => "整型",
            Self::Bool(_) => "布尔型",
            Self::Enum(_) => "离散枚举型",
            Self::Bytes(_) => "字节数组型",
        }
    }

    pub fn validate(&self, param_id: &str) -> Result<(), MigrationSpecError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(MigrationSpecError::NonFiniteFloat {
                param_id: param_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn encode_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Float(v) => {
                out.push(1);
                let normalized = if *v == 0.0 { 0.0_f64 } else { *v };
                out.extend_from_slice(&normalized.to_le_bytes());
            }
            Self::Int(v) => {
                out.push(2);
                out.extend_from_slice(&v.to_le_bytes());
            }
            Self::Bool(v) => {
                out.push(3);
                out.push(u8::from(*v));
            }
            Self::Enum(s) => {
                out.push(4);
                out.extend_from_slice(&(s.len() as u32).to_le_bytes());
                out.extend_from_slice(s.as_bytes());
            }
            Self::Bytes(b) => {
                out.push(5);
                out.extend_from_slice(&(b.len() as u32).to_le_bytes());
                out.extend_from_slice(b);
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownFieldEntry {
    pub raw_bytes: Vec<u8>,
    pub origin_version: SchemaSemVer,
    pub preserved_hops: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginStateChunkHeader {
    pub plugin_uid: String,
    pub schema_version: SchemaSemVer,
    pub min_compatible_version: SchemaSemVer,
    pub checksum_fnv64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginStateChunk {
    pub header: PluginStateChunkHeader,
    pub parameters: BTreeMap<String, ParamValue>,
    pub unknown_fields: BTreeMap<String, UnknownFieldEntry>,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn compute_chunk_checksum(
    plugin_uid: &str,
    schema_version: SchemaSemVer,
    min_compatible_version: SchemaSemVer,
    parameters: &BTreeMap<String, ParamValue>,
    unknown_fields: &BTreeMap<String, UnknownFieldEntry>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &(plugin_uid.len() as u32).to_le_bytes());
    hash = fnv1a_update(hash, plugin_uid.as_bytes());
    hash = fnv1a_update(hash, &schema_version.major.to_le_bytes());
    hash = fnv1a_update(hash, &schema_version.minor.to_le_bytes());
    hash = fnv1a_update(hash, &schema_version.patch.to_le_bytes());
    hash = fnv1a_update(hash, &min_compatible_version.major.to_le_bytes());
    hash = fnv1a_update(hash, &min_compatible_version.minor.to_le_bytes());
    hash = fnv1a_update(hash, &min_compatible_version.patch.to_le_bytes());
    hash = fnv1a_update(hash, &(parameters.len() as u32).to_le_bytes());
    for (k, v) in parameters {
        hash = fnv1a_update(hash, &(k.len() as u32).to_le_bytes());
        hash = fnv1a_update(hash, k.as_bytes());
        let encoded = v.encode_canonical_bytes();
        hash = fnv1a_update(hash, &(encoded.len() as u32).to_le_bytes());
        hash = fnv1a_update(hash, &encoded);
    }
    hash = fnv1a_update(hash, &(unknown_fields.len() as u32).to_le_bytes());
    for (k, entry) in unknown_fields {
        hash = fnv1a_update(hash, &(k.len() as u32).to_le_bytes());
        hash = fnv1a_update(hash, k.as_bytes());
        hash = fnv1a_update(hash, &entry.origin_version.major.to_le_bytes());
        hash = fnv1a_update(hash, &entry.origin_version.minor.to_le_bytes());
        hash = fnv1a_update(hash, &entry.origin_version.patch.to_le_bytes());
        hash = fnv1a_update(hash, &entry.preserved_hops.to_le_bytes());
        hash = fnv1a_update(hash, &(entry.raw_bytes.len() as u32).to_le_bytes());
        hash = fnv1a_update(hash, &entry.raw_bytes);
    }
    hash
}

impl PluginStateChunk {
    pub fn new(
        plugin_uid: impl Into<String>,
        schema_version: SchemaSemVer,
        min_compatible_version: SchemaSemVer,
        parameters: BTreeMap<String, ParamValue>,
        unknown_fields: BTreeMap<String, UnknownFieldEntry>,
    ) -> Result<Self, MigrationSpecError> {
        let uid = plugin_uid.into();
        if uid.trim().is_empty() {
            return Err(MigrationSpecError::InvalidPluginUid(
                "插件唯一标识不能为空白字符串".to_string(),
            ));
        }
        if min_compatible_version > schema_version {
            return Err(MigrationSpecError::InvalidSemVer(format!(
                "最低兼容版本 {} 不能高于状态块声明版本 {}",
                min_compatible_version, schema_version
            )));
        }
        for (k, v) in &parameters {
            v.validate(k)?;
        }
        let checksum = compute_chunk_checksum(
            &uid,
            schema_version,
            min_compatible_version,
            &parameters,
            &unknown_fields,
        );
        Ok(Self {
            header: PluginStateChunkHeader {
                plugin_uid: uid,
                schema_version,
                min_compatible_version,
                checksum_fnv64: checksum,
            },
            parameters,
            unknown_fields,
        })
    }

    pub fn recompute_checksum(&mut self) {
        self.header.checksum_fnv64 = compute_chunk_checksum(
            &self.header.plugin_uid,
            self.header.schema_version,
            self.header.min_compatible_version,
            &self.parameters,
            &self.unknown_fields,
        );
    }

    pub fn verify_integrity(&self) -> Result<(), MigrationSpecError> {
        if self.header.plugin_uid.trim().is_empty() {
            return Err(MigrationSpecError::InvalidPluginUid(
                "状态块包头缺少有效的插件唯一标识".to_string(),
            ));
        }
        for (k, v) in &self.parameters {
            v.validate(k)?;
        }
        let computed = compute_chunk_checksum(
            &self.header.plugin_uid,
            self.header.schema_version,
            self.header.min_compatible_version,
            &self.parameters,
            &self.unknown_fields,
        );
        if computed != self.header.checksum_fnv64 {
            return Err(MigrationSpecError::ChecksumMismatch {
                recorded: self.header.checksum_fnv64,
                computed,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ValueTransform {
    Identity,
    LinearRange {
        src_min: f64,
        src_max: f64,
        dst_min: f64,
        dst_max: f64,
        clamp: bool,
    },
    LogarithmicRange {
        src_min: f64,
        src_max: f64,
        dst_min: f64,
        dst_max: f64,
        clamp: bool,
    },
    DiscreteEnumMap {
        mapping: BTreeMap<String, String>,
        fallback: Option<String>,
    },
    BoolToEnum {
        true_variant: String,
        false_variant: String,
    },
}

impl ValueTransform {
    pub fn validate(&self) -> Result<(), MigrationSpecError> {
        match self {
            Self::Identity => Ok(()),
            Self::LinearRange {
                src_min,
                src_max,
                dst_min,
                dst_max,
                ..
            } => {
                if !src_min.is_finite()
                    || !src_max.is_finite()
                    || !dst_min.is_finite()
                    || !dst_max.is_finite()
                {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "线性重映射区间边界必须为有限浮点数".to_string(),
                    ));
                }
                if *src_max <= *src_min {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "线性重映射源区间上限必须严格大于下限".to_string(),
                    ));
                }
                Ok(())
            }
            Self::LogarithmicRange {
                src_min,
                src_max,
                dst_min,
                dst_max,
                ..
            } => {
                if !src_min.is_finite()
                    || !src_max.is_finite()
                    || !dst_min.is_finite()
                    || !dst_max.is_finite()
                {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "对数重映射区间边界必须为有限浮点数".to_string(),
                    ));
                }
                if *src_max <= *src_min {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "对数重映射源区间上限必须严格大于下限".to_string(),
                    ));
                }
                if *dst_min <= 0.0 || *dst_max <= *dst_min {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "对数重映射目标区间必须满足 0 < 下限 < 上限".to_string(),
                    ));
                }
                Ok(())
            }
            Self::DiscreteEnumMap { mapping, fallback } => {
                if mapping.is_empty() && fallback.is_none() {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "离散枚举重映射表与回退值不能同时为空".to_string(),
                    ));
                }
                Ok(())
            }
            Self::BoolToEnum {
                true_variant,
                false_variant,
            } => {
                if true_variant.trim().is_empty() || false_variant.trim().is_empty() {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "布尔转枚举映射的目标变体名不能为空".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn apply(
        &self,
        param_id: &str,
        value: &ParamValue,
    ) -> Result<ParamValue, MigrationSpecError> {
        value.validate(param_id)?;
        match self {
            Self::Identity => Ok(value.clone()),
            Self::LinearRange {
                src_min,
                src_max,
                dst_min,
                dst_max,
                clamp,
            } => {
                let raw = match value {
                    ParamValue::Float(v) => *v,
                    other => {
                        return Err(MigrationSpecError::ValueTypeMismatch {
                            param_id: param_id.to_string(),
                            required_type: "浮点型".to_string(),
                            actual_type: other.type_label().to_string(),
                        });
                    }
                };
                let mut t = (raw - *src_min) / (*src_max - *src_min);
                if *clamp {
                    t = t.clamp(0.0, 1.0);
                }
                let mapped = *dst_min + t * (*dst_max - *dst_min);
                Ok(ParamValue::Float(mapped))
            }
            Self::LogarithmicRange {
                src_min,
                src_max,
                dst_min,
                dst_max,
                clamp,
            } => {
                let raw = match value {
                    ParamValue::Float(v) => *v,
                    other => {
                        return Err(MigrationSpecError::ValueTypeMismatch {
                            param_id: param_id.to_string(),
                            required_type: "浮点型".to_string(),
                            actual_type: other.type_label().to_string(),
                        });
                    }
                };
                let mut t = (raw - *src_min) / (*src_max - *src_min);
                if *clamp {
                    t = t.clamp(0.0, 1.0);
                }
                let ratio = *dst_max / *dst_min;
                let mapped = *dst_min * (t * ratio.ln()).exp();
                Ok(ParamValue::Float(mapped))
            }
            Self::DiscreteEnumMap { mapping, fallback } => {
                let variant = match value {
                    ParamValue::Enum(s) => s,
                    other => {
                        return Err(MigrationSpecError::ValueTypeMismatch {
                            param_id: param_id.to_string(),
                            required_type: "离散枚举型".to_string(),
                            actual_type: other.type_label().to_string(),
                        });
                    }
                };
                if let Some(mapped) = mapping.get(variant) {
                    Ok(ParamValue::Enum(mapped.clone()))
                } else if let Some(fb) = fallback {
                    Ok(ParamValue::Enum(fb.clone()))
                } else {
                    Err(MigrationSpecError::UnmappedEnumVariant {
                        param_id: param_id.to_string(),
                        variant: variant.clone(),
                    })
                }
            }
            Self::BoolToEnum {
                true_variant,
                false_variant,
            } => {
                let flag = match value {
                    ParamValue::Bool(b) => *b,
                    other => {
                        return Err(MigrationSpecError::ValueTypeMismatch {
                            param_id: param_id.to_string(),
                            required_type: "布尔型".to_string(),
                            actual_type: other.type_label().to_string(),
                        });
                    }
                };
                if flag {
                    Ok(ParamValue::Enum(true_variant.clone()))
                } else {
                    Ok(ParamValue::Enum(false_variant.clone()))
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamRemapRule {
    RenameAndTransform {
        from_id: String,
        to_id: String,
        transform: ValueTransform,
    },
    DeprecateWithDefault {
        deprecated_id: String,
        replacement_id: String,
        default_value: ParamValue,
        archive_deprecated_to_bag: bool,
    },
    FillDefaultIfAbsent {
        param_id: String,
        default_value: ParamValue,
    },
}

impl ParamRemapRule {
    pub fn validate(&self) -> Result<(), MigrationSpecError> {
        match self {
            Self::RenameAndTransform {
                from_id,
                to_id,
                transform,
            } => {
                if from_id.trim().is_empty() || to_id.trim().is_empty() {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "参数重命名映射的源标识与目标标识均不能为空".to_string(),
                    ));
                }
                transform.validate()
            }
            Self::DeprecateWithDefault {
                deprecated_id,
                replacement_id,
                default_value,
                ..
            } => {
                if deprecated_id.trim().is_empty() || replacement_id.trim().is_empty() {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "废弃参数替换规则的旧标识与新标识均不能为空".to_string(),
                    ));
                }
                default_value.validate(replacement_id)
            }
            Self::FillDefaultIfAbsent {
                param_id,
                default_value,
            } => {
                if param_id.trim().is_empty() {
                    return Err(MigrationSpecError::InvalidTransformSpec(
                        "默认值填充规则的参数标识不能为空".to_string(),
                    ));
                }
                default_value.validate(param_id)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationStepSpec {
    pub step_id: String,
    pub from_version: SchemaSemVer,
    pub to_version: SchemaSemVer,
    pub cost_weight: u32,
    pub new_min_compatible_version: Option<SchemaSemVer>,
    pub rules: Vec<ParamRemapRule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigrationPlan {
    pub from_version: SchemaSemVer,
    pub to_version: SchemaSemVer,
    pub step_ids: Vec<String>,
    pub version_path: Vec<SchemaSemVer>,
    pub total_cost: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HopAuditEntry {
    pub step_id: String,
    pub from_version: SchemaSemVer,
    pub to_version: SchemaSemVer,
    pub remapped_count: usize,
    pub defaults_filled_count: usize,
    pub archived_deprecated_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MigrationExecutionReport {
    pub migrated_chunk: PluginStateChunk,
    pub plan: MigrationPlan,
    pub hop_audits: Vec<HopAuditEntry>,
    pub unknown_fields_preserved: usize,
}

#[derive(Clone, Debug)]
pub struct MigrationGraph {
    plugin_uid: String,
    steps: Vec<MigrationStepSpec>,
    step_ids: BTreeSet<String>,
    adjacency: BTreeMap<SchemaSemVer, Vec<usize>>,
}

impl MigrationGraph {
    pub fn new(plugin_uid: impl Into<String>) -> Result<Self, MigrationSpecError> {
        let uid = plugin_uid.into();
        if uid.trim().is_empty() {
            return Err(MigrationSpecError::InvalidPluginUid(
                "迁移图绑定的插件唯一标识不能为空".to_string(),
            ));
        }
        Ok(Self {
            plugin_uid: uid,
            steps: Vec::new(),
            step_ids: BTreeSet::new(),
            adjacency: BTreeMap::new(),
        })
    }

    pub fn register_step(&mut self, step: MigrationStepSpec) -> Result<(), MigrationSpecError> {
        if step.step_id.trim().is_empty() {
            return Err(MigrationSpecError::InvalidTransformSpec(
                "迁移步骤标识不能为空".to_string(),
            ));
        }
        if step.from_version == step.to_version {
            return Err(MigrationSpecError::InvalidTransformSpec(format!(
                "迁移步骤 {} 的源版本与目标版本不能相同：{}",
                step.step_id, step.from_version
            )));
        }
        if self.step_ids.contains(&step.step_id) {
            return Err(MigrationSpecError::DuplicateStepId(step.step_id));
        }
        for rule in &step.rules {
            rule.validate()?;
        }
        let idx = self.steps.len();
        self.step_ids.insert(step.step_id.clone());
        self.adjacency
            .entry(step.from_version)
            .or_default()
            .push(idx);
        self.steps.push(step);
        Ok(())
    }

    pub fn detect_cycles(&self) -> Result<(), MigrationSpecError> {
        let mut nodes = BTreeSet::new();
        for step in &self.steps {
            nodes.insert(step.from_version);
            nodes.insert(step.to_version);
        }
        let mut color: BTreeMap<SchemaSemVer, u8> = BTreeMap::new();
        let mut stack: Vec<SchemaSemVer> = Vec::new();
        for &node in &nodes {
            if matches!(color.get(&node), None | Some(0)) {
                self.dfs_cycle(node, &mut color, &mut stack)?;
            }
        }
        Ok(())
    }

    fn dfs_cycle(
        &self,
        node: SchemaSemVer,
        color: &mut BTreeMap<SchemaSemVer, u8>,
        stack: &mut Vec<SchemaSemVer>,
    ) -> Result<(), MigrationSpecError> {
        color.insert(node, 1);
        stack.push(node);
        if let Some(edges) = self.adjacency.get(&node) {
            for &edge_idx in edges {
                let next = self.steps[edge_idx].to_version;
                let state = match color.get(&next) {
                    Some(&s) => s,
                    None => 0,
                };
                if state == 1 {
                    let pos = match stack.iter().position(|&v| v == next) {
                        Some(i) => i,
                        None => 0,
                    };
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(next);
                    return Err(MigrationSpecError::CycleDetected(cycle));
                }
                if state == 0 {
                    self.dfs_cycle(next, color, stack)?;
                }
            }
        }
        stack.pop();
        color.insert(node, 2);
        Ok(())
    }

    pub fn plan_shortest_path(
        &self,
        from: SchemaSemVer,
        to: SchemaSemVer,
    ) -> Result<MigrationPlan, MigrationSpecError> {
        self.detect_cycles()?;
        if from == to {
            return Ok(MigrationPlan {
                from_version: from,
                to_version: to,
                step_ids: Vec::new(),
                version_path: vec![from],
                total_cost: 0,
            });
        }

        let mut dist: BTreeMap<SchemaSemVer, (usize, u32)> = BTreeMap::new();
        let mut prev: BTreeMap<SchemaSemVer, (SchemaSemVer, usize)> = BTreeMap::new();
        let mut queue: BTreeSet<(usize, u32, SchemaSemVer)> = BTreeSet::new();

        dist.insert(from, (0, 0));
        queue.insert((0, 0, from));

        while let Some((hops, cost, current)) = queue.pop_first() {
            if let Some(&(best_hops, best_cost)) = dist.get(&current)
                && (hops, cost) > (best_hops, best_cost)
            {
                continue;
            }
            if current == to {
                break;
            }
            if let Some(edges) = self.adjacency.get(&current) {
                for &edge_idx in edges {
                    let step = &self.steps[edge_idx];
                    let next = step.to_version;
                    let cand = (hops + 1, cost.saturating_add(step.cost_weight));
                    let is_better = match dist.get(&next) {
                        None => true,
                        Some(&existing) => cand < existing,
                    };
                    if is_better {
                        dist.insert(next, cand);
                        prev.insert(next, (current, edge_idx));
                        queue.insert((cand.0, cand.1, next));
                    }
                }
            }
        }

        if !dist.contains_key(&to) {
            let reachable: Vec<SchemaSemVer> = dist.keys().copied().collect();
            return Err(MigrationSpecError::BrokenMigrationChain {
                from,
                to,
                reachable,
            });
        }

        let mut step_indices = Vec::new();
        let mut versions = vec![to];
        let mut cursor = to;
        while cursor != from {
            if let Some(&(parent, edge_idx)) = prev.get(&cursor) {
                step_indices.push(edge_idx);
                versions.push(parent);
                cursor = parent;
            } else {
                let reachable: Vec<SchemaSemVer> = dist.keys().copied().collect();
                return Err(MigrationSpecError::BrokenMigrationChain {
                    from,
                    to,
                    reachable,
                });
            }
        }
        step_indices.reverse();
        versions.reverse();
        let step_ids: Vec<String> = step_indices
            .iter()
            .map(|&i| self.steps[i].step_id.clone())
            .collect();
        let total_cost = match dist.get(&to) {
            Some(x) => x.1,
            None => 0,
        };

        Ok(MigrationPlan {
            from_version: from,
            to_version: to,
            step_ids,
            version_path: versions,
            total_cost,
        })
    }

    pub fn execute_migration(
        &self,
        chunk: &PluginStateChunk,
        target_version: SchemaSemVer,
    ) -> Result<MigrationExecutionReport, MigrationSpecError> {
        if chunk.header.plugin_uid != self.plugin_uid {
            return Err(MigrationSpecError::PluginUidMismatch {
                target_uid: self.plugin_uid.clone(),
                actual_uid: chunk.header.plugin_uid.clone(),
            });
        }
        chunk.verify_integrity()?;
        if chunk.header.schema_version > target_version {
            return Err(MigrationSpecError::DowngradeNotAllowedByForwardMigration {
                chunk_version: chunk.header.schema_version,
                target_version,
            });
        }

        let plan = self.plan_shortest_path(chunk.header.schema_version, target_version)?;
        let mut working = chunk.clone();
        let mut hop_audits = Vec::new();

        for step_id in &plan.step_ids {
            let Some(step) = self.steps.iter().find(|s| &s.step_id == step_id) else {
                return Err(MigrationSpecError::BrokenMigrationChain {
                    from: chunk.header.schema_version,
                    to: target_version,
                    reachable: vec![working.header.schema_version],
                });
            };

            let mut remapped_count = 0usize;
            let mut defaults_filled_count = 0usize;
            let mut archived_deprecated_count = 0usize;

            for entry in working.unknown_fields.values_mut() {
                entry.preserved_hops = entry.preserved_hops.saturating_add(1);
            }

            for rule in &step.rules {
                match rule {
                    ParamRemapRule::RenameAndTransform {
                        from_id,
                        to_id,
                        transform,
                    } => {
                        if let Some(old_val) = working.parameters.remove(from_id) {
                            let new_val = transform.apply(from_id, &old_val)?;
                            working.parameters.insert(to_id.clone(), new_val);
                            remapped_count += 1;
                        }
                    }
                    ParamRemapRule::DeprecateWithDefault {
                        deprecated_id,
                        replacement_id,
                        default_value,
                        archive_deprecated_to_bag,
                    } => {
                        if let Some(old_val) = working.parameters.remove(deprecated_id)
                            && *archive_deprecated_to_bag
                        {
                            working.unknown_fields.insert(
                                format!("deprecated::{}", deprecated_id),
                                UnknownFieldEntry {
                                    raw_bytes: old_val.encode_canonical_bytes(),
                                    origin_version: step.from_version,
                                    preserved_hops: 0,
                                },
                            );
                            archived_deprecated_count += 1;
                        }
                        if !working.parameters.contains_key(replacement_id) {
                            working
                                .parameters
                                .insert(replacement_id.clone(), default_value.clone());
                            defaults_filled_count += 1;
                        }
                    }
                    ParamRemapRule::FillDefaultIfAbsent {
                        param_id,
                        default_value,
                    } => {
                        if !working.parameters.contains_key(param_id) {
                            working
                                .parameters
                                .insert(param_id.clone(), default_value.clone());
                            defaults_filled_count += 1;
                        }
                    }
                }
            }

            working.header.schema_version = step.to_version;
            if let Some(min_compat) = step.new_min_compatible_version
                && min_compat <= step.to_version
            {
                working.header.min_compatible_version = min_compat;
            }
            hop_audits.push(HopAuditEntry {
                step_id: step.step_id.clone(),
                from_version: step.from_version,
                to_version: step.to_version,
                remapped_count,
                defaults_filled_count,
                archived_deprecated_count,
            });
        }

        working.recompute_checksum();
        let unknown_fields_preserved = working.unknown_fields.len();

        Ok(MigrationExecutionReport {
            migrated_chunk: working,
            plan,
            hop_audits,
            unknown_fields_preserved,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ProtectionMode {
    ReadWrite,
    ReadWriteWithWarning,
    ReadOnlyProtected,
    BlockedIncompatible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DowngradeWarning {
    pub code: String,
    pub severity: AuditSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DowngradePolicy {
    pub allow_minor_downgrade_with_warning: bool,
    pub force_read_only_on_major_mismatch: bool,
    pub force_read_only_on_unknown_fields: bool,
    pub required_host_params: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DowngradeAuditReport {
    pub plugin_uid: String,
    pub chunk_version: SchemaSemVer,
    pub host_version: SchemaSemVer,
    pub protection_mode: ProtectionMode,
    pub is_read_only: bool,
    pub can_load: bool,
    pub unrecognized_params: BTreeSet<String>,
    pub existing_unknown_fields: BTreeSet<String>,
    pub missing_required_params: BTreeSet<String>,
    pub warnings: Vec<DowngradeWarning>,
}

pub fn audit_backward_compatibility(
    chunk: &PluginStateChunk,
    host_version: SchemaSemVer,
    host_known_params: &BTreeSet<String>,
    policy: &DowngradePolicy,
) -> Result<DowngradeAuditReport, MigrationSpecError> {
    chunk.verify_integrity()?;

    let mut warnings = Vec::new();
    let mut unrecognized_params = BTreeSet::new();
    for key in chunk.parameters.keys() {
        if !host_known_params.contains(key) {
            unrecognized_params.insert(key.clone());
        }
    }
    let existing_unknown_fields: BTreeSet<String> = chunk.unknown_fields.keys().cloned().collect();
    let mut missing_required_params = BTreeSet::new();
    for req in &policy.required_host_params {
        if !chunk.parameters.contains_key(req) {
            missing_required_params.insert(req.clone());
        }
    }

    if host_version < chunk.header.min_compatible_version {
        warnings.push(DowngradeWarning {
            code: "DOWNGRADE_BELOW_MIN_COMPAT".to_string(),
            severity: AuditSeverity::Critical,
            message: format!(
                "当前宿主版本 {} 低于状态块最低兼容版本 {}，已阻止加载以防止工程状态损坏",
                host_version, chunk.header.min_compatible_version
            ),
        });
        return Ok(DowngradeAuditReport {
            plugin_uid: chunk.header.plugin_uid.clone(),
            chunk_version: chunk.header.schema_version,
            host_version,
            protection_mode: ProtectionMode::BlockedIncompatible,
            is_read_only: true,
            can_load: false,
            unrecognized_params,
            existing_unknown_fields,
            missing_required_params,
            warnings,
        });
    }

    let mut protection_mode = ProtectionMode::ReadWrite;

    if chunk.header.schema_version.major > host_version.major {
        warnings.push(DowngradeWarning {
            code: "DOWNGRADE_MAJOR_MISMATCH".to_string(),
            severity: AuditSeverity::Critical,
            message: format!(
                "高主版本状态块 {} 在旧宿主 {} 中打开，存在结构性语义差异",
                chunk.header.schema_version, host_version
            ),
        });
        if policy.force_read_only_on_major_mismatch {
            protection_mode = ProtectionMode::ReadOnlyProtected;
            warnings.push(DowngradeWarning {
                code: "READONLY_GUARD_ENGAGED".to_string(),
                severity: AuditSeverity::Warning,
                message: "已自动开启只读保护模式，禁止覆盖保存以避免丢失高版本参数与未知字段"
                    .to_string(),
            });
        } else {
            protection_mode = ProtectionMode::ReadWriteWithWarning;
        }
    } else if chunk.header.schema_version > host_version {
        warnings.push(DowngradeWarning {
            code: "DOWNGRADE_MINOR_OR_PATCH".to_string(),
            severity: AuditSeverity::Warning,
            message: format!(
                "高版本状态块 {} 在旧宿主 {} 中降级打开，新增字段将进入保留袋透传",
                chunk.header.schema_version, host_version
            ),
        });
        if !policy.allow_minor_downgrade_with_warning {
            protection_mode = ProtectionMode::ReadOnlyProtected;
        } else {
            protection_mode = ProtectionMode::ReadWriteWithWarning;
        }
    }

    if !unrecognized_params.is_empty() {
        warnings.push(DowngradeWarning {
            code: "UNRECOGNIZED_HIGH_VERSION_PARAMS".to_string(),
            severity: AuditSeverity::Warning,
            message: format!(
                "检测到 {} 个旧宿主无法识别的参数，建议隔离至未知字段保留袋后再加载",
                unrecognized_params.len()
            ),
        });
        if policy.force_read_only_on_unknown_fields
            && protection_mode != ProtectionMode::BlockedIncompatible
        {
            protection_mode = ProtectionMode::ReadOnlyProtected;
        }
    }

    if !existing_unknown_fields.is_empty() {
        warnings.push(DowngradeWarning {
            code: "UNKNOWN_FIELD_BAG_PRESENT".to_string(),
            severity: AuditSeverity::Info,
            message: format!(
                "状态块携带 {} 项未知字段保留袋记录，写回时必须原样透传",
                existing_unknown_fields.len()
            ),
        });
        if policy.force_read_only_on_unknown_fields
            && protection_mode != ProtectionMode::BlockedIncompatible
        {
            protection_mode = ProtectionMode::ReadOnlyProtected;
        }
    }

    if !missing_required_params.is_empty() {
        warnings.push(DowngradeWarning {
            code: "MISSING_REQUIRED_HOST_PARAMS".to_string(),
            severity: AuditSeverity::Warning,
            message: format!(
                "状态块缺少 {} 个宿主必需参数，加载时需回退至默认安全值",
                missing_required_params.len()
            ),
        });
        if protection_mode == ProtectionMode::ReadWrite {
            protection_mode = ProtectionMode::ReadWriteWithWarning;
        }
    }

    let is_read_only = matches!(
        protection_mode,
        ProtectionMode::ReadOnlyProtected | ProtectionMode::BlockedIncompatible
    );

    Ok(DowngradeAuditReport {
        plugin_uid: chunk.header.plugin_uid.clone(),
        chunk_version: chunk.header.schema_version,
        host_version,
        protection_mode,
        is_read_only,
        can_load: true,
        unrecognized_params,
        existing_unknown_fields,
        missing_required_params,
        warnings,
    })
}

pub fn quarantine_unrecognized_params(
    chunk: &PluginStateChunk,
    host_known_params: &BTreeSet<String>,
) -> Result<PluginStateChunk, MigrationSpecError> {
    chunk.verify_integrity()?;
    let mut sanitized = chunk.clone();
    let unrecognized_keys: Vec<String> = sanitized
        .parameters
        .keys()
        .filter(|k| !host_known_params.contains(*k))
        .cloned()
        .collect();
    for key in unrecognized_keys {
        if let Some(val) = sanitized.parameters.remove(&key) {
            sanitized.unknown_fields.insert(
                format!("quarantined::{}", key),
                UnknownFieldEntry {
                    raw_bytes: val.encode_canonical_bytes(),
                    origin_version: sanitized.header.schema_version,
                    preserved_hops: 0,
                },
            );
        }
    }
    sanitized.recompute_checksum();
    Ok(sanitized)
}

#[cfg(test)]
mod tests;
