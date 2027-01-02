use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const DOMAIN_TAG: &[u8] = b"UBDAW_PRESET_HASH_V1\0";
const CANONICAL_QNAN_BITS: u64 = 0x7ff8_0000_0000_0000;
const POS_ZERO_BITS: u64 = 0x0000_0000_0000_0000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_SIP_KEY_0: u64 = 0x736f_6d65_7073_6575;
const DEFAULT_SIP_KEY_1: u64 = 0x646f_7261_6e64_6f6d;

#[derive(Debug, Clone, PartialEq)]
pub enum PresetHashError {
    EmptyPluginId,
    EmptyPresetName,
    EmptyParameterKey,
    NonFiniteFloat {
        key: String,
    },
    MissingRequiredParameter {
        key: String,
    },
    ParameterTypeMismatch {
        key: String,
        actual_type: String,
        required_type: String,
    },
    ParameterOutOfRange {
        key: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidEnumVariant {
        key: String,
        value: String,
    },
    DeprecatedParameterForbidden {
        key: String,
    },
    UnknownParameterForbidden {
        key: String,
    },
    PluginIdMismatch {
        chain_plugin_id: String,
        actual_plugin_id: String,
    },
    DuplicateSchemaVersion {
        version: u32,
    },
    SchemaNotFound {
        version: u32,
    },
    DuplicateMigrationEdge {
        from_version: u32,
        to_version: u32,
    },
    InvalidMigrationStepOrder {
        from_version: u32,
        to_version: u32,
    },
    DowngradeUnsupported {
        from_version: u32,
        to_version: u32,
    },
    MigrationPathNotFound {
        from_version: u32,
        to_version: u32,
    },
    MigrationCycleDetected {
        version: u32,
    },
    InvalidLinearScale {
        key: String,
    },
    DigestMismatch {
        base_digest: String,
        actual_digest: String,
    },
    PatchConflict {
        key: String,
        detail: String,
    },
}

impl fmt::Display for PresetHashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyPresetName => write!(f, "预设名称不能为空"),
            Self::EmptyParameterKey => write!(f, "参数键名不能为空"),
            Self::NonFiniteFloat { key } => {
                write!(f, "参数「{}」包含非有限浮点数", key)
            }
            Self::MissingRequiredParameter { key } => {
                write!(f, "缺少必填参数「{}」", key)
            }
            Self::ParameterTypeMismatch {
                key,
                actual_type,
                required_type,
            } => write!(
                f,
                "参数「{}」类型不匹配：实际为{}，要求为{}",
                key, actual_type, required_type
            ),
            Self::ParameterOutOfRange {
                key,
                value,
                min,
                max,
            } => write!(
                f,
                "参数「{}」数值 {} 超出允许范围 [{}, {}]",
                key, value, min, max
            ),
            Self::InvalidEnumVariant { key, value } => {
                write!(f, "参数「{}」取值「{}」不在允许枚举集合内", key, value)
            }
            Self::DeprecatedParameterForbidden { key } => {
                write!(f, "严格模式禁止使用已废弃参数「{}」", key)
            }
            Self::UnknownParameterForbidden { key } => {
                write!(f, "严格模式禁止包含未声明参数「{}」", key)
            }
            Self::PluginIdMismatch {
                chain_plugin_id,
                actual_plugin_id,
            } => write!(
                f,
                "插件标识不匹配：要求「{}」，实际为「{}」",
                chain_plugin_id, actual_plugin_id
            ),
            Self::DuplicateSchemaVersion { version } => {
                write!(f, "架构注册表存在重复版本：v{}", version)
            }
            Self::SchemaNotFound { version } => {
                write!(f, "架构注册表未找到版本：v{}", version)
            }
            Self::DuplicateMigrationEdge {
                from_version,
                to_version,
            } => write!(
                f,
                "迁移链存在重复起始版本边：v{} -> v{}",
                from_version, to_version
            ),
            Self::InvalidMigrationStepOrder {
                from_version,
                to_version,
            } => write!(
                f,
                "迁移步骤版本必须严格递增：v{} -> v{}",
                from_version, to_version
            ),
            Self::DowngradeUnsupported {
                from_version,
                to_version,
            } => write!(
                f,
                "不支持预设版本降级：v{} -> v{}",
                from_version, to_version
            ),
            Self::MigrationPathNotFound {
                from_version,
                to_version,
            } => write!(
                f,
                "未找到从 v{} 到 v{} 的有效迁移路径",
                from_version, to_version
            ),
            Self::MigrationCycleDetected { version } => {
                write!(f, "迁移链检测到版本环：v{}", version)
            }
            Self::InvalidLinearScale { key } => {
                write!(f, "参数「{}」线性缩放配置无效：输入区间跨度不能为零", key)
            }
            Self::DigestMismatch {
                base_digest,
                actual_digest,
            } => write!(
                f,
                "内容哈希校验失败：基准摘要为 {}，实际摘要为 {}",
                base_digest, actual_digest
            ),
            Self::PatchConflict { key, detail } => {
                write!(f, "差异补丁应用冲突（参数「{}」）：{}", key, detail)
            }
        }
    }
}

