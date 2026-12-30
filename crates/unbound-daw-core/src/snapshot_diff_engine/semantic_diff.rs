use std::collections::{BTreeMap, BTreeSet};

use super::merkle_tree::ALL_DOMAINS;
use super::{
    SemanticChangeKind, SemanticDiffItem, SemanticDiffSummary, SnapshotMerkleManifest,
    SnapshotNodeDomain,
};

pub fn compute_semantic_diff_internal(
    base: &SnapshotMerkleManifest,
    target: &SnapshotMerkleManifest,
) -> SemanticDiffSummary {
    let mut skipped_unchanged_domains: BTreeSet<SnapshotNodeDomain> = BTreeSet::new();
    let mut changed_domains: BTreeSet<SnapshotNodeDomain> = BTreeSet::new();

    for domain in ALL_DOMAINS {
        let base_root = base.domain_roots.get(&domain);
        let target_root = target.domain_roots.get(&domain);
        if base_root == target_root {
            skipped_unchanged_domains.insert(domain);
        } else {
            changed_domains.insert(domain);
        }
    }

    let mut candidate_keys: BTreeSet<&str> = BTreeSet::new();
    for (key, (domain, _)) in &base.leaf_hashes {
        if changed_domains.contains(domain) {
            candidate_keys.insert(key.as_str());
        }
    }
    for (key, (domain, _)) in &target.leaf_hashes {
        if changed_domains.contains(domain) {
            candidate_keys.insert(key.as_str());
        }
    }

    let mut counts_by_domain: BTreeMap<SnapshotNodeDomain, u32> = BTreeMap::new();
    let mut items: Vec<SemanticDiffItem> = Vec::new();

    for key in candidate_keys {
        let before = base.leaf_hashes.get(key).copied();
        let after = target.leaf_hashes.get(key).copied();
        match (before, after) {
            (None, Some((domain, after_hash))) => {
                *counts_by_domain.entry(domain).or_insert(0) += 1;
                items.push(SemanticDiffItem {
                    entity_key: key.to_string(),
                    domain,
                    kind: SemanticChangeKind::Added,
                    before_hash: None,
                    after_hash: Some(after_hash),
                });
            }
            (Some((domain, before_hash)), None) => {
                *counts_by_domain.entry(domain).or_insert(0) += 1;
                items.push(SemanticDiffItem {
                    entity_key: key.to_string(),
                    domain,
                    kind: SemanticChangeKind::Removed,
                    before_hash: Some(before_hash),
                    after_hash: None,
                });
            }
            (Some((before_domain, before_hash)), Some((after_domain, after_hash))) => {
                if before_domain != after_domain || before_hash != after_hash {
                    *counts_by_domain.entry(after_domain).or_insert(0) += 1;
                    items.push(SemanticDiffItem {
                        entity_key: key.to_string(),
                        domain: after_domain,
                        kind: SemanticChangeKind::Modified,
                        before_hash: Some(before_hash),
                        after_hash: Some(after_hash),
                    });
                }
            }
            (None, None) => {}
        }
    }

    SemanticDiffSummary {
        base_snapshot_id: base.snapshot_id.clone(),
        target_snapshot_id: target.snapshot_id.clone(),
        skipped_unchanged_domains,
        counts_by_domain,
        items,
    }
}
