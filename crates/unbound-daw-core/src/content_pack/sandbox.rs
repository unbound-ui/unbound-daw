use std::fs;
use std::path::{Path, PathBuf};

use crate::content_pack::codec::parse_and_verify_pack;
use crate::content_pack::types::{
    ContentPackError, PackUnpackLimits, TrustedKeyring, VerifiedPackArchive,
};

const ALLOWED_EXTENSIONS: &[&str] = &["json", "svg"];

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn validate_pack_rel_path(
    rel_path: &str,
    limits: &PackUnpackLimits,
) -> Result<(), ContentPackError> {
    if rel_path.is_empty() || rel_path.len() > limits.max_path_len {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "empty or overlength path",
        });
    }
    if rel_path.contains('\0') {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "nul byte forbidden",
        });
    }
    if rel_path.contains('\\') {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "backslash separator forbidden",
        });
    }
    if rel_path.starts_with('/') || rel_path.ends_with('/') {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "absolute or trailing slash forbidden",
        });
    }
    if rel_path.contains(':') {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "drive or stream colon forbidden",
        });
    }

    let segments: Vec<&str> = rel_path.split('/').collect();
    if segments.len() > limits.max_path_depth {
        return Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "path depth exceeded",
        });
    }

    for seg in &segments {
        if seg.is_empty() || *seg == "." || *seg == ".." {
            return Err(ContentPackError::UnsafePath {
                path: rel_path.to_string(),
                reason: "traversal or empty segment forbidden",
            });
        }
        if seg.ends_with(' ') || seg.ends_with('.') {
            return Err(ContentPackError::UnsafePath {
                path: rel_path.to_string(),
                reason: "trailing space or dot forbidden",
            });
        }
        let stem_upper = seg.split('.').next().unwrap_or("").to_ascii_uppercase();
        if WINDOWS_RESERVED_NAMES.contains(&stem_upper.as_str()) {
            return Err(ContentPackError::UnsafePath {
                path: rel_path.to_string(),
                reason: "windows reserved device name forbidden",
            });
        }
    }

    let file_name = segments.last().copied().unwrap_or("");
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| file_name.contains('.') && !e.is_empty())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some(e) if ALLOWED_EXTENSIONS.contains(&e) => Ok(()),
        _ => Err(ContentPackError::UnsafePath {
            path: rel_path.to_string(),
            reason: "extension not in whitelist",
        }),
    }
}

pub fn validate_svg_asset(path: &str, payload: &[u8]) -> Result<(), ContentPackError> {
    let text = std::str::from_utf8(payload).map_err(|_| ContentPackError::UnsafeSvgAsset {
        path: path.to_string(),
        reason: "non-utf8 svg",
    })?;
    let lower = text.to_ascii_lowercase();
    if !lower.contains("<svg") {
        return Err(ContentPackError::UnsafeSvgAsset {
            path: path.to_string(),
            reason: "missing svg root element",
        });
    }
    for forbidden in [
        "<script",
        "javascript:",
        "onload=",
        "onerror=",
        "http:",
        "https:",
        "xlink:href",
        "<foreignobject",
    ] {
        if lower.contains(forbidden) {
            return Err(ContentPackError::UnsafeSvgAsset {
                path: path.to_string(),
                reason: "forbidden active or external svg construct",
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackResult {
    pub verified: VerifiedPackArchive,
    pub written_files: Vec<PathBuf>,
}

pub fn unpack_verified_pack_to_dir(
    archive_bytes: &[u8],
    keyring: &TrustedKeyring,
    limits: &PackUnpackLimits,
    staging_dir: &Path,
    target_dir: &Path,
) -> Result<UnpackResult, ContentPackError> {
    let verified = parse_and_verify_pack(archive_bytes, keyring, limits)?;

    if staging_dir.exists() {
        let meta = fs::symlink_metadata(staging_dir)?;
        if meta.file_type().is_symlink() {
            return Err(ContentPackError::SymlinkForbidden(
                staging_dir.display().to_string(),
            ));
        }
        fs::remove_dir_all(staging_dir)?;
    }
    fs::create_dir_all(staging_dir)?;

    let stage_write = (|| -> Result<Vec<PathBuf>, ContentPackError> {
        let mut staged_paths = Vec::with_capacity(verified.assets.len());
        for (rel_path, payload) in &verified.assets {
            validate_pack_rel_path(rel_path, limits)?;
            let dest = staging_dir.join(rel_path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
                let pmeta = fs::symlink_metadata(parent)?;
                if pmeta.file_type().is_symlink() {
                    return Err(ContentPackError::SymlinkForbidden(
                        parent.display().to_string(),
                    ));
                }
            }
            fs::write(&dest, payload)?;
            staged_paths.push(PathBuf::from(rel_path));
        }
        Ok(staged_paths)
    })();

    let staged_rel_paths = match stage_write {
        Ok(paths) => paths,
        Err(err) => {
            let _ = fs::remove_dir_all(staging_dir);
            return Err(err);
        }
    };

    if target_dir.exists() {
        let meta = fs::symlink_metadata(target_dir)?;
        if meta.file_type().is_symlink() {
            let _ = fs::remove_dir_all(staging_dir);
            return Err(ContentPackError::SymlinkForbidden(
                target_dir.display().to_string(),
            ));
        }
        fs::remove_dir_all(target_dir)?;
    }
    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Err(err) = fs::rename(staging_dir, target_dir) {
        let _ = fs::remove_dir_all(staging_dir);
        return Err(ContentPackError::Io(err));
    }

    let written_files = staged_rel_paths
        .into_iter()
        .map(|rel| target_dir.join(rel))
        .collect();
    Ok(UnpackResult {
        verified,
        written_files,
    })
}
