use std::collections::{BTreeMap, BTreeSet};

use crate::bus::{Command, ConflictEntityRef};
use crate::group_bus::GroupBusMember;
use crate::id::{
    AudioAssetId, AutomationLaneId, BusId, ModulationRouteId, ModulatorId, PatchNodeId, SendId,
    TrackId,
};
use crate::model::{Project, Track};
use crate::patch::PatchGraph;
use crate::timebase::{Tick, TickRange};

use super::types::{RebaseConflictReport, SandboxConflict, SandboxConflictKind};

#[derive(Debug, Default, Clone)]
pub(crate) struct TouchedFootprint {
    pub(crate) project_metadata: BTreeSet<&'static str>,
    pub(crate) track_lifecycle: BTreeSet<TrackId>,
    pub(crate) track_params: BTreeSet<TrackId>,
    pub(crate) track_regions: BTreeMap<TrackId, Vec<TickRange>>,
    pub(crate) track_whole_region: BTreeSet<TrackId>,
    pub(crate) track_patch_whole: BTreeSet<TrackId>,
    pub(crate) track_patch_nodes: BTreeSet<(TrackId, PatchNodeId)>,
    pub(crate) track_sends: BTreeSet<(TrackId, SendId)>,
    pub(crate) bus_lifecycle: BTreeSet<BusId>,
    pub(crate) bus_params: BTreeSet<BusId>,
    pub(crate) bus_fx_whole: BTreeSet<BusId>,
    pub(crate) bus_fx_nodes: BTreeSet<(BusId, PatchNodeId)>,
    pub(crate) master_fx_whole: bool,
    pub(crate) master_fx_nodes: BTreeSet<PatchNodeId>,
    pub(crate) automation_lanes: BTreeSet<AutomationLaneId>,
    pub(crate) modulators: BTreeSet<ModulatorId>,
    pub(crate) modulation_routes: BTreeSet<ModulationRouteId>,
    pub(crate) audio_assets: BTreeSet<AudioAssetId>,
    pub(crate) created_entity_keys: BTreeSet<(String, String)>,
}

impl TouchedFootprint {
    fn add_track_region(&mut self, track_id: TrackId, range: Option<TickRange>) {
        match range {
            Some(r) => self.track_regions.entry(track_id).or_default().push(r),
            None => {
                self.track_whole_region.insert(track_id);
            }
        }
    }

    fn touches_track_anything(&self, track_id: TrackId) -> bool {
        self.track_lifecycle.contains(&track_id)
            || self.track_params.contains(&track_id)
            || self.track_whole_region.contains(&track_id)
            || self.track_regions.contains_key(&track_id)
            || self.track_patch_whole.contains(&track_id)
            || self
                .track_patch_nodes
                .iter()
                .any(|(tid, _)| *tid == track_id)
            || self.track_sends.iter().any(|(tid, _)| *tid == track_id)
    }

    fn touches_bus_anything(&self, bus_id: BusId) -> bool {
        self.bus_lifecycle.contains(&bus_id)
            || self.bus_params.contains(&bus_id)
            || self.bus_fx_whole.contains(&bus_id)
            || self.bus_fx_nodes.iter().any(|(bid, _)| *bid == bus_id)
    }
}

pub(crate) fn extract_project_delta_footprint(
    baseline: &Project,
    current: &Project,
) -> TouchedFootprint {
    let mut fp = TouchedFootprint::default();

    if baseline.name != current.name {
        fp.project_metadata.insert("name");
    }
    if baseline.timebase != current.timebase {
        fp.project_metadata.insert("timebase");
    }
    if baseline.tempo_map != current.tempo_map {
        fp.project_metadata.insert("tempo_map");
    }
    if baseline.loop_enabled != current.loop_enabled || baseline.loop_region != current.loop_region
    {
        fp.project_metadata.insert("loop_region");
    }

    for (&track_id, base_track) in &baseline.tracks {
        match current.tracks.get(&track_id) {
            None => {
                fp.track_lifecycle.insert(track_id);
            }
            Some(cur_track) => {
                diff_track_into_footprint(track_id, base_track, cur_track, &mut fp);
            }
        }
    }
    for (&track_id, cur_track) in &current.tracks {
        if !baseline.tracks.contains_key(&track_id) {
            fp.track_lifecycle.insert(track_id);
            fp.created_entity_keys
                .insert(("track".to_string(), track_id.get().to_string()));
            for &clip_id in cur_track.clips.keys() {
                fp.created_entity_keys.insert((
                    "clip".to_string(),
                    format!("{}:{}", track_id.get(), clip_id.get()),
                ));
            }
            for &clip_id in cur_track.audio_clips.keys() {
                fp.created_entity_keys.insert((
                    "audio_clip".to_string(),
                    format!("{}:{}", track_id.get(), clip_id.get()),
                ));
            }
        }
    }

    for (&bus_id, base_bus) in &baseline.buses {
        match current.buses.get(&bus_id) {
            None => {
                fp.bus_lifecycle.insert(bus_id);
            }
            Some(cur_bus) => {
                if base_bus.name != cur_bus.name
                    || base_bus.kind != cur_bus.kind
                    || base_bus.mute != cur_bus.mute
                    || base_bus.solo != cur_bus.solo
                    || base_bus.gain_db != cur_bus.gain_db
                    || base_bus.pan != cur_bus.pan
                    || base_bus.output_target != cur_bus.output_target
                    || baseline.group_bus_meta.get(&bus_id) != current.group_bus_meta.get(&bus_id)
                {
                    fp.bus_params.insert(bus_id);
                }
                diff_patch_graph_bus(bus_id, &base_bus.fx_chain, &cur_bus.fx_chain, &mut fp);
            }
        }
    }
    for &bus_id in current.buses.keys() {
        if !baseline.buses.contains_key(&bus_id) {
            fp.bus_lifecycle.insert(bus_id);
            fp.created_entity_keys
                .insert(("bus".to_string(), bus_id.get().to_string()));
        }
    }

    match (&baseline.master_fx, &current.master_fx) {
        (None, None) => {}
        (Some(base_fx), Some(cur_fx)) => {
            diff_patch_graph_master(base_fx, cur_fx, &mut fp);
        }
        _ => {
            fp.master_fx_whole = true;
        }
    }

    diff_map_keys(
        &baseline.automation_lanes,
        &current.automation_lanes,
        &mut fp.automation_lanes,
        &mut fp.created_entity_keys,
        "automation_lane",
        |id| id.get().to_string(),
    );
    diff_map_keys(
        &baseline.modulators,
        &current.modulators,
        &mut fp.modulators,
        &mut fp.created_entity_keys,
        "modulator",
        |id| id.get().to_string(),
    );
    diff_map_keys(
        &baseline.modulation_routes,
        &current.modulation_routes,
        &mut fp.modulation_routes,
        &mut fp.created_entity_keys,
        "modulation_route",
        |id| id.get().to_string(),
    );
    diff_map_keys(
        &baseline.audio_assets,
        &current.audio_assets,
        &mut fp.audio_assets,
        &mut fp.created_entity_keys,
        "audio_asset",
        |id| id.get().to_string(),
    );

    fp
}

