use std::collections::BTreeMap;

use crate::automation::AutomationTarget;
use crate::bus::{BusError, Command};
use crate::id::BusId;
use crate::model::{BusKind, BusTarget, MixerBus, ModelError, Project};
use crate::patch::PatchGraph;

use super::topology::GroupBusTopology;
use super::types::{
    GroupBusDissolvePolicy, GroupBusMember, GroupBusMetadata, GroupBusTopologyError,
    MAX_GROUP_BUS_COLOR_INDEX,
};

pub fn group_bus_metadata_or_default(project: &Project, bus_id: BusId) -> GroupBusMetadata {
    project
        .group_bus_meta
        .get(&bus_id)
        .cloned()
        .unwrap_or_default()
}

pub fn apply_group_bus_command(project: &mut Project, command: &Command) -> Result<(), BusError> {
    match command {
        Command::CreateGroupBus {
            bus_id,
            name,
            gain_db,
            pan,
            output_target,
            collapsed,
            color_index,
            members,
            fx_chain,
        } => {
            if project.buses.contains_key(bus_id) {
                return Err(BusError::DuplicateBusId(*bus_id));
            }
            validate_color_index(*bus_id, *color_index)?;
            if let BusTarget::Bus(target_id) = output_target {
                if target_id == bus_id {
                    return Err(BusError::Model(ModelError::BusRoutingCycle));
                }
                ensure_group_bus_target(project, GroupBusMember::GroupBus(*bus_id), *target_id)?;
            }
            project.id_allocator.ensure_above(bus_id.get())?;
            ensure_patch_ids(project, fx_chain)?;

            project.buses.insert(
                *bus_id,
                MixerBus {
                    id: *bus_id,
                    name: name.clone(),
                    kind: BusKind::Group,
                    mute: false,
                    solo: false,
                    gain_db: *gain_db,
                    pan: *pan,
                    output_target: *output_target,
                    fx_chain: fx_chain.clone(),
                    extra_fields: BTreeMap::new(),
                },
            );
            project.group_bus_meta.insert(
                *bus_id,
                GroupBusMetadata {
                    collapsed: *collapsed,
                    color_index: *color_index,
                    extra_fields: BTreeMap::new(),
                },
            );

            assign_members_to_target(project, members, BusTarget::Bus(*bus_id))?;
            ensure_routing_acyclic(project)?;
            Ok(())
        }
        Command::DissolveGroupBus { bus_id, policy } => {
            let parent_target = ensure_existing_group_bus(project, *bus_id)?.output_target;
            let fallback_target = match policy {
                GroupBusDissolvePolicy::RerouteMembersToParent => parent_target,
                GroupBusDissolvePolicy::RerouteMembersToMaster => BusTarget::Master,
            };

            for track in project.tracks.values_mut() {
                if track.output_target == BusTarget::Bus(*bus_id) {
                    track.output_target = fallback_target;
                }
                track.sends.retain(|_, send| send.target_bus != *bus_id);
            }

            for (other_id, bus) in &mut project.buses {
                if other_id != bus_id && bus.output_target == BusTarget::Bus(*bus_id) {
                    bus.output_target = fallback_target;
                }
            }

            project
                .automation_lanes
                .retain(|_, lane| !automation_target_references_bus(&lane.target, *bus_id));
            project
                .modulation_routes
                .retain(|_, route| !automation_target_references_bus(&route.target, *bus_id));

            project.buses.remove(bus_id);
            project.group_bus_meta.remove(bus_id);
            ensure_routing_acyclic(project)?;
            Ok(())
        }
        Command::AssignGroupBusMembers {
            target_bus_id,
            members,
        } => {
            ensure_existing_group_bus(project, *target_bus_id)?;
            assign_members_to_target(project, members, BusTarget::Bus(*target_bus_id))?;
            ensure_routing_acyclic(project)?;
            Ok(())
        }
        Command::DetachGroupBusMembers {
            members,
            fallback_target,
        } => {
            if let BusTarget::Bus(target_id) = fallback_target {
                ensure_existing_group_bus(project, *target_id)?;
            }
            assign_members_to_target(project, members, *fallback_target)?;
            ensure_routing_acyclic(project)?;
            Ok(())
        }
        Command::SetGroupBusMix {
            bus_id,
            name,
            gain_db,
            pan,
            collapsed,
            color_index,
            output_target,
        } => {
            ensure_existing_group_bus(project, *bus_id)?;
            if let Some(color) = color_index {
                validate_color_index(*bus_id, *color)?;
            }
            if let Some(BusTarget::Bus(target_id)) = output_target {
                if target_id == bus_id {
                    return Err(BusError::Model(ModelError::BusRoutingCycle));
                }
                ensure_group_bus_target(project, GroupBusMember::GroupBus(*bus_id), *target_id)?;
            }

            if let Some(bus) = project.buses.get_mut(bus_id) {
                if let Some(next_name) = name {
                    bus.name = next_name.clone();
                }
                if let Some(next_gain) = gain_db {
                    bus.gain_db = *next_gain;
                }
                if let Some(next_pan) = pan {
                    bus.pan = *next_pan;
                }
                if let Some(next_target) = output_target {
                    bus.output_target = *next_target;
                }
            }

            if collapsed.is_some() || color_index.is_some() {
                let meta = project.group_bus_meta.entry(*bus_id).or_default();
                if let Some(next_collapsed) = collapsed {
                    meta.collapsed = *next_collapsed;
                }
                if let Some(next_color) = color_index {
                    meta.color_index = *next_color;
                }
            }

            ensure_routing_acyclic(project)?;
            Ok(())
        }
        Command::SetGroupBusMuteSolo {
            bus_id,
            mute,
            solo,
            propagate_to_members,
        } => {
            ensure_existing_group_bus(project, *bus_id)?;
            let (desc_groups, desc_tracks) = if *propagate_to_members {
                let topology = GroupBusTopology::from_project(project)
                    .map_err(|err| BusError::Model(ModelError::GroupBus(err)))?;
                (
                    topology.descendant_groups(*bus_id),
                    topology.descendant_tracks(*bus_id),
                )
            } else {
                (Vec::new(), Vec::new())
            };

            if let Some(bus) = project.buses.get_mut(bus_id) {
                if let Some(next_mute) = mute {
                    bus.mute = *next_mute;
                }
                if let Some(next_solo) = solo {
                    bus.solo = *next_solo;
                }
            }

            if *propagate_to_members {
                for child_bus_id in desc_groups {
                    if let Some(child_bus) = project.buses.get_mut(&child_bus_id) {
                        if let Some(next_mute) = mute {
                            child_bus.mute = *next_mute;
                        }
                        if let Some(next_solo) = solo {
                            child_bus.solo = *next_solo;
                        }
                    }
                }
                for track_id in desc_tracks {
                    if let Some(track) = project.tracks.get_mut(&track_id) {
                        if let Some(next_mute) = mute {
                            track.mute = *next_mute;
                        }
                        if let Some(next_solo) = solo {
                            track.solo = *next_solo;
                        }
                    }
                }
            }

            Ok(())
        }
        _ => unreachable!(),
    }
}

