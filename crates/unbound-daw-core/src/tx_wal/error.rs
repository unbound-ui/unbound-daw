use std::path::PathBuf;

use thiserror::Error;

use crate::bus::BusError;
use crate::persistence::PersistError;

#[derive(Debug, Error)]
pub enum WalError {
    #[error("wal directory '{}' is inside system temp_dir and rejected by persistent policy", path.display())]
    TempDirNotAllowed { path: PathBuf },
    #[error("invalid wal configuration: {reason}")]
    InvalidConfig { reason: String },
    #[error("wal lease conflict at '{}': held by pid {holder_pid} (session '{holder_session_id}')", lease_path.display())]
    LeaseConflict {
        holder_pid: u32,
        holder_session_id: String,
        lease_path: PathBuf,
    },
    #[error("wal io error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("wal serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("invalid wal frame magic: {found:?}")]
    InvalidFrameMagic { found: [u8; 4] },
    #[error("unknown wal record kind byte: {raw}")]
    UnknownRecordKind { raw: u8 },
    #[error("truncated wal frame header: available {available} bytes, required {required} bytes")]
    FrameHeaderTruncated { available: usize, required: usize },
    #[error(
        "truncated wal frame payload at lsn {lsn}: expected {expected} bytes, available {available} bytes"
    )]
    FramePayloadTruncated {
        lsn: u64,
        expected: usize,
        available: usize,
    },
    #[error(
        "wal frame crc32c mismatch at lsn {lsn}: expected 0x{expected:08x}, actual 0x{actual:08x}"
    )]
    FrameChecksumMismatch {
        lsn: u64,
        expected: u32,
        actual: u32,
    },
    #[error(
        "wal frame chain mismatch at lsn {lsn}: expected prev crc32c 0x{expected_prev_crc32c:08x}, actual 0x{actual_prev_crc32c:08x}"
    )]
    ChainLinkMismatch {
        lsn: u64,
        expected_prev_crc32c: u32,
        actual_prev_crc32c: u32,
    },
    #[error("wal lsn not monotonic: expected at least {expected_min}, found {found}")]
    LsnNotMonotonic { expected_min: u64, found: u64 },
    #[error("wal payload too large: {len} bytes exceeds u32::MAX ({max})")]
    PayloadTooLarge { len: usize, max: u32 },
    #[error("wal replay failed to apply transaction at lsn {lsn}: {source}")]
    ReplayApplyFailed {
        lsn: u64,
        #[source]
        source: BusError,
    },
    #[error("wal checkpoint persistence failed at '{}': {source}", path.display())]
    CheckpointPersistFailed {
        path: PathBuf,
        #[source]
        source: PersistError,
    },
    #[error("wal disk budget exceeded: {current_bytes} bytes > max {max_bytes} bytes")]
    BudgetExceeded { current_bytes: u64, max_bytes: u64 },
    #[error("wal engine has already been cleanly shut down")]
    EngineClosed,
}