fn diff_track_into_footprint(
    track_id: TrackId,
    base: &Track,
    cur: &Track,
    fp: &mut TouchedFootprint,
) {
    if base.freeze_state != cur.freeze_state {
        fp.track_lifecycle.insert(track_id);
    }
    if base.name != cur.name
        || base.mute != cur.mute
        || base.solo != cur.solo
        || base.gain_db != cur.gain_db
        || base.pan != cur.pan
        || base.color_index != cur.color_index
        || base.output_target != cur.output_target
        || base.record_arm != cur.record_arm
    {
        fp.track_params.insert(track_id);
    }

    for (&send_id, base_send) in &base.sends {
        if cur.sends.get(&send_id) != Some(base_send) {
            fp.track_sends.insert((track_id, send_id));
        }
    }
    for &send_id in cur.sends.keys() {
        if !base.sends.contains_key(&send_id) {
            fp.track_sends.insert((track_id, send_id));
            fp.created_entity_keys.insert((
                "send".to_string(),
                format!("{}:{}", track_id.get(), send_id.get()),
            ));
        }
    }

    diff_patch_graph_track(track_id, &base.patch, &cur.patch, fp);

    for (&clip_id, base_clip) in &base.clips {
        match cur.clips.get(&clip_id) {
            None => {
                fp.add_track_region(track_id, base_clip.tick_range().ok());
            }
            Some(cur_clip) if cur_clip != base_clip => {
                fp.add_track_region(track_id, base_clip.tick_range().ok());
                fp.add_track_region(track_id, cur_clip.tick_range().ok());
                for &note_id in cur_clip.notes.keys() {
                    if !base_clip.notes.contains_key(&note_id) {
                        fp.created_entity_keys.insert((
                            "note".to_string(),
                            format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                        ));
                    }
                }
            }
            Some(_) => {}
        }
    }
    for (&clip_id, cur_clip) in &cur.clips {
        if !base.clips.contains_key(&clip_id) {
            fp.add_track_region(track_id, cur_clip.tick_range().ok());
            fp.created_entity_keys.insert((
                "clip".to_string(),
                format!("{}:{}", track_id.get(), clip_id.get()),
            ));
            for &note_id in cur_clip.notes.keys() {
                fp.created_entity_keys.insert((
                    "note".to_string(),
                    format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                ));
            }
        }
    }

    for (&clip_id, base_clip) in &base.audio_clips {
        match cur.audio_clips.get(&clip_id) {
            None => {
                fp.add_track_region(
                    track_id,
                    TickRange::from_start_and_duration(base_clip.start, base_clip.duration).ok(),
                );
            }
            Some(cur_clip) if cur_clip != base_clip => {
                fp.add_track_region(
                    track_id,
                    TickRange::from_start_and_duration(base_clip.start, base_clip.duration).ok(),
                );
                fp.add_track_region(
                    track_id,
                    TickRange::from_start_and_duration(cur_clip.start, cur_clip.duration).ok(),
                );
            }
            Some(_) => {}
        }
    }
    for (&clip_id, cur_clip) in &cur.audio_clips {
        if !base.audio_clips.contains_key(&clip_id) {
            fp.add_track_region(
                track_id,
                TickRange::from_start_and_duration(cur_clip.start, cur_clip.duration).ok(),
            );
            fp.created_entity_keys.insert((
                "audio_clip".to_string(),
                format!("{}:{}", track_id.get(), clip_id.get()),
            ));
        }
    }
}

fn diff_patch_graph_track(
    track_id: TrackId,
    base: &PatchGraph,
    cur: &PatchGraph,
    fp: &mut TouchedFootprint,
) {
    if base == cur {
        return;
    }
    if base.edges != cur.edges || base.nodes.len() != cur.nodes.len() {
        fp.track_patch_whole.insert(track_id);
        return;
    }
    for (&node_id, base_node) in &base.nodes {
        match cur.nodes.get(&node_id) {
            Some(cur_node) if cur_node.kind == base_node.kind => {
                if cur_node != base_node {
                    fp.track_patch_nodes.insert((track_id, node_id));
                }
            }
            _ => {
                fp.track_patch_whole.insert(track_id);
                return;
            }
        }
    }
}

