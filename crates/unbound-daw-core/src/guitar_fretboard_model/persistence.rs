use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::bundle::sha256_hex;
use crate::model::Project;

use super::chord_library::GuitarChordVoicing;
use super::tuning::StringTuningProfile;
use super::{GUITAR_TAB_STUDIO_EXTRA_KEY, GUITAR_TAB_STUDIO_SCHEMA_VERSION, GuitarModelError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuitarTabStudioProjectState {
    pub schema_version: u32,
    pub track_configs: BTreeMap<String, StringTuningProfile>,
    pub custom_voicings: BTreeMap<String, GuitarChordVoicing>,
}

impl Default for GuitarTabStudioProjectState {
    fn default() -> Self {
        Self {
            schema_version: GUITAR_TAB_STUDIO_SCHEMA_VERSION,
            track_configs: BTreeMap::new(),
            custom_voicings: BTreeMap::new(),
        }
    }
}

impl GuitarTabStudioProjectState {
    pub fn validate(&self) -> Result<(), GuitarModelError> {
        if self.schema_version != GUITAR_TAB_STUDIO_SCHEMA_VERSION {
            return Err(GuitarModelError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        for (track_key, profile) in &self.track_configs {
            if track_key.trim().is_empty() {
                return Err(GuitarModelError::TrackConfigKeyEmpty);
            }
            profile.validate()?;
        }
        for (voicing_key, voicing) in &self.custom_voicings {
            if voicing_key != &voicing.id {
                return Err(GuitarModelError::CustomVoicingKeyMismatch {
                    key: voicing_key.clone(),
                    id: voicing.id.clone(),
                });
            }
            voicing.validate()?;
        }
        Ok(())
    }

    pub fn canonical_json(&self) -> Result<String, GuitarModelError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| GuitarModelError::SerializationFailed {
            reason: err.to_string(),
        })
    }

    pub fn canonical_fnv1a_64(&self) -> Result<u64, GuitarModelError> {
        let json = self.canonical_json()?;
        Ok(fnv1a_64(json.as_bytes()))
    }

    pub fn canonical_sha256_hex(&self) -> Result<String, GuitarModelError> {
        let json = self.canonical_json()?;
        Ok(sha256_hex(json.as_bytes()))
    }
}

pub fn encode_guitar_tab_state_json(
    state: &GuitarTabStudioProjectState,
) -> Result<String, GuitarModelError> {
    state.canonical_json()
}

pub fn decode_guitar_tab_state_json(
    json: &str,
) -> Result<GuitarTabStudioProjectState, GuitarModelError> {
    let state: GuitarTabStudioProjectState =
        serde_json::from_str(json).map_err(|err| GuitarModelError::SerializationFailed {
            reason: err.to_string(),
        })?;
    state.validate()?;
    Ok(state)
}

pub fn load_guitar_tab_state(
    project: &Project,
) -> Result<GuitarTabStudioProjectState, GuitarModelError> {
    let Some(raw) = project.extra_fields.get(GUITAR_TAB_STUDIO_EXTRA_KEY) else {
        return Ok(GuitarTabStudioProjectState::default());
    };
    let state: GuitarTabStudioProjectState =
        serde_json::from_value(raw.clone()).map_err(|err| {
            GuitarModelError::SerializationFailed {
                reason: err.to_string(),
            }
        })?;
    state.validate()?;
    Ok(state)
}

pub fn save_guitar_tab_state(
    project: &mut Project,
    state: &GuitarTabStudioProjectState,
) -> Result<(), GuitarModelError> {
    state.validate()?;
    let value =
        serde_json::to_value(state).map_err(|err| GuitarModelError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(), value);
    Ok(())
}
