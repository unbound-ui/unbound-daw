use crate::audio_restoration_dsp::config::{DeClipConfig, RestorationDspError, flush_denormal_f64};

const DECLIP_RING_CAP: usize = 1024;
const DECLIP_RING_MASK: usize = DECLIP_RING_CAP - 1;
const AUTO_PEAK_DECAY: f64 = 0.9999;
const AUTO_MIN_THRESHOLD: f64 = 0.15;

#[derive(Debug, Clone)]
pub struct DeClipProcessor {
    config: DeClipConfig,
    raw_ring: Vec<f64>,
    out_ring: Vec<f64>,
    out_repaired: Vec<bool>,
    write_pos: usize,
    total_written: u64,
    lookahead: usize,
    auto_peak: f64,
    makeup_gain: f64,
    clip_runs_detected: u64,
    samples_repaired: u64,
}

impl DeClipProcessor {
    pub fn new(config: DeClipConfig) -> Result<Self, RestorationDspError> {
        config.validate()?;
        let lookahead = config.max_run_length + 4;
        let makeup_gain = 10.0_f64.powf(config.makeup_headroom_db / 20.0);
        Ok(Self {
            config,
            raw_ring: vec![0.0; DECLIP_RING_CAP],
            out_ring: vec![0.0; DECLIP_RING_CAP],
            out_repaired: vec![false; DECLIP_RING_CAP],
            write_pos: 0,
            total_written: 0,
            lookahead,
            auto_peak: 0.0,
            makeup_gain,
            clip_runs_detected: 0,
            samples_repaired: 0,
        })
    }

    pub fn set_config(&mut self, config: DeClipConfig) -> Result<(), RestorationDspError> {
        config.validate()?;
        let new_lookahead = config.max_run_length + 4;
        self.makeup_gain = 10.0_f64.powf(config.makeup_headroom_db / 20.0);
        self.config = config;
        if new_lookahead != self.lookahead {
            self.lookahead = new_lookahead;
            self.reset();
        }
        Ok(())
    }

    pub fn config(&self) -> &DeClipConfig {
        &self.config
    }

    pub fn latency_frames(&self) -> usize {
        self.lookahead
    }

    pub fn clip_runs_detected(&self) -> u64 {
        self.clip_runs_detected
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
        self.auto_peak = 0.0;
        self.clip_runs_detected = 0;
        self.samples_repaired = 0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (clean_in, _) = flush_denormal_f64(if input.is_finite() { input } else { 0.0 });
        if !self.config.enabled {
            return clean_in;
        }

        let abs_in = clean_in.abs();
        if abs_in > self.auto_peak {
            self.auto_peak = abs_in;
        } else {
            self.auto_peak *= AUTO_PEAK_DECAY;
        }

        let w = self.write_pos;
        self.raw_ring[w] = clean_in;
        self.out_ring[w] = clean_in;
        self.out_repaired[w] = false;
        self.write_pos = (w + 1) & DECLIP_RING_MASK;
        self.total_written = self.total_written.saturating_add(1);

        if self.total_written <= self.lookahead as u64 {
            return 0.0;
        }

        let center_idx = (self.write_pos + DECLIP_RING_CAP - 1 - self.lookahead) & DECLIP_RING_MASK;
        if !self.out_repaired[center_idx] {
            self.evaluate_and_repair(center_idx);
        }

        let sample_out = self.out_ring[center_idx];
        if self.config.makeup_headroom_db == 0.0 {
            sample_out
        } else {
            sample_out * self.makeup_gain
        }
    }

    pub fn process_slice(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn effective_threshold(&self) -> f64 {
        if self.config.auto_threshold {
            (self.auto_peak * 0.995).max(AUTO_MIN_THRESHOLD)
        } else {
            self.config.threshold_linear
        }
    }

    fn evaluate_and_repair(&mut self, start_idx: usize) {
        let avail_past = (self.total_written as usize).saturating_sub(self.lookahead);
        if avail_past < 3 {
            return;
        }

        let thresh = self.effective_threshold();
        let x0 = self.raw_ring[start_idx];
        if x0.abs() < thresh {
            return;
        }

        let polarity = if x0 >= 0.0 { 1.0 } else { -1.0 };
        let slope_eps = self.config.flat_slope_epsilon;
        let max_run = self.config.max_run_length;
        let mut run_len = 1usize;

        while run_len < max_run {
            let prev_idx = (start_idx + run_len - 1) & DECLIP_RING_MASK;
            let curr_idx = (start_idx + run_len) & DECLIP_RING_MASK;
            let curr = self.raw_ring[curr_idx];
            let prev = self.raw_ring[prev_idx];
            let same_sign = (curr >= 0.0 && polarity > 0.0) || (curr < 0.0 && polarity < 0.0);
            if same_sign && curr.abs() >= thresh && (curr - prev).abs() <= slope_eps {
                run_len += 1;
            } else {
                break;
            }
        }

        if run_len < self.config.min_run_length {
            return;
        }

        let left_m2 = (start_idx + DECLIP_RING_CAP - 2) & DECLIP_RING_MASK;
        let left_m1 = (start_idx + DECLIP_RING_CAP - 1) & DECLIP_RING_MASK;
        let right_p1 = (start_idx + run_len) & DECLIP_RING_MASK;
        let right_p2 = (start_idx + run_len + 1) & DECLIP_RING_MASK;

        let p0 = self.raw_ring[left_m1];
        let m0 = self.raw_ring[left_m1] - self.raw_ring[left_m2];
        let p1 = self.raw_ring[right_p1];
        let m1 = self.raw_ring[right_p2] - self.raw_ring[right_p1];
        let span = (run_len + 1) as f64;

        for k in 0..run_len {
            let u = (k + 1) as f64 / span;
            let u2 = u * u;
            let u3 = u2 * u;
            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
            let h10 = u3 - 2.0 * u2 + u;
            let h01 = -2.0 * u3 + 3.0 * u2;
            let h11 = u3 - u2;
            let mut reconstructed = h00 * p0 + h10 * (m0 * span) + h01 * p1 + h11 * (m1 * span);
            let target = (start_idx + k) & DECLIP_RING_MASK;
            let raw_val = self.raw_ring[target];
            if !reconstructed.is_finite()
                || (polarity > 0.0 && reconstructed < raw_val)
                || (polarity < 0.0 && reconstructed > raw_val)
            {
                reconstructed = raw_val;
            }
            self.out_ring[target] = reconstructed;
            self.out_repaired[target] = true;
        }

        self.clip_runs_detected = self.clip_runs_detected.saturating_add(1);
        self.samples_repaired = self.samples_repaired.saturating_add(run_len as u64);
    }
}
