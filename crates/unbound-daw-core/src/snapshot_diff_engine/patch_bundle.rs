use std::collections::BTreeMap;

use super::merkle_tree::{compute_roots_from_leaf_map, domain_tag};
use super::semantic_diff::compute_semantic_diff_internal;
use super::sha256::{Sha256Hasher, sha256};
use super::{
    DeterministicPatchOp, SemanticChangeKind, SnapshotDiffError, SnapshotMerkleManifest,
    SnapshotPatchBundle,
};

fn change_kind_tag(kind: SemanticChangeKind) -> u8 {
    match kind {
        SemanticChangeKind::Added => 0,
        SemanticChangeKind::Modified => 1,
        SemanticChangeKind::Removed => 2,
    }
}

pub fn compute_bundle_sha256(
    base_root_hash: &[u8; 32],
    target_root_hash: &[u8; 32],
    ops: &[DeterministicPatchOp],
) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(b"USP1");
    hasher.update(base_root_hash);
    hasher.update(target_root_hash);
    hasher.update(&(ops.len() as u64).to_le_bytes());
    for op in ops {
        hasher.update(&(op.entity_key.len() as u64).to_le_bytes());
        hasher.update(op.entity_key.as_bytes());
        hasher.update(&[domain_tag(op.domain), change_kind_tag(op.kind)]);
        match &op.expected_before_hash {
            Some(h) => {
                hasher.update(&[1]);
                hasher.update(h);
            }
            None => hasher.update(&[0]),
        }
        match &op.payload_after {
            Some(bytes) => {
                hasher.update(&[1]);
                hasher.update(&(bytes.len() as u64).to_le_bytes());
                hasher.update(bytes);
            }
            None => hasher.update(&[0]),
        }
    }
    hasher.finalize()
}

pub fn create_patch_bundle_internal(
    base: &SnapshotMerkleManifest,
    target: &SnapshotMerkleManifest,
    target_payloads: &BTreeMap<String, Vec<u8>>,
) -> Result<SnapshotPatchBundle, SnapshotDiffError> {
    let diff = compute_semantic_diff_internal(base, target);
    let mut ops = Vec::with_capacity(diff.items.len());
    for item in diff.items {
        let payload_after = match item.kind {
            SemanticChangeKind::Added | SemanticChangeKind::Modified => {
                let bytes = target_payloads
                    .get(&item.entity_key)
                    .ok_or_else(|| {
                        SnapshotDiffError::SerializationFailed(format!(
                            "missing target payload for {}",
                            item.entity_key
                        ))
                    })?
                    .clone();
                Some(bytes)
            }
            SemanticChangeKind::Removed => None,
        };
        ops.push(DeterministicPatchOp {
            entity_key: item.entity_key,
            domain: item.domain,
            kind: item.kind,
            expected_before_hash: item.before_hash,
            payload_after,
        });
    }
    let bundle_sha256 = compute_bundle_sha256(&base.root_hash, &target.root_hash, &ops);
    Ok(SnapshotPatchBundle {
        base_root_hash: base.root_hash,
        target_root_hash: target.root_hash,
        ops,
        bundle_sha256,
    })
}

pub fn apply_patch_bundle_internal(
    base: &SnapshotMerkleManifest,
    base_payloads: &BTreeMap<String, Vec<u8>>,
    patch: &SnapshotPatchBundle,
) -> Result<(SnapshotMerkleManifest, BTreeMap<String, Vec<u8>>), SnapshotDiffError> {
    if patch.base_root_hash != base.root_hash {
        return Err(SnapshotDiffError::BaseRootMismatch);
    }
    let expected_bundle_hash =
        compute_bundle_sha256(&patch.base_root_hash, &patch.target_root_hash, &patch.ops);
    if expected_bundle_hash != patch.bundle_sha256 {
        return Err(SnapshotDiffError::BundleChecksumMismatch);
    }

    let mut next_leaves = base.leaf_hashes.clone();
    let mut next_payloads = base_payloads.clone();

    for op in &patch.ops {
        let current_hash = next_leaves.get(&op.entity_key).map(|(_, h)| *h);
        if current_hash != op.expected_before_hash {
            return Err(SnapshotDiffError::PreconditionHashMismatch(
                op.entity_key.clone(),
            ));
        }
        match op.kind {
            SemanticChangeKind::Added | SemanticChangeKind::Modified => {
                let bytes = op.payload_after.as_ref().ok_or_else(|| {
                    SnapshotDiffError::SerializationFailed(format!(
                        "missing patch payload for {}",
                        op.entity_key
                    ))
                })?;
                let digest = sha256(bytes);
                next_leaves.insert(op.entity_key.clone(), (op.domain, digest));
                next_payloads.insert(op.entity_key.clone(), bytes.clone());
            }
            SemanticChangeKind::Removed => {
                next_leaves.remove(&op.entity_key);
                next_payloads.remove(&op.entity_key);
            }
        }
    }

    let (domain_roots, root_hash) = compute_roots_from_leaf_map(&next_leaves);
    if root_hash != patch.target_root_hash {
        return Err(SnapshotDiffError::TargetRootVerificationFailed);
    }

    let manifest = SnapshotMerkleManifest {
        snapshot_id: base.snapshot_id.clone(),
        parent_snapshot_ids: vec![base.snapshot_id.clone()],
        author_id: base.author_id.clone(),
        created_unix_ms: base.created_unix_ms,
        label_zh: base.label_zh.clone(),
        domain_roots,
        root_hash,
        leaf_hashes: next_leaves,
    };

    Ok((manifest, next_payloads))
}
