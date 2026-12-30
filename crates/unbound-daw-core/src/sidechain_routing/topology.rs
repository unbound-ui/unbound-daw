use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::{BusId, TrackId};

use super::parallel_bus::{ParallelAudibilitySnapshot, parallel_bus_preset_spec};
use super::types::{
    MAX_PARALLEL_DRY_WET, MIN_PARALLEL_DRY_WET, ParallelBusPresetKind, ParallelBusRoute,
    SidechainFilterSpec, SidechainKeyRoute, SidechainNodeId, SidechainRoutingError,
    SidechainTapPoint,
};

pub fn format_cycle_path_zh(path: &[SidechainNodeId]) -> String {
    path.iter()
        .map(|node| node.display_label_zh())
        .collect::<Vec<_>>()
        .join(" → ")
}

pub fn detect_sidechain_cycle(
    edges: &[(SidechainNodeId, SidechainNodeId)],
) -> Option<Vec<SidechainNodeId>> {
    let mut adjacency: BTreeMap<SidechainNodeId, Vec<SidechainNodeId>> = BTreeMap::new();
    let mut nodes: BTreeSet<SidechainNodeId> = BTreeSet::new();

    for &(src, dst) in edges {
        if src == dst {
            return Some(vec![src, dst]);
        }
        nodes.insert(src);
        nodes.insert(dst);
        adjacency.entry(src).or_default().push(dst);
    }

    for targets in adjacency.values_mut() {
        targets.sort_unstable();
        targets.dedup();
    }

    let mut state: BTreeMap<SidechainNodeId, u8> = BTreeMap::new();
    let mut stack: Vec<SidechainNodeId> = Vec::new();

    for start in nodes {
        if state.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        if let Some(cycle) = dfs_find_cycle(start, &adjacency, &mut state, &mut stack) {
            return Some(cycle);
        }
    }

    None
}

fn dfs_find_cycle(
    node: SidechainNodeId,
    adjacency: &BTreeMap<SidechainNodeId, Vec<SidechainNodeId>>,
    state: &mut BTreeMap<SidechainNodeId, u8>,
    stack: &mut Vec<SidechainNodeId>,
) -> Option<Vec<SidechainNodeId>> {
    state.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for &next in neighbors {
            match state.get(&next).copied().unwrap_or(0) {
                1 => {
                    if let Some(pos) = stack.iter().position(|&item| item == next) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(next);
                        return Some(cycle);
                    }
                    return Some(vec![next, node, next]);
                }
                0 => {
                    if let Some(cycle) = dfs_find_cycle(next, adjacency, state, stack) {
                        return Some(cycle);
                    }
                }
                _ => {}
            }
        }
    }

    stack.pop();
    state.insert(node, 2);
    None
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidechainRoutingGraph {
    routes: BTreeMap<u64, SidechainKeyRoute>,
    parallel_buses: BTreeMap<BusId, ParallelBusRoute>,
    next_route_id: u64,
    next_bus_id: u64,
}

impl Default for SidechainRoutingGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl SidechainRoutingGraph {
    pub const fn new() -> Self {
        Self {
            routes: BTreeMap::new(),
            parallel_buses: BTreeMap::new(),
            next_route_id: 1,
            next_bus_id: 100,
        }
    }

    pub fn routes(&self) -> &BTreeMap<u64, SidechainKeyRoute> {
        &self.routes
    }

    pub fn parallel_buses(&self) -> &BTreeMap<BusId, ParallelBusRoute> {
        &self.parallel_buses
    }

    pub fn route(&self, route_id: u64) -> Option<&SidechainKeyRoute> {
        self.routes.get(&route_id)
    }

    pub fn parallel_bus(&self, bus_id: BusId) -> Option<&ParallelBusRoute> {
        self.parallel_buses.get(&bus_id)
    }

    pub fn routes_for_target(&self, target: SidechainNodeId) -> Vec<&SidechainKeyRoute> {
        self.routes
            .values()
            .filter(|route| route.target == target)
            .collect()
    }

    pub fn active_edges(&self) -> Vec<(SidechainNodeId, SidechainNodeId)> {
        let mut edges = Vec::with_capacity(self.routes.len() + self.parallel_buses.len() * 2);
        for route in self.routes.values() {
            edges.push((route.source, route.target));
        }
        for bus in self.parallel_buses.values() {
            let target = SidechainNodeId::Bus(bus.bus_id);
            for &track_id in &bus.source_tracks {
                edges.push((SidechainNodeId::Track(track_id), target));
            }
        }
        edges
    }

