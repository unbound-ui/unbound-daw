use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const FORMAT_HEADER: &str = "AUV3DOCSTATE_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuV3DocumentStateError {
    EmptyField(&'static str),
    InvalidFourCc {
        field: &'static str,
        value: String,
    },
    InvalidSchemaVersion(String),
    InvalidFloatValue {
        field: String,
    },
    PayloadTooLarge {
        actual: usize,
        limit: usize,
    },
    CollectionTooLarge {
        field: &'static str,
        actual: usize,
        limit: usize,
    },
    DuplicateKey {
        scope: &'static str,
        key: String,
    },
    InvalidAssetPath {
        asset_id: String,
        path: String,
        reason: String,
    },
    AssetDigestMismatch {
        asset_id: String,
        expected: u64,
        actual: u64,
    },
    AssetSizeMismatch {
        asset_id: String,
        expected: u64,
        actual: u64,
    },
    MissingAsset {
        asset_id: String,
        path: String,
    },
    ExpiredBookmark {
        asset_id: String,
    },
    InvalidBookmark {
        asset_id: String,
    },
    DocumentDigestMismatch {
        expected: u64,
        actual: u64,
    },
    MigrationDowngrade {
        from: String,
        to: String,
    },
    MigrationEdgeInvalid {
        from: String,
        to: String,
    },
    MigrationPathMissing {
        from: String,
        to: String,
    },
    InvalidEncodedLine {
        line_no: usize,
        detail: String,
    },
    UnsupportedFormatHeader(String),
    EncodingError(String),
}

impl fmt::Display for AuV3DocumentStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段不能为空：{field}"),
            Self::InvalidFourCc { field, value } => {
                write!(f, "无效的四字符标识 {field}：{value}")
            }
            Self::InvalidSchemaVersion(raw) => write!(f, "无效的模式版本号：{raw}"),
            Self::InvalidFloatValue { field } => write!(f, "浮点数必须为有限值：{field}"),
            Self::PayloadTooLarge { actual, limit } => {
                write!(f, "状态负载超出上限：当前 {actual} 字节，上限 {limit} 字节")
            }
            Self::CollectionTooLarge {
                field,
                actual,
                limit,
            } => write!(
                f,
                "集合 {field} 元素数量超出上限：当前 {actual}，上限 {limit}"
            ),
            Self::DuplicateKey { scope, key } => write!(f, "存在重复键（{scope}）：{key}"),
            Self::InvalidAssetPath {
                asset_id,
                path,
                reason,
            } => write!(f, "外部资源路径非法（{asset_id} -> {path}）：{reason}"),
            Self::AssetDigestMismatch {
                asset_id,
                expected,
                actual,
            } => write!(
                f,
                "外部资源摘要不匹配（{asset_id}）：预期 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::AssetSizeMismatch {
                asset_id,
                expected,
                actual,
            } => write!(
                f,
                "外部资源字节长度不匹配（{asset_id}）：预期 {expected}，实际 {actual}"
            ),
            Self::MissingAsset { asset_id, path } => {
                write!(f, "外部资源缺失（{asset_id}）：{path}")
            }
            Self::ExpiredBookmark { asset_id } => {
                write!(f, "安全作用域书签已过期（{asset_id}）")
            }
            Self::InvalidBookmark { asset_id } => {
                write!(f, "安全作用域书签无效（{asset_id}）")
            }
            Self::DocumentDigestMismatch { expected, actual } => write!(
                f,
                "工程状态摘要校验失败：预期 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::MigrationDowngrade { from, to } => {
                write!(f, "不支持版本降级迁移：从 {from} 到 {to}")
            }
            Self::MigrationEdgeInvalid { from, to } => {
                write!(f, "非法迁移边：从 {from} 到 {to} 必须严格递增且不可重复")
            }
            Self::MigrationPathMissing { from, to } => {
                write!(f, "找不到可用版本迁移路径：从 {from} 到 {to}")
            }
            Self::InvalidEncodedLine { line_no, detail } => {
                write!(f, "编码文本第 {line_no} 行解析失败：{detail}")
            }
            Self::UnsupportedFormatHeader(header) => {
                write!(f, "不支持的状态文档头部标识：{header}")
            }
            Self::EncodingError(detail) => write!(f, "状态编码失败：{detail}"),
        }
    }
}

