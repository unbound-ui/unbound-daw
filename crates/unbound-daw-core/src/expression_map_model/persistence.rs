use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::id::TrackId;
use crate::model::Project;

use super::error::ExpressionMapError;
use super::presets::build_builtin_presets;
use super::types::{ExpressionMapPreset, TrackExpressionMapBinding};

pub const EXPRESSION_MAPS_STUDIO_EXTENSION_KEY: &str = "expression_maps_studio_v1";
pub const EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionMapsStudioState {
    pub schema_version: u32,
    pub global_lookahead_enabled: bool,
    pub presets: BTreeMap<String, ExpressionMapPreset>,
    pub track_bindings: BTreeMap<TrackId, TrackExpressionMapBinding>,
    pub checksum_fnv1a: u64,
}

#[derive(Serialize)]
struct CanonicalStateChecksumPayload<'a> {
    schema_version: u32,
    global_lookahead_enabled: bool,
    presets: &'a BTreeMap<String, ExpressionMapPreset>,
    track_bindings: &'a BTreeMap<TrackId, TrackExpressionMapBinding>,
    checksum_fnv1a: u64,
}

#[derive(Deserialize)]
struct LegacyV0State {
    #[serde(default)]
    schema_version: u32,
    #[serde(default = "default_true")]
    global_lookahead_enabled: bool,
    #[serde(default)]
    presets: BTreeMap<String, ExpressionMapPreset>,
    #[serde(default)]
    track_bindings: BTreeMap<TrackId, TrackExpressionMapBinding>,
}

const fn default_true() -> bool {
    true
}

impl Default for ExpressionMapsStudioState {
    fn default() -> Self {
        Self::default_with_builtin_presets()
    }
}

