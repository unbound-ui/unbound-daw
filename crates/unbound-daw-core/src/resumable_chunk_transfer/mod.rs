pub mod bandwidth;
pub mod checksum;
pub mod codec;
pub mod error;
pub mod queue;
pub mod retry;

#[cfg(test)]
mod tests;

pub use bandwidth::{BandwidthBudget, refill_and_consume_tokens};
pub use checksum::{
    ChunkCrc32c, ChunkSha256, SHA256_HEX_LEN, crc32c, hex_encode_lower, sha256_digest, sha256_hex,
    verify_chunk_integrity,
};
pub use codec::{
    RESUMABLE_QUEUE_EXT_KEY, SNAPSHOT_MAGIC, TRANSFER_QUEUE_SCHEMA_VERSION, decode_queue_snapshot,
    encode_queue_snapshot,
};
pub use error::TransferError;
pub use queue::{
    MAX_CHUNKS_PER_TASK, MAX_QUEUE_TASKS, QueueSummary, ResumableTransferQueue, TransferChunkPlan,
    TransferChunkProgress, TransferDirection, TransferPriority, TransferQueueTask,
    TransferTaskState, advance_chunk_progress, build_transfer_plan, cancel_task, enqueue_task,
    mark_chunk_verified, pause_task, record_task_failure, resume_task, select_next_runnable_task,
    summarize_queue, transition_task_state,
};
pub use retry::{RetryBackoffPolicy, schedule_retry_backoff};
