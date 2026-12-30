use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::acoustic::GateVerdictStatus;
use crate::bus::{Actor, BusError, Command};
use crate::id::{ProjectRevision, TrackId};
use crate::sandbox::HunkId;

#[derive(Debug, Error)]
pub enum JournalError {
    #[error("session id must not be empty")]
    EmptySessionId,
    #[error("tool name must not be empty")]
    EmptyToolName,
    #[error("duplicate checkpoint id '{0}'")]
    DuplicateCheckpointId(String),
    #[error("checkpoint '{0}' not found")]
    CheckpointNotFound(String),
    #[error("journal sequence {0} not found")]
    SequenceNotFound(u64),
    #[error("journal sequence discontinuity: expected {expected_seq}, actual {actual_seq}")]
    SequenceDiscontinuity { expected_seq: u64, actual_seq: u64 },
    #[error(
        "journal hash chain broken at seq {seq}: expected prev '{expected_prev_hash}', actual '{actual_prev_hash}'"
    )]
    ChainBroken {
        seq: u64,
        expected_prev_hash: String,
        actual_prev_hash: String,
    },
    #[error(
        "journal entry hash mismatch at seq {seq}: expected '{expected_hash}', actual '{actual_hash}'"
    )]
    EntryHashMismatch {
        seq: u64,
        expected_hash: String,
        actual_hash: String,
    },
    #[error("rollback snapshot hash mismatch: expected '{expected_hash}', actual '{actual_hash}'")]
    RollbackHashMismatch {
        expected_hash: String,
        actual_hash: String,
    },
    #[error("ndjson line {line_number} exceeds byte limit {limit_bytes}")]
    LineTooLong {
        line_number: usize,
        limit_bytes: usize,
    },
    #[error("ndjson entry count exceeds limit {limit}")]
    TooManyEntries { limit: usize },
    #[error("malformed ndjson at line {line_number}: {message}")]
    MalformedNdjsonLine { line_number: usize, message: String },
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("transaction bus error: {0}")]
    Bus(#[from] BusError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HunkDecisionStatus {
    Accepted,
    Rejected,
    AutoIncludedDependency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HunkDecisionRecord {
    pub hunk_id: HunkId,
    pub status: HunkDecisionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_id: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalAcousticDelta {
    pub delta_lufs: f64,
    pub delta_true_peak_dbtp: f64,
    pub delta_spectral_centroid_hz: f64,
    pub clip_count_before: u64,
    pub clip_count_after: u64,
    pub gate_verdict_status: GateVerdictStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiJournalEntry {
    pub seq: u64,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint_id: Option<String>,
    pub actor: Actor,
    pub tool_name: String,
    pub canonical_params_json: String,
    pub base_revision: ProjectRevision,
    pub post_revision: ProjectRevision,
    pub pre_snapshot_hash: String,
    pub post_snapshot_hash: String,
    pub committed_commands: Vec<Command>,
    #[serde(default)]
    pub hunk_decisions: Vec<HunkDecisionRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acoustic_delta: Option<JournalAcousticDelta>,
    pub prev_entry_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone)]
pub struct JournalEntryInput {
    pub checkpoint_id: Option<String>,
    pub actor: Actor,
    pub tool_name: String,
    pub params: serde_json::Value,
    pub base_revision: ProjectRevision,
    pub post_revision: ProjectRevision,
    pub pre_snapshot_hash: String,
    pub post_snapshot_hash: String,
    pub committed_commands: Vec<Command>,
    pub hunk_decisions: Vec<HunkDecisionRecord>,
    pub acoustic_delta: Option<JournalAcousticDelta>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainVerificationReport {
    pub verified_count: usize,
    pub head_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayMismatch {
    pub seq: u64,
    pub expected_hash: String,
    pub actual_hash: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayVerificationReport {
    pub verified_entries: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_mismatch: Option<ReplayMismatch>,
    pub final_snapshot_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointTarget {
    ByCheckpointId(String),
    BySeq(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollbackReport {
    pub target_seq: u64,
    pub target_revision: ProjectRevision,
    pub restored_revision: ProjectRevision,
    pub restored_snapshot_hash: String,
    pub audit_entry_seq: u64,
}
