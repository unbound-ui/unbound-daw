use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::foley_ucs_batch::error::FoleyBatchError;
use crate::foley_ucs_batch::scheduler::{
    BatchNormalizeMode, FoleyBatchRenderJob, FoleyBatchScheduleConfig, validate_schedule_config,
};
use crate::foley_ucs_batch::ucs_catalog::UCS_SPEC_VERSION;

const CEILING_EPSILON_DB: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VariationAcousticMeasurement {
    pub variation_index: u16,
    pub raw_sample_peak_dbfs: f64,
    pub raw_true_peak_dbtp: f64,
    pub raw_integrated_lufs: f64,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsistencyVerdict {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariationNormalizedOutcome {
    pub variation_index: u16,
    pub output_filename: String,
    pub applied_gain_db: f64,
    pub final_true_peak_dbtp: f64,
    pub final_integrated_lufs: f64,
    pub ceiling_clamped: bool,
    pub verdict: ConsistencyVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoleyBatchConsistencyReport {
    pub ucs_spec_version: String,
    pub total_variations: usize,
    pub passed_count: usize,
    pub warned_count: usize,
    pub failed_count: usize,
    pub mean_lufs: f64,
    pub min_lufs: f64,
    pub max_lufs: f64,
    pub lufs_spread_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub overall_verdict: ConsistencyVerdict,
    pub items: Vec<VariationNormalizedOutcome>,
    pub manifest_sha256: String,
}

fn validate_measurement(m: &VariationAcousticMeasurement) -> Result<(), FoleyBatchError> {
    if !m.raw_sample_peak_dbfs.is_finite()
        || !m.raw_true_peak_dbtp.is_finite()
        || !m.raw_integrated_lufs.is_finite()
        || !m.duration_ms.is_finite()
    {
        return Err(FoleyBatchError::InvalidMeasurement {
            variation_index: m.variation_index,
            reason: "all acoustic metrics must be finite".to_string(),
        });
    }
    if m.duration_ms <= 0.0 {
        return Err(FoleyBatchError::InvalidMeasurement {
            variation_index: m.variation_index,
            reason: "duration_ms must be positive".to_string(),
        });
    }
    Ok(())
}

fn compute_manifest_sha256(
    jobs: &[FoleyBatchRenderJob],
    items: &[VariationNormalizedOutcome],
) -> String {
    let mut payload = String::with_capacity(jobs.len() * 128 + 32);
    payload.push_str(UCS_SPEC_VERSION);
    payload.push('\n');
    for (job, item) in jobs.iter().zip(items.iter()) {
        payload.push_str(&format!(
            "{}|{}|{}|{}|{:.6}|{:.6}|{:.6}|{}|{:?}\n",
            job.variation_index,
            job.derived_seed,
            job.output_filename,
            job.ucs_cat_id,
            item.applied_gain_db,
            item.final_true_peak_dbtp,
            item.final_integrated_lufs,
            item.ceiling_clamped,
            item.verdict
        ));
    }
    sha256_hex(payload.as_bytes())
}

pub fn evaluate_batch_loudness_consistency(
    jobs: &[FoleyBatchRenderJob],
    measurements: &[VariationAcousticMeasurement],
    cfg: &FoleyBatchScheduleConfig,
) -> Result<FoleyBatchConsistencyReport, FoleyBatchError> {
    validate_schedule_config(cfg)?;
    if jobs.is_empty() {
        return Err(FoleyBatchError::MeasurementMismatch {
            reason: "jobs list must not be empty".to_string(),
        });
    }
    if jobs.len() != measurements.len() {
        return Err(FoleyBatchError::MeasurementMismatch {
            reason: format!(
                "job count ({}) does not match measurement count ({})",
                jobs.len(),
                measurements.len()
            ),
        });
    }

    let mut by_index = BTreeMap::new();
    for m in measurements {
        validate_measurement(m)?;
        if by_index.insert(m.variation_index, *m).is_some() {
            return Err(FoleyBatchError::MeasurementMismatch {
                reason: format!("duplicate measurement for variation {}", m.variation_index),
            });
        }
    }

    let mut raw_outcomes = Vec::with_capacity(jobs.len());
    let mut lufs_sum = 0.0_f64;
    let mut min_lufs = f64::INFINITY;
    let mut max_lufs = f64::NEG_INFINITY;
    let mut max_true_peak_dbtp = f64::NEG_INFINITY;

    for job in jobs {
        let Some(m) = by_index.get(&job.variation_index) else {
            return Err(FoleyBatchError::MeasurementMismatch {
                reason: format!("missing measurement for variation {}", job.variation_index),
            });
        };

        let (applied_gain_db, ceiling_clamped) = match cfg.normalize_mode {
            BatchNormalizeMode::None => (0.0, false),
            BatchNormalizeMode::TruePeakTarget => {
                (cfg.true_peak_ceiling_dbtp - m.raw_true_peak_dbtp, false)
            }
            BatchNormalizeMode::IntegratedLufsWithCeiling => {
                let desired_gain = cfg.target_lufs - m.raw_integrated_lufs;
                let max_gain = cfg.true_peak_ceiling_dbtp - m.raw_true_peak_dbtp;
                if desired_gain > max_gain {
                    (max_gain, true)
                } else {
                    (desired_gain, false)
                }
            }
        };

        let final_true_peak_dbtp = m.raw_true_peak_dbtp + applied_gain_db;
        let final_integrated_lufs = m.raw_integrated_lufs + applied_gain_db;

        lufs_sum += final_integrated_lufs;
        if final_integrated_lufs < min_lufs {
            min_lufs = final_integrated_lufs;
        }
        if final_integrated_lufs > max_lufs {
            max_lufs = final_integrated_lufs;
        }
        if final_true_peak_dbtp > max_true_peak_dbtp {
            max_true_peak_dbtp = final_true_peak_dbtp;
        }

        raw_outcomes.push((
            job.variation_index,
            job.output_filename.clone(),
            applied_gain_db,
            final_true_peak_dbtp,
            final_integrated_lufs,
            ceiling_clamped,
        ));
    }

    let mean_lufs = lufs_sum / (raw_outcomes.len() as f64);
    let lufs_spread_lu = (max_lufs - min_lufs).max(0.0);

    let mut items = Vec::with_capacity(raw_outcomes.len());
    let mut passed_count = 0usize;
    let mut warned_count = 0usize;
    let mut failed_count = 0usize;

    for (
        variation_index,
        output_filename,
        applied_gain_db,
        final_true_peak_dbtp,
        final_integrated_lufs,
        ceiling_clamped,
    ) in raw_outcomes
    {
        let exceeds_ceiling =
            final_true_peak_dbtp > cfg.true_peak_ceiling_dbtp + CEILING_EPSILON_DB;
        let deviates_from_mean = (final_integrated_lufs - mean_lufs).abs()
            > cfg.max_allowed_lufs_spread_lu + CEILING_EPSILON_DB;

        let verdict = if exceeds_ceiling {
            failed_count += 1;
            ConsistencyVerdict::Fail
        } else if ceiling_clamped || deviates_from_mean {
            warned_count += 1;
            ConsistencyVerdict::Warn
        } else {
            passed_count += 1;
            ConsistencyVerdict::Pass
        };

        items.push(VariationNormalizedOutcome {
            variation_index,
            output_filename,
            applied_gain_db,
            final_true_peak_dbtp,
            final_integrated_lufs,
            ceiling_clamped,
            verdict,
        });
    }

    let overall_verdict = if failed_count > 0
        || max_true_peak_dbtp > cfg.true_peak_ceiling_dbtp + CEILING_EPSILON_DB
        || lufs_spread_lu > cfg.max_allowed_lufs_spread_lu + CEILING_EPSILON_DB
    {
        ConsistencyVerdict::Fail
    } else if warned_count > 0 {
        ConsistencyVerdict::Warn
    } else {
        ConsistencyVerdict::Pass
    };

    let manifest_sha256 = compute_manifest_sha256(jobs, &items);

    Ok(FoleyBatchConsistencyReport {
        ucs_spec_version: UCS_SPEC_VERSION.to_string(),
        total_variations: items.len(),
        passed_count,
        warned_count,
        failed_count,
        mean_lufs,
        min_lufs,
        max_lufs,
        lufs_spread_lu,
        max_true_peak_dbtp,
        overall_verdict,
        items,
        manifest_sha256,
    })
}
