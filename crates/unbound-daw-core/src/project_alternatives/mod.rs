pub mod branch_tree;
pub mod error;
pub mod persistence;
pub mod semantic_diff;
pub mod snapshot_store;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::ProjectAlternativesError;
pub use persistence::{
    PROJECT_ALTERNATIVES_CHECKSUM_FIELD, load_project_alternatives, save_project_alternatives,
};
pub use semantic_diff::compute_semantic_project_diff;
pub use types::{
    AlternativeBranch, AlternativeId, AlternativeKind, AutomationDiffEntry, AutomationDiffKind,
    MAX_ALTERNATIVE_BRANCHES, MAX_SNAPSHOTS_PER_BRANCH, MidiNoteDiffEntry, MidiNoteDiffKind,
    MixerChainDiffEntry, MixerChainDiffKind, PROJECT_ALTERNATIVES_EXTENSION_KEY,
    PROJECT_ALTERNATIVES_SCHEMA_VERSION, ProjectAlternativesDocument, ProjectSnapshotNode,
    SemanticDiffSummary, SemanticProjectDiff, SharedTrackBlob, SnapshotId, TrackDiffEntry,
    TrackDiffKind,
};
