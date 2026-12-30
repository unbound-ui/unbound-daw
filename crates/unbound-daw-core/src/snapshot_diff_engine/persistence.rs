use std::collections::BTreeMap;

use super::merkle_tree::{ALL_DOMAINS, compute_roots_from_leaf_map, domain_from_tag, domain_tag};
use super::patch_bundle::compute_bundle_sha256;
use super::sha256::{hex_decode, hex_encode, sha256};
use super::{
    DeterministicPatchOp, SNAPSHOT_DIFF_SCHEMA_V1, SemanticChangeKind, SnapshotDiffError,
    SnapshotMerkleManifest, SnapshotPatchBundle,
};

const MANIFEST_MAGIC: &[u8; 4] = b"USM1";
const PATCH_MAGIC: &[u8; 4] = b"USP1";

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    write_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn read_bytes<'a>(
    input: &'a [u8],
    cursor: &mut usize,
    len: usize,
) -> Result<&'a [u8], SnapshotDiffError> {
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| SnapshotDiffError::SerializationFailed("length overflow".to_string()))?;
    if end > input.len() {
        return Err(SnapshotDiffError::SerializationFailed(
            "truncated payload".to_string(),
        ));
    }
    let slice = &input[*cursor..end];
    *cursor = end;
    Ok(slice)
}

fn read_u8(input: &[u8], cursor: &mut usize) -> Result<u8, SnapshotDiffError> {
    Ok(read_bytes(input, cursor, 1)?[0])
}

