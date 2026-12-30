use std::collections::BTreeMap;

use super::sha256::Sha256Hasher;
use super::{SnapshotDiffError, SnapshotLeafEntry, SnapshotMerkleManifest, SnapshotNodeDomain};

pub const ALL_DOMAINS: [SnapshotNodeDomain; 7] = [
    SnapshotNodeDomain::GlobalTransport,
    SnapshotNodeDomain::TrackMetadata,
    SnapshotNodeDomain::AudioClip,
    SnapshotNodeDomain::MidiSequence,
    SnapshotNodeDomain::AutomationLane,
    SnapshotNodeDomain::MixerInsert,
    SnapshotNodeDomain::RoutingGraph,
];

pub fn domain_tag(domain: SnapshotNodeDomain) -> u8 {
    match domain {
        SnapshotNodeDomain::GlobalTransport => 0,
        SnapshotNodeDomain::TrackMetadata => 1,
        SnapshotNodeDomain::AudioClip => 2,
        SnapshotNodeDomain::MidiSequence => 3,
        SnapshotNodeDomain::AutomationLane => 4,
        SnapshotNodeDomain::MixerInsert => 5,
        SnapshotNodeDomain::RoutingGraph => 6,
    }
}

pub fn domain_from_tag(tag: u8) -> Result<SnapshotNodeDomain, SnapshotDiffError> {
    match tag {
        0 => Ok(SnapshotNodeDomain::GlobalTransport),
        1 => Ok(SnapshotNodeDomain::TrackMetadata),
        2 => Ok(SnapshotNodeDomain::AudioClip),
        3 => Ok(SnapshotNodeDomain::MidiSequence),
        4 => Ok(SnapshotNodeDomain::AutomationLane),
        5 => Ok(SnapshotNodeDomain::MixerInsert),
        6 => Ok(SnapshotNodeDomain::RoutingGraph),
        _ => Err(SnapshotDiffError::SerializationFailed(format!(
            "unknown domain tag {tag}"
        ))),
    }
}

pub fn hash_leaf_node(
    domain: SnapshotNodeDomain,
    entity_key: &str,
    content_hash: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(&[0x00, domain_tag(domain)]);
    hasher.update(&(entity_key.len() as u64).to_le_bytes());
    hasher.update(entity_key.as_bytes());
    hasher.update(content_hash);
    hasher.finalize()
}

fn hash_internal_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(&[0x01]);
    hasher.update(left);
    hasher.update(right);
    hasher.finalize()
}

pub fn compute_domain_root(
    domain: SnapshotNodeDomain,
    sorted_entries: &[(&str, [u8; 32])],
) -> [u8; 32] {
    if sorted_entries.is_empty() {
        let mut hasher = Sha256Hasher::new();
        hasher.update(&[0x02, domain_tag(domain)]);
        return hasher.finalize();
    }
    let mut level: Vec<[u8; 32]> = sorted_entries
        .iter()
        .map(|(key, hash)| hash_leaf_node(domain, key, hash))
        .collect();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut idx = 0usize;
        while idx < level.len() {
            let left = level[idx];
            let right = if idx + 1 < level.len() {
                level[idx + 1]
            } else {
                left
            };
            next.push(hash_internal_node(&left, &right));
            idx += 2;
        }
        level = next;
    }
    level[0]
}

pub fn compute_roots_from_leaf_map(
    leaf_hashes: &BTreeMap<String, (SnapshotNodeDomain, [u8; 32])>,
) -> (BTreeMap<SnapshotNodeDomain, [u8; 32]>, [u8; 32]) {
    let mut grouped: BTreeMap<SnapshotNodeDomain, Vec<(&str, [u8; 32])>> = BTreeMap::new();
    for domain in ALL_DOMAINS {
        grouped.insert(domain, Vec::new());
    }
    for (key, (domain, hash)) in leaf_hashes {
        if let Some(bucket) = grouped.get_mut(domain) {
            bucket.push((key.as_str(), *hash));
        }
    }
    let mut domain_roots = BTreeMap::new();
    let mut root_hasher = Sha256Hasher::new();
    root_hasher.update(&[0x03]);
    for domain in ALL_DOMAINS {
        let entries = grouped.get(&domain).map(Vec::as_slice).unwrap_or(&[]);
        let domain_root = compute_domain_root(domain, entries);
        root_hasher.update(&[domain_tag(domain)]);
        root_hasher.update(&domain_root);
        domain_roots.insert(domain, domain_root);
    }
    let root_hash = root_hasher.finalize();
    (domain_roots, root_hash)
}

pub fn build_manifest_internal(
    snapshot_id: &str,
    mut parent_snapshot_ids: Vec<String>,
    author_id: &str,
    created_unix_ms: u64,
    label_zh: &str,
    leaves: &[SnapshotLeafEntry],
) -> Result<(SnapshotMerkleManifest, BTreeMap<String, Vec<u8>>), SnapshotDiffError> {
    let mut leaf_hashes: BTreeMap<String, (SnapshotNodeDomain, [u8; 32])> = BTreeMap::new();
    let mut payloads: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    for leaf in leaves {
        if leaf_hashes.contains_key(&leaf.entity_key) {
            return Err(SnapshotDiffError::DuplicateEntityKey(
                leaf.entity_key.clone(),
            ));
        }
        let digest = super::sha256::sha256(&leaf.canonical_payload);
        leaf_hashes.insert(leaf.entity_key.clone(), (leaf.domain, digest));
        payloads.insert(leaf.entity_key.clone(), leaf.canonical_payload.clone());
    }

    parent_snapshot_ids.sort();
    parent_snapshot_ids.dedup();

    let (domain_roots, root_hash) = compute_roots_from_leaf_map(&leaf_hashes);

    let manifest = SnapshotMerkleManifest {
        snapshot_id: snapshot_id.to_string(),
        parent_snapshot_ids,
        author_id: author_id.to_string(),
        created_unix_ms,
        label_zh: label_zh.to_string(),
        domain_roots,
        root_hash,
        leaf_hashes,
    };

    Ok((manifest, payloads))
}
