use std::collections::{BTreeMap, BTreeSet};
use std::{error::Error, fmt};

const MAX_DAG_HOPS: usize = 32;
const MAX_BANK_PRESETS: usize = 4096;
const MAX_EXTENSION_BYTES: usize = 65536;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const FLOAT_EPSILON: f64 = 1e-9;

pub fn max_dag_hops() -> usize {
    MAX_DAG_HOPS
}

pub fn max_bank_presets() -> usize {
    MAX_BANK_PRESETS
}

pub fn max_extension_bytes() -> usize {
    MAX_EXTENSION_BYTES
}

pub fn float_epsilon() -> f64 {
    FLOAT_EPSILON
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationSpecError {
    InvalidInput(String),
    NonMonotonicEdge(String, SchemaVersion, SchemaVersion),
    DuplicateEdge(String),
    CycleDetected(Vec<SchemaVersion>),
    NoMigrationPath(SchemaVersion, SchemaVersion, bool),
    SchemaMismatch(PluginSchemaId, PluginSchemaId),
    ParameterError(String, String, String),
    ExtensionError(String, String, String),
    ChecksumMismatch(String, u64, u64),
    DuplicateBankSlot(String, u32, String, String),
    RollbackVerificationFailed(String, String),
    AtomicMigrationAborted(String, String, String, bool),
}

impl fmt::Display for MigrationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "非法规范输入：{}", msg),
            Self::NonMonotonicEdge(id, a, b) => write!(f, "步骤“{}”版本未递增：{} -> {}", id, a, b),
            Self::DuplicateEdge(msg) => write!(f, "迁移图存在重复定义：{}", msg),
            Self::CycleDetected(vs) => {
                let s: Vec<String> = vs.iter().map(ToString::to_string).collect();
                write!(f, "迁移有向图存在环路：{}", s.join("、"))
            }
            Self::NoMigrationPath(a, b, l) => {
                write!(
                    f,
                    "不存在 {} 到 {} 的迁移路径{}",
                    a,
                    b,
                    if *l { "（仅无损）" } else { "" }
                )
            }
            Self::SchemaMismatch(a, b) => write!(f, "插件 Schema 不匹配：期望 {}，实际 {}", a, b),
            Self::ParameterError(p, k, d) => write!(f, "预设“{}”参数“{}”异常：{}", p, k, d),
            Self::ExtensionError(p, k, d) => write!(f, "预设“{}”扩展“{}”异常：{}", p, k, d),
            Self::ChecksumMismatch(t, a, b) => {
                write!(f, "“{}”校验和不匹配：{:#018x} != {:#018x}", t, a, b)
            }
            Self::DuplicateBankSlot(b, s, x, y) => {
                write!(f, "库“{}”槽位 {} 冲突：{} 与 {}", b, s, x, y)
            }
            Self::RollbackVerificationFailed(b, r) => write!(f, "库“{}”回滚校验失败：{}", b, r),
            Self::AtomicMigrationAborted(b, p, c, v) => {
                write!(
                    f,
                    "库“{}”原子迁移因“{}”中止（回滚校验={}）：{}",
                    b,
                    p,
                    if *v { "通过" } else { "失败" },
                    c
                )
            }
        }
    }
}

impl Error for MigrationSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MigrationSpecError> {
        let p: Vec<&str> = raw.trim().split('.').collect();
        if p.len() != 3 {
            return Err(MigrationSpecError::InvalidInput(format!(
                "版本号非法：“{}”",
                raw
            )));
        }
        let seg = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| MigrationSpecError::InvalidInput(format!("版本号非法：“{}”", raw)))
        };
        Ok(Self::new(seg(p[0])?, seg(p[1])?, seg(p[2])?))
    }

    pub fn is_forward_compatible_with(&self, target: &Self) -> bool {
        self <= target
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormatKind {
    Vst3,
    Clap,
    Au,
}

impl PluginFormatKind {
    pub fn tag(&self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::Clap => "clap",
            Self::Au => "au",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSchemaId {
    pub vendor_id: String,
    pub plugin_id: String,
    pub format: PluginFormatKind,
}

impl PluginSchemaId {
    pub fn new(
        vendor_id: impl Into<String>,
        plugin_id: impl Into<String>,
        format: PluginFormatKind,
    ) -> Result<Self, MigrationSpecError> {
        let schema = Self {
            vendor_id: vendor_id.into(),
            plugin_id: plugin_id.into(),
            format,
        };
        schema.validate()?;
        Ok(schema)
    }

    pub fn validate(&self) -> Result<(), MigrationSpecError> {
        validate_id("vendor_id", &self.vendor_id)?;
        validate_id("plugin_id", &self.plugin_id)
    }
}

impl fmt::Display for PluginSchemaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}",
            self.vendor_id,
            self.plugin_id,
            self.format.tag()
        )
    }
}