    pub fn add_route(
        &mut self,
        source: SidechainNodeId,
        target: SidechainNodeId,
        target_fx_slot: usize,
        tap_point: SidechainTapPoint,
        source_gain_db: f64,
        filter: SidechainFilterSpec,
    ) -> Result<u64, SidechainRoutingError> {
        self.add_route_with_external_edges(
            SidechainKeyRoute {
                id: 0,
                source,
                target,
                target_fx_slot,
                tap_point,
                source_gain_db,
                filter,
                key_listen: false,
                enabled: true,
            },
            &[],
        )
    }

    pub fn add_route_with_external_edges(
        &mut self,
        route: SidechainKeyRoute,
        external_audio_edges: &[(SidechainNodeId, SidechainNodeId)],
    ) -> Result<u64, SidechainRoutingError> {
        let candidate_id = self.next_route_id;
        let candidate = SidechainKeyRoute {
            id: candidate_id,
            key_listen: false,
            enabled: true,
            ..route
        };
        candidate.validate()?;

        if self.routes.values().any(|existing| {
            existing.source == candidate.source
                && existing.target == candidate.target
                && existing.target_fx_slot == candidate.target_fx_slot
        }) {
            return Err(SidechainRoutingError::DuplicateRoute {
                source_node: candidate.source,
                target: candidate.target,
                target_fx_slot: candidate.target_fx_slot,
            });
        }

        let mut edges = self.active_edges();
        edges.extend_from_slice(external_audio_edges);
        edges.push((candidate.source, candidate.target));
        if let Some(cycle) = detect_sidechain_cycle(&edges) {
            if cycle.len() == 2 && cycle[0] == cycle[1] {
                return Err(SidechainRoutingError::SelfLoop { node: cycle[0] });
            }
            let summary = format_cycle_path_zh(&cycle);
            return Err(SidechainRoutingError::CycleDetected {
                path: cycle,
                summary,
            });
        }

        self.routes.insert(candidate_id, candidate);
        self.next_route_id = candidate_id.saturating_add(1);
        Ok(candidate_id)
    }

