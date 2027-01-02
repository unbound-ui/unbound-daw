use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_MAX_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_PARAMETER_TOLERANCE: f64 = 1e-6;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 768000.0;
const BRIDGE_ENVELOPE_MAGIC: &[u8; 4] = b"UBM1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    AudioUnit,
    Clap,
}

impl PluginFormat {
    pub fn canonical_code(self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::AudioUnit => "au",
            Self::Clap => "clap",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::AudioUnit => "AudioUnit",
            Self::Clap => "CLAP",
        }
    }

    pub fn tag_byte(self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::AudioUnit => 2,
            Self::Clap => 3,
        }
    }

    pub fn from_tag_byte(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Vst3),
            2 => Some(Self::AudioUnit),
            3 => Some(Self::Clap),
            _ => None,
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Vst3, Self::AudioUnit, Self::Clap]
    }
}

impl fmt::Display for PluginFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeMigrationError {
    EmptyPluginIdentity,
    InvalidFormatId {
        format: PluginFormat,
        reason: String,
    },
    InvalidParameterValue {
        key: String,
        reason: String,
    },
    UnsupportedMigrationPath {
        source: PluginFormat,
        target: PluginFormat,
    },
    IdentityMismatch {
        expected: String,
        actual: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ChunkSizeLimitExceeded {
        actual: usize,
        limit: usize,
    },
    SchemaVersionIncompatible {
        source_version: u32,
        target_version: u32,
    },
    MissingRequiredParameter {
        key: String,
    },
    DuplicateMappingKey {
        key: String,
    },
    SampleRateInvalid {
        value_bits: u64,
    },
    OpaqueChunkRequired {
        source: PluginFormat,
        target: PluginFormat,
    },
    CurveRangeInvalid {
        key: String,
        reason: String,
    },
    UnknownIdentity {
        canonical_key: String,
    },
    EmptyFallbackCandidates,
    EnvelopeCorrupted {
        reason: String,
    },
}

impl fmt::Display for BridgeMigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginIdentity => f.write_str("插件规范标识不能为空"),
            Self::InvalidFormatId { format, reason } => {
                write!(f, "插件格式 {format} 标识无效：{reason}")
            }
            Self::InvalidParameterValue { key, reason } => {
                write!(f, "参数 {key} 取值无效：{reason}")
            }
            Self::UnsupportedMigrationPath { source, target } => {
                write!(f, "不支持从 {source} 迁移至 {target}")
            }
            Self::IdentityMismatch { expected, actual } => {
                write!(f, "插件身份不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "状态块校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
            Self::ChunkSizeLimitExceeded { actual, limit } => {
                write!(f, "状态块大小超限：实际 {actual} 字节，上限 {limit} 字节")
            }
            Self::SchemaVersionIncompatible {
                source_version,
                target_version,
            } => {
                write!(
                    f,
                    "状态架构版本不兼容：源版本 {source_version}，目标版本 {target_version}"
                )
            }
            Self::MissingRequiredParameter { key } => {
                write!(f, "缺少必需参数：{key}")
            }
            Self::DuplicateMappingKey { key } => {
                write!(f, "存在重复的参数映射键：{key}")
            }
            Self::SampleRateInvalid { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(f, "采样率超出有效范围：{value}")
            }
            Self::OpaqueChunkRequired { source, target } => {
                write!(f, "从 {source} 迁移至 {target} 需要可用的不透明状态块")
            }
            Self::CurveRangeInvalid { key, reason } => {
                write!(f, "参数 {key} 曲线区间无效：{reason}")
            }
            Self::UnknownIdentity { canonical_key } => {
                write!(f, "未注册的插件规范标识：{canonical_key}")
            }
            Self::EmptyFallbackCandidates => f.write_str("没有可用的目标格式回退候选"),
            Self::EnvelopeCorrupted { reason } => {
                write!(f, "桥接状态信封损坏：{reason}")
            }
        }
    }
}

