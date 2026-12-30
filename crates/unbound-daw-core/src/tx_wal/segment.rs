use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use super::error::WalError;

pub const WAL_SEGMENT_PREFIX: &str = "wal-";
pub const WAL_SEGMENT_SUFFIX: &str = ".uwal";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalSegmentInfo {
    pub segment_seq: u64,
    pub path: PathBuf,
    pub size_bytes: u64,
}

pub fn segment_file_name(segment_seq: u64) -> String {
    format!("{WAL_SEGMENT_PREFIX}{segment_seq:020}{WAL_SEGMENT_SUFFIX}")
}

pub fn segment_path(wal_dir: &Path, segment_seq: u64) -> PathBuf {
    wal_dir.join(segment_file_name(segment_seq))
}

pub fn parse_segment_seq(file_name: &str) -> Option<u64> {
    let stripped = file_name
        .strip_prefix(WAL_SEGMENT_PREFIX)?
        .strip_suffix(WAL_SEGMENT_SUFFIX)?;
    if stripped.len() != 20 || !stripped.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stripped.parse::<u64>().ok()
}

pub fn discover_segments(wal_dir: &Path) -> Result<Vec<WalSegmentInfo>, WalError> {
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
        let Some(segment_seq) = parse_segment_seq(name_str) else {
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
            segment_seq,
            WalSegmentInfo {
                segment_seq,
                path,
                size_bytes: metadata.len(),
            },
        );
    }

    Ok(ordered.into_values().collect())
}

pub fn total_segment_bytes(wal_dir: &Path) -> Result<u64, WalError> {
    let segments = discover_segments(wal_dir)?;
    Ok(segments
        .iter()
        .fold(0_u64, |acc, seg| acc.saturating_add(seg.size_bytes)))
}

pub fn truncate_segment(path: &Path, valid_len: u64) -> Result<(), WalError> {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|source| WalError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.set_len(valid_len).map_err(|source| WalError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    file.sync_all().map_err(|source| WalError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

pub fn remove_segment(path: &Path) -> Result<(), WalError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(WalError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}
