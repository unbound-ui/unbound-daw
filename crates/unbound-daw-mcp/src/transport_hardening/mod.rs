pub mod bounded_reader;
pub mod deadline;
pub mod guard_loop;
pub mod json_depth;

#[cfg(test)]
mod tests;

pub use bounded_reader::{
    BoundedLineReader, DEFAULT_FRAME_LIMIT_BYTES, MAX_FRAME_LIMIT_BYTES, MIN_FRAME_LIMIT_BYTES,
    ReadFrameOutcome,
};
pub use deadline::{
    CancelHandle, ERR_REQUEST_CANCELLED, ERR_REQUEST_TIMEOUT, RequestDeadlineGuard,
};
pub use guard_loop::{HardenedLoopConfig, HardenedLoopStats, run_hardened_stdio_loop};
pub use json_depth::{
    DEFAULT_MAX_COLLECTION_ITEMS, DEFAULT_MAX_JSON_DEPTH, DEFAULT_MAX_STRING_BYTES,
    JsonDepthScanner, JsonScanConfig, JsonScanSummary,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportHardeningError {
    #[error("frame limit {actual} outside allowed range {min}..={max}")]
    InvalidFrameLimit {
        actual: usize,
        min: usize,
        max: usize,
    },
    #[error("frame exceeds byte limit {limit_bytes}")]
    FrameTooLarge { limit_bytes: usize },
    #[error("invalid utf-8 frame: {0}")]
    InvalidUtf8(String),
    #[error("json nesting depth exceeds limit {max_depth}")]
    MaxDepthExceeded { max_depth: usize },
    #[error("json string exceeds byte limit {max_string_bytes}")]
    StringTooLong { max_string_bytes: usize },
    #[error("json collection item count exceeds limit {max_collection_items}")]
    CollectionTooLarge { max_collection_items: usize },
    #[error("malformed json token at byte offset {offset}: {reason}")]
    MalformedJson { offset: usize, reason: String },
    #[error("request exceeded deadline of {timeout_ms}ms")]
    RequestTimeout { timeout_ms: u64 },
    #[error("request cancelled")]
    RequestCancelled,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
