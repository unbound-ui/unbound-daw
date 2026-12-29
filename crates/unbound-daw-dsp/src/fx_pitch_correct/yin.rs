use super::fft::Radix2Fft;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YinConfig {
    pub sample_rate_hz: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub aperiodicity_threshold: f64,
    pub min_rms_dbfs: f64,
    pub hysteresis_frames: u32,
}

impl YinConfig {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz: sample_rate_hz.clamp(8_000.0, 384_000.0),
            min_freq_hz: 65.0,
            max_freq_hz: 1_050.0,
            aperiodicity_threshold: 0.15,
            min_rms_dbfs: -55.0,
            hysteresis_frames: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct YinDetection {
    pub fundamental_hz: f64,
    pub confidence: f64,
    pub is_voiced: bool,
    pub aperiodicity: f64,
    pub rms_dbfs: f64,
}

#[derive(Debug, Clone)]
pub struct YinPitchDetector {
    config: YinConfig,
    min_tau: usize,
    max_tau: usize,
    integration_len: usize,
    fft: Radix2Fft,
    a_re: Vec<f64>,
    a_im: Vec<f64>,
    b_re: Vec<f64>,
    b_im: Vec<f64>,
    prefix_sq: Vec<f64>,
    diff: Vec<f64>,
    cmndf: Vec<f64>,
    last_voiced_hz: f64,
    candidate_jump_hz: f64,
    candidate_jump_count: u32,
    unvoiced_streak: u32,
}

impl YinPitchDetector {
    pub fn new(config: YinConfig) -> Self {
        let sr = config.sample_rate_hz.clamp(8_000.0, 384_000.0);
        let min_f = config.min_freq_hz.clamp(20.0, sr * 0.25);
        let max_f = config.max_freq_hz.clamp(min_f + 10.0, sr * 0.45);
        let sanitized = YinConfig {
            sample_rate_hz: sr,
            min_freq_hz: min_f,
            max_freq_hz: max_f,
            aperiodicity_threshold: config.aperiodicity_threshold.clamp(0.01, 0.8),
            min_rms_dbfs: config.min_rms_dbfs.clamp(-120.0, 0.0),
            hysteresis_frames: config.hysteresis_frames.clamp(1, 16),
        };
        let min_tau = (sr / max_f).floor().max(2.0) as usize;
        let max_tau = (sr / min_f).ceil().max((min_tau + 4) as f64) as usize;
        let integration_len = max_tau.max(512);
        let total_len = integration_len + max_tau;
        let fft_size = total_len.next_power_of_two();
        let fft = Radix2Fft::new(fft_size);
        let n = fft.size();
        Self {
            config: sanitized,
            min_tau,
            max_tau,
            integration_len,
            fft,
            a_re: vec![0.0; n],
            a_im: vec![0.0; n],
            b_re: vec![0.0; n],
            b_im: vec![0.0; n],
            prefix_sq: vec![0.0; total_len + 1],
            diff: vec![0.0; max_tau + 1],
            cmndf: vec![1.0; max_tau + 1],
            last_voiced_hz: 0.0,
            candidate_jump_hz: 0.0,
            candidate_jump_count: 0,
            unvoiced_streak: 0,
        }
    }

    pub fn frame_len(&self) -> usize {
        self.integration_len + self.max_tau
    }

    pub fn reset(&mut self) {
        self.last_voiced_hz = 0.0;
        self.candidate_jump_hz = 0.0;
        self.candidate_jump_count = 0;
        self.unvoiced_streak = 0;
    }

