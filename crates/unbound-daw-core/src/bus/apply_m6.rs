use crate::arranger_track::apply_arranger_command;
use crate::audio_slicing::{AudioSlicingCommand, apply_audio_slicing_command};
use crate::comping::{CompingCommand, apply_comping_command};
use crate::folder_vca::apply_folder_vca_command;
use crate::groove_pool::apply_groove_pool_command;
use crate::midi_fx::{MidiFxCommand, apply_midi_fx_command};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::sampler_mastering::{SamplerMasteringCommand, apply_sampler_mastering_command};
use crate::session_launcher::{SessionHistory, SessionTransaction, apply_write_plan};
use crate::step_sequencer::{StepSequencerCommand, apply_step_sequencer_command};

use super::command::{Actor, Command};
use super::error::BusError;
use super::event::BusEvent;

pub(super) fn apply_m6_command(
    project: &mut Project,
    command: &Command,
    _events: &mut Vec<BusEvent>,
) -> Result<(), BusError> {
    match command {
        Command::ApplySessionCommand { command } => {
            let mut history =
                SessionHistory::new(1).map_err(|err| BusError::SessionLauncher(err.to_string()))?;
            let label = NonEmptyString::new("session_command")
                .map_err(|err| BusError::SessionLauncher(err.to_string()))?;
            let tx = SessionTransaction::new(Actor::Human, label, vec![command.clone()])
                .map_err(|err| BusError::SessionLauncher(err.to_string()))?;
            history
                .commit(project, tx)
                .map_err(|err| BusError::SessionLauncher(err.to_string()))?;
        }
        Command::ApplyArrangerCommand { command } => {
            apply_arranger_command(project, command)
                .map_err(|err| BusError::ArrangerTrack(err.to_string()))?;
        }
        Command::ApplyFolderVcaCommand { command } => {
            apply_folder_vca_command(project, command)
                .map_err(|err| BusError::FolderVca(err.to_string()))?;
        }
        Command::ApplyCompingCommand { command } => {
            apply_comping_command(project, command)
                .map_err(|err| BusError::Comping(err.to_string()))?;
        }
        Command::ApplyStepSequencerCommand { command } => {
            apply_step_sequencer_command(project, command)
                .map_err(|err| BusError::StepSequencer(err.to_string()))?;
        }
        Command::ApplyMidiFxCommand { command } => {
            apply_midi_fx_command(project, command)
                .map_err(|err| BusError::MidiFx(err.to_string()))?;
        }
        Command::ApplyGroovePoolCommand { command } => {
            apply_groove_pool_command(project, command)
                .map_err(|err| BusError::GroovePool(err.to_string()))?;
        }
        Command::ApplyAudioSlicingCommand { command } => {
            apply_audio_slicing_command(project, command)
                .map_err(|err| BusError::AudioSlicing(err.to_string()))?;
        }
        Command::CommitSessionToArrangement { plan } => {
            apply_write_plan(project, plan)
                .map_err(|err| BusError::SessionLauncher(err.to_string()))?;
        }
        Command::FlattenCompToTrack {
            group_id,
            cleanup_unused_takes,
            bpm_milli,
        } => {
            let cmd = CompingCommand::FlattenComp {
                group_id: *group_id,
                cleanup_unused_takes: *cleanup_unused_takes,
                bpm_milli: *bpm_milli,
            };
            apply_comping_command(project, &cmd)
                .map_err(|err| BusError::Comping(err.to_string()))?;
        }
        Command::BakeStepPatternToMidiClip {
            pattern_id,
            start_tick,
            target_bars,
            seed,
        } => {
            let cmd = StepSequencerCommand::BakePatternToMidiClip {
                pattern_id: *pattern_id,
                start_tick: *start_tick,
                target_bars: *target_bars,
                seed: *seed,
            };
            apply_step_sequencer_command(project, &cmd)
                .map_err(|err| BusError::StepSequencer(err.to_string()))?;
        }
        Command::PrintMidiFxToClip {
            track_id,
            source_clip_id,
            new_clip,
            bypass_rack_after_print,
        } => {
            project.id_allocator.ensure_above(new_clip.id.get())?;
            for note_id in new_clip.notes.keys() {
                project.id_allocator.ensure_above(note_id.get())?;
            }
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if let Some(src_id) = source_clip_id {
                if !track.clips.contains_key(src_id) {
                    return Err(BusError::ClipNotFound {
                        track_id: *track_id,
                        clip_id: *src_id,
                    });
                }
                track.clips.remove(src_id);
            }
            if track.clips.contains_key(&new_clip.id) {
                return Err(BusError::DuplicateClipId {
                    track_id: *track_id,
                    clip_id: new_clip.id,
                });
            }
            track.clips.insert(new_clip.id, new_clip.clone());
            if *bypass_rack_after_print {
                let bypass_cmd = MidiFxCommand::SetRackBypass {
                    track_id: *track_id,
                    bypass: true,
                };
                apply_midi_fx_command(project, &bypass_cmd)
                    .map_err(|err| BusError::MidiFx(err.to_string()))?;
            }
        }
        Command::SliceAudioToDrumPad {
            source_track_id,
            source_clip_id,
            slice_plan,
            target_track_id,
            sampler_matrix,
            midi_clip,
        } => {
            if slice_plan.clip_id != *source_clip_id {
                return Err(BusError::AudioSlicing(format!(
                    "slice plan clip id {} does not match source clip id {}",
                    slice_plan.clip_id.get(),
                    source_clip_id.get()
                )));
            }
            if sampler_matrix.track_id != *target_track_id {
                return Err(BusError::AudioSlicing(format!(
                    "sampler matrix track id {} does not match target track id {}",
                    sampler_matrix.track_id.get(),
                    target_track_id.get()
                )));
            }
            let upsert_plan = AudioSlicingCommand::UpsertSlicePlan {
                track_id: *source_track_id,
                plan: slice_plan.clone(),
            };
            apply_audio_slicing_command(project, &upsert_plan)
                .map_err(|err| BusError::AudioSlicing(err.to_string()))?;

            let upsert_matrix = SamplerMasteringCommand::UpsertSamplerMatrix {
                matrix: sampler_matrix.clone(),
            };
            apply_sampler_mastering_command(project, &upsert_matrix)
                .map_err(|err| BusError::AudioSlicing(err.to_string()))?;

            project.id_allocator.ensure_above(midi_clip.id.get())?;
            for note_id in midi_clip.notes.keys() {
                project.id_allocator.ensure_above(note_id.get())?;
            }
            let target_track = project
                .tracks
                .get_mut(target_track_id)
                .ok_or(BusError::TrackNotFound(*target_track_id))?;
            if target_track.clips.contains_key(&midi_clip.id) {
                return Err(BusError::DuplicateClipId {
                    track_id: *target_track_id,
                    clip_id: midi_clip.id,
                });
            }
            target_track.clips.insert(midi_clip.id, midi_clip.clone());
        }
        _ => unreachable!(),
    }
    Ok(())
}
