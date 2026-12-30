use std::collections::BTreeMap;

use crate::acoustic_drum_studio_bridge::{
    store_project_acoustic_drum_optional, validate_acoustic_drum_studio_state,
};
use crate::adaptive_music_studio_bridge::{
    store_project_adaptive_music_optional, validate_adaptive_music_document,
};
use crate::analog_filterbank_studio_bridge::store_project_analog_filterbank_optional;
use crate::broadcast_loudness_studio_bridge::store_project_broadcast_loudness_optional;
use crate::control_room_studio_bridge::store_project_control_room_optional;
use crate::control_surface_studio_bridge::store_project_control_surface_optional;
use crate::diff::{ProjectDiff, compute_project_diff};
use crate::dj_stem_studio_bridge::store_project_dj_stem_optional;
use crate::electric_piano_studio_bridge::store_project_electric_piano_optional;
use crate::expression_map_studio_bridge::{
    store_project_expression_maps_optional, validate_expression_map_studio_state,
};
use crate::film_scoring_studio_bridge::{
    store_project_film_scoring_optional, validate_film_scoring_studio_state,
};
use crate::fm_additive_studio_bridge::store_project_fm_additive_optional;
use crate::freeze::TrackFreezeState;
use crate::guitar_tab_studio_bridge::{
    store_project_guitar_tab_optional, validate_guitar_tab_studio_state,
};
use crate::instrument_builder_studio_bridge::store_project_instrument_builder_optional;
use crate::midi_record::TrackRecordArm;
use crate::model::{BusTarget, MixerBus, Project, Track};
use crate::modular_patch_graph::{compile_patch_plan, store_project_modular_patch};
use crate::multiband_saturator_bridge::store_project_saturator_optional;
use crate::patch::{NodeRegistry, PatchGraph};
use crate::project_archive::store_project_archive_metadata;
use crate::session_studio_bridge::store_project_live_session_optional;
use crate::sound_library_studio_bridge::store_project_sound_library_optional;
use crate::spatial_reverb_model::store_project_spatial_reverb_optional;
use crate::tonewheel_organ_studio_bridge::store_project_organ_studio_optional;
use crate::tuning_studio_bridge::store_project_tuning_system_optional;

use super::apply_arrangement::apply_arrangement_command;
use super::command::{Command, Transaction};
use super::error::BusError;
use super::event::BusEvent;
use super::freeze_guard::guard_frozen_track_write;

pub(crate) fn apply_transaction_to_snapshot(
    base: &Project,
    tx: &Transaction,
    registry: &dyn NodeRegistry,
) -> Result<(Project, ProjectDiff), BusError> {
    let (working, diff, _) = apply_transaction_with_events(base, tx, registry)?;
    Ok((working, diff))
}

pub(crate) fn apply_transaction_with_events(
    base: &Project,
    tx: &Transaction,
    registry: &dyn NodeRegistry,
) -> Result<(Project, ProjectDiff, Vec<BusEvent>), BusError> {
    if tx.commands.is_empty() {
        return Err(BusError::EmptyTransaction);
    }

    let mut working = base.clone();
    working.id_allocator.ensure_above(tx.id.get())?;

    let mut events = Vec::new();
    for command in &tx.commands {
        apply_command(&mut working, command, &mut events)?;
    }

    working.validate(registry)?;
    validate_frozen_tracks(&working)?;
    let diff = compute_project_diff(base, &working);
    Ok((working, diff, events))
}

fn validate_frozen_tracks(project: &Project) -> Result<(), BusError> {
    for track in project.tracks.values() {
        if let TrackFreezeState::Frozen(meta) = &track.freeze_state {
            let asset = project
                .audio_assets
                .get(&meta.asset_id)
                .ok_or(BusError::AudioAssetNotFound(meta.asset_id))?;
            meta.validate_against_asset(asset)?;
        }
    }
    Ok(())
}

fn ensure_patch_ids(project: &mut Project, patch: &PatchGraph) -> Result<(), BusError> {
    for &node_id in patch.nodes.keys() {
        project.id_allocator.ensure_above(node_id.get())?;
    }
    for &edge_id in patch.edges.keys() {
        project.id_allocator.ensure_above(edge_id.get())?;
    }
    Ok(())
}

