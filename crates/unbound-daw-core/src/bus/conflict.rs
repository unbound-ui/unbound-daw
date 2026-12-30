use std::collections::BTreeSet;

use crate::group_bus::GroupBusMember;

use super::command::{Command, ConflictEntityRef};

pub fn collect_affected_entities(commands: &[Command]) -> Vec<ConflictEntityRef> {
    let mut set = BTreeSet::new();
    for command in commands {
        match command {
            Command::RenameProject { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("name".to_string()),
                });
            }
            Command::SetProjectArchiveMetadata { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("archive_metadata".to_string()),
                });
            }
            Command::SetModularPatch { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("modular_cv_v1".to_string()),
                });
            }
            Command::SetSpatialReverbState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("spatial_reverb_v1".to_string()),
                });
            }
            Command::SetFmAdditiveState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("fm_additive_synth_v1".to_string()),
                });
            }
            Command::SetDjStemState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("dj_stem_performance_v1".to_string()),
                });
            }
            Command::SetMultibandSaturatorState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("multiband_harmonic_saturator_v1".to_string()),
                });
            }
            Command::SetElectricPianoState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("electric_piano_studio_v1".to_string()),
                });
            }
            Command::SetTonewheelOrganState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("tonewheel_organ_rotary_v1".to_string()),
                });
            }
            Command::SetAnalogFilterbankState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("analog_filterbank_studio_v1".to_string()),
                });
            }
            Command::SetAcousticDrumStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("acoustic_drum_studio_v1".to_string()),
                });
            }
            Command::SetControlSurfaceState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("control_surface_v1".to_string()),
                });
            }
            Command::SetBroadcastLoudnessConfig { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("broadcast_loudness_qc_v1".to_string()),
                });
            }
            Command::SetLiveSessionMatrixState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("live_session_launcher_v1".to_string()),
                });
            }
            Command::SetGuitarTabStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("guitar_tab_studio_v1".to_string()),
                });
            }
            Command::SetControlRoomState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("control_room_v1".to_string()),
                });
            }
            Command::SetSoundLibraryState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("sound_library_v1".to_string()),
                });
            }
            Command::SetExpressionMapStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("expression_maps_studio_v1".to_string()),
                });
            }
            Command::SetFilmScoringStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("film_scoring_v1".to_string()),
                });
            }
            Command::SetTuningSystemState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("tuning_system_v1".to_string()),
                });
            }
            Command::SetSpatialStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("spatial_studio_v1".to_string()),
                });
            }
            Command::SetInstrumentBuilderDocument { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("instrument_builder_v1".to_string()),
                });
            }
            Command::SetAdaptiveMusicStudioState { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("adaptive_music_v1".to_string()),
                });
            }
            Command::SetTimebase { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("timebase".to_string()),
                });
            }
            Command::SetLoopRegion { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "project".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("loop_region".to_string()),
                });
            }
            Command::AddTrack { track_id, .. }
            | Command::RemoveTrack { track_id }
            | Command::SetTrackParams { track_id, .. }
            | Command::SetTrackColor { track_id, .. }
            | Command::SetTrackOutput { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertTrackSend { track_id, send } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "send".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), send.id.get()),
                    path: None,
                });
            }
            Command::RemoveTrackSend { track_id, send_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "send".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), send_id.get()),
                    path: None,
                });
            }
            Command::ReplaceTrackPatch { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetPatchNodeParam {
                track_id,
                node_id,
                key,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetPatchNodeBypass {
                track_id, node_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::AddMidiClip {
                track_id, clip_id, ..
            }
            | Command::RemoveMidiClip { track_id, clip_id }
            | Command::MoveMidiClip {
                track_id, clip_id, ..
            }
            | Command::RenameMidiClip {
                track_id, clip_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
            }
            Command::SplitMidiClip {
                track_id,
                clip_id,
                right_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), right_clip_id.get()),
                    path: None,
                });
            }
            Command::DuplicateMidiClip {
                track_id,
                source_clip_id,
                new_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), source_clip_id.get()),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), new_clip_id.get()),
                    path: None,
                });
            }
            Command::AddMidiNote {
                track_id,
                clip_id,
                note,
            }
            | Command::UpdateMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "note".to_string(),
                    entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note.id.get()),
                    path: None,
                });
            }
            Command::RemoveMidiNote {
                track_id,
                clip_id,
                note_id,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "note".to_string(),
                    entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                    path: None,
                });
            }
            Command::AddBus { bus_id, .. }
            | Command::RemoveBus { bus_id }
            | Command::SetBusParams { bus_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
            }
            Command::ReplaceBusFx { bus_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetBusFxParam {
                bus_id,
                node_id,
                key,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetBusFxBypass {
                bus_id, node_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::ReplaceMasterFx { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: None,
                });
            }
            Command::SetMasterFxParam { node_id, key, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: Some(format!("nodes.{}.params.{}", node_id.get(), key.as_str())),
                });
            }
            Command::SetMasterFxBypass { node_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: Some(format!("nodes.{}.bypass", node_id.get())),
                });
            }
            Command::UpsertAutomationLane { lane } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_lane".to_string(),
                    entity_id: lane.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveAutomationLane { lane_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_lane".to_string(),
                    entity_id: lane_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertAutomationPoint { lane_id, point } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_point".to_string(),
                    entity_id: format!("{}:{}", lane_id.get(), point.id.get()),
                    path: None,
                });
            }
            Command::RemoveAutomationPoint { lane_id, point_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "automation_point".to_string(),
                    entity_id: format!("{}:{}", lane_id.get(), point_id.get()),
                    path: None,
                });
            }
            Command::UpsertModulator { modulator } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulator".to_string(),
                    entity_id: modulator.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveModulator { modulator_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulator".to_string(),
                    entity_id: modulator_id.get().to_string(),
                    path: None,
                });
            }
            Command::UpsertModulationRoute { route } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulation_route".to_string(),
                    entity_id: route.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveModulationRoute { route_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "modulation_route".to_string(),
                    entity_id: route_id.get().to_string(),
                    path: None,
                });
            }
            Command::SetTrackRecordArm { track_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some("record_arm".to_string()),
                });
            }
            Command::CommitRecordedMidiTake {
                track_id,
                new_clip_id,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), new_clip_id.get()),
                    path: None,
                });
            }
            Command::RegisterAudioAsset { asset } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_asset".to_string(),
                    entity_id: asset.id.get().to_string(),
                    path: None,
                });
            }
            Command::RemoveAudioAsset { asset_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_asset".to_string(),
                    entity_id: asset_id.get().to_string(),
                    path: None,
                });
            }
            Command::AddAudioClip { track_id, clip }
            | Command::UpdateAudioClip { track_id, clip } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip.id.get()),
                    path: None,
                });
            }
            Command::RemoveAudioClip { track_id, clip_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: None,
                });
            }
            Command::ApplyTempoWriteOp { .. } | Command::ApplyTempoWriteOps { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "tempo_map".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("tempo_points".to_string()),
                });
            }
            Command::ApplyTimeSignatureWriteOp { .. }
            | Command::ApplyTimeSignatureWriteOps { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "tempo_map".to_string(),
                    entity_id: "project".to_string(),
                    path: Some("time_signature_points".to_string()),
                });
            }
            Command::SetAudioClipStretchMode {
                track_id, clip_id, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: Some("stretch_mode".to_string()),
                });
            }
            Command::FreezeTrack { track_id, .. } | Command::UnfreezeTrack { track_id } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some("freeze_state".to_string()),
                });
            }
            Command::BounceTrackInPlace {
                options,
                rendered_clip,
                created_track,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: options.track_id.get().to_string(),
                    path: None,
                });
                let target_track_id = created_track
                    .as_ref()
                    .map(|track| track.id)
                    .unwrap_or(options.track_id);
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_clip".to_string(),
                    entity_id: format!("{}:{}", target_track_id.get(), rendered_clip.id.get()),
                    path: None,
                });
            }
            Command::CreateGroupBus {
                bus_id, members, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
                insert_group_members(&mut set, members);
            }
            Command::DissolveGroupBus { bus_id, .. }
            | Command::SetGroupBusMix { bus_id, .. }
            | Command::SetGroupBusMuteSolo { bus_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                });
            }
            Command::AssignGroupBusMembers {
                target_bus_id,
                members,
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: target_bus_id.get().to_string(),
                    path: None,
                });
                insert_group_members(&mut set, members);
            }
            Command::DetachGroupBusMembers { members, .. } => {
                insert_group_members(&mut set, members);
            }
            Command::ApplySessionCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "session_launcher".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyArrangerCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "arranger_track".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyFolderVcaCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "folder_vca".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyCompingCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "comping".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyStepSequencerCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "step_sequencer".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyMidiFxCommand { command } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "midi_fx".to_string(),
                    entity_id: command.track_id().get().to_string(),
                    path: None,
                });
            }
            Command::ApplyGroovePoolCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "groove_pool".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::ApplyAudioSlicingCommand { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_slicing".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
            }
            Command::CommitSessionToArrangement { plan } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "session_launcher".to_string(),
                    entity_id: "project".to_string(),
                    path: None,
                });
                for clip in &plan.midi_clips {
                    set.insert(ConflictEntityRef {
                        entity_kind: "track".to_string(),
                        entity_id: clip.track_id.get().to_string(),
                        path: None,
                    });
                }
                for clip in &plan.audio_clips {
                    set.insert(ConflictEntityRef {
                        entity_kind: "track".to_string(),
                        entity_id: clip.track_id.get().to_string(),
                        path: None,
                    });
                }
            }
            Command::FlattenCompToTrack { group_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "comping".to_string(),
                    entity_id: group_id.get().to_string(),
                    path: None,
                });
            }
            Command::BakeStepPatternToMidiClip { pattern_id, .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "step_sequencer".to_string(),
                    entity_id: pattern_id.get().to_string(),
                    path: None,
                });
            }
            Command::PrintMidiFxToClip {
                track_id, new_clip, ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "midi_fx".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), new_clip.id.get()),
                    path: None,
                });
            }
            Command::SliceAudioToDrumPad {
                source_track_id,
                source_clip_id,
                target_track_id,
                midi_clip,
                ..
            } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "audio_slicing".to_string(),
                    entity_id: format!("{}:{}", source_track_id.get(), source_clip_id.get()),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: target_track_id.get().to_string(),
                    path: None,
                });
                set.insert(ConflictEntityRef {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", target_track_id.get(), midi_clip.id.get()),
                    path: None,
                });
            }
            Command::ModFxStudio { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "mod_fx_studio".to_string(),
                    entity_id: crate::multitap_delay_mod_model::MODFX_EXTENSION_KEY.to_string(),
                    path: Some("extra_fields.multitap_bbd_mod_fx_v1".to_string()),
                });
            }
            Command::DrumTriggerStudio { .. } => {
                set.insert(ConflictEntityRef {
                    entity_kind: "drum_trigger_studio".to_string(),
                    entity_id: crate::drum_trigger_model::EXTRA_FIELD_KEY.to_string(),
                    path: Some("extra_fields.drum_trigger_studio_v1".to_string()),
                });
            }
        }
    }
    set.into_iter().collect()
}

fn insert_group_members(set: &mut BTreeSet<ConflictEntityRef>, members: &[GroupBusMember]) {
    for member in members {
        match member {
            GroupBusMember::Track(track_id) => {
                set.insert(ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some("output_target".to_string()),
                });
            }
            GroupBusMember::GroupBus(bus_id) => {
                set.insert(ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: Some("output_target".to_string()),
                });
            }
        }
    }
}
