use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bundle::sha256_hex;
use crate::persistence::write_bytes_atomic;

use super::types::{ProjectDoctorError, QUARANTINE_DIR_NAME, QuarantineRecord};

pub fn current_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |dur| u64::try_from(dur.as_millis()).unwrap_or(u64::MAX))
}

pub fn quarantine_corrupt_file(
    project_path: &Path,
    now_unix_ms: u64,
) -> Result<QuarantineRecord, ProjectDoctorError> {
    let raw_bytes = fs::read(project_path).map_err(|source| ProjectDoctorError::Io {
        path: project_path.to_path_buf(),
        source,
    })?;
    let expected_sha256 = sha256_hex(&raw_bytes);

    let parent = match project_path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let quarantine_dir = parent.join(QUARANTINE_DIR_NAME);
    fs::create_dir_all(&quarantine_dir).map_err(|source| ProjectDoctorError::Io {
        path: quarantine_dir.clone(),
        source,
    })?;

    let stem = project_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("project");
    let quarantine_path = build_unique_quarantine_path(&quarantine_dir, stem, now_unix_ms);

    write_bytes_atomic(&quarantine_path, &raw_bytes).map_err(|source| ProjectDoctorError::Io {
        path: quarantine_path.clone(),
        source,
    })?;

    let verified_bytes = fs::read(&quarantine_path).map_err(|source| ProjectDoctorError::Io {
        path: quarantine_path.clone(),
        source,
    })?;
    let actual_sha256 = sha256_hex(&verified_bytes);
    if actual_sha256 != expected_sha256 {
        return Err(ProjectDoctorError::QuarantineHashMismatch {
            path: quarantine_path,
            expected_sha256,
            actual_sha256,
        });
    }

    Ok(QuarantineRecord {
        original_path: project_path.to_path_buf(),
        quarantine_path,
        byte_len: raw_bytes.len() as u64,
        sha256_hex: actual_sha256,
        created_at_unix_ms: now_unix_ms,
    })
}

fn build_unique_quarantine_path(quarantine_dir: &Path, stem: &str, now_unix_ms: u64) -> PathBuf {
    let base = quarantine_dir.join(format!("{stem}.{now_unix_ms}.corrupt.json"));
    if !base.exists() {
        return base;
    }
    let mut seq = 1_u32;
    loop {
        let candidate = quarantine_dir.join(format!("{stem}.{now_unix_ms}.{seq}.corrupt.json"));
        if !candidate.exists() {
            return candidate;
        }
        seq = seq.saturating_add(1);
    }
}
