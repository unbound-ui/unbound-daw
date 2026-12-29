use thiserror::Error;

use crate::id::{AudioAssetId, AudioClipId, ClipId, IdError, TrackId};
use crate::tempo_map::TempoMapError;
use crate::timebase::TimebaseError;

use super::types::SceneId;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SessionLauncherError {
    #[error("unsupported session launcher schema version {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("invalid session_launcher_v1 extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
    #[error("duplicate scene id {0:?}")]
    DuplicateSceneId(SceneId),
    #[error("scene {0:?} not found")]
    SceneNotFound(SceneId),
    #[error("scene index {index} out of bounds for length {len}")]
    SceneIndexOutOfBounds { index: usize, len: usize },
    #[error("invalid scene color index {color_index}; expected 0..={max}")]
    InvalidSceneColorIndex { color_index: u8, max: u8 },
    #[error("invalid scene bpm override {bpm}; expected finite value in {min}..={max}")]
    InvalidSceneBpm { bpm: String, min: f64, max: f64 },
    #[error("duplicate slot entry for track {track_id:?} scene {scene_id:?}")]
    DuplicateSlot {
        track_id: TrackId,
        scene_id: SceneId,
    },
    #[error("slot for track {track_id:?} scene {scene_id:?} has no clip assigned")]
    SlotEmpty {
        track_id: TrackId,
        scene_id: SceneId,
    },
    #[error("global launch quantize cannot be LaunchQuantize::Global")]
    InvalidGlobalQuantize,
    #[error("invalid follow action chance_a_percent {value}; expected 0..=100")]
    InvalidFollowChance { value: u8 },
    #[error("follow action duration must be greater than zero when enabled")]
    ZeroFollowActionDuration,
    #[error(
        "invalid slot loop range: start {loop_start} + length {loop_length} exceeds clip length {clip_length}"
    )]
    InvalidSlotLoopRange {
        loop_start: u64,
        loop_length: u64,
        clip_length: u64,
    },
    #[error("invalid slot start offset {start_offset} for clip length {clip_length}")]
    InvalidSlotStartOffset { start_offset: u64, clip_length: u64 },
    #[error("track {0:?} not found in project")]
    TrackNotFound(TrackId),
    #[error("midi clip {clip_id:?} not found on track {track_id:?}")]
    MidiClipNotFound { track_id: TrackId, clip_id: ClipId },
    #[error("audio clip {clip_id:?} not found on track {track_id:?}")]
    AudioClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("audio asset {0:?} not found in project")]
    AudioAssetNotFound(AudioAssetId),
    #[error("recorder is already active")]
    RecorderAlreadyActive,
    #[error("recorder is not active")]
    RecorderNotActive,
    #[error("recording end tick {end_tick} precedes start tick {start_tick}")]
    InvalidRecordingRange { start_tick: u64, end_tick: u64 },
    #[error("target tick {target_tick} precedes active tick {current_tick}")]
    BackwardsTickAdvance { current_tick: u64, target_tick: u64 },
    #[error("transaction cannot contain zero commands")]
    EmptyTransaction,
    #[error("history max_depth must be greater than zero")]
    ZeroHistoryDepth,
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("nothing to redo")]
    NothingToRedo,
    #[error("scene id allocator overflow")]
    SceneIdOverflow,
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
}
