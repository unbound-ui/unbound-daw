use thiserror::Error;

use crate::id::TrackId;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VocalPitchBlobModelError {
    #[error("unsupported vocal pitch harmony schema version: found {found}, expected {expected}")]
    UnsupportedVersion { found: u16, expected: u16 },
    #[error("invalid vocal pitch harmony json: {reason}")]
    InvalidJson { reason: String },
    #[error("invalid frame range for blob {blob_id}: start {start_frame} > end {end_frame}")]
    InvalidFrameRange {
        blob_id: u64,
        start_frame: u64,
        end_frame: u64,
    },
    #[error(
        "invalid breath sibilance mask for blob {blob_id}: leading {leading} + trailing {trailing} exceeds duration {duration}"
    )]
    InvalidBreathMask {
        blob_id: u64,
        leading: u32,
        trailing: u32,
        duration: u64,
    },
    #[error("non-monotonic warp anchors on track {track_id:?} at index {anchor_index}")]
    NonMonotonicWarpAnchors {
        track_id: TrackId,
        anchor_index: usize,
    },
    #[error("duplicate vocal pitch blob id: {blob_id}")]
    DuplicateBlobId { blob_id: u64 },
    #[error("invalid 12-bit scale mask: 0x{mask:04X}")]
    InvalidScaleMask { mask: u16 },
    #[error("parameter out of range for {field}: {value} not in {min}..={max}")]
    OutOfRange {
        field: &'static str,
        value: i64,
        min: i64,
        max: i64,
    },
}
