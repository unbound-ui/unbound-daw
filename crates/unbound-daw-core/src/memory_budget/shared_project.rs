use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;
use std::sync::Arc;

use crate::audio_clip::AudioAssetRef;
use crate::automation::{AutomationLane, ModulationRoute, Modulator};
use crate::group_bus::GroupBusMetadata;
use crate::id::{
    AudioAssetId, AutomationLaneId, BusId, IdAllocator, ModulationRouteId, ModulatorId,
    ProjectRevision, TrackId,
};
use crate::model::{MixerBus, Project, Track};
use crate::patch::{NonEmptyString, PatchGraph};
use crate::tempo_map::TempoMap;
use crate::timebase::{TickRange, Timebase};

use super::estimator::{
    ARC_CONTROL_BLOCK_BYTES, BTREE_ENTRY_OVERHEAD_BYTES, estimate_audio_asset_ref_bytes,
    estimate_automation_lane_bytes, estimate_extra_fields_bytes, estimate_group_bus_meta_bytes,
    estimate_mixer_bus_bytes, estimate_modulation_route_bytes, estimate_modulator_bytes,
    estimate_patch_graph_bytes, estimate_tempo_map_bytes, estimate_track_bytes, usize_to_u64,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMetadata {
    pub name: NonEmptyString,
    pub revision: ProjectRevision,
    pub timebase: Timebase,
    pub tempo_map: Option<TempoMap>,
    pub loop_enabled: bool,
    pub loop_region: Option<TickRange>,
    pub id_allocator: IdAllocator,
    pub master_fx: Option<Arc<PatchGraph>>,
    pub extra_fields: Arc<BTreeMap<String, serde_json::Value>>,
}

impl ProjectMetadata {
    pub fn from_project(project: &Project) -> Self {
        Self {
            name: project.name.clone(),
            revision: project.revision,
            timebase: project.timebase,
            tempo_map: project.tempo_map.clone(),
            loop_enabled: project.loop_enabled,
            loop_region: project.loop_region,
            id_allocator: project.id_allocator.clone(),
            master_fx: project.master_fx.clone().map(Arc::new),
            extra_fields: Arc::new(project.extra_fields.clone()),
        }
    }

    pub fn from_project_sharing(project: &Project, base: &Self) -> Self {
        let master_fx = match (&project.master_fx, &base.master_fx) {
            (Some(next), Some(prev)) if **prev == *next => Some(Arc::clone(prev)),
            (Some(next), _) => Some(Arc::new(next.clone())),
            (None, _) => None,
        };
        let extra_fields = if *base.extra_fields == project.extra_fields {
            Arc::clone(&base.extra_fields)
        } else {
            Arc::new(project.extra_fields.clone())
        };
        Self {
            name: project.name.clone(),
            revision: project.revision,
            timebase: project.timebase,
            tempo_map: project.tempo_map.clone(),
            loop_enabled: project.loop_enabled,
            loop_region: project.loop_region,
            id_allocator: project.id_allocator.clone(),
            master_fx,
            extra_fields,
        }
    }

    pub fn estimate_bytes(&self) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>())
            .saturating_add(usize_to_u64(self.name.as_str().len()))
            .saturating_add(estimate_extra_fields_bytes(&self.id_allocator.extra_fields))
            .saturating_add(estimate_extra_fields_bytes(&self.extra_fields));
        if let Some(tempo_map) = &self.tempo_map {
            total = total.saturating_add(estimate_tempo_map_bytes(tempo_map));
        }
        if let Some(master_fx) = &self.master_fx {
            total = total.saturating_add(estimate_patch_graph_bytes(master_fx));
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralProjectSnapshot {
    pub metadata: Arc<ProjectMetadata>,
    pub tracks: BTreeMap<TrackId, Arc<Track>>,
    pub buses: BTreeMap<BusId, Arc<MixerBus>>,
    pub group_bus_meta: BTreeMap<BusId, Arc<GroupBusMetadata>>,
    pub automation_lanes: BTreeMap<AutomationLaneId, Arc<AutomationLane>>,
    pub modulators: BTreeMap<ModulatorId, Arc<Modulator>>,
    pub modulation_routes: BTreeMap<ModulationRouteId, Arc<ModulationRoute>>,
    pub audio_assets: BTreeMap<AudioAssetId, Arc<AudioAssetRef>>,
}

impl StructuralProjectSnapshot {
    pub fn from_project(project: &Project) -> Self {
        Self {
            metadata: Arc::new(ProjectMetadata::from_project(project)),
            tracks: wrap_map(&project.tracks),
            buses: wrap_map(&project.buses),
            group_bus_meta: wrap_map(&project.group_bus_meta),
            automation_lanes: wrap_map(&project.automation_lanes),
            modulators: wrap_map(&project.modulators),
            modulation_routes: wrap_map(&project.modulation_routes),
            audio_assets: wrap_map(&project.audio_assets),
        }
    }

    pub fn from_project_sharing(project: &Project, base: &Self) -> Self {
        let candidate_meta = ProjectMetadata::from_project_sharing(project, &base.metadata);
        let metadata = if *base.metadata == candidate_meta {
            Arc::clone(&base.metadata)
        } else {
            Arc::new(candidate_meta)
        };
        Self {
            metadata,
            tracks: share_map(&project.tracks, &base.tracks),
            buses: share_map(&project.buses, &base.buses),
            group_bus_meta: share_map(&project.group_bus_meta, &base.group_bus_meta),
            automation_lanes: share_map(&project.automation_lanes, &base.automation_lanes),
            modulators: share_map(&project.modulators, &base.modulators),
            modulation_routes: share_map(&project.modulation_routes, &base.modulation_routes),
            audio_assets: share_map(&project.audio_assets, &base.audio_assets),
        }
    }

    pub fn to_project(&self) -> Project {
        Project {
            name: self.metadata.name.clone(),
            revision: self.metadata.revision,
            timebase: self.metadata.timebase,
            tempo_map: self.metadata.tempo_map.clone(),
            loop_enabled: self.metadata.loop_enabled,
            loop_region: self.metadata.loop_region,
            id_allocator: self.metadata.id_allocator.clone(),
            tracks: unwrap_map(&self.tracks),
            buses: unwrap_map(&self.buses),
            group_bus_meta: unwrap_map(&self.group_bus_meta),
            master_fx: self.metadata.master_fx.as_deref().cloned(),
            automation_lanes: unwrap_map(&self.automation_lanes),
            modulators: unwrap_map(&self.modulators),
            modulation_routes: unwrap_map(&self.modulation_routes),
            audio_assets: unwrap_map(&self.audio_assets),
            extra_fields: (*self.metadata.extra_fields).clone(),
        }
    }

    pub fn revision(&self) -> ProjectRevision {
        self.metadata.revision
    }

    pub fn set_revision(&mut self, revision: ProjectRevision) {
        if self.metadata.revision != revision {
            Arc::make_mut(&mut self.metadata).revision = revision;
        }
    }

    pub fn update_track<F>(&mut self, track_id: TrackId, mutate: F) -> bool
    where
        F: FnOnce(&mut Track),
    {
        if let Some(track_arc) = self.tracks.get_mut(&track_id) {
            mutate(Arc::make_mut(track_arc));
            true
        } else {
            false
        }
    }

    pub fn insert_track(&mut self, track: Track) -> Option<Arc<Track>> {
        self.tracks.insert(track.id, Arc::new(track))
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> Option<Arc<Track>> {
        self.tracks.remove(&track_id)
    }

    pub fn update_automation_lane<F>(&mut self, lane_id: AutomationLaneId, mutate: F) -> bool
    where
        F: FnOnce(&mut AutomationLane),
    {
        if let Some(lane_arc) = self.automation_lanes.get_mut(&lane_id) {
            mutate(Arc::make_mut(lane_arc));
            true
        } else {
            false
        }
    }

    pub fn shared_track_count_with(&self, other: &Self) -> usize {
        self.tracks
            .iter()
            .filter(|(id, track)| {
                other
                    .tracks
                    .get(id)
                    .is_some_and(|rhs| Arc::ptr_eq(track, rhs))
            })
            .count()
    }

    pub fn estimate_unique_bytes(&self, seen_ptrs: &mut BTreeSet<usize>) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>());
        total = total.saturating_add(account_arc(&self.metadata, seen_ptrs, |meta| {
            meta.estimate_bytes()
        }));
        total = total.saturating_add(account_arc_map(
            &self.tracks,
            seen_ptrs,
            estimate_track_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.buses,
            seen_ptrs,
            estimate_mixer_bus_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.group_bus_meta,
            seen_ptrs,
            estimate_group_bus_meta_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.automation_lanes,
            seen_ptrs,
            estimate_automation_lane_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.modulators,
            seen_ptrs,
            estimate_modulator_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.modulation_routes,
            seen_ptrs,
            estimate_modulation_route_bytes,
        ));
        total = total.saturating_add(account_arc_map(
            &self.audio_assets,
            seen_ptrs,
            estimate_audio_asset_ref_bytes,
        ));
        total
    }
}

fn wrap_map<K: Copy + Ord, V: Clone>(source: &BTreeMap<K, V>) -> BTreeMap<K, Arc<V>> {
    source
        .iter()
        .map(|(&k, v)| (k, Arc::new(v.clone())))
        .collect()
}

fn share_map<K: Copy + Ord, V: Clone + PartialEq>(
    source: &BTreeMap<K, V>,
    base: &BTreeMap<K, Arc<V>>,
) -> BTreeMap<K, Arc<V>> {
    source
        .iter()
        .map(|(&k, v)| {
            let shared = match base.get(&k) {
                Some(prev) if **prev == *v => Arc::clone(prev),
                _ => Arc::new(v.clone()),
            };
            (k, shared)
        })
        .collect()
}

fn unwrap_map<K: Copy + Ord, V: Clone>(source: &BTreeMap<K, Arc<V>>) -> BTreeMap<K, V> {
    source.iter().map(|(&k, v)| (k, (**v).clone())).collect()
}

fn account_arc<T, F>(arc: &Arc<T>, seen_ptrs: &mut BTreeSet<usize>, estimator: F) -> u64
where
    F: FnOnce(&T) -> u64,
{
    let ptr = Arc::as_ptr(arc) as usize;
    if seen_ptrs.insert(ptr) {
        ARC_CONTROL_BLOCK_BYTES.saturating_add(estimator(arc))
    } else {
        0
    }
}

fn account_arc_map<K, V, F>(
    map: &BTreeMap<K, Arc<V>>,
    seen_ptrs: &mut BTreeSet<usize>,
    estimator: F,
) -> u64
where
    F: Fn(&V) -> u64,
{
    let entry_fixed = BTREE_ENTRY_OVERHEAD_BYTES
        .saturating_add(usize_to_u64(size_of::<K>()))
        .saturating_add(usize_to_u64(size_of::<Arc<V>>()));
    map.values().fold(0_u64, |acc, arc| {
        acc.saturating_add(entry_fixed)
            .saturating_add(account_arc(arc, seen_ptrs, &estimator))
    })
}
