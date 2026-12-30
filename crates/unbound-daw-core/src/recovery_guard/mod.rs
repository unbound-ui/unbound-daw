use std::path::PathBuf;

use thiserror::Error;

pub mod depth_guard;
pub mod lz77_guard;
pub mod path_sandbox;

#[cfg(test)]
mod tests;

pub const DEFAULT_MAX_UNCOMPRESSED_FRAME_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_MAX_COMPRESSED_FRAME_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_MAX_HEADER_BYTES: usize = 256 * 1024;
pub const DEFAULT_MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_MAX_LEASE_BYTES: usize = 1024 * 1024;
pub const DEFAULT_MAX_EXPANSION_RATIO: usize = 32;
pub const DEFAULT_RATIO_CHECK_MIN_OUTPUT_BYTES: usize = 64 * 1024;
pub const DEFAULT_MAX_JSON_DEPTH: usize = 64;
pub const DEFAULT_MAX_DELTA_OPS: usize = 250_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryGuardPolicy {
    pub max_uncompressed_frame_bytes: usize,
    pub max_compressed_frame_bytes: usize,
    pub max_header_bytes: usize,
    pub max_manifest_bytes: usize,
    pub max_lease_bytes: usize,
    pub max_expansion_ratio: usize,
    pub ratio_check_min_output_bytes: usize,
    pub max_json_depth: usize,
    pub max_delta_ops: usize,
}

impl Default for RecoveryGuardPolicy {
    fn default() -> Self {
        Self {
            max_uncompressed_frame_bytes: DEFAULT_MAX_UNCOMPRESSED_FRAME_BYTES,
            max_compressed_frame_bytes: DEFAULT_MAX_COMPRESSED_FRAME_BYTES,
            max_header_bytes: DEFAULT_MAX_HEADER_BYTES,
            max_manifest_bytes: DEFAULT_MAX_MANIFEST_BYTES,
            max_lease_bytes: DEFAULT_MAX_LEASE_BYTES,
            max_expansion_ratio: DEFAULT_MAX_EXPANSION_RATIO,
            ratio_check_min_output_bytes: DEFAULT_RATIO_CHECK_MIN_OUTPUT_BYTES,
            max_json_depth: DEFAULT_MAX_JSON_DEPTH,
            max_delta_ops: DEFAULT_MAX_DELTA_OPS,
        }
    }
}

#[derive(Debug, Error)]
pub enum RecoveryGuardError {
    #[error("path contains NUL byte: {raw}")]
    NullByteInPath { raw: String },
    #[error("path traversal outside sandbox rejected: {raw}")]
    PathTraversal { raw: String },
    #[error("absolute path disallowed in sandbox: {raw}")]
    AbsolutePathRejected { raw: String },
    #[error("invalid snapshot frame file name: {file_name}")]
    InvalidFrameFileName { file_name: String },
    #[error("symlink escapes sandbox root at '{}'", path.display())]
    SymlinkEscape { path: PathBuf },
    #[error("non-regular file rejected at '{}'", path.display())]
    NonRegularFile { path: PathBuf },
    #[error("file exceeds maximum allowed size {max_bytes} bytes at '{}'", path.display())]
    FileSizeLimitExceeded { path: PathBuf, max_bytes: usize },
    #[error("frame header length {actual} exceeds maximum {max_bytes} bytes")]
    HeaderSizeLimitExceeded { actual: usize, max_bytes: usize },
    #[error("compressed frame length {actual} exceeds maximum {max_bytes} bytes")]
    CompressedSizeLimitExceeded { actual: usize, max_bytes: usize },
    #[error("decompressed size {declared_or_actual} exceeds maximum {max_bytes} bytes")]
    DecompressionSizeLimitExceeded {
        declared_or_actual: u64,
        max_bytes: usize,
    },
    #[error(
        "lz77 expansion ratio exceeded: output {output_bytes} bytes from {input_bytes} input bytes exceeds max ratio {max_ratio}x"
    )]
    ExpansionRatioExceeded {
        input_bytes: usize,
        output_bytes: usize,
        max_ratio: usize,
    },
    #[error("json nesting depth {depth} exceeds maximum allowed depth {max_depth}")]
    JsonDepthExceeded { depth: usize, max_depth: usize },
    #[error("delta path or value depth {depth} exceeds maximum allowed depth {max_depth}")]
    DeltaDepthExceeded { depth: usize, max_depth: usize },
    #[error("delta operation count {count} exceeds maximum allowed {max_ops}")]
    DeltaOpCountExceeded { count: usize, max_ops: usize },
    #[error("sandbox I/O failed at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub use depth_guard::{check_delta_ops_depth, check_json_bytes_depth, check_json_value_depth};
pub use lz77_guard::{
    Lz77Budget, check_frame_section_limits, validate_lz77_budget_prealloc,
    validate_lz77_step_budget,
};
pub use path_sandbox::{
    read_regular_file_bounded, read_sandboxed_file_bounded, read_sandboxed_frame_file,
    remove_sandboxed_frame_file, resolve_sandboxed_path, validate_frame_file_name,
    validate_no_nul_bytes,
};
