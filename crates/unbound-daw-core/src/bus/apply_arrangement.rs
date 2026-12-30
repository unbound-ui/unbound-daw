use std::collections::BTreeMap;

use crate::freeze::{BounceTargetMode, TrackFreezeState};
use crate::group_bus::apply_group_bus_command;
use crate::midi_record::apply_recorded_midi_take;
use crate::model::{MidiClip, Project};
use crate::tempo_ops::apply_tempo_ops_to_project;

use super::clip_ops::{apply_duplicate_midi_clip, apply_split_midi_clip};
use super::command::Command;
use super::error::BusError;
use super::event::BusEvent;

pub(super) fn apply_arrangement_command(
    project: &mut Project,
    command: &Command,
    events: &mut Vec<BusEvent>,
) -> Result<(), BusError> {
    match command {
        Command::AddMidiClip {
            track_id,
            clip_id,
            name,
            start,
            duration,
        } => {
            project.id_allocator.ensure_above(clip_id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.clips.contains_key(clip_id) {
                return Err(BusError::DuplicateClipId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                });
            }
            track.clips.insert(
                *clip_id,
                MidiClip {
                    id: *clip_id,
                    name: name.clone(),
                    start: *start,
                    duration: *duration,
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveMidiClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.clips.remove(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
        }
        Command::MoveMidiClip {
            track_id,
            clip_id,
            start,
            duration,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.start = *start;
            clip.duration = *duration;
        }
        Command::RenameMidiClip {
            track_id,
            clip_id,
            name,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.name = name.clone();
        }
        Command::SplitMidiClip {
            track_id,
            clip_id,
            split_tick,
            right_clip_id,
            split_note_ids,
        } => {
            apply_split_midi_clip(
                project,
                *track_id,
                *clip_id,
                *split_tick,
                *right_clip_id,
                split_note_ids,
            )?;
        }
        Command::DuplicateMidiClip {
            track_id,
            source_clip_id,
            new_clip_id,
            target_start,
            note_id_map,
        } => {
            apply_duplicate_midi_clip(
                project,
                *track_id,
                *source_clip_id,
                *new_clip_id,
                *target_start,
                note_id_map,
            )?;
        }
        Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            project.id_allocator.ensure_above(note.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if clip.notes.contains_key(&note.id) {
                return Err(BusError::DuplicateNoteId {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
        Command::RemoveMidiNote {
            track_id,
            clip_id,
            note_id,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            clip.notes.remove(note_id).ok_or(BusError::NoteNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
                note_id: *note_id,
            })?;
        }
        Command::UpdateMidiNote {
            track_id,
            clip_id,
            note,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track.clips.get_mut(clip_id).ok_or(BusError::ClipNotFound {
                track_id: *track_id,
                clip_id: *clip_id,
            })?;
            if !clip.notes.contains_key(&note.id) {
                return Err(BusError::NoteNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                    note_id: note.id,
                });
            }
            clip.notes.insert(note.id, note.clone());
        }
        Command::CommitRecordedMidiTake {
            track_id,
            mode,
            quantize,
            take_range,
            notes,
            new_clip_id,
            clip_name,
            allocated_note_ids,
        } => {
            apply_recorded_midi_take(
                project,
                *track_id,
                *mode,
                *quantize,
                *take_range,
                notes,
                *new_clip_id,
                clip_name,
                allocated_note_ids,
            )?;
        }
        Command::RegisterAudioAsset { asset } => {
            if project.audio_assets.contains_key(&asset.id) {
                return Err(BusError::DuplicateAudioAssetId(asset.id));
            }
            project.id_allocator.ensure_above(asset.id.get())?;
            project.audio_assets.insert(asset.id, asset.clone());
        }
        Command::RemoveAudioAsset { asset_id } => {
            if !project.audio_assets.contains_key(asset_id) {
                return Err(BusError::AudioAssetNotFound(*asset_id));
            }
            let in_use = project.tracks.values().any(|track| {
                track
                    .audio_clips
                    .values()
                    .any(|clip| clip.asset_id == *asset_id)
            });
            if in_use {
                return Err(BusError::AudioAssetInUse(*asset_id));
            }
            project.audio_assets.remove(asset_id);
        }
        Command::AddAudioClip { track_id, clip } => {
            project.id_allocator.ensure_above(clip.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.audio_clips.contains_key(&clip.id) {
                return Err(BusError::DuplicateAudioClipId {
                    track_id: *track_id,
                    clip_id: clip.id,
                });
            }
            track.audio_clips.insert(clip.id, clip.clone());
        }
        Command::UpdateAudioClip { track_id, clip } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if !track.audio_clips.contains_key(&clip.id) {
                return Err(BusError::AudioClipNotFound {
                    track_id: *track_id,
                    clip_id: clip.id,
                });
            }
            track.audio_clips.insert(clip.id, clip.clone());
        }
        Command::RemoveAudioClip { track_id, clip_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track
                .audio_clips
                .remove(clip_id)
                .ok_or(BusError::AudioClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
        }
        Command::ApplyTempoWriteOp { op } => {
            apply_tempo_ops_to_project(project, std::slice::from_ref(op), &[])?;
        }
        Command::ApplyTempoWriteOps { ops } => {
            apply_tempo_ops_to_project(project, ops, &[])?;
        }
        Command::ApplyTimeSignatureWriteOp { op } => {
            apply_tempo_ops_to_project(project, &[], std::slice::from_ref(op))?;
        }
        Command::ApplyTimeSignatureWriteOps { ops } => {
            apply_tempo_ops_to_project(project, &[], ops)?;
        }
        Command::SetAudioClipStretchMode {
            track_id,
            clip_id,
            stretch_mode,
            stretch_ratio_milli,
            source_bpm_milli,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let clip = track
                .audio_clips
                .get_mut(clip_id)
                .ok_or(BusError::AudioClipNotFound {
                    track_id: *track_id,
                    clip_id: *clip_id,
                })?;
            clip.stretch_mode = *stretch_mode;
            if let Some(ratio) = stretch_ratio_milli {
                clip.stretch_ratio_milli = *ratio;
            }
            if let Some(source_bpm) = source_bpm_milli {
                clip.source_bpm_milli = Some(*source_bpm);
            }
        }
        Command::FreezeTrack {
            track_id,
            asset_meta,
        } => {
            let asset = project
                .audio_assets
                .get(&asset_meta.asset_id)
                .ok_or(BusError::AudioAssetNotFound(asset_meta.asset_id))?;
            asset_meta.validate_against_asset(asset)?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if track.freeze_state.is_frozen() {
                return Err(BusError::TrackAlreadyFrozen(*track_id));
            }
            track.freeze_state = TrackFreezeState::Frozen(asset_meta.clone());
            events.push(BusEvent::TrackFrozen {
                track_id: *track_id,
                asset_id: asset_meta.asset_id,
                sha256_hex: asset_meta.sha256_hex.clone(),
            });
        }
        Command::UnfreezeTrack { track_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if matches!(track.freeze_state, TrackFreezeState::Unfrozen) {
                return Err(BusError::TrackNotFrozen(*track_id));
            }
            track.freeze_state = TrackFreezeState::Unfrozen;
            events.push(BusEvent::TrackUnfrozen {
                track_id: *track_id,
            });
        }
        Command::BounceTrackInPlace {
            options,
            rendered_clip,
            created_track,
        } => {
            project.id_allocator.ensure_above(rendered_clip.id.get())?;
            let source_track_id = options.track_id;
            let sha256_hex = project
                .audio_assets
                .get(&rendered_clip.asset_id)
                .and_then(|asset| asset.extra_fields.get("sha256_hex"))
                .and_then(|val| val.as_str())
                .map(str::to_string)
                .unwrap_or_default();
            let target_track_id = match options.target_mode {
                BounceTargetMode::ReplaceClipsInPlace => {
                    let track = project
                        .tracks
                        .get_mut(&source_track_id)
                        .ok_or(BusError::TrackNotFound(source_track_id))?;
                    if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) {
                        return Err(BusError::TrackFrozenWriteProtected {
                            track_id: source_track_id,
                        });
                    }
                    track.clips.clear();
                    track.audio_clips.clear();
                    track
                        .audio_clips
                        .insert(rendered_clip.id, rendered_clip.clone());
                    source_track_id
                }
                BounceTargetMode::NewAudioTrackMuteSource => {
                    let source = project
                        .tracks
                        .get_mut(&source_track_id)
                        .ok_or(BusError::TrackNotFound(source_track_id))?;
                    source.mute = true;
                    if let Some(new_track) = created_track {
                        if project.tracks.contains_key(&new_track.id) {
                            return Err(BusError::DuplicateTrackId(new_track.id));
                        }
                        project.id_allocator.ensure_above(new_track.id.get())?;
                        for &node_id in new_track.patch.nodes.keys() {
                            project.id_allocator.ensure_above(node_id.get())?;
                        }
                        for &edge_id in new_track.patch.edges.keys() {
                            project.id_allocator.ensure_above(edge_id.get())?;
                        }
                        for &send_id in new_track.sends.keys() {
                            project.id_allocator.ensure_above(send_id.get())?;
                        }
                        for (&clip_id, clip) in &new_track.clips {
                            project.id_allocator.ensure_above(clip_id.get())?;
                            for &note_id in clip.notes.keys() {
                                project.id_allocator.ensure_above(note_id.get())?;
                            }
                        }
                        for &audio_clip_id in new_track.audio_clips.keys() {
                            project.id_allocator.ensure_above(audio_clip_id.get())?;
                        }
                        let mut track = new_track.clone();
                        track
                            .audio_clips
                            .entry(rendered_clip.id)
                            .or_insert_with(|| rendered_clip.clone());
                        let new_id = track.id;
                        project.tracks.insert(new_id, track);
                        new_id
                    } else {
                        let source = project
                            .tracks
                            .get_mut(&source_track_id)
                            .ok_or(BusError::TrackNotFound(source_track_id))?;
                        if source.audio_clips.contains_key(&rendered_clip.id) {
                            return Err(BusError::DuplicateAudioClipId {
                                track_id: source_track_id,
                                clip_id: rendered_clip.id,
                            });
                        }
                        source
                            .audio_clips
                            .insert(rendered_clip.id, rendered_clip.clone());
                        source_track_id
                    }
                }
            };
            events.push(BusEvent::TrackBouncedInPlace {
                source_track_id,
                target_track_id,
                clip_id: rendered_clip.id,
                sha256_hex,
            });
        }
        Command::CreateGroupBus { .. }
        | Command::DissolveGroupBus { .. }
        | Command::AssignGroupBusMembers { .. }
        | Command::DetachGroupBusMembers { .. }
        | Command::SetGroupBusMix { .. }
        | Command::SetGroupBusMuteSolo { .. } => {
            apply_group_bus_command(project, command)?;
        }
        other => super::apply_m6::apply_m6_command(project, other, events)?,
    }
    Ok(())
}
