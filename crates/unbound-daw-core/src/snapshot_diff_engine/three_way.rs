use std::collections::BTreeSet;

use super::{SnapshotMerkleManifest, ThreeWayConflictItem, ThreeWayConflictKind};

pub fn detect_three_way_conflicts_internal(
    base: &SnapshotMerkleManifest,
    ours: &SnapshotMerkleManifest,
    theirs: &SnapshotMerkleManifest,
) -> Vec<ThreeWayConflictItem> {
    let mut all_keys: BTreeSet<&str> = BTreeSet::new();
    for key in base.leaf_hashes.keys() {
        all_keys.insert(key.as_str());
    }
    for key in ours.leaf_hashes.keys() {
        all_keys.insert(key.as_str());
    }
    for key in theirs.leaf_hashes.keys() {
        all_keys.insert(key.as_str());
    }

    let mut conflicts = Vec::new();
    for key in all_keys {
        let b = base.leaf_hashes.get(key).copied();
        let o = ours.leaf_hashes.get(key).copied();
        let t = theirs.leaf_hashes.get(key).copied();

        if o == t || b == o || b == t {
            continue;
        }

        let (kind, domain) = match (b, o, t) {
            (None, Some((od, _)), Some(_)) => (ThreeWayConflictKind::BothAddedDifferentContent, od),
            (Some(_), Some((od, _)), Some(_)) => (ThreeWayConflictKind::BothModifiedSameEntity, od),
            (Some((bd, _)), Some(_), None) | (Some((bd, _)), None, Some(_)) => {
                (ThreeWayConflictKind::ModifyDeleteConflict, bd)
            }
            (None, Some((od, _)), None) => (ThreeWayConflictKind::ModifyDeleteConflict, od),
            (None, None, Some((td, _))) => (ThreeWayConflictKind::ModifyDeleteConflict, td),
            (Some((bd, _)), None, None) => (ThreeWayConflictKind::ModifyDeleteConflict, bd),
            (None, None, None) => continue,
        };

        conflicts.push(ThreeWayConflictItem {
            entity_key: key.to_string(),
            domain,
            kind,
            base_hash: b.map(|(_, h)| h),
            ours_hash: o.map(|(_, h)| h),
            theirs_hash: t.map(|(_, h)| h),
        });
    }

    conflicts
}
