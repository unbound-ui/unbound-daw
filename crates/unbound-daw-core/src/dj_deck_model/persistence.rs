use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::{DJ_STEM_EXTRA_FIELD_KEY, DjDeckModelError, DjStemStudioState};

pub fn encode_dj_stem_state_json(state: &DjStemStudioState) -> Result<String, DjDeckModelError> {
    state.validate()?;
    serde_json::to_string(state).map_err(|err| DjDeckModelError::SerializationFailed {
        reason: err.to_string(),
    })
}

pub fn decode_dj_stem_state_json(raw: &str) -> Result<DjStemStudioState, DjDeckModelError> {
    let state: DjStemStudioState =
        serde_json::from_str(raw).map_err(|err| DjDeckModelError::InvalidJson {
            reason: err.to_string(),
        })?;
    state.validate()?;
    Ok(state)
}

pub fn load_dj_stem_state(project: &Project) -> Result<DjStemStudioState, DjDeckModelError> {
    let Some(value) = project.extra_fields.get(DJ_STEM_EXTRA_FIELD_KEY) else {
        return Ok(DjStemStudioState::default());
    };
    let state: DjStemStudioState =
        serde_json::from_value(value.clone()).map_err(|err| DjDeckModelError::InvalidJson {
            reason: err.to_string(),
        })?;
    state.validate()?;
    Ok(state)
}

pub fn save_dj_stem_state(
    project: &mut Project,
    state: &DjStemStudioState,
) -> Result<(), DjDeckModelError> {
    state.validate()?;
    let value =
        serde_json::to_value(state).map_err(|err| DjDeckModelError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(DJ_STEM_EXTRA_FIELD_KEY.to_owned(), value);
    Ok(())
}

pub fn compute_dj_stem_fingerprint_fnv1a64(state: &DjStemStudioState) -> u64 {
    if state.validate().is_err() {
        return 0;
    }
    match serde_json::to_vec(state) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => 0,
    }
}
