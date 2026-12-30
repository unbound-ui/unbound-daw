use crate::hydro_passive_sonar_rt_dsp::config::HYDRO_DENORMAL_FLOOR;

pub(crate) const INITIAL_NOISE_FLOOR_EMA: f32 = 1.0e-5;
pub(crate) const MIN_NOISE_FLOOR_EMA: f32 = 1.0e-7;
const NOISE_DECAY_DOWN: f32 = 0.01;
const NOISE_RISE_UP: f32 = 0.0005;

#[inline]
pub(crate) fn sanitize_sample(value: f32) -> (f32, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if value != 0.0 && value.abs() < HYDRO_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (value, false)
}

#[inline]
pub(crate) fn sanitize_weight(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
pub(crate) fn compute_highpass_alpha(sample_rate_hz: f32, cutoff_hz: f32) -> f32 {
    let rc = 1.0 / (core::f32::consts::TAU * cutoff_hz);
    let dt = 1.0 / sample_rate_hz;
    rc / (rc + dt)
}

#[inline]
pub(crate) fn step_highpass(input: f32, alpha: f32, hpf_x1: &mut f32, hpf_z1: &mut f32) -> f32 {
    let raw = alpha * (*hpf_z1 + input - *hpf_x1);
    *hpf_x1 = input;
    let (clean, _) = sanitize_sample(raw);
    *hpf_z1 = clean;
    clean
}

#[inline]
pub(crate) fn update_noise_floor_ema(noise_floor_ema: &mut f32, magnitude: f32) {
    let coeff = if magnitude < *noise_floor_ema {
        NOISE_DECAY_DOWN
    } else {
        NOISE_RISE_UP
    };
    let next = (1.0 - coeff) * *noise_floor_ema + coeff * magnitude;
    if next.is_finite() && next >= MIN_NOISE_FLOOR_EMA {
        *noise_floor_ema = next;
    } else {
        *noise_floor_ema = MIN_NOISE_FLOOR_EMA;
    }
}

#[inline]
pub(crate) fn linear_to_dbfs_clamped(linear: f32) -> f32 {
    if linear.is_finite() && linear > MIN_NOISE_FLOOR_EMA {
        20.0 * linear.log10()
    } else {
        -140.0
    }
}
