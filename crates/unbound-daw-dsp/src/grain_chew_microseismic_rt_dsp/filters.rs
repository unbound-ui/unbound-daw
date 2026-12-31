use core::f32::consts::PI;

use super::config::{SILO_DENORMAL_FLOOR, SILO_SPECTRUM_BINS};

const BUTTERWORTH_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    pub fn lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let clamped_hz = clamp_cutoff(sample_rate_hz, cutoff_hz);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let b1 = 1.0 - cos_w;
        let b0 = b1 * 0.5;
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn highpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let clamped_hz = clamp_cutoff(sample_rate_hz, cutoff_hz);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos_w) * 0.5;
        let b1 = -(1.0 + cos_w);
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn bandpass_constant_peak(sample_rate_hz: f32, center_hz: f32, q: f32) -> Self {
        let clamped_hz = clamp_cutoff(sample_rate_hz, center_hz);
        let safe_q = q.clamp(0.5, 16.0);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_state(next_z1);
        self.z2 = flush_state(next_z2);
        flush_state(out)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DcBlocker {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    pub fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let clamped_hz = cutoff_hz.clamp(0.5, (sample_rate_hz * 0.05).max(0.5));
        let coeff = (-2.0 * PI * clamped_hz / sample_rate_hz).exp();
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let out = input - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = flush_state(input);
        self.prev_out = flush_state(out);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpectrumFilterBank {
    filters: [BiquadFilter; SILO_SPECTRUM_BINS],
    bin_uses_wall: [bool; SILO_SPECTRUM_BINS],
    ema_alpha: f32,
}

impl SpectrumFilterBank {
    pub fn new(sample_rate_hz: f32, wall_seismic_high_hz: f32, chew_band_high_hz: f32) -> Self {
        let nyquist = sample_rate_hz * 0.5;
        let f_min = (wall_seismic_high_hz * 0.08).clamp(5.0, nyquist * 0.1);
        let f_max = chew_band_high_hz.clamp(f_min * 2.0, nyquist * 0.94);
        let log_min = f_min.ln();
        let log_max = f_max.ln();
        let span = log_max - log_min;
        let denom = (SILO_SPECTRUM_BINS - 1) as f32;

        let mut filters =
            [BiquadFilter::bandpass_constant_peak(sample_rate_hz, f_min, 4.0); SILO_SPECTRUM_BINS];
        let mut bin_uses_wall = [false; SILO_SPECTRUM_BINS];
        let mut idx = 0_usize;
        while idx < SILO_SPECTRUM_BINS {
            let ratio = (idx as f32) / denom;
            let center_hz = (log_min + span * ratio).exp();
            filters[idx] = BiquadFilter::bandpass_constant_peak(sample_rate_hz, center_hz, 4.0);
            bin_uses_wall[idx] = center_hz <= wall_seismic_high_hz;
            idx += 1;
        }
        let tau_sec = 0.04_f32;
        let ema_alpha = 1.0 - (-1.0 / (sample_rate_hz * tau_sec)).exp();
        Self {
            filters,
            bin_uses_wall,
            ema_alpha,
        }
    }

    pub fn reset(&mut self) {
        let mut idx = 0_usize;
        while idx < SILO_SPECTRUM_BINS {
            self.filters[idx].reset();
            idx += 1;
        }
    }

    pub fn update_sample(
        &mut self,
        chew_sample: f32,
        wall_sample: f32,
        band_power_ema: &mut [f32; SILO_SPECTRUM_BINS],
    ) {
        let alpha = self.ema_alpha;
        let one_minus_alpha = 1.0 - alpha;
        let mut idx = 0_usize;
        while idx < SILO_SPECTRUM_BINS {
            let src = if self.bin_uses_wall[idx] {
                wall_sample
            } else {
                chew_sample
            };
            let y = self.filters[idx].process_sample(src);
            let power = y * y;
            let updated = one_minus_alpha * band_power_ema[idx] + alpha * power;
            band_power_ema[idx] = flush_state(updated.max(0.0));
            idx += 1;
        }
    }
}

pub fn sanitize_input_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < SILO_DENORMAL_FLOOR) {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else if sample == 0.0 {
        0.0
    } else {
        sample
    }
}

pub fn flush_state(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SILO_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn clamp_cutoff(sample_rate_hz: f32, cutoff_hz: f32) -> f32 {
    let max_hz = (sample_rate_hz * 0.47).max(1.0);
    cutoff_hz.clamp(1.0, max_hz)
}
