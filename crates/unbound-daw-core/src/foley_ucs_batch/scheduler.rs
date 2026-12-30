use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::foley_ucs_batch::error::FoleyBatchError;
use crate::foley_ucs_batch::naming::{
    UcsNamingRequest, build_bwf_description, build_ixml_keywords, format_ucs_filename,
    resolve_ucs_entry,
};

pub const MAX_BATCH_EXPORT_VARIATIONS: u16 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatchNormalizeMode {
    None,
    TruePeakTarget,
    IntegratedLufsWithCeiling,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FoleyBatchScheduleConfig {
    pub variation_count: u16,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub normalize_mode: BatchNormalizeMode,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub max_allowed_lufs_spread_lu: f64,
    pub tail_pad_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoleyBatchRenderJob {
    pub variation_index: u16,
    pub derived_seed: u64,
    pub output_filename: String,
    pub ucs_cat_id: String,
    pub bwf_description: String,
    pub ixml_keywords: String,
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub(crate) fn derive_variation_seed(master_seed: u64, variation_index: u16) -> u64 {
    let mixed = master_seed ^ ((variation_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    splitmix64(mixed)
}

pub(crate) fn validate_schedule_config(
    cfg: &FoleyBatchScheduleConfig,
) -> Result<(), FoleyBatchError> {
    if cfg.variation_count == 0 || cfg.variation_count > MAX_BATCH_EXPORT_VARIATIONS {
        return Err(FoleyBatchError::InvalidConfig {
            field: "variation_count",
            reason: format!("must be in 1..={MAX_BATCH_EXPORT_VARIATIONS}"),
        });
    }
    if !(8_000..=384_000).contains(&cfg.sample_rate_hz) {
        return Err(FoleyBatchError::InvalidConfig {
            field: "sample_rate_hz",
            reason: "must be in 8000..=384000".to_string(),
        });
    }
    if !matches!(cfg.bit_depth, 16 | 24 | 32) {
        return Err(FoleyBatchError::InvalidConfig {
            field: "bit_depth",
            reason: "must be 16, 24, or 32".to_string(),
        });
    }
    if !cfg.target_lufs.is_finite() || !(-60.0..=0.0).contains(&cfg.target_lufs) {
        return Err(FoleyBatchError::InvalidConfig {
            field: "target_lufs",
            reason: "must be finite and in -60.0..=0.0".to_string(),
        });
    }
    if !cfg.true_peak_ceiling_dbtp.is_finite()
        || !(-12.0..=0.0).contains(&cfg.true_peak_ceiling_dbtp)
    {
        return Err(FoleyBatchError::InvalidConfig {
            field: "true_peak_ceiling_dbtp",
            reason: "must be finite and in -12.0..=0.0".to_string(),
        });
    }
    if !cfg.max_allowed_lufs_spread_lu.is_finite()
        || !(0.0..=24.0).contains(&cfg.max_allowed_lufs_spread_lu)
    {
        return Err(FoleyBatchError::InvalidConfig {
            field: "max_allowed_lufs_spread_lu",
            reason: "must be finite and in 0.0..=24.0".to_string(),
        });
    }
    if !cfg.tail_pad_ms.is_finite() || !(0.0..=30_000.0).contains(&cfg.tail_pad_ms) {
        return Err(FoleyBatchError::InvalidConfig {
            field: "tail_pad_ms",
            reason: "must be finite and in 0.0..=30000.0".to_string(),
        });
    }
    Ok(())
}

pub fn build_foley_batch_schedule(
    req: &UcsNamingRequest,
    master_seed: u64,
    cfg: &FoleyBatchScheduleConfig,
) -> Result<Vec<FoleyBatchRenderJob>, FoleyBatchError> {
    validate_schedule_config(cfg)?;
    let entry = resolve_ucs_entry(&req.cat_id)?;
    let ixml_keywords = build_ixml_keywords(entry, req);

    let mut seen_filenames = BTreeSet::new();
    let mut jobs = Vec::with_capacity(usize::from(cfg.variation_count));

    for variation_index in 1..=cfg.variation_count {
        let output_filename = format_ucs_filename(req, variation_index)?;
        if !seen_filenames.insert(output_filename.clone()) {
            return Err(FoleyBatchError::DuplicateFilename {
                filename: output_filename,
            });
        }
        let derived_seed = derive_variation_seed(master_seed, variation_index);
        let bwf_description = build_bwf_description(entry, req, variation_index);
        jobs.push(FoleyBatchRenderJob {
            variation_index,
            derived_seed,
            output_filename,
            ucs_cat_id: entry.cat_id.to_string(),
            bwf_description,
            ixml_keywords: ixml_keywords.clone(),
        });
    }

    Ok(jobs)
}
