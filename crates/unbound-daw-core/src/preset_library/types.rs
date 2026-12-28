use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::patch::{NonEmptyString, ParamKey, PatchGraph};
use crate::sampler_mastering::{
    MacroBankSpec, MasteringChainSpec, SamplerMasteringError, SamplerMatrixSpec,
};

pub const PRESET_SCHEMA_VERSION_V1: u32 = 1;
pub const MAX_PRESET_ID_LEN: usize = 128;
pub const MAX_PRESET_TAG_LEN: usize = 64;
pub const MAX_PRESET_CATEGORY_LEN: usize = 128;
pub const MAX_PRESET_TAGS_PER_ITEM: usize = 32;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PresetLibraryError {
    #[error("unsupported preset schema_version {found}; expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error(
        "preset schema_version mismatch: envelope has {envelope_version}, metadata has {metadata_version}"
    )]
    SchemaVersionMismatch {
        envelope_version: u32,
        metadata_version: u32,
    },
    #[error("missing required schema_version field in preset payload")]
    MissingSchemaVersion,
    #[error("invalid preset id '{raw}'")]
    InvalidPresetId { raw: String },
    #[error("invalid preset tag '{raw}'")]
    InvalidPresetTag { raw: String },
    #[error("too many preset tags: {count} exceeds maximum {max}")]
    TooManyTags { count: usize, max: usize },
    #[error("invalid preset category path '{raw}'")]
    InvalidCategoryPath { raw: String },
    #[error("preset name must not be empty")]
    EmptyPresetName,
    #[error("preset author must not be empty")]
    EmptyAuthor,
    #[error("preset source must not be empty")]
    EmptySource,
    #[error("preset metadata kind {metadata_kind:?} does not match payload kind {payload_kind:?}")]
    KindPayloadMismatch {
        metadata_kind: PresetKind,
        payload_kind: PresetKind,
    },
    #[error("preset '{id}' has empty payload: {reason}")]
    EmptyPayload { id: String, reason: &'static str },
    #[error("preset '{id}' contains non-finite float in '{field}': {value}")]
    NonFiniteFloat {
        id: String,
        field: String,
        value: f64,
    },
    #[error("preset '{id}' has invalid synth patch: {reason}")]
    InvalidSynthPatch { id: String, reason: String },
    #[error("preset '{id}' has invalid sampler matrix: {source}")]
    InvalidSamplerMatrix {
        id: String,
        #[source]
        source: SamplerMasteringError,
    },
    #[error("preset '{id}' has invalid mastering chain: {source}")]
    InvalidMasteringChain {
        id: String,
        #[source]
        source: SamplerMasteringError,
    },
    #[error("preset '{id}' has invalid macro bank: {source}")]
    InvalidMacroBank {
        id: String,
        #[source]
        source: SamplerMasteringError,
    },
    #[error("preset id '{id}' already exists and overwrite was not authorized")]
    DuplicatePresetId { id: PresetId },
    #[error("duplicate preset id '{id}' found within import batch")]
    DuplicateIdInBatch { id: PresetId },
    #[error("builtin preset '{id}' is read-only and cannot be modified or removed")]
    ReadonlyBuiltinPreset { id: PresetId },
    #[error("preset '{id}' was not found")]
    PresetNotFound { id: PresetId },
    #[error("preset bundle must contain at least one preset")]
    EmptyBatch,
    #[error("failed to allocate renamed preset id for '{id}'")]
    RenameAllocationExhausted { id: PresetId },
    #[error("preset JSON error: {message}")]
    Json { message: String },
}