fn diff_patch_graph_bus(
    bus_id: BusId,
    base: &PatchGraph,
    cur: &PatchGraph,
    fp: &mut TouchedFootprint,
) {
    if base == cur {
        return;
    }
    if base.edges != cur.edges || base.nodes.len() != cur.nodes.len() {
        fp.bus_fx_whole.insert(bus_id);
        return;
    }
    for (&node_id, base_node) in &base.nodes {
        match cur.nodes.get(&node_id) {
            Some(cur_node) if cur_node.kind == base_node.kind => {
                if cur_node != base_node {
                    fp.bus_fx_nodes.insert((bus_id, node_id));
                }
            }
            _ => {
                fp.bus_fx_whole.insert(bus_id);
                return;
            }
        }
    }
}

fn diff_patch_graph_master(base: &PatchGraph, cur: &PatchGraph, fp: &mut TouchedFootprint) {
    if base == cur {
        return;
    }
    if base.edges != cur.edges || base.nodes.len() != cur.nodes.len() {
        fp.master_fx_whole = true;
        return;
    }
    for (&node_id, base_node) in &base.nodes {
        match cur.nodes.get(&node_id) {
            Some(cur_node) if cur_node.kind == base_node.kind => {
                if cur_node != base_node {
                    fp.master_fx_nodes.insert(node_id);
                }
            }
            _ => {
                fp.master_fx_whole = true;
                return;
            }
        }
    }
}

fn diff_map_keys<K, V, F>(
    base: &BTreeMap<K, V>,
    cur: &BTreeMap<K, V>,
    touched: &mut BTreeSet<K>,
    created_keys: &mut BTreeSet<(String, String)>,
    kind: &str,
    fmt_id: F,
) where
    K: Ord + Copy,
    V: PartialEq,
    F: Fn(K) -> String,
{
    for (&k, base_v) in base {
        if cur.get(&k) != Some(base_v) {
            touched.insert(k);
        }
    }
    for &k in cur.keys() {
        if !base.contains_key(&k) {
            touched.insert(k);
            created_keys.insert((kind.to_string(), fmt_id(k)));
        }
    }
}

