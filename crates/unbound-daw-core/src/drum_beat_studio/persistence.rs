use crate::drum_beat_studio::{
    DRUM_BEAT_STUDIO_EXTENSION_KEY, DrumBeatStudioError, DrumBeatStudioState,
};
use crate::model::Project;

pub fn load_from_project(project: &Project) -> Result<DrumBeatStudioState, DrumBeatStudioError> {
    let Some(raw) = project.extra_fields.get(DRUM_BEAT_STUDIO_EXTENSION_KEY) else {
        return Ok(DrumBeatStudioState::default());
    };
    let state: DrumBeatStudioState = serde_json::from_value(raw.clone())
        .map_err(|err| DrumBeatStudioError::Deserialization(err.to_string()))?;
    state.validate()?;
    Ok(state)
}

pub fn save_to_project(
    project: &mut Project,
    state: &DrumBeatStudioState,
) -> Result<(), DrumBeatStudioError> {
    state.validate()?;
    let value = serde_json::to_value(state)
        .map_err(|err| DrumBeatStudioError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(DRUM_BEAT_STUDIO_EXTENSION_KEY.to_string(), value);
    Ok(())
}
