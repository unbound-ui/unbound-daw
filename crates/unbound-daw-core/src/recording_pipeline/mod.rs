pub mod comping_v2;
pub mod latency_offset;
pub mod persistence;
pub mod punch_machine;
pub mod take_pool;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use comping_v2::{
    CompCrossfadeCurve, CompPlaylist, CompPlaylistId, CompSeamConfig, CompingV2Snapshot,
    CompingV2State, MAX_SEAM_DURATION_MS, MIN_SEAM_DURATION_MS, TakeLaneV2,
};
pub use latency_offset::{
    LatencyCompensationPlan, MAX_MANUAL_OFFSET_FRAMES, MIN_MANUAL_OFFSET_FRAMES,
    RecordingLatencyConfig,
};
pub use persistence::{
    RECORDING_PIPELINE_SCHEMA_V1, RecordingPipelineSnapshot, VerifiedRecordingPipelineEnvelope,
    fnv1a_64,
};
pub use punch_machine::{
    MAX_HANDLE_MS, MIN_HANDLE_MS, PunchConfig, RecordingPhase, RecordingTransportFsm,
};
pub use take_pool::{OrphanAuditReport, TakePoolEntry, TakePoolRegistry};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RecordingPipelineError {
    #[error(
        "invalid punch range: punch_in_tick ({punch_in_tick}) must be < punch_out_tick ({punch_out_tick})"
    )]
    InvalidPunchRange {
        punch_in_tick: u64,
        punch_out_tick: u64,
    },
    #[error("invalid handle duration {handle_ms} ms; expected finite value in 0.0..=500.0")]
    InvalidHandleMs { handle_ms: f64 },
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid bpm {bpm}; expected finite value > 0.0")]
    InvalidBpm { bpm: f64 },
    #[error("invalid recording state transition from {from:?} via {action}")]
    InvalidTransition {
        from: RecordingPhase,
        action: &'static str,
    },
    #[error("manual offset {offset} frames out of allowed range -4800..=4800")]
    InvalidManualOffset { offset: i32 },
    #[error("invalid seam duration {duration_ms} ms; expected 0.0..=100.0")]
    InvalidSeamDuration { duration_ms: f64 },
    #[error("invalid seam offset ratio {offset_ratio}; expected -1.0..=1.0")]
    InvalidSeamOffsetRatio { offset_ratio: f64 },
    #[error("playlist {playlist_id} not found")]
    PlaylistNotFound { playlist_id: u64 },
    #[error("playlist {playlist_id} already exists")]
    DuplicatePlaylist { playlist_id: u64 },
    #[error("take lane {take_id} not found")]
    TakeLaneNotFound { take_id: u64 },
    #[error("invalid comp region range: start ({start_tick}) >= end ({end_tick})")]
    InvalidCompRange { start_tick: u64, end_tick: u64 },
    #[error("seam index {seam_index} out of bounds for {region_count} regions")]
    SeamIndexOutOfBounds {
        seam_index: usize,
        region_count: usize,
    },
    #[error("take pool asset {asset_id} not found")]
    PoolAssetNotFound { asset_id: u64 },
    #[error("take pool asset {asset_id} already registered")]
    DuplicatePoolAsset { asset_id: u64 },
    #[error("take pool asset {asset_id} is still referenced ({ref_count})")]
    PoolAssetStillReferenced { asset_id: u64, ref_count: u32 },
    #[error("take pool asset {asset_id} reference count underflow")]
    PoolRefUnderflow { asset_id: u64 },
    #[error("take pool asset {asset_id} is not in trash")]
    PoolAssetNotTrashed { asset_id: u64 },
    #[error("persistence serialization error: {reason}")]
    SerializationError { reason: String },
    #[error("persistence checksum mismatch: expected {expected:#018x}, computed {computed:#018x}")]
    ChecksumMismatch { expected: u64, computed: u64 },
    #[error("unsupported recording pipeline schema version {version}")]
    UnsupportedSchemaVersion { version: u32 },
}
