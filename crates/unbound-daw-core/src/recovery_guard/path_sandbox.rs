use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use super::RecoveryGuardError;

const INITIAL_READ_CAP_BYTES: usize = 64 * 1024;

pub fn validate_no_nul_bytes(path: &Path) -> Result<(), RecoveryGuardError> {
    let raw = path.to_string_lossy();
    if raw.contains('\0') {
        return Err(RecoveryGuardError::NullByteInPath {
            raw: raw.into_owned(),
        });
    }
    Ok(())
}

pub fn validate_frame_file_name(file_name: &str) -> Result<(), RecoveryGuardError> {
    if file_name.contains('\0') {
        return Err(RecoveryGuardError::NullByteInPath {
            raw: file_name.to_owned(),
        });
    }
    if file_name.is_empty() {
        return Err(RecoveryGuardError::InvalidFrameFileName {
            file_name: file_name.to_owned(),
        });
    }
    if file_name.starts_with('/')
        || file_name.starts_with('\\')
        || Path::new(file_name).is_absolute()
        || has_windows_drive_prefix(file_name)
    {
        return Err(RecoveryGuardError::AbsolutePathRejected {
            raw: file_name.to_owned(),
        });
    }
    if file_name.contains("..") {
        return Err(RecoveryGuardError::PathTraversal {
            raw: file_name.to_owned(),
        });
    }
    if file_name.contains('/') || file_name.contains('\\') {
        return Err(RecoveryGuardError::PathTraversal {
            raw: file_name.to_owned(),
        });
    }
    let mut components = Path::new(file_name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => {}
        (Some(Component::ParentDir), _) => {
            return Err(RecoveryGuardError::PathTraversal {
                raw: file_name.to_owned(),
            });
        }
        (Some(Component::RootDir | Component::Prefix(_)), _) => {
            return Err(RecoveryGuardError::AbsolutePathRejected {
                raw: file_name.to_owned(),
            });
        }
        _ => {
            return Err(RecoveryGuardError::InvalidFrameFileName {
                file_name: file_name.to_owned(),
            });
        }
    }

    let Some(stem) = file_name.strip_suffix(".udsnap") else {
        return Err(RecoveryGuardError::InvalidFrameFileName {
            file_name: file_name.to_owned(),
        });
    };
    let seq_str = stem
        .strip_prefix("base_")
        .or_else(|| stem.strip_prefix("delta_"));
    let Some(seq_str) = seq_str else {
        return Err(RecoveryGuardError::InvalidFrameFileName {
            file_name: file_name.to_owned(),
        });
    };
    if seq_str.is_empty()
        || seq_str.len() > 20
        || !seq_str.bytes().all(|b| b.is_ascii_digit())
        || seq_str.parse::<u64>().is_err()
    {
        return Err(RecoveryGuardError::InvalidFrameFileName {
            file_name: file_name.to_owned(),
        });
    }

    Ok(())
}

fn has_windows_drive_prefix(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn normalize_relative_components(relative_path: &str) -> Result<Vec<String>, RecoveryGuardError> {
    if relative_path.contains('\0') {
        return Err(RecoveryGuardError::NullByteInPath {
            raw: relative_path.to_owned(),
        });
    }
    if relative_path.is_empty() {
        return Err(RecoveryGuardError::PathTraversal {
            raw: relative_path.to_owned(),
        });
    }
    if relative_path.starts_with('/')
        || relative_path.starts_with('\\')
        || Path::new(relative_path).is_absolute()
        || has_windows_drive_prefix(relative_path)
    {
        return Err(RecoveryGuardError::AbsolutePathRejected {
            raw: relative_path.to_owned(),
        });
    }

    let normalized_slashes = relative_path.replace('\\', "/");
    let mut segments = Vec::new();
    for segment in normalized_slashes.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(RecoveryGuardError::PathTraversal {
                raw: relative_path.to_owned(),
            });
        }
        segments.push(segment.to_owned());
    }

    if segments.is_empty() {
        return Err(RecoveryGuardError::PathTraversal {
            raw: relative_path.to_owned(),
        });
    }

    for component in Path::new(relative_path).components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir => {
                return Err(RecoveryGuardError::PathTraversal {
                    raw: relative_path.to_owned(),
                });
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(RecoveryGuardError::AbsolutePathRejected {
                    raw: relative_path.to_owned(),
                });
            }
        }
    }

    Ok(segments)
}

