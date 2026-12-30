use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::persistence::{ProjectEnvelope, SCHEMA_VERSION_V1};
use crate::recovery_guard::{
    DEFAULT_MAX_JSON_DEPTH, Lz77Budget, check_delta_ops_depth, check_json_value_depth,
    validate_lz77_budget_prealloc, validate_lz77_step_budget,
};

use super::{
    COMPRESS_MAGIC, COMPRESS_VERSION_V1, FRAME_MAGIC, SNAPSHOT_FORMAT_VERSION_V1,
    SnapshotFrameKind, SnapshotRecoveryError,
};

const WINDOW_SIZE: usize = 32768;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 130;
const MAX_LITERALS: usize = 128;
const HASH_BITS: usize = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k", content = "v", rename_all = "snake_case")]
pub enum DeltaKey {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DeltaOp {
    Set {
        path: Vec<DeltaKey>,
        value: serde_json::Value,
    },
    Remove {
        path: Vec<DeltaKey>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotFrameHeader {
    pub format_version: u32,
    pub schema_version: u32,
    pub seq: u64,
    pub base_seq: u64,
    pub kind: SnapshotFrameKind,
    pub parent_sha256: Option<String>,
    pub uncompressed_sha256: String,
    pub payload_sha256: String,
    pub uncompressed_len: u64,
    pub compressed_len: u64,
}

pub fn canonicalize_json_value(mut value: serde_json::Value) -> serde_json::Value {
    let mut stack: Vec<&mut serde_json::Value> = vec![&mut value];
    while let Some(current) = stack.pop() {
        match current {
            serde_json::Value::Object(map) => {
                let taken = std::mem::take(map);
                let mut sorted = BTreeMap::new();
                for (k, v) in taken {
                    sorted.insert(k, v);
                }
                let mut out = serde_json::Map::with_capacity(sorted.len());
                for (k, v) in sorted {
                    out.insert(k, v);
                }
                *map = out;
                for v in map.values_mut() {
                    stack.push(v);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items.iter_mut() {
                    stack.push(item);
                }
            }
            _ => {}
        }
    }
    value
}

pub fn encode_canonical_envelope_bytes(
    envelope: &ProjectEnvelope,
) -> Result<Vec<u8>, SnapshotRecoveryError> {
    if envelope.schema_version != SCHEMA_VERSION_V1 {
        return Err(SnapshotRecoveryError::UnsupportedVersion {
            found: Some(envelope.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }
    let raw_value = serde_json::to_value(envelope)?;
    let canonical = canonicalize_json_value(raw_value);
    Ok(serde_json::to_vec(&canonical)?)
}

pub fn compute_json_delta(base: &serde_json::Value, target: &serde_json::Value) -> Vec<DeltaOp> {
    let mut ops = Vec::new();
    let mut path = Vec::new();
    diff_recursive(base, target, &mut path, &mut ops, 0);
    ops
}

fn diff_recursive(
    base: &serde_json::Value,
    target: &serde_json::Value,
    path: &mut Vec<DeltaKey>,
    ops: &mut Vec<DeltaOp>,
    depth: usize,
) {
    if base == target {
        return;
    }
    if depth >= DEFAULT_MAX_JSON_DEPTH {
        ops.push(DeltaOp::Set {
            path: path.clone(),
            value: canonicalize_json_value(target.clone()),
        });
        return;
    }
    match (base, target) {
        (serde_json::Value::Object(bm), serde_json::Value::Object(tm)) => {
            let mut keys = BTreeMap::new();
            for k in bm.keys() {
                keys.insert(k.as_str(), ());
            }
            for k in tm.keys() {
                keys.insert(k.as_str(), ());
            }
            for key in keys.into_keys() {
                path.push(DeltaKey::Key(key.to_owned()));
                match (bm.get(key), tm.get(key)) {
                    (Some(bv), Some(tv)) => diff_recursive(bv, tv, path, ops, depth + 1),
                    (None, Some(tv)) => ops.push(DeltaOp::Set {
                        path: path.clone(),
                        value: canonicalize_json_value(tv.clone()),
                    }),
                    (Some(_), None) => ops.push(DeltaOp::Remove { path: path.clone() }),
                    (None, None) => {}
                }
                path.pop();
            }
        }
        (serde_json::Value::Array(ba), serde_json::Value::Array(ta)) if ba.len() == ta.len() => {
            for (idx, (bv, tv)) in ba.iter().zip(ta.iter()).enumerate() {
                if bv != tv {
                    path.push(DeltaKey::Index(idx));
                    diff_recursive(bv, tv, path, ops, depth + 1);
                    path.pop();
                }
            }
        }
        _ => {
            ops.push(DeltaOp::Set {
                path: path.clone(),
                value: canonicalize_json_value(target.clone()),
            });
        }
    }
}

pub fn apply_json_delta(
    frame_seq: u64,
    base: &mut serde_json::Value,
    ops: &[DeltaOp],
) -> Result<(), SnapshotRecoveryError> {
    check_json_value_depth(base, DEFAULT_MAX_JSON_DEPTH)?;
    check_delta_ops_depth(ops, DEFAULT_MAX_JSON_DEPTH)?;
    for op in ops {
        match op {
            DeltaOp::Set { path, value } => {
                if path.is_empty() {
                    *base = canonicalize_json_value(value.clone());
                    continue;
                }
                apply_set(
                    frame_seq,
                    base,
                    path,
                    canonicalize_json_value(value.clone()),
                )?;
            }
            DeltaOp::Remove { path } => {
                if path.is_empty() {
                    return Err(SnapshotRecoveryError::PatchApplyFailed {
                        frame_seq,
                        path: "$".to_owned(),
                        reason: "cannot remove root value".to_owned(),
                    });
                }
                apply_remove(frame_seq, base, path)?;
            }
        }
    }
    Ok(())
}

fn format_delta_path(path: &[DeltaKey]) -> String {
    let mut out = String::from("$");
    for seg in path {
        match seg {
            DeltaKey::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            DeltaKey::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
        }
    }
    out
}

fn apply_set(
    frame_seq: u64,
    root: &mut serde_json::Value,
    path: &[DeltaKey],
    value: serde_json::Value,
) -> Result<(), SnapshotRecoveryError> {
    let (last, parents) =
        path.split_last()
            .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                frame_seq,
                path: "$".to_owned(),
                reason: "empty path".to_owned(),
            })?;
    let mut cursor = root;
    for seg in parents {
        cursor = match (cursor, seg) {
            (serde_json::Value::Object(map), DeltaKey::Key(k)) => {
                map.get_mut(k)
                    .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                        frame_seq,
                        path: format_delta_path(path),
                        reason: format!("missing object key '{k}'"),
                    })?
            }
            (serde_json::Value::Array(arr), DeltaKey::Index(i)) => {
                arr.get_mut(*i)
                    .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                        frame_seq,
                        path: format_delta_path(path),
                        reason: format!("array index {i} out of bounds"),
                    })?
            }
            _ => {
                return Err(SnapshotRecoveryError::PatchApplyFailed {
                    frame_seq,
                    path: format_delta_path(path),
                    reason: "parent type mismatch".to_owned(),
                });
            }
        };
    }
    match (cursor, last) {
        (serde_json::Value::Object(map), DeltaKey::Key(k)) => {
            map.insert(k.clone(), value);
            Ok(())
        }
        (serde_json::Value::Array(arr), DeltaKey::Index(i)) => {
            if let Some(slot) = arr.get_mut(*i) {
                *slot = value;
                Ok(())
            } else {
                Err(SnapshotRecoveryError::PatchApplyFailed {
                    frame_seq,
                    path: format_delta_path(path),
                    reason: format!("array index {i} out of bounds"),
                })
            }
        }
        _ => Err(SnapshotRecoveryError::PatchApplyFailed {
            frame_seq,
            path: format_delta_path(path),
            reason: "target container type mismatch".to_owned(),
        }),
    }
}

fn apply_remove(
    frame_seq: u64,
    root: &mut serde_json::Value,
    path: &[DeltaKey],
) -> Result<(), SnapshotRecoveryError> {
    let (last, parents) =
        path.split_last()
            .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                frame_seq,
                path: "$".to_owned(),
                reason: "empty path".to_owned(),
            })?;
    let mut cursor = root;
    for seg in parents {
        cursor = match (cursor, seg) {
            (serde_json::Value::Object(map), DeltaKey::Key(k)) => {
                map.get_mut(k)
                    .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                        frame_seq,
                        path: format_delta_path(path),
                        reason: format!("missing object key '{k}'"),
                    })?
            }
            (serde_json::Value::Array(arr), DeltaKey::Index(i)) => {
                arr.get_mut(*i)
                    .ok_or_else(|| SnapshotRecoveryError::PatchApplyFailed {
                        frame_seq,
                        path: format_delta_path(path),
                        reason: format!("array index {i} out of bounds"),
                    })?
            }
            _ => {
                return Err(SnapshotRecoveryError::PatchApplyFailed {
                    frame_seq,
                    path: format_delta_path(path),
                    reason: "parent type mismatch".to_owned(),
                });
            }
        };
    }
    match (cursor, last) {
        (serde_json::Value::Object(map), DeltaKey::Key(k)) => {
            if map.remove(k).is_some() {
                Ok(())
            } else {
                Err(SnapshotRecoveryError::PatchApplyFailed {
                    frame_seq,
                    path: format_delta_path(path),
                    reason: format!("missing key '{k}' on remove"),
                })
            }
        }
        _ => Err(SnapshotRecoveryError::PatchApplyFailed {
            frame_seq,
            path: format_delta_path(path),
            reason: "remove only supports object keys".to_owned(),
        }),
    }
}

