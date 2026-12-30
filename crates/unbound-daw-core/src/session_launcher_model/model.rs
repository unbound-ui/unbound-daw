use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::{AudioClipId, ClipId, TrackId};
use crate::model::MAX_TRACK_COLOR_INDEX;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature};

use super::error::SessionLauncherModelError;
use super::follow_action::FollowActionSpec;
use super::quantize::{LaunchQuantizeGrid, LegatoPolicy};

pub const LIVE_SESSION_EXTENSION_KEY: &str = "live_session_launcher_v1";
pub const LIVE_SESSION_SCHEMA_VERSION: u32 = 1;
pub const MAX_SESSION_TRACKS: usize = 64;
pub const MAX_SESSION_SCENES: usize = 128;
pub const MAX_SESSION_SCENE_INDEX: u16 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionClipRef {
    Midi(ClipId),
    Audio(AudioClipId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipLaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotPlaybackState {
    Empty,
    Stopped,
    QueuedToPlay,
    Playing,
    QueuedToStop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSceneSpec {
    pub scene_index: u16,
    pub name: String,
    pub bpm_override: Option<BpmMilli>,
    pub time_signature_override: Option<TimeSignature>,
    pub color_index: Option<u8>,
}

impl SessionSceneSpec {
    pub fn new(scene_index: u16, name: impl Into<String>) -> Self {
        Self {
            scene_index,
            name: name.into(),
            bpm_override: None,
            time_signature_override: None,
            color_index: None,
        }
    }

    pub fn validate(&self) -> Result<(), SessionLauncherModelError> {
        if self.scene_index > MAX_SESSION_SCENE_INDEX {
            return Err(SessionLauncherModelError::SceneIndexOutOfRange {
                scene_index: self.scene_index,
                max_index: MAX_SESSION_SCENE_INDEX,
            });
        }
        if self.name.trim().is_empty() {
            return Err(SessionLauncherModelError::EmptySceneName {
                scene_index: self.scene_index,
            });
        }
        if let Some(color_index) = self.color_index
            && color_index > MAX_TRACK_COLOR_INDEX
        {
            return Err(SessionLauncherModelError::InvalidColorIndex {
                color_index,
                max_index: MAX_TRACK_COLOR_INDEX,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionClipSlot {
    pub track_id: TrackId,
    pub scene_index: u16,
    pub clip_ref: Option<SessionClipRef>,
    pub loop_start_tick: u64,
    pub loop_length_ticks: u64,
    pub launch_mode: ClipLaunchMode,
    pub quantize_override: LaunchQuantizeGrid,
    pub legato: LegatoPolicy,
    pub follow_action: FollowActionSpec,
    pub playback_state: SlotPlaybackState,
}

impl SessionClipSlot {
    pub fn new_empty(track_id: TrackId, scene_index: u16) -> Self {
        Self {
            track_id,
            scene_index,
            clip_ref: None,
            loop_start_tick: 0,
            loop_length_ticks: 0,
            launch_mode: ClipLaunchMode::Trigger,
            quantize_override: LaunchQuantizeGrid::Global,
            legato: LegatoPolicy::default(),
            follow_action: FollowActionSpec::default(),
            playback_state: SlotPlaybackState::Empty,
        }
    }

    pub fn new_clip(
        track_id: TrackId,
        scene_index: u16,
        clip_ref: SessionClipRef,
        loop_start_tick: u64,
        loop_length_ticks: u64,
    ) -> Self {
        Self {
            track_id,
            scene_index,
            clip_ref: Some(clip_ref),
            loop_start_tick,
            loop_length_ticks,
            launch_mode: ClipLaunchMode::Trigger,
            quantize_override: LaunchQuantizeGrid::Global,
            legato: LegatoPolicy::default(),
            follow_action: FollowActionSpec::default(),
            playback_state: SlotPlaybackState::Stopped,
        }
    }

    pub const fn is_populated(&self) -> bool {
        self.clip_ref.is_some()
    }

    pub fn validate(&self) -> Result<(), SessionLauncherModelError> {
        if self.scene_index > MAX_SESSION_SCENE_INDEX {
            return Err(SessionLauncherModelError::SceneIndexOutOfRange {
                scene_index: self.scene_index,
                max_index: MAX_SESSION_SCENE_INDEX,
            });
        }
        if self.clip_ref.is_some() && self.loop_length_ticks == 0 {
            return Err(SessionLauncherModelError::ZeroLoopLength);
        }
        self.legato.validate()?;
        self.follow_action.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMatrixModel {
    pub schema_version: u32,
    pub project_seed: u64,
    pub global_quantize: LaunchQuantizeGrid,
    pub default_time_signature: TimeSignature,
    pub tracks: BTreeSet<TrackId>,
    pub scenes: BTreeMap<u16, SessionSceneSpec>,
    pub slots: BTreeMap<TrackId, BTreeMap<u16, SessionClipSlot>>,
    pub checksum_fnv1a: u64,
}

impl SessionMatrixModel {
    pub fn new(
        project_seed: u64,
        global_quantize: LaunchQuantizeGrid,
    ) -> Result<Self, SessionLauncherModelError> {
        if global_quantize == LaunchQuantizeGrid::Global {
            return Err(SessionLauncherModelError::InvalidGlobalQuantize);
        }
        let default_time_signature = TimeSignature::new(4, BeatUnit::Quarter).map_err(|err| {
            SessionLauncherModelError::SerializationFailed {
                reason: err.to_string(),
            }
        })?;
        Ok(Self {
            schema_version: LIVE_SESSION_SCHEMA_VERSION,
            project_seed,
            global_quantize,
            default_time_signature,
            tracks: BTreeSet::new(),
            scenes: BTreeMap::new(),
            slots: BTreeMap::new(),
            checksum_fnv1a: 0,
        })
    }

    pub fn add_track(&mut self, track_id: TrackId) -> Result<(), SessionLauncherModelError> {
        if !self.tracks.contains(&track_id) && self.tracks.len() >= MAX_SESSION_TRACKS {
            return Err(SessionLauncherModelError::TrackLimitExceeded {
                count: self.tracks.len() + 1,
                max: MAX_SESSION_TRACKS,
            });
        }
        self.tracks.insert(track_id);
        self.slots.entry(track_id).or_default();
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> bool {
        self.slots.remove(&track_id);
        self.tracks.remove(&track_id)
    }

    pub fn upsert_scene(
        &mut self,
        scene: SessionSceneSpec,
    ) -> Result<(), SessionLauncherModelError> {
        scene.validate()?;
        if !self.scenes.contains_key(&scene.scene_index) && self.scenes.len() >= MAX_SESSION_SCENES
        {
            return Err(SessionLauncherModelError::SceneLimitExceeded {
                count: self.scenes.len() + 1,
                max: MAX_SESSION_SCENES,
            });
        }
        self.scenes.insert(scene.scene_index, scene);
        Ok(())
    }

    pub fn remove_scene(&mut self, scene_index: u16) -> Option<SessionSceneSpec> {
        for track_slots in self.slots.values_mut() {
            track_slots.remove(&scene_index);
        }
        self.scenes.remove(&scene_index)
    }

    pub fn upsert_slot(&mut self, slot: SessionClipSlot) -> Result<(), SessionLauncherModelError> {
        slot.validate()?;
        if !self.tracks.contains(&slot.track_id) {
            return Err(SessionLauncherModelError::UnknownTrack {
                track_id: slot.track_id,
            });
        }
        if !self.scenes.contains_key(&slot.scene_index) {
            return Err(SessionLauncherModelError::UnknownScene {
                scene_index: slot.scene_index,
            });
        }
        self.slots
            .entry(slot.track_id)
            .or_default()
            .insert(slot.scene_index, slot);
        Ok(())
    }

    pub fn remove_slot(&mut self, track_id: TrackId, scene_index: u16) -> Option<SessionClipSlot> {
        self.slots
            .get_mut(&track_id)
            .and_then(|track_slots| track_slots.remove(&scene_index))
    }

    pub fn slot(&self, track_id: TrackId, scene_index: u16) -> Option<&SessionClipSlot> {
        self.slots
            .get(&track_id)
            .and_then(|track_slots| track_slots.get(&scene_index))
    }

    pub fn slot_mut(
        &mut self,
        track_id: TrackId,
        scene_index: u16,
    ) -> Option<&mut SessionClipSlot> {
        self.slots
            .get_mut(&track_id)
            .and_then(|track_slots| track_slots.get_mut(&scene_index))
    }

    pub fn populated_scenes_for_track(&self, track_id: TrackId) -> BTreeSet<u16> {
        let mut out = BTreeSet::new();
        if let Some(track_slots) = self.slots.get(&track_id) {
            for (&scene_index, slot) in track_slots {
                if slot.is_populated() {
                    out.insert(scene_index);
                }
            }
        }
        out
    }

    pub fn validate(&self) -> Result<(), SessionLauncherModelError> {
        if self.schema_version != LIVE_SESSION_SCHEMA_VERSION {
            return Err(SessionLauncherModelError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.global_quantize == LaunchQuantizeGrid::Global {
            return Err(SessionLauncherModelError::InvalidGlobalQuantize);
        }
        if self.tracks.len() > MAX_SESSION_TRACKS {
            return Err(SessionLauncherModelError::TrackLimitExceeded {
                count: self.tracks.len(),
                max: MAX_SESSION_TRACKS,
            });
        }
        if self.scenes.len() > MAX_SESSION_SCENES {
            return Err(SessionLauncherModelError::SceneLimitExceeded {
                count: self.scenes.len(),
                max: MAX_SESSION_SCENES,
            });
        }
        for (&key, scene) in &self.scenes {
            if key != scene.scene_index {
                return Err(SessionLauncherModelError::SceneKeyMismatch {
                    key,
                    field: scene.scene_index,
                });
            }
            scene.validate()?;
        }
        for (&track_key, track_slots) in &self.slots {
            if !self.tracks.contains(&track_key) {
                return Err(SessionLauncherModelError::UnknownTrack {
                    track_id: track_key,
                });
            }
            for (&scene_key, slot) in track_slots {
                if slot.track_id != track_key {
                    return Err(SessionLauncherModelError::SlotTrackKeyMismatch {
                        key: track_key,
                        field: slot.track_id,
                    });
                }
                if slot.scene_index != scene_key {
                    return Err(SessionLauncherModelError::SlotSceneKeyMismatch {
                        key: scene_key,
                        field: slot.scene_index,
                    });
                }
                if !self.scenes.contains_key(&scene_key) {
                    return Err(SessionLauncherModelError::UnknownScene {
                        scene_index: scene_key,
                    });
                }
                slot.validate()?;
            }
        }
        Ok(())
    }
}
