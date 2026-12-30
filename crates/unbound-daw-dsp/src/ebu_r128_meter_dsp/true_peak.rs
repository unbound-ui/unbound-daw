use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::config::{OversamplingFactor, SILENCE_FLOOR_DBTP};

pub const MAX_OVERSAMPLING_PHASES: usize = 8;
pub const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
pub const KAISER_BETA: f64 = 5.5;
const BESSEL_I0_TERMS: usize = 25;

fn bessel_i0(x: f64) -> f64 {
    let half = 0.5 * x;
    let mut sum = 1.0;
    let mut term = 1.0;
    for k in 1..=BESSEL_I0_TERMS {
        let ratio = half / (k as f64);
        term *= ratio * ratio;
        sum += term;
        if term < 1e-18 * sum {
            break;
        }
    }
    sum
}

fn kaiser_window(offset: f64, half_width: f64, beta: f64) -> f64 {
    if half_width <= 0.0 {
        return 1.0;
    }
    let ratio = offset / half_width;
    if ratio.abs() >= 1.0 {
        return 0.0;
    }
    let arg = beta * (1.0 - ratio * ratio).max(0.0).sqrt();
    let denom = bessel_i0(beta);
    if denom > 0.0 {
        bessel_i0(arg) / denom
    } else {
        1.0
    }
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

pub fn linear_peak_to_dbtp(peak: f64) -> f64 {
    if !peak.is_finite() || peak <= 1e-6 {
        SILENCE_FLOOR_DBTP
    } else {
        (20.0 * peak.log10()).max(SILENCE_FLOOR_DBTP)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyphaseTruePeakDetector {
    oversampling: OversamplingFactor,
    phase_count: usize,
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; MAX_OVERSAMPLING_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl PolyphaseTruePeakDetector {
    pub fn new(oversampling: OversamplingFactor) -> Self {
        let phase_count = oversampling.factor().min(MAX_OVERSAMPLING_PHASES);
        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; MAX_OVERSAMPLING_PHASES];
        let center = (TRUE_PEAK_TAPS_PER_PHASE / 2 - 1) as f64;
        let half_width = (TRUE_PEAK_TAPS_PER_PHASE as f64) * 0.5;

        for (p, phase_taps) in phases.iter_mut().take(phase_count).enumerate() {
            let mu = (p as f64) / (phase_count as f64);
            let mut sum = 0.0;
            for (j, tap) in phase_taps.iter_mut().enumerate() {
                let d = (j as f64) - center - mu;
                let coeff = sinc(d) * kaiser_window(d, half_width, KAISER_BETA);
                *tap = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for tap in phase_taps.iter_mut() {
                    *tap /= sum;
                }
            }
        }

        Self {
            oversampling,
            phase_count,
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    pub const fn oversampling(&self) -> OversamplingFactor {
        self.oversampling
    }

    pub const fn phase_count(&self) -> usize {
        self.phase_count
    }

    pub const fn phase_taps(&self, phase: usize) -> Option<&[f64; TRUE_PEAK_TAPS_PER_PHASE]> {
        if phase < self.phase_count {
            Some(&self.phases[phase])
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        self.history_l.fill(0.0);
        self.history_r.fill(0.0);
        self.write_idx = 0;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        let l = if left.is_finite() {
            flush_denormal(left)
        } else {
            0.0
        };
        let r = if right.is_finite() {
            flush_denormal(right)
        } else {
            0.0
        };

        self.history_l[self.write_idx] = l;
        self.history_r[self.write_idx] = r;

        let mut peak = l.abs().max(r.abs());
        for p in 0..self.phase_count {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            let taps = &self.phases[p];
            for (j, &coeff) in taps.iter().enumerate() {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
            }
            let al = flush_denormal(acc_l).abs();
            let ar = flush_denormal(acc_r).abs();
            peak = peak.max(al).max(ar);
        }

        self.write_idx = (self.write_idx + 1) % TRUE_PEAK_TAPS_PER_PHASE;
        if peak.is_finite() {
            flush_denormal(peak)
        } else {
            0.0
        }
    }
}
