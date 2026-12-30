use std::f64::consts::PI;

use crate::smoother::flush_denormal;

pub const TRUE_PEAK_OVERSAMPLING_FACTOR: usize = 4;
pub const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
pub const TRUE_PEAK_GROUP_DELAY_SAMPLES: usize = TRUE_PEAK_TAPS_PER_PHASE / 2 - 1;
pub const SILENCE_FLOOR_DBTP: f64 = -120.0;

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn blackman_window(offset: f64, half_width: f64) -> f64 {
    if half_width <= 0.0 || offset.abs() >= half_width {
        return 0.0;
    }
    let ratio = offset / half_width;
    0.42 + 0.5 * (PI * ratio).cos() + 0.08 * (2.0 * PI * ratio).cos()
}

pub fn linear_peak_to_dbtp(peak: f64) -> f64 {
    if !peak.is_finite() || peak <= 1e-6 {
        SILENCE_FLOOR_DBTP
    } else {
        (20.0 * peak.log10()).max(SILENCE_FLOOR_DBTP)
    }
}

pub fn dbtp_to_linear(dbtp: f64) -> f64 {
    if !dbtp.is_finite() || dbtp <= SILENCE_FLOOR_DBTP {
        0.0
    } else {
        10.0_f64.powf(dbtp / 20.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OversampledTruePeakDetector {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_OVERSAMPLING_FACTOR],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl Default for OversampledTruePeakDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl OversampledTruePeakDetector {
    pub fn new() -> Self {
        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_OVERSAMPLING_FACTOR];
        let center = TRUE_PEAK_GROUP_DELAY_SAMPLES as f64;
        let half_width = (TRUE_PEAK_TAPS_PER_PHASE as f64) * 0.5;

        for (p, phase_taps) in phases.iter_mut().enumerate() {
            let mu = (p as f64) / (TRUE_PEAK_OVERSAMPLING_FACTOR as f64);
            let mut sum = 0.0;
            for (j, tap) in phase_taps.iter_mut().enumerate() {
                let d = (j as f64) - center - mu;
                let coeff = sinc(d) * blackman_window(d, half_width);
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
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history_l.fill(0.0);
        self.history_r.fill(0.0);
        self.write_idx = 0;
    }

    #[inline]
    pub fn process_frame_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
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

        let mut peak_l = l.abs();
        let mut peak_r = r.abs();
        for taps in &self.phases {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for (j, &coeff) in taps.iter().enumerate() {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
            }
            peak_l = peak_l.max(flush_denormal(acc_l).abs());
            peak_r = peak_r.max(flush_denormal(acc_r).abs());
        }

        self.write_idx = (self.write_idx + 1) % TRUE_PEAK_TAPS_PER_PHASE;
        let out_l = if peak_l.is_finite() {
            flush_denormal(peak_l)
        } else {
            0.0
        };
        let out_r = if peak_r.is_finite() {
            flush_denormal(peak_r)
        } else {
            0.0
        };
        (out_l, out_r)
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        let (pl, pr) = self.process_frame_stereo(left, right);
        pl.max(pr)
    }

    pub fn measure_slice_linear(left: &[f64], right: &[f64]) -> f64 {
        let mut detector = Self::new();
        let mut max_peak = 0.0_f64;
        for (&l, &r) in left.iter().zip(right.iter()) {
            max_peak = max_peak.max(detector.process_frame(l, r));
        }
        for _ in 0..TRUE_PEAK_TAPS_PER_PHASE {
            max_peak = max_peak.max(detector.process_frame(0.0, 0.0));
        }
        max_peak
    }

    pub fn measure_slice_dbtp(left: &[f64], right: &[f64]) -> f64 {
        linear_peak_to_dbtp(Self::measure_slice_linear(left, right))
    }
}
