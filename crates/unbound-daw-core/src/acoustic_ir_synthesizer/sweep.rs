use std::f64::consts::PI;

use super::fft::{Complex64, fft_convolve_f64, fft_in_place};
use super::types::{AcousticSynthError, MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, SweepConfig};

pub fn generate_log_sine_sweep(
    cfg: &SweepConfig,
) -> Result<(Vec<f32>, Vec<f32>), AcousticSynthError> {
    validate_sweep_config(cfg)?;

    let sr = cfg.sample_rate as f64;
    let n = ((cfg.duration_s * sr).round() as usize).max(16);
    let t_total = (n as f64) / sr;
    let ln_ratio = (cfg.end_hz / cfg.start_hz).ln();
    let l_const = t_total / ln_ratio;
    let w1 = 2.0 * PI * cfg.start_hz;
    let fade_samples = ((cfg.fade_ms * 0.001 * sr).round() as usize).min(n / 4);

    let mut sweep_f64 = vec![0.0_f64; n];
    for (i, sample) in sweep_f64.iter_mut().enumerate() {
        let t = (i as f64) / sr;
        let phase = w1 * l_const * ((t / l_const).exp() - 1.0);
        let win = raised_cosine_window(i, n, fade_samples);
        *sample = win * phase.sin();
    }

    let fft_len = (2 * n).next_power_of_two();
    let mut x_spec = vec![Complex64::default(); fft_len];
    for (dst, &src) in x_spec.iter_mut().zip(sweep_f64.iter()) {
        dst.re = src;
    }
    fft_in_place(&mut x_spec, false);

    let max_power = x_spec
        .iter()
        .fold(0.0_f64, |acc, c| acc.max(c.norm_sq()))
        .max(1e-18);
    let in_band_reg = max_power * 1e-10;
    let out_band_reg = max_power * 1e-2;
    let shift = (n - 1) as f64;
    let mut inv_spec = vec![Complex64::default(); fft_len];

    for (k, dst) in inv_spec.iter_mut().enumerate() {
        let bin = if k <= fft_len / 2 { k } else { fft_len - k };
        let freq = (bin as f64) * sr / (fft_len as f64);
        let beta = if freq >= cfg.start_hz && freq <= cfg.end_hz {
            in_band_reg
        } else {
            out_band_reg
        };
        let xk = x_spec[k];
        let denom = xk.norm_sq() + beta;
        let base = xk.conj().scale(1.0 / denom);
        let angle = -2.0 * PI * (k as f64) * shift / (fft_len as f64);
        let rot = Complex64::new(angle.cos(), angle.sin());
        *dst = base * rot;
    }

    fft_in_place(&mut inv_spec, true);
    let inv_f64: Vec<f64> = inv_spec.into_iter().take(n).map(|c| c.re).collect();

    let sweep_f32: Vec<f32> = sweep_f64.into_iter().map(|v| v as f32).collect();
    let inv_f32: Vec<f32> = inv_f64.into_iter().map(|v| v as f32).collect();
    Ok((sweep_f32, inv_f32))
}

pub fn deconvolve_sweep_recording(
    recorded: &[f32],
    inverse_filter: &[f32],
    target_ir_frames: usize,
) -> Result<Vec<f32>, AcousticSynthError> {
    if recorded.is_empty() {
        return Err(AcousticSynthError::InvalidSweepConfig("recorded is empty"));
    }
    if inverse_filter.is_empty() {
        return Err(AcousticSynthError::InvalidSweepConfig(
            "inverse_filter is empty",
        ));
    }
    if target_ir_frames == 0 {
        return Err(AcousticSynthError::InvalidSweepConfig(
            "target_ir_frames is zero",
        ));
    }

    let rec_f64: Vec<f64> = recorded.iter().map(|&v| v as f64).collect();
    let inv_f64: Vec<f64> = inverse_filter.iter().map(|&v| v as f64).collect();
    let conv = fft_convolve_f64(&rec_f64, &inv_f64);

    let origin = inverse_filter.len() - 1;
    let mut out = vec![0.0_f32; target_ir_frames];
    for (k, dst) in out.iter_mut().enumerate() {
        let src_idx = origin + k;
        if src_idx < conv.len() {
            *dst = conv[src_idx] as f32;
        }
    }
    Ok(out)
}

fn validate_sweep_config(cfg: &SweepConfig) -> Result<(), AcousticSynthError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&cfg.sample_rate) {
        return Err(AcousticSynthError::InvalidSampleRate(cfg.sample_rate));
    }
    if !cfg.duration_s.is_finite() || cfg.duration_s < 0.05 || cfg.duration_s > 30.0 {
        return Err(AcousticSynthError::InvalidDuration(cfg.duration_s));
    }
    let nyquist = 0.5 * (cfg.sample_rate as f64);
    if !cfg.start_hz.is_finite()
        || !cfg.end_hz.is_finite()
        || cfg.start_hz < 5.0
        || cfg.end_hz <= cfg.start_hz
        || cfg.end_hz >= nyquist
    {
        return Err(AcousticSynthError::InvalidSweepConfig("frequency_range"));
    }
    if !cfg.fade_ms.is_finite() || cfg.fade_ms < 0.0 {
        return Err(AcousticSynthError::InvalidSweepConfig("fade_ms"));
    }
    Ok(())
}

fn raised_cosine_window(index: usize, len: usize, fade: usize) -> f64 {
    if fade == 0 {
        return 1.0;
    }
    if index < fade {
        let u = (index as f64) / (fade as f64);
        0.5 - 0.5 * (PI * u).cos()
    } else if index >= len.saturating_sub(fade) {
        let rem = len.saturating_sub(1).saturating_sub(index);
        let u = (rem as f64) / (fade as f64);
        0.5 - 0.5 * (PI * u).cos()
    } else {
        1.0
    }
}