impl core::error::Error for BridgeMigrationError {}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn validate_format_identifier(
    format: PluginFormat,
    raw_id: &str,
) -> Result<(), BridgeMigrationError> {
    let trimmed = raw_id.trim();
    if trimmed.is_empty() {
        return Err(BridgeMigrationError::InvalidFormatId {
            format,
            reason: "标识字符串为空".to_owned(),
        });
    }
    match format {
        PluginFormat::Vst3 => {
            if trimmed.len() != 32 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(BridgeMigrationError::InvalidFormatId {
                    format,
                    reason: "VST3 类标识必须为 32 位十六进制字符".to_owned(),
                });
            }
        }
        PluginFormat::AudioUnit => {
            let parts: Vec<&str> = trimmed.split(':').collect();
            if parts.len() != 3 || parts.iter().any(|p| p.len() != 4 || !p.is_ascii()) {
                return Err(BridgeMigrationError::InvalidFormatId {
                    format,
                    reason: "AudioUnit 标识必须为 type:subtype:manufacturer 四字符三元组"
                        .to_owned(),
                });
            }
        }
        PluginFormat::Clap => {
            if !trimmed.contains('.') || trimmed.starts_with('.') || trimmed.ends_with('.') {
                return Err(BridgeMigrationError::InvalidFormatId {
                    format,
                    reason: "CLAP 标识必须采用反向域名格式".to_owned(),
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalPluginIdentity {
    pub canonical_key: String,
    pub vendor: String,
    pub product_name: String,
    pub schema_version: u32,
    pub format_ids: BTreeMap<PluginFormat, String>,
}

impl CanonicalPluginIdentity {
    pub fn new(
        canonical_key: impl Into<String>,
        vendor: impl Into<String>,
        product_name: impl Into<String>,
        schema_version: u32,
    ) -> Result<Self, BridgeMigrationError> {
        let canonical_key = canonical_key.into();
        let vendor = vendor.into();
        let product_name = product_name.into();
        if canonical_key.trim().is_empty()
            || vendor.trim().is_empty()
            || product_name.trim().is_empty()
        {
            return Err(BridgeMigrationError::EmptyPluginIdentity);
        }
        Ok(Self {
            canonical_key,
            vendor,
            product_name,
            schema_version,
            format_ids: BTreeMap::new(),
        })
    }

    pub fn bind_format_id(
        &mut self,
        format: PluginFormat,
        raw_id: impl Into<String>,
    ) -> Result<(), BridgeMigrationError> {
        let raw_id = raw_id.into();
        validate_format_identifier(format, &raw_id)?;
        let normalized = match format {
            PluginFormat::Vst3 => raw_id.to_ascii_uppercase(),
            PluginFormat::AudioUnit | PluginFormat::Clap => raw_id,
        };
        self.format_ids.insert(format, normalized);
        Ok(())
    }

    pub fn supports_format(&self, format: PluginFormat) -> bool {
        self.format_ids.contains_key(&format)
    }

    pub fn format_id(&self, format: PluginFormat) -> Option<&str> {
        self.format_ids.get(&format).map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    NormalizedFloat(f64),
    SteppedIndex(i64),
    Toggle(bool),
    TextValue(String),
}

impl ParameterValue {
    pub fn validate(&self, key: &str) -> Result<(), BridgeMigrationError> {
        match self {
            Self::NormalizedFloat(value) => {
                if !value.is_finite() {
                    return Err(BridgeMigrationError::InvalidParameterValue {
                        key: key.to_owned(),
                        reason: "浮点参数必须为有限数值".to_owned(),
                    });
                }
                if *value < 0.0 || *value > 1.0 {
                    return Err(BridgeMigrationError::InvalidParameterValue {
                        key: key.to_owned(),
                        reason: "归一化浮点参数必须在 0.0 到 1.0 范围内".to_owned(),
                    });
                }
                Ok(())
            }
            Self::SteppedIndex(_) | Self::Toggle(_) | Self::TextValue(_) => Ok(()),
        }
    }

    pub fn variant_code(&self) -> &'static str {
        match self {
            Self::NormalizedFloat(_) => "float",
            Self::SteppedIndex(_) => "step",
            Self::Toggle(_) => "toggle",
            Self::TextValue(_) => "text",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueCurve {
    Linear,
    Logarithmic,
    InvertedLinear,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterMappingRule {
    pub canonical_key: String,
    pub vst3_param_id: Option<u32>,
    pub au_param_address: Option<u64>,
    pub clap_param_id: Option<u32>,
    pub required: bool,
    pub curve: ValueCurve,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: ParameterValue,
}

impl ParameterMappingRule {
    pub fn validate(&self) -> Result<(), BridgeMigrationError> {
        if self.canonical_key.trim().is_empty() {
            return Err(BridgeMigrationError::InvalidParameterValue {
                key: String::new(),
                reason: "规范参数键不能为空".to_owned(),
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.max_value <= self.min_value
        {
            return Err(BridgeMigrationError::CurveRangeInvalid {
                key: self.canonical_key.clone(),
                reason: "最小值必须小于最大值且均为有限数".to_owned(),
            });
        }
        if matches!(self.curve, ValueCurve::Logarithmic) && self.min_value <= 0.0 {
            return Err(BridgeMigrationError::CurveRangeInvalid {
                key: self.canonical_key.clone(),
                reason: "对数映射曲线的最小值必须大于 0".to_owned(),
            });
        }
        self.default_value.validate(&self.canonical_key)?;
        Ok(())
    }

    pub fn supports_format(&self, format: PluginFormat) -> bool {
        match format {
            PluginFormat::Vst3 => self.vst3_param_id.is_some(),
            PluginFormat::AudioUnit => self.au_param_address.is_some(),
            PluginFormat::Clap => self.clap_param_id.is_some(),
        }
    }

    pub fn apply_curve_to_canonical(&self, value: &ParameterValue) -> (ParameterValue, bool) {
        match (self.curve, value) {
            (ValueCurve::Linear, other) => (other.clone(), false),
            (ValueCurve::InvertedLinear, ParameterValue::NormalizedFloat(v)) => (
                ParameterValue::NormalizedFloat((1.0 - v).clamp(0.0, 1.0)),
                false,
            ),
            (ValueCurve::Logarithmic, ParameterValue::NormalizedFloat(v)) => {
                let ratio = self.max_value / self.min_value;
                let linear = (self.min_value * ratio.powf(*v) - self.min_value)
                    / (self.max_value - self.min_value);
                (
                    ParameterValue::NormalizedFloat(linear.clamp(0.0, 1.0)),
                    true,
                )
            }
            (_, other) => (other.clone(), false),
        }
    }

    pub fn apply_curve_from_canonical(&self, value: &ParameterValue) -> (ParameterValue, bool) {
        match (self.curve, value) {
            (ValueCurve::Linear, other) => (other.clone(), false),
            (ValueCurve::InvertedLinear, ParameterValue::NormalizedFloat(v)) => (
                ParameterValue::NormalizedFloat((1.0 - v).clamp(0.0, 1.0)),
                false,
            ),
            (ValueCurve::Logarithmic, ParameterValue::NormalizedFloat(v)) => {
                let physical =
                    self.min_value + (self.max_value - self.min_value) * v.clamp(0.0, 1.0);
                let ratio = self.max_value / self.min_value;
                let norm = (physical / self.min_value).ln() / ratio.ln();
                (ParameterValue::NormalizedFloat(norm.clamp(0.0, 1.0)), true)
            }
            (_, other) => (other.clone(), false),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginStateSnapshot {
    pub format: PluginFormat,
    pub canonical_key: String,
    pub schema_version: u32,
    pub sample_rate: f64,
    pub parameters: BTreeMap<String, ParameterValue>,
    pub opaque_chunk: Vec<u8>,
    pub chunk_checksum: u64,
    pub metadata: BTreeMap<String, String>,
}

impl PluginStateSnapshot {
    pub fn new(
        format: PluginFormat,
        canonical_key: impl Into<String>,
        schema_version: u32,
        sample_rate: f64,
        parameters: BTreeMap<String, ParameterValue>,
        opaque_chunk: Vec<u8>,
        metadata: BTreeMap<String, String>,
    ) -> Result<Self, BridgeMigrationError> {
        let canonical_key = canonical_key.into();
        if canonical_key.trim().is_empty() {
            return Err(BridgeMigrationError::EmptyPluginIdentity);
        }
        if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(BridgeMigrationError::SampleRateInvalid {
                value_bits: sample_rate.to_bits(),
            });
        }
        for (key, value) in &parameters {
            value.validate(key)?;
        }
        let chunk_checksum = compute_fnv1a_64(&opaque_chunk);
        Ok(Self {
            format,
            canonical_key,
            schema_version,
            sample_rate,
            parameters,
            opaque_chunk,
            chunk_checksum,
            metadata,
        })
    }

    pub fn verify_checksum(&self) -> Result<(), BridgeMigrationError> {
        let actual = compute_fnv1a_64(&self.opaque_chunk);
        if actual != self.chunk_checksum {
            return Err(BridgeMigrationError::ChecksumMismatch {
                expected: self.chunk_checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn state_digest(&self) -> u64 {
        let mut buffer = Vec::new();
        buffer.push(self.format.tag_byte());
        buffer.extend_from_slice(self.canonical_key.as_bytes());
        buffer.extend_from_slice(&self.schema_version.to_le_bytes());
        buffer.extend_from_slice(&self.sample_rate.to_bits().to_le_bytes());
        for (key, value) in &self.parameters {
            buffer.extend_from_slice(key.as_bytes());
            buffer.push(b'=');
            buffer.extend_from_slice(value.variant_code().as_bytes());
            buffer.push(b':');
            match value {
                ParameterValue::NormalizedFloat(v) => {
                    buffer.extend_from_slice(&v.to_bits().to_le_bytes())
                }
                ParameterValue::SteppedIndex(v) => buffer.extend_from_slice(&v.to_le_bytes()),
                ParameterValue::Toggle(v) => buffer.push(u8::from(*v)),
                ParameterValue::TextValue(s) => buffer.extend_from_slice(s.as_bytes()),
            }
            buffer.push(b';');
        }
        buffer.extend_from_slice(&self.chunk_checksum.to_le_bytes());
        compute_fnv1a_64(&buffer)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntermediateBridgeState {
    pub canonical_key: String,
    pub source_format: PluginFormat,
    pub schema_version: u32,
    pub sample_rate: f64,
    pub parameters: BTreeMap<String, ParameterValue>,
    pub unmapped_keys: BTreeSet<String>,
    pub enveloped_chunk: Vec<u8>,
    pub raw_chunk_checksum: u64,
    pub metadata: BTreeMap<String, String>,
}

pub fn wrap_opaque_chunk(source: PluginFormat, raw: &[u8]) -> Vec<u8> {
    let checksum = compute_fnv1a_64(raw);
    let len = raw.len() as u32;
    let mut out = Vec::with_capacity(17 + raw.len());
    out.extend_from_slice(BRIDGE_ENVELOPE_MAGIC);
    out.push(source.tag_byte());
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(raw);
    out
}

pub fn unwrap_opaque_chunk(
    envelope: &[u8],
) -> Result<(PluginFormat, Vec<u8>), BridgeMigrationError> {
    if envelope.len() < 17 {
        return Err(BridgeMigrationError::EnvelopeCorrupted {
            reason: "信封长度不足 17 字节".to_owned(),
        });
    }
    if &envelope[0..4] != BRIDGE_ENVELOPE_MAGIC {
        return Err(BridgeMigrationError::EnvelopeCorrupted {
            reason: "信封魔数不匹配".to_owned(),
        });
    }
    let format = PluginFormat::from_tag_byte(envelope[4]).ok_or_else(|| {
        BridgeMigrationError::EnvelopeCorrupted {
            reason: "未知的源格式标签字节".to_owned(),
        }
    })?;
    let mut checksum_bytes = [0u8; 8];
    checksum_bytes.copy_from_slice(&envelope[5..13]);
    let expected_checksum = u64::from_le_bytes(checksum_bytes);
    let mut len_bytes = [0u8; 4];
    len_bytes.copy_from_slice(&envelope[13..17]);
    let payload_len = u32::from_le_bytes(len_bytes) as usize;
    let payload = &envelope[17..];
    if payload.len() != payload_len {
        return Err(BridgeMigrationError::EnvelopeCorrupted {
            reason: "信封声明长度与实际载荷不一致".to_owned(),
        });
    }
    let actual_checksum = compute_fnv1a_64(payload);
    if actual_checksum != expected_checksum {
        return Err(BridgeMigrationError::ChecksumMismatch {
            expected: expected_checksum,
            actual: actual_checksum,
        });
    }
    Ok((format, payload.to_vec()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationMode {
    StrictLossless,
    BestEffortParameterFallback,
    OpaqueWrapOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueChunkPolicy {
    PreserveRaw,
    RewrapWithEnvelope,
    DropIfUnmapped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeMigrationPolicy {
    pub mode: MigrationMode,
    pub opaque_policy: OpaqueChunkPolicy,
    pub max_chunk_bytes: usize,
    pub allow_schema_skew: bool,
    pub parameter_tolerance: f64,
    pub fallback_order: Vec<PluginFormat>,
}

impl Default for BridgeMigrationPolicy {
    fn default() -> Self {
        Self {
            mode: MigrationMode::BestEffortParameterFallback,
            opaque_policy: OpaqueChunkPolicy::RewrapWithEnvelope,
            max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
            allow_schema_skew: true,
            parameter_tolerance: DEFAULT_PARAMETER_TOLERANCE,
            fallback_order: vec![
                PluginFormat::Clap,
                PluginFormat::Vst3,
                PluginFormat::AudioUnit,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationWarningKind {
    UnmappedParameter,
    DefaultParameterInserted,
    OpaqueChunkDropped,
    SchemaSkewAccepted,
    LossyCurveConversion,
    OpaqueWrappedFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationWarning {
    pub kind: MigrationWarningKind,
    pub key: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationFidelity {
    Lossless,
    DegradedWithWarnings,
    OpaqueWrapped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub canonical_key: String,
    pub source_format: PluginFormat,
    pub target_format: PluginFormat,
    pub route: Vec<PluginFormat>,
    pub mapped_parameter_count: usize,
    pub unmapped_keys: BTreeSet<String>,
    pub preserve_opaque_chunk: bool,
    pub expected_fidelity: MigrationFidelity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub canonical_key: String,
    pub source_format: PluginFormat,
    pub target_format: PluginFormat,
    pub source_digest: u64,
    pub target_digest: u64,
    pub mapped_count: usize,
    pub skipped_count: usize,
    pub default_inserted_count: usize,
    pub opaque_chunk_preserved: bool,
    pub fidelity: MigrationFidelity,
    pub warnings: Vec<MigrationWarning>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationResult {
    pub snapshot: PluginStateSnapshot,
    pub report: MigrationReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundtripAudit {
    pub source_format: PluginFormat,
    pub pivot_format: PluginFormat,
    pub max_float_drift: f64,
    pub missing_keys: BTreeSet<String>,
    pub chunk_intact: bool,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMigrationSummary {
    pub total_count: usize,
    pub lossless_count: usize,
    pub degraded_count: usize,
    pub opaque_wrapped_count: usize,
    pub failed_count: usize,
    pub errors: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct BridgeSpecRegistry {
    identities: BTreeMap<String, CanonicalPluginIdentity>,
    parameter_rules: BTreeMap<String, Vec<ParameterMappingRule>>,
    allowed_pairs: BTreeSet<(PluginFormat, PluginFormat)>,
}

impl BridgeSpecRegistry {
    pub fn new() -> Self {
        let mut allowed_pairs = BTreeSet::new();
        for src in PluginFormat::all() {
            for dst in PluginFormat::all() {
                if src != dst {
                    allowed_pairs.insert((src, dst));
                }
            }
        }
        Self {
            identities: BTreeMap::new(),
            parameter_rules: BTreeMap::new(),
            allowed_pairs,
        }
    }

    pub fn set_pair_allowed(&mut self, source: PluginFormat, target: PluginFormat, allowed: bool) {
        if allowed {
            self.allowed_pairs.insert((source, target));
        } else {
            self.allowed_pairs.remove(&(source, target));
        }
    }

    pub fn register_identity(
        &mut self,
        identity: CanonicalPluginIdentity,
    ) -> Result<(), BridgeMigrationError> {
        if identity.canonical_key.trim().is_empty() {
            return Err(BridgeMigrationError::EmptyPluginIdentity);
        }
        self.identities
            .insert(identity.canonical_key.clone(), identity);
        Ok(())
    }

    pub fn identity(&self, canonical_key: &str) -> Option<&CanonicalPluginIdentity> {
        self.identities.get(canonical_key)
    }

    pub fn register_parameter_rules(
        &mut self,
        canonical_key: &str,
        rules: Vec<ParameterMappingRule>,
    ) -> Result<(), BridgeMigrationError> {
        if !self.identities.contains_key(canonical_key) {
            return Err(BridgeMigrationError::UnknownIdentity {
                canonical_key: canonical_key.to_owned(),
            });
        }
        let mut seen = BTreeSet::new();
        for rule in &rules {
            rule.validate()?;
            if !seen.insert(rule.canonical_key.clone()) {
                return Err(BridgeMigrationError::DuplicateMappingKey {
                    key: rule.canonical_key.clone(),
                });
            }
        }
        self.parameter_rules.insert(canonical_key.to_owned(), rules);
        Ok(())
    }

    pub fn resolve_fallback_target(
        &self,
        canonical_key: &str,
        exclude_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> Result<PluginFormat, BridgeMigrationError> {
        let identity = self.identities.get(canonical_key).ok_or_else(|| {
            BridgeMigrationError::UnknownIdentity {
                canonical_key: canonical_key.to_owned(),
            }
        })?;
        for candidate in &policy.fallback_order {
            if *candidate != exclude_format
                && identity.supports_format(*candidate)
                && self.allowed_pairs.contains(&(exclude_format, *candidate))
            {
                return Ok(*candidate);
            }
        }
        Err(BridgeMigrationError::EmptyFallbackCandidates)
    }

    pub fn plan_migration(
        &self,
        snapshot: &PluginStateSnapshot,
        target_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> Result<MigrationPlan, BridgeMigrationError> {
        snapshot.verify_checksum()?;
        if snapshot.opaque_chunk.len() > policy.max_chunk_bytes {
            return Err(BridgeMigrationError::ChunkSizeLimitExceeded {
                actual: snapshot.opaque_chunk.len(),
                limit: policy.max_chunk_bytes,
            });
        }
        let identity = self
            .identities
            .get(&snapshot.canonical_key)
            .ok_or_else(|| BridgeMigrationError::UnknownIdentity {
                canonical_key: snapshot.canonical_key.clone(),
            })?;
        if !identity.supports_format(snapshot.format) || !identity.supports_format(target_format) {
            return Err(BridgeMigrationError::UnsupportedMigrationPath {
                source: snapshot.format,
                target: target_format,
            });
        }
        if snapshot.format != target_format
            && !self
                .allowed_pairs
                .contains(&(snapshot.format, target_format))
        {
            return Err(BridgeMigrationError::UnsupportedMigrationPath {
                source: snapshot.format,
                target: target_format,
            });
        }
        if snapshot.schema_version != identity.schema_version && !policy.allow_schema_skew {
            return Err(BridgeMigrationError::SchemaVersionIncompatible {
                source_version: snapshot.schema_version,
                target_version: identity.schema_version,
            });
        }

        let rules = self
            .parameter_rules
            .get(&snapshot.canonical_key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut rule_map = BTreeMap::new();
        for rule in rules {
            rule_map.insert(rule.canonical_key.as_str(), rule);
        }

        let mut mapped_parameter_count = 0usize;
        let mut unmapped_keys = BTreeSet::new();
        for key in snapshot.parameters.keys() {
            match rule_map.get(key.as_str()) {
                Some(rule)
                    if rule.supports_format(snapshot.format)
                        && rule.supports_format(target_format) =>
                {
                    mapped_parameter_count += 1;
                }
                _ => {
                    unmapped_keys.insert(key.clone());
                }
            }
        }

        let preserve_opaque_chunk = match policy.opaque_policy {
            OpaqueChunkPolicy::PreserveRaw | OpaqueChunkPolicy::RewrapWithEnvelope => {
                !snapshot.opaque_chunk.is_empty()
            }
            OpaqueChunkPolicy::DropIfUnmapped => {
                unmapped_keys.is_empty() && !snapshot.opaque_chunk.is_empty()
            }
        };

        let expected_fidelity = if matches!(policy.mode, MigrationMode::OpaqueWrapOnly) {
            MigrationFidelity::OpaqueWrapped
        } else if unmapped_keys.is_empty() && snapshot.schema_version == identity.schema_version {
            MigrationFidelity::Lossless
        } else {
            MigrationFidelity::DegradedWithWarnings
        };

        let route = if snapshot.format == target_format {
            vec![snapshot.format]
        } else {
            vec![snapshot.format, target_format]
        };

        Ok(MigrationPlan {
            canonical_key: snapshot.canonical_key.clone(),
            source_format: snapshot.format,
            target_format,
            route,
            mapped_parameter_count,
            unmapped_keys,
            preserve_opaque_chunk,
            expected_fidelity,
        })
    }

    pub fn lift_to_intermediate(
        &self,
        snapshot: &PluginStateSnapshot,
        policy: &BridgeMigrationPolicy,
    ) -> Result<(IntermediateBridgeState, Vec<MigrationWarning>), BridgeMigrationError> {
        snapshot.verify_checksum()?;
        if snapshot.opaque_chunk.len() > policy.max_chunk_bytes {
            return Err(BridgeMigrationError::ChunkSizeLimitExceeded {
                actual: snapshot.opaque_chunk.len(),
                limit: policy.max_chunk_bytes,
            });
        }
        let identity = self
            .identities
            .get(&snapshot.canonical_key)
            .ok_or_else(|| BridgeMigrationError::UnknownIdentity {
                canonical_key: snapshot.canonical_key.clone(),
            })?;
        if !identity.supports_format(snapshot.format) {
            return Err(BridgeMigrationError::IdentityMismatch {
                expected: snapshot.canonical_key.clone(),
                actual: format!("{}:{}", snapshot.canonical_key, snapshot.format),
            });
        }

        let rules = self
            .parameter_rules
            .get(&snapshot.canonical_key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut rule_map = BTreeMap::new();
        for rule in rules {
            rule_map.insert(rule.canonical_key.as_str(), rule);
        }

        let mut parameters = BTreeMap::new();
        let mut unmapped_keys = BTreeSet::new();
        let mut warnings = Vec::new();

        if snapshot.schema_version != identity.schema_version {
            if !policy.allow_schema_skew {
                return Err(BridgeMigrationError::SchemaVersionIncompatible {
                    source_version: snapshot.schema_version,
                    target_version: identity.schema_version,
                });
            }
            warnings.push(MigrationWarning {
                kind: MigrationWarningKind::SchemaSkewAccepted,
                key: None,
                message: format!(
                    "已接受架构版本差异：快照版本 {}，注册版本 {}",
                    snapshot.schema_version, identity.schema_version
                ),
            });
        }

        for (key, value) in &snapshot.parameters {
            value.validate(key)?;
            match rule_map.get(key.as_str()) {
                Some(rule) if rule.supports_format(snapshot.format) => {
                    let (canonical_val, lossy) = rule.apply_curve_to_canonical(value);
                    canonical_val.validate(key)?;
                    if lossy {
                        warnings.push(MigrationWarning {
                            kind: MigrationWarningKind::LossyCurveConversion,
                            key: Some(key.clone()),
                            message: format!("参数 {key} 在提升至规范层时发生了曲线转换"),
                        });
                    }
                    parameters.insert(key.clone(), canonical_val);
                }
                _ => {
                    unmapped_keys.insert(key.clone());
                    warnings.push(MigrationWarning {
                        kind: MigrationWarningKind::UnmappedParameter,
                        key: Some(key.clone()),
                        message: format!("参数 {key} 在源格式 {} 中无映射规则", snapshot.format),
                    });
                }
            }
        }

        let enveloped_chunk = wrap_opaque_chunk(snapshot.format, &snapshot.opaque_chunk);
        Ok((
            IntermediateBridgeState {
                canonical_key: snapshot.canonical_key.clone(),
                source_format: snapshot.format,
                schema_version: snapshot.schema_version,
                sample_rate: snapshot.sample_rate,
                parameters,
                unmapped_keys,
                enveloped_chunk,
                raw_chunk_checksum: snapshot.chunk_checksum,
                metadata: snapshot.metadata.clone(),
            },
            warnings,
        ))
    }

    pub fn lower_from_intermediate(
        &self,
        intermediate: &IntermediateBridgeState,
        target_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> Result<
        (
            PluginStateSnapshot,
            Vec<MigrationWarning>,
            usize,
            usize,
            bool,
        ),
        BridgeMigrationError,
    > {
        let identity = self
            .identities
            .get(&intermediate.canonical_key)
            .ok_or_else(|| BridgeMigrationError::UnknownIdentity {
                canonical_key: intermediate.canonical_key.clone(),
            })?;
        if !identity.supports_format(target_format) {
            return Err(BridgeMigrationError::UnsupportedMigrationPath {
                source: intermediate.source_format,
                target: target_format,
            });
        }

        let rules = self
            .parameter_rules
            .get(&intermediate.canonical_key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut rule_map = BTreeMap::new();
        for rule in rules {
            rule_map.insert(rule.canonical_key.as_str(), rule);
        }

        let mut target_params = BTreeMap::new();
        let mut warnings = Vec::new();
        let mut skipped = intermediate.unmapped_keys.len();

        if matches!(policy.mode, MigrationMode::OpaqueWrapOnly) {
            let (_, raw_chunk) = unwrap_opaque_chunk(&intermediate.enveloped_chunk)?;
            if raw_chunk.is_empty() {
                return Err(BridgeMigrationError::OpaqueChunkRequired {
                    source: intermediate.source_format,
                    target: target_format,
                });
            }
            warnings.push(MigrationWarning {
                kind: MigrationWarningKind::OpaqueWrappedFallback,
                key: None,
                message: format!(
                    "已按纯不透明信封模式从 {} 包装至 {target_format}",
                    intermediate.source_format
                ),
            });
            let snapshot = PluginStateSnapshot::new(
                target_format,
                intermediate.canonical_key.clone(),
                intermediate.schema_version,
                intermediate.sample_rate,
                BTreeMap::new(),
                intermediate.enveloped_chunk.clone(),
                intermediate.metadata.clone(),
            )?;
            return Ok((
                snapshot,
                warnings,
                0,
                intermediate.parameters.len() + skipped,
                true,
            ));
        }

        for (key, value) in &intermediate.parameters {
            match rule_map.get(key.as_str()) {
                Some(rule) if rule.supports_format(target_format) => {
                    let (target_val, lossy) = rule.apply_curve_from_canonical(value);
                    target_val.validate(key)?;
                    if lossy {
                        warnings.push(MigrationWarning {
                            kind: MigrationWarningKind::LossyCurveConversion,
                            key: Some(key.clone()),
                            message: format!(
                                "参数 {key} 在下沉至 {target_format} 时发生了曲线转换"
                            ),
                        });
                    }
                    target_params.insert(key.clone(), target_val);
                }
                _ => {
                    skipped += 1;
                    warnings.push(MigrationWarning {
                        kind: MigrationWarningKind::UnmappedParameter,
                        key: Some(key.clone()),
                        message: format!("参数 {key} 在目标格式 {target_format} 中无映射规则"),
                    });
                }
            }
        }

        for rule in rules {
            if rule.required
                && rule.supports_format(target_format)
                && !target_params.contains_key(&rule.canonical_key)
            {
                if matches!(policy.mode, MigrationMode::StrictLossless) {
                    return Err(BridgeMigrationError::MissingRequiredParameter {
                        key: rule.canonical_key.clone(),
                    });
                }
                target_params.insert(rule.canonical_key.clone(), rule.default_value.clone());
                warnings.push(MigrationWarning {
                    kind: MigrationWarningKind::DefaultParameterInserted,
                    key: Some(rule.canonical_key.clone()),
                    message: format!(
                        "目标格式 {target_format} 缺少必需参数 {}，已填充默认值",
                        rule.canonical_key
                    ),
                });
            }
        }

        if matches!(policy.mode, MigrationMode::StrictLossless) && skipped > 0 {
            return Err(BridgeMigrationError::InvalidParameterValue {
                key: "parameters".to_owned(),
                reason: format!("严格无损模式不允许跳过 {skipped} 个未映射参数"),
            });
        }

        let (opaque_chunk, preserved) = match policy.opaque_policy {
            OpaqueChunkPolicy::PreserveRaw => {
                let (_, raw) = unwrap_opaque_chunk(&intermediate.enveloped_chunk)?;
                let has_data = !raw.is_empty();
                (raw, has_data)
            }
            OpaqueChunkPolicy::RewrapWithEnvelope => {
                let (_, raw) = unwrap_opaque_chunk(&intermediate.enveloped_chunk)?;
                if raw.is_empty() {
                    (Vec::new(), false)
                } else {
                    (intermediate.enveloped_chunk.clone(), true)
                }
            }
            OpaqueChunkPolicy::DropIfUnmapped => {
                if skipped > 0 {
                    warnings.push(MigrationWarning {
                        kind: MigrationWarningKind::OpaqueChunkDropped,
                        key: None,
                        message: "存在未映射参数，已按策略丢弃不透明状态块".to_owned(),
                    });
                    (Vec::new(), false)
                } else {
                    let (_, raw) = unwrap_opaque_chunk(&intermediate.enveloped_chunk)?;
                    let has_data = !raw.is_empty();
                    (raw, has_data)
                }
            }
        };

        let mapped_count = target_params.len();
        let snapshot = PluginStateSnapshot::new(
            target_format,
            intermediate.canonical_key.clone(),
            intermediate.schema_version,
            intermediate.sample_rate,
            target_params,
            opaque_chunk,
            intermediate.metadata.clone(),
        )?;
        Ok((snapshot, warnings, mapped_count, skipped, preserved))
    }

    pub fn migrate_state(
        &self,
        snapshot: &PluginStateSnapshot,
        target_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> Result<MigrationResult, BridgeMigrationError> {
        let _plan = self.plan_migration(snapshot, target_format, policy)?;
        let source_digest = snapshot.state_digest();
        let (intermediate, mut warnings) = self.lift_to_intermediate(snapshot, policy)?;
        let (target_snapshot, lower_warnings, mapped_count, skipped_count, opaque_chunk_preserved) =
            self.lower_from_intermediate(&intermediate, target_format, policy)?;
        let default_inserted_count = lower_warnings
            .iter()
            .filter(|w| w.kind == MigrationWarningKind::DefaultParameterInserted)
            .count();
        warnings.extend(lower_warnings);
        let target_digest = target_snapshot.state_digest();
        let fidelity = if matches!(policy.mode, MigrationMode::OpaqueWrapOnly) {
            MigrationFidelity::OpaqueWrapped
        } else if warnings.is_empty() && skipped_count == 0 {
            MigrationFidelity::Lossless
        } else {
            MigrationFidelity::DegradedWithWarnings
        };
        Ok(MigrationResult {
            snapshot: target_snapshot,
            report: MigrationReport {
                canonical_key: snapshot.canonical_key.clone(),
                source_format: snapshot.format,
                target_format,
                source_digest,
                target_digest,
                mapped_count,
                skipped_count,
                default_inserted_count,
                opaque_chunk_preserved,
                fidelity,
                warnings,
            },
        })
    }

    pub fn verify_roundtrip(
        &self,
        snapshot: &PluginStateSnapshot,
        pivot_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> Result<RoundtripAudit, BridgeMigrationError> {
        let forward = self.migrate_state(snapshot, pivot_format, policy)?;
        let backward = self.migrate_state(&forward.snapshot, snapshot.format, policy)?;
        let mut max_float_drift = 0.0f64;
        let mut missing_keys = BTreeSet::new();
        for (key, orig_val) in &snapshot.parameters {
            match backward.snapshot.parameters.get(key) {
                Some(rt_val) => match (orig_val, rt_val) {
                    (ParameterValue::NormalizedFloat(a), ParameterValue::NormalizedFloat(b)) => {
                        let drift = (a - b).abs();
                        if drift > max_float_drift {
                            max_float_drift = drift;
                        }
                    }
                    (a, b) => {
                        if a != b {
                            missing_keys.insert(key.clone());
                        }
                    }
                },
                None => {
                    missing_keys.insert(key.clone());
                }
            }
        }
        let chunk_intact = match policy.opaque_policy {
            OpaqueChunkPolicy::PreserveRaw => {
                backward.snapshot.opaque_chunk == snapshot.opaque_chunk
            }
            OpaqueChunkPolicy::RewrapWithEnvelope => {
                if snapshot.opaque_chunk.is_empty() {
                    backward.snapshot.opaque_chunk.is_empty()
                } else {
                    match unwrap_opaque_chunk(&backward.snapshot.opaque_chunk) {
                        Ok((_, raw)) => raw == snapshot.opaque_chunk,
                        Err(_) => false,
                    }
                }
            }
            OpaqueChunkPolicy::DropIfUnmapped => {
                if backward.report.skipped_count == 0 {
                    backward.snapshot.opaque_chunk == snapshot.opaque_chunk
                } else {
                    true
                }
            }
        };
        let passed = missing_keys.is_empty()
            && max_float_drift <= policy.parameter_tolerance
            && chunk_intact;
        Ok(RoundtripAudit {
            source_format: snapshot.format,
            pivot_format,
            max_float_drift,
            missing_keys,
            chunk_intact,
            passed,
        })
    }

    pub fn audit_batch(
        &self,
        snapshots: &[PluginStateSnapshot],
        target_format: PluginFormat,
        policy: &BridgeMigrationPolicy,
    ) -> BatchMigrationSummary {
        let mut lossless_count = 0usize;
        let mut degraded_count = 0usize;
        let mut opaque_wrapped_count = 0usize;
        let mut failed_count = 0usize;
        let mut errors = BTreeMap::new();
        for (idx, snapshot) in snapshots.iter().enumerate() {
            match self.migrate_state(snapshot, target_format, policy) {
                Ok(result) => match result.report.fidelity {
                    MigrationFidelity::Lossless => lossless_count += 1,
                    MigrationFidelity::DegradedWithWarnings => degraded_count += 1,
                    MigrationFidelity::OpaqueWrapped => opaque_wrapped_count += 1,
                },
                Err(err) => {
                    failed_count += 1;
                    errors.insert(format!("{idx}:{}", snapshot.canonical_key), err.to_string());
                }
            }
        }
        BatchMigrationSummary {
            total_count: snapshots.len(),
            lossless_count,
            degraded_count,
            opaque_wrapped_count,
            failed_count,
            errors,
        }
    }
}

#[cfg(test)]
mod tests;
