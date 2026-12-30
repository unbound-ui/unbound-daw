use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::id::TrackId;
use crate::model::Project;
use crate::timebase::{BpmMilli, TimeSignature, Timebase};

use super::dto::{BRIDGE_SCHEMA_VERSION_V1, LaunchQuantizeDto};
use super::error::SessionBridgeError;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SlotPlaybackState {
    #[default]
    Stopped,
    Queued,
    Playing {
        phase_ticks: u64,
    },
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackPerformanceState {
    pub track_id: TrackId,
    pub active_scene_index: Option<u16>,
    pub queued_scene_index: Option<u16>,
    pub playback_state: SlotPlaybackState,
    pub mute: bool,
    pub solo: bool,
    pub record_arm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatrixCaptureInput {
    pub active_scene_index: Option<u16>,
    pub queued_scene_index: Option<u16>,
    pub global_quantize: LaunchQuantizeDto,
    pub active_slots: BTreeMap<TrackId, u16>,
    pub queued_slots: BTreeMap<TrackId, u16>,
    pub playback_states: BTreeMap<TrackId, SlotPlaybackState>,
    pub custom_tags: BTreeMap<String, String>,
}

impl Default for MatrixCaptureInput {
    fn default() -> Self {
        Self {
            active_scene_index: None,
            queued_scene_index: None,
            global_quantize: LaunchQuantizeDto::Bar1,
            active_slots: BTreeMap::new(),
            queued_slots: BTreeMap::new(),
            playback_states: BTreeMap::new(),
            custom_tags: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceSnapshot {
    pub schema_version: u32,
    pub snapshot_id: u64,
    pub name: String,
    pub active_scene_index: Option<u16>,
    pub queued_scene_index: Option<u16>,
    pub global_quantize: LaunchQuantizeDto,
    pub global_bpm_milli: BpmMilli,
    pub global_time_signature: TimeSignature,
    pub track_states: BTreeMap<TrackId, TrackPerformanceState>,
    pub active_slots: BTreeMap<TrackId, u16>,
    pub custom_tags: BTreeMap<String, String>,
    pub fnv1a_64_checksum: u64,
}

impl PerformanceSnapshot {
    pub fn capture_from_project(
        snapshot_id: u64,
        name: impl Into<String>,
        project: &Project,
        matrix: &MatrixCaptureInput,
    ) -> Result<Self, SessionBridgeError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(SessionBridgeError::SnapshotInvalidField(
                "snapshot name must not be empty".to_owned(),
            ));
        }

        let mut track_states = BTreeMap::new();
        let mut normalized_active_slots = BTreeMap::new();

        for (track_id, track) in &project.tracks {
            let active_scene_index = matrix.active_slots.get(track_id).copied();
            if let Some(scene) = active_scene_index {
                normalized_active_slots.insert(*track_id, scene);
            }
            let queued_scene_index = matrix.queued_slots.get(track_id).copied();
            let playback_state = matrix
                .playback_states
                .get(track_id)
                .copied()
                .unwrap_or_else(|| {
                    if active_scene_index.is_some() {
                        SlotPlaybackState::Playing { phase_ticks: 0 }
                    } else if queued_scene_index.is_some() {
                        SlotPlaybackState::Queued
                    } else {
                        SlotPlaybackState::Stopped
                    }
                });

            track_states.insert(
                *track_id,
                TrackPerformanceState {
                    track_id: *track_id,
                    active_scene_index,
                    queued_scene_index,
                    playback_state,
                    mute: track.mute,
                    solo: track.solo,
                    record_arm: track.record_arm.armed,
                },
            );
        }

        let mut snapshot = Self {
            schema_version: BRIDGE_SCHEMA_VERSION_V1,
            snapshot_id,
            name: name_str,
            active_scene_index: matrix.active_scene_index,
            queued_scene_index: matrix.queued_scene_index,
            global_quantize: matrix.global_quantize,
            global_bpm_milli: project.timebase.bpm_milli(),
            global_time_signature: project.timebase.time_signature(),
            track_states,
            active_slots: normalized_active_slots,
            custom_tags: matrix.custom_tags.clone(),
            fnv1a_64_checksum: 0,
        };
        snapshot.fnv1a_64_checksum = snapshot.compute_checksum()?;
        Ok(snapshot)
    }

    pub fn compute_checksum(&self) -> Result<u64, SessionBridgeError> {
        let mut clone = self.clone();
        clone.fnv1a_64_checksum = 0;
        let json = serde_json::to_string(&clone)
            .map_err(|err| SessionBridgeError::Json(err.to_string()))?;
        Ok(fnv1a_64(json.as_bytes()))
    }

    pub fn verify_checksum(&self) -> Result<bool, SessionBridgeError> {
        Ok(self.compute_checksum()? == self.fnv1a_64_checksum)
    }

    pub fn validate(&self) -> Result<(), SessionBridgeError> {
        if self.schema_version != BRIDGE_SCHEMA_VERSION_V1 {
            return Err(SessionBridgeError::SnapshotSchemaMismatch {
                expected: BRIDGE_SCHEMA_VERSION_V1,
                actual: self.schema_version,
            });
        }
        if self.name.trim().is_empty() {
            return Err(SessionBridgeError::SnapshotInvalidField(
                "snapshot name must not be empty".to_owned(),
            ));
        }
        let actual = self.compute_checksum()?;
        if actual != self.fnv1a_64_checksum {
            return Err(SessionBridgeError::SnapshotChecksumMismatch {
                expected: self.fnv1a_64_checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn restore_to_project(
        &self,
        project: &mut Project,
    ) -> Result<BTreeMap<TrackId, TrackPerformanceState>, SessionBridgeError> {
        self.validate()?;

        for track_id in self.track_states.keys() {
            if !project.tracks.contains_key(track_id) {
                return Err(SessionBridgeError::TrackNotFound(*track_id));
            }
        }

        for (track_id, state) in &self.track_states {
            if let Some(track) = project.tracks.get_mut(track_id) {
                track.mute = state.mute;
                track.solo = state.solo;
                track.record_arm.armed = state.record_arm;
            }
        }

        project.timebase = Timebase::new(self.global_bpm_milli, self.global_time_signature);
        Ok(self.track_states.clone())
    }

    pub fn to_canonical_json(&self) -> Result<String, SessionBridgeError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| SessionBridgeError::Json(err.to_string()))
    }

    pub fn from_canonical_json(json: &str) -> Result<Self, SessionBridgeError> {
        let parsed: Self =
            serde_json::from_str(json).map_err(|err| SessionBridgeError::Json(err.to_string()))?;
        parsed.validate()?;
        Ok(parsed)
    }
}
