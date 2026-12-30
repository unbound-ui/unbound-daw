use crate::model::Project;

use super::error::ConvolutionReverbError;
use super::types::{CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY, ConvolutionReverbProjectState};

impl ConvolutionReverbProjectState {
    pub fn to_extra_field_json(&self) -> Result<String, ConvolutionReverbError> {
        let mut normalized = self.clone();
        normalized.validate_and_clamp()?;
        serde_json::to_string(&normalized).map_err(|err| {
            ConvolutionReverbError::SerializationFailed {
                reason: err.to_string(),
            }
        })
    }

    pub fn from_extra_field_json(raw: &str) -> Result<Self, ConvolutionReverbError> {
        let mut state: Self = serde_json::from_str(raw).map_err(|err| {
            ConvolutionReverbError::DeserializationFailed {
                reason: err.to_string(),
            }
        })?;
        state.validate_and_clamp()?;
        Ok(state)
    }
}

pub fn load_project_convolution_reverb(
    project: &Project,
) -> Result<ConvolutionReverbProjectState, ConvolutionReverbError> {
    let Some(raw_value) = project
        .extra_fields
        .get(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY)
    else {
        return Ok(ConvolutionReverbProjectState::default_concert_hall());
    };
    let mut state: ConvolutionReverbProjectState = serde_json::from_value(raw_value.clone())
        .map_err(|err| ConvolutionReverbError::DeserializationFailed {
            reason: err.to_string(),
        })?;
    state.validate_and_clamp()?;
    Ok(state)
}

pub fn store_project_convolution_reverb(
    project: &mut Project,
    state: &ConvolutionReverbProjectState,
) -> Result<(), ConvolutionReverbError> {
    let mut normalized = state.clone();
    normalized.validate_and_clamp()?;
    let value = serde_json::to_value(&normalized).map_err(|err| {
        ConvolutionReverbError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    project
        .extra_fields
        .insert(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY.to_string(), value);
    Ok(())
}
