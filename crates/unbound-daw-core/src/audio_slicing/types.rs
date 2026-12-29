use std::collections::BTreeMap;
use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioAssetId, AudioClipId, ProjectRevision, TrackId};
use crate::patch::NonEmptyString;
use crate::sampler_mastering::ChokeGroupId;
use crate::timebase::PPQ;

pub const AUDIO_SLICING_EXTENSION_KEY: &str = "audio_slicing_v1";

pub const MIN_EQUAL_DIVISIONS: u16 = 2;
pub const MAX_EQUAL_DIVISIONS: u16 = 64;
pub const MAX_SLICES_PER_PLAN: usize = 256;
pub const MAX_DRUM_PAD_SLICES: usize = 64;
pub const DEFAULT_DRUM_PAD_BASE_MIDI_KEY: u8 = 36;

pub const MIN_TRANSIENT_SENSITIVITY: f64 = 0.05;
pub const MAX_TRANSIENT_SENSITIVITY: f64 = 10.0;
pub const MIN_TRANSIENT_GAP_MS: f64 = 1.0;
pub const MAX_TRANSIENT_GAP_MS: f64 = 5_000.0;

pub const MIN_STRIP_THRESHOLD_DB: f64 = -120.0;
pub const MAX_STRIP_THRESHOLD_DB: f64 = 0.0;
pub const MAX_STRIP_DURATION_MS: f64 = 10_000.0;
pub const MAX_STRIP_PAD_MS: f64 = 2_000.0;
pub const MAX_EDGE_FADE_MS: f64 = 500.0;

pub const MAX_AUTO_CROSSFADE_OVERLAP_MS: f64 = 500.0;
pub const MAX_ZERO_CROSSING_SNAP_FRAMES: u32 = 4_096;
pub const DEFAULT_ZERO_CROSSING_SNAP_FRAMES: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SliceMarkerId(NonZeroU64);