pub fn resolve_sandboxed_path(
    sandbox_root: &Path,
    relative_path: &str,
) -> Result<PathBuf, RecoveryGuardError> {
    validate_no_nul_bytes(sandbox_root)?;
    let segments = normalize_relative_components(relative_path)?;
    let canonical_root =
        fs::canonicalize(sandbox_root).map_err(|source| RecoveryGuardError::Io {
            path: sandbox_root.to_path_buf(),
            source,
        })?;

    let mut current = canonical_root.clone();
    for segment in &segments {
        current.push(segment);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    let resolved_target = fs::canonicalize(&current).map_err(|_| {
                        RecoveryGuardError::SymlinkEscape {
                            path: current.clone(),
                        }
                    })?;
                    if !resolved_target.starts_with(&canonical_root) {
                        return Err(RecoveryGuardError::SymlinkEscape {
                            path: current.clone(),
                        });
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(RecoveryGuardError::Io {
                    path: current,
                    source,
                });
            }
        }
    }

    if current.exists() {
        let canonical_target =
            fs::canonicalize(&current).map_err(|source| RecoveryGuardError::Io {
                path: current.clone(),
                source,
            })?;
        if !canonical_target.starts_with(&canonical_root) {
            return Err(RecoveryGuardError::SymlinkEscape { path: current });
        }
        return Ok(canonical_target);
    }

    if !current.starts_with(&canonical_root) {
        return Err(RecoveryGuardError::PathTraversal {
            raw: relative_path.to_owned(),
        });
    }

    Ok(current)
}

pub fn read_regular_file_bounded(
    path: &Path,
    max_bytes: usize,
) -> Result<Vec<u8>, RecoveryGuardError> {
    validate_no_nul_bytes(path)?;
    let symlink_meta = fs::symlink_metadata(path).map_err(|source| RecoveryGuardError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if symlink_meta.file_type().is_symlink() {
        let parent_dir = path
            .parent()
            .ok_or_else(|| RecoveryGuardError::SymlinkEscape {
                path: path.to_path_buf(),
            })?;
        let canonical_parent =
            fs::canonicalize(parent_dir).map_err(|source| RecoveryGuardError::Io {
                path: parent_dir.to_path_buf(),
                source,
            })?;
        let canonical_target =
            fs::canonicalize(path).map_err(|_| RecoveryGuardError::SymlinkEscape {
                path: path.to_path_buf(),
            })?;
        if !canonical_target.starts_with(&canonical_parent) {
            return Err(RecoveryGuardError::SymlinkEscape {
                path: path.to_path_buf(),
            });
        }
    }

    let file = File::open(path).map_err(|source| RecoveryGuardError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let meta = file.metadata().map_err(|source| RecoveryGuardError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if !meta.is_file() {
        return Err(RecoveryGuardError::NonRegularFile {
            path: path.to_path_buf(),
        });
    }

    let initial_cap = usize::try_from(meta.len())
        .unwrap_or(INITIAL_READ_CAP_BYTES)
        .min(max_bytes)
        .min(INITIAL_READ_CAP_BYTES);
    let mut buf = Vec::with_capacity(initial_cap);
    let limit = (max_bytes as u64).saturating_add(1);
    file.take(limit)
        .read_to_end(&mut buf)
        .map_err(|source| RecoveryGuardError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if buf.len() > max_bytes {
        return Err(RecoveryGuardError::FileSizeLimitExceeded {
            path: path.to_path_buf(),
            max_bytes,
        });
    }
    Ok(buf)
}

pub fn read_sandboxed_file_bounded(
    sandbox_root: &Path,
    relative_path: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, RecoveryGuardError> {
    let resolved = resolve_sandboxed_path(sandbox_root, relative_path)?;
    read_regular_file_bounded(&resolved, max_bytes)
}

pub fn read_sandboxed_frame_file(
    sandbox_root: &Path,
    file_name: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, RecoveryGuardError> {
    validate_frame_file_name(file_name)?;
    read_sandboxed_file_bounded(sandbox_root, file_name, max_bytes)
}

pub fn remove_sandboxed_frame_file(
    sandbox_root: &Path,
    file_name: &str,
) -> Result<(), RecoveryGuardError> {
    validate_frame_file_name(file_name)?;
    let resolved = resolve_sandboxed_path(sandbox_root, file_name)?;
    match fs::symlink_metadata(&resolved) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(RecoveryGuardError::SymlinkEscape { path: resolved });
            }
            if !meta.is_file() {
                return Err(RecoveryGuardError::NonRegularFile { path: resolved });
            }
            fs::remove_file(&resolved).map_err(|source| RecoveryGuardError::Io {
                path: resolved,
                source,
            })
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(RecoveryGuardError::Io {
            path: resolved,
            source,
        }),
    }
}
