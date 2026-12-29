use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio_clip::{AudioClip, AudioFadeCurve};
use crate::id::{AudioAssetId, AudioClipId, ClipId, TrackId};
use crate::patch::NonEmptyString;

pub const MULTI_TAKE_COMPING_EXTENSION_KEY: &str = "multi_take_comping_v1";
pub const COMPING_SCHEMA_VERSION_V1: u32 = 1;
pub const DEFAULT_MICRO_CROSSFADE_MS: f64 = 10.0;
pub const MIN_MICRO_CROSSFADE_MS: f64 = 0.0;
pub const MAX_MICRO_CROSSFADE_MS: f64 = 50.0;
pub const MAX_TAKE_RATING: u8 = 5;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct TakeLaneGroupId(u64);

impl TakeLaneGroupId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct TakeLaneId(u64);

impl TakeLaneId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TakeMediaRef {
    Audio {
        asset_id: AudioAssetId,
        source_offset_frames: u64,
        frame_count: u64,
        sample_rate_hz: u32,
    },
    Midi {
        clip_id: ClipId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeLane {
    pub id: TakeLaneId,
    pub take_number: u32,
    pub name: NonEmptyString,
    pub media: TakeMediaRef,
    pub recorded_start_tick: u64,
    pub recorded_end_tick: u64,
    pub complete: bool,
    #[serde(default)]
    pub rating: u8,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub color_index: u8,
    #[serde(default)]
    pub muted: bool,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompRegion {
    pub take_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    #[serde(default)]
    pub fade_in_ms: f64,
    #[serde(default)]
    pub fade_out_ms: f64,
    #[serde(default = "default_comp_fade_curve")]
    pub fade_curve: AudioFadeCurve,
}

const fn default_comp_fade_curve() -> AudioFadeCurve {
    AudioFadeCurve::EqualPower
}

const fn default_micro_crossfade_ms() -> f64 {
    DEFAULT_MICRO_CROSSFADE_MS
}

const fn default_comping_schema_version() -> u32 {
    COMPING_SCHEMA_VERSION_V1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicroCrossfadeSeam {
    pub seam_tick: u64,
    pub from_take_id: TakeLaneId,
    pub to_take_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_ms: f64,
    pub curve: AudioFadeCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakeLaneGroup {
    pub id: TakeLaneGroupId,
    pub track_id: TrackId,
    pub name: NonEmptyString,
    pub start_tick: u64,
    pub end_tick: u64,
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub lanes: Vec<TakeLane>,
    #[serde(default)]
    pub comp_regions: Vec<CompRegion>,
    #[serde(default)]
    pub seams: Vec<MicroCrossfadeSeam>,
    #[serde(default = "default_micro_crossfade_ms")]
    pub micro_crossfade_ms: f64,
    #[serde(default = "default_comp_fade_curve")]
    pub crossfade_curve: AudioFadeCurve,
    #[serde(default)]
    pub audition_take_id: Option<TakeLaneId>,
    #[serde(default)]
    pub flattened: bool,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl TakeLaneGroup {
    pub fn lane(&self, take_id: TakeLaneId) -> Option<&TakeLane> {
        self.lanes.iter().find(|lane| lane.id == take_id)
    }

    pub fn lane_mut(&mut self, take_id: TakeLaneId) -> Option<&mut TakeLane> {
        self.lanes.iter_mut().find(|lane| lane.id == take_id)
    }

    pub fn unused_take_ids(&self) -> Vec<TakeLaneId> {
        self.lanes
            .iter()
            .filter(|lane| !self.comp_regions.iter().any(|r| r.take_id == lane.id))
            .map(|lane| lane.id)
            .collect()
    }

    pub fn active_take_count(&self) -> usize {
        self.lanes
            .iter()
            .filter(|lane| self.comp_regions.iter().any(|r| r.take_id == lane.id))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlattenedCompClip {
    pub take_id: TakeLaneId,
    pub take_number: u32,
    pub media: TakeMediaRef,
    pub start_tick: u64,
    pub end_tick: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_curve: AudioFadeCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlattenCompResult {
    pub group_id: TakeLaneGroupId,
    pub track_id: TrackId,
    pub clips: Vec<FlattenedCompClip>,
    pub removed_unused_take_ids: Vec<TakeLaneId>,
    pub created_audio_clip_ids: Vec<AudioClipId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectCompingState {
    #[serde(default = "default_comping_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub groups: BTreeMap<TakeLaneGroupId, TakeLaneGroup>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for ProjectCompingState {
    fn default() -> Self {
        Self {
            schema_version: COMPING_SCHEMA_VERSION_V1,
            groups: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }
}

impl ProjectCompingState {
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.extra_fields.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CompingCommand {
    UpsertGroup {
        group: TakeLaneGroup,
    },
    RemoveGroup {
        group_id: TakeLaneGroupId,
    },
    SwipeSelect {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
        bpm_milli: u32,
    },
    SelectWholeTake {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
        bpm_milli: u32,
    },
    SetExpanded {
        group_id: TakeLaneGroupId,
        expanded: bool,
    },
    SetAuditionTake {
        group_id: TakeLaneGroupId,
        take_id: Option<TakeLaneId>,
    },
    SetTakeRating {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
        rating: u8,
    },
    SetTakeFavorite {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
        favorite: bool,
    },
    SetMicroCrossfadeMs {
        group_id: TakeLaneGroupId,
        duration_ms: f64,
        bpm_milli: u32,
    },
    CleanupUnusedTakes {
        group_id: TakeLaneGroupId,
    },
    FlattenComp {
        group_id: TakeLaneGroupId,
        cleanup_unused_takes: bool,
        bpm_milli: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackAudioClipSnapshot {
    pub track_id: TrackId,
    pub audio_clips: BTreeMap<AudioClipId, AudioClip>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingUndoRecord {
    pub label: String,
    pub before_state: ProjectCompingState,
    pub after_state: ProjectCompingState,
    pub before_track_clips: Option<TrackAudioClipSnapshot>,
    pub after_track_clips: Option<TrackAudioClipSnapshot>,
    pub flatten_result: Option<FlattenCompResult>,
}

#[derive(Debug, Clone)]
pub struct CompingHistory {
    undo_stack: Vec<CompingUndoRecord>,
    redo_stack: Vec<CompingUndoRecord>,
    max_entries: usize,
}

impl CompingHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn push(&mut self, record: CompingUndoRecord) {
        self.redo_stack.clear();
        self.undo_stack.push(record);
        if self.undo_stack.len() > self.max_entries {
            let overflow = self.undo_stack.len() - self.max_entries;
            self.undo_stack.drain(0..overflow);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn pop_undo(&mut self) -> Option<CompingUndoRecord> {
        self.undo_stack.pop()
    }

    pub fn push_redo(&mut self, record: CompingUndoRecord) {
        self.redo_stack.push(record);
    }

    pub fn pop_redo(&mut self) -> Option<CompingUndoRecord> {
        self.redo_stack.pop()
    }

    pub fn push_undo_without_clearing_redo(&mut self, record: CompingUndoRecord) {
        self.undo_stack.push(record);
    }
}

impl Default for CompingHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CompingError {
    #[error("track {0:?} not found in project")]
    TrackNotFound(TrackId),
    #[error("take lane group {0:?} not found")]
    GroupNotFound(TakeLaneGroupId),
    #[error("take lane {take_id:?} not found in group {group_id:?}")]
    TakeNotFound {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
    },
    #[error(
        "invalid cycle tick range: start {start_tick} must be strictly less than end {end_tick}"
    )]
    InvalidCycleRange { start_tick: u64, end_tick: u64 },
    #[error(
        "invalid swipe range {start_tick}..{end_tick} outside group {group_start}..{group_end}"
    )]
    InvalidSwipeRange {
        start_tick: u64,
        end_tick: u64,
        group_start: u64,
        group_end: u64,
    },
    #[error(
        "invalid micro crossfade duration {duration_ms} ms; allowed {MIN_MICRO_CROSSFADE_MS}..={MAX_MICRO_CROSSFADE_MS}"
    )]
    InvalidMicroCrossfadeMs { duration_ms: f64 },
    #[error("invalid take rating {rating}; allowed 0..={MAX_TAKE_RATING}")]
    InvalidTakeRating { rating: u8 },
    #[error("invalid bpm_milli {0}; must be greater than zero")]
    InvalidBpmMilli(u32),
    #[error("invalid sample_rate_hz {0}; must be greater than zero")]
    InvalidSampleRateHz(u32),
    #[error("overlapping or unsorted comp regions detected in group {group_id:?}")]
    OverlappingCompRegions { group_id: TakeLaneGroupId },
    #[error("duplicate take id {take_id:?} in group {group_id:?}")]
    DuplicateTakeId {
        group_id: TakeLaneGroupId,
        take_id: TakeLaneId,
    },
    #[error("cannot flatten group {0:?} with no active comp regions")]
    EmptyCompRegions(TakeLaneGroupId),
    #[error("recording produced zero takes")]
    EmptyRecording,
    #[error("invalid multi_take_comping_v1 extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}
