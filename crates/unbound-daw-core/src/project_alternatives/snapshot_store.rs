use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio_clip::AudioAssetRef;
use crate::automation::{AutomationLane, ModulationRoute, Modulator};
use crate::bundle::sha256_hex;
use crate::group_bus::GroupBusMetadata;
use crate::id::{
    AudioAssetId, AutomationLaneId, BusId, IdAllocator, ModulationRouteId, ModulatorId,
    ProjectRevision, TrackId,
};
use crate::model::{MixerBus, Project, Track};
use crate::patch::{NonEmptyString, PatchGraph};
use crate::project_alternatives::error::ProjectAlternativesError;
use crate::project_alternatives::types::{
    PROJECT_ALTERNATIVES_EXTENSION_KEY, ProjectAlternativesDocument, ProjectSnapshotNode,
    SharedTrackBlob,
};
use crate::tempo_map::TempoMap;
use crate::timebase::{TickRange, Timebase};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ProjectHeaderBlob {
    pub name: NonEmptyString,
    pub revision: ProjectRevision,
    pub timebase: Timebase,
    pub loop_enabled: bool,
    pub loop_region: Option<TickRange>,
    pub id_allocator: IdAllocator,
    pub group_bus_meta: BTreeMap<BusId, GroupBusMetadata>,
    pub master_fx: Option<PatchGraph>,
    pub automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    pub modulators: BTreeMap<ModulatorId, Modulator>,
    pub modulation_routes: BTreeMap<ModulationRouteId, ModulationRoute>,
    pub audio_assets: BTreeMap<AudioAssetId, AudioAssetRef>,
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TempoMapBlob {
    pub tempo_map: Option<TempoMap>,
}

pub(crate) fn canonical_json_string<T: Serialize>(
    value: &T,
) -> Result<String, ProjectAlternativesError> {
    serde_json::to_string(value).map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))
}

pub(crate) type StoredProjectBlobs = (
    String,
    BTreeMap<TrackId, String>,
    BTreeMap<BusId, String>,
    String,
);

pub(crate) fn store_project_blobs(
    doc: &mut ProjectAlternativesDocument,
    project: &Project,
) -> Result<StoredProjectBlobs, ProjectAlternativesError> {
    let mut sanitized_extra = project.extra_fields.clone();
    sanitized_extra.remove(PROJECT_ALTERNATIVES_EXTENSION_KEY);

    let header = ProjectHeaderBlob {
        name: project.name.clone(),
        revision: project.revision,
        timebase: project.timebase,
        loop_enabled: project.loop_enabled,
        loop_region: project.loop_region,
        id_allocator: project.id_allocator.clone(),
        group_bus_meta: project.group_bus_meta.clone(),
        master_fx: project.master_fx.clone(),
        automation_lanes: project.automation_lanes.clone(),
        modulators: project.modulators.clone(),
        modulation_routes: project.modulation_routes.clone(),
        audio_assets: project.audio_assets.clone(),
        extra_fields: sanitized_extra,
    };
    let header_json = canonical_json_string(&header)?;
    let header_sha256 = sha256_hex(header_json.as_bytes());
    doc.header_blobs
        .entry(header_sha256.clone())
        .or_insert(header_json);

    let tempo_blob = TempoMapBlob {
        tempo_map: project.tempo_map.clone(),
    };
    let tempo_json = canonical_json_string(&tempo_blob)?;
    let tempo_map_sha256 = sha256_hex(tempo_json.as_bytes());
    doc.tempo_blobs
        .entry(tempo_map_sha256.clone())
        .or_insert(tempo_json);

    let mut track_hashes = BTreeMap::new();
    for (&track_id, track) in &project.tracks {
        let track_json = canonical_json_string(track)?;
        let content_sha256 = sha256_hex(track_json.as_bytes());
        doc.track_blobs
            .entry(content_sha256.clone())
            .or_insert_with(|| SharedTrackBlob {
                content_sha256: content_sha256.clone(),
                track_id,
                canonical_json: track_json,
            });
        track_hashes.insert(track_id, content_sha256);
    }

    let mut bus_hashes = BTreeMap::new();
    for (&bus_id, bus) in &project.buses {
        let bus_json = canonical_json_string(bus)?;
        let bus_sha256 = sha256_hex(bus_json.as_bytes());
        doc.bus_blobs.entry(bus_sha256.clone()).or_insert(bus_json);
        bus_hashes.insert(bus_id, bus_sha256);
    }

    Ok((header_sha256, track_hashes, bus_hashes, tempo_map_sha256))
}

pub(crate) fn verify_and_reconstruct_project(
    doc: &ProjectAlternativesDocument,
    node: &ProjectSnapshotNode,
) -> Result<Project, ProjectAlternativesError> {
    let header_json = doc
        .header_blobs
        .get(&node.header_sha256)
        .ok_or_else(|| ProjectAlternativesError::MissingBlob(node.header_sha256.clone()))?;
    if sha256_hex(header_json.as_bytes()) != node.header_sha256 {
        return Err(ProjectAlternativesError::IntegrityMismatch(
            node.header_sha256.clone(),
        ));
    }
    let header: ProjectHeaderBlob = serde_json::from_str(header_json)
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;

    let tempo_json = doc
        .tempo_blobs
        .get(&node.tempo_map_sha256)
        .ok_or_else(|| ProjectAlternativesError::MissingBlob(node.tempo_map_sha256.clone()))?;
    if sha256_hex(tempo_json.as_bytes()) != node.tempo_map_sha256 {
        return Err(ProjectAlternativesError::IntegrityMismatch(
            node.tempo_map_sha256.clone(),
        ));
    }
    let tempo_blob: TempoMapBlob = serde_json::from_str(tempo_json)
        .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;

    let mut tracks = BTreeMap::new();
    for (&track_id, hash) in &node.track_hashes {
        let blob = doc
            .track_blobs
            .get(hash)
            .ok_or_else(|| ProjectAlternativesError::MissingBlob(hash.clone()))?;
        if blob.content_sha256 != *hash || sha256_hex(blob.canonical_json.as_bytes()) != *hash {
            return Err(ProjectAlternativesError::IntegrityMismatch(hash.clone()));
        }
        let track: Track = serde_json::from_str(&blob.canonical_json)
            .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
        tracks.insert(track_id, track);
    }

    let mut buses = BTreeMap::new();
    for (&bus_id, hash) in &node.bus_hashes {
        let bus_json = doc
            .bus_blobs
            .get(hash)
            .ok_or_else(|| ProjectAlternativesError::MissingBlob(hash.clone()))?;
        if sha256_hex(bus_json.as_bytes()) != *hash {
            return Err(ProjectAlternativesError::IntegrityMismatch(hash.clone()));
        }
        let bus: MixerBus = serde_json::from_str(bus_json)
            .map_err(|e| ProjectAlternativesError::Serialization(e.to_string()))?;
        buses.insert(bus_id, bus);
    }

    Ok(Project {
        name: header.name,
        revision: header.revision,
        timebase: header.timebase,
        tempo_map: tempo_blob.tempo_map,
        loop_enabled: header.loop_enabled,
        loop_region: header.loop_region,
        id_allocator: header.id_allocator,
        tracks,
        buses,
        group_bus_meta: header.group_bus_meta,
        master_fx: header.master_fx,
        automation_lanes: header.automation_lanes,
        modulators: header.modulators,
        modulation_routes: header.modulation_routes,
        audio_assets: header.audio_assets,
        extra_fields: header.extra_fields,
    })
}
