use crate::model::Project;

use super::adm_meta::{SpatialStudioProjectState, validate_spatial_studio_state};
use super::error::SpatialBedError;
use super::topology::BedLayoutKind;

pub const SPATIAL_STUDIO_EXTENSION_KEY: &str = "spatial_studio_v1";

impl SpatialStudioProjectState {
    pub fn to_canonical_json(&self) -> Result<String, SpatialBedError> {
        let canonical = self.canonicalized();
        validate_spatial_studio_state(&canonical)?;
        serde_json::to_string(&canonical).map_err(|err| SpatialBedError::SerializationFailed {
            reason: err.to_string(),
        })
    }

    pub fn from_canonical_json(raw: &str) -> Result<Self, SpatialBedError> {
        let state: Self =
            serde_json::from_str(raw).map_err(|err| SpatialBedError::DeserializationFailed {
                reason: err.to_string(),
            })?;
        let canonical = state.canonicalized();
        validate_spatial_studio_state(&canonical)?;
        Ok(canonical)
    }
}

pub fn load_spatial_studio_state(
    project: &Project,
) -> Result<SpatialStudioProjectState, SpatialBedError> {
    let Some(raw_value) = project.extra_fields.get(SPATIAL_STUDIO_EXTENSION_KEY) else {
        return Ok(SpatialStudioProjectState::new(BedLayoutKind::Stereo20));
    };
    let state: SpatialStudioProjectState =
        serde_json::from_value(raw_value.clone()).map_err(|err| {
            SpatialBedError::DeserializationFailed {
                reason: err.to_string(),
            }
        })?;
    let canonical = state.canonicalized();
    validate_spatial_studio_state(&canonical)?;
    Ok(canonical)
}

pub fn save_spatial_studio_state(
    project: &mut Project,
    state: &SpatialStudioProjectState,
) -> Result<(), SpatialBedError> {
    let canonical = state.canonicalized();
    validate_spatial_studio_state(&canonical)?;
    let value =
        serde_json::to_value(&canonical).map_err(|err| SpatialBedError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(SPATIAL_STUDIO_EXTENSION_KEY.to_string(), value);
    Ok(())
}
