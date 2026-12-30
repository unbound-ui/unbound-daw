use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::audio_clip::AudioClip;
use crate::automation::{AutomationLane, AutomationTarget};
use crate::bundle::sha256_hex;
use crate::freeze::TrackFreezeState;
use crate::id::{AudioAssetId, AudioClipId, AutomationLaneId, ClipId, SendId, TrackId};
use crate::model::{BusSend, BusTarget, GainDb, MidiClip, Pan, Project, Track};
use crate::patch::{NonEmptyString, PatchGraph};
use crate::timebase::{Tick, TickDuration};

use super::ProjectFreezeRollbackState;
use super::error::FreezeRollbackError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BounceSnapshotId(u64);

impl BounceSnapshotId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackStateFingerprint {
    pub midi_clips_sha256: String,
    pub patch_graph_sha256: String,
    pub routing_and_sends_sha256: String,
    pub automation_refs_sha256: String,
    pub combined_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BounceRollbackSnapshot {
    pub id: BounceSnapshotId,
    pub track_id: TrackId,
    pub version_number: u32,
    pub created_at_unix_secs: u64,
    pub label: String,
    pub note: String,
    pub bounced_asset_id: Option<AudioAssetId>,
    pub source_clips: BTreeMap<ClipId, MidiClip>,
    pub source_audio_clips: BTreeMap<AudioClipId, AudioClip>,
    pub source_patch: PatchGraph,
    pub source_output_target: BusTarget,
    pub source_sends: BTreeMap<SendId, BusSend>,
    pub source_gain_db: GainDb,
    pub source_pan: Pan,
    pub source_mute: bool,
    pub source_solo: bool,
    pub source_automation_lanes: BTreeMap<AutomationLaneId, AutomationLane>,
    pub source_freeze_state: TrackFreezeState,
    pub fingerprint: TrackStateFingerprint,
}

impl BounceRollbackSnapshot {
    pub fn referenced_asset_ids(&self) -> BTreeSet<AudioAssetId> {
        let mut ids = BTreeSet::new();
        if let Some(asset_id) = self.bounced_asset_id {
            ids.insert(asset_id);
        }
        for clip in self.source_audio_clips.values() {
            ids.insert(clip.asset_id);
        }
        if let Some(meta) = self.source_freeze_state.meta() {
            ids.insert(meta.asset_id);
        }
        ids
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BounceRollbackStack {
    pub track_id: Option<TrackId>,
    pub entries: Vec<BounceRollbackSnapshot>,
    pub active_snapshot_id: Option<BounceSnapshotId>,
}

impl BounceRollbackStack {
    pub const fn new(track_id: TrackId) -> Self {
        Self {
            track_id: Some(track_id),
            entries: Vec::new(),
            active_snapshot_id: None,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn latest(&self) -> Option<&BounceRollbackSnapshot> {
        self.entries.last()
    }

    pub fn get(&self, snapshot_id: BounceSnapshotId) -> Option<&BounceRollbackSnapshot> {
        self.entries.iter().find(|entry| entry.id == snapshot_id)
    }

    pub fn next_version_number(&self) -> u32 {
        self.entries
            .last()
            .map_or(1, |entry| entry.version_number.saturating_add(1))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceInPlaceSnapshotRequest {
    pub track_id: TrackId,
    pub bounced_asset_id: AudioAssetId,
    pub clip_name: String,
    pub start_tick: Tick,
    pub duration_ticks: TickDuration,
    pub label: String,
    pub note: String,
    pub created_at_unix_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceInPlaceSnapshotOutcome {
    pub snapshot_id: BounceSnapshotId,
    pub version_number: u32,
    pub created_audio_clip_id: AudioClipId,
    pub fingerprint: TrackStateFingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub track_id: TrackId,
    pub snapshot_id: BounceSnapshotId,
    pub restored_version_number: u32,
    pub restored_midi_clip_count: usize,
    pub restored_automation_lane_count: usize,
    pub verified_fingerprint: TrackStateFingerprint,
}

#[derive(Serialize)]
struct RoutingFingerprintPayload<'a> {
    output_target: BusTarget,
    sends: &'a BTreeMap<SendId, BusSend>,
    gain_db: GainDb,
    pan: Pan,
    mute: bool,
    solo: bool,
}

fn lane_targets_track(target: &AutomationTarget, track_id: TrackId) -> bool {
    match target {
        AutomationTarget::TrackGainDb { track_id: id }
        | AutomationTarget::TrackPan { track_id: id }
        | AutomationTarget::TrackSendGainDb { track_id: id, .. }
        | AutomationTarget::TrackNodeParam { track_id: id, .. } => *id == track_id,
        _ => false,
    }
}

fn remap_lane_target_track(target: &AutomationTarget, new_track_id: TrackId) -> AutomationTarget {
    match target {
        AutomationTarget::TrackGainDb { .. } => AutomationTarget::TrackGainDb {
            track_id: new_track_id,
        },
        AutomationTarget::TrackPan { .. } => AutomationTarget::TrackPan {
            track_id: new_track_id,
        },
        AutomationTarget::TrackSendGainDb { send_id, .. } => AutomationTarget::TrackSendGainDb {
            track_id: new_track_id,
            send_id: *send_id,
        },
        AutomationTarget::TrackNodeParam {
            node_id, param_key, ..
        } => AutomationTarget::TrackNodeParam {
            track_id: new_track_id,
            node_id: *node_id,
            param_key: param_key.clone(),
        },
        other => other.clone(),
    }
}

fn collect_track_automation_lanes(
    project: &Project,
    track_id: TrackId,
) -> BTreeMap<AutomationLaneId, AutomationLane> {
    project
        .automation_lanes
        .iter()
        .filter(|(_, lane)| lane_targets_track(&lane.target, track_id))
        .map(|(&id, lane)| (id, lane.clone()))
        .collect()
}

fn hash_serializable<T: Serialize>(value: &T) -> Result<String, FreezeRollbackError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
    Ok(sha256_hex(&bytes))
}

pub fn compute_track_fingerprint(
    project: &Project,
    track_id: TrackId,
) -> Result<TrackStateFingerprint, FreezeRollbackError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(track_id))?;
    let midi_clips_sha256 = hash_serializable(&track.clips)?;
    let patch_graph_sha256 = hash_serializable(&track.patch)?;
    let routing_payload = RoutingFingerprintPayload {
        output_target: track.output_target,
        sends: &track.sends,
        gain_db: track.gain_db,
        pan: track.pan,
        mute: track.mute,
        solo: track.solo,
    };
    let routing_and_sends_sha256 = hash_serializable(&routing_payload)?;
    let lanes = collect_track_automation_lanes(project, track_id);
    let automation_refs_sha256 = hash_serializable(&lanes)?;
    let combined_input = format!(
        "{midi_clips_sha256}:{patch_graph_sha256}:{routing_and_sends_sha256}:{automation_refs_sha256}"
    );
    let combined_sha256 = sha256_hex(combined_input.as_bytes());
    Ok(TrackStateFingerprint {
        midi_clips_sha256,
        patch_graph_sha256,
        routing_and_sends_sha256,
        automation_refs_sha256,
        combined_sha256,
    })
}

pub fn capture_bounce_snapshot(
    project: &Project,
    state: &mut ProjectFreezeRollbackState,
    track_id: TrackId,
    bounced_asset_id: Option<AudioAssetId>,
    label: String,
    note: String,
    created_at_unix_secs: u64,
) -> Result<BounceRollbackSnapshot, FreezeRollbackError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(track_id))?;
    let fingerprint = compute_track_fingerprint(project, track_id)?;
    let source_automation_lanes = collect_track_automation_lanes(project, track_id);
    let snapshot_id = state.allocate_snapshot_id();
    let stack = state
        .rollback_stacks
        .entry(track_id)
        .or_insert_with(|| BounceRollbackStack::new(track_id));
    let version_number = stack.next_version_number();
    let resolved_label = if label.trim().is_empty() {
        format!("并轨快照 #{version_number}")
    } else {
        label
    };
    let snapshot = BounceRollbackSnapshot {
        id: snapshot_id,
        track_id,
        version_number,
        created_at_unix_secs,
        label: resolved_label,
        note,
        bounced_asset_id,
        source_clips: track.clips.clone(),
        source_audio_clips: track.audio_clips.clone(),
        source_patch: track.patch.clone(),
        source_output_target: track.output_target,
        source_sends: track.sends.clone(),
        source_gain_db: track.gain_db,
        source_pan: track.pan,
        source_mute: track.mute,
        source_solo: track.solo,
        source_automation_lanes,
        source_freeze_state: track.freeze_state.clone(),
        fingerprint,
    };
    stack.entries.push(snapshot.clone());
    stack.active_snapshot_id = Some(snapshot_id);
    Ok(snapshot)
}

pub fn execute_bounce_in_place_with_snapshot(
    project: &mut Project,
    state: &mut ProjectFreezeRollbackState,
    request: &BounceInPlaceSnapshotRequest,
) -> Result<BounceInPlaceSnapshotOutcome, FreezeRollbackError> {
    if !project.tracks.contains_key(&request.track_id) {
        return Err(FreezeRollbackError::TrackNotFound(request.track_id));
    }
    if !project.audio_assets.contains_key(&request.bounced_asset_id) {
        return Err(FreezeRollbackError::AudioAssetNotFound {
            track_id: request.track_id,
            asset_id: request.bounced_asset_id,
        });
    }
    let clip_name = NonEmptyString::new(request.clip_name.clone())
        .map_err(|err| FreezeRollbackError::InvalidTrackName(err.to_string()))?;

    let snapshot = capture_bounce_snapshot(
        project,
        state,
        request.track_id,
        Some(request.bounced_asset_id),
        request.label.clone(),
        request.note.clone(),
        request.created_at_unix_secs,
    )?;

    let audio_clip_id = project
        .id_allocator
        .allocate_audio_clip()
        .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
    let gain_db =
        GainDb::new(0.0).map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
    let audio_clip = AudioClip {
        id: audio_clip_id,
        asset_id: request.bounced_asset_id,
        name: clip_name,
        start: request.start_tick,
        duration: request.duration_ticks,
        source_offset_frames: 0,
        gain_db,
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: Default::default(),
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };

    let track = project
        .tracks
        .get_mut(&request.track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(request.track_id))?;
    track.clips.clear();
    track.audio_clips.clear();
    track.audio_clips.insert(audio_clip_id, audio_clip);
    track.freeze_state = TrackFreezeState::Unfrozen;
    state.partial_freezes.remove(&request.track_id);

    Ok(BounceInPlaceSnapshotOutcome {
        snapshot_id: snapshot.id,
        version_number: snapshot.version_number,
        created_audio_clip_id: audio_clip_id,
        fingerprint: snapshot.fingerprint,
    })
}

pub fn rollback_track_to_snapshot(
    project: &mut Project,
    state: &mut ProjectFreezeRollbackState,
    track_id: TrackId,
    snapshot_id: BounceSnapshotId,
) -> Result<RollbackOutcome, FreezeRollbackError> {
    let snapshot = state
        .rollback_stacks
        .get(&track_id)
        .and_then(|stack| stack.get(snapshot_id))
        .cloned()
        .ok_or(FreezeRollbackError::SnapshotNotFound {
            track_id,
            snapshot_id,
        })?;

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(FreezeRollbackError::TrackNotFound(track_id))?;
    track.clips = snapshot.source_clips.clone();
    track.audio_clips = snapshot.source_audio_clips.clone();
    track.patch = snapshot.source_patch.clone();
    track.output_target = snapshot.source_output_target;
    track.sends = snapshot.source_sends.clone();
    track.gain_db = snapshot.source_gain_db;
    track.pan = snapshot.source_pan;
    track.mute = snapshot.source_mute;
    track.solo = snapshot.source_solo;
    track.freeze_state = snapshot.source_freeze_state.clone();

    project
        .automation_lanes
        .retain(|_, lane| !lane_targets_track(&lane.target, track_id));
    for (lane_id, lane) in &snapshot.source_automation_lanes {
        project.automation_lanes.insert(*lane_id, lane.clone());
    }

    let verified_fingerprint = compute_track_fingerprint(project, track_id)?;
    if verified_fingerprint != snapshot.fingerprint {
        return Err(FreezeRollbackError::RollbackHashMismatch {
            track_id,
            expected: snapshot.fingerprint.combined_sha256,
            actual: verified_fingerprint.combined_sha256,
        });
    }

    if let Some(stack) = state.rollback_stacks.get_mut(&track_id) {
        stack.active_snapshot_id = Some(snapshot_id);
    }
    state.partial_freezes.remove(&track_id);

    Ok(RollbackOutcome {
        track_id,
        snapshot_id,
        restored_version_number: snapshot.version_number,
        restored_midi_clip_count: snapshot.source_clips.len(),
        restored_automation_lane_count: snapshot.source_automation_lanes.len(),
        verified_fingerprint,
    })
}

pub fn derive_comparison_track_from_snapshot(
    project: &mut Project,
    state: &ProjectFreezeRollbackState,
    source_track_id: TrackId,
    snapshot_id: BounceSnapshotId,
    new_track_name: String,
) -> Result<TrackId, FreezeRollbackError> {
    let snapshot = state
        .rollback_stacks
        .get(&source_track_id)
        .and_then(|stack| stack.get(snapshot_id))
        .cloned()
        .ok_or(FreezeRollbackError::SnapshotNotFound {
            track_id: source_track_id,
            snapshot_id,
        })?;
    let source_color = project
        .tracks
        .get(&source_track_id)
        .map_or(0, |track| track.color_index);
    let validated_name = NonEmptyString::new(new_track_name)
        .map_err(|err| FreezeRollbackError::InvalidTrackName(err.to_string()))?;

    let new_track_id = project
        .id_allocator
        .allocate_track()
        .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;

    let mut remapped_clips = BTreeMap::new();
    for clip in snapshot.source_clips.values() {
        let new_clip_id = project
            .id_allocator
            .allocate_clip()
            .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
        let mut cloned_clip = clip.clone();
        cloned_clip.id = new_clip_id;
        remapped_clips.insert(new_clip_id, cloned_clip);
    }

    let mut remapped_audio_clips = BTreeMap::new();
    for clip in snapshot.source_audio_clips.values() {
        let new_audio_clip_id = project
            .id_allocator
            .allocate_audio_clip()
            .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
        let mut cloned_clip = clip.clone();
        cloned_clip.id = new_audio_clip_id;
        remapped_audio_clips.insert(new_audio_clip_id, cloned_clip);
    }

    let derived_track = Track {
        id: new_track_id,
        name: validated_name,
        mute: false,
        solo: false,
        gain_db: snapshot.source_gain_db,
        pan: snapshot.source_pan,
        color_index: source_color,
        output_target: snapshot.source_output_target,
        sends: snapshot.source_sends.clone(),
        record_arm: Default::default(),
        patch: snapshot.source_patch.clone(),
        clips: remapped_clips,
        audio_clips: remapped_audio_clips,
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(new_track_id, derived_track);

    for lane in snapshot.source_automation_lanes.values() {
        let new_lane_id = project
            .id_allocator
            .allocate_automation_lane()
            .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
        let mut cloned_lane = lane.clone();
        cloned_lane.id = new_lane_id;
        cloned_lane.target = remap_lane_target_track(&lane.target, new_track_id);
        project.automation_lanes.insert(new_lane_id, cloned_lane);
    }

    Ok(new_track_id)
}