fn apply_command(
    project: &mut Project,
    command: &Command,
    events: &mut Vec<BusEvent>,
) -> Result<(), BusError> {
    guard_frozen_track_write(project, command)?;
    match command {
        Command::RenameProject { name } => {
            project.name = name.clone();
        }
        Command::SetProjectArchiveMetadata { metadata } => {
            store_project_archive_metadata(project, metadata)
                .map_err(|err| BusError::InvalidProjectArchiveMetadata(err.to_string()))?;
        }
        Command::SetModularPatch { patch } => {
            if let Some(patch_ref) = patch.as_deref() {
                compile_patch_plan(patch_ref)
                    .map_err(|err| BusError::InvalidModularPatch(err.to_string()))?;
            }
            store_project_modular_patch(project, patch.as_deref())
                .map_err(|err| BusError::InvalidModularPatch(err.to_string()))?;
        }
        Command::SetSpatialReverbState { state } => {
            let mut validated = state.as_deref().cloned();
            if let Some(ref mut reverb_state) = validated {
                reverb_state
                    .validate_and_clamp()
                    .map_err(|err| BusError::InvalidSpatialReverbState(err.to_string()))?;
            }
            store_project_spatial_reverb_optional(project, validated.as_ref())
                .map_err(|err| BusError::InvalidSpatialReverbState(err.to_string()))?;
        }
        Command::SetFmAdditiveState { state } => {
            if let Some(fm_state) = state.as_deref() {
                fm_state
                    .validate()
                    .map_err(|err| BusError::InvalidFmAdditiveState(err.to_string()))?;
            }
            store_project_fm_additive_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidFmAdditiveState(err.to_string()))?;
        }
        Command::SetDjStemState { state } => {
            if let Some(dj_state) = state.as_deref() {
                dj_state
                    .validate()
                    .map_err(|err| BusError::InvalidDjStemState(err.to_string()))?;
            }
            store_project_dj_stem_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidDjStemState(err.to_string()))?;
        }
        Command::SetMultibandSaturatorState { state } => {
            if let Some(saturator_state) = state {
                saturator_state
                    .validate()
                    .map_err(|err| BusError::InvalidMultibandSaturatorState(err.to_string()))?;
            }
            store_project_saturator_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidMultibandSaturatorState(err.to_string()))?;
        }
        Command::SetElectricPianoState { state } => {
            if let Some(epno_state) = state.as_deref() {
                epno_state
                    .validate()
                    .map_err(|err| BusError::InvalidElectricPianoState(err.to_string()))?;
            }
            store_project_electric_piano_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidElectricPianoState(err.to_string()))?;
        }
        Command::SetTonewheelOrganState { state } => {
            if let Some(organ_state) = state.as_deref() {
                organ_state
                    .validate()
                    .map_err(|err| BusError::InvalidTonewheelOrganState(err.to_string()))?;
            }
            store_project_organ_studio_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidTonewheelOrganState(err.to_string()))?;
        }
        Command::SetAnalogFilterbankState { state } => {
            if let Some(anafilt_state) = state.as_deref() {
                anafilt_state
                    .validate()
                    .map_err(|err| BusError::InvalidAnalogFilterbankState(err.to_string()))?;
            }
            store_project_analog_filterbank_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidAnalogFilterbankState(err.to_string()))?;
        }
        Command::SetAcousticDrumStudioState { state } => {
            if let Some(drum_state) = state {
                validate_acoustic_drum_studio_state(drum_state)
                    .map_err(|err| BusError::InvalidAcousticDrumStudioState(err.to_string()))?;
            }
            store_project_acoustic_drum_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidAcousticDrumStudioState(err.to_string()))?;
        }
        Command::SetControlSurfaceState { state } => {
            if let Some(surface_state) = state.as_deref() {
                surface_state
                    .validate()
                    .map_err(|err| BusError::InvalidControlSurfaceState(err.to_string()))?;
            }
            store_project_control_surface_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidControlSurfaceState(err.to_string()))?;
        }
        Command::SetBroadcastLoudnessConfig { config } => {
            if let Some(loudness_cfg) = config.as_deref() {
                loudness_cfg
                    .validate()
                    .map_err(|err| BusError::InvalidBroadcastLoudnessConfig(err.to_string()))?;
            }
            store_project_broadcast_loudness_optional(project, config.as_deref())
                .map_err(|err| BusError::InvalidBroadcastLoudnessConfig(err.to_string()))?;
        }
        Command::SetLiveSessionMatrixState { state } => {
            if let Some(session_state) = state.as_deref() {
                session_state
                    .validate()
                    .map_err(|err| BusError::InvalidLiveSessionState(err.to_string()))?;
            }
            store_project_live_session_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidLiveSessionState(err.to_string()))?;
        }
        Command::SetGuitarTabStudioState { state } => {
            if let Some(guitar_state) = state {
                validate_guitar_tab_studio_state(guitar_state)
                    .map_err(|err| BusError::InvalidGuitarTabStudioState(err.to_string()))?;
            }
            store_project_guitar_tab_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidGuitarTabStudioState(err.to_string()))?;
        }
        Command::SetControlRoomState { state } => {
            if let Some(cr_state) = state.as_deref() {
                cr_state
                    .validate()
                    .map_err(|err| BusError::InvalidControlRoomState(err.to_string()))?;
            }
            store_project_control_room_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidControlRoomState(err.to_string()))?;
        }
        Command::SetSoundLibraryState { state } => {
            if let Some(lib_state) = state.as_deref() {
                lib_state
                    .validate()
                    .map_err(|err| BusError::InvalidSoundLibraryState(err.to_string()))?;
            }
            store_project_sound_library_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidSoundLibraryState(err.to_string()))?;
        }
        Command::SetExpressionMapStudioState { state } => {
            if let Some(expmap_state) = state {
                validate_expression_map_studio_state(expmap_state)
                    .map_err(|err| BusError::InvalidExpressionMapStudioState(err.to_string()))?;
            }
            store_project_expression_maps_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidExpressionMapStudioState(err.to_string()))?;
        }
        Command::SetFilmScoringStudioState { state } => {
            if let Some(film_state) = state {
                validate_film_scoring_studio_state(film_state)
                    .map_err(|err| BusError::InvalidFilmScoringStudioState(err.to_string()))?;
            }
            store_project_film_scoring_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidFilmScoringStudioState(err.to_string()))?;
        }
        Command::SetTuningSystemState { state } => {
            if let Some(tuning_state) = state.as_deref() {
                tuning_state
                    .validate()
                    .map_err(|err| BusError::InvalidTuningSystemState(err.to_string()))?;
            }
            store_project_tuning_system_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidTuningSystemState(err.to_string()))?;
        }
        Command::SetSpatialStudioState { state } => {
            if let Some(spatial_state) = state.as_deref() {
                crate::spatial_bed_model::validate_spatial_studio_state(spatial_state)
                    .map_err(|err| BusError::InvalidSpatialStudioState(err.to_string()))?;
            }
            let _ = crate::spatial_studio_bridge::store_project_spatial_studio_optional(
                project,
                state.as_deref(),
            )
            .map_err(|err| BusError::InvalidSpatialStudioState(err.to_string()))?;
        }
        Command::SetInstrumentBuilderDocument { document } => {
            if let Some(doc) = document.as_deref() {
                doc.validate()
                    .map_err(|err| BusError::InvalidInstrumentBuilderDocument(err.to_string()))?;
            }
            store_project_instrument_builder_optional(project, document.as_deref())
                .map_err(|err| BusError::InvalidInstrumentBuilderDocument(err.to_string()))?;
        }
        Command::SetAdaptiveMusicStudioState { state } => {
            if let Some(adaptive_doc) = state {
                validate_adaptive_music_document(adaptive_doc)
                    .map_err(|err| BusError::InvalidAdaptiveMusicStudioState(err.to_string()))?;
            }
            store_project_adaptive_music_optional(project, state.as_deref())
                .map_err(|err| BusError::InvalidAdaptiveMusicStudioState(err.to_string()))?;
        }
        Command::SetTimebase { timebase } => {
            project.timebase = *timebase;
        }
        Command::SetLoopRegion { enabled, range } => {
            project.loop_enabled = *enabled;
            project.loop_region = *range;
        }
        Command::AddTrack {
            track_id,
            name,
            gain_db,
            pan,
            patch,
        } => {
            if project.tracks.contains_key(track_id) {
                return Err(BusError::DuplicateTrackId(*track_id));
            }
            project.id_allocator.ensure_above(track_id.get())?;
            ensure_patch_ids(project, patch)?;
            project.tracks.insert(
                *track_id,
                Track {
                    id: *track_id,
                    name: name.clone(),
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    color_index: 0,
                    output_target: BusTarget::Master,
                    sends: BTreeMap::new(),
                    record_arm: TrackRecordArm::default(),
                    patch: patch.clone(),
                    clips: BTreeMap::new(),
                    audio_clips: BTreeMap::new(),
                    freeze_state: TrackFreezeState::Unfrozen,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveTrack { track_id } => {
            project
                .tracks
                .remove(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
        }
        Command::SetTrackParams {
            track_id,
            name,
            mute,
            solo,
            gain_db,
            pan,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            if let Some(name) = name {
                track.name = name.clone();
            }
            if let Some(mute) = mute {
                track.mute = *mute;
            }
            if let Some(solo) = solo {
                track.solo = *solo;
            }
            if let Some(gain_db) = gain_db {
                track.gain_db = *gain_db;
            }
            if let Some(pan) = pan {
                track.pan = *pan;
            }
        }
        Command::SetTrackColor {
            track_id,
            color_index,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.color_index = *color_index;
        }
        Command::SetTrackOutput {
            track_id,
            output_target,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.output_target = *output_target;
        }
        Command::UpsertTrackSend { track_id, send } => {
            project.id_allocator.ensure_above(send.id.get())?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.sends.insert(send.id, send.clone());
        }
        Command::RemoveTrackSend { track_id, send_id } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.sends.remove(send_id).ok_or(BusError::SendNotFound {
                track_id: *track_id,
                send_id: *send_id,
            })?;
        }
        Command::ReplaceTrackPatch { track_id, patch } => {
            ensure_patch_ids(project, patch)?;
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.patch = patch.clone();
        }
        Command::SetPatchNodeParam {
            track_id,
            node_id,
            key,
            value,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetPatchNodeBypass {
            track_id,
            node_id,
            bypass,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            let node = track
                .patch
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                })?;
            node.bypass = *bypass;
        }
        Command::AddBus {
            bus_id,
            name,
            kind,
            gain_db,
            pan,
            output_target,
            fx_chain,
        } => {
            if project.buses.contains_key(bus_id) {
                return Err(BusError::DuplicateBusId(*bus_id));
            }
            project.id_allocator.ensure_above(bus_id.get())?;
            ensure_patch_ids(project, fx_chain)?;
            project.buses.insert(
                *bus_id,
                MixerBus {
                    id: *bus_id,
                    name: name.clone(),
                    kind: *kind,
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    output_target: *output_target,
                    fx_chain: fx_chain.clone(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Command::RemoveBus { bus_id } => {
            if !project.buses.contains_key(bus_id) {
                return Err(BusError::BusNotFound(*bus_id));
            }
            let referenced_by_track = project.tracks.values().any(|track| {
                track.output_target == BusTarget::Bus(*bus_id)
                    || track.sends.values().any(|send| send.target_bus == *bus_id)
            });
            let referenced_by_bus = project.buses.iter().any(|(other_id, bus)| {
                other_id != bus_id && bus.output_target == BusTarget::Bus(*bus_id)
            });
            if referenced_by_track || referenced_by_bus {
                return Err(BusError::BusInUse(*bus_id));
            }
            project.buses.remove(bus_id);
            project.group_bus_meta.remove(bus_id);
        }
        Command::SetBusParams {
            bus_id,
            name,
            mute,
            solo,
            gain_db,
            pan,
            output_target,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            if let Some(name) = name {
                bus.name = name.clone();
            }
            if let Some(mute) = mute {
                bus.mute = *mute;
            }
            if let Some(solo) = solo {
                bus.solo = *solo;
            }
            if let Some(gain_db) = gain_db {
                bus.gain_db = *gain_db;
            }
            if let Some(pan) = pan {
                bus.pan = *pan;
            }
            if let Some(output_target) = output_target {
                bus.output_target = *output_target;
            }
        }
        Command::ReplaceBusFx { bus_id, fx_chain } => {
            ensure_patch_ids(project, fx_chain)?;
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            bus.fx_chain = fx_chain.clone();
        }
        Command::SetBusFxParam {
            bus_id,
            node_id,
            key,
            value,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            let node =
                bus.fx_chain
                    .nodes
                    .get_mut(node_id)
                    .ok_or(BusError::BusPatchNodeNotFound {
                        bus_id: *bus_id,
                        node_id: *node_id,
                    })?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetBusFxBypass {
            bus_id,
            node_id,
            bypass,
        } => {
            let bus = project
                .buses
                .get_mut(bus_id)
                .ok_or(BusError::BusNotFound(*bus_id))?;
            let node =
                bus.fx_chain
                    .nodes
                    .get_mut(node_id)
                    .ok_or(BusError::BusPatchNodeNotFound {
                        bus_id: *bus_id,
                        node_id: *node_id,
                    })?;
            node.bypass = *bypass;
        }
        Command::ReplaceMasterFx { master_fx } => {
            if let Some(graph) = master_fx {
                ensure_patch_ids(project, graph)?;
            }
            project.master_fx = master_fx.clone();
        }
        Command::SetMasterFxParam {
            node_id,
            key,
            value,
        } => {
            let master_fx = project.master_fx.as_mut().ok_or(BusError::MasterFxNotSet)?;
            let node = master_fx
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::MasterFxNodeNotFound(*node_id))?;
            node.params.insert(key.clone(), value.clone());
        }
        Command::SetMasterFxBypass { node_id, bypass } => {
            let master_fx = project.master_fx.as_mut().ok_or(BusError::MasterFxNotSet)?;
            let node = master_fx
                .nodes
                .get_mut(node_id)
                .ok_or(BusError::MasterFxNodeNotFound(*node_id))?;
            node.bypass = *bypass;
        }
        Command::UpsertAutomationLane { lane } => {
            project.id_allocator.ensure_above(lane.id.get())?;
            for &point_id in lane.points.keys() {
                project.id_allocator.ensure_above(point_id.get())?;
            }
            project.automation_lanes.insert(lane.id, lane.clone());
        }
        Command::RemoveAutomationLane { lane_id } => {
            project
                .automation_lanes
                .remove(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
        }
        Command::UpsertAutomationPoint { lane_id, point } => {
            project.id_allocator.ensure_above(point.id.get())?;
            let lane = project
                .automation_lanes
                .get_mut(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
            lane.points.insert(point.id, point.clone());
        }
        Command::RemoveAutomationPoint { lane_id, point_id } => {
            let lane = project
                .automation_lanes
                .get_mut(lane_id)
                .ok_or(BusError::AutomationLaneNotFound(*lane_id))?;
            lane.points
                .remove(point_id)
                .ok_or(BusError::AutomationPointNotFound {
                    lane_id: *lane_id,
                    point_id: *point_id,
                })?;
        }
        Command::UpsertModulator { modulator } => {
            project.id_allocator.ensure_above(modulator.id.get())?;
            project.modulators.insert(modulator.id, modulator.clone());
        }
        Command::RemoveModulator { modulator_id } => {
            if !project.modulators.contains_key(modulator_id) {
                return Err(BusError::ModulatorNotFound(*modulator_id));
            }
            let in_use = project
                .modulation_routes
                .values()
                .any(|route| route.source_id == *modulator_id);
            if in_use {
                return Err(BusError::ModulatorInUse(*modulator_id));
            }
            project.modulators.remove(modulator_id);
        }
        Command::UpsertModulationRoute { route } => {
            project.id_allocator.ensure_above(route.id.get())?;
            project.modulation_routes.insert(route.id, route.clone());
        }
        Command::RemoveModulationRoute { route_id } => {
            project
                .modulation_routes
                .remove(route_id)
                .ok_or(BusError::ModulationRouteNotFound(*route_id))?;
        }
        Command::SetTrackRecordArm {
            track_id,
            record_arm,
        } => {
            let track = project
                .tracks
                .get_mut(track_id)
                .ok_or(BusError::TrackNotFound(*track_id))?;
            track.record_arm = record_arm.clone();
        }
        Command::ModFxStudio { command } => {
            let _ = crate::multitap_mod_fx_studio_bridge::apply_mod_fx_command_to_project(
                project, command,
            )
            .map_err(|err| BusError::ModFxStudio(err.to_string()))?;
        }
        Command::DrumTriggerStudio { command } => {
            let _ = crate::drum_trigger_studio_bridge::apply_drum_trigger_command_to_project(
                project, command,
            )
            .map_err(|err| BusError::DrumTriggerStudio(err.to_string()))?;
        }
        other => apply_arrangement_command(project, other, events)?,
    }
    Ok(())
}
