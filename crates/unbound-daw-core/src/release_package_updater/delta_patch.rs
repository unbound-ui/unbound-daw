use serde::{Deserialize, Serialize};

use crate::release_package_updater::error::UpdaterError;
use crate::release_package_updater::manifest::{
    ReleaseBundleManifest, validate_manifest_structure,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeltaPatchOp {
    pub relative_path: String,
    pub base_sha256_hex: String,
    pub target_sha256_hex: String,
    pub patch_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeltaPatchPlan {
    pub from_version: String,
    pub to_version: String,
    pub ops: Vec<DeltaPatchOp>,
    pub total_download_bytes: u64,
    pub full_package_bytes: u64,
}

impl DeltaPatchPlan {
    pub fn saving_percent(&self) -> u8 {
        if self.full_package_bytes == 0 || self.total_download_bytes >= self.full_package_bytes {
            return 0;
        }
        let saved = self
            .full_package_bytes
            .saturating_sub(self.total_download_bytes);
        let pct = saved.saturating_mul(100) / self.full_package_bytes;
        pct.min(100) as u8
    }
}

pub fn build_delta_patch_plan(
    current: &ReleaseBundleManifest,
    target: &ReleaseBundleManifest,
) -> Result<DeltaPatchPlan, UpdaterError> {
    validate_manifest_structure(current)?;
    validate_manifest_structure(target)?;

    if current.target != target.target {
        return Err(UpdaterError::PlatformMismatch {
            current: current.target.as_str().to_owned(),
            target: target.target.as_str().to_owned(),
        });
    }

    let mut ops = Vec::new();
    let mut total_download_bytes = 0_u64;
    let mut full_package_bytes = 0_u64;

    for (path, target_entry) in &target.files {
        full_package_bytes = full_package_bytes.saturating_add(target_entry.size_bytes);

        match current.files.get(path) {
            Some(base_entry)
                if base_entry
                    .sha256_hex
                    .eq_ignore_ascii_case(&target_entry.sha256_hex)
                    && base_entry.size_bytes == target_entry.size_bytes => {}
            Some(base_entry) => {
                let patch_bytes =
                    estimate_delta_bytes(base_entry.size_bytes, target_entry.size_bytes);
                total_download_bytes = total_download_bytes.saturating_add(patch_bytes);
                ops.push(DeltaPatchOp {
                    relative_path: path.clone(),
                    base_sha256_hex: base_entry.sha256_hex.clone(),
                    target_sha256_hex: target_entry.sha256_hex.clone(),
                    patch_bytes,
                });
            }
            None => {
                let patch_bytes = target_entry.size_bytes;
                total_download_bytes = total_download_bytes.saturating_add(patch_bytes);
                ops.push(DeltaPatchOp {
                    relative_path: path.clone(),
                    base_sha256_hex: String::new(),
                    target_sha256_hex: target_entry.sha256_hex.clone(),
                    patch_bytes,
                });
            }
        }
    }

    Ok(DeltaPatchPlan {
        from_version: current.version.clone(),
        to_version: target.version.clone(),
        ops,
        total_download_bytes,
        full_package_bytes,
    })
}

fn estimate_delta_bytes(base_size: u64, target_size: u64) -> u64 {
    if target_size == 0 {
        return 0;
    }
    let size_diff = base_size.abs_diff(target_size);
    let baseline = (target_size / 8).max(1);
    size_diff.saturating_add(baseline).min(target_size)
}
