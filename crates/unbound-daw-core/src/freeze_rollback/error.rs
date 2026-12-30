use thiserror::Error;

use crate::id::{AudioAssetId, PatchNodeId, TrackId};

use super::stack::BounceSnapshotId;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FreezeRollbackError {
    #[error("track {} does not exist", .0.get())]
    TrackNotFound(TrackId),
    #[error("bounce snapshot {} does not exist on track {}", snapshot_id.get(), track_id.get())]
    SnapshotNotFound {
        track_id: TrackId,
        snapshot_id: BounceSnapshotId,
    },
    #[error("slot index {slot_index} is out of range for track {} (total slots: {slot_count})", track_id.get())]
    InvalidSlotIndex {
        track_id: TrackId,
        slot_index: usize,
        slot_count: usize,
    },
    #[error("track {} has no audio asset {} in project registry", track_id.get(), asset_id.get())]
    AudioAssetNotFound {
        track_id: TrackId,
        asset_id: AudioAssetId,
    },
    #[error("track {} freeze asset metadata is invalid: {reason}", track_id.get())]
    InvalidFreezeAsset { track_id: TrackId, reason: String },
    #[error("track {} cannot modify write-protected target: {reason}", track_id.get())]
    WriteProtected { track_id: TrackId, reason: String },
    #[error("track {} does not contain node {}", track_id.get(), node_id.get())]
    NodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("invalid comparison track name: {0}")]
    InvalidTrackName(String),
    #[error("rollback hash verification failed on track {}: expected {expected}, actual {actual}", track_id.get())]
    RollbackHashMismatch {
        track_id: TrackId,
        expected: String,
        actual: String,
    },
    #[error("unsafe cache path rejected: {0}")]
    UnsafeCachePath(String),
    #[error("cache cleanup io error: {0}")]
    CacheIo(String),
    #[error("freeze rollback state serialization error: {0}")]
    Serialization(String),
}