impl Error for PresetHashError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatNormalizationPolicy {
    CanonicalizeNanAndNegZero,
    RejectNonFinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetValueType {
    Float,
    Int,
    Bool,
    Text,
    EnumVariant,
    Bytes,
    FloatArray,
}

impl PresetValueType {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Float => "浮点",
            Self::Int => "整数",
            Self::Bool => "布尔",
            Self::Text => "文本",
            Self::EnumVariant => "枚举",
            Self::Bytes => "字节数组",
            Self::FloatArray => "浮点数组",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PresetValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    Text(String),
    EnumVariant(String),
    Bytes(Vec<u8>),
    FloatArray(Vec<f64>),
}

pub fn canonicalize_f64_bits(value: f64) -> u64 {
    if value.is_nan() {
        CANONICAL_QNAN_BITS
    } else if value == 0.0 {
        POS_ZERO_BITS
    } else {
        value.to_bits()
    }
}

pub fn canonicalize_f64(
    value: f64,
    policy: FloatNormalizationPolicy,
    key: &str,
) -> Result<f64, PresetHashError> {
    match policy {
        FloatNormalizationPolicy::CanonicalizeNanAndNegZero => {
            Ok(f64::from_bits(canonicalize_f64_bits(value)))
        }
        FloatNormalizationPolicy::RejectNonFinite => {
            if !value.is_finite() {
                Err(PresetHashError::NonFiniteFloat {
                    key: key.to_string(),
                })
            } else if value == 0.0 {
                Ok(0.0)
            } else {
                Ok(value)
            }
        }
    }
}

impl PresetValue {
    pub fn value_type(&self) -> PresetValueType {
        match self {
            Self::Float(_) => PresetValueType::Float,
            Self::Int(_) => PresetValueType::Int,
            Self::Bool(_) => PresetValueType::Bool,
            Self::Text(_) => PresetValueType::Text,
            Self::EnumVariant(_) => PresetValueType::EnumVariant,
            Self::Bytes(_) => PresetValueType::Bytes,
            Self::FloatArray(_) => PresetValueType::FloatArray,
        }
    }

    pub fn canonicalize(
        &self,
        policy: FloatNormalizationPolicy,
        key: &str,
    ) -> Result<Self, PresetHashError> {
        match self {
            Self::Float(v) => Ok(Self::Float(canonicalize_f64(*v, policy, key)?)),
            Self::Int(v) => Ok(Self::Int(*v)),
            Self::Bool(v) => Ok(Self::Bool(*v)),
            Self::Text(v) => Ok(Self::Text(v.clone())),
            Self::EnumVariant(v) => Ok(Self::EnumVariant(v.clone())),
            Self::Bytes(v) => Ok(Self::Bytes(v.clone())),
            Self::FloatArray(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(canonicalize_f64(*item, policy, key)?);
                }
                Ok(Self::FloatArray(out))
            }
        }
    }

