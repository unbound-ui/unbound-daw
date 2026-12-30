pub mod merkle_tree;
pub mod patch_bundle;
pub mod persistence;
pub mod semantic_diff;
pub mod sha256;
pub mod three_way;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const SNAPSHOT_DIFF_EXT_KEY: &str = "snapshot_diff_engine_v1";
pub const SNAPSHOT_DIFF_SCHEMA_V1: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotNodeDomain {
    GlobalTransport,
    TrackMetadata,
    AudioClip,
    MidiSequence,
    AutomationLane,
    MixerInsert,
    RoutingGraph,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotLeafEntry {
    pub entity_key: String,
    pub domain: SnapshotNodeDomain,
    pub canonical_payload: Vec<u8>,
    pub content_sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotMerkleManifest {
    pub snapshot_id: String,
    pub parent_snapshot_ids: Vec<String>,
    pub author_id: String,
    pub created_unix_ms: u64,
    pub label_zh: String,
    pub domain_roots: BTreeMap<SnapshotNodeDomain, [u8; 32]>,
    pub root_hash: [u8; 32],
    pub leaf_hashes: BTreeMap<String, (SnapshotNodeDomain, [u8; 32])>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SemanticChangeKind {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticDiffItem {
    pub entity_key: String,
    pub domain: SnapshotNodeDomain,
    pub kind: SemanticChangeKind,
    pub before_hash: Option<[u8; 32]>,
    pub after_hash: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticDiffSummary {
    pub base_snapshot_id: String,
    pub target_snapshot_id: String,
    pub skipped_unchanged_domains: BTreeSet<SnapshotNodeDomain>,
    pub counts_by_domain: BTreeMap<SnapshotNodeDomain, u32>,
    pub items: Vec<SemanticDiffItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicPatchOp {
    pub entity_key: String,
    pub domain: SnapshotNodeDomain,
    pub kind: SemanticChangeKind,
    pub expected_before_hash: Option<[u8; 32]>,
    pub payload_after: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPatchBundle {
    pub base_root_hash: [u8; 32],
    pub target_root_hash: [u8; 32],
    pub ops: Vec<DeterministicPatchOp>,
    pub bundle_sha256: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreeWayConflictKind {
    BothModifiedSameEntity,
    ModifyDeleteConflict,
    BothAddedDifferentContent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreeWayConflictItem {
    pub entity_key: String,
    pub domain: SnapshotNodeDomain,
    pub kind: ThreeWayConflictKind,
    pub base_hash: Option<[u8; 32]>,
    pub ours_hash: Option<[u8; 32]>,
    pub theirs_hash: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotDiffError {
    BaseRootMismatch,
    TargetRootVerificationFailed,
    DuplicateEntityKey(String),
    PreconditionHashMismatch(String),
    BundleChecksumMismatch,
    SerializationFailed(String),
}

impl fmt::Display for SnapshotDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BaseRootMismatch => write!(f, "base root hash mismatch"),
            Self::TargetRootVerificationFailed => write!(f, "target root verification failed"),
            Self::DuplicateEntityKey(key) => write!(f, "duplicate entity key: {key}"),
            Self::PreconditionHashMismatch(key) => {
                write!(f, "precondition hash mismatch for entity: {key}")
            }
            Self::BundleChecksumMismatch => write!(f, "patch bundle checksum mismatch"),
            Self::SerializationFailed(msg) => write!(f, "serialization failed: {msg}"),
        }
    }
}

impl std::error::Error for SnapshotDiffError {}

pub struct SnapshotDiffEngine;

impl SnapshotDiffEngine {
    pub fn build_manifest(
        snapshot_id: &str,
        parent_snapshot_ids: Vec<String>,
        author_id: &str,
        created_unix_ms: u64,
        label_zh: &str,
        leaves: &[SnapshotLeafEntry],
    ) -> Result<(SnapshotMerkleManifest, BTreeMap<String, Vec<u8>>), SnapshotDiffError> {
        merkle_tree::build_manifest_internal(
            snapshot_id,
            parent_snapshot_ids,
            author_id,
            created_unix_ms,
            label_zh,
            leaves,
        )
    }

    pub fn compute_semantic_diff(
        base: &SnapshotMerkleManifest,
        target: &SnapshotMerkleManifest,
    ) -> SemanticDiffSummary {
        semantic_diff::compute_semantic_diff_internal(base, target)
    }

    pub fn create_patch_bundle(
        base: &SnapshotMerkleManifest,
        target: &SnapshotMerkleManifest,
        target_payloads: &BTreeMap<String, Vec<u8>>,
    ) -> Result<SnapshotPatchBundle, SnapshotDiffError> {
        patch_bundle::create_patch_bundle_internal(base, target, target_payloads)
    }

    pub fn apply_patch_bundle(
        base: &SnapshotMerkleManifest,
        base_payloads: &BTreeMap<String, Vec<u8>>,
        patch: &SnapshotPatchBundle,
    ) -> Result<(SnapshotMerkleManifest, BTreeMap<String, Vec<u8>>), SnapshotDiffError> {
        patch_bundle::apply_patch_bundle_internal(base, base_payloads, patch)
    }

    pub fn detect_three_way_conflicts(
        base: &SnapshotMerkleManifest,
        ours: &SnapshotMerkleManifest,
        theirs: &SnapshotMerkleManifest,
    ) -> Vec<ThreeWayConflictItem> {
        three_way::detect_three_way_conflicts_internal(base, ours, theirs)
    }
}

#[cfg(test)]
mod tests;
