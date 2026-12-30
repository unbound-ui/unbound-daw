use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::persistence::{ProjectEnvelope, encode_envelope_json, load_file, write_bytes_atomic};

use super::error::WalError;
use super::record::crc32c;
use super::segment::{discover_segments, remove_segment, total_segment_bytes};

pub const CHECKPOINT_FILE_PREFIX: &str = "checkpoint-";
pub const CHECKPOINT_FILE_SUFFIX: &str = ".udaw.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointSnapshotInfo {
    pub checkpoint_seq: u64,
    pub file_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointCompactionReport {
    pub checkpoint_seq: u64,
    pub last_included_lsn: u64,
    pub reclaimed_segments: usize,
    pub reclaimed_bytes: u64,
    pub reclaimed_checkpoints: usize,
    pub remaining_wal_bytes: u64,
}

pub fn checkpoint_file_name(checkpoint_seq: u64) -> String {
    format!("{CHECKPOINT_FILE_PREFIX}{checkpoint_seq:020}{CHECKPOINT_FILE_SUFFIX}")
}

pub fn parse_checkpoint_seq(file_name: &str) -> Option<u64> {
    let stripped = file_name
        .strip_prefix(CHECKPOINT_FILE_PREFIX)?
        .strip_suffix(CHECKPOINT_FILE_SUFFIX)?;
    if stripped.len() != 20 || !stripped.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stripped.parse::<u64>().ok()
}

pub fn write_checkpoint_snapshot(
    wal_dir: &Path,
    checkpoint_seq: u64,
    project: &Project,
) -> Result<(String, u32, u64), WalError> {
    let file_name = checkpoint_file_name(checkpoint_seq);
    let path = wal_dir.join(&file_name);
    let envelope = ProjectEnvelope::v1(project.clone());
    let json =
        encode_envelope_json(&envelope).map_err(|source| WalError::CheckpointPersistFailed {
            path: path.clone(),
            source,
        })?;
    let bytes = json.as_bytes();
    let checksum = crc32c(bytes);
    write_bytes_atomic(&path, bytes).map_err(|source| WalError::Io {
        path: path.clone(),
        source,
    })?;
    Ok((file_name, checksum, bytes.len() as u64))
}

pub fn load_checkpoint_snapshot(
    wal_dir: &Path,
    file_name: &str,
    expected_crc32c: u32,
    registry: &dyn NodeRegistry,
) -> Result<Project, WalError> {
    let path = wal_dir.join(file_name);
    let bytes = fs::read(&path).map_err(|source| WalError::Io {
        path: path.clone(),
        source,
    })?;
    let actual_crc = crc32c(&bytes);
    if actual_crc != expected_crc32c {
        return Err(WalError::FrameChecksumMismatch {
            lsn: 0,
            expected: expected_crc32c,
            actual: actual_crc,
        });
    }
    let outcome = load_file(&path, registry)
        .map_err(|source| WalError::CheckpointPersistFailed { path, source })?;
    Ok(outcome.project)
}

pub fn discover_checkpoints(wal_dir: &Path) -> Result<Vec<CheckpointSnapshotInfo>, WalError> {
    let entries = match fs::read_dir(wal_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(WalError::Io {
                path: wal_dir.to_path_buf(),
                source,
            });
        }
    };

    let mut ordered = BTreeMap::new();
    for entry in entries {
        let entry = entry.map_err(|source| WalError::Io {
            path: wal_dir.to_path_buf(),
            source,
        })?;
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Some(checkpoint_seq) = parse_checkpoint_seq(name_str) else {
            continue;
        };
        let path = entry.path();
        let metadata = entry.metadata().map_err(|source| WalError::Io {
            path: path.clone(),
            source,
        })?;
        if !metadata.is_file() {
            continue;
        }
        ordered.insert(
            checkpoint_seq,
            CheckpointSnapshotInfo {
                checkpoint_seq,
                file_name: name_str.to_owned(),
                path,
                size_bytes: metadata.len(),
            },
        );
    }

    Ok(ordered.into_values().collect())
}

pub fn reclaim_obsolete_files(
    wal_dir: &Path,
    active_segment_seq: u64,
    active_checkpoint_seq: u64,
) -> Result<(usize, u64, usize, u64), WalError> {
    let segments = discover_segments(wal_dir)?;
    let mut reclaimed_segments = 0_usize;
    let mut reclaimed_bytes = 0_u64;

    for segment in segments {
        if segment.segment_seq < active_segment_seq {
            remove_segment(&segment.path)?;
            reclaimed_segments = reclaimed_segments.saturating_add(1);
            reclaimed_bytes = reclaimed_bytes.saturating_add(segment.size_bytes);
        }
    }

    let checkpoints = discover_checkpoints(wal_dir)?;
    let mut reclaimed_checkpoints = 0_usize;
    for checkpoint in checkpoints {
        if checkpoint.checkpoint_seq < active_checkpoint_seq {
            remove_segment(&checkpoint.path)?;
            reclaimed_checkpoints = reclaimed_checkpoints.saturating_add(1);
            reclaimed_bytes = reclaimed_bytes.saturating_add(checkpoint.size_bytes);
        }
    }

    let remaining_wal_bytes = total_segment_bytes(wal_dir)?;
    Ok((
        reclaimed_segments,
        reclaimed_bytes,
        reclaimed_checkpoints,
        remaining_wal_bytes,
    ))
}
