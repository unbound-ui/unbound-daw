use std::collections::{BTreeMap, BTreeSet};

use crate::freeze::TrackFreezeState;
use crate::id::{AudioAssetId, BusId, PatchNodeId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusKind, BusTarget, Project};
use crate::patch::{NonEmptyString, PatchEdge, PatchGraph, PortName, PortRef};

use super::types::{
    NODE_KIND_OUTPUT, PORT_AUDIO_IN, PORT_AUDIO_OUT, SanitizeOptions, SanitizeReport,
    TemplateStudioError,
};

pub fn sanitize_project_for_template(
    source: &Project,
    template_name: &str,
    options: &SanitizeOptions,
) -> Result<(Project, SanitizeReport), TemplateStudioError> {
    let trimmed_name = template_name.trim();
    if trimmed_name.is_empty() {
        return Err(TemplateStudioError::EmptyTemplateName);
    }

    let mut project = source.clone();
    project.name = NonEmptyString::new(trimmed_name)
        .map_err(|err| TemplateStudioError::ProjectBuild(err.to_string()))?;
    project.revision = crate::id::ProjectRevision::INITIAL;

    let mut report = SanitizeReport::default();

    if options.reset_playhead_and_loop {
        if project.loop_enabled || project.loop_region.is_some() {
            report.reset_loop_region = true;
        }
        project.loop_enabled = false;
        project.loop_region = None;
        project.extra_fields.remove("playhead_tick");
    }

    if options.clear_automation_lanes {
        report.removed_automation_lanes = project.automation_lanes.len();
        project.automation_lanes.clear();
    }

    if !options.preserve_colors_and_metadata {
        project.extra_fields.clear();
        for meta in project.group_bus_meta.values_mut() {
            meta.color_index = 0;
        }
    }

    let mut removed_group_buses = BTreeSet::new();
    if !options.preserve_group_buses {
        let group_ids: Vec<BusId> = project
            .buses
            .iter()
            .filter_map(|(&id, bus)| (bus.kind == BusKind::Group).then_some(id))
            .collect();
        for bus_id in group_ids {
            project.buses.remove(&bus_id);
            project.group_bus_meta.remove(&bus_id);
            removed_group_buses.insert(bus_id);
        }
        for bus in project.buses.values_mut() {
            if let BusTarget::Bus(target_id) = bus.output_target
                && removed_group_buses.contains(&target_id)
            {
                bus.output_target = BusTarget::Master;
            }
        }
    }

    let mut referenced_assets = BTreeSet::<AudioAssetId>::new();

    for track in project.tracks.values_mut() {
        if options.clear_midi_clips {
            report.removed_midi_clips += track.clips.len();
            track.clips.clear();
        }
        if options.clear_audio_clips {
            report.removed_audio_clips += track.audio_clips.len();
            track.audio_clips.clear();
            if track.freeze_state != TrackFreezeState::Unfrozen {
                track.freeze_state = TrackFreezeState::Unfrozen;
            }
        } else {
            for clip in track.audio_clips.values() {
                referenced_assets.insert(clip.asset_id);
            }
        }

        if !options.preserve_group_buses
            && let BusTarget::Bus(target_id) = track.output_target
            && removed_group_buses.contains(&target_id)
        {
            track.output_target = BusTarget::Master;
        }

        if !options.preserve_sends {
            track.sends.clear();
        } else if !removed_group_buses.is_empty() {
            track
                .sends
                .retain(|_, send| !removed_group_buses.contains(&send.target_bus));
        }

        if !options.preserve_colors_and_metadata {
            track.color_index = 0;
        }

        if options.reset_mute_solo_and_arm {
            track.mute = false;
            track.solo = false;
            track.record_arm = TrackRecordArm::default();
        }

        if !options.preserve_fx_chains {
            strip_track_fx_nodes(&mut track.patch, &mut project.id_allocator)?;
        }
    }

    if options.reset_mute_solo_and_arm {
        for bus in project.buses.values_mut() {
            bus.mute = false;
            bus.solo = false;
        }
    }

    if !options.preserve_fx_chains {
        for bus in project.buses.values_mut() {
            strip_bus_fx_nodes(&mut bus.fx_chain);
        }
        project.master_fx = None;
    }

    if options.clear_unused_audio_assets {
        let before = project.audio_assets.len();
        project
            .audio_assets
            .retain(|asset_id, _| referenced_assets.contains(asset_id));
        report.removed_audio_assets = before.saturating_sub(project.audio_assets.len());
    }

    if !options.clear_automation_lanes
        && (!options.preserve_group_buses || !options.preserve_fx_chains)
    {
        prune_dangling_automation_and_modulations(&mut project);
    }

    report.preserved_tracks = project.tracks.len();
    for bus in project.buses.values() {
        match bus.kind {
            BusKind::Group => report.preserved_group_buses += 1,
            BusKind::Return => report.preserved_return_buses += 1,
        }
        report.preserved_fx_nodes += count_non_output_nodes(&bus.fx_chain);
    }
    for track in project.tracks.values() {
        report.preserved_sends += track.sends.len();
        report.preserved_fx_nodes += count_fx_nodes(&track.patch);
    }
    if let Some(master_fx) = &project.master_fx {
        let master_fx_nodes = count_non_output_nodes(master_fx);
        report.preserved_fx_nodes += master_fx_nodes;
        report.preserved_master_fx = master_fx_nodes > 0;
    }

    Ok((project, report))
}