#[inline]
fn hash3(input: &[u8], pos: usize) -> usize {
    let v = (input[pos] as u32) | ((input[pos + 1] as u32) << 8) | ((input[pos + 2] as u32) << 16);
    ((v.wrapping_mul(2_654_435_761)) >> (32 - HASH_BITS)) as usize & HASH_MASK
}

pub fn compress_bytes(input: &[u8]) -> Vec<u8> {
    let mut tokens = Vec::with_capacity(input.len() / 2 + 16);
    let mut table = vec![u32::MAX; HASH_SIZE];
    let mut lit_buf = Vec::with_capacity(MAX_LITERALS);
    let mut pos = 0usize;

    while pos < input.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;

        if pos + MIN_MATCH <= input.len() {
            let h = hash3(input, pos);
            let candidate = table[h];
            table[h] = pos as u32;
            if candidate != u32::MAX {
                let cpos = candidate as usize;
                let dist = pos - cpos;
                if dist > 0 && dist <= WINDOW_SIZE {
                    let max_len = (input.len() - pos).min(MAX_MATCH);
                    let mut mlen = 0usize;
                    while mlen < max_len && input[cpos + mlen] == input[pos + mlen] {
                        mlen += 1;
                    }
                    if mlen >= MIN_MATCH {
                        best_len = mlen;
                        best_dist = dist;
                    }
                }
            }
        }

        if best_len >= MIN_MATCH {
            flush_literals(&mut tokens, &mut lit_buf);
            let tag = 0x80u8 | ((best_len - MIN_MATCH) as u8);
            tokens.push(tag);
            let dist_u16 = best_dist as u16;
            tokens.extend_from_slice(&dist_u16.to_le_bytes());
            let end = (pos + best_len).min(input.len().saturating_sub(MIN_MATCH));
            let mut p = pos + 1;
            while p < end {
                let h = hash3(input, p);
                table[h] = p as u32;
                p += 1;
            }
            pos += best_len;
        } else {
            lit_buf.push(input[pos]);
            if lit_buf.len() == MAX_LITERALS {
                flush_literals(&mut tokens, &mut lit_buf);
            }
            pos += 1;
        }
    }

    flush_literals(&mut tokens, &mut lit_buf);

    let mut out = Vec::with_capacity(4 + 1 + 8 + 8 + tokens.len());
    out.extend_from_slice(COMPRESS_MAGIC);
    out.push(COMPRESS_VERSION_V1);
    out.extend_from_slice(&(input.len() as u64).to_le_bytes());
    out.extend_from_slice(&(tokens.len() as u64).to_le_bytes());
    out.extend_from_slice(&tokens);
    out
}

