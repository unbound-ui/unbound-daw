use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::params::{
    DETECTOR_GROUP_DELAY, OVERSAMPLING_FACTOR, POLYPHASE_TAPS_PER_PHASE, linear_to_dbtp,
    sanitize_sample,
};

const KAISER_BETA: f64 = 5.0;

#[derive(Debug, Clone)]
pub struct PolyphaseTruePeakDetector4x {
    kernels: [[f64; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLING_FACTOR],
    history: [f64; POLYPHASE_TAPS_PER_PHASE],
    write_index: usize,
}

impl Default for PolyphaseTruePeakDetector4x {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyphaseTruePeakDetector4x {
    pub fn new() -> Self {
        Self {
            kernels: build_polyphase_kaiser_sinc_kernels(),
            history: [0.0; POLYPHASE_TAPS_PER_PHASE],
            write_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history.fill(0.0);
        self.write_index = 0;
    }

    #[inline]
    pub fn kernels(&self) -> &[[f64; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLING_FACTOR] {
        &self.kernels
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f64) -> f64 {
        let clean = sanitize_sample(sample);
        self.history[self.write_index] = clean;

        let mut max_abs = 0.0_f64;
        for phase in 0..OVERSAMPLING_FACTOR {
            let kernel = &self.kernels[phase];
            let mut acc = 0.0_f64;
            let mut idx = self.write_index;
            for &coeff in kernel {
                acc += self.history[idx] * coeff;
                if idx == 0 {
                    idx = POLYPHASE_TAPS_PER_PHASE - 1;
                } else {
                    idx -= 1;
                }
            }
            let mag = flush_denormal(acc).abs();
            if mag > max_abs {
                max_abs = mag;
            }
        }

        self.write_index += 1;
        if self.write_index >= POLYPHASE_TAPS_PER_PHASE {
            self.write_index = 0;
        }

        flush_denormal(max_abs)
    }
}

pub fn measure_stereo_true_peak_4x_linear(left: &[f64], right: &[f64]) -> f64 {
    let mut det_l = PolyphaseTruePeakDetector4x::new();
    let mut det_r = PolyphaseTruePeakDetector4x::new();
    let frames = left.len().min(right.len());
    let mut peak = 0.0_f64;

    for i in 0..frames {
        let pl = det_l.process_sample(left[i]);
        let pr = det_r.process_sample(right[i]);
        peak = peak.max(pl).max(pr);
    }

    flush_denormal(peak)
}

pub fn measure_stereo_true_peak_4x_dbtp(left: &[f64], right: &[f64]) -> f64 {
    linear_to_dbtp(measure_stereo_true_peak_4x_linear(left, right))
}

fn bessel_i0(x: f64) -> f64 {
    let half_x = x * 0.5;
    let half_x_sq = half_x * half_x;
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    for k in 1..=20 {
        let kf = k as f64;
        term *= half_x_sq / (kf * kf);
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
    }
    sum
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn build_polyphase_kaiser_sinc_kernels() -> [[f64; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLING_FACTOR] {
    let mut kernels = [[0.0_f64; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLING_FACTOR];
    let half_span = (POLYPHASE_TAPS_PER_PHASE as f64) * 0.5;
    let inv_i0_beta = 1.0 / bessel_i0(KAISER_BETA);

    for (phase, row) in kernels.iter_mut().enumerate() {
        if phase == 0 {
            row[DETECTOR_GROUP_DELAY] = 1.0;
            continue;
        }

        let frac = (phase as f64) / (OVERSAMPLING_FACTOR as f64);
        let mut sum = 0.0_f64;
        for (tap, slot) in row.iter_mut().enumerate() {
            let t = (tap as f64 - DETECTOR_GROUP_DELAY as f64) - frac;
            let norm = (t / half_span).clamp(-1.0, 1.0);
            let radial = (1.0 - norm * norm).max(0.0).sqrt();
            let window = bessel_i0(KAISER_BETA * radial) * inv_i0_beta;
            let weight = sinc(t) * window;
            *slot = weight;
            sum += weight;
        }

        if sum.abs() > 1e-12 {
            let inv_sum = 1.0 / sum;
            for slot in row.iter_mut() {
                *slot *= inv_sum;
            }
        }
    }

    kernels
}
