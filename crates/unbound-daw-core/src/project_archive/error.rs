use std::path::PathBuf;

use thiserror::Error;

use crate::bundle::BundleError;
use crate::id::AudioAssetId;
use crate::persistence::PersistError;

#[derive(Debug, Error)]
pub enum ProjectArchiveError {
    #[error("unsupported archive_version {found:?}; expected {supported}")]
    UnsupportedArchiveVersion { found: Option<u32>, supported: u32 },
    #[error("invalid archive relative path '{path}': {reason}")]
    InvalidRelativePath { path: String, reason: String },
    #[error("invalid archive metadata field '{field}': {reason}")]
    InvalidMetadata { field: String, reason: String },
    #[error("missing input audio bytes for asset {}", .0.get())]
    MissingInputAsset(AudioAssetId),
    #[error("missing archived asset {} at '{expected_path}'", asset_id.get())]
    MissingAsset {
        asset_id: AudioAssetId,
        expected_path: String,
    },
    #[error(
        "checksum mismatch for archived asset {} at '{expected_path}': expected {expected_sha256}, got {actual_sha256}",
        asset_id.get()
    )]
    AssetChecksumMismatch {
        asset_id: AudioAssetId,
        expected_path: String,
        expected_sha256: String,
        actual_sha256: String,
    },
    #[error("invalid relocation candidate for asset {}: {reason}", asset_id.get())]
    InvalidRelocationCandidate {
        asset_id: AudioAssetId,
        reason: String,
    },
    #[error("archive I/O failed at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error(transparent)]
    Persist(#[from] PersistError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
