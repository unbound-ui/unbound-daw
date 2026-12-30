use std::time::Instant;

use super::error::ExtensionSdkError;
use super::extension_trait::WhiteboxDspExtension;
use super::manifest::validate_extension_manifest;
use super::param_spec::{normalize_param_value, validate_param_specs};

pub const MAX_RT_DEVIATION_EPS: f32 = 1e-6;
const CERT_SEED: u64 = 0x5742_4F58_5344_4B31;
const PROBE_FRAMES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct SandboxCertReport {
    pub zero_nan_inf: bool,
    pub denormal_safe: bool,
    pub rt_vs_offline_max_delta: f32,
    pub peak_block_budget_ratio: f32,
    pub passed: bool,
    pub cert_score: u8,
}

fn generate_deterministic_excitation(frames: usize) -> Vec<f32> {
    let mut state = CERT_SEED;
    let mut buf = Vec::with_capacity(frames);
    for idx in 0..frames {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let bits = z >> 40;
        let noise = ((bits as f32) / ((1_u32 << 24) as f32)) * 2.0 - 1.0;
        let tone = ((idx as f32) * 0.0625).sin();
        buf.push((noise * 0.35 + tone * 0.45).clamp(-0.95, 0.95));
    }
    buf
}

fn apply_default_params<E: WhiteboxDspExtension>(ext: &mut E) {
    let defaults: Vec<(u32, f32)> = ext
        .param_specs()
        .iter()
        .map(|spec| (spec.id, normalize_param_value(spec, spec.default_value)))
        .collect();
    for (param_id, normalized) in defaults {
        ext.set_param_normalized(param_id, normalized);
    }
}

pub fn run_sandbox_certification<E: WhiteboxDspExtension>(
    ext: &mut E,
    sample_rate_hz: f32,
    block_size: usize,
    total_frames: usize,
) -> Result<SandboxCertReport, ExtensionSdkError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(ExtensionSdkError::InvalidSampleRate);
    }
    if block_size == 0 {
        return Err(ExtensionSdkError::InvalidBlockSize);
    }
    if total_frames == 0 {
        return Err(ExtensionSdkError::InvalidTotalFrames);
    }

    validate_param_specs(ext.param_specs())?;
    validate_extension_manifest(ext.manifest(), ext.param_specs().len())?;

    let excitation = generate_deterministic_excitation(total_frames);
    let mut rt_output = vec![0.0_f32; total_frames];
    let mut offline_output = vec![0.0_f32; total_frames];

    let mut zero_nan_inf = true;
    let mut denormal_safe = true;
    let mut peak_block_budget_ratio = 0.0_f32;

    ext.reset(sample_rate_hz);
    apply_default_params(ext);

    let full_budget_secs = (block_size as f64) / (sample_rate_hz as f64);
    let mut offset = 0_usize;
    while offset < total_frames {
        let end = offset.saturating_add(block_size).min(total_frames);
        let chunk_len = end - offset;
        let block_budget_secs = full_budget_secs * (chunk_len as f64) / (block_size as f64);
        let start = Instant::now();
        ext.process_block(&excitation[offset..end], &mut rt_output[offset..end]);
        let elapsed_secs = start.elapsed().as_secs_f64();
        if block_budget_secs > 0.0 {
            let ratio = (elapsed_secs / block_budget_secs) as f32;
            if ratio.is_finite() && ratio > peak_block_budget_ratio {
                peak_block_budget_ratio = ratio;
            }
        }
        offset = end;
    }

    ext.reset(sample_rate_hz);
    apply_default_params(ext);
    ext.process_block(&excitation, &mut offline_output);

    let mut rt_vs_offline_max_delta = 0.0_f32;
    for (rt_sample, off_sample) in rt_output.iter().zip(offline_output.iter()) {
        if !rt_sample.is_finite() || !off_sample.is_finite() {
            zero_nan_inf = false;
            rt_vs_offline_max_delta = f32::INFINITY;
            continue;
        }
        if rt_sample.is_subnormal() || off_sample.is_subnormal() {
            denormal_safe = false;
        }
        let delta = (*rt_sample - *off_sample).abs();
        if !delta.is_finite() {
            zero_nan_inf = false;
            rt_vs_offline_max_delta = f32::INFINITY;
        } else if delta > rt_vs_offline_max_delta {
            rt_vs_offline_max_delta = delta;
        }
    }

    let mut nan_inf_input = vec![0.25_f32; PROBE_FRAMES];
    nan_inf_input[0] = f32::NAN;
    nan_inf_input[1] = f32::INFINITY;
    nan_inf_input[2] = f32::NEG_INFINITY;
    nan_inf_input[17] = f32::NAN;
    let mut nan_inf_output = vec![0.0_f32; PROBE_FRAMES];
    ext.reset(sample_rate_hz);
    apply_default_params(ext);
    ext.process_block(&nan_inf_input, &mut nan_inf_output);
    for sample in &nan_inf_output {
        if !sample.is_finite() {
            zero_nan_inf = false;
        } else if sample.is_subnormal() {
            denormal_safe = false;
        }
    }

    let mut denormal_input = vec![1e-40_f32; PROBE_FRAMES];
    for (idx, item) in denormal_input.iter_mut().enumerate() {
        *item = match idx % 3 {
            0 => 1e-40_f32,
            1 => -1e-40_f32,
            _ => f32::MIN_POSITIVE * 0.5,
        };
    }
    let mut denormal_output = vec![0.0_f32; PROBE_FRAMES];
    ext.reset(sample_rate_hz);
    apply_default_params(ext);
    ext.process_block(&denormal_input, &mut denormal_output);
    for sample in &denormal_output {
        if !sample.is_finite() {
            zero_nan_inf = false;
        } else if sample.is_subnormal() {
            denormal_safe = false;
        }
    }

    let deterministic_ok =
        rt_vs_offline_max_delta.is_finite() && rt_vs_offline_max_delta <= MAX_RT_DEVIATION_EPS;
    let budget_ok = peak_block_budget_ratio.is_finite() && peak_block_budget_ratio <= 1.0;

    let mut cert_score = 100_u8;
    if !zero_nan_inf {
        cert_score = cert_score.saturating_sub(40);
    }
    if !denormal_safe {
        cert_score = cert_score.saturating_sub(25);
    }
    if !deterministic_ok {
        cert_score = cert_score.saturating_sub(25);
    }
    if !budget_ok {
        cert_score = cert_score.saturating_sub(10);
    }

    let passed = zero_nan_inf && denormal_safe && deterministic_ok && budget_ok;

    Ok(SandboxCertReport {
        zero_nan_inf,
        denormal_safe,
        rt_vs_offline_max_delta,
        peak_block_budget_ratio,
        passed,
        cert_score,
    })
}