pub(crate) fn extract_commands_footprint(
    baseline: &Project,
    commands: &[Command],
) -> TouchedFootprint {
    let mut fp = TouchedFootprint::default();
    let mut known_clip_ranges: BTreeMap<(TrackId, crate::id::ClipId), TickRange> = BTreeMap::new();
    for (&track_id, track) in &baseline.tracks {
        for (&clip_id, clip) in &track.clips {
            if let Ok(range) = clip.tick_range() {
                known_clip_ranges.insert((track_id, clip_id), range);
            }
        }
    }

    for command in commands {
        match command {
            Command::RenameProject { .. } => {
                fp.project_metadata.insert("name");
            }
            Command::SetProjectArchiveMetadata { .. } => {
                fp.project_metadata.insert("archive_metadata");
            }
            Command::SetModularPatch { .. } => {
                fp.project_metadata.insert("modular_cv_v1");
            }
            Command::SetSpatialReverbState { .. } => {
                fp.project_metadata.insert("spatial_reverb_v1");
            }
            Command::SetFmAdditiveState { .. } => {
                fp.project_metadata.insert("fm_additive_synth_v1");
            }
            Command::SetDjStemState { .. } => {
                fp.project_metadata.insert("dj_stem_performance_v1");
            }
            Command::SetMultibandSaturatorState { .. } => {
                fp.project_metadata
                    .insert("multiband_harmonic_saturator_v1");
            }
            Command::SetElectricPianoState { .. } => {
                fp.project_metadata.insert("electric_piano_studio_v1");
            }
            Command::SetTonewheelOrganState { .. } => {
                fp.project_metadata.insert("tonewheel_organ_rotary_v1");
            }
            Command::SetAnalogFilterbankState { .. } => {
                fp.project_metadata.insert("analog_filterbank_studio_v1");
            }
            Command::SetAcousticDrumStudioState { .. } => {
                fp.project_metadata.insert("acoustic_drum_studio_v1");
            }
            Command::SetControlSurfaceState { .. } => {
                fp.project_metadata.insert("control_surface_v1");
            }
            Command::SetBroadcastLoudnessConfig { .. } => {
                fp.project_metadata.insert("broadcast_loudness_qc_v1");
            }
            Command::SetLiveSessionMatrixState { .. } => {
                fp.project_metadata.insert("live_session_launcher_v1");
            }
            Command::SetGuitarTabStudioState { .. } => {
                fp.project_metadata.insert("guitar_tab_studio_v1");
            }
            Command::SetControlRoomState { .. } => {
                fp.project_metadata.insert("control_room_v1");
            }
            Command::SetSoundLibraryState { .. } => {
                fp.project_metadata.insert("sound_library_v1");
            }
            Command::SetExpressionMapStudioState { .. } => {
                fp.project_metadata.insert("expression_maps_studio_v1");
            }
            Command::SetFilmScoringStudioState { .. } => {
                fp.project_metadata.insert("film_scoring_v1");
            }
            Command::SetTuningSystemState { .. } => {
                fp.project_metadata.insert("tuning_system_v1");
            }
            Command::SetSpatialStudioState { .. } => {
                fp.project_metadata.insert("spatial_studio_v1");
            }
            Command::SetInstrumentBuilderDocument { .. } => {
                fp.project_metadata.insert("instrument_builder_v1");
            }
            Command::SetAdaptiveMusicStudioState { .. } => {
                fp.project_metadata.insert("adaptive_music_v1");
            }
            Command::SetTimebase { .. } => {
                fp.project_metadata.insert("timebase");
            }
            Command::SetLoopRegion { .. } => {
                fp.project_metadata.insert("loop_region");
            }
            Command::ApplyTempoWriteOp { .. }
            | Command::ApplyTempoWriteOps { .. }
            | Command::ApplyTimeSignatureWriteOp { .. }
            | Command::ApplyTimeSignatureWriteOps { .. } => {
                fp.project_metadata.insert("tempo_map");
            }
            Command::AddTrack { track_id, .. } => {
                fp.track_lifecycle.insert(*track_id);
                fp.created_entity_keys
                    .insert(("track".to_string(), track_id.get().to_string()));
            }
            Command::RemoveTrack { track_id }
            | Command::FreezeTrack { track_id, .. }
            | Command::UnfreezeTrack { track_id } => {
                fp.track_lifecycle.insert(*track_id);
            }
            Command::SetTrackParams { track_id, .. }
            | Command::SetTrackColor { track_id, .. }
            | Command::SetTrackOutput { track_id, .. }
            | Command::SetTrackRecordArm { track_id, .. } => {
                fp.track_params.insert(*track_id);
            }
            Command::UpsertTrackSend { track_id, send } => {
                fp.track_sends.insert((*track_id, send.id));
                if !baseline
                    .tracks
                    .get(track_id)
                    .is_some_and(|track| track.sends.contains_key(&send.id))
                {
                    fp.created_entity_keys.insert((
                        "send".to_string(),
                        format!("{}:{}", track_id.get(), send.id.get()),
                    ));
                }
            }
            Command::RemoveTrackSend { track_id, send_id } => {
                fp.track_sends.insert((*track_id, *send_id));
            }
            Command::ReplaceTrackPatch { track_id, .. } => {
                fp.track_patch_whole.insert(*track_id);
            }
            Command::SetPatchNodeParam {
                track_id, node_id, ..
            }
            | Command::SetPatchNodeBypass {
                track_id, node_id, ..
            } => {
                fp.track_patch_nodes.insert((*track_id, *node_id));
            }
            Command::AddMidiClip {
                track_id,
                clip_id,
                start,
                duration,
                ..
            } => {
                let range = TickRange::from_start_and_duration(*start, *duration).ok();
                if let Some(r) = range {
                    known_clip_ranges.insert((*track_id, *clip_id), r);
                }
                fp.add_track_region(*track_id, range);
                fp.created_entity_keys.insert((
                    "clip".to_string(),
                    format!("{}:{}", track_id.get(), clip_id.get()),
                ));
            }
            Command::RemoveMidiClip { track_id, clip_id }
            | Command::RenameMidiClip {
                track_id, clip_id, ..
            } => {
                let range = known_clip_ranges.get(&(*track_id, *clip_id)).copied();
                fp.add_track_region(*track_id, range);
            }
            Command::MoveMidiClip {
                track_id,
                clip_id,
                start,
                duration,
            } => {
                let old_range = known_clip_ranges.get(&(*track_id, *clip_id)).copied();
                fp.add_track_region(*track_id, old_range);
                let new_range = TickRange::from_start_and_duration(*start, *duration).ok();
                if let Some(r) = new_range {
                    known_clip_ranges.insert((*track_id, *clip_id), r);
                }
                fp.add_track_region(*track_id, new_range);
            }
            Command::SplitMidiClip {
                track_id,
                clip_id,
                right_clip_id,
                split_note_ids,
                ..
            } => {
                let range = known_clip_ranges.get(&(*track_id, *clip_id)).copied();
                fp.add_track_region(*track_id, range);
                fp.created_entity_keys.insert((
                    "clip".to_string(),
                    format!("{}:{}", track_id.get(), right_clip_id.get()),
                ));
                for &new_note_id in split_note_ids.values() {
                    fp.created_entity_keys.insert((
                        "note".to_string(),
                        format!(
                            "{}:{}:{}",
                            track_id.get(),
                            right_clip_id.get(),
                            new_note_id.get()
                        ),
                    ));
                }
            }
            Command::DuplicateMidiClip {
                track_id,
                source_clip_id,
                new_clip_id,
                target_start,
                note_id_map,
            } => {
                let src_range = known_clip_ranges
                    .get(&(*track_id, *source_clip_id))
                    .copied();
                let dst_range = src_range.and_then(|r| {
                    let dur = r.duration().ok()?;
                    TickRange::from_start_and_duration(*target_start, dur).ok()
                });
                if let Some(r) = dst_range {
                    known_clip_ranges.insert((*track_id, *new_clip_id), r);
                }
                fp.add_track_region(*track_id, dst_range);
                fp.created_entity_keys.insert((
                    "clip".to_string(),
                    format!("{}:{}", track_id.get(), new_clip_id.get()),
                ));
                for &new_note_id in note_id_map.values() {
                    fp.created_entity_keys.insert((
                        "note".to_string(),
                        format!(
                            "{}:{}:{}",
                            track_id.get(),
                            new_clip_id.get(),
                            new_note_id.get()
                        ),
                    ));
                }
            }
            Command::AddMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                let range = known_clip_ranges
                    .get(&(*track_id, *clip_id))
                    .and_then(|clip_range| {
                        let abs_start = clip_range
                            .start()
                            .get()
                            .checked_add(note.start_offset.get())?;
                        TickRange::from_start_and_duration(Tick::new(abs_start), note.duration).ok()
                    });
                fp.add_track_region(*track_id, range);
                fp.created_entity_keys.insert((
                    "note".to_string(),
                    format!("{}:{}:{}", track_id.get(), clip_id.get(), note.id.get()),
                ));
            }
            Command::UpdateMidiNote {
                track_id,
                clip_id,
                note,
            } => {
                let range = known_clip_ranges
                    .get(&(*track_id, *clip_id))
                    .and_then(|clip_range| {
                        let abs_start = clip_range
                            .start()
                            .get()
                            .checked_add(note.start_offset.get())?;
                        TickRange::from_start_and_duration(Tick::new(abs_start), note.duration).ok()
                    });
                fp.add_track_region(*track_id, range);
            }
            Command::RemoveMidiNote {
                track_id,
                clip_id,
                note_id,
            } => {
                let range = baseline
                    .tracks
                    .get(track_id)
                    .and_then(|track| track.clips.get(clip_id))
                    .and_then(|clip| {
                        let note = clip.notes.get(note_id)?;
                        let abs_start = clip.start.get().checked_add(note.start_offset.get())?;
                        TickRange::from_start_and_duration(Tick::new(abs_start), note.duration).ok()
                    })
                    .or_else(|| known_clip_ranges.get(&(*track_id, *clip_id)).copied());
                fp.add_track_region(*track_id, range);
            }
            Command::CommitRecordedMidiTake {
                track_id,
                take_range,
                new_clip_id,
                allocated_note_ids,
                ..
            } => {
                fp.add_track_region(*track_id, Some(*take_range));
                known_clip_ranges.insert((*track_id, *new_clip_id), *take_range);
                fp.created_entity_keys.insert((
                    "clip".to_string(),
                    format!("{}:{}", track_id.get(), new_clip_id.get()),
                ));
                for &note_id in allocated_note_ids {
                    fp.created_entity_keys.insert((
                        "note".to_string(),
                        format!("{}:{}:{}", track_id.get(), new_clip_id.get(), note_id.get()),
                    ));
                }
            }
            Command::AddBus { bus_id, .. } => {
                fp.bus_lifecycle.insert(*bus_id);
                fp.created_entity_keys
                    .insert(("bus".to_string(), bus_id.get().to_string()));
            }
            Command::RemoveBus { bus_id } | Command::DissolveGroupBus { bus_id, .. } => {
                fp.bus_lifecycle.insert(*bus_id);
            }
            Command::SetBusParams { bus_id, .. }
            | Command::SetGroupBusMix { bus_id, .. }
            | Command::SetGroupBusMuteSolo { bus_id, .. } => {
                fp.bus_params.insert(*bus_id);
            }
            Command::ReplaceBusFx { bus_id, .. } => {
                fp.bus_fx_whole.insert(*bus_id);
            }
            Command::SetBusFxParam {
                bus_id, node_id, ..
            }
            | Command::SetBusFxBypass {
                bus_id, node_id, ..
            } => {
                fp.bus_fx_nodes.insert((*bus_id, *node_id));
            }
            Command::ReplaceMasterFx { .. } => {
                fp.master_fx_whole = true;
            }
            Command::SetMasterFxParam { node_id, .. }
            | Command::SetMasterFxBypass { node_id, .. } => {
                fp.master_fx_nodes.insert(*node_id);
            }
            Command::UpsertAutomationLane { lane } => {
                fp.automation_lanes.insert(lane.id);
                if !baseline.automation_lanes.contains_key(&lane.id) {
                    fp.created_entity_keys
                        .insert(("automation_lane".to_string(), lane.id.get().to_string()));
                }
            }
            Command::RemoveAutomationLane { lane_id }
            | Command::UpsertAutomationPoint { lane_id, .. }
            | Command::RemoveAutomationPoint { lane_id, .. } => {
                fp.automation_lanes.insert(*lane_id);
            }
            Command::UpsertModulator { modulator } => {
                fp.modulators.insert(modulator.id);
                if !baseline.modulators.contains_key(&modulator.id) {
                    fp.created_entity_keys
                        .insert(("modulator".to_string(), modulator.id.get().to_string()));
                }
            }
            Command::RemoveModulator { modulator_id } => {
                fp.modulators.insert(*modulator_id);
            }
            Command::UpsertModulationRoute { route } => {
                fp.modulation_routes.insert(route.id);
                if !baseline.modulation_routes.contains_key(&route.id) {
                    fp.created_entity_keys
                        .insert(("modulation_route".to_string(), route.id.get().to_string()));
                }
            }
            Command::RemoveModulationRoute { route_id } => {
                fp.modulation_routes.insert(*route_id);
            }
            Command::RegisterAudioAsset { asset } => {
                fp.audio_assets.insert(asset.id);
                fp.created_entity_keys
                    .insert(("audio_asset".to_string(), asset.id.get().to_string()));
            }
            Command::RemoveAudioAsset { asset_id } => {
                fp.audio_assets.insert(*asset_id);
            }
            Command::AddAudioClip { track_id, clip } => {
                fp.add_track_region(
                    *track_id,
                    TickRange::from_start_and_duration(clip.start, clip.duration).ok(),
                );
                fp.created_entity_keys.insert((
                    "audio_clip".to_string(),
                    format!("{}:{}", track_id.get(), clip.id.get()),
                ));
            }
            Command::UpdateAudioClip { track_id, clip } => {
                if let Some(old_clip) = baseline
                    .tracks
                    .get(track_id)
                    .and_then(|track| track.audio_clips.get(&clip.id))
                {
                    fp.add_track_region(
                        *track_id,
                        TickRange::from_start_and_duration(old_clip.start, old_clip.duration).ok(),
                    );
                }
                fp.add_track_region(
                    *track_id,
                    TickRange::from_start_and_duration(clip.start, clip.duration).ok(),
                );
            }
            Command::RemoveAudioClip { track_id, clip_id }
            | Command::SetAudioClipStretchMode {
                track_id, clip_id, ..
            } => {
                let range = baseline
                    .tracks
                    .get(track_id)
                    .and_then(|track| track.audio_clips.get(clip_id))
                    .and_then(|clip| {
                        TickRange::from_start_and_duration(clip.start, clip.duration).ok()
                    });
                fp.add_track_region(*track_id, range);
            }
            Command::BounceTrackInPlace {
                options,
                rendered_clip,
                created_track,
            } => {
                fp.track_lifecycle.insert(options.track_id);
                let target_track = if let Some(track) = created_track {
                    fp.track_lifecycle.insert(track.id);
                    fp.created_entity_keys
                        .insert(("track".to_string(), track.id.get().to_string()));
                    track.id
                } else {
                    options.track_id
                };
                fp.add_track_region(
                    target_track,
                    TickRange::from_start_and_duration(rendered_clip.start, rendered_clip.duration)
                        .ok(),
                );
                fp.created_entity_keys.insert((
                    "audio_clip".to_string(),
                    format!("{}:{}", target_track.get(), rendered_clip.id.get()),
                ));
            }
            Command::CreateGroupBus {
                bus_id, members, ..
            } => {
                fp.bus_lifecycle.insert(*bus_id);
                fp.created_entity_keys
                    .insert(("bus".to_string(), bus_id.get().to_string()));
                mark_group_members(&mut fp, members);
            }
            Command::AssignGroupBusMembers {
                target_bus_id,
                members,
            } => {
                fp.bus_params.insert(*target_bus_id);
                mark_group_members(&mut fp, members);
            }
            Command::DetachGroupBusMembers { members, .. } => {
                mark_group_members(&mut fp, members);
            }
            Command::ApplySessionCommand { .. } => {
                fp.project_metadata.insert("m6_session");
            }
            Command::ApplyArrangerCommand { .. } => {
                fp.project_metadata.insert("m6_arranger");
            }
            Command::ApplyFolderVcaCommand { .. } => {
                fp.project_metadata.insert("m6_folder_vca");
            }
            Command::ApplyCompingCommand { .. } => {
                fp.project_metadata.insert("m6_comping");
            }
            Command::ApplyStepSequencerCommand { .. } => {
                fp.project_metadata.insert("m6_step_sequencer");
            }
            Command::ApplyMidiFxCommand { command } => {
                fp.track_params.insert(command.track_id());
            }
            Command::ApplyGroovePoolCommand { .. } => {
                fp.project_metadata.insert("m6_groove_pool");
            }
            Command::ApplyAudioSlicingCommand { .. } => {
                fp.project_metadata.insert("m6_audio_slicing");
            }
            Command::CommitSessionToArrangement { plan } => {
                fp.project_metadata.insert("m6_session");
                for clip in &plan.midi_clips {
                    fp.track_whole_region.insert(clip.track_id);
                }
                for clip in &plan.audio_clips {
                    fp.track_whole_region.insert(clip.track_id);
                }
            }
            Command::FlattenCompToTrack { .. } => {
                fp.project_metadata.insert("m6_comping");
            }
            Command::BakeStepPatternToMidiClip { .. } => {
                fp.project_metadata.insert("m6_step_sequencer");
            }
            Command::PrintMidiFxToClip { track_id, .. } => {
                fp.track_whole_region.insert(*track_id);
            }
            Command::SliceAudioToDrumPad {
                source_track_id,
                target_track_id,
                ..
            } => {
                fp.track_params.insert(*source_track_id);
                fp.track_lifecycle.insert(*target_track_id);
                fp.created_entity_keys
                    .insert(("track".to_string(), target_track_id.get().to_string()));
            }
            Command::ModFxStudio { .. } => {
                fp.project_metadata.insert("multitap_bbd_mod_fx_v1");
            }
            Command::DrumTriggerStudio { .. } => {
                fp.project_metadata.insert("drum_trigger_studio_v1");
            }
        }
    }

    fp
}

