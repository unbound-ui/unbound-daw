use super::DemoBootstrapSpec;
use super::presets::DemoBootstrapError;
use super::renderer::DemoProjectBootstrapper;

pub const MAX_ALLOWED_PEAK_DBFS: f32 = -0.3;
pub const MIN_TARGET_RMS_DBFS: f32 = -18.0;
pub const MAX_TARGET_RMS_DBFS: f32 = -10.0;
pub const MAX_RT_OFFLINE_ERROR: f32 = 1.0e-6;
const SILENCE_FLOOR_DBFS: f32 = -120.0;
const DENORMAL_ABS_LIMIT: f32 = 1.0e-30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticEnvelopeReport {
    pub peak_abs: f32,
    pub peak_dbfs: f32,
    pub rms_abs: f32,
    pub rms_dbfs: f32,
    pub non_finite_count: usize,
    pub denormal_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockInvarianceReport {
    pub block_size: usize,
    pub total_frames: usize,
    pub max_abs_error: f32,
}

pub fn linear_to_dbfs(value: f32) -> f32 {
    if !value.is_finite() || value <= 1.0e-6 {
        SILENCE_FLOOR_DBFS
    } else {
        20.0 * value.log10()
    }
}

pub fn measure_acoustic_envelope(left: &[f32], right: &[f32]) -> AcousticEnvelopeReport {
    let frames = left.len().min(right.len());
    let mut peak_abs = 0.0_f32;
    let mut energy_sum = 0.0_f64;
    let mut non_finite_count = 0_usize;
    let mut denormal_count = 0_usize;

    for idx in 0..frames {
        for sample in [left[idx], right[idx]] {
            if !sample.is_finite() {
                non_finite_count += 1;
                continue;
            }
            let abs_val = sample.abs();
            if abs_val > 0.0 && abs_val < DENORMAL_ABS_LIMIT {
                denormal_count += 1;
            }
            if abs_val > peak_abs {
                peak_abs = abs_val;
            }
            energy_sum += f64::from(sample) * f64::from(sample);
        }
    }

    let total_samples = (frames.saturating_mul(2)).max(1) as f64;
    let rms_abs = (energy_sum / total_samples).sqrt() as f32;
    AcousticEnvelopeReport {
        peak_abs,
        peak_dbfs: linear_to_dbfs(peak_abs),
        rms_abs,
        rms_dbfs: linear_to_dbfs(rms_abs),
        non_finite_count,
        denormal_count,
    }
}

pub fn measure_block_invariance(
    spec: DemoBootstrapSpec,
    total_frames: usize,
    block_size: usize,
) -> Result<BlockInvarianceReport, DemoBootstrapError> {
    if block_size == 0 {
        return Err(DemoBootstrapError::InvalidBlockSize(block_size));
    }

    let mut offline_engine = DemoProjectBootstrapper::new(spec)?;
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    offline_engine.render_offline_stereo(total_frames, &mut off_l, &mut off_r);

    let mut rt_engine = DemoProjectBootstrapper::new(spec)?;
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut cursor = 0_usize;
    while cursor < total_frames {
        let end = (cursor + block_size).min(total_frames);
        rt_engine.process_block_rt(&mut rt_l[cursor..end], &mut rt_r[cursor..end]);
        cursor = end;
    }

    let mut max_abs_error = 0.0_f32;
    for idx in 0..total_frames {
        let err_l = (off_l[idx] - rt_l[idx]).abs();
        let err_r = (off_r[idx] - rt_r[idx]).abs();
        if err_l > max_abs_error {
            max_abs_error = err_l;
        }
        if err_r > max_abs_error {
            max_abs_error = err_r;
        }
    }

    Ok(BlockInvarianceReport {
        block_size,
        total_frames,
        max_abs_error,
    })
}
