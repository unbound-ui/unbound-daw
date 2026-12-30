use std::f64::consts::PI;

use super::telemetry::sanitize_f64;

pub(crate) const PSOLA_RING_SIZE: usize = 4096;
pub(crate) const PSOLA_RING_MASK: usize = PSOLA_RING_SIZE - 1;
pub(crate) const PSOLA_LOOKAHEAD: usize = 768;
const HANN_TABLE_SIZE: usize = 1024;
const PITCH_WINDOW: usize = 512;

#[derive(Debug, Clone)]
pub(crate) struct PsolaSharedAnalysis {
    pub(crate) input_ring: Vec<f64>,
    pub(crate) write_pos: usize,
    hann_table: Vec<f64>,
    diff_buf: Vec<f64>,
    cmndf_buf: Vec<f64>,
    sample_rate_hz: f64,
    min_lag: usize,
    max_lag: usize,
    period_samples: f64,
    detected_f0_hz: f64,
    voiced_confidence: f64,
}

impl PsolaSharedAnalysis {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8000.0);
        let min_lag = ((sr / 1200.0).floor() as usize).clamp(12, 256);
        let max_lag = ((sr / 65.0).ceil() as usize).clamp(min_lag + 8, 760);
        let mut hann_table = vec![0.0_f64; HANN_TABLE_SIZE + 1];
        for (i, w) in hann_table.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / (HANN_TABLE_SIZE as f64)).cos());
        }
        let default_period = (sr / 200.0).clamp(min_lag as f64, max_lag as f64);
        Self {
            input_ring: vec![0.0_f64; PSOLA_RING_SIZE],
            write_pos: 0,
            hann_table,
            diff_buf: vec![0.0_f64; max_lag + 2],
            cmndf_buf: vec![1.0_f64; max_lag + 2],
            sample_rate_hz: sr,
            min_lag,
            max_lag,
            period_samples: default_period,
            detected_f0_hz: 0.0,
            voiced_confidence: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.input_ring.fill(0.0);
        self.write_pos = 0;
        self.diff_buf.fill(0.0);
        self.cmndf_buf.fill(1.0);
        self.period_samples =
            (self.sample_rate_hz / 200.0).clamp(self.min_lag as f64, self.max_lag as f64);
        self.detected_f0_hz = 0.0;
        self.voiced_confidence = 0.0;
    }

    #[inline]
    pub(crate) fn push_sample(&mut self, sample: f64) {
        self.input_ring[self.write_pos & PSOLA_RING_MASK] = sanitize_f64(sample);
        self.write_pos = self.write_pos.wrapping_add(1);
    }

    #[inline]
    pub(crate) fn hann_lookup(&self, norm_pos: f64) -> f64 {
        let clamped = norm_pos.clamp(0.0, 1.0) * (HANN_TABLE_SIZE as f64);
        let idx = clamped.floor() as usize;
        let idx1 = (idx + 1).min(HANN_TABLE_SIZE);
        let frac = clamped - (idx as f64);
        let v0 = self.hann_table[idx];
        let v1 = self.hann_table[idx1];
        v0 + (v1 - v0) * frac
    }

    #[inline]
    pub(crate) fn period_samples(&self) -> f64 {
        self.period_samples
    }

    #[inline]
    pub(crate) fn detected_f0_hz(&self) -> f64 {
        self.detected_f0_hz
    }

    pub(crate) fn analyze_pitch(&mut self) {
        let center_start = self
            .write_pos
            .wrapping_sub(PSOLA_LOOKAHEAD)
            .wrapping_sub(PITCH_WINDOW / 2);
        let mut energy = 0.0_f64;
        for j in 0..PITCH_WINDOW {
            let x = self.input_ring[center_start.wrapping_add(j) & PSOLA_RING_MASK];
            energy += x * x;
        }
        if energy < 1e-7 {
            self.detected_f0_hz = 0.0;
            self.voiced_confidence = 0.0;
            return;
        }

        self.diff_buf[0] = 0.0;
        self.cmndf_buf[0] = 1.0;
        let mut running_sum = 0.0_f64;
        for tau in 1..=self.max_lag {
            let mut sum = 0.0_f64;
            let mut j = 0usize;
            while j < PITCH_WINDOW {
                let a = self.input_ring[center_start.wrapping_add(j) & PSOLA_RING_MASK];
                let b = self.input_ring[center_start.wrapping_add(j + tau) & PSOLA_RING_MASK];
                let d = a - b;
                sum += d * d;
                j += 2;
            }
            self.diff_buf[tau] = sum;
            running_sum += sum;
            self.cmndf_buf[tau] = if running_sum > 1e-12 {
                sum * (tau as f64) / running_sum
            } else {
                1.0
            };
        }

        let mut best_tau = 0usize;
        let threshold = 0.20;
        let mut tau = self.min_lag;
        while tau <= self.max_lag {
            if self.cmndf_buf[tau] < threshold {
                while tau < self.max_lag && self.cmndf_buf[tau + 1] < self.cmndf_buf[tau] {
                    tau += 1;
                }
                best_tau = tau;
                break;
            }
            tau += 1;
        }

        if best_tau == 0 {
            let mut min_val = 1.0_f64;
            for (t, &val) in self
                .cmndf_buf
                .iter()
                .enumerate()
                .take(self.max_lag + 1)
                .skip(self.min_lag)
            {
                if val < min_val {
                    min_val = val;
                    best_tau = t;
                }
            }
            if min_val > 0.45 {
                self.voiced_confidence = 0.0;
                self.detected_f0_hz = 0.0;
                return;
            }
        }

        let refined_tau = if best_tau > self.min_lag && best_tau < self.max_lag {
            let y0 = self.cmndf_buf[best_tau - 1];
            let y1 = self.cmndf_buf[best_tau];
            let y2 = self.cmndf_buf[best_tau + 1];
            let denom = y0 - 2.0 * y1 + y2;
            if denom.abs() > 1e-12 {
                let shift = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
                (best_tau as f64) + shift
            } else {
                best_tau as f64
            }
        } else {
            best_tau as f64
        };

        let clamped_period = refined_tau.clamp(self.min_lag as f64, self.max_lag as f64);
        let conf = (1.0 - self.cmndf_buf[best_tau]).clamp(0.0, 1.0);
        self.voiced_confidence = conf;
        self.period_samples = self.period_samples * 0.35 + clamped_period * 0.65;
        self.detected_f0_hz = sanitize_f64(self.sample_rate_hz / self.period_samples);
    }

    pub(crate) fn find_pitch_mark_center(&self, base_center: usize, search_half: usize) -> usize {
        let half = search_half.min(PSOLA_LOOKAHEAD / 2);
        let mut best_offset = 0isize;
        let mut best_mag = -1.0_f64;
        let mut offset = -(half as isize);
        while offset <= half as isize {
            let idx = base_center.wrapping_add_signed(offset) & PSOLA_RING_MASK;
            let mag = self.input_ring[idx].abs();
            if mag > best_mag {
                best_mag = mag;
                best_offset = offset;
            }
            offset += 1;
        }
        base_center.wrapping_add_signed(best_offset)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PsolaVoice {
    ola_buf: Vec<f64>,
    ola_weight: Vec<f64>,
    read_pos: usize,
    synth_countdown: f64,
}

impl PsolaVoice {
    pub(crate) fn new() -> Self {
        Self {
            ola_buf: vec![0.0_f64; PSOLA_RING_SIZE],
            ola_weight: vec![0.0_f64; PSOLA_RING_SIZE],
            read_pos: 0,
            synth_countdown: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.ola_buf.fill(0.0);
        self.ola_weight.fill(0.0);
        self.read_pos = 0;
        self.synth_countdown = 0.0;
    }

    #[inline]
    pub(crate) fn process_sample(
        &mut self,
        analysis: &PsolaSharedAnalysis,
        pitch_ratio: f64,
    ) -> f64 {
        let period = analysis
            .period_samples()
            .clamp(24.0, (PSOLA_LOOKAHEAD - 4) as f64);
        let ratio = pitch_ratio.clamp(0.25, 4.0);
        let synth_period = (period / ratio).clamp(16.0, (PSOLA_LOOKAHEAD - 4) as f64);

        if self.synth_countdown <= 0.0 {
            let half_grain = (period.round() as usize).clamp(16, PSOLA_LOOKAHEAD - 2);
            let grain_len = half_grain * 2;
            let inv_len = 1.0 / (grain_len as f64);
            let base_in = analysis.write_pos.wrapping_sub(PSOLA_LOOKAHEAD);
            let mark_center = analysis.find_pitch_mark_center(base_in, half_grain / 2);
            let out_center = self.read_pos.wrapping_add(PSOLA_LOOKAHEAD);
            for i in 0..=grain_len {
                let rel = (i as isize) - (half_grain as isize);
                let w = analysis.hann_lookup((i as f64) * inv_len);
                let in_idx = mark_center.wrapping_add_signed(rel) & PSOLA_RING_MASK;
                let out_idx = out_center.wrapping_add_signed(rel) & PSOLA_RING_MASK;
                let sample = analysis.input_ring[in_idx];
                self.ola_buf[out_idx] = sanitize_f64(self.ola_buf[out_idx] + sample * w);
                self.ola_weight[out_idx] = sanitize_f64(self.ola_weight[out_idx] + w);
            }
            self.synth_countdown += synth_period;
        }
        self.synth_countdown -= 1.0;

        let idx = self.read_pos & PSOLA_RING_MASK;
        let num = self.ola_buf[idx];
        let den = self.ola_weight[idx];
        self.ola_buf[idx] = 0.0;
        self.ola_weight[idx] = 0.0;
        self.read_pos = self.read_pos.wrapping_add(1);

        if den > 1e-6 {
            sanitize_f64(num / den.max(0.25))
        } else {
            0.0
        }
    }
}