impl ExpressionMapsStudioState {
    pub fn default_with_builtin_presets() -> Self {
        let mut state = Self {
            schema_version: EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION,
            global_lookahead_enabled: true,
            presets: build_builtin_presets(),
            track_bindings: BTreeMap::new(),
            checksum_fnv1a: 0,
        };
        if let Ok(checksum) = state.compute_checksum() {
            state.checksum_fnv1a = checksum;
        }
        state
    }

    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        if self.schema_version != EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION {
            return Err(ExpressionMapError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        for (key, preset) in &self.presets {
            if key != &preset.preset_id {
                return Err(ExpressionMapError::PresetKeyMismatch {
                    key: key.clone(),
                    field: preset.preset_id.clone(),
                });
            }
            preset.validate()?;
        }
        for (&track_id, binding) in &self.track_bindings {
            binding.validate_against(track_id.get(), &self.presets)?;
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> Result<u64, ExpressionMapError> {
        let payload = CanonicalStateChecksumPayload {
            schema_version: self.schema_version,
            global_lookahead_enabled: self.global_lookahead_enabled,
            presets: &self.presets,
            track_bindings: &self.track_bindings,
            checksum_fnv1a: 0,
        };
        let bytes = serde_json::to_vec(&payload).map_err(|err| {
            ExpressionMapError::SerializationFailed {
                reason: err.to_string(),
            }
        })?;
        Ok(fnv1a_64(&bytes))
    }

    pub fn refresh_checksum(&mut self) -> Result<u64, ExpressionMapError> {
        self.validate()?;
        let checksum = self.compute_checksum()?;
        self.checksum_fnv1a = checksum;
        Ok(checksum)
    }

    pub fn with_computed_checksum(&self) -> Result<Self, ExpressionMapError> {
        let mut cloned = self.clone();
        cloned.refresh_checksum()?;
        Ok(cloned)
    }
}

pub fn encode_expression_maps_json(
    state: &ExpressionMapsStudioState,
) -> Result<String, ExpressionMapError> {
    state.validate()?;
    let actual = state.compute_checksum()?;
    if state.checksum_fnv1a != 0 && state.checksum_fnv1a != actual {
        return Err(ExpressionMapError::ChecksumMismatch {
            expected: state.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = state.clone();
    sealed.checksum_fnv1a = actual;
    serde_json::to_string(&sealed).map_err(|err| ExpressionMapError::SerializationFailed {
        reason: err.to_string(),
    })
}

fn decode_value_with_recovery(
    raw: serde_json::Value,
) -> Result<ExpressionMapsStudioState, ExpressionMapError> {
    let obj = raw
        .as_object()
        .ok_or_else(|| ExpressionMapError::SerializationFailed {
            reason: "expression maps studio payload must be a JSON object".to_string(),
        })?;
    let detected_version = match obj.get("schema_version") {
        Some(value) => {
            let parsed = value
                .as_u64()
                .ok_or_else(|| ExpressionMapError::SerializationFailed {
                    reason: "schema_version must be an unsigned integer".to_string(),
                })?;
            u32::try_from(parsed)
                .map_err(|_| ExpressionMapError::UnsupportedSchemaVersion { version: u32::MAX })?
        }
        None => {
            if obj.contains_key("presets") || obj.contains_key("track_bindings") {
                0
            } else {
                return Err(ExpressionMapError::SerializationFailed {
                    reason: "missing schema_version and legacy fields".to_string(),
                });
            }
        }
    };

    if detected_version == 0 {
        let legacy: LegacyV0State =
            serde_json::from_value(raw).map_err(|err| ExpressionMapError::SerializationFailed {
                reason: err.to_string(),
            })?;
        let _ = legacy.schema_version;
        let mut presets = legacy.presets;
        if presets.is_empty() {
            presets = build_builtin_presets();
        }
        let mut upgraded = ExpressionMapsStudioState {
            schema_version: EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION,
            global_lookahead_enabled: legacy.global_lookahead_enabled,
            presets,
            track_bindings: legacy.track_bindings,
            checksum_fnv1a: 0,
        };
        upgraded.refresh_checksum()?;
        return Ok(upgraded);
    }

    if detected_version != EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION {
        return Err(ExpressionMapError::UnsupportedSchemaVersion {
            version: detected_version,
        });
    }

    let state: ExpressionMapsStudioState =
        serde_json::from_value(raw).map_err(|err| ExpressionMapError::SerializationFailed {
            reason: err.to_string(),
        })?;
    state.validate()?;
    let actual = state.compute_checksum()?;
    if state.checksum_fnv1a != actual {
        return Err(ExpressionMapError::ChecksumMismatch {
            expected: state.checksum_fnv1a,
            actual,
        });
    }
    Ok(state)
}

pub fn decode_expression_maps_json(
    json: &str,
) -> Result<ExpressionMapsStudioState, ExpressionMapError> {
    let raw: serde_json::Value =
        serde_json::from_str(json).map_err(|err| ExpressionMapError::SerializationFailed {
            reason: err.to_string(),
        })?;
    decode_value_with_recovery(raw)
}

pub fn load_expression_maps_from_project(
    project: &Project,
) -> Result<Option<ExpressionMapsStudioState>, ExpressionMapError> {
    let Some(raw) = project
        .extra_fields
        .get(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY)
    else {
        return Ok(None);
    };
    decode_value_with_recovery(raw.clone()).map(Some)
}

pub fn load_or_default_expression_maps_from_project(
    project: &Project,
) -> Result<ExpressionMapsStudioState, ExpressionMapError> {
    match load_expression_maps_from_project(project)? {
        Some(state) => Ok(state),
        None => Ok(ExpressionMapsStudioState::default_with_builtin_presets()),
    }
}

pub fn save_expression_maps_to_project(
    project: &mut Project,
    state: &ExpressionMapsStudioState,
) -> Result<(), ExpressionMapError> {
    state.validate()?;
    let actual = state.compute_checksum()?;
    if state.checksum_fnv1a != 0 && state.checksum_fnv1a != actual {
        return Err(ExpressionMapError::ChecksumMismatch {
            expected: state.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = state.clone();
    sealed.checksum_fnv1a = actual;
    let value =
        serde_json::to_value(&sealed).map_err(|err| ExpressionMapError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY.to_string(), value);
    Ok(())
}