fn read_u32(input: &[u8], cursor: &mut usize) -> Result<u32, SnapshotDiffError> {
    let b = read_bytes(input, cursor, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64(input: &[u8], cursor: &mut usize) -> Result<u64, SnapshotDiffError> {
    let b = read_bytes(input, cursor, 8)?;
    Ok(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn read_hash(input: &[u8], cursor: &mut usize) -> Result<[u8; 32], SnapshotDiffError> {
    let b = read_bytes(input, cursor, 32)?;
    let mut hash = [0u8; 32];
    hash.copy_from_slice(b);
    Ok(hash)
}

fn read_str(input: &[u8], cursor: &mut usize) -> Result<String, SnapshotDiffError> {
    let len = read_u32(input, cursor)? as usize;
    let b = read_bytes(input, cursor, len)?;
    String::from_utf8(b.to_vec())
        .map_err(|_| SnapshotDiffError::SerializationFailed("invalid utf-8".to_string()))
}

pub fn encode_manifest(manifest: &SnapshotMerkleManifest) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MANIFEST_MAGIC);
    write_u32(&mut out, SNAPSHOT_DIFF_SCHEMA_V1);
    write_str(&mut out, &manifest.snapshot_id);
    write_u32(&mut out, manifest.parent_snapshot_ids.len() as u32);
    for parent in &manifest.parent_snapshot_ids {
        write_str(&mut out, parent);
    }
    write_str(&mut out, &manifest.author_id);
    write_u64(&mut out, manifest.created_unix_ms);
    write_str(&mut out, &manifest.label_zh);
    write_u32(&mut out, ALL_DOMAINS.len() as u32);
    for domain in ALL_DOMAINS {
        out.push(domain_tag(domain));
        let root = manifest
            .domain_roots
            .get(&domain)
            .copied()
            .unwrap_or([0u8; 32]);
        out.extend_from_slice(&root);
    }
    out.extend_from_slice(&manifest.root_hash);
    write_u32(&mut out, manifest.leaf_hashes.len() as u32);
    for (key, (domain, hash)) in &manifest.leaf_hashes {
        write_str(&mut out, key);
        out.push(domain_tag(*domain));
        out.extend_from_slice(hash);
    }
    let checksum = sha256(&out);
    out.extend_from_slice(&checksum);
    out
}

pub fn decode_manifest(bytes: &[u8]) -> Result<SnapshotMerkleManifest, SnapshotDiffError> {
    if bytes.len() < 32 {
        return Err(SnapshotDiffError::SerializationFailed(
            "manifest too short".to_string(),
        ));
    }
    let (body, tail) = bytes.split_at(bytes.len() - 32);
    let expected = sha256(body);
    if expected.as_slice() != tail {
        return Err(SnapshotDiffError::BundleChecksumMismatch);
    }

    let mut cursor = 0usize;
    let magic = read_bytes(body, &mut cursor, 4)?;
    if magic != MANIFEST_MAGIC {
        return Err(SnapshotDiffError::SerializationFailed(
            "invalid manifest magic".to_string(),
        ));
    }
    let version = read_u32(body, &mut cursor)?;
    if version != SNAPSHOT_DIFF_SCHEMA_V1 {
        return Err(SnapshotDiffError::SerializationFailed(format!(
            "unsupported schema version {version}"
        )));
    }
    let snapshot_id = read_str(body, &mut cursor)?;
    let parent_count = read_u32(body, &mut cursor)? as usize;
    let mut parent_snapshot_ids = Vec::with_capacity(parent_count);
    for _ in 0..parent_count {
        parent_snapshot_ids.push(read_str(body, &mut cursor)?);
    }
    let author_id = read_str(body, &mut cursor)?;
    let created_unix_ms = read_u64(body, &mut cursor)?;
    let label_zh = read_str(body, &mut cursor)?;
    let domain_count = read_u32(body, &mut cursor)? as usize;
    let mut domain_roots = BTreeMap::new();
    for _ in 0..domain_count {
        let domain = domain_from_tag(read_u8(body, &mut cursor)?)?;
        let hash = read_hash(body, &mut cursor)?;
        domain_roots.insert(domain, hash);
    }
    let root_hash = read_hash(body, &mut cursor)?;
    let leaf_count = read_u32(body, &mut cursor)? as usize;
    let mut leaf_hashes = BTreeMap::new();
    for _ in 0..leaf_count {
        let key = read_str(body, &mut cursor)?;
        if leaf_hashes.contains_key(&key) {
            return Err(SnapshotDiffError::DuplicateEntityKey(key));
        }
        let domain = domain_from_tag(read_u8(body, &mut cursor)?)?;
        let hash = read_hash(body, &mut cursor)?;
        leaf_hashes.insert(key, (domain, hash));
    }
    if cursor != body.len() {
        return Err(SnapshotDiffError::SerializationFailed(
            "trailing bytes in manifest".to_string(),
        ));
    }
    let (recomputed_domains, recomputed_root) = compute_roots_from_leaf_map(&leaf_hashes);
    if recomputed_domains != domain_roots || recomputed_root != root_hash {
        return Err(SnapshotDiffError::TargetRootVerificationFailed);
    }
    Ok(SnapshotMerkleManifest {
        snapshot_id,
        parent_snapshot_ids,
        author_id,
        created_unix_ms,
        label_zh,
        domain_roots,
        root_hash,
        leaf_hashes,
    })
}

pub fn encode_manifest_hex(manifest: &SnapshotMerkleManifest) -> String {
    hex_encode(&encode_manifest(manifest))
}

pub fn decode_manifest_hex(hex_str: &str) -> Result<SnapshotMerkleManifest, SnapshotDiffError> {
    let bytes = hex_decode(hex_str)?;
    decode_manifest(&bytes)
}

pub fn encode_patch_bundle(bundle: &SnapshotPatchBundle) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(PATCH_MAGIC);
    write_u32(&mut out, SNAPSHOT_DIFF_SCHEMA_V1);
    out.extend_from_slice(&bundle.base_root_hash);
    out.extend_from_slice(&bundle.target_root_hash);
    write_u32(&mut out, bundle.ops.len() as u32);
    for op in &bundle.ops {
        write_str(&mut out, &op.entity_key);
        out.push(domain_tag(op.domain));
        let kind_tag = match op.kind {
            SemanticChangeKind::Added => 0u8,
            SemanticChangeKind::Modified => 1u8,
            SemanticChangeKind::Removed => 2u8,
        };
        out.push(kind_tag);
        match &op.expected_before_hash {
            Some(h) => {
                out.push(1);
                out.extend_from_slice(h);
            }
            None => out.push(0),
        }
        match &op.payload_after {
            Some(bytes) => {
                out.push(1);
                write_u32(&mut out, bytes.len() as u32);
                out.extend_from_slice(bytes);
            }
            None => out.push(0),
        }
    }
    out.extend_from_slice(&bundle.bundle_sha256);
    out
}

pub fn decode_patch_bundle(bytes: &[u8]) -> Result<SnapshotPatchBundle, SnapshotDiffError> {
    let mut cursor = 0usize;
    let magic = read_bytes(bytes, &mut cursor, 4)?;
    if magic != PATCH_MAGIC {
        return Err(SnapshotDiffError::SerializationFailed(
            "invalid patch magic".to_string(),
        ));
    }
    let version = read_u32(bytes, &mut cursor)?;
    if version != SNAPSHOT_DIFF_SCHEMA_V1 {
        return Err(SnapshotDiffError::SerializationFailed(format!(
            "unsupported schema version {version}"
        )));
    }
    let base_root_hash = read_hash(bytes, &mut cursor)?;
    let target_root_hash = read_hash(bytes, &mut cursor)?;
    let op_count = read_u32(bytes, &mut cursor)? as usize;
    let mut ops = Vec::with_capacity(op_count);
    for _ in 0..op_count {
        let entity_key = read_str(bytes, &mut cursor)?;
        let domain = domain_from_tag(read_u8(bytes, &mut cursor)?)?;
        let kind = match read_u8(bytes, &mut cursor)? {
            0 => SemanticChangeKind::Added,
            1 => SemanticChangeKind::Modified,
            2 => SemanticChangeKind::Removed,
            other => {
                return Err(SnapshotDiffError::SerializationFailed(format!(
                    "unknown change kind {other}"
                )));
            }
        };
        let expected_before_hash = match read_u8(bytes, &mut cursor)? {
            0 => None,
            1 => Some(read_hash(bytes, &mut cursor)?),
            other => {
                return Err(SnapshotDiffError::SerializationFailed(format!(
                    "invalid option tag {other}"
                )));
            }
        };
        let payload_after = match read_u8(bytes, &mut cursor)? {
            0 => None,
            1 => {
                let len = read_u32(bytes, &mut cursor)? as usize;
                Some(read_bytes(bytes, &mut cursor, len)?.to_vec())
            }
            other => {
                return Err(SnapshotDiffError::SerializationFailed(format!(
                    "invalid option tag {other}"
                )));
            }
        };
        ops.push(DeterministicPatchOp {
            entity_key,
            domain,
            kind,
            expected_before_hash,
            payload_after,
        });
    }
    let bundle_sha256 = read_hash(bytes, &mut cursor)?;
    if cursor != bytes.len() {
        return Err(SnapshotDiffError::SerializationFailed(
            "trailing bytes in patch bundle".to_string(),
        ));
    }
    let expected = compute_bundle_sha256(&base_root_hash, &target_root_hash, &ops);
    if expected != bundle_sha256 {
        return Err(SnapshotDiffError::BundleChecksumMismatch);
    }
    Ok(SnapshotPatchBundle {
        base_root_hash,
        target_root_hash,
        ops,
        bundle_sha256,
    })
}
