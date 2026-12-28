use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioClipId, TrackId};
use crate::model::Project;

use super::types::{
    AUDIO_ELASTIC_EXTENSION_KEY, AudioElasticCommand, AudioElasticError, AudioElasticUndoRecord,
    ClipFadeMirror, ProjectAudioElasticState,
};
use super::validate::{
    ensure_track_not_frozen, validate_clip_fade_envelope, validate_crossfade_overlap,
    validate_project_audio_elastic, validate_warp_markers,
};

pub fn load_project_audio_elastic(
    project: &Project,
) -> Result<ProjectAudioElasticState, AudioElasticError> {
    let Some(raw) = project.extra_fields.get(AUDIO_ELASTIC_EXTENSION_KEY) else {
        return Ok(ProjectAudioElasticState::default());
    };
    let state: ProjectAudioElasticState = serde_json::from_value(raw.clone()).map_err(|err| {
        AudioElasticError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_audio_elastic(project, &state)?;
    Ok(state)
}

pub fn store_project_audio_elastic(
    project: &mut Project,
    state: &ProjectAudioElasticState,
) -> Result<(), AudioElasticError> {
    validate_project_audio_elastic(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(AUDIO_ELASTIC_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            AudioElasticError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(AUDIO_ELASTIC_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn apply_audio_elastic_command(
    project: &mut Project,
    command: &AudioElasticCommand,
) -> Result<AudioElasticUndoRecord, AudioElasticError> {
    let track_id = command_track_id(command);
    ensure_track_not_frozen(project, track_id)?;

    let before_state = load_project_audio_elastic(project)?;
    let mut after_state = before_state.clone();
    let mut before_clip_fade: Option<ClipFadeMirror> = None;
    let mut after_clip_fade: Option<ClipFadeMirror> = None;

    match command {
        AudioElasticCommand::SetClipFade {
            track_id,
            clip_id,
            envelope,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(AudioElasticError::TrackNotFound(*track_id))?;
            let clip = track
                .audio_clips
                .get(clip_id)
                .ok_or(AudioElasticError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
            validate_clip_fade_envelope(clip, envelope)?;
            before_clip_fade = Some(ClipFadeMirror {
                track_id: *track_id,
                clip_id: *clip_id,
                fade_in_ticks: clip.fade_in_ticks,
                fade_out_ticks: clip.fade_out_ticks,
                fade_curve: clip.fade_curve,
            });
            after_clip_fade = Some(ClipFadeMirror {
                track_id: *track_id,
                clip_id: *clip_id,
                fade_in_ticks: envelope.fade_in_ticks,
                fade_out_ticks: envelope.fade_out_ticks,
                fade_curve: envelope.fade_in_curve,
            });
            let entry = after_state.clip_states.entry(*clip_id).or_default();
            entry.fade_envelope = Some(envelope.clone());
        }
        AudioElasticCommand::SetCrossfade {
            track_id,
            crossfade,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(AudioElasticError::TrackNotFound(*track_id))?;
            validate_crossfade_overlap(track, crossfade)?;
            if let Some(existing) = after_state
                .crossfades
                .iter_mut()
                .find(|item| item.pair_key() == crossfade.pair_key())
            {
                *existing = crossfade.clone();
            } else {
                after_state.crossfades.push(crossfade.clone());
                after_state.crossfades.sort_by_key(|item| item.pair_key());
            }
        }
        AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id,
            marker,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(AudioElasticError::TrackNotFound(*track_id))?;
            let clip = track
                .audio_clips
                .get(clip_id)
                .ok_or(AudioElasticError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
            let asset = project.audio_assets.get(&clip.asset_id).ok_or(
                AudioElasticError::AudioAssetNotFound {
                    clip_id: *clip_id,
                    asset_id: clip.asset_id,
                },
            )?;
            let entry = after_state.clip_states.entry(*clip_id).or_default();
            if let Some(existing) = entry
                .warp_markers
                .iter_mut()
                .find(|item| item.id == marker.id)
            {
                *existing = marker.clone();
            } else {
                let insert_pos = entry
                    .warp_markers
                    .iter()
                    .position(|item| item.source_frame >= marker.source_frame)
                    .unwrap_or(entry.warp_markers.len());
                entry.warp_markers.insert(insert_pos, marker.clone());
            }
            validate_warp_markers(clip, asset, &entry.warp_markers)?;
        }
        AudioElasticCommand::RemoveWarpMarker {
            track_id,
            clip_id,
            marker_id,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(AudioElasticError::TrackNotFound(*track_id))?;
            let clip = track
                .audio_clips
                .get(clip_id)
                .ok_or(AudioElasticError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
            let asset = project.audio_assets.get(&clip.asset_id).ok_or(
                AudioElasticError::AudioAssetNotFound {
                    clip_id: *clip_id,
                    asset_id: clip.asset_id,
                },
            )?;
            let entry = after_state.clip_states.get_mut(clip_id).ok_or(
                AudioElasticError::WarpMarkerNotFound {
                    clip_id: *clip_id,
                    marker_id: *marker_id,
                },
            )?;
            let pos = entry
                .warp_markers
                .iter()
                .position(|item| item.id == *marker_id)
                .ok_or(AudioElasticError::WarpMarkerNotFound {
                    clip_id: *clip_id,
                    marker_id: *marker_id,
                })?;
            entry.warp_markers.remove(pos);
            validate_warp_markers(clip, asset, &entry.warp_markers)?;
            if entry.is_empty() {
                after_state.clip_states.remove(clip_id);
            }
        }
        AudioElasticCommand::ResetClipElastic { track_id, clip_id } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(AudioElasticError::TrackNotFound(*track_id))?;
            let clip = track
                .audio_clips
                .get(clip_id)
                .ok_or(AudioElasticError::ClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
            before_clip_fade = Some(ClipFadeMirror {
                track_id: *track_id,
                clip_id: *clip_id,
                fade_in_ticks: clip.fade_in_ticks,
                fade_out_ticks: clip.fade_out_ticks,
                fade_curve: clip.fade_curve,
            });
            after_clip_fade = Some(ClipFadeMirror {
                track_id: *track_id,
                clip_id: *clip_id,
                fade_in_ticks: 0,
                fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::Linear,
            });
            after_state.clip_states.remove(clip_id);
            after_state.crossfades.retain(|item| {
                item.leading_clip_id != *clip_id && item.trailing_clip_id != *clip_id
            });
        }
    }

    validate_project_audio_elastic(project, &after_state)?;
    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            AudioElasticError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| AudioElasticError::RevisionOverflow)?;
    if let Some(mirror) = &after_clip_fade {
        apply_clip_fade_mirror(project, mirror)?;
    }
    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(AUDIO_ELASTIC_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(AUDIO_ELASTIC_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    Ok(AudioElasticUndoRecord {
        track_id,
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
        before_clip_fade,
        after_clip_fade,
    })
}

pub fn undo_audio_elastic_record(
    project: &mut Project,
    record: &AudioElasticUndoRecord,
) -> Result<(), AudioElasticError> {
    ensure_track_not_frozen(project, record.track_id)?;
    validate_project_audio_elastic(project, &record.before_state)?;
    if let Some(mirror) = &record.before_clip_fade {
        apply_clip_fade_mirror(project, mirror)?;
    }
    store_project_audio_elastic(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_audio_elastic_record(
    project: &mut Project,
    record: &AudioElasticUndoRecord,
) -> Result<(), AudioElasticError> {
    ensure_track_not_frozen(project, record.track_id)?;
    validate_project_audio_elastic(project, &record.after_state)?;
    if let Some(mirror) = &record.after_clip_fade {
        apply_clip_fade_mirror(project, mirror)?;
    }
    store_project_audio_elastic(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct AudioElasticHistory {
    undo_stack: Vec<AudioElasticUndoRecord>,
    redo_stack: Vec<AudioElasticUndoRecord>,
}

impl AudioElasticHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &AudioElasticCommand,
    ) -> Result<AudioElasticUndoRecord, AudioElasticError> {
        let record = apply_audio_elastic_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AudioElasticUndoRecord>, AudioElasticError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_audio_elastic_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AudioElasticUndoRecord>, AudioElasticError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_audio_elastic_record(project, &record)?;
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

fn command_track_id(command: &AudioElasticCommand) -> TrackId {
    match command {
        AudioElasticCommand::SetClipFade { track_id, .. }
        | AudioElasticCommand::SetCrossfade { track_id, .. }
        | AudioElasticCommand::UpsertWarpMarker { track_id, .. }
        | AudioElasticCommand::RemoveWarpMarker { track_id, .. }
        | AudioElasticCommand::ResetClipElastic { track_id, .. } => *track_id,
    }
}

fn apply_clip_fade_mirror(
    project: &mut Project,
    mirror: &ClipFadeMirror,
) -> Result<(), AudioElasticError> {
    let track = project
        .tracks
        .get_mut(&mirror.track_id)
        .ok_or(AudioElasticError::TrackNotFound(mirror.track_id))?;
    let clip =
        track
            .audio_clips
            .get_mut(&mirror.clip_id)
            .ok_or(AudioElasticError::ClipNotFound {
                track_id: mirror.track_id,
                clip_id: mirror.clip_id,
            })?;
    clip.fade_in_ticks = mirror.fade_in_ticks;
    clip.fade_out_ticks = mirror.fade_out_ticks;
    clip.fade_curve = mirror.fade_curve;
    Ok(())
}

pub fn clip_elastic_state(
    project: &Project,
    clip_id: AudioClipId,
) -> Result<Option<super::types::ClipElasticState>, AudioElasticError> {
    let state = load_project_audio_elastic(project)?;
    Ok(state.clip_states.get(&clip_id).cloned())
}