fn mark_group_members(fp: &mut TouchedFootprint, members: &[GroupBusMember]) {
    for member in members {
        match member {
            GroupBusMember::Track(tid) => {
                fp.track_params.insert(*tid);
            }
            GroupBusMember::GroupBus(bid) => {
                fp.bus_params.insert(*bid);
            }
        }
    }
}

pub(crate) fn detect_rebase_conflicts(
    baseline: &Project,
    current: &Project,
    commands: &[Command],
) -> Option<RebaseConflictReport> {
    let human = extract_project_delta_footprint(baseline, current);
    let agent = extract_commands_footprint(baseline, commands);
    let mut conflicts = Vec::new();

    for &field in human.project_metadata.intersection(&agent.project_metadata) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::ProjectMetadata,
            entity: ConflictEntityRef {
                entity_kind: "project".to_string(),
                entity_id: "project".to_string(),
                path: Some(field.to_string()),
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrent project metadata modification on '{field}'"),
        });
    }

    let mut all_lifecycle_tracks: BTreeSet<TrackId> = BTreeSet::new();
    all_lifecycle_tracks.extend(human.track_lifecycle.iter().copied());
    all_lifecycle_tracks.extend(agent.track_lifecycle.iter().copied());
    for track_id in all_lifecycle_tracks {
        let human_lifecycle = human.track_lifecycle.contains(&track_id);
        let agent_lifecycle = agent.track_lifecycle.contains(&track_id);
        if (human_lifecycle && agent.touches_track_anything(track_id))
            || (agent_lifecycle && human.touches_track_anything(track_id))
        {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::TrackLifecycle,
                entity: ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                },
                track_id: Some(track_id),
                tick_range: None,
                reason: format!(
                    "track {} lifecycle or freeze state conflicts with concurrent edits",
                    track_id.get()
                ),
            });
        }
    }

    for &track_id in human.track_params.intersection(&agent.track_params) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::TrackParams,
            entity: ConflictEntityRef {
                entity_kind: "track".to_string(),
                entity_id: track_id.get().to_string(),
                path: Some("params".to_string()),
            },
            track_id: Some(track_id),
            tick_range: None,
            reason: format!(
                "concurrent track parameter modification on track {}",
                track_id.get()
            ),
        });
    }

    let mut region_tracks: BTreeSet<TrackId> = BTreeSet::new();
    region_tracks.extend(human.track_regions.keys().copied());
    region_tracks.extend(human.track_whole_region.iter().copied());
    for track_id in region_tracks {
        let agent_whole = agent.track_whole_region.contains(&track_id);
        let human_whole = human.track_whole_region.contains(&track_id);
        let agent_ranges = agent.track_regions.get(&track_id);
        let human_ranges = human.track_regions.get(&track_id);

        if (human_whole && (agent_whole || agent_ranges.is_some()))
            || (agent_whole && human_ranges.is_some())
        {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::TrackRegionOverlap,
                entity: ConflictEntityRef {
                    entity_kind: "track".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: Some("timeline".to_string()),
                },
                track_id: Some(track_id),
                tick_range: None,
                reason: format!(
                    "overlapping timeline modifications on track {}",
                    track_id.get()
                ),
            });
            continue;
        }

        if let (Some(h_ranges), Some(a_ranges)) = (human_ranges, agent_ranges) {
            'pair: for &hr in h_ranges {
                for &ar in a_ranges {
                    if hr.overlaps(ar) {
                        let overlap_start = Tick::new(hr.start().get().max(ar.start().get()));
                        let overlap_end = Tick::new(hr.end().get().min(ar.end().get()));
                        let overlap = TickRange::new(overlap_start, overlap_end).ok();
                        conflicts.push(SandboxConflict {
                            kind: SandboxConflictKind::TrackRegionOverlap,
                            entity: ConflictEntityRef {
                                entity_kind: "track".to_string(),
                                entity_id: track_id.get().to_string(),
                                path: Some("timeline".to_string()),
                            },
                            track_id: Some(track_id),
                            tick_range: overlap,
                            reason: format!(
                                "overlapping clip or note region on track {} ({}..{})",
                                track_id.get(),
                                overlap_start.get(),
                                overlap_end.get()
                            ),
                        });
                        break 'pair;
                    }
                }
            }
        }
    }

    let mut patch_tracks: BTreeSet<TrackId> = BTreeSet::new();
    patch_tracks.extend(human.track_patch_whole.iter().copied());
    patch_tracks.extend(agent.track_patch_whole.iter().copied());
    patch_tracks.extend(human.track_patch_nodes.iter().map(|(tid, _)| *tid));
    patch_tracks.extend(agent.track_patch_nodes.iter().map(|(tid, _)| *tid));
    for track_id in patch_tracks {
        let human_whole = human.track_patch_whole.contains(&track_id);
        let agent_whole = agent.track_patch_whole.contains(&track_id);
        let human_has_node = human
            .track_patch_nodes
            .iter()
            .any(|(tid, _)| *tid == track_id);
        let agent_has_node = agent
            .track_patch_nodes
            .iter()
            .any(|(tid, _)| *tid == track_id);

        if (human_whole && (agent_whole || agent_has_node)) || (agent_whole && human_has_node) {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::TrackPatch,
                entity: ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: track_id.get().to_string(),
                    path: None,
                },
                track_id: Some(track_id),
                tick_range: None,
                reason: format!(
                    "concurrent patch graph modification on track {}",
                    track_id.get()
                ),
            });
        } else {
            for &(tid, node_id) in human
                .track_patch_nodes
                .intersection(&agent.track_patch_nodes)
            {
                if tid == track_id {
                    conflicts.push(SandboxConflict {
                        kind: SandboxConflictKind::TrackPatch,
                        entity: ConflictEntityRef {
                            entity_kind: "patch".to_string(),
                            entity_id: track_id.get().to_string(),
                            path: Some(format!("nodes.{}", node_id.get())),
                        },
                        track_id: Some(track_id),
                        tick_range: None,
                        reason: format!(
                            "concurrent patch node {} modification on track {}",
                            node_id.get(),
                            track_id.get()
                        ),
                    });
                }
            }
        }
    }

    for &(track_id, send_id) in human.track_sends.intersection(&agent.track_sends) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::TrackSend,
            entity: ConflictEntityRef {
                entity_kind: "send".to_string(),
                entity_id: format!("{}:{}", track_id.get(), send_id.get()),
                path: None,
            },
            track_id: Some(track_id),
            tick_range: None,
            reason: format!(
                "concurrent send {} modification on track {}",
                send_id.get(),
                track_id.get()
            ),
        });
    }

    let mut all_lifecycle_buses: BTreeSet<BusId> = BTreeSet::new();
    all_lifecycle_buses.extend(human.bus_lifecycle.iter().copied());
    all_lifecycle_buses.extend(agent.bus_lifecycle.iter().copied());
    for bus_id in all_lifecycle_buses {
        let human_lc = human.bus_lifecycle.contains(&bus_id);
        let agent_lc = agent.bus_lifecycle.contains(&bus_id);
        if (human_lc && agent.touches_bus_anything(bus_id))
            || (agent_lc && human.touches_bus_anything(bus_id))
        {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::BusLifecycle,
                entity: ConflictEntityRef {
                    entity_kind: "bus".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                },
                track_id: None,
                tick_range: None,
                reason: format!("concurrent bus {} lifecycle modification", bus_id.get()),
            });
        }
    }

    for &bus_id in human.bus_params.intersection(&agent.bus_params) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::BusParams,
            entity: ConflictEntityRef {
                entity_kind: "bus".to_string(),
                entity_id: bus_id.get().to_string(),
                path: Some("params".to_string()),
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrent bus {} parameter modification", bus_id.get()),
        });
    }

    let mut fx_buses: BTreeSet<BusId> = BTreeSet::new();
    fx_buses.extend(human.bus_fx_whole.iter().copied());
    fx_buses.extend(agent.bus_fx_whole.iter().copied());
    fx_buses.extend(human.bus_fx_nodes.iter().map(|(bid, _)| *bid));
    fx_buses.extend(agent.bus_fx_nodes.iter().map(|(bid, _)| *bid));
    for bus_id in fx_buses {
        let human_whole = human.bus_fx_whole.contains(&bus_id);
        let agent_whole = agent.bus_fx_whole.contains(&bus_id);
        let human_has_node = human.bus_fx_nodes.iter().any(|(bid, _)| *bid == bus_id);
        let agent_has_node = agent.bus_fx_nodes.iter().any(|(bid, _)| *bid == bus_id);
        if (human_whole && (agent_whole || agent_has_node)) || (agent_whole && human_has_node) {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::BusFx,
                entity: ConflictEntityRef {
                    entity_kind: "bus_fx".to_string(),
                    entity_id: bus_id.get().to_string(),
                    path: None,
                },
                track_id: None,
                tick_range: None,
                reason: format!("concurrent bus {} fx chain modification", bus_id.get()),
            });
        } else {
            for &(bid, node_id) in human.bus_fx_nodes.intersection(&agent.bus_fx_nodes) {
                if bid == bus_id {
                    conflicts.push(SandboxConflict {
                        kind: SandboxConflictKind::BusFx,
                        entity: ConflictEntityRef {
                            entity_kind: "bus_fx".to_string(),
                            entity_id: bus_id.get().to_string(),
                            path: Some(format!("nodes.{}", node_id.get())),
                        },
                        track_id: None,
                        tick_range: None,
                        reason: format!(
                            "concurrent bus {} fx node {} modification",
                            bus_id.get(),
                            node_id.get()
                        ),
                    });
                }
            }
        }
    }

    if (human.master_fx_whole && (agent.master_fx_whole || !agent.master_fx_nodes.is_empty()))
        || (agent.master_fx_whole && !human.master_fx_nodes.is_empty())
    {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::MasterFx,
            entity: ConflictEntityRef {
                entity_kind: "master_fx".to_string(),
                entity_id: "master".to_string(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: "concurrent master fx chain modification".to_string(),
        });
    } else {
        for &node_id in human.master_fx_nodes.intersection(&agent.master_fx_nodes) {
            conflicts.push(SandboxConflict {
                kind: SandboxConflictKind::MasterFx,
                entity: ConflictEntityRef {
                    entity_kind: "master_fx".to_string(),
                    entity_id: "master".to_string(),
                    path: Some(format!("nodes.{}", node_id.get())),
                },
                track_id: None,
                tick_range: None,
                reason: format!("concurrent master fx node {} modification", node_id.get()),
            });
        }
    }

    for &lane_id in human.automation_lanes.intersection(&agent.automation_lanes) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::AutomationLane,
            entity: ConflictEntityRef {
                entity_kind: "automation_lane".to_string(),
                entity_id: lane_id.get().to_string(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrent automation lane {} modification", lane_id.get()),
        });
    }

    for &mod_id in human.modulators.intersection(&agent.modulators) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::Modulator,
            entity: ConflictEntityRef {
                entity_kind: "modulator".to_string(),
                entity_id: mod_id.get().to_string(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrent modulator {} modification", mod_id.get()),
        });
    }

    for &route_id in human
        .modulation_routes
        .intersection(&agent.modulation_routes)
    {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::ModulationRoute,
            entity: ConflictEntityRef {
                entity_kind: "modulation_route".to_string(),
                entity_id: route_id.get().to_string(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: format!(
                "concurrent modulation route {} modification",
                route_id.get()
            ),
        });
    }

    for &asset_id in human.audio_assets.intersection(&agent.audio_assets) {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::AudioAsset,
            entity: ConflictEntityRef {
                entity_kind: "audio_asset".to_string(),
                entity_id: asset_id.get().to_string(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrent audio asset {} modification", asset_id.get()),
        });
    }

    for (kind, id) in human
        .created_entity_keys
        .intersection(&agent.created_entity_keys)
    {
        conflicts.push(SandboxConflict {
            kind: SandboxConflictKind::EntityIdCollision,
            entity: ConflictEntityRef {
                entity_kind: kind.clone(),
                entity_id: id.clone(),
                path: None,
            },
            track_id: None,
            tick_range: None,
            reason: format!("concurrently allocated identical {kind} id '{id}'"),
        });
    }

    if conflicts.is_empty() {
        None
    } else {
        Some(RebaseConflictReport {
            base_revision: baseline.revision,
            current_revision: current.revision,
            conflicts,
        })
    }
}
