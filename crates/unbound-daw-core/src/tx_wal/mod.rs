pub mod checkpoint;
pub mod error;
pub mod lease;
pub mod record;
pub mod replay;
pub mod segment;
pub mod writer;

#[cfg(test)]
mod tests;

pub use checkpoint::{
    CHECKPOINT_FILE_PREFIX, CHECKPOINT_FILE_SUFFIX, CheckpointCompactionReport,
    CheckpointSnapshotInfo, checkpoint_file_name, discover_checkpoints, load_checkpoint_snapshot,
    parse_checkpoint_seq, reclaim_obsolete_files, write_checkpoint_snapshot,
};
pub use error::WalError;
pub use lease::{WAL_LEASE_FILE_NAME, WalLeaseGuard, WalLeaseRecord, inspect_lease};
pub use record::{
    CheckpointMarkerPayload, CleanShutdownPayload, TxCommitPayload, WAL_FRAME_HEADER_BYTES,
    WAL_FRAME_MAGIC, WalRecordFrame, WalRecordKind, WalRecordPayload, crc32c, crc32c_update,
};
pub use replay::{WalReplayOutcome, WalReplayReport, inspect_wal_readonly, replay_wal};
pub use segment::{
    WAL_SEGMENT_PREFIX, WAL_SEGMENT_SUFFIX, WalSegmentInfo, discover_segments, parse_segment_seq,
    remove_segment, segment_file_name, segment_path, total_segment_bytes, truncate_segment,
};
pub use writer::{
    DEFAULT_CHECKPOINT_EVERY_TXS, DEFAULT_GROUP_COMMIT_MAX_DELAY_MS, DEFAULT_MAX_WAL_TOTAL_BYTES,
    DEFAULT_SEGMENT_MAX_BYTES, TxWalEngine, WalAppendReceipt, WalDirPolicy, WalWriterConfig,
    is_inside_temp_dir,
};
