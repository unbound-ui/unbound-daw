pub mod codec;
pub mod hash;
pub mod journal;
pub mod replay;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    DEFAULT_MAX_NDJSON_ENTRIES, DEFAULT_MAX_NDJSON_LINE_BYTES, NdjsonCodecLimits, decode_ndjson,
    encode_ndjson,
};
pub use hash::{
    GENESIS_ENTRY_HASH, canonical_project_hash, canonical_value_hash, canonicalize_json_value,
    sha256_hex,
};
pub use journal::AiSessionJournal;
pub use replay::{replay_and_verify, rollback_to_checkpoint};
pub use types::{
    AiJournalEntry, ChainVerificationReport, CheckpointTarget, HunkDecisionRecord,
    HunkDecisionStatus, JournalAcousticDelta, JournalEntryInput, JournalError, ReplayMismatch,
    ReplayVerificationReport, RollbackReport,
};