    pub fn remove_route(
        &mut self,
        route_id: u64,
    ) -> Result<SidechainKeyRoute, SidechainRoutingError> {
        self.routes
            .remove(&route_id)
            .ok_or(SidechainRoutingError::RouteNotFound(route_id))
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: u64,
        enabled: bool,
    ) -> Result<(), SidechainRoutingError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(SidechainRoutingError::RouteNotFound(route_id))?;
        route.enabled = enabled;
        Ok(())
    }

    pub fn set_route_key_listen(
        &mut self,
        route_id: u64,
        key_listen: bool,
    ) -> Result<(), SidechainRoutingError> {
        if !self.routes.contains_key(&route_id) {
            return Err(SidechainRoutingError::RouteNotFound(route_id));
        }
        for (&id, route) in &mut self.routes {
            if id == route_id {
                route.key_listen = key_listen;
            } else if key_listen {
                route.key_listen = false;
            }
        }
        Ok(())
    }

    pub fn update_route_params(
        &mut self,
        route_id: u64,
        tap_point: SidechainTapPoint,
        source_gain_db: f64,
        filter: SidechainFilterSpec,
    ) -> Result<(), SidechainRoutingError> {
        let current = self
            .routes
            .get(&route_id)
            .ok_or(SidechainRoutingError::RouteNotFound(route_id))?;
        let mut updated = current.clone();
        updated.tap_point = tap_point;
        updated.source_gain_db = source_gain_db;
        updated.filter = filter;
        updated.validate()?;
        self.routes.insert(route_id, updated);
        Ok(())
    }

    pub fn create_parallel_bus(
        &mut self,
        preset: ParallelBusPresetKind,
        source_tracks: Vec<TrackId>,
        custom_name: Option<String>,
    ) -> Result<ParallelBusRoute, SidechainRoutingError> {
        if source_tracks.is_empty() {
            return Err(SidechainRoutingError::EmptySourceTracks);
        }
        let mut deduped = source_tracks;
        deduped.sort_unstable();
        deduped.dedup();

        let bus_id = BusId::new(self.next_bus_id);
        let spec = parallel_bus_preset_spec(preset);
        let name = custom_name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| spec.default_bus_name.to_string());

        let bus = ParallelBusRoute {
            bus_id,
            name,
            preset,
            source_tracks: deduped,
            tap_point: spec.tap_point,
            dry_wet_mix: spec.default_dry_wet,
            solo_safe: true,
            phase_invert: false,
            send_gain_db: spec.default_send_gain_db,
            filter: spec.default_filter,
            expected_latency_samples: 0,
        };
        bus.validate()?;

        let mut edges = self.active_edges();
        let target = SidechainNodeId::Bus(bus_id);
        for &track_id in &bus.source_tracks {
            edges.push((SidechainNodeId::Track(track_id), target));
        }
        if let Some(cycle) = detect_sidechain_cycle(&edges) {
            let summary = format_cycle_path_zh(&cycle);
            return Err(SidechainRoutingError::CycleDetected {
                path: cycle,
                summary,
            });
        }

        self.parallel_buses.insert(bus_id, bus.clone());
        self.next_bus_id = self.next_bus_id.saturating_add(1);
        Ok(bus)
    }

    pub fn set_parallel_bus_dry_wet(
        &mut self,
        bus_id: BusId,
        dry_wet_mix: f64,
    ) -> Result<(), SidechainRoutingError> {
        if !dry_wet_mix.is_finite()
            || !(MIN_PARALLEL_DRY_WET..=MAX_PARALLEL_DRY_WET).contains(&dry_wet_mix)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "干湿混合比",
                detail: format!(
                    "混合比 {:.2} 超出有效范围（{:.1}–{:.1}）",
                    dry_wet_mix, MIN_PARALLEL_DRY_WET, MAX_PARALLEL_DRY_WET
                ),
            });
        }
        let bus = self
            .parallel_buses
            .get_mut(&bus_id)
            .ok_or(SidechainRoutingError::ParallelBusNotFound(bus_id))?;
        bus.dry_wet_mix = dry_wet_mix;
        Ok(())
    }

    pub fn set_parallel_bus_solo_safe(
        &mut self,
        bus_id: BusId,
        solo_safe: bool,
    ) -> Result<(), SidechainRoutingError> {
        let bus = self
            .parallel_buses
            .get_mut(&bus_id)
            .ok_or(SidechainRoutingError::ParallelBusNotFound(bus_id))?;
        bus.solo_safe = solo_safe;
        Ok(())
    }

    pub fn set_parallel_bus_phase_invert(
        &mut self,
        bus_id: BusId,
        phase_invert: bool,
    ) -> Result<(), SidechainRoutingError> {
        let bus = self
            .parallel_buses
            .get_mut(&bus_id)
            .ok_or(SidechainRoutingError::ParallelBusNotFound(bus_id))?;
        bus.phase_invert = phase_invert;
        Ok(())
    }

    pub fn remove_parallel_bus(
        &mut self,
        bus_id: BusId,
    ) -> Result<ParallelBusRoute, SidechainRoutingError> {
        self.parallel_buses
            .remove(&bus_id)
            .ok_or(SidechainRoutingError::ParallelBusNotFound(bus_id))
    }

    pub fn evaluate_parallel_audibility(
        &self,
        soloed_tracks: &BTreeSet<TrackId>,
        muted_tracks: &BTreeSet<TrackId>,
        soloed_buses: &BTreeSet<BusId>,
        muted_buses: &BTreeSet<BusId>,
    ) -> ParallelAudibilitySnapshot {
        let any_solo = !soloed_tracks.is_empty() || !soloed_buses.is_empty();
        let mut bus_audible = BTreeMap::new();
        let mut active_source_tracks = BTreeMap::new();

        for (&bus_id, bus) in &self.parallel_buses {
            let bus_muted = muted_buses.contains(&bus_id);
            let bus_soloed = soloed_buses.contains(&bus_id);

            let audible_sources: Vec<TrackId> = bus
                .source_tracks
                .iter()
                .copied()
                .filter(|tid| {
                    if muted_tracks.contains(tid) {
                        return false;
                    }
                    if any_solo {
                        soloed_tracks.contains(tid) || bus_soloed
                    } else {
                        true
                    }
                })
                .collect();

            let is_bus_open = if bus_muted {
                false
            } else if any_solo {
                bus_soloed || (bus.solo_safe && !audible_sources.is_empty())
            } else {
                true
            };

            let audible = is_bus_open && !audible_sources.is_empty();
            bus_audible.insert(bus_id, audible);
            active_source_tracks.insert(bus_id, audible_sources);
        }

        ParallelAudibilitySnapshot {
            any_solo_active: any_solo,
            bus_audible,
            active_source_tracks,
        }
    }
}
