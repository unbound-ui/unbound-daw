use crate::id::{AudioClipId, TrackId};
use crate::model::Project;

use super::types::{
    AUDIO_SLICING_EXTENSION_KEY, AudioSlicePlan, AudioSlicingCommand, AudioSlicingError,
    AudioSlicingUndoRecord, ProjectAudioSlicingState,
};
use super::validate::{
    ensure_track_not_frozen, validate_audio_slice_plan, validate_project_audio_slicing,
    validate_strip_silence_config,
};

pub fn load_project_audio_slicing(
    project: &Project,
) -> Result<ProjectAudioSlicingState, AudioSlicingError> {
    let Some(raw) = project.extra_fields.get(AUDIO_SLICING_EXTENSION_KEY) else {
        return Ok(ProjectAudioSlicingState::default());
    };
    let state: ProjectAudioSlicingState = serde_json::from_value(raw.clone()).map_err(|err| {
        AudioSlicingError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_audio_slicing(project, &state)?;
    Ok(state)
}

pub fn store_project_audio_slicing(
    project: &mut Project,
    state: &ProjectAudioSlicingState,
) -> Result<(), AudioSlicingError> {
    validate_project_audio_slicing(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(AUDIO_SLICING_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            AudioSlicingError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(AUDIO_SLICING_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn apply_audio_slicing_command(
    project: &mut Project,
    command: &AudioSlicingCommand,
) -> Result<AudioSlicingUndoRecord, AudioSlicingError> {
    let track_id = command_track_id(command);
    ensure_track_not_frozen(project, track_id)?;

    let before_state = load_project_audio_slicing(project)?;
    let mut after_state = before_state.clone();

    match command {
        AudioSlicingCommand::UpsertSlicePlan { track_id, plan } => {
            ensure_clip_on_track(project, *track_id, plan.clip_id)?;
            validate_audio_slice_plan(project, plan)?;
            after_state.plans.insert(plan.clip_id, plan.clone());
        }
        AudioSlicingCommand::RemoveSlicePlan { track_id, clip_id } => {
            ensure_clip_on_track(project, *track_id, *clip_id)?;
            after_state.plans.remove(clip_id);
        }
        AudioSlicingCommand::SetStripSilenceConfig {
            track_id,
            clip_id,
            config,
        } => {
            ensure_clip_on_track(project, *track_id, *clip_id)?;
            validate_strip_silence_config(config)?;
            after_state.strip_silence_configs.insert(*clip_id, *config);
        }
        AudioSlicingCommand::ClearStripSilenceConfig { track_id, clip_id } => {
            ensure_clip_on_track(project, *track_id, *clip_id)?;
            after_state.strip_silence_configs.remove(clip_id);
        }
    }

    validate_project_audio_slicing(project, &after_state)?;
    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            AudioSlicingError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| AudioSlicingError::RevisionOverflow)?;

    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(AUDIO_SLICING_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(AUDIO_SLICING_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    Ok(AudioSlicingUndoRecord {
        track_id,
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
    })
}

pub fn undo_audio_slicing_record(
    project: &mut Project,
    record: &AudioSlicingUndoRecord,
) -> Result<(), AudioSlicingError> {
    ensure_track_not_frozen(project, record.track_id)?;
    store_project_audio_slicing(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_audio_slicing_record(
    project: &mut Project,
    record: &AudioSlicingUndoRecord,
) -> Result<(), AudioSlicingError> {
    ensure_track_not_frozen(project, record.track_id)?;
    store_project_audio_slicing(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct AudioSlicingHistory {
    undo_stack: Vec<AudioSlicingUndoRecord>,
    redo_stack: Vec<AudioSlicingUndoRecord>,
}

impl AudioSlicingHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &AudioSlicingCommand,
    ) -> Result<AudioSlicingUndoRecord, AudioSlicingError> {
        let record = apply_audio_slicing_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AudioSlicingUndoRecord>, AudioSlicingError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_audio_slicing_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AudioSlicingUndoRecord>, AudioSlicingError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_audio_slicing_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

pub fn clip_slice_plan(
    project: &Project,
    clip_id: AudioClipId,
) -> Result<Option<AudioSlicePlan>, AudioSlicingError> {
    let state = load_project_audio_slicing(project)?;
    Ok(state.plans.get(&clip_id).cloned())
}

fn command_track_id(command: &AudioSlicingCommand) -> TrackId {
    match command {
        AudioSlicingCommand::UpsertSlicePlan { track_id, .. }
        | AudioSlicingCommand::RemoveSlicePlan { track_id, .. }
        | AudioSlicingCommand::SetStripSilenceConfig { track_id, .. }
        | AudioSlicingCommand::ClearStripSilenceConfig { track_id, .. } => *track_id,
    }
}

fn ensure_clip_on_track(
    project: &Project,
    track_id: TrackId,
    clip_id: AudioClipId,
) -> Result<(), AudioSlicingError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(AudioSlicingError::TrackNotFound(track_id))?;
    if !track.audio_clips.contains_key(&clip_id) {
        return Err(AudioSlicingError::ClipNotFound { track_id, clip_id });
    }
    Ok(())
}
