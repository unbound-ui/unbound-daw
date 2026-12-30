use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::ast::{
    JianpuMode, KeySignature, NOTATION_SCHEMA_VERSION, NOTATION_STUDIO_EXTENSION_KEY,
    NotationDocument, NotationModelError,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationStudioState {
    pub schema_version: u16,
    pub jianpu_mode: JianpuMode,
    pub concert_key: KeySignature,
    pub document: NotationDocument,
}

impl Default for NotationStudioState {
    fn default() -> Self {
        Self {
            schema_version: NOTATION_SCHEMA_VERSION,
            jianpu_mode: JianpuMode::MovableDo,
            concert_key: KeySignature::c_major(),
            document: NotationDocument::default(),
        }
    }
}

pub fn load_notation_studio_state(
    project: &Project,
) -> Result<NotationStudioState, NotationModelError> {
    let Some(raw) = project.extra_fields.get(NOTATION_STUDIO_EXTENSION_KEY) else {
        return Ok(NotationStudioState::default());
    };
    let state: NotationStudioState = serde_json::from_value(raw.clone())
        .map_err(|e| NotationModelError::InvalidPersistence(e.to_string()))?;
    if state.schema_version != NOTATION_SCHEMA_VERSION {
        return Err(NotationModelError::UnsupportedSchemaVersion(
            state.schema_version,
        ));
    }
    if !(-7..=7).contains(&state.concert_key.fifths) {
        return Err(NotationModelError::InvalidKeyFifths(
            state.concert_key.fifths,
        ));
    }
    Ok(state)
}

pub fn store_notation_studio_state(
    project: &mut Project,
    state: &NotationStudioState,
) -> Result<(), NotationModelError> {
    if state.schema_version != NOTATION_SCHEMA_VERSION {
        return Err(NotationModelError::UnsupportedSchemaVersion(
            state.schema_version,
        ));
    }
    if !(-7..=7).contains(&state.concert_key.fifths) {
        return Err(NotationModelError::InvalidKeyFifths(
            state.concert_key.fifths,
        ));
    }
    let value = serde_json::to_value(state)
        .map_err(|e| NotationModelError::InvalidPersistence(e.to_string()))?;
    project
        .extra_fields
        .insert(String::from(NOTATION_STUDIO_EXTENSION_KEY), value);
    Ok(())
}
