use crate::audio_restoration_dsp::config::{
    DeClickConfig, RestorationDspError, flush_denormal_f64,
};

const DECLICK_RING_CAP: usize = 512;
const DECLICK_RING_MASK: usize = DECLICK_RING_CAP - 1;
const MAX_MAD_SCRATCH: usize = 256;
const MIN_SCALE_FLOOR: f64 = 1.0e-5;
const MAD_TO_SIGMA: f64 = 1.4826;

#[derive(Debug, Clone)]
pub struct DeClickProcessor {
    config: DeClickConfig,
    raw_ring: Vec<f64>,
    out_ring: Vec<f64>,
    out_repaired: Vec<bool>,
    write_pos: usize,
    total_written: u64,
    lookahead: usize,
    scratch: [f64; MAX_MAD_SCRATCH],
    clicks_detected: u64,
    samples_repaired: u64,
}

impl DeClickProcessor {
    pub fn new(config: DeClickConfig) -> Result<Self, RestorationDspError> {
        config.validate()?;
        let lookahead = config.window_radius + config.max_click_width + 4;
        Ok(Self {
            config,
            raw_ring: vec![0.0; DECLICK_RING_CAP],
            out_ring: vec![0.0; DECLICK_RING_CAP],
            out_repaired: vec![false; DECLICK_RING_CAP],
            write_pos: 0,
            total_written: 0,
            lookahead,
            scratch: [0.0; MAX_MAD_SCRATCH],
            clicks_detected: 0,
            samples_repaired: 0,
        })
    }

    pub fn set_config(&mut self, config: DeClickConfig) -> Result<(), RestorationDspError> {
        config.validate()?;
        let new_lookahead = config.window_radius + config.max_click_width + 4;
        self.config = config;
        if new_lookahead != self.lookahead {
            self.lookahead = new_lookahead;
            self.reset();
        }
        Ok(())
    }

    pub fn config(&self) -> &DeClickConfig {
        &self.config
    }

    pub fn latency_frames(&self) -> usize {
        self.lookahead
    }

    pub fn clicks_detected(&self) -> u64 {
        self.clicks_detected
    }

    pub fn samples_repaired(&self) -> u64 {
        self.samples_repaired
    }

    pub fn reset(&mut self) {
        self.raw_ring.fill(0.0);
        self.out_ring.fill(0.0);
        self.out_repaired.fill(false);
        self.write_pos = 0;
        self.total_written = 0;
        self.scratch.fill(0.0);
        self.clicks_detected = 0;
        self.samples_repaired = 0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (clean_in, _) = flush_denormal_f64(if input.is_finite() { input } else { 0.0 });
        if !self.config.enabled {
            return clean_in;
        }

        let w = self.write_pos;
        self.raw_ring[w] = clean_in;
        self.out_ring[w] = clean_in;
        self.out_repaired[w] = false;
        self.write_pos = (w + 1) & DECLICK_RING_MASK;
        self.total_written = self.total_written.saturating_add(1);

        if self.total_written <= self.lookahead as u64 {
            return 0.0;
        }

        let center_idx =
            (self.write_pos + DECLICK_RING_CAP - 1 - self.lookahead) & DECLICK_RING_MASK;
        if !self.out_repaired[center_idx] {
            self.evaluate_and_repair(center_idx);
        }

        self.out_ring[center_idx]
    }

