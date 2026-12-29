use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, AudioClipId, ClipId, TrackId};
use crate::patch::NonEmptyString;
use crate::timebase::{Tick, TickDuration, TimeSignature};

use super::error::SessionLauncherError;

pub const SESSION_LAUNCHER_EXTENSION_KEY: &str = "session_launcher_v1";
pub const SESSION_LAUNCHER_SCHEMA_VERSION_V1: u32 = 1;
pub const MAX_SCENE_COLOR_INDEX: u8 = 11;
pub const MIN_SCENE_BPM: f64 = 20.0;
pub const MAX_SCENE_BPM: f64 = 400.0;
pub const DEFAULT_PRNG_SEED: u64 = 0x5E55_1041_A00C_0001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SceneId(u64);

impl SceneId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SlotKey {
    pub track_id: TrackId,
    pub scene_id: SceneId,
}

impl SlotKey {
    pub const fn new(track_id: TrackId, scene_id: SceneId) -> Self {
        Self { track_id, scene_id }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantize {
    None,
    Beat1,
    #[default]
    Bar1,
    Bar2,
    Bar4,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlotClipSource {
    Midi {
        clip_id: ClipId,
    },
    Audio {
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotClipRef {
    pub source: SlotClipSource,
    pub name: NonEmptyString,
    #[serde(default)]
    pub start_offset_ticks: u64,
    pub length_ticks: TickDuration,
    #[serde(default = "default_true")]
    pub loop_enabled: bool,
    #[serde(default)]
    pub loop_start_ticks: u64,
    pub loop_length_ticks: TickDuration,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

const fn default_true() -> bool {
    true
}

impl SlotClipRef {
    pub fn validate(&self) -> Result<(), SessionLauncherError> {
        let clip_len = self.length_ticks.get();
        if self.start_offset_ticks >= clip_len {
            return Err(SessionLauncherError::InvalidSlotStartOffset {
                start_offset: self.start_offset_ticks,
                clip_length: clip_len,
            });
        }
        let loop_end = self
            .loop_start_ticks
            .checked_add(self.loop_length_ticks.get())
            .ok_or(SessionLauncherError::TickOverflow)?;
        if self.loop_enabled && loop_end > clip_len {
            return Err(SessionLauncherError::InvalidSlotLoopRange {
                loop_start: self.loop_start_ticks,
                loop_length: self.loop_length_ticks.get(),
                clip_length: clip_len,
            });
        }
        Ok(())
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum FollowAction {
    #[default]
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FollowActionDuration {
    pub bars: u32,
    pub beats: u32,
}

impl Default for FollowActionDuration {
    fn default() -> Self {
        Self { bars: 1, beats: 0 }
    }
}

impl FollowActionDuration {
    pub const fn new(bars: u32, beats: u32) -> Self {
        Self { bars, beats }
    }

    pub const fn is_zero(self) -> bool {
        self.bars == 0 && self.beats == 0
    }

    pub fn to_ticks(
        self,
        time_signature: TimeSignature,
    ) -> Result<TickDuration, SessionLauncherError> {
        if self.is_zero() {
            return Err(SessionLauncherError::ZeroFollowActionDuration);
        }
        let bar_ticks = u64::from(self.bars)
            .checked_mul(time_signature.ticks_per_bar())
            .ok_or(SessionLauncherError::TickOverflow)?;
        let beat_ticks = u64::from(self.beats)
            .checked_mul(time_signature.ticks_per_beat())
            .ok_or(SessionLauncherError::TickOverflow)?;
        let total = bar_ticks
            .checked_add(beat_ticks)
            .ok_or(SessionLauncherError::TickOverflow)?;
        TickDuration::new(total).map_err(SessionLauncherError::from)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FollowActionConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub action_a: FollowAction,
    #[serde(default)]
    pub action_b: FollowAction,
    #[serde(default = "default_chance_a_percent")]
    pub chance_a_percent: u8,
    #[serde(default)]
    pub follow_after_bars_beats: FollowActionDuration,
}

const fn default_chance_a_percent() -> u8 {
    100
}

impl Default for FollowActionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            action_a: FollowAction::None,
            action_b: FollowAction::None,
            chance_a_percent: 100,
            follow_after_bars_beats: FollowActionDuration::default(),
        }
    }
}

impl FollowActionConfig {
    pub fn validate(&self) -> Result<(), SessionLauncherError> {
        if self.chance_a_percent > 100 {
            return Err(SessionLauncherError::InvalidFollowChance {
                value: self.chance_a_percent,
            });
        }
        if self.enabled && self.follow_after_bars_beats.is_zero() {
            return Err(SessionLauncherError::ZeroFollowActionDuration);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SlotPlayState {
    #[default]
    Stopped,
    QueuedLaunch {
        target_tick: Tick,
    },
    Playing {
        started_tick: Tick,
    },
    QueuedStop {
        target_tick: Tick,
    },
    Recording {
        started_tick: Tick,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipSlot {
    pub track_id: TrackId,
    pub scene_id: SceneId,
    #[serde(default)]
    pub clip: Option<SlotClipRef>,
    #[serde(default = "default_slot_quantize")]
    pub quantize: LaunchQuantize,
    #[serde(default)]
    pub follow_action: FollowActionConfig,
    #[serde(default)]
    pub play_state: SlotPlayState,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

const fn default_slot_quantize() -> LaunchQuantize {
    LaunchQuantize::Global
}

impl ClipSlot {
    pub fn empty(track_id: TrackId, scene_id: SceneId) -> Self {
        Self {
            track_id,
            scene_id,
            clip: None,
            quantize: LaunchQuantize::Global,
            follow_action: FollowActionConfig::default(),
            play_state: SlotPlayState::Stopped,
            extra_fields: BTreeMap::new(),
        }
    }

    pub const fn key(&self) -> SlotKey {
        SlotKey::new(self.track_id, self.scene_id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionScene {
    pub id: SceneId,
    pub name: NonEmptyString,
    #[serde(default)]
    pub color_index: u8,
    #[serde(default)]
    pub bpm_override: Option<f64>,
    #[serde(default)]
    pub time_signature_override: Option<TimeSignature>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl SessionScene {
    pub fn validate(&self) -> Result<(), SessionLauncherError> {
        if self.color_index > MAX_SCENE_COLOR_INDEX {
            return Err(SessionLauncherError::InvalidSceneColorIndex {
                color_index: self.color_index,
                max: MAX_SCENE_COLOR_INDEX,
            });
        }
        if let Some(bpm) = self.bpm_override
            && (!bpm.is_finite() || !(MIN_SCENE_BPM..=MAX_SCENE_BPM).contains(&bpm))
        {
            return Err(SessionLauncherError::InvalidSceneBpm {
                bpm: bpm.to_string(),
                min: MIN_SCENE_BPM,
                max: MAX_SCENE_BPM,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QueuedTrackAction {
    Launch {
        scene_id: SceneId,
        target_tick: Tick,
        #[serde(default)]
        record_mode: bool,
    },
    Stop {
        target_tick: Tick,
    },
}

impl QueuedTrackAction {
    pub const fn target_tick(self) -> Tick {
        match self {
            Self::Launch { target_tick, .. } | Self::Stop { target_tick } => target_tick,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackLaunchState {
    pub track_id: TrackId,
    #[serde(default)]
    pub active_scene_id: Option<SceneId>,
    #[serde(default)]
    pub active_started_tick: Option<Tick>,
    #[serde(default)]
    pub active_is_recording: bool,
    #[serde(default)]
    pub queued_action: Option<QueuedTrackAction>,
    #[serde(default)]
    pub follow_action_armed_tick: Option<Tick>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl TrackLaunchState {
    pub fn idle(track_id: TrackId) -> Self {
        Self {
            track_id,
            active_scene_id: None,
            active_started_tick: None,
            active_is_recording: false,
            queued_action: None,
            follow_action_armed_tick: None,
            extra_fields: BTreeMap::new(),
        }
    }

    pub const fn is_idle(&self) -> bool {
        self.active_scene_id.is_none()
            && self.queued_action.is_none()
            && self.follow_action_armed_tick.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDocument {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_global_quantize")]
    pub global_quantize: LaunchQuantize,
    #[serde(default = "default_prng_seed")]
    pub prng_seed: u64,
    #[serde(default)]
    pub prng_step: u64,
    #[serde(default = "default_next_scene_id")]
    pub next_scene_id: u64,
    #[serde(default)]
    pub scenes: Vec<SessionScene>,
    #[serde(default)]
    pub slots: Vec<ClipSlot>,
    #[serde(default)]
    pub track_states: BTreeMap<TrackId, TrackLaunchState>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

const fn default_schema_version() -> u32 {
    SESSION_LAUNCHER_SCHEMA_VERSION_V1
}

const fn default_global_quantize() -> LaunchQuantize {
    LaunchQuantize::Bar1
}

const fn default_prng_seed() -> u64 {
    DEFAULT_PRNG_SEED
}

const fn default_next_scene_id() -> u64 {
    1
}

impl Default for SessionDocument {
    fn default() -> Self {
        Self {
            schema_version: SESSION_LAUNCHER_SCHEMA_VERSION_V1,
            global_quantize: LaunchQuantize::Bar1,
            prng_seed: DEFAULT_PRNG_SEED,
            prng_step: 0,
            next_scene_id: 1,
            scenes: Vec::new(),
            slots: Vec::new(),
            track_states: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }
}

impl SessionDocument {
    pub fn is_default_empty(&self) -> bool {
        self.schema_version == SESSION_LAUNCHER_SCHEMA_VERSION_V1
            && self.global_quantize == LaunchQuantize::Bar1
            && self.prng_seed == DEFAULT_PRNG_SEED
            && self.prng_step == 0
            && self.next_scene_id == 1
            && self.scenes.is_empty()
            && self.slots.is_empty()
            && self.track_states.is_empty()
            && self.extra_fields.is_empty()
    }

    pub fn allocate_scene_id(&mut self) -> Result<SceneId, SessionLauncherError> {
        let current = self.next_scene_id;
        self.next_scene_id = current
            .checked_add(1)
            .ok_or(SessionLauncherError::SceneIdOverflow)?;
        Ok(SceneId::new(current))
    }

    pub fn ensure_scene_id_above(&mut self, id: SceneId) -> Result<(), SessionLauncherError> {
        let required = id
            .get()
            .checked_add(1)
            .ok_or(SessionLauncherError::SceneIdOverflow)?;
        if self.next_scene_id < required {
            self.next_scene_id = required;
        }
        Ok(())
    }

    pub fn scene(&self, scene_id: SceneId) -> Option<&SessionScene> {
        self.scenes.iter().find(|scene| scene.id == scene_id)
    }

    pub fn scene_mut(&mut self, scene_id: SceneId) -> Option<&mut SessionScene> {
        self.scenes.iter_mut().find(|scene| scene.id == scene_id)
    }

    pub fn scene_index(&self, scene_id: SceneId) -> Option<usize> {
        self.scenes.iter().position(|scene| scene.id == scene_id)
    }

    pub fn slot(&self, track_id: TrackId, scene_id: SceneId) -> Option<&ClipSlot> {
        let target = SlotKey::new(track_id, scene_id);
        self.slots.iter().find(|slot| slot.key() == target)
    }

    pub fn slot_mut(&mut self, track_id: TrackId, scene_id: SceneId) -> Option<&mut ClipSlot> {
        let target = SlotKey::new(track_id, scene_id);
        self.slots.iter_mut().find(|slot| slot.key() == target)
    }

    pub fn ensure_slot_mut(&mut self, track_id: TrackId, scene_id: SceneId) -> &mut ClipSlot {
        let target = SlotKey::new(track_id, scene_id);
        if let Some(pos) = self.slots.iter().position(|slot| slot.key() == target) {
            return &mut self.slots[pos];
        }
        let insert_pos = self.slots.partition_point(|slot| slot.key() < target);
        self.slots
            .insert(insert_pos, ClipSlot::empty(track_id, scene_id));
        &mut self.slots[insert_pos]
    }

    pub fn track_state(&self, track_id: TrackId) -> Option<&TrackLaunchState> {
        self.track_states.get(&track_id)
    }

    pub fn ensure_track_state_mut(&mut self, track_id: TrackId) -> &mut TrackLaunchState {
        self.track_states
            .entry(track_id)
            .or_insert_with(|| TrackLaunchState::idle(track_id))
    }

    pub fn populated_scenes_for_track(&self, track_id: TrackId) -> Vec<SceneId> {
        self.scenes
            .iter()
            .filter_map(|scene| {
                self.slot(track_id, scene.id)
                    .and_then(|slot| slot.clip.as_ref().map(|_| scene.id))
            })
            .collect()
    }
}