impl From<serde_json::Error> for PresetLibraryError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json {
            message: value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct PresetId(String);

impl PresetId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PresetLibraryError> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty()
            || trimmed.len() > MAX_PRESET_ID_LEN
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':' | b'/'))
        {
            return Err(PresetLibraryError::InvalidPresetId {
                raw: raw.as_ref().to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for PresetId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct PresetTag(String);

impl PresetTag {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PresetLibraryError> {
        let normalized = raw.as_ref().trim().to_ascii_lowercase();
        if normalized.is_empty()
            || normalized.len() > MAX_PRESET_TAG_LEN
            || !normalized
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        {
            return Err(PresetLibraryError::InvalidPresetTag {
                raw: raw.as_ref().to_string(),
            });
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PresetTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for PresetTag {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct PresetCategory(String);

impl PresetCategory {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PresetLibraryError> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() || trimmed.len() > MAX_PRESET_CATEGORY_LEN {
            return Err(PresetLibraryError::InvalidCategoryPath {
                raw: raw.as_ref().to_string(),
            });
        }
        let mut normalized_segments = Vec::new();
        for segment in trimmed.split('/') {
            let seg = segment.trim();
            if seg.is_empty()
                || !seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b' '))
            {
                return Err(PresetLibraryError::InvalidCategoryPath {
                    raw: raw.as_ref().to_string(),
                });
            }
            normalized_segments.push(seg.to_ascii_lowercase());
        }
        Ok(Self(normalized_segments.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn matches_prefix(&self, prefix: &str) -> bool {
        let normalized_prefix = prefix.trim().trim_matches('/').to_ascii_lowercase();
        if normalized_prefix.is_empty() {
            return true;
        }
        self.0 == normalized_prefix
            || self
                .0
                .strip_prefix(&normalized_prefix)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl fmt::Display for PresetCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for PresetCategory {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetKind {
    SynthPatch,
    DrumSamplerKit,
    MasteringChain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetMetadata {
    pub id: PresetId,
    pub name: NonEmptyString,
    pub kind: PresetKind,
    pub category: PresetCategory,
    #[serde(default)]
    pub tags: BTreeSet<PresetTag>,
    pub author: NonEmptyString,
    pub source: NonEmptyString,
    pub schema_version: u32,
    #[serde(default)]
    pub builtin_readonly: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynthPatchPresetPayload {
    pub patch: PatchGraph,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_bank: Option<MacroBankSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub default_params: BTreeMap<ParamKey, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumSamplerPresetPayload {
    pub matrix: SamplerMatrixSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_bank: Option<MacroBankSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringChainPresetPayload {
    pub chain: MasteringChainSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_bank: Option<MacroBankSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "payload_kind", content = "data", rename_all = "snake_case")]
pub enum PresetPayload {
    SynthPatch(Box<SynthPatchPresetPayload>),
    DrumSamplerKit(Box<DrumSamplerPresetPayload>),
    MasteringChain(Box<MasteringChainPresetPayload>),
}

impl PresetPayload {
    pub const fn kind(&self) -> PresetKind {
        match self {
            Self::SynthPatch(_) => PresetKind::SynthPatch,
            Self::DrumSamplerKit(_) => PresetKind::DrumSamplerKit,
            Self::MasteringChain(_) => PresetKind::MasteringChain,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetEnvelopeV1 {
    pub schema_version: u32,
    pub metadata: PresetMetadata,
    pub payload: PresetPayload,
}

impl PresetEnvelopeV1 {
    pub fn new(metadata: PresetMetadata, payload: PresetPayload) -> Self {
        Self {
            schema_version: PRESET_SCHEMA_VERSION_V1,
            metadata,
            payload,
        }
    }

    pub fn summary(&self) -> PresetSummary {
        PresetSummary {
            id: self.metadata.id.clone(),
            name: self.metadata.name.clone(),
            kind: self.metadata.kind,
            category: self.metadata.category.clone(),
            tags: self.metadata.tags.clone(),
            author: self.metadata.author.clone(),
            source: self.metadata.source.clone(),
            builtin_readonly: self.metadata.builtin_readonly,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetBundleV1 {
    pub schema_version: u32,
    pub presets: Vec<PresetEnvelopeV1>,
}

impl PresetBundleV1 {
    pub fn new(presets: Vec<PresetEnvelopeV1>) -> Self {
        Self {
            schema_version: PRESET_SCHEMA_VERSION_V1,
            presets,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetSummary {
    pub id: PresetId,
    pub name: NonEmptyString,
    pub kind: PresetKind,
    pub category: PresetCategory,
    pub tags: BTreeSet<PresetTag>,
    pub author: NonEmptyString,
    pub source: NonEmptyString,
    pub builtin_readonly: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagMatchMode {
    #[default]
    All,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetSortOrder {
    #[default]
    NameAscIdAsc,
    IdAsc,
    CategoryAscNameAsc,
    KindAscCategoryAscNameAsc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PresetKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_prefix: Option<String>,
    #[serde(default)]
    pub tags: BTreeSet<PresetTag>,
    #[serde(default)]
    pub tag_match: TagMatchMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
    #[serde(default = "default_true")]
    pub include_builtin: bool,
    #[serde(default = "default_true")]
    pub include_user: bool,
    #[serde(default)]
    pub sort_order: PresetSortOrder,
}

const fn default_true() -> bool {
    true
}

impl Default for PresetQuery {
    fn default() -> Self {
        Self {
            kind: None,
            category_prefix: None,
            tags: BTreeSet::new(),
            tag_match: TagMatchMode::All,
            keyword: None,
            include_builtin: true,
            include_user: true,
            sort_order: PresetSortOrder::NameAscIdAsc,
        }
    }
}

impl PresetQuery {
    pub fn with_kind(mut self, kind: PresetKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn with_category_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.category_prefix = Some(prefix.into());
        self
    }

    pub fn with_tags<I, S>(mut self, tags: I) -> Result<Self, PresetLibraryError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for tag in tags {
            self.tags.insert(PresetTag::new(tag)?);
        }
        Ok(self)
    }

    pub fn with_tag_match(mut self, mode: TagMatchMode) -> Self {
        self.tag_match = mode;
        self
    }

    pub fn with_keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    pub fn with_sort_order(mut self, order: PresetSortOrder) -> Self {
        self.sort_order = order;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportConflictPolicy {
    #[default]
    Reject,
    Overwrite,
    RenameCopy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ImportAction {
    Inserted,
    Overwritten,
    Renamed {
        original_id: PresetId,
        assigned_id: PresetId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedPresetRecord {
    pub original_id: PresetId,
    pub final_id: PresetId,
    pub action: ImportAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BatchImportOutcome {
    pub records: Vec<ImportedPresetRecord>,
}
