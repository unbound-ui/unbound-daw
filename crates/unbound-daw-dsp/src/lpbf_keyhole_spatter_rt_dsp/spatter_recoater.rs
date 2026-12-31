use core::f32::consts::TAU;

use crate::lpbf_keyhole_spatter_rt_dsp::goertzel_bank::{sanitize_positive, sanitize_sample};

const ENVELOPE_VARIANCE_FLOOR: f32 = 1.0e-12;
const RECOATER_LOWPASS_HZ: f32 = 500.0;

pub(crate) fn compute_envelope_kurtosis(airborne: &[f32], len: usize) -> (f32, f32, f32) {
    if len == 0 {
        return (0.0, 0.0, 0.0);
    }

    let inv_n = 1.0 / (len as f32);
    let mut mean = 0.0_f32;
    let mut peak = 0.0_f32;
    let mut idx = 0;
    while idx < len {
        let env = sanitize_sample(airborne[idx]).abs();
        mean += env;
        if env > peak {
            peak = env;
        }
        idx += 1;
    }
    mean *= inv_n;

    let mut m2 = 0.0_f32;
    let mut m4 = 0.0_f32;
    idx = 0;
    while idx < len {
        let env = sanitize_sample(airborne[idx]).abs();
        let diff = env - mean;
        let d2 = diff * diff;
        m2 += d2;
        m4 += d2 * d2;
        idx += 1;
    }
    m2 *= inv_n;
    m4 *= inv_n;

    let kurtosis = if m2.is_finite() && m2 > ENVELOPE_VARIANCE_FLOOR {
        let raw = m4 / (m2 * m2);
        if raw.is_finite() {
            raw.clamp(0.0, 1_000.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let std_dev = m2.max(0.0).sqrt();
    let spike_threshold = mean + 3.0 * std_dev;
    (kurtosis, spike_threshold, peak)
}

pub(crate) fn count_spatter_bursts(
    airborne: &[f32],
    len: usize,
    sample_rate_hz: f32,
    spike_threshold: f32,
    cooldown_samples: &mut u32,
) -> u32 {
    if len == 0 {
        return 0;
    }

    let sr = sanitize_positive(sample_rate_hz, 48_000.0);
    let cooldown_len = ((sr * 0.001) as u32).max(4);
    let effective_spike = spike_threshold.max(1.0e-4);
    let mut bursts = 0_u32;
    let mut idx = 0;
    while idx < len {
        let env = sanitize_sample(airborne[idx]).abs();
        if *cooldown_samples > 0 {
            *cooldown_samples -= 1;
        } else if env >= effective_spike {
            bursts = bursts.saturating_add(1);
            *cooldown_samples = cooldown_len;
        }
        idx += 1;
    }
    bursts
}

pub(crate) fn detect_recoater_impact(
    substrate_ae: &[f32],
    len: usize,
    sample_rate_hz: f32,
    impact_threshold: f32,
) -> bool {
    if len == 0 {
        return false;
    }

    let sr = sanitize_positive(sample_rate_hz, 48_000.0);
    let threshold = sanitize_positive(impact_threshold, 0.45);
    let alpha = (TAU * RECOATER_LOWPASS_HZ / sr).clamp(0.001, 1.0);
    let mut lp_state = 0.0_f32;
    let mut lp_peak = 0.0_f32;

    let mut idx = 0;
    while idx < len {
        let s = sanitize_sample(substrate_ae[idx]);
        lp_state += alpha * (s - lp_state);
        if !lp_state.is_finite() {
            lp_state = 0.0;
        }
        let mag = lp_state.abs();
        if mag > lp_peak {
            lp_peak = mag;
        }
        idx += 1;
    }

    lp_peak >= threshold
}
