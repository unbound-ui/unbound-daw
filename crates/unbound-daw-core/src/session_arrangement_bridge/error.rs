use thiserror::Error;

use crate::id::{AudioAssetId, IdError, ProjectRevision, TrackId};
use crate::model::ModelError;
use crate::patch::ValueError;
use crate::timebase::{SampleFrame, Tick, TimebaseError};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionBridgeError {
    #[error("live capture stream contains no playable events")]
    EmptyCaptureStream,
    #[error("capture event at index {index} has non-monotonic tick: previous {}, current {}", previous_tick.get(), current_tick.get())]
    NonMonotonicTimestamp {
        index: usize,
        previous_tick: Tick,
        current_tick: Tick,
    },
    #[error("capture event at index {index} has non-monotonic sample frame: previous {}, current {}", previous_sample.get(), current_sample.get())]
    NonMonotonicSampleFrame {
        index: usize,
        previous_sample: SampleFrame,
        current_sample: SampleFrame,
    },
    #[error("invalid tick range: start {} must be strictly less than end {}", start.get(), end.get())]
    InvalidTickRange { start: Tick, end: Tick },
    #[error("invalid loop length for track {} scene {scene_index}", track_id.get())]
    InvalidLoopLength { track_id: TrackId, scene_index: u16 },
    #[error(
        "crossfade exceeds clip duration: fade_in {fade_in_ticks} + fade_out {fade_out_ticks} > duration {duration_ticks}"
    )]
    InvalidCrossfadeTicks {
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        duration_ticks: u64,
    },
    #[error("target track {} was not found in project", .0.get())]
    TrackNotFound(TrackId),
    #[error("audio asset {} was not found in project", .0.get())]
    AudioAssetNotFound(AudioAssetId),
    #[error("audio source offset {source_offset_frames} out of bounds for asset {} with {frame_count} frames", asset_id.get())]
    AudioSourceOffsetOutOfBounds {
        asset_id: AudioAssetId,
        source_offset_frames: u64,
        frame_count: u64,
    },
    #[error("receipt revision mismatch: expected {}, actual {}", expected.get(), actual.get())]
    ReceiptProjectRevisionMismatch {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error(
        "receipt integrity checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
    )]
    ReceiptChecksumMismatch { expected: u64, actual: u64 },
    #[error("receipt track {} was not found in project during rollback", .0.get())]
    ReceiptTrackMissing(TrackId),
    #[error("receipt clip {clip_id} was not found on track {} during rollback", track_id.get())]
    ReceiptClipMissing { track_id: TrackId, clip_id: u64 },
    #[error("snapshot checksum mismatch: expected {expected:#018x}, actual {actual:#018x}")]
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    #[error("snapshot schema version mismatch: expected {expected}, actual {actual}")]
    SnapshotSchemaMismatch { expected: u32, actual: u32 },
    #[error("snapshot validation failed: {0}")]
    SnapshotInvalidField(String),
    #[error("setlist cannot be empty")]
    EmptySetlist,
    #[error("setlist name cannot be empty")]
    InvalidSetlistName,
    #[error("setlist entry title cannot be empty for entry {0}")]
    InvalidSetlistEntryTitle(u32),
    #[error("duplicate setlist entry id {0}")]
    DuplicateSetlistEntryId(u32),
    #[error("setlist entry {0} was not found")]
    SetlistEntryNotFound(u32),
    #[error("setlist entry index {index} out of bounds for length {len}")]
    SetlistEntryIndexOutOfBounds { index: usize, len: usize },
    #[error(
        "invalid scene range for setlist entry {entry_id}: start {start_scene} > end {end_scene}"
    )]
    InvalidSceneRange {
        entry_id: u32,
        start_scene: u16,
        end_scene: u16,
    },
    #[error("arithmetic overflow during session arrangement bridge calculation")]
    ArithmeticOverflow,
    #[error("json serialization or deserialization error: {0}")]
    Json(String),
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Value(#[from] ValueError),
}
