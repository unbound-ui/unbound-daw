use crate::model::Project;

use super::topology::{
    PHYSICAL_MODELING_EXTRA_KEY, PHYSICAL_MODELING_SCHEMA_VERSION, PhysicalModelError,
    PhysicalModelingProjectState,
};

pub fn try_load_physical_modeling_state(
    project: &Project,
) -> Result<PhysicalModelingProjectState, PhysicalModelError> {
    let Some(raw) = project.extra_fields.get(PHYSICAL_MODELING_EXTRA_KEY) else {
        return Ok(PhysicalModelingProjectState::default());
    };
    let parsed: PhysicalModelingProjectState =
        serde_json::from_value(raw.clone()).map_err(|err| {
            PhysicalModelError::InvalidStatePayload {
                detail: err.to_string(),
            }
        })?;
    if parsed.schema_version != PHYSICAL_MODELING_SCHEMA_VERSION {
        return Err(PhysicalModelError::UnsupportedSchemaVersion {
            found: parsed.schema_version,
            expected: PHYSICAL_MODELING_SCHEMA_VERSION,
        });
    }
    Ok(parsed.sanitized())
}

pub fn load_physical_modeling_state(project: &Project) -> PhysicalModelingProjectState {
    try_load_physical_modeling_state(project).unwrap_or_default()
}

pub fn try_save_physical_modeling_state(
    project: &mut Project,
    state: &PhysicalModelingProjectState,
) -> Result<(), PhysicalModelError> {
    if state.schema_version != PHYSICAL_MODELING_SCHEMA_VERSION {
        return Err(PhysicalModelError::UnsupportedSchemaVersion {
            found: state.schema_version,
            expected: PHYSICAL_MODELING_SCHEMA_VERSION,
        });
    }
    let clean = state.sanitized();
    let value =
        serde_json::to_value(&clean).map_err(|err| PhysicalModelError::InvalidStatePayload {
            detail: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(PHYSICAL_MODELING_EXTRA_KEY.to_owned(), value);
    Ok(())
}

pub fn save_physical_modeling_state(project: &mut Project, state: &PhysicalModelingProjectState) {
    let clean = state.sanitized();
    if let Ok(value) = serde_json::to_value(&clean) {
        project
            .extra_fields
            .insert(PHYSICAL_MODELING_EXTRA_KEY.to_owned(), value);
    }
}
