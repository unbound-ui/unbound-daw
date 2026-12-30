use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const PLUGIN_MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const PLUGIN_MANIFEST_EXTRA_KEY: &str = "plugin_manifest_sdk_v1";
pub const MAX_MANIFEST_PARAMS: usize = 256;
pub const MAX_MANIFEST_NAME_BYTES: usize = 96;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PluginCapability {
    AudioStereoInOut,
    AudioSidechainIn,
    MidiEventIn,
    MidiEventOut,
    TempoSyncRead,
    DeterministicPresetState,
    OfflineRenderOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginAbiVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamValueUnit {
    Normalized,
    Decibels,
    Hertz,
    Milliseconds,
    Percent,
    Semitones,
    Boolean,
    SteppedIndex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginParamDescriptor {
    pub param_id: u32,
    pub stable_key: String,
    pub display_name_zh: String,
    pub unit: ParamValueUnit,
    pub default_norm: f32,
    pub min_physical: f32,
    pub max_physical: f32,
    pub steps: u16,
    pub automatable: bool,
    pub bypass_sensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub schema_version: u32,
    pub plugin_id: String,
    pub display_name_zh: String,
    pub vendor: String,
    pub abi_version: PluginAbiVersion,
    pub capabilities: BTreeSet<PluginCapability>,
    pub params: Vec<PluginParamDescriptor>,
    pub max_block_samples: u32,
    pub reported_latency_samples: u32,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginManifestRegistry {
    pub schema_version: u32,
    pub entries: BTreeMap<String, PluginManifest>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ManifestSdkError {
    #[error("schema 版本不兼容: {found}")]
    UnsupportedSchema { found: u32 },
    #[error("插件标识非法: {plugin_id}")]
    InvalidPluginId { plugin_id: String },
    #[error("参数数量超限: {count} > {limit}")]
    TooManyParams { count: usize, limit: usize },
    #[error("参数标识重复: {param_id}")]
    DuplicateParamId { param_id: u32 },
    #[error("参数归一化默认值越界: {param_id}")]
    InvalidDefaultNorm { param_id: u32 },
    #[error("参数物理范围非法: {param_id}")]
    InvalidPhysicalRange { param_id: u32 },
    #[error("文本长度超限: {field}")]
    FieldTooLong { field: &'static str },
    #[error("缺少必要音频或 MIDI 能力")]
    MissingIoCapability,
    #[error("JSON 编解码失败: {message}")]
    CodecError { message: String },
}

fn is_valid_plugin_id(plugin_id: &str) -> bool {
    if plugin_id.is_empty() || plugin_id.len() > MAX_MANIFEST_NAME_BYTES {
        return false;
    }
    if plugin_id.starts_with('.') || plugin_id.ends_with('.') || plugin_id.contains("..") {
        return false;
    }
    plugin_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn has_io_capability(capabilities: &BTreeSet<PluginCapability>) -> bool {
    capabilities.contains(&PluginCapability::AudioStereoInOut)
        || capabilities.contains(&PluginCapability::AudioSidechainIn)
        || capabilities.contains(&PluginCapability::MidiEventIn)
        || capabilities.contains(&PluginCapability::MidiEventOut)
}

fn check_max_len(value: &str, field: &'static str) -> Result<(), ManifestSdkError> {
    if value.len() > MAX_MANIFEST_NAME_BYTES {
        return Err(ManifestSdkError::FieldTooLong { field });
    }
    Ok(())
}

pub fn validate_manifest(manifest: &PluginManifest) -> Result<(), ManifestSdkError> {
    if manifest.schema_version != PLUGIN_MANIFEST_SCHEMA_VERSION {
        return Err(ManifestSdkError::UnsupportedSchema {
            found: manifest.schema_version,
        });
    }
    if !is_valid_plugin_id(&manifest.plugin_id) {
        return Err(ManifestSdkError::InvalidPluginId {
            plugin_id: manifest.plugin_id.clone(),
        });
    }
    check_max_len(&manifest.display_name_zh, "display_name_zh")?;
    check_max_len(&manifest.vendor, "vendor")?;
    if !has_io_capability(&manifest.capabilities) {
        return Err(ManifestSdkError::MissingIoCapability);
    }
    if manifest.params.len() > MAX_MANIFEST_PARAMS {
        return Err(ManifestSdkError::TooManyParams {
            count: manifest.params.len(),
            limit: MAX_MANIFEST_PARAMS,
        });
    }

    let mut seen_param_ids = BTreeSet::new();
    for param in &manifest.params {
        if !seen_param_ids.insert(param.param_id) {
            return Err(ManifestSdkError::DuplicateParamId {
                param_id: param.param_id,
            });
        }
        check_max_len(&param.stable_key, "param.stable_key")?;
        check_max_len(&param.display_name_zh, "param.display_name_zh")?;
        if !param.default_norm.is_finite() || !(0.0..=1.0).contains(&param.default_norm) {
            return Err(ManifestSdkError::InvalidDefaultNorm {
                param_id: param.param_id,
            });
        }
        if !param.min_physical.is_finite()
            || !param.max_physical.is_finite()
            || param.min_physical > param.max_physical
        {
            return Err(ManifestSdkError::InvalidPhysicalRange {
                param_id: param.param_id,
            });
        }
    }

    for tag in &manifest.tags {
        check_max_len(tag, "tags")?;
    }
    for (key, value) in &manifest.metadata {
        check_max_len(key, "metadata.key")?;
        check_max_len(value, "metadata.value")?;
    }

    Ok(())
}

struct Fnv1aHasher {
    state: u64,
}

impl Fnv1aHasher {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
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

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn write_f32(&mut self, value: f32) {
        let bits = if value == 0.0 {
            0.0f32.to_bits()
        } else {
            value.to_bits()
        };
        self.write_u32(bits);
    }

    fn write_str(&mut self, value: &str) {
        self.write_usize(value.len());
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

fn capability_tag(cap: PluginCapability) -> u8 {
    match cap {
        PluginCapability::AudioStereoInOut => 1,
        PluginCapability::AudioSidechainIn => 2,
        PluginCapability::MidiEventIn => 3,
        PluginCapability::MidiEventOut => 4,
        PluginCapability::TempoSyncRead => 5,
        PluginCapability::DeterministicPresetState => 6,
        PluginCapability::OfflineRenderOnly => 7,
    }
}

fn unit_tag(unit: ParamValueUnit) -> u8 {
    match unit {
        ParamValueUnit::Normalized => 1,
        ParamValueUnit::Decibels => 2,
        ParamValueUnit::Hertz => 3,
        ParamValueUnit::Milliseconds => 4,
        ParamValueUnit::Percent => 5,
        ParamValueUnit::Semitones => 6,
        ParamValueUnit::Boolean => 7,
        ParamValueUnit::SteppedIndex => 8,
    }
}

pub fn compute_manifest_fingerprint(manifest: &PluginManifest) -> Result<u64, ManifestSdkError> {
    validate_manifest(manifest)?;

    let mut hasher = Fnv1aHasher::new();
    hasher.write_u32(manifest.schema_version);
    hasher.write_str(&manifest.plugin_id);
    hasher.write_str(&manifest.display_name_zh);
    hasher.write_str(&manifest.vendor);
    hasher.write_u16(manifest.abi_version.major);
    hasher.write_u16(manifest.abi_version.minor);
    hasher.write_u16(manifest.abi_version.patch);

    hasher.write_usize(manifest.capabilities.len());
    for &cap in &manifest.capabilities {
        hasher.write_u8(capability_tag(cap));
    }

    hasher.write_usize(manifest.params.len());
    for param in &manifest.params {
        hasher.write_u32(param.param_id);
        hasher.write_str(&param.stable_key);
        hasher.write_str(&param.display_name_zh);
        hasher.write_u8(unit_tag(param.unit));
        hasher.write_f32(param.default_norm);
        hasher.write_f32(param.min_physical);
        hasher.write_f32(param.max_physical);
        hasher.write_u16(param.steps);
        hasher.write_bool(param.automatable);
        hasher.write_bool(param.bypass_sensitive);
    }

    hasher.write_u32(manifest.max_block_samples);
    hasher.write_u32(manifest.reported_latency_samples);

    hasher.write_usize(manifest.tags.len());
    for tag in &manifest.tags {
        hasher.write_str(tag);
    }

    hasher.write_usize(manifest.metadata.len());
    for (key, value) in &manifest.metadata {
        hasher.write_str(key);
        hasher.write_str(value);
    }

    Ok(hasher.finish())
}

pub fn check_abi_compatible(host: PluginAbiVersion, plugin: PluginAbiVersion) -> bool {
    host.major == plugin.major && plugin.minor <= host.minor
}

fn validate_registry(registry: &PluginManifestRegistry) -> Result<(), ManifestSdkError> {
    if registry.schema_version != PLUGIN_MANIFEST_SCHEMA_VERSION {
        return Err(ManifestSdkError::UnsupportedSchema {
            found: registry.schema_version,
        });
    }
    for (key, manifest) in &registry.entries {
        if key != &manifest.plugin_id {
            return Err(ManifestSdkError::InvalidPluginId {
                plugin_id: key.clone(),
            });
        }
        validate_manifest(manifest)?;
    }
    Ok(())
}

pub fn encode_manifest_registry_json(
    registry: &PluginManifestRegistry,
) -> Result<String, ManifestSdkError> {
    validate_registry(registry)?;
    serde_json::to_string_pretty(registry).map_err(|err| ManifestSdkError::CodecError {
        message: err.to_string(),
    })
}

pub fn decode_manifest_registry_json(
    raw: &str,
) -> Result<PluginManifestRegistry, ManifestSdkError> {
    let registry: PluginManifestRegistry =
        serde_json::from_str(raw).map_err(|err| ManifestSdkError::CodecError {
            message: err.to_string(),
        })?;
    validate_registry(&registry)?;
    Ok(registry)
}

#[cfg(test)]
mod tests;
