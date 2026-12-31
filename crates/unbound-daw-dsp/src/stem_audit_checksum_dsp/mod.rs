pub mod crc32c;
pub mod digest;
pub mod preflight;
pub mod rt_audit;

pub use crc32c::{ChunkCrc32c, crc32c_bytes, crc32c_f32_le};
pub use digest::{
    SHA256_DIGEST_LEN, SHA256_HEX_LEN, StreamingDigest256, constant_time_eq_bytes, digest256_bytes,
    digest256_f32_le,
};
pub use preflight::{
    DEFAULT_DENORMAL_THRESHOLD, IntegrityVerdict, MAX_SAFE_TRUE_PEAK_DBTP, RtChunkPreflightSummary,
    StemChunkPreflightReport, StemPreflightConfig, analyze_interleaved_chunk,
    analyze_interleaved_chunk_rt, verify_chunk_checksum, verify_f32_stem_frame,
};
pub use rt_audit::{
    RtAuditSnapshot, RtFrameChecksumAudit, audit_realtime_block_in_place,
    audit_realtime_block_with_checksum,
};

#[cfg(test)]
mod tests;
