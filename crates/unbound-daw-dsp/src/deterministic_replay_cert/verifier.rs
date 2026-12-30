use serde::{Deserialize, Serialize};

use crate::numeric_stability::is_subnormal_f32;

use super::bus_128::{Deterministic128TrackKernel, REPLAY_CERT_CEILING_LINEAR, ReplayCertConfig};
use super::checksum::compute_stereo_golden_checksum;
use super::error::ReplayCertError;

pub const REPLAY_CERT_STANDARD_BLOCK_SIZES: [usize; 5] = [32, 64, 128, 256, 512];
pub const REPLAY_CERT_MAX_ABS_DIFF: f64 = 1e-6;
const MIN_RMS_DIFF_DB: f64 = -200.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReplayComparisonResult {
    pub max_abs_diff: f64,
    pub rms_diff_db: f64,
    pub rt_checksum_u64: u64,
    pub offline_checksum_u64: u64,
    pub nan_inf_count: u32,
    pub denormal_escaped_count: u32,
    pub peak_abs_output: f32,
    pub passed_determinism_gate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlockSizeComparison {
    pub block_size: usize,
    pub max_abs_diff: f64,
    pub rms_diff_db: f64,
    pub rt_checksum_u64: u64,
    pub nan_inf_count: u32,
    pub denormal_escaped_count: u32,
    pub peak_abs_output: f32,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DualPathCertReport {
    pub summary: ReplayComparisonResult,
    pub per_block_results: Vec<BlockSizeComparison>,
    pub offline_peak_abs: f32,
    pub total_frames: usize,
    pub active_tracks: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NumericImmunityReport {
    pub injected_nan_count: u32,
    pub injected_inf_count: u32,
    pub injected_denormal_count: u32,
    pub escaped_nan_inf_count: u32,
    pub escaped_denormal_count: u32,
    pub peak_abs_output: f32,
    pub recovered_clean_signal: bool,
    pub passed_immunity_gate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BufferAudit {
    nan_inf_count: u32,
    denormal_escaped_count: u32,
    peak_abs: f32,
}

fn audit_stereo_buffer(left: &[f32], right: &[f32]) -> BufferAudit {
    let mut nan_inf_count = 0_u32;
    let mut denormal_escaped_count = 0_u32;
    let mut peak_abs = 0.0_f32;

    for &sample in left.iter().chain(right.iter()) {
        if !sample.is_finite() {
            nan_inf_count = nan_inf_count.saturating_add(1);
        } else {
            if is_subnormal_f32(sample) {
                denormal_escaped_count = denormal_escaped_count.saturating_add(1);
            }
            let abs = sample.abs();
            if abs > peak_abs {
                peak_abs = abs;
            }
        }
    }

    BufferAudit {
        nan_inf_count,
        denormal_escaped_count,
        peak_abs,
    }
}

fn render_offline_reference(
    config: ReplayCertConfig,
) -> Result<(Vec<f32>, Vec<f32>), ReplayCertError> {
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut out_l = vec![0.0_f32; config.total_frames];
    let mut out_r = vec![0.0_f32; config.total_frames];
    kernel.process_block_rt(&mut out_l, &mut out_r);
    Ok((out_l, out_r))
}

fn render_rt_chunked(
    config: ReplayCertConfig,
    block_size: usize,
) -> Result<(Vec<f32>, Vec<f32>), ReplayCertError> {
    if block_size == 0 {
        return Err(ReplayCertError::InvalidBlockSize(block_size));
    }
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut out_l = vec![0.0_f32; config.total_frames];
    let mut out_r = vec![0.0_f32; config.total_frames];

    let mut offset = 0;
    while offset < config.total_frames {
        let end = (offset + block_size).min(config.total_frames);
        kernel.process_block_rt(&mut out_l[offset..end], &mut out_r[offset..end]);
        offset = end;
    }

    Ok((out_l, out_r))
}

pub fn compare_stereo_paths(
    rt_l: &[f32],
    rt_r: &[f32],
    offline_l: &[f32],
    offline_r: &[f32],
) -> Result<(f64, f64), ReplayCertError> {
    if rt_l.len() != rt_r.len() {
        return Err(ReplayCertError::BufferLengthMismatch {
            left: rt_l.len(),
            right: rt_r.len(),
        });
    }
    if offline_l.len() != offline_r.len() {
        return Err(ReplayCertError::BufferLengthMismatch {
            left: offline_l.len(),
            right: offline_r.len(),
        });
    }
    if rt_l.len() != offline_l.len() {
        return Err(ReplayCertError::BufferLengthMismatch {
            left: rt_l.len(),
            right: offline_l.len(),
        });
    }

    let mut max_abs_diff = 0.0_f64;
    let mut sum_sq_diff = 0.0_f64;
    let mut count = 0_u64;

    for i in 0..rt_l.len() {
        let dl = (f64::from(rt_l[i]) - f64::from(offline_l[i])).abs();
        let dr = (f64::from(rt_r[i]) - f64::from(offline_r[i])).abs();
        if dl > max_abs_diff || !dl.is_finite() {
            max_abs_diff = dl;
        }
        if dr > max_abs_diff || !dr.is_finite() {
            max_abs_diff = dr;
        }
        sum_sq_diff += dl * dl + dr * dr;
        count = count.saturating_add(2);
    }

    let rms_diff = if count > 0 {
        (sum_sq_diff / (count as f64)).sqrt()
    } else {
        0.0
    };
    let rms_diff_db = if rms_diff <= 0.0 {
        MIN_RMS_DIFF_DB
    } else {
        (20.0 * rms_diff.log10()).max(MIN_RMS_DIFF_DB)
    };

    Ok((max_abs_diff, rms_diff_db))
}

pub fn run_dual_path_certification_detailed(
    config: ReplayCertConfig,
    rt_block_sizes: &[usize],
) -> Result<DualPathCertReport, ReplayCertError> {
    config.validate()?;
    if rt_block_sizes.is_empty() {
        return Err(ReplayCertError::EmptyBlockSizes);
    }
    for &block_size in rt_block_sizes {
        if block_size == 0 {
            return Err(ReplayCertError::InvalidBlockSize(block_size));
        }
    }

    let (offline_l, offline_r) = render_offline_reference(config)?;
    let offline_audit = audit_stereo_buffer(&offline_l, &offline_r);
    let offline_checksum_u64 = compute_stereo_golden_checksum(&offline_l, &offline_r);

    let mut per_block_results = Vec::with_capacity(rt_block_sizes.len());
    let mut worst_max_abs_diff = 0.0_f64;
    let mut worst_rms_diff_db = MIN_RMS_DIFF_DB;
    let mut total_nan_inf = offline_audit.nan_inf_count;
    let mut total_denormals = offline_audit.denormal_escaped_count;
    let mut worst_peak_abs = offline_audit.peak_abs;
    let mut last_rt_checksum = offline_checksum_u64;
    let mut all_checksums_match = true;

    for &block_size in rt_block_sizes {
        let (rt_l, rt_r) = render_rt_chunked(config, block_size)?;
        let rt_audit = audit_stereo_buffer(&rt_l, &rt_r);
        let rt_checksum_u64 = compute_stereo_golden_checksum(&rt_l, &rt_r);
        let (max_abs_diff, rms_diff_db) =
            compare_stereo_paths(&rt_l, &rt_r, &offline_l, &offline_r)?;

        let passed = max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF
            && rt_audit.nan_inf_count == 0
            && rt_audit.denormal_escaped_count == 0
            && rt_audit.peak_abs <= REPLAY_CERT_CEILING_LINEAR
            && rt_checksum_u64 == offline_checksum_u64;

        if max_abs_diff > worst_max_abs_diff || !max_abs_diff.is_finite() {
            worst_max_abs_diff = max_abs_diff;
        }
        if rms_diff_db > worst_rms_diff_db {
            worst_rms_diff_db = rms_diff_db;
        }
        total_nan_inf = total_nan_inf.saturating_add(rt_audit.nan_inf_count);
        total_denormals = total_denormals.saturating_add(rt_audit.denormal_escaped_count);
        if rt_audit.peak_abs > worst_peak_abs {
            worst_peak_abs = rt_audit.peak_abs;
        }
        if rt_checksum_u64 != offline_checksum_u64 {
            all_checksums_match = false;
        }
        last_rt_checksum = rt_checksum_u64;

        per_block_results.push(BlockSizeComparison {
            block_size,
            max_abs_diff,
            rms_diff_db,
            rt_checksum_u64,
            nan_inf_count: rt_audit.nan_inf_count,
            denormal_escaped_count: rt_audit.denormal_escaped_count,
            peak_abs_output: rt_audit.peak_abs,
            passed,
        });
    }

    let passed_determinism_gate = worst_max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF
        && total_nan_inf == 0
        && total_denormals == 0
        && worst_peak_abs <= REPLAY_CERT_CEILING_LINEAR
        && all_checksums_match;

    let summary = ReplayComparisonResult {
        max_abs_diff: worst_max_abs_diff,
        rms_diff_db: worst_rms_diff_db,
        rt_checksum_u64: last_rt_checksum,
        offline_checksum_u64,
        nan_inf_count: total_nan_inf,
        denormal_escaped_count: total_denormals,
        peak_abs_output: worst_peak_abs,
        passed_determinism_gate,
    };

    Ok(DualPathCertReport {
        summary,
        per_block_results,
        offline_peak_abs: offline_audit.peak_abs,
        total_frames: config.total_frames,
        active_tracks: config.active_tracks,
    })
}

pub fn run_dual_path_certification(
    config: ReplayCertConfig,
    rt_block_sizes: &[usize],
) -> Result<ReplayComparisonResult, ReplayCertError> {
    let report = run_dual_path_certification_detailed(config, rt_block_sizes)?;
    Ok(report.summary)
}

pub fn verify_numeric_hazard_immunity(
    config: ReplayCertConfig,
) -> Result<NumericImmunityReport, ReplayCertError> {
    config.validate()?;
    let mut stress_config = config;
    stress_config.inject_denormal_stress = true;
    stress_config.enable_automation_sweep = true;

    let mut kernel = Deterministic128TrackKernel::new(stress_config)?;
    let block_len = 128_usize;
    let mut out_l = vec![0.0_f32; block_len];
    let mut out_r = vec![0.0_f32; block_len];
    let mut hazard_l = vec![0.0_f32; block_len];
    let mut hazard_r = vec![0.0_f32; block_len];

    let subnormal_pos = f32::from_bits(1);
    let subnormal_neg = f32::from_bits(0x8000_0001);
    let subnormal_mid = f32::from_bits(0x0000_00FF);

    let mut injected_nan_count = 0_u32;
    let mut injected_inf_count = 0_u32;
    let mut injected_denormal_count = 0_u32;

    for i in 0..block_len {
        let (hl, hr) = match i % 8 {
            0 => {
                injected_nan_count += 2;
                (f32::NAN, f32::NAN)
            }
            1 => {
                injected_inf_count += 2;
                (f32::INFINITY, f32::NEG_INFINITY)
            }
            2 => {
                injected_denormal_count += 2;
                (subnormal_pos, subnormal_neg)
            }
            3 => {
                injected_denormal_count += 2;
                (subnormal_mid, -subnormal_mid)
            }
            4 => (1.0e12_f32, -1.0e12_f32),
            5 => {
                injected_nan_count += 1;
                injected_inf_count += 1;
                (f32::NAN, f32::INFINITY)
            }
            _ => (0.0_f32, 0.0_f32),
        };
        hazard_l[i] = hl;
        hazard_r[i] = hr;
    }

    for track_idx in 0..stress_config.active_tracks.min(16) {
        let hazard_val = match track_idx % 4 {
            0 => {
                injected_nan_count += 1;
                f32::NAN
            }
            1 => {
                injected_inf_count += 1;
                f32::INFINITY
            }
            2 => {
                injected_inf_count += 1;
                f32::NEG_INFINITY
            }
            _ => {
                injected_denormal_count += 1;
                subnormal_pos
            }
        };
        kernel.inject_track_state_hazard(track_idx, hazard_val);
    }

    kernel.process_block_rt_with_hazards(&mut out_l, &mut out_r, &hazard_l, &hazard_r);
    let hazard_audit = audit_stereo_buffer(&out_l, &out_r);

    let mut clean_l = vec![0.0_f32; block_len];
    let mut clean_r = vec![0.0_f32; block_len];
    kernel.process_block_rt(&mut clean_l, &mut clean_r);
    let clean_audit = audit_stereo_buffer(&clean_l, &clean_r);

    let escaped_nan_inf_count = hazard_audit
        .nan_inf_count
        .saturating_add(clean_audit.nan_inf_count);
    let escaped_denormal_count = hazard_audit
        .denormal_escaped_count
        .saturating_add(clean_audit.denormal_escaped_count);
    let peak_abs_output = hazard_audit.peak_abs.max(clean_audit.peak_abs);
    let recovered_clean_signal =
        clean_audit.peak_abs > 1e-4 && clean_audit.peak_abs <= REPLAY_CERT_CEILING_LINEAR;

    let passed_immunity_gate = escaped_nan_inf_count == 0
        && escaped_denormal_count == 0
        && peak_abs_output <= REPLAY_CERT_CEILING_LINEAR
        && recovered_clean_signal;

    Ok(NumericImmunityReport {
        injected_nan_count,
        injected_inf_count,
        injected_denormal_count,
        escaped_nan_inf_count,
        escaped_denormal_count,
        peak_abs_output,
        recovered_clean_signal,
        passed_immunity_gate,
    })
}