impl SliceMarkerId {
    pub fn new(value: u64) -> Result<Self, AudioSlicingError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(AudioSlicingError::ZeroSliceMarkerId)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatGridDivision {
    Quarter,
    Eighth,
    Sixteenth,
}

impl BeatGridDivision {
    pub const fn ticks_per_division(self) -> u64 {
        match self {
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SliceMode {
    Transient {
        sensitivity: f64,
        min_gap_ms: f64,
        max_slices: u16,
    },
    BeatGrid {
        division: BeatGridDivision,
    },
    EqualDivisions {
        divisions: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SliceMarker {
    pub id: SliceMarkerId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub strength: f64,
    pub snapped_zero_crossing: bool,
}

impl SliceMarker {
    pub const fn frame_len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoCrossfadeCurve {
    Linear,
    #[default]
    EqualPower,
    Logarithmic,
}

impl AutoCrossfadeCurve {
    pub const fn to_audio_fade_curve(self) -> AudioFadeCurve {
        match self {
            Self::Linear => AudioFadeCurve::Linear,
            Self::EqualPower => AudioFadeCurve::EqualPower,
            Self::Logarithmic => AudioFadeCurve::Exponential,
        }
    }
}

impl From<AudioFadeCurve> for AutoCrossfadeCurve {
    fn from(value: AudioFadeCurve) -> Self {
        match value {
            AudioFadeCurve::Linear => Self::Linear,
            AudioFadeCurve::EqualPower => Self::EqualPower,
            AudioFadeCurve::Exponential => Self::Logarithmic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoCrossfadeConfig {
    pub overlap_ms: f64,
    pub curve: AutoCrossfadeCurve,
    pub snap_to_zero_crossing_frames: u32,
}

impl Default for AutoCrossfadeConfig {
    fn default() -> Self {
        Self {
            overlap_ms: 5.0,
            curve: AutoCrossfadeCurve::EqualPower,
            snap_to_zero_crossing_frames: DEFAULT_ZERO_CROSSING_SNAP_FRAMES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StripSilenceConfig {
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub min_active_ms: f64,
    pub min_silence_ms: f64,
    pub pre_pad_ms: f64,
    pub post_pad_ms: f64,
    pub edge_fade_ms: f64,
}

impl Default for StripSilenceConfig {
    fn default() -> Self {
        Self {
            open_threshold_db: -36.0,
            close_threshold_db: -48.0,
            min_active_ms: 25.0,
            min_silence_ms: 80.0,
            pre_pad_ms: 5.0,
            post_pad_ms: 15.0,
            edge_fade_ms: 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlicedAudioRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
    pub peak_db: f64,
}

impl SlicedAudioRegion {
    pub const fn frame_len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SliceToDrumPadSpec {
    pub target_track_id: TrackId,
    pub kit_name: NonEmptyString,
    pub base_midi_key: u8,
    pub max_pads: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choke_group: Option<ChokeGroupId>,
    pub choke_fade_ms: f64,
    pub edge_fade_ms: f64,
    pub max_polyphony: u16,
    pub midi_velocity: u8,
}

impl SliceToDrumPadSpec {
    pub fn with_defaults(target_track_id: TrackId, kit_name: NonEmptyString) -> Self {
        Self {
            target_track_id,
            kit_name,
            base_midi_key: DEFAULT_DRUM_PAD_BASE_MIDI_KEY,
            max_pads: MAX_DRUM_PAD_SLICES as u8,
            choke_group: None,
            choke_fade_ms: 5.0,
            edge_fade_ms: 2.0,
            max_polyphony: 16,
            midi_velocity: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioSlicePlan {
    pub clip_id: AudioClipId,
    pub asset_id: AudioAssetId,
    pub mode: SliceMode,
    pub crossfade: AutoCrossfadeConfig,
    pub markers: Vec<SliceMarker>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProjectAudioSlicingState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plans: BTreeMap<AudioClipId, AudioSlicePlan>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub strip_silence_configs: BTreeMap<AudioClipId, StripSilenceConfig>,
}

impl ProjectAudioSlicingState {
    pub fn is_empty(&self) -> bool {
        self.plans.is_empty() && self.strip_silence_configs.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioSlicingCommand {
    UpsertSlicePlan {
        track_id: TrackId,
        plan: AudioSlicePlan,
    },
    RemoveSlicePlan {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    SetStripSilenceConfig {
        track_id: TrackId,
        clip_id: AudioClipId,
        config: StripSilenceConfig,
    },
    ClearStripSilenceConfig {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioSlicingUndoRecord {
    pub track_id: TrackId,
    pub command: AudioSlicingCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectAudioSlicingState,
    pub after_state: ProjectAudioSlicingState,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AudioSlicingError {
    #[error("slice marker id must be non-zero")]
    ZeroSliceMarkerId,
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("track {} is frozen and write-protected", .0.get())]
    TrackFrozenWriteProtected(TrackId),
    #[error("audio clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("audio clip {} not found in project", .0.get())]
    ClipNotFoundInProject(AudioClipId),
    #[error("audio asset {} not found for clip {}", asset_id.get(), clip_id.get())]
    AudioAssetNotFound {
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
    },
    #[error(
        "slice plan asset_id mismatch for clip {}: expected {}, got {}",
        clip_id.get(),
        expected.get(),
        actual.get()
    )]
    ClipAssetMismatch {
        clip_id: AudioClipId,
        expected: AudioAssetId,
        actual: AudioAssetId,
    },
    #[error(
        "slice plan map key {} does not match plan clip_id {}",
        key.get(),
        plan_clip_id.get()
    )]
    SlicePlanKeyMismatch {
        key: AudioClipId,
        plan_clip_id: AudioClipId,
    },
    #[error("non-finite float for field '{field}': {value}")]
    NonFiniteFloat { field: &'static str, value: f64 },
    #[error("field '{field}' value {value} out of range {min}..={max}")]
    FloatOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error(
        "invalid equal divisions {divisions}; expected {MIN_EQUAL_DIVISIONS}..={MAX_EQUAL_DIVISIONS}"
    )]
    InvalidEqualDivisions { divisions: u16 },
    #[error("invalid max_slices {max_slices}; expected 1..={MAX_SLICES_PER_PLAN}")]
    InvalidMaxSlices { max_slices: u16 },
    #[error("slice markers list must not be empty")]
    EmptySliceMarkers,
    #[error("slice marker count {count} exceeds maximum {max}")]
    TooManySliceMarkers { count: usize, max: usize },
    #[error("duplicate slice marker id {} in clip {}", marker_id.get(), clip_id.get())]
    DuplicateSliceMarkerId {
        clip_id: AudioClipId,
        marker_id: SliceMarkerId,
    },
    #[error(
        "invalid slice marker {} range {start_frame}..{end_frame}; expected start_frame < end_frame",
        marker_id.get()
    )]
    InvalidSliceMarkerRange {
        marker_id: SliceMarkerId,
        start_frame: u64,
        end_frame: u64,
    },
    #[error(
        "slice markers not monotonic: previous {prev_start}..{prev_end} followed by start {next_start}"
    )]
    SliceMarkersNotMonotonic {
        prev_start: u64,
        prev_end: u64,
        next_start: u64,
    },
    #[error(
        "slice marker {} end_frame {end_frame} exceeds audio asset length {asset_frame_count}",
        marker_id.get()
    )]
    SliceMarkerExceedsAsset {
        marker_id: SliceMarkerId,
        end_frame: u64,
        asset_frame_count: u64,
    },
    #[error(
        "strip silence close_threshold_db ({close_threshold_db}) must be <= open_threshold_db ({open_threshold_db})"
    )]
    InvertedStripThresholds {
        open_threshold_db: f64,
        close_threshold_db: f64,
    },
    #[error(
        "snap_to_zero_crossing_frames {frames} exceeds maximum {MAX_ZERO_CROSSING_SNAP_FRAMES}"
    )]
    InvalidSnapFrames { frames: u32 },
    #[error("invalid drum pad max_pads {max_pads}; expected 1..={MAX_DRUM_PAD_SLICES}")]
    InvalidDrumPadMaxPads { max_pads: u8 },
    #[error(
        "invalid drum pad key range: base_midi_key {base_midi_key} with {max_pads} pads exceeds MIDI key 127"
    )]
    InvalidDrumPadBaseKey { base_midi_key: u8, max_pads: u8 },
    #[error("invalid drum pad midi_velocity {velocity}; expected 1..=127")]
    InvalidDrumPadVelocity { velocity: u8 },
    #[error("invalid drum pad max_polyphony {max_polyphony}; expected 1..=256")]
    InvalidDrumPadPolyphony { max_polyphony: u16 },
    #[error("invalid sliced audio region {start_frame}..{end_frame}; expected start < end")]
    InvalidSlicedRegion { start_frame: u64, end_frame: u64 },
    #[error("sliced audio region end_frame {end_frame} exceeds asset length {asset_frame_count}")]
    SlicedRegionExceedsAsset {
        end_frame: u64,
        asset_frame_count: u64,
    },
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid audio_slicing extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}