impl std::error::Error for AuV3DocumentStateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AuV3SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl AuV3SchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AuV3DocumentStateError> {
        let mut parts = raw.split('.');
        let major_s = parts
            .next()
            .ok_or_else(|| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        let minor_s = parts
            .next()
            .ok_or_else(|| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        let patch_s = parts
            .next()
            .ok_or_else(|| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        if parts.next().is_some() {
            return Err(AuV3DocumentStateError::InvalidSchemaVersion(
                raw.to_string(),
            ));
        }
        let major = major_s
            .parse::<u16>()
            .map_err(|_| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        let minor = minor_s
            .parse::<u16>()
            .map_err(|_| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        let patch = patch_s
            .parse::<u16>()
            .map_err(|_| AuV3DocumentStateError::InvalidSchemaVersion(raw.to_string()))?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_backward_compatible_with(self, older: Self) -> bool {
        self.major == older.major && self >= older
    }
}

impl fmt::Display for AuV3SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuV3ComponentType {
    Effect,
    MusicDevice,
    MusicEffect,
    MidiProcessor,
    Generator,
}

impl AuV3ComponentType {
    pub fn as_fourcc(self) -> &'static str {
        match self {
            Self::Effect => "aufx",
            Self::MusicDevice => "aumu",
            Self::MusicEffect => "aumf",
            Self::MidiProcessor => "aumi",
            Self::Generator => "augn",
        }
    }

    pub fn parse_fourcc(raw: &str) -> Result<Self, AuV3DocumentStateError> {
        match raw {
            "aufx" => Ok(Self::Effect),
            "aumu" => Ok(Self::MusicDevice),
            "aumf" => Ok(Self::MusicEffect),
            "aumi" => Ok(Self::MidiProcessor),
            "augn" => Ok(Self::Generator),
            _ => Err(AuV3DocumentStateError::InvalidFourCc {
                field: "component_type",
                value: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3ComponentIdentity {
    pub component_type: AuV3ComponentType,
    pub subtype: String,
    pub manufacturer: String,
    pub version_packed: u32,
}

impl AuV3ComponentIdentity {
    pub fn validate(&self) -> Result<(), AuV3DocumentStateError> {
        validate_fourcc("subtype", &self.subtype)?;
        validate_fourcc("manufacturer", &self.manufacturer)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV3DocumentPayloadKind {
    FullStateForDocument,
    FullStatePresetFallback,
    FactoryDefault,
}

impl AuV3DocumentPayloadKind {
    fn as_tag(self) -> &'static str {
        match self {
            Self::FullStateForDocument => "document",
            Self::FullStatePresetFallback => "preset_fallback",
            Self::FactoryDefault => "factory_default",
        }
    }

    fn parse_tag(raw: &str) -> Option<Self> {
        match raw {
            "document" => Some(Self::FullStateForDocument),
            "preset_fallback" => Some(Self::FullStatePresetFallback),
            "factory_default" => Some(Self::FactoryDefault),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV3SerializationScope {
    ProjectArchive,
    PortableBundle,
    SessionAutosave,
}

impl AuV3SerializationScope {
    fn as_tag(self) -> &'static str {
        match self {
            Self::ProjectArchive => "project_archive",
            Self::PortableBundle => "portable_bundle",
            Self::SessionAutosave => "session_autosave",
        }
    }

    fn parse_tag(raw: &str) -> Option<Self> {
        match raw {
            "project_archive" => Some(Self::ProjectArchive),
            "portable_bundle" => Some(Self::PortableBundle),
            "session_autosave" => Some(Self::SessionAutosave),
            _ => None,
        }
    }

    pub fn requires_embedded_assets(self) -> bool {
        matches!(self, Self::PortableBundle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuV3StateValue {
    Bool(bool),
    Int(i64),
    FloatBits(u64),
    Text(String),
    Bytes(Vec<u8>),
}

impl AuV3StateValue {
    pub fn from_f64(value: f64, field: &str) -> Result<Self, AuV3DocumentStateError> {
        if !value.is_finite() {
            return Err(AuV3DocumentStateError::InvalidFloatValue {
                field: field.to_string(),
            });
        }
        let normalized = if value == 0.0 { 0.0_f64 } else { value };
        Ok(Self::FloatBits(normalized.to_bits()))
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::Bool(_) => 1,
            Self::Int(_) => 8,
            Self::FloatBits(_) => 8,
            Self::Text(s) => s.len(),
            Self::Bytes(b) => b.len(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3ParameterSnapshot {
    pub address: u64,
    pub value_bits: u32,
    pub ramp_frames: u32,
    pub normalized: bool,
}

impl AuV3ParameterSnapshot {
    pub fn from_f32(
        address: u64,
        value: f32,
        ramp_frames: u32,
        normalized: bool,
    ) -> Result<Self, AuV3DocumentStateError> {
        if !value.is_finite() {
            return Err(AuV3DocumentStateError::InvalidFloatValue {
                field: format!("parameter[{address}]"),
            });
        }
        let clean = if value == 0.0 { 0.0_f32 } else { value };
        Ok(Self {
            address,
            value_bits: clean.to_bits(),
            ramp_frames,
            normalized,
        })
    }

    pub fn value_f32(&self) -> f32 {
        f32::from_bits(self.value_bits)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuV3ExternalAssetKind {
    AudioSample,
    ImpulseResponse,
    Wavetable,
    MidiMap,
    ScriptModule,
    UserAsset,
}

impl AuV3ExternalAssetKind {
    fn as_tag(self) -> &'static str {
        match self {
            Self::AudioSample => "audio_sample",
            Self::ImpulseResponse => "impulse_response",
            Self::Wavetable => "wavetable",
            Self::MidiMap => "midi_map",
            Self::ScriptModule => "script_module",
            Self::UserAsset => "user_asset",
        }
    }

    fn parse_tag(raw: &str) -> Option<Self> {
        match raw {
            "audio_sample" => Some(Self::AudioSample),
            "impulse_response" => Some(Self::ImpulseResponse),
            "wavetable" => Some(Self::Wavetable),
            "midi_map" => Some(Self::MidiMap),
            "script_module" => Some(Self::ScriptModule),
            "user_asset" => Some(Self::UserAsset),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuV3ExternalAssetPolicy {
    RelativeOnly,
    SecurityScopedBookmark,
    EmbeddedCopy,
    AllowMissingPlaceholder,
}

impl AuV3ExternalAssetPolicy {
    fn as_tag(self) -> &'static str {
        match self {
            Self::RelativeOnly => "relative_only",
            Self::SecurityScopedBookmark => "security_scoped_bookmark",
            Self::EmbeddedCopy => "embedded_copy",
            Self::AllowMissingPlaceholder => "allow_missing_placeholder",
        }
    }

    fn parse_tag(raw: &str) -> Option<Self> {
        match raw {
            "relative_only" => Some(Self::RelativeOnly),
            "security_scoped_bookmark" => Some(Self::SecurityScopedBookmark),
            "embedded_copy" => Some(Self::EmbeddedCopy),
            "allow_missing_placeholder" => Some(Self::AllowMissingPlaceholder),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3ExternalAssetRef {
    pub asset_id: String,
    pub kind: AuV3ExternalAssetKind,
    pub relative_path: String,
    pub byte_size: u64,
    pub fnv1a_64: u64,
    pub embedded_payload: Option<Vec<u8>>,
    pub bookmark_token: Option<String>,
    pub bookmark_epoch_sec: Option<u64>,
    pub policy: AuV3ExternalAssetPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3SerializationLimits {
    pub max_inline_payload_bytes: usize,
    pub max_parameters: usize,
    pub max_custom_keys: usize,
    pub max_assets: usize,
    pub max_embedded_asset_bytes: usize,
    pub bookmark_ttl_sec: u64,
}

impl Default for AuV3SerializationLimits {
    fn default() -> Self {
        Self {
            max_inline_payload_bytes: 16 * 1024 * 1024,
            max_parameters: 4096,
            max_custom_keys: 2048,
            max_assets: 512,
            max_embedded_asset_bytes: 8 * 1024 * 1024,
            bookmark_ttl_sec: 30 * 24 * 3600,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3DocumentState {
    pub schema_version: AuV3SchemaVersion,
    pub identity: AuV3ComponentIdentity,
    pub document_id: String,
    pub instance_id: String,
    pub payload_kind: AuV3DocumentPayloadKind,
    pub scope: AuV3SerializationScope,
    pub preset_name: Option<String>,
    pub parameters: BTreeMap<u64, AuV3ParameterSnapshot>,
    pub custom_keys: BTreeMap<String, AuV3StateValue>,
    pub assets: BTreeMap<String, AuV3ExternalAssetRef>,
    pub sandbox_epoch_sec: u64,
    pub content_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuV3AssetResolutionStatus {
    ResolvedRelative,
    ResolvedEmbedded,
    ResolvedBookmark,
    Relocated { new_relative_path: String },
    MissingPlaceholder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3AssetResolutionContext {
    pub available_relative: BTreeMap<String, (u64, u64)>,
    pub relocation_table: BTreeMap<String, String>,
    pub valid_bookmark_tokens: BTreeSet<String>,
    pub now_epoch_sec: u64,
    pub bookmark_ttl_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3AssetResolutionReport {
    pub statuses: BTreeMap<String, AuV3AssetResolutionStatus>,
    pub placeholder_count: usize,
    pub relocated_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3AssetManifestEntry {
    pub asset_id: String,
    pub kind: AuV3ExternalAssetKind,
    pub relative_path: String,
    pub byte_size: u64,
    pub fnv1a_64: u64,
    pub is_embedded: bool,
    pub requires_embedding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3MigrationStep {
    pub from_version: AuV3SchemaVersion,
    pub to_version: AuV3SchemaVersion,
    pub description: String,
    pub key_renames: BTreeMap<String, String>,
    pub default_values: BTreeMap<String, AuV3StateValue>,
    pub removed_keys: BTreeSet<String>,
    pub param_address_map: BTreeMap<u64, u64>,
}

#[derive(Debug, Clone, Default)]
pub struct AuV3MigrationRegistry {
    steps: BTreeMap<(AuV3SchemaVersion, AuV3SchemaVersion), AuV3MigrationStep>,
}

impl AuV3MigrationRegistry {
    pub fn new() -> Self {
        Self {
            steps: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, step: AuV3MigrationStep) -> Result<(), AuV3DocumentStateError> {
        if step.to_version <= step.from_version {
            return Err(AuV3DocumentStateError::MigrationEdgeInvalid {
                from: step.from_version.to_string(),
                to: step.to_version.to_string(),
            });
        }
        let edge = (step.from_version, step.to_version);
        if self.steps.contains_key(&edge) {
            return Err(AuV3DocumentStateError::MigrationEdgeInvalid {
                from: step.from_version.to_string(),
                to: step.to_version.to_string(),
            });
        }
        self.steps.insert(edge, step);
        Ok(())
    }

    pub fn find_path(
        &self,
        from: AuV3SchemaVersion,
        to: AuV3SchemaVersion,
    ) -> Result<Vec<AuV3MigrationStep>, AuV3DocumentStateError> {
        if to < from {
            return Err(AuV3DocumentStateError::MigrationDowngrade {
                from: from.to_string(),
                to: to.to_string(),
            });
        }
        if to == from {
            return Ok(Vec::new());
        }
        let mut queue = VecDeque::new();
        let mut prev: BTreeMap<AuV3SchemaVersion, AuV3SchemaVersion> = BTreeMap::new();
        let mut visited = BTreeSet::new();
        queue.push_back(from);
        visited.insert(from);
        while let Some(curr) = queue.pop_front() {
            for (src, dst) in self.steps.keys() {
                if *src == curr && *dst <= to && visited.insert(*dst) {
                    prev.insert(*dst, curr);
                    if *dst == to {
                        let mut chain = Vec::new();
                        let mut node = to;
                        while let Some(parent) = prev.get(&node) {
                            if let Some(step) = self.steps.get(&(*parent, node)) {
                                chain.push(step.clone());
                            }
                            node = *parent;
                        }
                        chain.reverse();
                        return Ok(chain);
                    }
                    queue.push_back(*dst);
                }
            }
        }
        Err(AuV3DocumentStateError::MigrationPathMissing {
            from: from.to_string(),
            to: to.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3MigrationReport {
    pub from_version: AuV3SchemaVersion,
    pub to_version: AuV3SchemaVersion,
    pub applied_steps: Vec<String>,
    pub renamed_keys: usize,
    pub inserted_defaults: usize,
    pub removed_keys: usize,
    pub remapped_parameters: usize,
}

fn validate_fourcc(field: &'static str, value: &str) -> Result<(), AuV3DocumentStateError> {
    let bytes = value.as_bytes();
    if bytes.len() != 4 || !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
        return Err(AuV3DocumentStateError::InvalidFourCc {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn normalize_relative_asset_path(
    asset_id: &str,
    raw_path: &str,
) -> Result<String, AuV3DocumentStateError> {
    if raw_path.is_empty() {
        return Err(AuV3DocumentStateError::InvalidAssetPath {
            asset_id: asset_id.to_string(),
            path: raw_path.to_string(),
            reason: "路径为空".to_string(),
        });
    }
    if raw_path.starts_with('/') || raw_path.starts_with('\\') {
        return Err(AuV3DocumentStateError::InvalidAssetPath {
            asset_id: asset_id.to_string(),
            path: raw_path.to_string(),
            reason: "不允许绝对路径".to_string(),
        });
    }
    if raw_path.contains('\\') || raw_path.contains(':') {
        return Err(AuV3DocumentStateError::InvalidAssetPath {
            asset_id: asset_id.to_string(),
            path: raw_path.to_string(),
            reason: "不允许反斜杠、盘符或协议前缀".to_string(),
        });
    }
    if raw_path.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(AuV3DocumentStateError::InvalidAssetPath {
            asset_id: asset_id.to_string(),
            path: raw_path.to_string(),
            reason: "包含非法控制字符".to_string(),
        });
    }
    let mut segments = Vec::new();
    for seg in raw_path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(AuV3DocumentStateError::InvalidAssetPath {
                asset_id: asset_id.to_string(),
                path: raw_path.to_string(),
                reason: "禁止上级目录越界跳转".to_string(),
            });
        }
        segments.push(seg);
    }
    if segments.is_empty() {
        return Err(AuV3DocumentStateError::InvalidAssetPath {
            asset_id: asset_id.to_string(),
            path: raw_path.to_string(),
            reason: "规范化后路径为空".to_string(),
        });
    }
    Ok(segments.join("/"))
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_feed(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_feed_str(hash: &mut u64, value: &str) {
    fnv_feed(hash, &(value.len() as u64).to_le_bytes());
    fnv_feed(hash, value.as_bytes());
}

pub fn compute_document_digest(state: &AuV3DocumentState) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_feed(&mut h, &state.schema_version.major.to_le_bytes());
    fnv_feed(&mut h, &state.schema_version.minor.to_le_bytes());
    fnv_feed(&mut h, &state.schema_version.patch.to_le_bytes());
    fnv_feed_str(&mut h, state.identity.component_type.as_fourcc());
    fnv_feed_str(&mut h, &state.identity.subtype);
    fnv_feed_str(&mut h, &state.identity.manufacturer);
    fnv_feed(&mut h, &state.identity.version_packed.to_le_bytes());
    fnv_feed_str(&mut h, &state.document_id);
    fnv_feed_str(&mut h, &state.instance_id);
    fnv_feed_str(&mut h, state.payload_kind.as_tag());
    fnv_feed_str(&mut h, state.scope.as_tag());
    match &state.preset_name {
        Some(name) => {
            fnv_feed(&mut h, &[1]);
            fnv_feed_str(&mut h, name);
        }
        None => fnv_feed(&mut h, &[0]),
    }
    fnv_feed(&mut h, &state.sandbox_epoch_sec.to_le_bytes());
    fnv_feed(&mut h, &(state.parameters.len() as u64).to_le_bytes());
    for (addr, param) in &state.parameters {
        fnv_feed(&mut h, &addr.to_le_bytes());
        fnv_feed(&mut h, &param.address.to_le_bytes());
        fnv_feed(&mut h, &param.value_bits.to_le_bytes());
        fnv_feed(&mut h, &param.ramp_frames.to_le_bytes());
        fnv_feed(&mut h, &[u8::from(param.normalized)]);
    }
    fnv_feed(&mut h, &(state.custom_keys.len() as u64).to_le_bytes());
    for (k, v) in &state.custom_keys {
        fnv_feed_str(&mut h, k);
        match v {
            AuV3StateValue::Bool(b) => {
                fnv_feed(&mut h, &[1, u8::from(*b)]);
            }
            AuV3StateValue::Int(i) => {
                fnv_feed(&mut h, &[2]);
                fnv_feed(&mut h, &i.to_le_bytes());
            }
            AuV3StateValue::FloatBits(bits) => {
                fnv_feed(&mut h, &[3]);
                fnv_feed(&mut h, &bits.to_le_bytes());
            }
            AuV3StateValue::Text(s) => {
                fnv_feed(&mut h, &[4]);
                fnv_feed_str(&mut h, s);
            }
            AuV3StateValue::Bytes(b) => {
                fnv_feed(&mut h, &[5]);
                fnv_feed(&mut h, &(b.len() as u64).to_le_bytes());
                fnv_feed(&mut h, b);
            }
        }
    }
    fnv_feed(&mut h, &(state.assets.len() as u64).to_le_bytes());
    for (id, asset) in &state.assets {
        fnv_feed_str(&mut h, id);
        fnv_feed_str(&mut h, &asset.asset_id);
        fnv_feed_str(&mut h, asset.kind.as_tag());
        fnv_feed_str(&mut h, &asset.relative_path);
        fnv_feed(&mut h, &asset.byte_size.to_le_bytes());
        fnv_feed(&mut h, &asset.fnv1a_64.to_le_bytes());
        fnv_feed_str(&mut h, asset.policy.as_tag());
        match &asset.embedded_payload {
            Some(bytes) => {
                fnv_feed(&mut h, &[1]);
                fnv_feed(&mut h, &(bytes.len() as u64).to_le_bytes());
                fnv_feed(&mut h, bytes);
            }
            None => fnv_feed(&mut h, &[0]),
        }
        match &asset.bookmark_token {
            Some(token) => {
                fnv_feed(&mut h, &[1]);
                fnv_feed_str(&mut h, token);
            }
            None => fnv_feed(&mut h, &[0]),
        }
        match asset.bookmark_epoch_sec {
            Some(epoch) => {
                fnv_feed(&mut h, &[1]);
                fnv_feed(&mut h, &epoch.to_le_bytes());
            }
            None => fnv_feed(&mut h, &[0]),
        }
    }
    h
}

pub fn seal_document_digest(state: &mut AuV3DocumentState) {
    state.content_digest = compute_document_digest(state);
}

pub fn verify_document_digest(state: &AuV3DocumentState) -> Result<(), AuV3DocumentStateError> {
    let actual = compute_document_digest(state);
    if state.content_digest != actual {
        return Err(AuV3DocumentStateError::DocumentDigestMismatch {
            expected: state.content_digest,
            actual,
        });
    }
    Ok(())
}

pub fn validate_document_state(
    state: &AuV3DocumentState,
    limits: &AuV3SerializationLimits,
) -> Result<(), AuV3DocumentStateError> {
    state.identity.validate()?;
    if state.document_id.trim().is_empty() {
        return Err(AuV3DocumentStateError::EmptyField("document_id"));
    }
    if state.instance_id.trim().is_empty() {
        return Err(AuV3DocumentStateError::EmptyField("instance_id"));
    }
    if state.parameters.len() > limits.max_parameters {
        return Err(AuV3DocumentStateError::CollectionTooLarge {
            field: "parameters",
            actual: state.parameters.len(),
            limit: limits.max_parameters,
        });
    }
    if state.custom_keys.len() > limits.max_custom_keys {
        return Err(AuV3DocumentStateError::CollectionTooLarge {
            field: "custom_keys",
            actual: state.custom_keys.len(),
            limit: limits.max_custom_keys,
        });
    }
    if state.assets.len() > limits.max_assets {
        return Err(AuV3DocumentStateError::CollectionTooLarge {
            field: "assets",
            actual: state.assets.len(),
            limit: limits.max_assets,
        });
    }

    let mut total_inline_bytes: usize = 0;
    for (addr, param) in &state.parameters {
        if *addr != param.address {
            return Err(AuV3DocumentStateError::DuplicateKey {
                scope: "parameter_address_mismatch",
                key: format!("{addr}!={}", param.address),
            });
        }
        if !param.value_f32().is_finite() {
            return Err(AuV3DocumentStateError::InvalidFloatValue {
                field: format!("parameter[{addr}]"),
            });
        }
        total_inline_bytes = total_inline_bytes.saturating_add(16);
    }

    for (key, value) in &state.custom_keys {
        if key.trim().is_empty() {
            return Err(AuV3DocumentStateError::EmptyField("custom_key"));
        }
        if let AuV3StateValue::FloatBits(bits) = value
            && !f64::from_bits(*bits).is_finite()
        {
            return Err(AuV3DocumentStateError::InvalidFloatValue {
                field: format!("custom_key[{key}]"),
            });
        }
        total_inline_bytes = total_inline_bytes
            .saturating_add(key.len())
            .saturating_add(value.encoded_len());
    }

    for (key, asset) in &state.assets {
        if key != &asset.asset_id || asset.asset_id.trim().is_empty() {
            return Err(AuV3DocumentStateError::EmptyField("asset_id"));
        }
        let normalized = normalize_relative_asset_path(&asset.asset_id, &asset.relative_path)?;
        if normalized != asset.relative_path {
            return Err(AuV3DocumentStateError::InvalidAssetPath {
                asset_id: asset.asset_id.clone(),
                path: asset.relative_path.clone(),
                reason: "路径未规范化".to_string(),
            });
        }
        if let Some(payload) = &asset.embedded_payload {
            if payload.len() > limits.max_embedded_asset_bytes {
                return Err(AuV3DocumentStateError::PayloadTooLarge {
                    actual: payload.len(),
                    limit: limits.max_embedded_asset_bytes,
                });
            }
            if payload.len() as u64 != asset.byte_size {
                return Err(AuV3DocumentStateError::AssetSizeMismatch {
                    asset_id: asset.asset_id.clone(),
                    expected: asset.byte_size,
                    actual: payload.len() as u64,
                });
            }
            let digest = fnv1a_64(payload);
            if digest != asset.fnv1a_64 {
                return Err(AuV3DocumentStateError::AssetDigestMismatch {
                    asset_id: asset.asset_id.clone(),
                    expected: asset.fnv1a_64,
                    actual: digest,
                });
            }
            total_inline_bytes = total_inline_bytes.saturating_add(payload.len());
        }
        if asset.policy == AuV3ExternalAssetPolicy::SecurityScopedBookmark {
            match (&asset.bookmark_token, asset.bookmark_epoch_sec) {
                (Some(tok), Some(epoch)) if !tok.trim().is_empty() => {
                    if state.sandbox_epoch_sec.saturating_sub(epoch) > limits.bookmark_ttl_sec {
                        return Err(AuV3DocumentStateError::ExpiredBookmark {
                            asset_id: asset.asset_id.clone(),
                        });
                    }
                }
                _ => {
                    return Err(AuV3DocumentStateError::InvalidBookmark {
                        asset_id: asset.asset_id.clone(),
                    });
                }
            }
        }
    }

    if total_inline_bytes > limits.max_inline_payload_bytes {
        return Err(AuV3DocumentStateError::PayloadTooLarge {
            actual: total_inline_bytes,
            limit: limits.max_inline_payload_bytes,
        });
    }
    Ok(())
}

pub fn migrate_document_state(
    input: &AuV3DocumentState,
    target_version: AuV3SchemaVersion,
    registry: &AuV3MigrationRegistry,
) -> Result<(AuV3DocumentState, AuV3MigrationReport), AuV3DocumentStateError> {
    let steps = registry.find_path(input.schema_version, target_version)?;
    let mut state = input.clone();
    let mut report = AuV3MigrationReport {
        from_version: input.schema_version,
        to_version: target_version,
        applied_steps: Vec::new(),
        renamed_keys: 0,
        inserted_defaults: 0,
        removed_keys: 0,
        remapped_parameters: 0,
    };

    for step in steps {
        for (old_k, new_k) in &step.key_renames {
            if let Some(val) = state.custom_keys.remove(old_k) {
                state.custom_keys.insert(new_k.clone(), val);
                report.renamed_keys += 1;
            }
        }
        for deprecated in &step.removed_keys {
            if state.custom_keys.remove(deprecated).is_some() {
                report.removed_keys += 1;
            }
        }
        for (def_k, def_v) in &step.default_values {
            if !state.custom_keys.contains_key(def_k) {
                state.custom_keys.insert(def_k.clone(), def_v.clone());
                report.inserted_defaults += 1;
            }
        }
        if !step.param_address_map.is_empty() {
            let mut next_params = BTreeMap::new();
            for (addr, mut snap) in state.parameters {
                let target_addr = match step.param_address_map.get(&addr) {
                    Some(mapped) => {
                        report.remapped_parameters += 1;
                        *mapped
                    }
                    None => addr,
                };
                snap.address = target_addr;
                next_params.insert(target_addr, snap);
            }
            state.parameters = next_params;
        }
        state.schema_version = step.to_version;
        report.applied_steps.push(format!(
            "{}->{}:{}",
            step.from_version, step.to_version, step.description
        ));
    }

    seal_document_digest(&mut state);
    Ok((state, report))
}

pub fn resolve_document_assets(
    state: &AuV3DocumentState,
    ctx: &AuV3AssetResolutionContext,
) -> Result<AuV3AssetResolutionReport, AuV3DocumentStateError> {
    let mut statuses = BTreeMap::new();
    let mut placeholder_count = 0usize;
    let mut relocated_count = 0usize;

    for (id, asset) in &state.assets {
        let normalized = normalize_relative_asset_path(id, &asset.relative_path)?;
        if let Some(payload) = &asset.embedded_payload {
            let actual_size = payload.len() as u64;
            if actual_size != asset.byte_size {
                return Err(AuV3DocumentStateError::AssetSizeMismatch {
                    asset_id: id.clone(),
                    expected: asset.byte_size,
                    actual: actual_size,
                });
            }
            let actual_digest = fnv1a_64(payload);
            if actual_digest != asset.fnv1a_64 {
                return Err(AuV3DocumentStateError::AssetDigestMismatch {
                    asset_id: id.clone(),
                    expected: asset.fnv1a_64,
                    actual: actual_digest,
                });
            }
            statuses.insert(id.clone(), AuV3AssetResolutionStatus::ResolvedEmbedded);
            continue;
        }

        if let Some((size, digest)) = ctx.available_relative.get(&normalized) {
            if *size != asset.byte_size {
                return Err(AuV3DocumentStateError::AssetSizeMismatch {
                    asset_id: id.clone(),
                    expected: asset.byte_size,
                    actual: *size,
                });
            }
            if *digest != asset.fnv1a_64 {
                return Err(AuV3DocumentStateError::AssetDigestMismatch {
                    asset_id: id.clone(),
                    expected: asset.fnv1a_64,
                    actual: *digest,
                });
            }
            statuses.insert(id.clone(), AuV3AssetResolutionStatus::ResolvedRelative);
            continue;
        }

        if let Some(new_path_raw) = ctx.relocation_table.get(&normalized) {
            let new_path = normalize_relative_asset_path(id, new_path_raw)?;
            if let Some((size, digest)) = ctx.available_relative.get(&new_path) {
                if *size != asset.byte_size {
                    return Err(AuV3DocumentStateError::AssetSizeMismatch {
                        asset_id: id.clone(),
                        expected: asset.byte_size,
                        actual: *size,
                    });
                }
                if *digest != asset.fnv1a_64 {
                    return Err(AuV3DocumentStateError::AssetDigestMismatch {
                        asset_id: id.clone(),
                        expected: asset.fnv1a_64,
                        actual: *digest,
                    });
                }
                relocated_count += 1;
                statuses.insert(
                    id.clone(),
                    AuV3AssetResolutionStatus::Relocated {
                        new_relative_path: new_path,
                    },
                );
                continue;
            }
        }

        if asset.policy == AuV3ExternalAssetPolicy::SecurityScopedBookmark
            && let (Some(tok), Some(epoch)) = (&asset.bookmark_token, asset.bookmark_epoch_sec)
            && ctx.valid_bookmark_tokens.contains(tok)
        {
            if ctx.now_epoch_sec.saturating_sub(epoch) > ctx.bookmark_ttl_sec {
                return Err(AuV3DocumentStateError::ExpiredBookmark {
                    asset_id: id.clone(),
                });
            }
            statuses.insert(id.clone(), AuV3AssetResolutionStatus::ResolvedBookmark);
            continue;
        }

        if asset.policy == AuV3ExternalAssetPolicy::AllowMissingPlaceholder {
            placeholder_count += 1;
            statuses.insert(id.clone(), AuV3AssetResolutionStatus::MissingPlaceholder);
            continue;
        }

        return Err(AuV3DocumentStateError::MissingAsset {
            asset_id: id.clone(),
            path: normalized,
        });
    }

    Ok(AuV3AssetResolutionReport {
        statuses,
        placeholder_count,
        relocated_count,
    })
}

pub fn build_portable_asset_manifest(state: &AuV3DocumentState) -> Vec<AuV3AssetManifestEntry> {
    let mut entries = Vec::with_capacity(state.assets.len());
    let needs_embed = state.scope.requires_embedded_assets();
    for asset in state.assets.values() {
        let is_embedded = asset.embedded_payload.is_some();
        entries.push(AuV3AssetManifestEntry {
            asset_id: asset.asset_id.clone(),
            kind: asset.kind,
            relative_path: asset.relative_path.clone(),
            byte_size: asset.byte_size,
            fnv1a_64: asset.fnv1a_64,
            is_embedded,
            requires_embedding: needs_embed && !is_embedded,
        });
    }
    entries
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    let digits = b"0123456789abcdef";
    for b in bytes {
        out.push(char::from(digits[(b >> 4) as usize]));
        out.push(char::from(digits[(b & 0x0f) as usize]));
    }
    out
}

fn hex_decode(raw: &str, line_no: usize) -> Result<Vec<u8>, AuV3DocumentStateError> {
    if !raw.len().is_multiple_of(2) {
        return Err(AuV3DocumentStateError::InvalidEncodedLine {
            line_no,
            detail: "十六进制长度必须为偶数".to_string(),
        });
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_nibble(bytes[i], line_no)?;
        let lo = hex_nibble(bytes[i + 1], line_no)?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn hex_nibble(b: u8, line_no: usize) -> Result<u8, AuV3DocumentStateError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(10 + b - b'a'),
        b'A'..=b'F' => Ok(10 + b - b'A'),
        _ => Err(AuV3DocumentStateError::InvalidEncodedLine {
            line_no,
            detail: "包含非法十六进制字符".to_string(),
        }),
    }
}

fn escape_text(raw: &str) -> String {
    hex_encode(raw.as_bytes())
}

fn unescape_text(raw: &str, line_no: usize) -> Result<String, AuV3DocumentStateError> {
    let bytes = hex_decode(raw, line_no)?;
    String::from_utf8(bytes).map_err(|_| AuV3DocumentStateError::InvalidEncodedLine {
        line_no,
        detail: "UTF-8 解码失败".to_string(),
    })
}

pub fn encode_canonical_text(
    state: &AuV3DocumentState,
    limits: &AuV3SerializationLimits,
) -> Result<String, AuV3DocumentStateError> {
    validate_document_state(state, limits)?;
    verify_document_digest(state)?;
    let mut lines = Vec::new();
    lines.push(FORMAT_HEADER.to_string());
    lines.push(format!("schema={}", state.schema_version));
    lines.push(format!(
        "identity={}|{}|{}|{}",
        state.identity.component_type.as_fourcc(),
        escape_text(&state.identity.subtype),
        escape_text(&state.identity.manufacturer),
        state.identity.version_packed
    ));
    lines.push(format!("doc_id={}", escape_text(&state.document_id)));
    lines.push(format!("inst_id={}", escape_text(&state.instance_id)));
    lines.push(format!("kind={}", state.payload_kind.as_tag()));
    lines.push(format!("scope={}", state.scope.as_tag()));
    lines.push(format!(
        "preset={}",
        state
            .preset_name
            .as_deref()
            .map(escape_text)
            .unwrap_or_else(|| "-".to_string())
    ));
    lines.push(format!("epoch={}", state.sandbox_epoch_sec));
    lines.push(format!("digest={:016x}", state.content_digest));
    for param in state.parameters.values() {
        lines.push(format!(
            "param={}|{:08x}|{}|{}",
            param.address,
            param.value_bits,
            param.ramp_frames,
            u8::from(param.normalized)
        ));
    }
    for (k, v) in &state.custom_keys {
        let encoded_val = match v {
            AuV3StateValue::Bool(b) => format!("b|{}", u8::from(*b)),
            AuV3StateValue::Int(i) => format!("i|{i}"),
            AuV3StateValue::FloatBits(bits) => format!("f|{bits:016x}"),
            AuV3StateValue::Text(s) => format!("s|{}", escape_text(s)),
            AuV3StateValue::Bytes(bytes) => format!("x|{}", hex_encode(bytes)),
        };
        lines.push(format!("kv={}|{}", escape_text(k), encoded_val));
    }
    for asset in state.assets.values() {
        let payload_s = asset
            .embedded_payload
            .as_ref()
            .map(|b| hex_encode(b))
            .unwrap_or_else(|| "-".to_string());
        let tok_s = asset
            .bookmark_token
            .as_deref()
            .map(escape_text)
            .unwrap_or_else(|| "-".to_string());
        let epoch_s = asset
            .bookmark_epoch_sec
            .map(|e| e.to_string())
            .unwrap_or_else(|| "-".to_string());
        lines.push(format!(
            "asset={}|{}|{}|{}|{:016x}|{}|{}|{}|{}",
            escape_text(&asset.asset_id),
            asset.kind.as_tag(),
            escape_text(&asset.relative_path),
            asset.byte_size,
            asset.fnv1a_64,
            asset.policy.as_tag(),
            payload_s,
            tok_s,
            epoch_s
        ));
    }
    Ok(lines.join("\n"))
}

pub fn decode_canonical_text(
    raw: &str,
    limits: &AuV3SerializationLimits,
) -> Result<AuV3DocumentState, AuV3DocumentStateError> {
    let mut iter = raw.lines().enumerate();
    let (_, header) = iter
        .next()
        .ok_or_else(|| AuV3DocumentStateError::UnsupportedFormatHeader(String::new()))?;
    if header != FORMAT_HEADER {
        return Err(AuV3DocumentStateError::UnsupportedFormatHeader(
            header.to_string(),
        ));
    }

    let mut schema_version = None;
    let mut identity = None;
    let mut document_id = None;
    let mut instance_id = None;
    let mut payload_kind = None;
    let mut scope = None;
    let mut preset_name = None;
    let mut sandbox_epoch_sec = None;
    let mut content_digest = None;
    let mut parameters = BTreeMap::new();
    let mut custom_keys = BTreeMap::new();
    let mut assets = BTreeMap::new();

    for (idx, line) in iter {
        let line_no = idx + 1;
        if line.is_empty() {
            continue;
        }
        let (tag, body) =
            line.split_once('=')
                .ok_or_else(|| AuV3DocumentStateError::InvalidEncodedLine {
                    line_no,
                    detail: "缺少键值分隔符".to_string(),
                })?;
        match tag {
            "schema" => {
                schema_version = Some(AuV3SchemaVersion::parse(body)?);
            }
            "identity" => {
                let parts: Vec<&str> = body.split('|').collect();
                if parts.len() != 4 {
                    return Err(AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "identity 字段段数不正确".to_string(),
                    });
                }
                let component_type = AuV3ComponentType::parse_fourcc(parts[0])?;
                let subtype = unescape_text(parts[1], line_no)?;
                let manufacturer = unescape_text(parts[2], line_no)?;
                let version_packed = parts[3].parse::<u32>().map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "version_packed 解析失败".to_string(),
                    }
                })?;
                identity = Some(AuV3ComponentIdentity {
                    component_type,
                    subtype,
                    manufacturer,
                    version_packed,
                });
            }
            "doc_id" => document_id = Some(unescape_text(body, line_no)?),
            "inst_id" => instance_id = Some(unescape_text(body, line_no)?),
            "kind" => {
                payload_kind = Some(AuV3DocumentPayloadKind::parse_tag(body).ok_or_else(|| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "未知负载类型".to_string(),
                    }
                })?);
            }
            "scope" => {
                scope = Some(AuV3SerializationScope::parse_tag(body).ok_or_else(|| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "未知序列化作用域".to_string(),
                    }
                })?);
            }
            "preset" => {
                preset_name = if body == "-" {
                    None
                } else {
                    Some(unescape_text(body, line_no)?)
                };
            }
            "epoch" => {
                sandbox_epoch_sec = Some(body.parse::<u64>().map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "sandbox_epoch_sec 解析失败".to_string(),
                    }
                })?);
            }
            "digest" => {
                content_digest = Some(u64::from_str_radix(body, 16).map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "digest 十六进制解析失败".to_string(),
                    }
                })?);
            }
            "param" => {
                let parts: Vec<&str> = body.split('|').collect();
                if parts.len() != 4 {
                    return Err(AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "param 字段段数不正确".to_string(),
                    });
                }
                let address = parts[0].parse::<u64>().map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "参数地址解析失败".to_string(),
                    }
                })?;
                if parameters.contains_key(&address) {
                    return Err(AuV3DocumentStateError::DuplicateKey {
                        scope: "parameters",
                        key: address.to_string(),
                    });
                }
                let value_bits = u32::from_str_radix(parts[1], 16).map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "参数位模式解析失败".to_string(),
                    }
                })?;
                let ramp_frames = parts[2].parse::<u32>().map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "ramp_frames 解析失败".to_string(),
                    }
                })?;
                let normalized = match parts[3] {
                    "0" => false,
                    "1" => true,
                    _ => {
                        return Err(AuV3DocumentStateError::InvalidEncodedLine {
                            line_no,
                            detail: "normalized 必须为 0 或 1".to_string(),
                        });
                    }
                };
                parameters.insert(
                    address,
                    AuV3ParameterSnapshot {
                        address,
                        value_bits,
                        ramp_frames,
                        normalized,
                    },
                );
            }
            "kv" => {
                let parts: Vec<&str> = body.split('|').collect();
                if parts.len() != 3 {
                    return Err(AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "kv 字段段数不正确".to_string(),
                    });
                }
                let key = unescape_text(parts[0], line_no)?;
                if custom_keys.contains_key(&key) {
                    return Err(AuV3DocumentStateError::DuplicateKey {
                        scope: "custom_keys",
                        key,
                    });
                }
                let val = match parts[1] {
                    "b" => match parts[2] {
                        "0" => AuV3StateValue::Bool(false),
                        "1" => AuV3StateValue::Bool(true),
                        _ => {
                            return Err(AuV3DocumentStateError::InvalidEncodedLine {
                                line_no,
                                detail: "布尔值必须为 0 或 1".to_string(),
                            });
                        }
                    },
                    "i" => {
                        let parsed = parts[2].parse::<i64>().map_err(|_| {
                            AuV3DocumentStateError::InvalidEncodedLine {
                                line_no,
                                detail: "整数解析失败".to_string(),
                            }
                        })?;
                        AuV3StateValue::Int(parsed)
                    }
                    "f" => {
                        let bits = u64::from_str_radix(parts[2], 16).map_err(|_| {
                            AuV3DocumentStateError::InvalidEncodedLine {
                                line_no,
                                detail: "浮点位模式解析失败".to_string(),
                            }
                        })?;
                        AuV3StateValue::FloatBits(bits)
                    }
                    "s" => AuV3StateValue::Text(unescape_text(parts[2], line_no)?),
                    "x" => AuV3StateValue::Bytes(hex_decode(parts[2], line_no)?),
                    _ => {
                        return Err(AuV3DocumentStateError::InvalidEncodedLine {
                            line_no,
                            detail: "未知自定义值类型".to_string(),
                        });
                    }
                };
                custom_keys.insert(key, val);
            }
            "asset" => {
                let parts: Vec<&str> = body.split('|').collect();
                if parts.len() != 9 {
                    return Err(AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "asset 字段段数不正确".to_string(),
                    });
                }
                let asset_id = unescape_text(parts[0], line_no)?;
                if assets.contains_key(&asset_id) {
                    return Err(AuV3DocumentStateError::DuplicateKey {
                        scope: "assets",
                        key: asset_id,
                    });
                }
                let kind = AuV3ExternalAssetKind::parse_tag(parts[1]).ok_or_else(|| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "未知外部资源类型".to_string(),
                    }
                })?;
                let relative_path = unescape_text(parts[2], line_no)?;
                let byte_size = parts[3].parse::<u64>().map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "资源字节长度解析失败".to_string(),
                    }
                })?;
                let fnv1a_64 = u64::from_str_radix(parts[4], 16).map_err(|_| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "资源摘要解析失败".to_string(),
                    }
                })?;
                let policy = AuV3ExternalAssetPolicy::parse_tag(parts[5]).ok_or_else(|| {
                    AuV3DocumentStateError::InvalidEncodedLine {
                        line_no,
                        detail: "未知外部资源策略".to_string(),
                    }
                })?;
                let embedded_payload = if parts[6] == "-" {
                    None
                } else {
                    Some(hex_decode(parts[6], line_no)?)
                };
                let bookmark_token = if parts[7] == "-" {
                    None
                } else {
                    Some(unescape_text(parts[7], line_no)?)
                };
                let bookmark_epoch_sec = if parts[8] == "-" {
                    None
                } else {
                    Some(parts[8].parse::<u64>().map_err(|_| {
                        AuV3DocumentStateError::InvalidEncodedLine {
                            line_no,
                            detail: "书签时间戳解析失败".to_string(),
                        }
                    })?)
                };
                assets.insert(
                    asset_id.clone(),
                    AuV3ExternalAssetRef {
                        asset_id,
                        kind,
                        relative_path,
                        byte_size,
                        fnv1a_64,
                        embedded_payload,
                        bookmark_token,
                        bookmark_epoch_sec,
                        policy,
                    },
                );
            }
            _ => {
                return Err(AuV3DocumentStateError::InvalidEncodedLine {
                    line_no,
                    detail: format!("未知记录标签：{tag}"),
                });
            }
        }
    }

    let state = AuV3DocumentState {
        schema_version: schema_version
            .ok_or_else(|| AuV3DocumentStateError::EmptyField("schema"))?,
        identity: identity.ok_or_else(|| AuV3DocumentStateError::EmptyField("identity"))?,
        document_id: document_id.ok_or_else(|| AuV3DocumentStateError::EmptyField("doc_id"))?,
        instance_id: instance_id.ok_or_else(|| AuV3DocumentStateError::EmptyField("inst_id"))?,
        payload_kind: payload_kind.ok_or_else(|| AuV3DocumentStateError::EmptyField("kind"))?,
        scope: scope.ok_or_else(|| AuV3DocumentStateError::EmptyField("scope"))?,
        preset_name,
        parameters,
        custom_keys,
        assets,
        sandbox_epoch_sec: sandbox_epoch_sec
            .ok_or_else(|| AuV3DocumentStateError::EmptyField("epoch"))?,
        content_digest: content_digest
            .ok_or_else(|| AuV3DocumentStateError::EmptyField("digest"))?,
    };
    validate_document_state(&state, limits)?;
    verify_document_digest(&state)?;
    Ok(state)
}

#[cfg(test)]
mod tests;