fn ensure_existing_group_bus(project: &Project, bus_id: BusId) -> Result<&MixerBus, BusError> {
    let bus = project
        .buses
        .get(&bus_id)
        .ok_or(BusError::BusNotFound(bus_id))?;
    if bus.kind != BusKind::Group {
        return Err(BusError::Model(ModelError::GroupBus(
            GroupBusTopologyError::NotAGroupBus(bus_id),
        )));
    }
    Ok(bus)
}

fn ensure_group_bus_target(
    project: &Project,
    source: GroupBusMember,
    target_bus_id: BusId,
) -> Result<(), BusError> {
    let bus = project
        .buses
        .get(&target_bus_id)
        .ok_or(BusError::BusNotFound(target_bus_id))?;
    if bus.kind != BusKind::Group {
        return Err(BusError::Model(ModelError::GroupBus(
            GroupBusTopologyError::NonGroupTargetBus {
                member: source,
                target_bus_id,
            },
        )));
    }
    Ok(())
}

fn validate_color_index(bus_id: BusId, color_index: u8) -> Result<(), BusError> {
    if color_index > MAX_GROUP_BUS_COLOR_INDEX {
        return Err(BusError::Model(ModelError::GroupBus(
            GroupBusTopologyError::InvalidColorIndex {
                bus_id,
                color_index,
            },
        )));
    }
    Ok(())
}

fn assign_members_to_target(
    project: &mut Project,
    members: &[GroupBusMember],
    target: BusTarget,
) -> Result<(), BusError> {
    for &member in members {
        match member {
            GroupBusMember::Track(track_id) => {
                let track = project
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(BusError::TrackNotFound(track_id))?;
                track.output_target = target;
            }
            GroupBusMember::GroupBus(child_bus_id) => {
                ensure_existing_group_bus(project, child_bus_id)?;
                if target == BusTarget::Bus(child_bus_id) {
                    return Err(BusError::Model(ModelError::BusRoutingCycle));
                }
                if let Some(child_bus) = project.buses.get_mut(&child_bus_id) {
                    child_bus.output_target = target;
                }
            }
        }
    }
    Ok(())
}

fn ensure_routing_acyclic(project: &Project) -> Result<(), BusError> {
    match GroupBusTopology::from_project(project) {
        Ok(_) => Ok(()),
        Err(GroupBusTopologyError::CycleDetected { .. }) => {
            Err(BusError::Model(ModelError::BusRoutingCycle))
        }
        Err(other) => Err(BusError::Model(ModelError::GroupBus(other))),
    }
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

fn automation_target_references_bus(target: &AutomationTarget, bus_id: BusId) -> bool {
    matches!(
        target,
        AutomationTarget::BusGainDb { bus_id: target_id }
            | AutomationTarget::BusPan { bus_id: target_id }
            | AutomationTarget::BusNodeParam {
                bus_id: target_id,
                ..
            } if *target_id == bus_id
    )
}
