use core::f32::consts::TAU;

use super::config::{CAMPBELL_FREQ_BINS, SILENCE_FLOOR_DBFS};

const IQ_LOWPASS_CUTOFF_HZ: f32 = 12.0;
const LINEAR_AMP_FLOOR: f32 = 1.0e-6;

pub fn linear_amplitude_to_dbfs(amp: f32) -> f32 {
    if !amp.is_finite() || amp <= LINEAR_AMP_FLOOR {
        SILENCE_FLOOR_DBFS
    } else {
        (20.0 * amp.log10()).max(SILENCE_FLOOR_DBFS)
    }
}

pub fn order_frequency_hz(rpm: f32, order_ratio: f32, sample_rate_hz: f32) -> f32 {
    if !rpm.is_finite() || rpm <= 0.0 || !order_ratio.is_finite() || order_ratio <= 0.0 {
        return 0.0;
    }
    let nyquist_guard = 0.48 * sample_rate_hz;
    (rpm * order_ratio / 60.0).clamp(0.0, nyquist_guard)
}

pub fn map_freq_to_campbell_bin(freq_hz: f32, sample_rate_hz: f32) -> usize {
    let nyquist = 0.5 * sample_rate_hz;
    if nyquist <= 0.0 || !freq_hz.is_finite() || freq_hz <= 0.0 {
        return 0;
    }
    let norm = (freq_hz / nyquist).clamp(0.0, 1.0);
    let idx = (norm * (CAMPBELL_FREQ_BINS as f32)) as usize;
    idx.min(CAMPBELL_FREQ_BINS - 1)
}

pub fn compute_iq_lp_coeff(sample_rate_hz: f32) -> f32 {
    let exponent = -TAU * IQ_LOWPASS_CUTOFF_HZ / sample_rate_hz;
    (1.0 - exponent.exp()).clamp(0.0001, 0.25)
}
