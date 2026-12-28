use std::collections::{BTreeMap, BTreeSet};

use crate::id::{BusId, TrackId};
use crate::model::{BusKind, BusTarget, MixerBus, Project};

use super::ops::group_bus_metadata_or_default;
use super::types::{
    EffectiveAudibility, GroupBusEntity, GroupBusMember, GroupBusRouteEdge, GroupBusTopologyError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupBusTopology {
    topo_order: Vec<BusId>,
    entities: BTreeMap<BusId, GroupBusEntity>,
    edges: Vec<GroupBusRouteEdge>,
    bus_parent: BTreeMap<BusId, BusTarget>,
    track_parent: BTreeMap<TrackId, BusTarget>,
    depth_by_bus: BTreeMap<BusId, usize>,
}

impl GroupBusTopology {
    pub fn from_project(project: &Project) -> Result<Self, GroupBusTopologyError> {
        for (&bus_id, meta) in &project.group_bus_meta {
            let bus = project
                .buses
                .get(&bus_id)
                .ok_or(GroupBusTopologyError::DanglingGroupBusMeta(bus_id))?;
            if bus.kind != BusKind::Group {
                return Err(GroupBusTopologyError::NonGroupBusMeta(bus_id));
            }
            meta.validate(bus_id)?;
        }

        for (&bus_id, bus) in &project.buses {
            if let BusTarget::Bus(target_bus_id) = bus.output_target
                && !project.buses.contains_key(&target_bus_id)
            {
                return Err(GroupBusTopologyError::DanglingTargetBus {
                    member: GroupBusMember::GroupBus(bus_id),
                    target_bus_id,
                });
            }
        }

        for (&track_id, track) in &project.tracks {
            if let BusTarget::Bus(target_bus_id) = track.output_target
                && !project.buses.contains_key(&target_bus_id)
            {
                return Err(GroupBusTopologyError::DanglingTargetBus {
                    member: GroupBusMember::Track(track_id),
                    target_bus_id,
                });
            }
        }

        let topo_order = compute_deterministic_topo_order(&project.buses)?;

        let mut direct_tracks_map: BTreeMap<BusId, Vec<TrackId>> = BTreeMap::new();
        let mut direct_children_map: BTreeMap<BusId, Vec<BusId>> = BTreeMap::new();
        let mut bus_parent = BTreeMap::new();
        let mut track_parent = BTreeMap::new();
        let mut edges = Vec::new();

        for (&bus_id, bus) in &project.buses {
            bus_parent.insert(bus_id, bus.output_target);
            if bus.kind == BusKind::Group {
                edges.push(GroupBusRouteEdge {
                    source: GroupBusMember::GroupBus(bus_id),
                    target: bus.output_target,
                });
                if let BusTarget::Bus(parent_id) = bus.output_target {
                    direct_children_map
                        .entry(parent_id)
                        .or_default()
                        .push(bus_id);
                }
            }
        }

        for (&track_id, track) in &project.tracks {
            track_parent.insert(track_id, track.output_target);
            edges.push(GroupBusRouteEdge {
                source: GroupBusMember::Track(track_id),
                target: track.output_target,
            });
            if let BusTarget::Bus(parent_id) = track.output_target {
                direct_tracks_map
                    .entry(parent_id)
                    .or_default()
                    .push(track_id);
            }
        }

        edges.sort();

        let mut entities = BTreeMap::new();
        for (&bus_id, bus) in &project.buses {
            if bus.kind != BusKind::Group {
                continue;
            }
            let meta = group_bus_metadata_or_default(project, bus_id);
            let direct_tracks = direct_tracks_map.remove(&bus_id).unwrap_or_default();
            let direct_child_groups = direct_children_map.remove(&bus_id).unwrap_or_default();
            entities.insert(
                bus_id,
                GroupBusEntity {
                    id: bus_id,
                    name: bus.name.clone(),
                    mute: bus.mute,
                    solo: bus.solo,
                    gain_db: bus.gain_db,
                    pan: bus.pan,
                    output_target: bus.output_target,
                    collapsed: meta.collapsed,
                    color_index: meta.color_index,
                    direct_tracks,
                    direct_child_groups,
                },
            );
        }

        let mut depth_by_bus = BTreeMap::new();
        for &bus_id in topo_order.iter().rev() {
            let depth = match bus_parent
                .get(&bus_id)
                .copied()
                .unwrap_or(BusTarget::Master)
            {
                BusTarget::Master => 0,
                BusTarget::Bus(parent_id) => depth_by_bus.get(&parent_id).copied().unwrap_or(0) + 1,
            };
            depth_by_bus.insert(bus_id, depth);
        }

        Ok(Self {
            topo_order,
            entities,
            edges,
            bus_parent,
            track_parent,
            depth_by_bus,
        })
    }

    pub fn topo_order(&self) -> &[BusId] {
        &self.topo_order
    }

    pub fn group_topo_order(&self) -> Vec<BusId> {
        self.topo_order
            .iter()
            .copied()
            .filter(|bus_id| self.entities.contains_key(bus_id))
            .collect()
    }

    pub fn edges(&self) -> &[GroupBusRouteEdge] {
        &self.edges
    }

    pub fn group(&self, bus_id: BusId) -> Option<&GroupBusEntity> {
        self.entities.get(&bus_id)
    }

    pub fn groups(&self) -> &BTreeMap<BusId, GroupBusEntity> {
        &self.entities
    }

    pub fn nesting_depth(&self, bus_id: BusId) -> Option<usize> {
        self.depth_by_bus.get(&bus_id).copied()
    }

    pub fn ancestors_of_bus(&self, bus_id: BusId) -> Vec<BusId> {
        let mut ancestors = Vec::new();
        let mut current = bus_id;
        let mut seen = BTreeSet::new();
        seen.insert(current);
        while let Some(BusTarget::Bus(parent_id)) = self.bus_parent.get(&current).copied() {
            if !seen.insert(parent_id) {
                break;
            }
            ancestors.push(parent_id);
            current = parent_id;
        }
        ancestors
    }

    pub fn ancestors_of_track(&self, track_id: TrackId) -> Vec<BusId> {
        match self.track_parent.get(&track_id).copied() {
            Some(BusTarget::Bus(parent_id)) => {
                let mut ancestors = vec![parent_id];
                ancestors.extend(self.ancestors_of_bus(parent_id));
                ancestors
            }
            _ => Vec::new(),
        }
    }

    pub fn descendant_groups(&self, bus_id: BusId) -> Vec<BusId> {
        let mut result = BTreeSet::new();
        let mut stack = Vec::new();
        if let Some(entity) = self.entities.get(&bus_id) {
            stack.extend(entity.direct_child_groups.iter().copied());
        }
        while let Some(child_id) = stack.pop() {
            if result.insert(child_id)
                && let Some(child_entity) = self.entities.get(&child_id)
            {
                stack.extend(child_entity.direct_child_groups.iter().copied());
            }
        }
        result.into_iter().collect()
    }

    pub fn descendant_tracks(&self, bus_id: BusId) -> Vec<TrackId> {
        let mut tracks = BTreeSet::new();
        let mut groups = vec![bus_id];
        groups.extend(self.descendant_groups(bus_id));
        for group_id in groups {
            if let Some(entity) = self.entities.get(&group_id) {
                tracks.extend(entity.direct_tracks.iter().copied());
            }
        }
        tracks.into_iter().collect()
    }

    pub fn would_create_cycle(&self, source_bus: BusId, target: BusTarget) -> bool {
        match target {
            BusTarget::Master => false,
            BusTarget::Bus(target_bus_id) => {
                if source_bus == target_bus_id {
                    return true;
                }
                self.ancestors_of_bus(target_bus_id).contains(&source_bus)
            }
        }
    }

    pub fn effective_track_audibility(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> Option<EffectiveAudibility> {
        let track = project.tracks.get(&track_id)?;
        let any_solo = project_has_any_solo(project);
        let ancestors = self.ancestors_of_track(track_id);
        let muted_by_ancestor = ancestors
            .iter()
            .any(|id| project.buses.get(id).is_some_and(|bus| bus.mute));
        let soloed_by_ancestor = ancestors
            .iter()
            .any(|id| project.buses.get(id).is_some_and(|bus| bus.solo));
        let solo_active = track.solo || soloed_by_ancestor;
        let audible = !track.mute && !muted_by_ancestor && (!any_solo || solo_active);

        Some(EffectiveAudibility {
            muted_by_self: track.mute,
            muted_by_ancestor,
            soloed_by_self: track.solo,
            soloed_by_ancestor,
            soloed_by_descendant: false,
            audible,
        })
    }

    pub fn effective_bus_audibility(
        &self,
        project: &Project,
        bus_id: BusId,
    ) -> Option<EffectiveAudibility> {
        let bus = project.buses.get(&bus_id)?;
        let any_solo = project_has_any_solo(project);
        let ancestors = self.ancestors_of_bus(bus_id);
        let muted_by_ancestor = ancestors
            .iter()
            .any(|id| project.buses.get(id).is_some_and(|b| b.mute));
        let soloed_by_ancestor = ancestors
            .iter()
            .any(|id| project.buses.get(id).is_some_and(|b| b.solo));
        let desc_groups = self.descendant_groups(bus_id);
        let desc_tracks = self.descendant_tracks(bus_id);
        let soloed_by_descendant = desc_groups
            .iter()
            .any(|id| project.buses.get(id).is_some_and(|b| b.solo))
            || desc_tracks
                .iter()
                .any(|id| project.tracks.get(id).is_some_and(|t| t.solo));
        let solo_active = bus.solo || soloed_by_ancestor || soloed_by_descendant;
        let audible = !bus.mute && !muted_by_ancestor && (!any_solo || solo_active);

        Some(EffectiveAudibility {
            muted_by_self: bus.mute,
            muted_by_ancestor,
            soloed_by_self: bus.solo,
            soloed_by_ancestor,
            soloed_by_descendant,
            audible,
        })
    }
}

pub fn validate_group_bus_routing(project: &Project) -> Result<(), GroupBusTopologyError> {
    GroupBusTopology::from_project(project).map(|_| ())
}

fn project_has_any_solo(project: &Project) -> bool {
    project.tracks.values().any(|track| track.solo) || project.buses.values().any(|bus| bus.solo)
}

fn compute_deterministic_topo_order(
    buses: &BTreeMap<BusId, MixerBus>,
) -> Result<Vec<BusId>, GroupBusTopologyError> {
    if buses.is_empty() {
        return Ok(Vec::new());
    }

    let mut indegree: BTreeMap<BusId, usize> = buses.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<BusId, Vec<BusId>> =
        buses.keys().map(|&id| (id, Vec::new())).collect();

    for (&bus_id, bus) in buses {
        if let BusTarget::Bus(target_id) = bus.output_target {
            if let Some(neighbors) = adjacency.get_mut(&bus_id) {
                neighbors.push(target_id);
            }
            if let Some(deg) = indegree.get_mut(&target_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<BusId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut ordered = Vec::with_capacity(buses.len());

    while let Some(bus_id) = ready.pop_first() {
        ordered.push(bus_id);
        if let Some(neighbors) = adjacency.get(&bus_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if ordered.len() != buses.len() {
        let visited_set: BTreeSet<BusId> = ordered.into_iter().collect();
        let cycle_path = extract_deterministic_cycle_path(buses, &visited_set);
        return Err(GroupBusTopologyError::CycleDetected { cycle_path });
    }

    Ok(ordered)
}

fn extract_deterministic_cycle_path(
    buses: &BTreeMap<BusId, MixerBus>,
    visited_in_topo: &BTreeSet<BusId>,
) -> Vec<BusId> {
    for &start_id in buses.keys() {
        if visited_in_topo.contains(&start_id) {
            continue;
        }
        let mut path = Vec::new();
        let mut index_by_bus = BTreeMap::new();
        let mut current = start_id;
        loop {
            if let Some(&cycle_start_idx) = index_by_bus.get(&current) {
                let mut cycle = path[cycle_start_idx..].to_vec();
                cycle.push(current);
                return cycle;
            }
            index_by_bus.insert(current, path.len());
            path.push(current);
            match buses.get(&current).map(|bus| bus.output_target) {
                Some(BusTarget::Bus(next_id)) => current = next_id,
                _ => break,
            }
        }
    }
    Vec::new()
}