fn flush_literals(tokens: &mut Vec<u8>, lit_buf: &mut Vec<u8>) {
    if lit_buf.is_empty() {
        return;
    }
    let tag = (lit_buf.len() - 1) as u8;
    tokens.push(tag);
    tokens.extend_from_slice(lit_buf);
    lit_buf.clear();
}

pub fn decompress_bytes(compressed: &[u8]) -> Result<Vec<u8>, SnapshotRecoveryError> {
    decompress_bytes_with_budget(compressed, Lz77Budget::default())
}

pub fn decompress_bytes_with_budget(
    compressed: &[u8],
    budget: Lz77Budget,
) -> Result<Vec<u8>, SnapshotRecoveryError> {
    let header_len = 4 + 1 + 8 + 8;
    if compressed.len() < header_len {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: "compressed header truncated".to_owned(),
        });
    }
    if &compressed[..4] != COMPRESS_MAGIC {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: "invalid compression magic".to_owned(),
        });
    }
    if compressed[4] != COMPRESS_VERSION_V1 {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: format!("unsupported compression version {}", compressed[4]),
        });
    }
    let expected_uncompressed_u64 =
        u64::from_le_bytes(compressed[5..13].try_into().map_err(|_| {
            SnapshotRecoveryError::CorruptCompression {
                reason: "invalid uncompressed length bytes".to_owned(),
            }
        })?);
    let payload_len_u64 = u64::from_le_bytes(compressed[13..21].try_into().map_err(|_| {
        SnapshotRecoveryError::CorruptCompression {
            reason: "invalid payload length bytes".to_owned(),
        }
    })?);
    let payload_len = usize::try_from(payload_len_u64).map_err(|_| {
        SnapshotRecoveryError::CorruptCompression {
            reason: "compressed payload length exceeds platform address space".to_owned(),
        }
    })?;
    let Some(end) = header_len.checked_add(payload_len) else {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: "compressed payload length overflow".to_owned(),
        });
    };
    if end != compressed.len() {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: format!(
                "compressed payload length mismatch: expected {end}, got {}",
                compressed.len()
            ),
        });
    }

    let expected_uncompressed =
        validate_lz77_budget_prealloc(expected_uncompressed_u64, compressed.len(), budget)?;

    let tokens = &compressed[header_len..end];
    let mut out = Vec::with_capacity(expected_uncompressed.min(64 * 1024));
    let mut pos = 0usize;

    while pos < tokens.len() {
        let tag = tokens[pos];
        pos += 1;
        if tag < 0x80 {
            let lit_len = (tag as usize) + 1;
            let Some(lit_end) = pos.checked_add(lit_len) else {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "literal length overflow".to_owned(),
                });
            };
            if lit_end > tokens.len() {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "literal run exceeds input".to_owned(),
                });
            }
            let Some(next_len) = out.len().checked_add(lit_len) else {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "decompressed output length overflow".to_owned(),
                });
            };
            validate_lz77_step_budget(next_len, compressed.len(), budget)?;
            if next_len > expected_uncompressed {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "decompressed output exceeds expected length".to_owned(),
                });
            }
            out.extend_from_slice(&tokens[pos..lit_end]);
            pos = lit_end;
        } else {
            if pos + 2 > tokens.len() {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "truncated match distance".to_owned(),
                });
            }
            let match_len = ((tag & 0x7F) as usize) + MIN_MATCH;
            let dist = u16::from_le_bytes([tokens[pos], tokens[pos + 1]]) as usize;
            pos += 2;
            if dist == 0 || dist > out.len() {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: format!("invalid back-reference distance {dist}"),
                });
            }
            let Some(next_len) = out.len().checked_add(match_len) else {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "decompressed match length overflow".to_owned(),
                });
            };
            validate_lz77_step_budget(next_len, compressed.len(), budget)?;
            if next_len > expected_uncompressed {
                return Err(SnapshotRecoveryError::CorruptCompression {
                    reason: "decompressed match exceeds expected length".to_owned(),
                });
            }
            for _ in 0..match_len {
                let src_idx = out.len() - dist;
                let Some(&b) = out.get(src_idx) else {
                    return Err(SnapshotRecoveryError::CorruptCompression {
                        reason: format!("invalid back-reference offset {src_idx}"),
                    });
                };
                out.push(b);
            }
        }
    }

    if out.len() != expected_uncompressed {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: format!(
                "decompressed length mismatch: expected {expected_uncompressed}, got {}",
                out.len()
            ),
        });
    }

    Ok(out)
}