    pub fn canonical_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => {
                canonicalize_f64_bits(*a) == canonicalize_f64_bits(*b)
            }
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::EnumVariant(a), Self::EnumVariant(b)) => a == b,
            (Self::Bytes(a), Self::Bytes(b)) => a == b,
            (Self::FloatArray(a), Self::FloatArray(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(x, y)| canonicalize_f64_bits(*x) == canonicalize_f64_bits(*y))
            }
            _ => false,
        }
    }

    pub fn approx_eq(&self, other: &Self, float_epsilon: f64) -> bool {
        let eps = if float_epsilon.is_finite() && float_epsilon >= 0.0 {
            float_epsilon
        } else {
            0.0
        };
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => {
                if canonicalize_f64_bits(*a) == canonicalize_f64_bits(*b) {
                    true
                } else if a.is_finite() && b.is_finite() {
                    (*a - *b).abs() <= eps
                } else {
                    false
                }
            }
            (Self::FloatArray(a), Self::FloatArray(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b.iter()).all(|(x, y)| {
                        if canonicalize_f64_bits(*x) == canonicalize_f64_bits(*y) {
                            true
                        } else if x.is_finite() && y.is_finite() {
                            (*x - *y).abs() <= eps
                        } else {
                            false
                        }
                    })
            }
            _ => self.canonical_eq(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub plugin_id: String,
    pub schema_version: u32,
    pub preset_name: String,
    pub parameters: BTreeMap<String, PresetValue>,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

impl PresetSnapshot {
    pub fn new(
        plugin_id: impl Into<String>,
        schema_version: u32,
        preset_name: impl Into<String>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            schema_version,
            preset_name: preset_name.into(),
            parameters: BTreeMap::new(),
            tags: BTreeSet::new(),
            metadata: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PresetContentDigest {
    pub fnv1a_64: u64,
    pub sip24_64: u64,
}

impl PresetContentDigest {
    pub fn to_fnv1a_hex(self) -> String {
        format!("{:016x}", self.fnv1a_64)
    }

    pub fn to_sip24_hex(self) -> String {
        format!("{:016x}", self.sip24_64)
    }

    pub fn to_composite_hex(self) -> String {
        format!("fnv1a:{:016x}:sip24:{:016x}", self.fnv1a_64, self.sip24_64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalPresetSnapshot {
    pub snapshot: PresetSnapshot,
    pub canonical_bytes: Vec<u8>,
    pub digest: PresetContentDigest,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn sip_round(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64) {
    *v0 = v0.wrapping_add(*v1);
    *v1 = v1.rotate_left(13);
    *v1 ^= *v0;
    *v0 = v0.rotate_left(32);

    *v2 = v2.wrapping_add(*v3);
    *v3 = v3.rotate_left(16);
    *v3 ^= *v2;

    *v0 = v0.wrapping_add(*v3);
    *v3 = v3.rotate_left(21);
    *v3 ^= *v0;

    *v2 = v2.wrapping_add(*v1);
    *v1 = v1.rotate_left(17);
    *v1 ^= *v2;
    *v2 = v2.rotate_left(32);
}

pub fn siphash24_64(bytes: &[u8], k0: u64, k1: u64) -> u64 {
    let mut v0 = 0x736f_6d65_7073_6575_u64 ^ k0;
    let mut v1 = 0x646f_7261_6e64_6f6d_u64 ^ k1;
    let mut v2 = 0x6c79_6765_6e65_7261_u64 ^ k0;
    let mut v3 = 0x7465_6462_7974_6573_u64 ^ k1;

    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        let mut arr = [0_u8; 8];
        arr.copy_from_slice(chunk);
        let m = u64::from_le_bytes(arr);
        v3 ^= m;
        sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
        sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
        v0 ^= m;
    }

    let rem = chunks.remainder();
    let mut b = ((bytes.len() as u64) & 0xff) << 56;
    for (idx, byte) in rem.iter().enumerate() {
        b |= u64::from(*byte) << (idx * 8);
    }

    v3 ^= b;
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
    v0 ^= b;

    v2 ^= 0xff;
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);
    sip_round(&mut v0, &mut v1, &mut v2, &mut v3);

    v0 ^ v1 ^ v2 ^ v3
}

fn push_len_prefixed_str(out: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn encode_value(out: &mut Vec<u8>, value: &PresetValue) {
    match value {
        PresetValue::Float(v) => {
            out.push(0x01);
            out.extend_from_slice(&canonicalize_f64_bits(*v).to_le_bytes());
        }
        PresetValue::Int(v) => {
            out.push(0x02);
            out.extend_from_slice(&v.to_le_bytes());
        }
        PresetValue::Bool(v) => {
            out.push(0x03);
            out.push(if *v { 1 } else { 0 });
        }
        PresetValue::Text(v) => {
            out.push(0x04);
            push_len_prefixed_str(out, v);
        }
        PresetValue::EnumVariant(v) => {
            out.push(0x05);
            push_len_prefixed_str(out, v);
        }
        PresetValue::Bytes(v) => {
            out.push(0x06);
            out.extend_from_slice(&(v.len() as u32).to_le_bytes());
            out.extend_from_slice(v);
        }
        PresetValue::FloatArray(items) => {
            out.push(0x07);
            out.extend_from_slice(&(items.len() as u32).to_le_bytes());
            for item in items {
                out.extend_from_slice(&canonicalize_f64_bits(*item).to_le_bytes());
            }
        }
    }
}

pub fn canonicalize_snapshot(
    snapshot: &PresetSnapshot,
    policy: FloatNormalizationPolicy,
) -> Result<CanonicalPresetSnapshot, PresetHashError> {
    if snapshot.plugin_id.trim().is_empty() {
        return Err(PresetHashError::EmptyPluginId);
    }
    if snapshot.preset_name.trim().is_empty() {
        return Err(PresetHashError::EmptyPresetName);
    }

    let mut normalized_params = BTreeMap::new();
    for (key, value) in &snapshot.parameters {
        if key.trim().is_empty() {
            return Err(PresetHashError::EmptyParameterKey);
        }
        let norm_value = value.canonicalize(policy, key)?;
        normalized_params.insert(key.clone(), norm_value);
    }

    let normalized = PresetSnapshot {
        plugin_id: snapshot.plugin_id.clone(),
        schema_version: snapshot.schema_version,
        preset_name: snapshot.preset_name.clone(),
        parameters: normalized_params,
        tags: snapshot.tags.clone(),
        metadata: snapshot.metadata.clone(),
    };

    let mut bytes = Vec::new();
    bytes.extend_from_slice(DOMAIN_TAG);
    bytes.extend_from_slice(&normalized.schema_version.to_le_bytes());
    push_len_prefixed_str(&mut bytes, &normalized.plugin_id);
    push_len_prefixed_str(&mut bytes, &normalized.preset_name);

    bytes.extend_from_slice(&(normalized.parameters.len() as u32).to_le_bytes());
    for (key, value) in &normalized.parameters {
        push_len_prefixed_str(&mut bytes, key);
        encode_value(&mut bytes, value);
    }

    bytes.extend_from_slice(&(normalized.tags.len() as u32).to_le_bytes());
    for tag in &normalized.tags {
        push_len_prefixed_str(&mut bytes, tag);
    }

    bytes.extend_from_slice(&(normalized.metadata.len() as u32).to_le_bytes());
    for (k, v) in &normalized.metadata {
        push_len_prefixed_str(&mut bytes, k);
        push_len_prefixed_str(&mut bytes, v);
    }

    let digest = PresetContentDigest {
        fnv1a_64: fnv1a_64(&bytes),
        sip24_64: siphash24_64(&bytes, DEFAULT_SIP_KEY_0, DEFAULT_SIP_KEY_1),
    };

    Ok(CanonicalPresetSnapshot {
        snapshot: normalized,
        canonical_bytes: bytes,
        digest,
    })
}

pub fn verify_snapshot_digest(
    snapshot: &PresetSnapshot,
    policy: FloatNormalizationPolicy,
    target_digest: PresetContentDigest,
) -> Result<(), PresetHashError> {
    let canonical = canonicalize_snapshot(snapshot, policy)?;
    if canonical.digest != target_digest {
        return Err(PresetHashError::DigestMismatch {
            base_digest: target_digest.to_composite_hex(),
            actual_digest: canonical.digest.to_composite_hex(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericBounds {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSpec {
    pub key: String,
    pub value_type: PresetValueType,
    pub default_value: PresetValue,
    pub required: bool,
    pub deprecated: bool,
    pub replacement_key: Option<String>,
    pub numeric_bounds: Option<NumericBounds>,
    pub allowed_variants: BTreeSet<String>,
}

impl ParameterSpec {
    pub fn required_float(key: impl Into<String>, default_value: f64, min: f64, max: f64) -> Self {
        Self {
            key: key.into(),
            value_type: PresetValueType::Float,
            default_value: PresetValue::Float(default_value),
            required: true,
            deprecated: false,
            replacement_key: None,
            numeric_bounds: Some(NumericBounds { min, max }),
            allowed_variants: BTreeSet::new(),
        }
    }

    pub fn required_enum(
        key: impl Into<String>,
        default_variant: impl Into<String>,
        variants: &[&str],
    ) -> Self {
        let mut allowed = BTreeSet::new();
        for variant in variants {
            allowed.insert((*variant).to_string());
        }
        Self {
            key: key.into(),
            value_type: PresetValueType::EnumVariant,
            default_value: PresetValue::EnumVariant(default_variant.into()),
            required: true,
            deprecated: false,
            replacement_key: None,
            numeric_bounds: None,
            allowed_variants: allowed,
        }
    }

    pub fn deprecated_alias(
        key: impl Into<String>,
        value_type: PresetValueType,
        default_value: PresetValue,
        replacement_key: Option<String>,
    ) -> Self {
        Self {
            key: key.into(),
            value_type,
            default_value,
            required: false,
            deprecated: true,
            replacement_key,
            numeric_bounds: None,
            allowed_variants: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSchema {
    pub plugin_id: String,
    pub version: u32,
    pub parameters: BTreeMap<String, ParameterSpec>,
}

impl PresetSchema {
    pub fn new(plugin_id: impl Into<String>, version: u32) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            version,
            parameters: BTreeMap::new(),
        }
    }

    pub fn with_parameter(mut self, spec: ParameterSpec) -> Self {
        self.parameters.insert(spec.key.clone(), spec);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityPolicy {
    Strict,
    CompatibleFallback,
    PreserveUnknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompatibilityAction {
    FilledMissingDefault {
        key: String,
    },
    RemappedDeprecated {
        old_key: String,
        new_key: String,
    },
    DroppedDeprecated {
        key: String,
    },
    ClampedNumeric {
        key: String,
        before: f64,
        after: f64,
    },
    DroppedUnknown {
        key: String,
    },
    PreservedUnknown {
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompatibilityReport {
    pub actions: Vec<CompatibilityAction>,
}

impl CompatibilityReport {
    pub fn is_clean(&self) -> bool {
        self.actions.is_empty()
    }
}

pub fn validate_and_reconcile_snapshot(
    snapshot: &PresetSnapshot,
    schema: &PresetSchema,
    compat_policy: CompatibilityPolicy,
    float_policy: FloatNormalizationPolicy,
) -> Result<(PresetSnapshot, CompatibilityReport), PresetHashError> {
    if snapshot.plugin_id != schema.plugin_id {
        return Err(PresetHashError::PluginIdMismatch {
            chain_plugin_id: schema.plugin_id.clone(),
            actual_plugin_id: snapshot.plugin_id.clone(),
        });
    }

    let mut working = snapshot.clone();
    working.schema_version = schema.version;
    let mut report = CompatibilityReport::default();

    let existing_keys: Vec<String> = working.parameters.keys().cloned().collect();
    for key in existing_keys {
        match schema.parameters.get(&key) {
            None => match compat_policy {
                CompatibilityPolicy::Strict => {
                    return Err(PresetHashError::UnknownParameterForbidden { key });
                }
                CompatibilityPolicy::CompatibleFallback => {
                    working.parameters.remove(&key);
                    report
                        .actions
                        .push(CompatibilityAction::DroppedUnknown { key });
                }
                CompatibilityPolicy::PreserveUnknown => {
                    report
                        .actions
                        .push(CompatibilityAction::PreservedUnknown { key });
                }
            },
            Some(spec) if spec.deprecated => match compat_policy {
                CompatibilityPolicy::Strict => {
                    return Err(PresetHashError::DeprecatedParameterForbidden { key });
                }
                CompatibilityPolicy::CompatibleFallback | CompatibilityPolicy::PreserveUnknown => {
                    if let Some(old_val) = working.parameters.remove(&key) {
                        if let Some(replacement) = &spec.replacement_key {
                            if !working.parameters.contains_key(replacement) {
                                working.parameters.insert(replacement.clone(), old_val);
                                report
                                    .actions
                                    .push(CompatibilityAction::RemappedDeprecated {
                                        old_key: key,
                                        new_key: replacement.clone(),
                                    });
                            } else {
                                report
                                    .actions
                                    .push(CompatibilityAction::DroppedDeprecated { key });
                            }
                        } else {
                            report
                                .actions
                                .push(CompatibilityAction::DroppedDeprecated { key });
                        }
                    }
                }
            },
            Some(_) => {}
        }
    }

    for (key, spec) in &schema.parameters {
        if spec.deprecated {
            continue;
        }
        if !working.parameters.contains_key(key) {
            if spec.required {
                match compat_policy {
                    CompatibilityPolicy::Strict => {
                        return Err(PresetHashError::MissingRequiredParameter { key: key.clone() });
                    }
                    CompatibilityPolicy::CompatibleFallback
                    | CompatibilityPolicy::PreserveUnknown => {
                        working
                            .parameters
                            .insert(key.clone(), spec.default_value.clone());
                        report
                            .actions
                            .push(CompatibilityAction::FilledMissingDefault { key: key.clone() });
                    }
                }
            }
            continue;
        }

        if let Some(raw_val) = working.parameters.get(key).cloned() {
            let mut value = raw_val.canonicalize(float_policy, key)?;
            if value.value_type() != spec.value_type {
                return Err(PresetHashError::ParameterTypeMismatch {
                    key: key.clone(),
                    actual_type: value.value_type().display_label().to_string(),
                    required_type: spec.value_type.display_label().to_string(),
                });
            }

            if let PresetValue::Float(num) = value {
                if let Some(bounds) = spec.numeric_bounds {
                    if num.is_finite() && (num < bounds.min || num > bounds.max) {
                        match compat_policy {
                            CompatibilityPolicy::Strict => {
                                return Err(PresetHashError::ParameterOutOfRange {
                                    key: key.clone(),
                                    value: num,
                                    min: bounds.min,
                                    max: bounds.max,
                                });
                            }
                            CompatibilityPolicy::CompatibleFallback
                            | CompatibilityPolicy::PreserveUnknown => {
                                let clamped = num.clamp(bounds.min, bounds.max);
                                value = PresetValue::Float(clamped);
                                report.actions.push(CompatibilityAction::ClampedNumeric {
                                    key: key.clone(),
                                    before: num,
                                    after: clamped,
                                });
                            }
                        }
                    }
                }
            }

            if let PresetValue::EnumVariant(ref variant) = value {
                if !spec.allowed_variants.is_empty() && !spec.allowed_variants.contains(variant) {
                    return Err(PresetHashError::InvalidEnumVariant {
                        key: key.clone(),
                        value: variant.clone(),
                    });
                }
            }

            working.parameters.insert(key.clone(), value);
        }
    }

    Ok((working, report))
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationOp {
    RenameParameter {
        from_key: String,
        to_key: String,
    },
    AddParameterIfMissing {
        key: String,
        default_value: PresetValue,
    },
    RemoveParameter {
        key: String,
    },
    LinearRescaleFloat {
        key: String,
        in_min: f64,
        in_max: f64,
        out_min: f64,
        out_max: f64,
        clamp_output: bool,
    },
    ClampFloat {
        key: String,
        min: f64,
        max: f64,
    },
    MapEnumValue {
        key: String,
        mapping: BTreeMap<String, String>,
        fallback: Option<String>,
    },
    ConvertIntToFloat {
        key: String,
        scale: f64,
    },
    ConvertBoolToEnum {
        key: String,
        true_variant: String,
        false_variant: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStep {
    pub from_version: u32,
    pub to_version: u32,
    pub description: String,
    pub operations: Vec<MigrationOp>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationStepTrace {
    pub from_version: u32,
    pub to_version: u32,
    pub before_digest: PresetContentDigest,
    pub after_digest: PresetContentDigest,
    pub applied_ops: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReceipt {
    pub source_version: u32,
    pub target_version: u32,
    pub source_digest: PresetContentDigest,
    pub final_digest: PresetContentDigest,
    pub step_traces: Vec<MigrationStepTrace>,
    pub compatibility_report: CompatibilityReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationChain {
    pub plugin_id: String,
    pub schemas: BTreeMap<u32, PresetSchema>,
    pub steps: BTreeMap<u32, MigrationStep>,
}

impl MigrationChain {
    pub fn new(plugin_id: impl Into<String>) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            schemas: BTreeMap::new(),
            steps: BTreeMap::new(),
        }
    }

    pub fn register_schema(&mut self, schema: PresetSchema) -> Result<(), PresetHashError> {
        if schema.plugin_id != self.plugin_id {
            return Err(PresetHashError::PluginIdMismatch {
                chain_plugin_id: self.plugin_id.clone(),
                actual_plugin_id: schema.plugin_id,
            });
        }
        if self.schemas.contains_key(&schema.version) {
            return Err(PresetHashError::DuplicateSchemaVersion {
                version: schema.version,
            });
        }
        self.schemas.insert(schema.version, schema);
        Ok(())
    }

    pub fn register_step(&mut self, step: MigrationStep) -> Result<(), PresetHashError> {
        if step.to_version <= step.from_version {
            return Err(PresetHashError::InvalidMigrationStepOrder {
                from_version: step.from_version,
                to_version: step.to_version,
            });
        }
        if self.steps.contains_key(&step.from_version) {
            return Err(PresetHashError::DuplicateMigrationEdge {
                from_version: step.from_version,
                to_version: step.to_version,
            });
        }
        self.steps.insert(step.from_version, step);
        Ok(())
    }

    pub fn plan_path(
        &self,
        from_version: u32,
        to_version: u32,
    ) -> Result<Vec<&MigrationStep>, PresetHashError> {
        if to_version < from_version {
            return Err(PresetHashError::DowngradeUnsupported {
                from_version,
                to_version,
            });
        }
        let mut path = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = from_version;

        while cursor < to_version {
            if !visited.insert(cursor) {
                return Err(PresetHashError::MigrationCycleDetected { version: cursor });
            }
            match self.steps.get(&cursor) {
                Some(step) if step.to_version <= to_version => {
                    path.push(step);
                    cursor = step.to_version;
                }
                _ => {
                    return Err(PresetHashError::MigrationPathNotFound {
                        from_version,
                        to_version,
                    });
                }
            }
        }

        Ok(path)
    }

    pub fn migrate(
        &self,
        snapshot: &PresetSnapshot,
        target_version: u32,
        compat_policy: CompatibilityPolicy,
        float_policy: FloatNormalizationPolicy,
    ) -> Result<(CanonicalPresetSnapshot, MigrationReceipt), PresetHashError> {
        if snapshot.plugin_id != self.plugin_id {
            return Err(PresetHashError::PluginIdMismatch {
                chain_plugin_id: self.plugin_id.clone(),
                actual_plugin_id: snapshot.plugin_id.clone(),
            });
        }

        let target_schema =
            self.schemas
                .get(&target_version)
                .ok_or(PresetHashError::SchemaNotFound {
                    version: target_version,
                })?;

        let initial_canonical = canonicalize_snapshot(snapshot, float_policy)?;
        let steps = self.plan_path(snapshot.schema_version, target_version)?;

        let mut working = initial_canonical.snapshot.clone();
        let mut traces = Vec::with_capacity(steps.len());

        for step in steps {
            let before_digest = canonicalize_snapshot(&working, float_policy)?.digest;
            let mut applied_ops = 0_usize;

            for op in &step.operations {
                if apply_migration_op(&mut working, op, float_policy)? {
                    applied_ops += 1;
                }
            }

            working.schema_version = step.to_version;
            let after_digest = canonicalize_snapshot(&working, float_policy)?.digest;
            traces.push(MigrationStepTrace {
                from_version: step.from_version,
                to_version: step.to_version,
                before_digest,
                after_digest,
                applied_ops,
            });
        }

        let (reconciled, compatibility_report) =
            validate_and_reconcile_snapshot(&working, target_schema, compat_policy, float_policy)?;
        let final_canonical = canonicalize_snapshot(&reconciled, float_policy)?;

        let receipt = MigrationReceipt {
            source_version: snapshot.schema_version,
            target_version,
            source_digest: initial_canonical.digest,
            final_digest: final_canonical.digest,
            step_traces: traces,
            compatibility_report,
        };

        Ok((final_canonical, receipt))
    }

    pub fn verify_receipt(
        &self,
        original: &PresetSnapshot,
        migrated: &PresetSnapshot,
        receipt: &MigrationReceipt,
        float_policy: FloatNormalizationPolicy,
    ) -> Result<(), PresetHashError> {
        verify_snapshot_digest(original, float_policy, receipt.source_digest)?;
        verify_snapshot_digest(migrated, float_policy, receipt.final_digest)?;

        let mut cursor_version = receipt.source_version;
        for trace in &receipt.step_traces {
            if trace.from_version != cursor_version || trace.to_version <= trace.from_version {
                return Err(PresetHashError::InvalidMigrationStepOrder {
                    from_version: trace.from_version,
                    to_version: trace.to_version,
                });
            }
            cursor_version = trace.to_version;
        }

        if cursor_version != receipt.target_version
            || migrated.schema_version != receipt.target_version
        {
            return Err(PresetHashError::MigrationPathNotFound {
                from_version: receipt.source_version,
                to_version: receipt.target_version,
            });
        }

        Ok(())
    }
}

fn apply_migration_op(
    snapshot: &mut PresetSnapshot,
    op: &MigrationOp,
    float_policy: FloatNormalizationPolicy,
) -> Result<bool, PresetHashError> {
    match op {
        MigrationOp::RenameParameter { from_key, to_key } => {
            if let Some(val) = snapshot.parameters.remove(from_key) {
                snapshot.parameters.insert(to_key.clone(), val);
                Ok(true)
            } else {
                Ok(false)
            }
        }
        MigrationOp::AddParameterIfMissing { key, default_value } => {
            if !snapshot.parameters.contains_key(key) {
                let norm = default_value.canonicalize(float_policy, key)?;
                snapshot.parameters.insert(key.clone(), norm);
                Ok(true)
            } else {
                Ok(false)
            }
        }
        MigrationOp::RemoveParameter { key } => Ok(snapshot.parameters.remove(key).is_some()),
        MigrationOp::LinearRescaleFloat {
            key,
            in_min,
            in_max,
            out_min,
            out_max,
            clamp_output,
        } => {
            let span = in_max - in_min;
            if !span.is_finite() || span == 0.0 {
                return Err(PresetHashError::InvalidLinearScale { key: key.clone() });
            }
            if let Some(PresetValue::Float(val)) = snapshot.parameters.get(key).cloned() {
                if !val.is_finite() {
                    return Err(PresetHashError::NonFiniteFloat { key: key.clone() });
                }
                let t = (val - in_min) / span;
                let mut scaled = out_min + t * (out_max - out_min);
                if *clamp_output {
                    let lo = out_min.min(*out_max);
                    let hi = out_min.max(*out_max);
                    scaled = scaled.clamp(lo, hi);
                }
                let norm = canonicalize_f64(scaled, float_policy, key)?;
                snapshot
                    .parameters
                    .insert(key.clone(), PresetValue::Float(norm));
                Ok(true)
            } else {
                Ok(false)
            }
        }
        MigrationOp::ClampFloat { key, min, max } => {
            if let Some(PresetValue::Float(val)) = snapshot.parameters.get(key).cloned() {
                if !val.is_finite() {
                    return Err(PresetHashError::NonFiniteFloat { key: key.clone() });
                }
                let clamped = canonicalize_f64(val.clamp(*min, *max), float_policy, key)?;
                snapshot
                    .parameters
                    .insert(key.clone(), PresetValue::Float(clamped));
                Ok(true)
            } else {
                Ok(false)
            }
        }
        MigrationOp::MapEnumValue {
            key,
            mapping,
            fallback,
        } => {
            if let Some(PresetValue::EnumVariant(current)) = snapshot.parameters.get(key).cloned() {
                if let Some(mapped) = mapping.get(&current) {
                    snapshot
                        .parameters
                        .insert(key.clone(), PresetValue::EnumVariant(mapped.clone()));
                    Ok(true)
                } else if let Some(fb) = fallback {
                    snapshot
                        .parameters
                        .insert(key.clone(), PresetValue::EnumVariant(fb.clone()));
                    Ok(true)
                } else {
                    Ok(false)
                }
            } else {
                Ok(false)
            }
        }
        MigrationOp::ConvertIntToFloat { key, scale } => {
            if let Some(PresetValue::Int(v)) = snapshot.parameters.get(key).cloned() {
                let converted = canonicalize_f64((v as f64) * (*scale), float_policy, key)?;
                snapshot
                    .parameters
                    .insert(key.clone(), PresetValue::Float(converted));
                Ok(true)
            } else {
                Ok(false)
            }
        }
        MigrationOp::ConvertBoolToEnum {
            key,
            true_variant,
            false_variant,
        } => {
            if let Some(PresetValue::Bool(flag)) = snapshot.parameters.get(key).cloned() {
                let variant = if flag {
                    true_variant.clone()
                } else {
                    false_variant.clone()
                };
                snapshot
                    .parameters
                    .insert(key.clone(), PresetValue::EnumVariant(variant));
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterDiffEntry {
    Added {
        key: String,
        value: PresetValue,
    },
    Removed {
        key: String,
        value: PresetValue,
    },
    Changed {
        key: String,
        before: PresetValue,
        after: PresetValue,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataDiffEntry {
    Added {
        key: String,
        value: String,
    },
    Removed {
        key: String,
        value: String,
    },
    Changed {
        key: String,
        before: String,
        after: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetDiff {
    pub base_digest: PresetContentDigest,
    pub target_digest: PresetContentDigest,
    pub schema_version_change: Option<(u32, u32)>,
    pub preset_name_change: Option<(String, String)>,
    pub parameter_changes: Vec<ParameterDiffEntry>,
    pub added_tags: BTreeSet<String>,
    pub removed_tags: BTreeSet<String>,
    pub metadata_changes: Vec<MetadataDiffEntry>,
}

impl PresetDiff {
    pub fn is_empty(&self) -> bool {
        self.schema_version_change.is_none()
            && self.preset_name_change.is_none()
            && self.parameter_changes.is_empty()
            && self.added_tags.is_empty()
            && self.removed_tags.is_empty()
            && self.metadata_changes.is_empty()
    }

    pub fn changed_parameter_count(&self) -> usize {
        self.parameter_changes.len()
    }
}

pub fn diff_snapshots(
    base: &PresetSnapshot,
    target: &PresetSnapshot,
    float_policy: FloatNormalizationPolicy,
    float_epsilon: f64,
) -> Result<PresetDiff, PresetHashError> {
    if base.plugin_id != target.plugin_id {
        return Err(PresetHashError::PluginIdMismatch {
            chain_plugin_id: base.plugin_id.clone(),
            actual_plugin_id: target.plugin_id.clone(),
        });
    }

    let base_canon = canonicalize_snapshot(base, float_policy)?;
    let target_canon = canonicalize_snapshot(target, float_policy)?;

    let schema_version_change =
        if base_canon.snapshot.schema_version != target_canon.snapshot.schema_version {
            Some((
                base_canon.snapshot.schema_version,
                target_canon.snapshot.schema_version,
            ))
        } else {
            None
        };

    let preset_name_change = if base_canon.snapshot.preset_name != target_canon.snapshot.preset_name
    {
        Some((
            base_canon.snapshot.preset_name.clone(),
            target_canon.snapshot.preset_name.clone(),
        ))
    } else {
        None
    };

    let mut all_param_keys = BTreeSet::new();
    for k in base_canon.snapshot.parameters.keys() {
        all_param_keys.insert(k.clone());
    }
    for k in target_canon.snapshot.parameters.keys() {
        all_param_keys.insert(k.clone());
    }

    let mut parameter_changes = Vec::new();
    for key in all_param_keys {
        match (
            base_canon.snapshot.parameters.get(&key),
            target_canon.snapshot.parameters.get(&key),
        ) {
            (None, Some(after)) => {
                parameter_changes.push(ParameterDiffEntry::Added {
                    key,
                    value: after.clone(),
                });
            }
            (Some(before), None) => {
                parameter_changes.push(ParameterDiffEntry::Removed {
                    key,
                    value: before.clone(),
                });
            }
            (Some(before), Some(after)) => {
                if !before.approx_eq(after, float_epsilon) {
                    parameter_changes.push(ParameterDiffEntry::Changed {
                        key,
                        before: before.clone(),
                        after: after.clone(),
                    });
                }
            }
            (None, None) => {}
        }
    }

    let mut added_tags = BTreeSet::new();
    for tag in &target_canon.snapshot.tags {
        if !base_canon.snapshot.tags.contains(tag) {
            added_tags.insert(tag.clone());
        }
    }

    let mut removed_tags = BTreeSet::new();
    for tag in &base_canon.snapshot.tags {
        if !target_canon.snapshot.tags.contains(tag) {
            removed_tags.insert(tag.clone());
        }
    }

    let mut all_meta_keys = BTreeSet::new();
    for k in base_canon.snapshot.metadata.keys() {
        all_meta_keys.insert(k.clone());
    }
    for k in target_canon.snapshot.metadata.keys() {
        all_meta_keys.insert(k.clone());
    }

    let mut metadata_changes = Vec::new();
    for key in all_meta_keys {
        match (
            base_canon.snapshot.metadata.get(&key),
            target_canon.snapshot.metadata.get(&key),
        ) {
            (None, Some(after)) => {
                metadata_changes.push(MetadataDiffEntry::Added {
                    key,
                    value: after.clone(),
                });
            }
            (Some(before), None) => {
                metadata_changes.push(MetadataDiffEntry::Removed {
                    key,
                    value: before.clone(),
                });
            }
            (Some(before), Some(after)) if before != after => {
                metadata_changes.push(MetadataDiffEntry::Changed {
                    key,
                    before: before.clone(),
                    after: after.clone(),
                });
            }
            _ => {}
        }
    }

    Ok(PresetDiff {
        base_digest: base_canon.digest,
        target_digest: target_canon.digest,
        schema_version_change,
        preset_name_change,
        parameter_changes,
        added_tags,
        removed_tags,
        metadata_changes,
    })
}

pub fn apply_diff(
    base: &PresetSnapshot,
    diff: &PresetDiff,
    float_policy: FloatNormalizationPolicy,
) -> Result<CanonicalPresetSnapshot, PresetHashError> {
    let base_canon = canonicalize_snapshot(base, float_policy)?;
    if base_canon.digest != diff.base_digest {
        return Err(PresetHashError::DigestMismatch {
            base_digest: diff.base_digest.to_composite_hex(),
            actual_digest: base_canon.digest.to_composite_hex(),
        });
    }

    let mut next = base_canon.snapshot;

    if let Some((from_v, to_v)) = diff.schema_version_change {
        if next.schema_version != from_v {
            return Err(PresetHashError::PatchConflict {
                key: "schema_version".to_string(),
                detail: format!(
                    "版本不匹配，当前为 v{}，补丁基准为 v{}",
                    next.schema_version, from_v
                ),
            });
        }
        next.schema_version = to_v;
    }

    if let Some((ref old_name, ref new_name)) = diff.preset_name_change {
        if &next.preset_name != old_name {
            return Err(PresetHashError::PatchConflict {
                key: "preset_name".to_string(),
                detail: "预设名称与补丁基准不一致".to_string(),
            });
        }
        next.preset_name = new_name.clone();
    }

    for entry in &diff.parameter_changes {
        match entry {
            ParameterDiffEntry::Added { key, value } => {
                if next.parameters.contains_key(key) {
                    return Err(PresetHashError::PatchConflict {
                        key: key.clone(),
                        detail: "待新增参数已存在".to_string(),
                    });
                }
                next.parameters.insert(key.clone(), value.clone());
            }
            ParameterDiffEntry::Removed { key, value } => match next.parameters.get(key) {
                Some(current) if current.canonical_eq(value) => {
                    next.parameters.remove(key);
                }
                _ => {
                    return Err(PresetHashError::PatchConflict {
                        key: key.clone(),
                        detail: "待删除参数不存在或当前值与基准不符".to_string(),
                    });
                }
            },
            ParameterDiffEntry::Changed { key, before, after } => match next.parameters.get(key) {
                Some(current) if current.canonical_eq(before) => {
                    next.parameters.insert(key.clone(), after.clone());
                }
                _ => {
                    return Err(PresetHashError::PatchConflict {
                        key: key.clone(),
                        detail: "待修改参数不存在或当前值与基准不符".to_string(),
                    });
                }
            },
        }
    }

    for tag in &diff.removed_tags {
        next.tags.remove(tag);
    }
    for tag in &diff.added_tags {
        next.tags.insert(tag.clone());
    }

    for meta in &diff.metadata_changes {
        match meta {
            MetadataDiffEntry::Added { key, value } => {
                next.metadata.insert(key.clone(), value.clone());
            }
            MetadataDiffEntry::Removed { key, .. } => {
                next.metadata.remove(key);
            }
            MetadataDiffEntry::Changed { key, after, .. } => {
                next.metadata.insert(key.clone(), after.clone());
            }
        }
    }

    let result = canonicalize_snapshot(&next, float_policy)?;
    if result.digest != diff.target_digest {
        return Err(PresetHashError::DigestMismatch {
            base_digest: diff.target_digest.to_composite_hex(),
            actual_digest: result.digest.to_composite_hex(),
        });
    }
    Ok(result)
}