fn validate_id(field: &str, value: &str) -> Result<(), MigrationSpecError> {
    let ok = !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'));
    if !ok {
        return Err(MigrationSpecError::InvalidInput(format!(
            "字段“{}”标识符非法：“{}”",
            field, value
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Linear,
    Logarithmic,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedRange {
    pub min: f64,
    pub max: f64,
    pub curve: CurveKind,
}

impl NormalizedRange {
    pub fn new(min: f64, max: f64, curve: CurveKind) -> Result<Self, String> {
        if !min.is_finite() || !max.is_finite() || max <= min + FLOAT_EPSILON {
            return Err("值域端点必须为有限浮点数且上限大于下限".to_string());
        }
        if matches!(curve, CurveKind::Logarithmic) && min <= 0.0 {
            return Err("对数曲线值域下限必须大于零".to_string());
        }
        Ok(Self { min, max, curve })
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, String> {
        if !normalized.is_finite() {
            return Err("归一化输入值非有限数".to_string());
        }
        let u = normalized.clamp(0.0, 1.0);
        Ok(match self.curve {
            CurveKind::Linear => self.min + (self.max - self.min) * u,
            CurveKind::Logarithmic => self.min * (self.max / self.min).powf(u),
            CurveKind::Exponential => self.min + (self.max - self.min) * u * u,
        })
    }

    pub fn normalize(&self, physical: f64, clamp_overflow: bool) -> Result<f64, String> {
        if !physical.is_finite() {
            return Err("物理参数值非有限数".to_string());
        }
        if !clamp_overflow
            && (physical < self.min - FLOAT_EPSILON || physical > self.max + FLOAT_EPSILON)
        {
            return Err(format!(
                "物理值 {:.6} 超出 [{:.6}, {:.6}]",
                physical, self.min, self.max
            ));
        }
        let b = physical.clamp(self.min, self.max);
        let u = match self.curve {
            CurveKind::Linear => (b - self.min) / (self.max - self.min),
            CurveKind::Logarithmic => (b / self.min).ln() / (self.max / self.min).ln(),
            CurveKind::Exponential => ((b - self.min) / (self.max - self.min)).sqrt(),
        };
        Ok(u.clamp(0.0, 1.0))
    }

    pub fn remap_to(
        &self,
        normalized: f64,
        target: &Self,
        clamp_overflow: bool,
    ) -> Result<f64, String> {
        if !normalized.is_finite()
            || (!clamp_overflow
                && (normalized < -FLOAT_EPSILON || normalized > 1.0 + FLOAT_EPSILON))
        {
            return Err(format!("源归一化值 {:.6} 非法或越界", normalized));
        }
        target.normalize(self.denormalize(normalized)?, clamp_overflow)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    Normalized(f64),
    Stepped(i64),
    Toggle(bool),
    Bytes(Vec<u8>),
}

impl ParamValue {
    pub fn validate(&self, preset_id: &str, param_id: &str) -> Result<(), MigrationSpecError> {
        let bad = match self {
            Self::Normalized(v)
                if !v.is_finite() || *v < -FLOAT_EPSILON || *v > 1.0 + FLOAT_EPSILON =>
            {
                Some(format!("归一化值 {:.6} 越界", v))
            }
            Self::Bytes(b) if b.len() > MAX_EXTENSION_BYTES => {
                Some(format!("字节块长度 {} 超限", b.len()))
            }
            _ => None,
        };
        match bad {
            Some(msg) => Err(MigrationSpecError::ParameterError(
                preset_id.to_string(),
                param_id.to_string(),
                msg,
            )),
            None => Ok(()),
        }
    }

    pub fn encode_to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Normalized(v) => {
                out.push(1);
                out.extend_from_slice(&canonicalize_f64(*v).to_le_bytes());
            }
            Self::Stepped(v) => {
                out.push(2);
                out.extend_from_slice(&v.to_le_bytes());
            }
            Self::Toggle(v) => {
                out.push(3);
                out.push(u8::from(*v));
            }
            Self::Bytes(raw) => {
                out.push(4);
                out.extend_from_slice(&(raw.len() as u64).to_le_bytes());
                out.extend_from_slice(raw);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtensionPreservePolicy {
    VerbatimPassthrough,
    WarnAndPassthrough,
    RejectOnUnknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionFieldRecord {
    pub key: String,
    pub schema_tag: String,
    pub raw_bytes: Vec<u8>,
    pub origin_version: SchemaVersion,
}

impl ExtensionFieldRecord {
    pub fn new(
        key: impl Into<String>,
        schema_tag: impl Into<String>,
        raw_bytes: Vec<u8>,
        origin_version: SchemaVersion,
    ) -> Result<Self, MigrationSpecError> {
        let key = key.into();
        let schema_tag = schema_tag.into();
        validate_id("extension_key", &key)?;
        validate_id("schema_tag", &schema_tag)?;
        if raw_bytes.len() > MAX_EXTENSION_BYTES {
            return Err(MigrationSpecError::InvalidInput(format!(
                "扩展“{}”体积超限",
                key
            )));
        }
        Ok(Self {
            key,
            schema_tag,
            raw_bytes,
            origin_version,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = Fnv1aHasher::new();
        h.write_str(&self.key);
        h.write_str(&self.schema_tag);
        h.write_version(self.origin_version);
        h.write_bytes(&self.raw_bytes);
        h.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub preset_id: String,
    pub display_name: String,
    pub bank_slot: u32,
    pub plugin_schema: PluginSchemaId,
    pub schema_version: SchemaVersion,
    pub parameters: BTreeMap<String, ParamValue>,
    pub unknown_extensions: BTreeMap<String, ExtensionFieldRecord>,
    pub checksum: u64,
}

impl PresetSnapshot {
    pub fn new(
        preset_id: impl Into<String>,
        display_name: impl Into<String>,
        bank_slot: u32,
        plugin_schema: PluginSchemaId,
        schema_version: SchemaVersion,
        parameters: BTreeMap<String, ParamValue>,
        unknown_extensions: BTreeMap<String, ExtensionFieldRecord>,
    ) -> Result<Self, MigrationSpecError> {
        let preset_id = preset_id.into();
        validate_id("preset_id", &preset_id)?;
        plugin_schema.validate()?;
        for (pid, val) in &parameters {
            validate_id("param_id", pid)?;
            val.validate(&preset_id, pid)?;
        }
        for (k, r) in &unknown_extensions {
            validate_id("extension_key", k)?;
            if r.raw_bytes.len() > MAX_EXTENSION_BYTES {
                return Err(MigrationSpecError::ExtensionError(
                    preset_id,
                    k.clone(),
                    "未知扩展体积超限".to_string(),
                ));
            }
        }
        let mut snap = Self {
            preset_id,
            display_name: display_name.into(),
            bank_slot,
            plugin_schema,
            schema_version,
            parameters,
            unknown_extensions,
            checksum: 0,
        };
        snap.checksum = snap.compute_checksum();
        Ok(snap)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = Fnv1aHasher::new();
        h.write_str("unbound_daw_preset_v1");
        h.write_str(&self.preset_id);
        h.write_str(&self.display_name);
        h.write_raw(&self.bank_slot.to_le_bytes());
        h.write_schema(&self.plugin_schema);
        h.write_version(self.schema_version);
        h.write_raw(&(self.parameters.len() as u64).to_le_bytes());
        for (k, v) in &self.parameters {
            h.write_str(k);
            h.write_bytes(&v.encode_to_bytes());
        }
        h.write_raw(&(self.unknown_extensions.len() as u64).to_le_bytes());
        for (k, ext) in &self.unknown_extensions {
            h.write_str(k);
            h.write_raw(&ext.fingerprint().to_le_bytes());
        }
        h.0
    }

    pub fn refresh_checksum(&mut self) -> u64 {
        self.checksum = self.compute_checksum();
        self.checksum
    }

    pub fn verify_checksum(&self) -> Result<(), MigrationSpecError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(MigrationSpecError::ChecksumMismatch(
                self.preset_id.clone(),
                self.checksum,
                actual,
            ));
        }
        Ok(())
    }

    pub fn extension_fingerprints(&self) -> BTreeMap<String, u64> {
        self.unknown_extensions
            .iter()
            .map(|(k, rec)| (k.clone(), rec.fingerprint()))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamTransformRule {
    RenameOnly {
        from_id: String,
        to_id: String,
    },
    RemapNormalizedRange {
        from_id: String,
        to_id: String,
        source_range: NormalizedRange,
        target_range: NormalizedRange,
        clamp_overflow: bool,
    },
    SteppedLookupTable {
        from_id: String,
        to_id: String,
        mapping: BTreeMap<i64, i64>,
        fallback: Option<i64>,
    },
    InjectDefault {
        param_id: String,
        default_value: ParamValue,
        overwrite_existing: bool,
    },
    DeprecateToExtension {
        from_id: String,
        extension_key: String,
        schema_tag: String,
    },
}

impl ParamTransformRule {
    pub fn validate(&self, step_id: &str) -> Result<(), MigrationSpecError> {
        let err =
            |msg: String| MigrationSpecError::InvalidInput(format!("步骤“{}”：{}", step_id, msg));
        match self {
            Self::RenameOnly { from_id, to_id } => {
                validate_id("from_id", from_id)?;
                validate_id("to_id", to_id)
            }
            Self::RemapNormalizedRange {
                from_id,
                to_id,
                source_range,
                target_range,
                ..
            } => {
                validate_id("from_id", from_id)?;
                validate_id("to_id", to_id)?;
                NormalizedRange::new(source_range.min, source_range.max, source_range.curve)
                    .map_err(&err)?;
                NormalizedRange::new(target_range.min, target_range.max, target_range.curve)
                    .map_err(&err)?;
                Ok(())
            }
            Self::SteppedLookupTable {
                from_id,
                to_id,
                mapping,
                ..
            } => {
                validate_id("from_id", from_id)?;
                validate_id("to_id", to_id)?;
                if mapping.is_empty() {
                    return Err(err("离散映射表不能为空".to_string()));
                }
                Ok(())
            }
            Self::InjectDefault {
                param_id,
                default_value,
                ..
            } => {
                validate_id("param_id", param_id)?;
                default_value.validate(step_id, param_id)
            }
            Self::DeprecateToExtension {
                from_id,
                extension_key,
                schema_tag,
            } => {
                validate_id("from_id", from_id)?;
                validate_id("extension_key", extension_key)?;
                validate_id("schema_tag", schema_tag)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStep {
    pub step_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub cost_weight: u32,
    pub is_lossless: bool,
    pub rules: Vec<ParamTransformRule>,
    pub required_params: BTreeSet<String>,
    pub extension_policy: ExtensionPreservePolicy,
}

impl MigrationStep {
    pub fn validate(&self) -> Result<(), MigrationSpecError> {
        validate_id("step_id", &self.step_id)?;
        if self.to_version <= self.from_version {
            return Err(MigrationSpecError::NonMonotonicEdge(
                self.step_id.clone(),
                self.from_version,
                self.to_version,
            ));
        }
        if self.cost_weight == 0 {
            return Err(MigrationSpecError::InvalidInput(format!(
                "步骤“{}”代价权重必须大于零",
                self.step_id
            )));
        }
        for req in &self.required_params {
            validate_id("required_param", req)?;
        }
        for rule in &self.rules {
            rule.validate(&self.step_id)?;
        }
        Ok(())
    }

    pub fn apply(
        &self,
        preset: &mut PresetSnapshot,
    ) -> Result<StepExecutionStats, MigrationSpecError> {
        let perr = |pid: &str, msg: String| {
            MigrationSpecError::ParameterError(preset.preset_id.clone(), pid.to_string(), msg)
        };
        for req in &self.required_params {
            if !preset.parameters.contains_key(req) {
                return Err(perr(req, "缺少迁移必需参数".to_string()));
            }
        }

        let mut stats = StepExecutionStats {
            step_id: self.step_id.clone(),
            transformed_count: 0,
            preserved_extensions: 0,
            warnings: Vec::new(),
        };

        for (ext_key, ext_rec) in &preset.unknown_extensions {
            match self.extension_policy {
                ExtensionPreservePolicy::VerbatimPassthrough => stats.preserved_extensions += 1,
                ExtensionPreservePolicy::WarnAndPassthrough => {
                    stats.preserved_extensions += 1;
                    stats.warnings.push(format!(
                        "步骤“{}”透传未知扩展“{}”（{}）",
                        self.step_id, ext_key, ext_rec.origin_version
                    ));
                }
                ExtensionPreservePolicy::RejectOnUnknown => {
                    return Err(MigrationSpecError::ExtensionError(
                        preset.preset_id.clone(),
                        ext_key.clone(),
                        "策略禁止未知扩展".to_string(),
                    ));
                }
            }
        }

        let mut working = preset.parameters.clone();
        let mut consumed = BTreeSet::new();
        let mut produced: BTreeMap<String, ParamValue> = BTreeMap::new();

        for rule in &self.rules {
            match rule {
                ParamTransformRule::RenameOnly { from_id, to_id } => {
                    if let Some(val) = working.get(from_id).cloned() {
                        consumed.insert(from_id.clone());
                        produced.insert(to_id.clone(), val);
                        stats.transformed_count += 1;
                    }
                }
                ParamTransformRule::RemapNormalizedRange {
                    from_id,
                    to_id,
                    source_range,
                    target_range,
                    clamp_overflow,
                } => {
                    if let Some(val) = working.get(from_id) {
                        let ParamValue::Normalized(raw) = val else {
                            return Err(perr(from_id, "期望归一化浮点参数".to_string()));
                        };
                        let mapped = source_range
                            .remap_to(*raw, target_range, *clamp_overflow)
                            .map_err(|m| perr(from_id, m))?;
                        consumed.insert(from_id.clone());
                        produced.insert(to_id.clone(), ParamValue::Normalized(mapped));
                        stats.transformed_count += 1;
                    }
                }
                ParamTransformRule::SteppedLookupTable {
                    from_id,
                    to_id,
                    mapping,
                    fallback,
                } => {
                    if let Some(val) = working.get(from_id) {
                        let ParamValue::Stepped(raw) = val else {
                            return Err(perr(from_id, "期望离散步进整数参数".to_string()));
                        };
                        let next = match (mapping.get(raw), fallback) {
                            (Some(found), _) => *found,
                            (None, Some(fb)) => {
                                stats.warnings.push(format!(
                                    "步骤“{}”参数“{}”回退至 {}",
                                    self.step_id, from_id, fb
                                ));
                                *fb
                            }
                            (None, None) => {
                                return Err(perr(from_id, format!("离散值 {} 未命中映射表", raw)));
                            }
                        };
                        consumed.insert(from_id.clone());
                        produced.insert(to_id.clone(), ParamValue::Stepped(next));
                        stats.transformed_count += 1;
                    }
                }
                ParamTransformRule::InjectDefault {
                    param_id,
                    default_value,
                    overwrite_existing,
                } => {
                    if *overwrite_existing
                        || (!working.contains_key(param_id) && !produced.contains_key(param_id))
                    {
                        produced.insert(param_id.clone(), default_value.clone());
                        stats.transformed_count += 1;
                    }
                }
                ParamTransformRule::DeprecateToExtension {
                    from_id,
                    extension_key,
                    schema_tag,
                } => {
                    if let Some(val) = working.get(from_id).cloned() {
                        consumed.insert(from_id.clone());
                        let rec = ExtensionFieldRecord::new(
                            extension_key.clone(),
                            schema_tag.clone(),
                            val.encode_to_bytes(),
                            self.from_version,
                        )?;
                        preset.unknown_extensions.insert(extension_key.clone(), rec);
                        stats.transformed_count += 1;
                    }
                }
            }
        }

        working.retain(|k, _| !consumed.contains(k));
        for (target, val) in produced {
            val.validate(&preset.preset_id, &target)?;
            working.insert(target, val);
        }
        preset.parameters = working;
        preset.schema_version = self.to_version;
        preset.refresh_checksum();
        Ok(stats)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepExecutionStats {
    pub step_id: String,
    pub transformed_count: usize,
    pub preserved_extensions: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationPath {
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub steps: Vec<MigrationStep>,
    pub total_cost: u64,
    pub all_lossless: bool,
}

impl MigrationPath {
    pub fn hop_count(&self) -> usize {
        self.steps.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagValidationReport {
    pub plugin_schema: PluginSchemaId,
    pub version_count: usize,
    pub edge_count: usize,
    pub topological_order: Vec<SchemaVersion>,
    pub root_versions: Vec<SchemaVersion>,
    pub terminal_versions: Vec<SchemaVersion>,
    pub lossless_edge_count: usize,
}

#[derive(Debug, Clone)]
pub struct MigrationDag {
    plugin_schema: PluginSchemaId,
    adjacency: BTreeMap<SchemaVersion, Vec<MigrationStep>>,
    all_versions: BTreeSet<SchemaVersion>,
    step_ids: BTreeSet<String>,
    edge_pairs: BTreeSet<(SchemaVersion, SchemaVersion)>,
}

impl MigrationDag {
    pub fn new(plugin_schema: PluginSchemaId) -> Result<Self, MigrationSpecError> {
        plugin_schema.validate()?;
        Ok(Self {
            plugin_schema,
            adjacency: BTreeMap::new(),
            all_versions: BTreeSet::new(),
            step_ids: BTreeSet::new(),
            edge_pairs: BTreeSet::new(),
        })
    }

    pub fn plugin_schema(&self) -> &PluginSchemaId {
        &self.plugin_schema
    }

    pub fn add_step(&mut self, step: MigrationStep) -> Result<(), MigrationSpecError> {
        step.validate()?;
        let pair = (step.from_version, step.to_version);
        if self.edge_pairs.contains(&pair) {
            return Err(MigrationSpecError::DuplicateEdge(format!(
                "{} -> {}",
                pair.0, pair.1
            )));
        }
        self.add_step_for_cycle_audit(step)
    }

    pub fn add_step_for_cycle_audit(
        &mut self,
        step: MigrationStep,
    ) -> Result<(), MigrationSpecError> {
        validate_id("step_id", &step.step_id)?;
        if self.step_ids.contains(&step.step_id) {
            return Err(MigrationSpecError::DuplicateEdge(step.step_id));
        }
        self.step_ids.insert(step.step_id.clone());
        self.edge_pairs.insert((step.from_version, step.to_version));
        self.all_versions.insert(step.from_version);
        self.all_versions.insert(step.to_version);
        self.adjacency
            .entry(step.from_version)
            .or_default()
            .push(step);
        Ok(())
    }

    pub fn validate_acyclic(&self) -> Result<DagValidationReport, MigrationSpecError> {
        let mut indeg: BTreeMap<SchemaVersion, usize> =
            self.all_versions.iter().map(|v| (*v, 0)).collect();
        let mut outdeg: BTreeMap<SchemaVersion, usize> =
            self.all_versions.iter().map(|v| (*v, 0)).collect();
        let mut edge_count = 0usize;
        let mut lossless_edge_count = 0usize;

        for (from, steps) in &self.adjacency {
            for step in steps {
                edge_count += 1;
                lossless_edge_count += usize::from(step.is_lossless);
                *outdeg.entry(*from).or_insert(0) += 1;
                *indeg.entry(step.to_version).or_insert(0) += 1;
            }
        }

        let root_versions: Vec<SchemaVersion> = indeg
            .iter()
            .filter_map(|(v, d)| (*d == 0).then_some(*v))
            .collect();
        let mut ready: BTreeSet<SchemaVersion> = root_versions.iter().copied().collect();
        let mut order = Vec::with_capacity(self.all_versions.len());

        while let Some(cur) = ready.pop_first() {
            order.push(cur);
            for step in self.adjacency.get(&cur).into_iter().flatten() {
                if let Some(d) = indeg.get_mut(&step.to_version) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        ready.insert(step.to_version);
                    }
                }
            }
        }

        if order.len() != self.all_versions.len() {
            return Err(MigrationSpecError::CycleDetected(
                indeg
                    .iter()
                    .filter_map(|(v, d)| (*d > 0).then_some(*v))
                    .collect(),
            ));
        }

        let terminal_versions = outdeg
            .iter()
            .filter_map(|(v, d)| (*d == 0).then_some(*v))
            .collect();
        Ok(DagValidationReport {
            plugin_schema: self.plugin_schema.clone(),
            version_count: self.all_versions.len(),
            edge_count,
            topological_order: order,
            root_versions,
            terminal_versions,
            lossless_edge_count,
        })
    }

    pub fn plan_path(
        &self,
        from: SchemaVersion,
        to: SchemaVersion,
        require_lossless: bool,
    ) -> Result<MigrationPath, MigrationSpecError> {
        self.validate_acyclic()?;
        if from == to {
            return Ok(MigrationPath {
                from_version: from,
                to_version: to,
                steps: Vec::new(),
                total_cost: 0,
                all_lossless: true,
            });
        }
        if !self.all_versions.contains(&from) || !self.all_versions.contains(&to) {
            return Err(MigrationSpecError::NoMigrationPath(
                from,
                to,
                require_lossless,
            ));
        }

        let mut dist: BTreeMap<SchemaVersion, (u64, usize)> = BTreeMap::new();
        let mut parent: BTreeMap<SchemaVersion, (SchemaVersion, MigrationStep)> = BTreeMap::new();
        let mut frontier: BTreeSet<(u64, usize, SchemaVersion)> = BTreeSet::new();
        dist.insert(from, (0, 0));
        frontier.insert((0, 0, from));

        while let Some((cost, hops, cur)) = frontier.pop_first() {
            if cur == to {
                break;
            }
            if dist.get(&cur).is_some_and(|best| (cost, hops) > *best) {
                continue;
            }
            for step in self.adjacency.get(&cur).into_iter().flatten() {
                if require_lossless && !step.is_lossless {
                    continue;
                }
                let cand = (cost.saturating_add(u64::from(step.cost_weight)), hops + 1);
                if dist.get(&step.to_version).is_none_or(|old| cand < *old) {
                    dist.insert(step.to_version, cand);
                    parent.insert(step.to_version, (cur, step.clone()));
                    frontier.insert((cand.0, cand.1, step.to_version));
                }
            }
        }

        let mut reversed = Vec::new();
        let mut cursor = to;
        while cursor != from {
            let Some((prev, step)) = parent.get(&cursor) else {
                return Err(MigrationSpecError::NoMigrationPath(
                    from,
                    to,
                    require_lossless,
                ));
            };
            reversed.push(step.clone());
            cursor = *prev;
        }
        reversed.reverse();

        if reversed.len() > MAX_DAG_HOPS {
            return Err(MigrationSpecError::InvalidInput(format!(
                "迁移跳数 {} 超出上限 {}",
                reversed.len(),
                MAX_DAG_HOPS
            )));
        }
        let total_cost = reversed.iter().map(|s| u64::from(s.cost_weight)).sum();
        let all_lossless = reversed.iter().all(|s| s.is_lossless);
        Ok(MigrationPath {
            from_version: from,
            to_version: to,
            steps: reversed,
            total_cost,
            all_lossless,
        })
    }

    pub fn migrate_preset(
        &self,
        preset: &PresetSnapshot,
        target_version: SchemaVersion,
        require_lossless: bool,
    ) -> Result<(PresetSnapshot, PresetMigrationReceipt), MigrationSpecError> {
        if preset.plugin_schema != self.plugin_schema {
            return Err(MigrationSpecError::SchemaMismatch(
                self.plugin_schema.clone(),
                preset.plugin_schema.clone(),
            ));
        }
        preset.verify_checksum()?;

        let original_checksum = preset.checksum;
        let original_ext_fps = preset.extension_fingerprints();
        let path = self.plan_path(preset.schema_version, target_version, require_lossless)?;

        let mut working = preset.clone();
        let mut step_stats = Vec::with_capacity(path.steps.len());
        for step in &path.steps {
            step_stats.push(step.apply(&mut working)?);
        }

        for (ext_key, orig_fp) in &original_ext_fps {
            if !working
                .unknown_extensions
                .get(ext_key)
                .is_some_and(|r| r.fingerprint() == *orig_fp)
            {
                return Err(MigrationSpecError::ExtensionError(
                    preset.preset_id.clone(),
                    ext_key.clone(),
                    "扩展保真指纹校验失败".to_string(),
                ));
            }
        }

        working.refresh_checksum();
        working.verify_checksum()?;

        Ok((
            working.clone(),
            PresetMigrationReceipt {
                preset_id: working.preset_id,
                from_version: preset.schema_version,
                to_version: working.schema_version,
                original_checksum,
                migrated_checksum: working.checksum,
                hops_executed: step_stats.len(),
                all_lossless: path.all_lossless,
                preserved_extension_count: original_ext_fps.len(),
                total_extension_count: working.unknown_extensions.len(),
                step_stats,
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetMigrationReceipt {
    pub preset_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub original_checksum: u64,
    pub migrated_checksum: u64,
    pub hops_executed: usize,
    pub all_lossless: bool,
    pub preserved_extension_count: usize,
    pub total_extension_count: usize,
    pub step_stats: Vec<StepExecutionStats>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetBank {
    pub bank_id: String,
    pub bank_name: String,
    pub plugin_schema: PluginSchemaId,
    pub declared_version: SchemaVersion,
    pub presets: BTreeMap<String, PresetSnapshot>,
    pub bank_checksum: u64,
}

impl PresetBank {
    pub fn new(
        bank_id: impl Into<String>,
        bank_name: impl Into<String>,
        plugin_schema: PluginSchemaId,
        declared_version: SchemaVersion,
        presets: Vec<PresetSnapshot>,
    ) -> Result<Self, MigrationSpecError> {
        let bank_id = bank_id.into();
        validate_id("bank_id", &bank_id)?;
        plugin_schema.validate()?;
        let map = presets
            .into_iter()
            .map(|p| (p.preset_id.clone(), p))
            .collect();
        let mut bank = Self {
            bank_id,
            bank_name: bank_name.into(),
            plugin_schema,
            declared_version,
            presets: map,
            bank_checksum: 0,
        };
        bank.validate_entries()?;
        bank.bank_checksum = bank.compute_checksum();
        Ok(bank)
    }

    fn validate_entries(&self) -> Result<(), MigrationSpecError> {
        if self.presets.len() > MAX_BANK_PRESETS {
            return Err(MigrationSpecError::InvalidInput(format!(
                "预设库“{}”条目数超限",
                self.bank_id
            )));
        }
        let mut used_slots: BTreeMap<u32, String> = BTreeMap::new();
        for (preset_id, preset) in &self.presets {
            if preset.plugin_schema != self.plugin_schema {
                return Err(MigrationSpecError::SchemaMismatch(
                    self.plugin_schema.clone(),
                    preset.plugin_schema.clone(),
                ));
            }
            preset.verify_checksum()?;
            if let Some(first) = used_slots.get(&preset.bank_slot) {
                return Err(MigrationSpecError::DuplicateBankSlot(
                    self.bank_id.clone(),
                    preset.bank_slot,
                    first.clone(),
                    preset_id.clone(),
                ));
            }
            used_slots.insert(preset.bank_slot, preset_id.clone());
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = Fnv1aHasher::new();
        h.write_str("unbound_daw_preset_bank_v1");
        h.write_str(&self.bank_id);
        h.write_str(&self.bank_name);
        h.write_schema(&self.plugin_schema);
        h.write_version(self.declared_version);
        h.write_raw(&(self.presets.len() as u64).to_le_bytes());
        for (preset_id, preset) in &self.presets {
            h.write_str(preset_id);
            h.write_raw(&preset.compute_checksum().to_le_bytes());
        }
        h.0
    }

    pub fn refresh_checksum(&mut self) -> u64 {
        self.bank_checksum = self.compute_checksum();
        self.bank_checksum
    }

    pub fn verify_integrity(&self) -> Result<(), MigrationSpecError> {
        self.validate_entries()?;
        let actual = self.compute_checksum();
        if actual != self.bank_checksum {
            return Err(MigrationSpecError::ChecksumMismatch(
                self.bank_id.clone(),
                self.bank_checksum,
                actual,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackMode {
    AtomicAllOrNothing,
    PerPresetRollback { max_allowed_failures: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankMigrationPolicy {
    pub rollback_mode: RollbackMode,
    pub require_lossless: bool,
    pub dry_run: bool,
    pub verify_post_checksums: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RollbackScope {
    None,
    SinglePreset,
    FullBank,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackEntry {
    pub preset_id: String,
    pub restored_checksum: u64,
    pub restored_version: SchemaVersion,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackJournal {
    pub bank_id: String,
    pub original_bank_checksum: u64,
    pub original_declared_version: SchemaVersion,
    pub scope: RollbackScope,
    pub entries: Vec<RollbackEntry>,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankMigrationReport {
    pub bank_id: String,
    pub target_version: SchemaVersion,
    pub dry_run: bool,
    pub committed: bool,
    pub original_bank_checksum: u64,
    pub final_bank_checksum: u64,
    pub succeeded_receipts: Vec<PresetMigrationReceipt>,
    pub rollback_journal: RollbackJournal,
}

pub struct BankMigrationEngine<'a> {
    dag: &'a MigrationDag,
}

impl<'a> BankMigrationEngine<'a> {
    pub fn new(dag: &'a MigrationDag) -> Self {
        Self { dag }
    }

    pub fn migrate_bank(
        &self,
        bank: &mut PresetBank,
        target_version: SchemaVersion,
        policy: BankMigrationPolicy,
    ) -> Result<BankMigrationReport, MigrationSpecError> {
        if bank.plugin_schema != *self.dag.plugin_schema() {
            return Err(MigrationSpecError::SchemaMismatch(
                self.dag.plugin_schema().clone(),
                bank.plugin_schema.clone(),
            ));
        }
        self.dag.validate_acyclic()?;
        bank.verify_integrity()?;

        let baseline_checksum = bank.bank_checksum;
        let baseline_version = bank.declared_version;
        let backup = bank.presets.clone();
        let mut staged = BTreeMap::new();
        let mut succeeded_receipts = Vec::new();
        let mut rollback_entries = Vec::new();

        for (preset_id, original) in &backup {
            match self
                .dag
                .migrate_preset(original, target_version, policy.require_lossless)
            {
                Ok((migrated, receipt)) => {
                    staged.insert(preset_id.clone(), migrated);
                    succeeded_receipts.push(receipt);
                }
                Err(err) => {
                    let msg = err.to_string();
                    match policy.rollback_mode {
                        RollbackMode::AtomicAllOrNothing => {
                            let ok = self.restore_full_bank(
                                bank,
                                &backup,
                                baseline_version,
                                baseline_checksum,
                            )?;
                            return Err(MigrationSpecError::AtomicMigrationAborted(
                                bank.bank_id.clone(),
                                preset_id.clone(),
                                msg,
                                ok,
                            ));
                        }
                        RollbackMode::PerPresetRollback {
                            max_allowed_failures,
                        } => {
                            staged.insert(preset_id.clone(), original.clone());
                            rollback_entries.push(RollbackEntry {
                                preset_id: preset_id.clone(),
                                restored_checksum: original.checksum,
                                restored_version: original.schema_version,
                                reason: msg.clone(),
                            });
                            if rollback_entries.len() > max_allowed_failures {
                                let ok = self.restore_full_bank(
                                    bank,
                                    &backup,
                                    baseline_version,
                                    baseline_checksum,
                                )?;
                                return Err(MigrationSpecError::AtomicMigrationAborted(
                                    bank.bank_id.clone(),
                                    preset_id.clone(),
                                    format!(
                                        "失败条数 {} 超出上限 {}（{}）",
                                        rollback_entries.len(),
                                        max_allowed_failures,
                                        msg
                                    ),
                                    ok,
                                ));
                            }
                        }
                    }
                }
            }
        }

        let scope = if rollback_entries.is_empty() {
            RollbackScope::None
        } else {
            RollbackScope::SinglePreset
        };
        let journal = RollbackJournal {
            bank_id: bank.bank_id.clone(),
            original_bank_checksum: baseline_checksum,
            original_declared_version: baseline_version,
            scope,
            entries: rollback_entries,
            verified: true,
        };

        let mut next_bank = bank.clone();
        next_bank.presets = staged;
        if journal.entries.is_empty() {
            next_bank.declared_version = target_version;
        }
        let final_checksum = next_bank.refresh_checksum();
        if !policy.dry_run {
            *bank = next_bank;
            if policy.verify_post_checksums {
                if let Err(post_err) = bank.verify_integrity() {
                    let ok =
                        self.restore_full_bank(bank, &backup, baseline_version, baseline_checksum)?;
                    return Err(MigrationSpecError::AtomicMigrationAborted(
                        bank.bank_id.clone(),
                        "post_commit_audit".to_string(),
                        post_err.to_string(),
                        ok,
                    ));
                }
            }
        }

        Ok(BankMigrationReport {
            bank_id: bank.bank_id.clone(),
            target_version,
            dry_run: policy.dry_run,
            committed: !policy.dry_run,
            original_bank_checksum: baseline_checksum,
            final_bank_checksum: final_checksum,
            succeeded_receipts,
            rollback_journal: journal,
        })
    }

    pub fn rollback_bank_to_snapshot(
        &self,
        bank: &mut PresetBank,
        snapshot: &PresetBank,
    ) -> Result<RollbackJournal, MigrationSpecError> {
        snapshot.verify_integrity()?;
        let entries = snapshot
            .presets
            .values()
            .map(|p| RollbackEntry {
                preset_id: p.preset_id.clone(),
                restored_checksum: p.checksum,
                restored_version: p.schema_version,
                reason: "显式整库快照回滚".to_string(),
            })
            .collect();
        let verified = self.restore_full_bank(
            bank,
            &snapshot.presets,
            snapshot.declared_version,
            snapshot.bank_checksum,
        )?;
        Ok(RollbackJournal {
            bank_id: bank.bank_id.clone(),
            original_bank_checksum: snapshot.bank_checksum,
            original_declared_version: snapshot.declared_version,
            scope: RollbackScope::FullBank,
            entries,
            verified,
        })
    }

    fn restore_full_bank(
        &self,
        bank: &mut PresetBank,
        backup: &BTreeMap<String, PresetSnapshot>,
        baseline_version: SchemaVersion,
        baseline_checksum: u64,
    ) -> Result<bool, MigrationSpecError> {
        bank.presets = backup.clone();
        bank.declared_version = baseline_version;
        bank.refresh_checksum();
        if bank.bank_checksum != baseline_checksum {
            return Err(MigrationSpecError::RollbackVerificationFailed(
                bank.bank_id.clone(),
                format!(
                    "回滚后校验和 {:#018x} 与基线 {:#018x} 不一致",
                    bank.bank_checksum, baseline_checksum
                ),
            ));
        }
        bank.verify_integrity().map_err(|err| {
            MigrationSpecError::RollbackVerificationFailed(bank.bank_id.clone(), err.to_string())
        })?;
        Ok(true)
    }
}

struct Fnv1aHasher(u64);

impl Fnv1aHasher {
    fn new() -> Self {
        Self(FNV1A_OFFSET_BASIS)
    }

    fn write_raw(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME);
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_raw(&(bytes.len() as u64).to_le_bytes());
        self.write_raw(bytes);
    }

    fn write_str(&mut self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    fn write_version(&mut self, v: SchemaVersion) {
        self.write_raw(&v.major.to_le_bytes());
        self.write_raw(&v.minor.to_le_bytes());
        self.write_raw(&v.patch.to_le_bytes());
    }

    fn write_schema(&mut self, s: &PluginSchemaId) {
        self.write_str(&s.vendor_id);
        self.write_str(&s.plugin_id);
        self.write_str(s.format.tag());
    }
}

fn canonicalize_f64(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        (value * 1_000_000_000.0).round() / 1_000_000_000.0
    }
}

#[cfg(test)]
mod tests;
