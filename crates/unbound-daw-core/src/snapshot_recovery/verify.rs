use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::patch::NodeRegistry;
use crate::persistence::{LoadOutcome, SCHEMA_VERSION_V1, decode_json};

use super::codec::{SnapshotFrameHeader, decompress_bytes};
use super::journal::SnapshotManifest;
use super::{
    FRAME_MAGIC, SHA256_HEX_LEN, SNAPSHOT_FORMAT_VERSION_V1, SnapshotFrameKind,
    SnapshotRecoveryError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub header: SnapshotFrameHeader,
    pub frame_sha256: String,
    pub uncompressed_payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthyCheckpoint {
    pub seq: u64,
    pub base_seq: u64,
    pub kind: SnapshotFrameKind,
    pub file_name: String,
    pub frame_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameVerificationIssue {
    pub seq: u64,
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainScanReport {
    pub healthy_checkpoints: Vec<HealthyCheckpoint>,
    pub corrupt_issues: Vec<FrameVerificationIssue>,
    pub first_corrupt_seq: Option<u64>,
    pub latest_healthy_seq: Option<u64>,
}

pub fn verify_frame_bytes(
    bytes: &[u8],
    expected_seq: Option<u64>,
    expected_parent_sha256: Option<&str>,
    last_healthy_seq: Option<u64>,
) -> Result<DecodedFrame, SnapshotRecoveryError> {
    let prefix_len = 8 + 4 + 8;
    let min_len = prefix_len + SHA256_HEX_LEN;
    if bytes.len() < min_len {
        return Err(SnapshotRecoveryError::TruncatedPayload {
            expected_min: min_len,
            actual: bytes.len(),
        });
    }
    if &bytes[..8] != FRAME_MAGIC {
        return Err(SnapshotRecoveryError::MagicMismatch);
    }

    let header_len = u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| {
        SnapshotRecoveryError::TruncatedPayload {
            expected_min: min_len,
            actual: bytes.len(),
        }
    })?) as usize;
    let compressed_len = u64::from_le_bytes(bytes[12..20].try_into().map_err(|_| {
        SnapshotRecoveryError::TruncatedPayload {
            expected_min: min_len,
            actual: bytes.len(),
        }
    })?) as usize;

    let Some(header_end) = prefix_len.checked_add(header_len) else {
        return Err(SnapshotRecoveryError::TruncatedPayload {
            expected_min: usize::MAX,
            actual: bytes.len(),
        });
    };
    let Some(payload_end) = header_end.checked_add(compressed_len) else {
        return Err(SnapshotRecoveryError::TruncatedPayload {
            expected_min: usize::MAX,
            actual: bytes.len(),
        });
    };
    let Some(total_expected) = payload_end.checked_add(SHA256_HEX_LEN) else {
        return Err(SnapshotRecoveryError::TruncatedPayload {
            expected_min: usize::MAX,
            actual: bytes.len(),
        });
    };
    if bytes.len() != total_expected {
        return Err(SnapshotRecoveryError::TruncatedPayload {
            expected_min: total_expected,
            actual: bytes.len(),
        });
    }

    let trailer_hex = std::str::from_utf8(&bytes[payload_end..total_expected])
        .map_err(|e| SnapshotRecoveryError::CorruptCompression {
            reason: format!("trailer not valid utf8: {e}"),
        })?
        .to_owned();
    let actual_frame_sha256 = sha256_hex(&bytes[..payload_end]);

    let header: SnapshotFrameHeader = serde_json::from_slice(&bytes[prefix_len..header_end])?;
    if header.format_version != SNAPSHOT_FORMAT_VERSION_V1 {
        return Err(SnapshotRecoveryError::UnsupportedVersion {
            found: Some(header.format_version),
            supported: SNAPSHOT_FORMAT_VERSION_V1,
        });
    }
    if header.schema_version != SCHEMA_VERSION_V1 {
        return Err(SnapshotRecoveryError::UnsupportedVersion {
            found: Some(header.schema_version),
            supported: SCHEMA_VERSION_V1,
        });
    }

    if actual_frame_sha256 != trailer_hex {
        return Err(SnapshotRecoveryError::ChecksumMismatch {
            frame_seq: header.seq,
            expected: trailer_hex,
            actual: actual_frame_sha256,
            last_healthy_seq,
        });
    }

    if let Some(exp_seq) = expected_seq
        && header.seq != exp_seq
    {
        return Err(SnapshotRecoveryError::SequenceGap {
            expected: exp_seq,
            found: header.seq,
            last_healthy_seq,
        });
    }

    if header.kind == SnapshotFrameKind::Delta {
        let actual_parent = header.parent_sha256.as_deref();
        if actual_parent != expected_parent_sha256 {
            return Err(SnapshotRecoveryError::HashChainBroken {
                frame_seq: header.seq,
                expected_parent: expected_parent_sha256.map(str::to_owned),
                actual_parent: header.parent_sha256.clone(),
                last_healthy_seq,
            });
        }
    }

    let compressed = &bytes[header_end..payload_end];
    let actual_payload_sha256 = sha256_hex(compressed);
    if actual_payload_sha256 != header.payload_sha256 {
        return Err(SnapshotRecoveryError::ChecksumMismatch {
            frame_seq: header.seq,
            expected: header.payload_sha256,
            actual: actual_payload_sha256,
            last_healthy_seq,
        });
    }

    let uncompressed_payload = decompress_bytes(compressed)?;
    if uncompressed_payload.len() as u64 != header.uncompressed_len {
        return Err(SnapshotRecoveryError::CorruptCompression {
            reason: format!(
                "uncompressed len mismatch: header {}, actual {}",
                header.uncompressed_len,
                uncompressed_payload.len()
            ),
        });
    }
    let actual_uncompressed_sha = sha256_hex(&uncompressed_payload);
    if actual_uncompressed_sha != header.uncompressed_sha256 {
        return Err(SnapshotRecoveryError::ChecksumMismatch {
            frame_seq: header.seq,
            expected: header.uncompressed_sha256,
            actual: actual_uncompressed_sha,
            last_healthy_seq,
        });
    }

    Ok(DecodedFrame {
        header,
        frame_sha256: actual_frame_sha256,
        uncompressed_payload,
    })
}

pub fn verify_project_envelope_json(
    raw: &[u8],
    registry: &dyn NodeRegistry,
) -> Result<LoadOutcome, SnapshotRecoveryError> {
    let text = String::from_utf8(raw.to_vec())?;
    Ok(decode_json(&text, registry)?)
}

pub fn diagnose_checkpoint_chain(dir: &Path, manifest: &SnapshotManifest) -> ChainScanReport {
    let mut entries = manifest.entries.clone();
    entries.sort_by_key(|e| e.seq);

    let mut healthy_checkpoints = Vec::new();
    let mut corrupt_issues = Vec::new();
    let mut first_corrupt_seq = None;
    let mut latest_healthy_seq = None;
    let mut prev_sha_by_seq: std::collections::BTreeMap<u64, String> =
        std::collections::BTreeMap::new();
    let mut chain_broken_for_base: std::collections::BTreeSet<u64> =
        std::collections::BTreeSet::new();

    for entry in entries {
        if chain_broken_for_base.contains(&entry.base_seq) {
            let reason = format!(
                "ancestor frame in base chain {} is unhealthy",
                entry.base_seq
            );
            if first_corrupt_seq.is_none() {
                first_corrupt_seq = Some(entry.seq);
            }
            corrupt_issues.push(FrameVerificationIssue {
                seq: entry.seq,
                file_name: entry.file_name,
                reason,
            });
            continue;
        }

        let path = dir.join(&entry.file_name);
        let raw = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                if first_corrupt_seq.is_none() {
                    first_corrupt_seq = Some(entry.seq);
                }
                chain_broken_for_base.insert(entry.base_seq);
                corrupt_issues.push(FrameVerificationIssue {
                    seq: entry.seq,
                    file_name: entry.file_name,
                    reason: format!("failed to read frame file: {err}"),
                });
                continue;
            }
        };

        let expected_parent = match entry.kind {
            SnapshotFrameKind::Base => None,
            SnapshotFrameKind::Delta => {
                if let Some(prev_seq) = entry.seq.checked_sub(1) {
                    prev_sha_by_seq.get(&prev_seq).map(String::as_str)
                } else {
                    None
                }
            }
        };

        match verify_frame_bytes(&raw, Some(entry.seq), expected_parent, latest_healthy_seq) {
            Ok(decoded) => {
                if decoded.frame_sha256 != entry.frame_sha256 {
                    if first_corrupt_seq.is_none() {
                        first_corrupt_seq = Some(entry.seq);
                    }
                    chain_broken_for_base.insert(entry.base_seq);
                    corrupt_issues.push(FrameVerificationIssue {
                        seq: entry.seq,
                        file_name: entry.file_name,
                        reason: format!(
                            "manifest hash mismatch: expected {}, got {}",
                            entry.frame_sha256, decoded.frame_sha256
                        ),
                    });
                    continue;
                }
                prev_sha_by_seq.insert(entry.seq, decoded.frame_sha256.clone());
                latest_healthy_seq = Some(entry.seq);
                healthy_checkpoints.push(HealthyCheckpoint {
                    seq: entry.seq,
                    base_seq: decoded.header.base_seq,
                    kind: decoded.header.kind,
                    file_name: entry.file_name,
                    frame_sha256: decoded.frame_sha256,
                });
            }
            Err(err) => {
                if first_corrupt_seq.is_none() {
                    first_corrupt_seq = Some(entry.seq);
                }
                chain_broken_for_base.insert(entry.base_seq);
                corrupt_issues.push(FrameVerificationIssue {
                    seq: entry.seq,
                    file_name: entry.file_name,
                    reason: err.to_string(),
                });
            }
        }
    }

    ChainScanReport {
        healthy_checkpoints,
        corrupt_issues,
        first_corrupt_seq,
        latest_healthy_seq,
    }
}