fn count_non_output_nodes(graph: &PatchGraph) -> usize {
    graph
        .nodes
        .values()
        .filter(|node| node.kind.as_str() != NODE_KIND_OUTPUT)
        .count()
}

fn count_fx_nodes(graph: &PatchGraph) -> usize {
    graph
        .nodes
        .values()
        .filter(|node| node.kind.as_str().starts_with("fx."))
        .count()
}

fn strip_bus_fx_nodes(graph: &mut PatchGraph) {
    let output_id = graph.output_node;
    graph.nodes.retain(|&id, _| id == output_id);
    graph.edges.clear();
}

fn strip_track_fx_nodes(
    graph: &mut PatchGraph,
    allocator: &mut crate::id::IdAllocator,
) -> Result<(), TemplateStudioError> {
    let output_id = graph.output_node;
    let instrument_id: Option<PatchNodeId> = graph
        .nodes
        .iter()
        .find(|&(id, node)| *id != output_id && !node.kind.as_str().starts_with("fx."))
        .map(|(id, _)| *id);

    graph
        .nodes
        .retain(|&id, _| id == output_id || Some(id) == instrument_id);
    graph.edges.clear();

    if let Some(src_id) = instrument_id {
        let edge_id = allocator
            .allocate_patch_edge()
            .map_err(|err| TemplateStudioError::ProjectBuild(err.to_string()))?;
        graph.edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: src_id,
                    port: PortName::new(PORT_AUDIO_OUT)
                        .map_err(|err| TemplateStudioError::ProjectBuild(err.to_string()))?,
                },
                to: PortRef {
                    node_id: output_id,
                    port: PortName::new(PORT_AUDIO_IN)
                        .map_err(|err| TemplateStudioError::ProjectBuild(err.to_string()))?,
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    Ok(())
}

fn prune_dangling_automation_and_modulations(project: &mut Project) {
    let valid_bus_ids: BTreeSet<BusId> = project.buses.keys().copied().collect();
    let valid_node_ids: BTreeSet<PatchNodeId> = project
        .tracks
        .values()
        .flat_map(|t| t.patch.nodes.keys().copied())
        .chain(
            project
                .buses
                .values()
                .flat_map(|b| b.fx_chain.nodes.keys().copied()),
        )
        .chain(
            project
                .master_fx
                .iter()
                .flat_map(|m| m.nodes.keys().copied()),
        )
        .collect();

    let tracks = &project.tracks;
    let buses = &project.buses;
    let master_fx = &project.master_fx;
    let modulators = &project.modulators;

    project.automation_lanes.retain(|_, lane| {
        is_target_valid(
            &lane.target,
            tracks,
            buses,
            master_fx,
            &valid_bus_ids,
            &valid_node_ids,
        )
    });
    project.modulation_routes.retain(|_, route| {
        modulators.contains_key(&route.source_id)
            && is_target_valid(
                &route.target,
                tracks,
                buses,
                master_fx,
                &valid_bus_ids,
                &valid_node_ids,
            )
    });
}

fn is_target_valid(
    target: &crate::automation::AutomationTarget,
    tracks: &BTreeMap<crate::id::TrackId, crate::model::Track>,
    buses: &BTreeMap<BusId, crate::model::MixerBus>,
    master_fx: &Option<PatchGraph>,
    valid_bus_ids: &BTreeSet<BusId>,
    valid_node_ids: &BTreeSet<PatchNodeId>,
) -> bool {
    match target {
        crate::automation::AutomationTarget::TrackGainDb { track_id }
        | crate::automation::AutomationTarget::TrackPan { track_id } => {
            tracks.contains_key(track_id)
        }
        crate::automation::AutomationTarget::TrackSendGainDb { track_id, send_id } => tracks
            .get(track_id)
            .is_some_and(|t| t.sends.contains_key(send_id)),
        crate::automation::AutomationTarget::BusGainDb { bus_id }
        | crate::automation::AutomationTarget::BusPan { bus_id } => valid_bus_ids.contains(bus_id),
        crate::automation::AutomationTarget::TrackNodeParam {
            track_id, node_id, ..
        } => {
            tracks
                .get(track_id)
                .is_some_and(|t| t.patch.nodes.contains_key(node_id))
                && valid_node_ids.contains(node_id)
        }
        crate::automation::AutomationTarget::BusNodeParam {
            bus_id, node_id, ..
        } => {
            buses
                .get(bus_id)
                .is_some_and(|b| b.fx_chain.nodes.contains_key(node_id))
                && valid_node_ids.contains(node_id)
        }
        crate::automation::AutomationTarget::MasterNodeParam { node_id, .. } => master_fx
            .as_ref()
            .is_some_and(|m| m.nodes.contains_key(node_id)),
    }
}