pub fn encode_frame_bytes(
    seq: u64,
    base_seq: u64,
    kind: SnapshotFrameKind,
    parent_sha256: Option<String>,
    uncompressed_payload: &[u8],
) -> Result<(Vec<u8>, SnapshotFrameHeader, String), SnapshotRecoveryError> {
    let uncompressed_sha256 = sha256_hex(uncompressed_payload);
    let compressed_payload = compress_bytes(uncompressed_payload);
    let payload_sha256 = sha256_hex(&compressed_payload);

    let header = SnapshotFrameHeader {
        format_version: SNAPSHOT_FORMAT_VERSION_V1,
        schema_version: SCHEMA_VERSION_V1,
        seq,
        base_seq,
        kind,
        parent_sha256,
        uncompressed_sha256,
        payload_sha256,
        uncompressed_len: uncompressed_payload.len() as u64,
        compressed_len: compressed_payload.len() as u64,
    };
    let header_json = serde_json::to_vec(&header)?;
    let header_len = u32::try_from(header_json.len()).map_err(|_| {
        SnapshotRecoveryError::CorruptCompression {
            reason: "frame header exceeds u32".to_owned(),
        }
    })?;

    let mut frame =
        Vec::with_capacity(8 + 4 + 8 + header_json.len() + compressed_payload.len() + 64);
    frame.extend_from_slice(FRAME_MAGIC);
    frame.extend_from_slice(&header_len.to_le_bytes());
    frame.extend_from_slice(&(compressed_payload.len() as u64).to_le_bytes());
    frame.extend_from_slice(&header_json);
    frame.extend_from_slice(&compressed_payload);
    let frame_sha256 = sha256_hex(&frame);
    frame.extend_from_slice(frame_sha256.as_bytes());

    Ok((frame, header, frame_sha256))
}