    pub fn analyze(&mut self, frame: &[f64]) -> YinDetection {
        let total_len = self.frame_len();
        if frame.len() < total_len {
            return YinDetection {
                fundamental_hz: 0.0,
                confidence: 0.0,
                is_voiced: false,
                aperiodicity: 1.0,
                rms_dbfs: -120.0,
            };
        }

        self.prefix_sq[0] = 0.0;
        for i in 0..total_len {
            let x = if frame[i].is_finite() { frame[i] } else { 0.0 };
            self.prefix_sq[i + 1] = self.prefix_sq[i] + x * x;
        }
        let total_energy = self.prefix_sq[total_len];
        let rms = (total_energy / (total_len as f64)).sqrt();
        let rms_dbfs = if rms > 1e-12 {
            20.0 * rms.log10()
        } else {
            -120.0
        };

        if rms_dbfs < self.config.min_rms_dbfs {
            self.unvoiced_streak = self.unvoiced_streak.saturating_add(1);
            self.candidate_jump_count = 0;
            if self.unvoiced_streak >= self.config.hysteresis_frames {
                self.last_voiced_hz = 0.0;
            }
            return YinDetection {
                fundamental_hz: 0.0,
                confidence: 0.0,
                is_voiced: false,
                aperiodicity: 1.0,
                rms_dbfs,
            };
        }

        let w = self.integration_len;
        let fft_n = self.fft.size();
        for i in 0..fft_n {
            self.a_re[i] = if i < w && frame[i].is_finite() {
                frame[i]
            } else {
                0.0
            };
            self.a_im[i] = 0.0;
            self.b_re[i] = if i < total_len && frame[i].is_finite() {
                frame[i]
            } else {
                0.0
            };
            self.b_im[i] = 0.0;
        }

        self.fft.forward(&mut self.a_re, &mut self.a_im);
        self.fft.forward(&mut self.b_re, &mut self.b_im);
        for k in 0..fft_n {
            let ar = self.a_re[k];
            let ai = self.a_im[k];
            let br = self.b_re[k];
            let bi = self.b_im[k];
            self.a_re[k] = ar * br + ai * bi;
            self.a_im[k] = ar * bi - ai * br;
        }
        self.fft.inverse(&mut self.a_re, &mut self.a_im);

        let e0 = self.prefix_sq[w];
        self.diff[0] = 0.0;
        self.cmndf[0] = 1.0;
        let mut running_sum = 0.0;
        for tau in 1..=self.max_tau {
            let e_tau = self.prefix_sq[tau + w] - self.prefix_sq[tau];
            let d = (e0 + e_tau - 2.0 * self.a_re[tau]).max(0.0);
            self.diff[tau] = d;
            running_sum += d;
            self.cmndf[tau] = if running_sum > 1e-18 {
                (d * (tau as f64)) / running_sum
            } else {
                1.0
            };
        }

        let threshold = self.config.aperiodicity_threshold;
        let mut chosen_tau = 0usize;
        let mut tau = self.min_tau;
        while tau <= self.max_tau {
            if self.cmndf[tau] < threshold {
                while tau < self.max_tau && self.cmndf[tau + 1] < self.cmndf[tau] {
                    tau += 1;
                }
                chosen_tau = tau;
                break;
            }
            tau += 1;
        }

        let mut is_voiced = chosen_tau != 0;
        if !is_voiced {
            let mut min_val = f64::INFINITY;
            let mut best_tau = self.min_tau;
            for (t, &val) in self.cmndf[self.min_tau..=self.max_tau].iter().enumerate() {
                if val < min_val {
                    min_val = val;
                    best_tau = self.min_tau + t;
                }
            }
            chosen_tau = best_tau;
            is_voiced = min_val < threshold;
        }

        let aperiodicity = self.cmndf[chosen_tau].clamp(0.0, 1.0);
        if !is_voiced {
            self.unvoiced_streak = self.unvoiced_streak.saturating_add(1);
            self.candidate_jump_count = 0;
            if self.unvoiced_streak >= self.config.hysteresis_frames {
                self.last_voiced_hz = 0.0;
            }
            return YinDetection {
                fundamental_hz: 0.0,
                confidence: 0.0,
                is_voiced: false,
                aperiodicity,
                rms_dbfs,
            };
        }

        let refined_tau = self.parabolic_refine(chosen_tau);
        let raw_hz = self.config.sample_rate_hz / refined_tau;
        let final_hz = self.apply_octave_hysteresis(raw_hz);
        let confidence = (1.0 - aperiodicity).clamp(0.0, 1.0);
        self.unvoiced_streak = 0;

        YinDetection {
            fundamental_hz: final_hz,
            confidence,
            is_voiced: true,
            aperiodicity,
            rms_dbfs,
        }
    }

    fn parabolic_refine(&self, tau: usize) -> f64 {
        if tau <= 1 || tau >= self.max_tau {
            return tau as f64;
        }
        let s0 = self.cmndf[tau - 1];
        let s1 = self.cmndf[tau];
        let s2 = self.cmndf[tau + 1];
        let denom = 2.0 * (s0 - 2.0 * s1 + s2);
        if denom.abs() <= 1e-12 {
            return tau as f64;
        }
        let delta = ((s0 - s2) / denom).clamp(-0.5, 0.5);
        ((tau as f64) + delta).max(self.min_tau as f64)
    }

    fn apply_octave_hysteresis(&mut self, raw_hz: f64) -> f64 {
        if self.last_voiced_hz <= 0.0 || self.config.hysteresis_frames <= 1 {
            self.last_voiced_hz = raw_hz;
            self.candidate_jump_count = 0;
            return raw_hz;
        }
        let ratio = raw_hz / self.last_voiced_hz;
        let is_octave_jump = (1.85..=2.15).contains(&ratio) || (0.46..=0.54).contains(&ratio);
        if !is_octave_jump {
            self.last_voiced_hz = raw_hz;
            self.candidate_jump_count = 0;
            return raw_hz;
        }
        let prev_tau = (self.config.sample_rate_hz / self.last_voiced_hz).round() as usize;
        let prev_plausible = prev_tau >= self.min_tau
            && prev_tau <= self.max_tau
            && self.cmndf[prev_tau] < (self.config.aperiodicity_threshold * 2.0).min(0.6);
        if !prev_plausible {
            self.last_voiced_hz = raw_hz;
            self.candidate_jump_count = 0;
            return raw_hz;
        }
        if self.candidate_jump_count > 0 && (raw_hz / self.candidate_jump_hz - 1.0).abs() < 0.06 {
            self.candidate_jump_count = self.candidate_jump_count.saturating_add(1);
        } else {
            self.candidate_jump_hz = raw_hz;
            self.candidate_jump_count = 1;
        }
        if self.candidate_jump_count >= self.config.hysteresis_frames {
            self.last_voiced_hz = raw_hz;
            self.candidate_jump_count = 0;
            raw_hz
        } else {
            let refined_prev = self.parabolic_refine(prev_tau);
            let held_hz = self.config.sample_rate_hz / refined_prev;
            self.last_voiced_hz = held_hz;
            held_hz
        }
    }
}
