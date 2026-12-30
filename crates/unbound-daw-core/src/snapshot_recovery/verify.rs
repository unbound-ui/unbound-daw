use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::patch::NodeRegistry;
use crate::persistence::{LoadOutcome, SCHEMA_VERSION_V1, decode_json};
use crate::recovery_guard::{
    DEFAULT_MAX_COMPRESSED_FRAME_BYTES, DEFAULT_MAX_JSON_DEPTH, RecoveryGuardError,
    RecoveryGuardPolicy, check_frame_section_limits, check_json_bytes_depth,
    read_sandboxed_frame_file, validate_frame_file_name,
};

use super::codec::{SnapshotFrameHeader, decompress_bytes};
use super::journal::{ManifestEntry, SnapshotManifest, read_manifest_file};
use super::{
    FRAME_MAGIC, MANIFEST_FILE_NAME, SHA256_HEX_LEN, SNAPSHOT_FORMAT_VERSION_V1, SnapshotFrameKind,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestRebuildReport {
    pub manifest: SnapshotManifest,
    pub scanned_files: usize,
    pub recovered_entries: usize,
    pub skipped_corrupt_files: Vec<FrameVerificationIssue>,
    pub rebuilt_from_disk: bool,
    pub original_manifest_error: Option<String>,
}

pub fn parse_frame_file_name(file_name: &str) -> Option<(SnapshotFrameKind, u64)> {
    validate_frame_file_name(file_name).ok()?;
    let stem = file_name.strip_suffix(".udsnap")?;
    if let Some(seq_str) = stem.strip_prefix("base_") {
        let seq = seq_str.parse::<u64>().ok()?;
        return Some((SnapshotFrameKind::Base, seq));
    }
    if let Some(seq_str) = stem.strip_prefix("delta_") {
        let seq = seq_str.parse::<u64>().ok()?;
        return Some((SnapshotFrameKind::Delta, seq));
    }
    None
}

pub fn rebuild_manifest_from_disk(
    dir: &Path,
) -> Result<ManifestRebuildReport, SnapshotRecoveryError> {
    let read_dir = fs::read_dir(dir).map_err(|source| SnapshotRecoveryError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    let mut disk_frames: Vec<(u64, SnapshotFrameKind, String)> = Vec::new();
    for entry in read_dir {
        let entry = entry.map_err(|source| SnapshotRecoveryError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let name = entry.file_name();
        let Some(file_name) = name.to_str() else {
            continue;
        };
        if let Some((kind, seq)) = parse_frame_file_name(file_name) {
            disk_frames.push((seq, kind, file_name.to_owned()));
        }
    }

    disk_frames.sort_by_key(|(seq, kind, _)| {
        let kind_rank = match kind {
            SnapshotFrameKind::Base => 0_u8,
            SnapshotFrameKind::Delta => 1_u8,
        };
        (*seq, kind_rank)
    });

    let scanned_files = disk_frames.len();
    let mut entries = Vec::new();
    let mut skipped_corrupt_files = Vec::new();
    let mut prev_sha_by_seq: BTreeMap<u64, String> = BTreeMap::new();
    let mut base_by_seq: BTreeMap<u64, u64> = BTreeMap::new();
    let mut healthy_bases: BTreeSet<u64> = BTreeSet::new();
    let mut broken_bases: BTreeSet<u64> = BTreeSet::new();
    let mut latest_healthy_seq = None;
    let mut latest_healthy_base_seq = None;
    let mut max_seen_seq = 0_u64;

    for (seq, file_kind, file_name) in disk_frames {
        max_seen_seq = max_seen_seq.max(seq);
        let raw =
            match read_sandboxed_frame_file(dir, &file_name, DEFAULT_MAX_COMPRESSED_FRAME_BYTES) {
                Ok(bytes) => bytes,
                Err(err) => {
                    skipped_corrupt_files.push(FrameVerificationIssue {
                        seq,
                        file_name,
                        reason: format!("failed to read frame file: {err}"),
                    });
                    if file_kind == SnapshotFrameKind::Base {
                        broken_bases.insert(seq);
                    } else if let Some(prev_seq) = seq.checked_sub(1)
                        && let Some(&prev_base) = base_by_seq.get(&prev_seq)
                    {
                        broken_bases.insert(prev_base);
                    }
                    continue;
                }
            };

        let expected_parent = match file_kind {
            SnapshotFrameKind::Base => None,
            SnapshotFrameKind::Delta => seq
                .checked_sub(1)
                .and_then(|prev_seq| prev_sha_by_seq.get(&prev_seq))
                .map(String::as_str),
        };

        match verify_frame_bytes(&raw, Some(seq), expected_parent, latest_healthy_seq) {
            Ok(decoded) => {
                if decoded.header.kind != file_kind {
                    skipped_corrupt_files.push(FrameVerificationIssue {
                        seq,
                        file_name,
                        reason: format!(
                            "frame kind mismatch: filename implies {file_kind:?}, header has {:?}",
                            decoded.header.kind
                        ),
                    });
                    continue;
                }
                let base_seq = decoded.header.base_seq;
                if file_kind == SnapshotFrameKind::Base {
                    if base_seq != seq {
                        skipped_corrupt_files.push(FrameVerificationIssue {
                            seq,
                            file_name,
                            reason: format!(
                                "base frame base_seq {} does not match seq {}",
                                base_seq, seq
                            ),
                        });
                        broken_bases.insert(base_seq);
                        continue;
                    }
                    healthy_bases.insert(seq);
                    latest_healthy_base_seq = Some(seq);
                } else if !healthy_bases.contains(&base_seq) || broken_bases.contains(&base_seq) {
                    skipped_corrupt_files.push(FrameVerificationIssue {
                        seq,
                        file_name,
                        reason: format!("ancestor base chain {base_seq} is missing or unhealthy"),
                    });
                    broken_bases.insert(base_seq);
                    continue;
                }

                prev_sha_by_seq.insert(seq, decoded.frame_sha256.clone());
                base_by_seq.insert(seq, base_seq);
                latest_healthy_seq = Some(seq);
                entries.push(ManifestEntry {
                    seq,
                    base_seq,
                    kind: decoded.header.kind,
                    file_name,
                    frame_sha256: decoded.frame_sha256,
                    parent_sha256: decoded.header.parent_sha256,
                    uncompressed_len: decoded.header.uncompressed_len,
                    compressed_len: decoded.header.compressed_len,
                });
            }
            Err(err) => {
                if file_kind == SnapshotFrameKind::Base {
                    broken_bases.insert(seq);
                } else if let Some(prev_seq) = seq.checked_sub(1)
                    && let Some(&prev_base) = base_by_seq.get(&prev_seq)
                {
                    broken_bases.insert(prev_base);
                }
                skipped_corrupt_files.push(FrameVerificationIssue {
                    seq,
                    file_name,
                    reason: err.to_string(),
                });
            }
        }
    }

    let recovered_entries = entries.len();
    let manifest = SnapshotManifest {
        format_version: SNAPSHOT_FORMAT_VERSION_V1,
        schema_version: SCHEMA_VERSION_V1,
        next_seq: max_seen_seq.saturating_add(1).max(1),
        active_base_seq: latest_healthy_base_seq,
        project_key: None,
        clean_shutdown: false,
        last_saved_unix_ms: None,
        entries,
    };

    Ok(ManifestRebuildReport {
        manifest,
        scanned_files,
        recovered_entries,
        skipped_corrupt_files,
        rebuilt_from_disk: true,
        original_manifest_error: None,
    })
}

pub fn load_or_rebuild_manifest(
    dir: &Path,
) -> Result<ManifestRebuildReport, SnapshotRecoveryError> {
    let manifest_path = dir.join(MANIFEST_FILE_NAME);
    match read_manifest_file(&manifest_path) {
        Ok(manifest) => {
            if !manifest.entries.is_empty() {
                let recovered_entries = manifest.entries.len();
                return Ok(ManifestRebuildReport {
                    manifest,
                    scanned_files: recovered_entries,
                    recovered_entries,
                    skipped_corrupt_files: Vec::new(),
                    rebuilt_from_disk: false,
                    original_manifest_error: None,
                });
            }
            let mut rebuilt = rebuild_manifest_from_disk(dir)?;
            if rebuilt.scanned_files == 0 {
                return Ok(ManifestRebuildReport {
                    manifest,
                    scanned_files: 0,
                    recovered_entries: 0,
                    skipped_corrupt_files: Vec::new(),
                    rebuilt_from_disk: false,
                    original_manifest_error: None,
                });
            }
            rebuilt.original_manifest_error =
                Some("manifest had empty entries while frame files exist on disk".to_owned());
            Ok(rebuilt)
        }
        Err(err) => {
            let is_not_found = matches!(
                &err,
                SnapshotRecoveryError::Io { source, .. }
                    | SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::NotFound
            );
            let mut rebuilt = rebuild_manifest_from_disk(dir)?;
            if is_not_found && rebuilt.scanned_files == 0 {
                return Err(err);
            }
            rebuilt.original_manifest_error = Some(err.to_string());
            Ok(rebuilt)
        }
    }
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

    let header_len_u32 = u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| {
        SnapshotRecoveryError::TruncatedPayload {
            expected_min: min_len,
            actual: bytes.len(),
        }
    })?);
    let header_len =
        usize::try_from(header_len_u32).map_err(|_| SnapshotRecoveryError::TruncatedPayload {
            expected_min: usize::MAX,
            actual: bytes.len(),
        })?;
    let compressed_len_u64 = u64::from_le_bytes(bytes[12..20].try_into().map_err(|_| {
        SnapshotRecoveryError::TruncatedPayload {
            expected_min: min_len,
            actual: bytes.len(),
        }
    })?);
    let compressed_len = usize::try_from(compressed_len_u64).map_err(|_| {
        SnapshotRecoveryError::TruncatedPayload {
            expected_min: usize::MAX,
            actual: bytes.len(),
        }
    })?;
    check_frame_section_limits(header_len, compressed_len, RecoveryGuardPolicy::default())?;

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

    check_json_bytes_depth(&bytes[prefix_len..header_end], DEFAULT_MAX_JSON_DEPTH)?;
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
    check_json_bytes_depth(&uncompressed_payload, DEFAULT_MAX_JSON_DEPTH)?;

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
    check_json_bytes_depth(raw, DEFAULT_MAX_JSON_DEPTH)?;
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
    let mut prev_sha_by_seq: BTreeMap<u64, String> = BTreeMap::new();
    let mut chain_broken_for_base: BTreeSet<u64> = BTreeSet::new();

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

        let raw = match read_sandboxed_frame_file(
            dir,
            &entry.file_name,
            DEFAULT_MAX_COMPRESSED_FRAME_BYTES,
        ) {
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