    pub fn process_slice(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn prediction_error_at(&self, idx: usize) -> f64 {
        let xm2 = self.raw_ring[(idx + DECLICK_RING_CAP - 2) & DECLICK_RING_MASK];
        let xm1 = self.raw_ring[(idx + DECLICK_RING_CAP - 1) & DECLICK_RING_MASK];
        let xp1 = self.raw_ring[(idx + 1) & DECLICK_RING_MASK];
        let xp2 = self.raw_ring[(idx + 2) & DECLICK_RING_MASK];
        let predicted = (-xm2 + 4.0 * xm1 + 4.0 * xp1 - xp2) / 6.0;
        (self.raw_ring[idx] - predicted).abs()
    }

    fn evaluate_and_repair(&mut self, center_idx: usize) {
        let radius = self.config.window_radius.min((MAX_MAD_SCRATCH - 8) / 2);
        let available_past = (self.total_written as usize)
            .saturating_sub(self.lookahead)
            .min(radius);
        if available_past < 4 {
            return;
        }

        let center_err = self.prediction_error_at(center_idx);
        let sens_factor = 1.5 - self.config.sensitivity;
        let effective_sigma = (self.config.threshold_sigma * sens_factor).max(2.0);

        let mut count = 0usize;
        for offset in 3..=available_past {
            if count >= MAX_MAD_SCRATCH {
                break;
            }
            let idx = (center_idx + DECLICK_RING_CAP - offset) & DECLICK_RING_MASK;
            self.scratch[count] = self.prediction_error_at(idx);
            count += 1;
        }
        for offset in 3..=radius {
            if count >= MAX_MAD_SCRATCH {
                break;
            }
            let idx = (center_idx + offset) & DECLICK_RING_MASK;
            self.scratch[count] = self.prediction_error_at(idx);
            count += 1;
        }

        if count < 6 {
            return;
        }

        for i in 1..count {
            let key = self.scratch[i];
            let mut j = i;
            while j > 0 && self.scratch[j - 1] > key {
                self.scratch[j] = self.scratch[j - 1];
                j -= 1;
            }
            self.scratch[j] = key;
        }

        let median = if count % 2 == 1 {
            self.scratch[count / 2]
        } else {
            0.5 * (self.scratch[count / 2 - 1] + self.scratch[count / 2])
        };

        let mut rms_acc = 0.0;
        let trim = count.min((count * 3) / 4).max(1);
        for &val in &self.scratch[..trim] {
            rms_acc += val * val;
        }
        let trimmed_rms = (rms_acc / trim as f64).sqrt();
        let scale = (MAD_TO_SIGMA * median)
            .max(trimmed_rms)
            .max(MIN_SCALE_FLOOR);
        let threshold = effective_sigma * scale;

        if center_err <= threshold {
            return;
        }

        let max_width = self.config.max_click_width;
        let mut span_len = 1usize;
        while span_len < max_width {
            let next_idx = (center_idx + span_len) & DECLICK_RING_MASK;
            let next_err = self.prediction_error_at(next_idx);
            if next_err > threshold * 0.65 {
                span_len += 1;
            } else {
                break;
            }
        }

        let left_m2 = (center_idx + DECLICK_RING_CAP - 2) & DECLICK_RING_MASK;
        let left_m1 = (center_idx + DECLICK_RING_CAP - 1) & DECLICK_RING_MASK;
        let right_p1 = (center_idx + span_len) & DECLICK_RING_MASK;
        let right_p2 = (center_idx + span_len + 1) & DECLICK_RING_MASK;

        let p0 = self.raw_ring[left_m1];
        let m0 = self.raw_ring[left_m1] - self.raw_ring[left_m2];
        let p1 = self.raw_ring[right_p1];
        let m1 = self.raw_ring[right_p2] - self.raw_ring[right_p1];
        let span = (span_len + 1) as f64;

        for k in 0..span_len {
            let u = (k + 1) as f64 / span;
            let u2 = u * u;
            let u3 = u2 * u;
            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
            let h10 = u3 - 2.0 * u2 + u;
            let h01 = -2.0 * u3 + 3.0 * u2;
            let h11 = u3 - u2;
            let reconstructed = h00 * p0 + h10 * (m0 * span) + h01 * p1 + h11 * (m1 * span);
            let target = (center_idx + k) & DECLICK_RING_MASK;
            self.out_ring[target] = if reconstructed.is_finite() {
                reconstructed
            } else {
                p0
            };
            self.out_repaired[target] = true;
        }

        self.clicks_detected = self.clicks_detected.saturating_add(1);
        self.samples_repaired = self.samples_repaired.saturating_add(span_len as u64);
    }
}
