use super::multiband_detector::{
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, ms_to_coeff, sanitize_f32, sanitize_f64,
};
use crate::smoother::flush_denormal;

pub const PHASE_RING_BUFFER_LEN: usize = 2048;
pub const MAX_PHASE_SEARCH_SAMPLES: usize = 256;
pub const DEFAULT_PHASE_CORRELATION_WINDOW: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseAlignMode {
    AutoCrossCorr,
    ManualSamples,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseAlignConfig {
    pub mode: PhaseAlignMode,
    pub max_search_samples: usize,
    pub manual_offset_samples: f64,
    pub auto_polarity_invert: bool,
    pub correlation_window_samples: usize,
}

impl Default for PhaseAlignConfig {
    fn default() -> Self {
        Self {
            mode: PhaseAlignMode::AutoCrossCorr,
            max_search_samples: 64,
            manual_offset_samples: 0.0,
            auto_polarity_invert: true,
            correlation_window_samples: DEFAULT_PHASE_CORRELATION_WINDOW,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseEstimate {
    pub lag_samples: f64,
    pub peak_correlation: f64,
    pub invert_polarity: bool,
}

#[derive(Debug, Clone)]
pub struct FarrowLagrangeDelayLine {
    buffer: [f64; PHASE_RING_BUFFER_LEN],
    write_idx: usize,
}

impl FarrowLagrangeDelayLine {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; PHASE_RING_BUFFER_LEN],
            write_idx: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; PHASE_RING_BUFFER_LEN];
        self.write_idx = 0;
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        self.buffer[self.write_idx] = sanitize_f64(sample);
        self.write_idx = (self.write_idx + 1) & (PHASE_RING_BUFFER_LEN - 1);
    }

    #[inline]
    pub fn read_fractional(&self, delay_samples: f64) -> f64 {
        let max_delay = (PHASE_RING_BUFFER_LEN - 4) as f64;
        let d = sanitize_f64(delay_samples).clamp(0.0, max_delay);
        if d < 1.0 {
            let latest_idx =
                (self.write_idx + PHASE_RING_BUFFER_LEN - 1) & (PHASE_RING_BUFFER_LEN - 1);
            let prev_idx =
                (self.write_idx + PHASE_RING_BUFFER_LEN - 2) & (PHASE_RING_BUFFER_LEN - 1);
            let y0 = self.buffer[latest_idx];
            let y1 = self.buffer[prev_idx];
            return flush_denormal(y0 + d * (y1 - y0));
        }

        let m = d.floor() as usize;
        let t = d - (m as f64);
        let mask = PHASE_RING_BUFFER_LEN - 1;
        let latest = self.write_idx + PHASE_RING_BUFFER_LEN - 1;

        let x0 = self.buffer[(latest + 1 - m) & mask];
        let x1 = self.buffer[(latest - m) & mask];
        let x2 = self.buffer[(latest - m - 1) & mask];
        let x3 = self.buffer[(latest - m - 2) & mask];

        let a0 = x1;
        let a1 = (-2.0 * x0 - 3.0 * x1 + 6.0 * x2 - x3) / 6.0;
        let a2 = (x0 - 2.0 * x1 + x2) * 0.5;
        let a3 = (-x0 + 3.0 * x1 - 3.0 * x2 + x3) / 6.0;

        flush_denormal(((a3 * t + a2) * t + a1) * t + a0)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, delay_samples: f64) -> f64 {
        self.push(input);
        self.read_fractional(delay_samples)
    }
}

impl Default for FarrowLagrangeDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct PhaseAligner {
    config: PhaseAlignConfig,
    dry_ring: [f64; PHASE_RING_BUFFER_LEN],
    dry_write_idx: usize,
    wet_delay_l: FarrowLagrangeDelayLine,
    wet_delay_r: FarrowLagrangeDelayLine,
    current_lag_samples: f64,
    current_invert_polarity: bool,
    phase_locked: bool,
    corr_xy: f64,
    corr_xx: f64,
    corr_yy: f64,
    corr_coeff: f64,
    smoothed_phase_correlation: f64,
    pending_dry_capture: bool,
    capture_remaining: usize,
}

impl PhaseAligner {
    pub fn new(sample_rate_hz: f64, config: PhaseAlignConfig) -> Self {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        Self {
            config,
            dry_ring: [0.0; PHASE_RING_BUFFER_LEN],
            dry_write_idx: 0,
            wet_delay_l: FarrowLagrangeDelayLine::new(),
            wet_delay_r: FarrowLagrangeDelayLine::new(),
            current_lag_samples: match config.mode {
                PhaseAlignMode::ManualSamples => sanitize_f64(config.manual_offset_samples).clamp(
                    -(MAX_PHASE_SEARCH_SAMPLES as f64),
                    MAX_PHASE_SEARCH_SAMPLES as f64,
                ),
                PhaseAlignMode::AutoCrossCorr | PhaseAlignMode::Disabled => 0.0,
            },
            current_invert_polarity: false,
            phase_locked: config.mode == PhaseAlignMode::ManualSamples,
            corr_xy: 0.0,
            corr_xx: 0.0,
            corr_yy: 0.0,
            corr_coeff: ms_to_coeff(35.0, sr),
            smoothed_phase_correlation: 1.0,
            pending_dry_capture: false,
            capture_remaining: 0,
        }
    }

    pub fn set_config(&mut self, config: PhaseAlignConfig) {
        self.config = config;
        match config.mode {
            PhaseAlignMode::ManualSamples => {
                self.current_lag_samples = sanitize_f64(config.manual_offset_samples).clamp(
                    -(MAX_PHASE_SEARCH_SAMPLES as f64),
                    MAX_PHASE_SEARCH_SAMPLES as f64,
                );
                self.current_invert_polarity = false;
                self.phase_locked = true;
            }
            PhaseAlignMode::Disabled => {
                self.current_lag_samples = 0.0;
                self.current_invert_polarity = false;
                self.phase_locked = false;
            }
            PhaseAlignMode::AutoCrossCorr => {}
        }
    }

    pub fn reset(&mut self) {
        self.dry_ring = [0.0; PHASE_RING_BUFFER_LEN];
        self.dry_write_idx = 0;
        self.wet_delay_l.reset();
        self.wet_delay_r.reset();
        self.current_lag_samples = match self.config.mode {
            PhaseAlignMode::ManualSamples => sanitize_f64(self.config.manual_offset_samples).clamp(
                -(MAX_PHASE_SEARCH_SAMPLES as f64),
                MAX_PHASE_SEARCH_SAMPLES as f64,
            ),
            PhaseAlignMode::AutoCrossCorr | PhaseAlignMode::Disabled => 0.0,
        };
        self.current_invert_polarity = false;
        self.phase_locked = self.config.mode == PhaseAlignMode::ManualSamples;
        self.corr_xy = 0.0;
        self.corr_xx = 0.0;
        self.corr_yy = 0.0;
        self.smoothed_phase_correlation = 1.0;
        self.pending_dry_capture = false;
        self.capture_remaining = 0;
    }

    #[inline]
    pub fn push_dry_sample(&mut self, sample: f32) {
        self.dry_ring[self.dry_write_idx] = sanitize_f32(sample);
        self.dry_write_idx = (self.dry_write_idx + 1) & (PHASE_RING_BUFFER_LEN - 1);
    }

    pub fn schedule_capture(&mut self) {
        if self.config.mode == PhaseAlignMode::AutoCrossCorr {
            let win = self
                .config
                .correlation_window_samples
                .clamp(64, PHASE_RING_BUFFER_LEN / 2);
            self.pending_dry_capture = true;
            self.capture_remaining = win;
        }
    }

    #[inline]
    pub fn step_capture_and_align(&mut self, sample_attack: &[f32]) -> Option<PhaseEstimate> {
        if !self.pending_dry_capture || self.config.mode != PhaseAlignMode::AutoCrossCorr {
            return None;
        }
        if self.capture_remaining > 1 {
            self.capture_remaining -= 1;
            return None;
        }
        self.pending_dry_capture = false;
        self.capture_remaining = 0;
        if sample_attack.is_empty() {
            return None;
        }

        let win = self
            .config
            .correlation_window_samples
            .clamp(64, PHASE_RING_BUFFER_LEN / 2);
        let max_lag = self
            .config
            .max_search_samples
            .clamp(4, MAX_PHASE_SEARCH_SAMPLES);
        let estimate = self.estimate_from_ring(sample_attack, win, max_lag);
        if estimate.peak_correlation.abs() >= 0.15 {
            self.current_lag_samples = estimate.lag_samples;
            self.current_invert_polarity =
                self.config.auto_polarity_invert && estimate.invert_polarity;
            self.phase_locked = true;
        }
        Some(estimate)
    }

    fn estimate_from_ring(
        &self,
        sample_attack: &[f32],
        window_len: usize,
        max_lag: usize,
    ) -> PhaseEstimate {
        let mask = PHASE_RING_BUFFER_LEN - 1;
        let dry_start = (self.dry_write_idx + PHASE_RING_BUFFER_LEN - window_len) & mask;
        let avail_sample = sample_attack.len();
        let cmp_len = window_len.min(avail_sample);
        if cmp_len < 16 {
            return PhaseEstimate {
                lag_samples: 0.0,
                peak_correlation: 0.0,
                invert_polarity: false,
            };
        }

        let max_l = max_lag.min(cmp_len / 2);
        let mut best_lag: i32 = 0;
        let mut best_abs_ncc = -1.0_f64;
        let mut best_signed_ncc = 0.0_f64;

        let ncc_at = |lag: i32| -> f64 {
            let mut sum_xy = 0.0;
            let mut sum_xx = 0.0;
            let mut sum_yy = 0.0;
            let start_i = if lag > 0 { lag as usize } else { 0 };
            let end_i = if lag < 0 {
                cmp_len.saturating_sub((-lag) as usize)
            } else {
                cmp_len
            };
            if end_i <= start_i + 8 {
                return 0.0;
            }
            for i in start_i..end_i {
                let dry_idx = (dry_start + i) & mask;
                let smp_idx = ((i as i32) - lag) as usize;
                let x = self.dry_ring[dry_idx];
                let y = sanitize_f32(sample_attack[smp_idx]);
                sum_xy += x * y;
                sum_xx += x * x;
                sum_yy += y * y;
            }
            let denom = (sum_xx * sum_yy).sqrt();
            if denom > 1e-12 {
                (sum_xy / denom).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };

        let min_l = -(max_l as i32);
        let pos_l = max_l as i32;
        for lag in min_l..=pos_l {
            let ncc = ncc_at(lag);
            let score = if self.config.auto_polarity_invert {
                ncc.abs()
            } else {
                ncc
            };
            if score > best_abs_ncc {
                best_abs_ncc = score;
                best_signed_ncc = ncc;
                best_lag = lag;
            }
        }

        let delta = if best_lag > min_l && best_lag < pos_l {
            let sign = if best_signed_ncc < 0.0 && self.config.auto_polarity_invert {
                -1.0
            } else {
                1.0
            };
            let r_prev = ncc_at(best_lag - 1) * sign;
            let r_curr = best_signed_ncc * sign;
            let r_next = ncc_at(best_lag + 1) * sign;
            let denom = r_prev - 2.0 * r_curr + r_next;
            if denom.abs() > 1e-12 {
                (0.5 * (r_prev - r_next) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };

        PhaseEstimate {
            lag_samples: (best_lag as f64) + delta,
            peak_correlation: best_signed_ncc,
            invert_polarity: best_signed_ncc < 0.0,
        }
    }

    pub fn estimate_sub_sample_lag(
        dry_signal: &[f32],
        sample_signal: &[f32],
        max_search_samples: usize,
        allow_polarity_invert: bool,
    ) -> PhaseEstimate {
        let cmp_len = dry_signal.len().min(sample_signal.len());
        if cmp_len < 16 {
            return PhaseEstimate {
                lag_samples: 0.0,
                peak_correlation: 0.0,
                invert_polarity: false,
            };
        }
        let max_l = max_search_samples
            .clamp(1, MAX_PHASE_SEARCH_SAMPLES)
            .min(cmp_len / 2);

        let ncc_at = |lag: i32| -> f64 {
            let mut sum_xy = 0.0;
            let mut sum_xx = 0.0;
            let mut sum_yy = 0.0;
            let start_i = if lag > 0 { lag as usize } else { 0 };
            let end_i = if lag < 0 {
                cmp_len.saturating_sub((-lag) as usize)
            } else {
                cmp_len
            };
            if end_i <= start_i + 8 {
                return 0.0;
            }
            for (i, &dry_val) in dry_signal.iter().enumerate().take(end_i).skip(start_i) {
                let x = sanitize_f32(dry_val);
                let smp_idx = ((i as i32) - lag) as usize;
                let y = sanitize_f32(sample_signal[smp_idx]);
                sum_xy += x * y;
                sum_xx += x * x;
                sum_yy += y * y;
            }
            let denom = (sum_xx * sum_yy).sqrt();
            if denom > 1e-12 {
                (sum_xy / denom).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };

        let min_l = -(max_l as i32);
        let pos_l = max_l as i32;
        let mut best_lag: i32 = 0;
        let mut best_score = -2.0_f64;
        let mut best_signed_ncc = 0.0_f64;

        for lag in min_l..=pos_l {
            let ncc = ncc_at(lag);
            let score = if allow_polarity_invert {
                ncc.abs()
            } else {
                ncc
            };
            if score > best_score {
                best_score = score;
                best_signed_ncc = ncc;
                best_lag = lag;
            }
        }

        let delta = if best_lag > min_l && best_lag < pos_l {
            let sign = if best_signed_ncc < 0.0 && allow_polarity_invert {
                -1.0
            } else {
                1.0
            };
            let r_prev = ncc_at(best_lag - 1) * sign;
            let r_curr = best_signed_ncc * sign;
            let r_next = ncc_at(best_lag + 1) * sign;
            let denom = r_prev - 2.0 * r_curr + r_next;
            if denom.abs() > 1e-12 {
                (0.5 * (r_prev - r_next) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };

        PhaseEstimate {
            lag_samples: (best_lag as f64) + delta,
            peak_correlation: best_signed_ncc,
            invert_polarity: best_signed_ncc < 0.0,
        }
    }

    #[inline]
    pub fn process_wet_stereo(&mut self, wet_l: f64, wet_r: f64, dry_mono: f64) -> (f64, f64) {
        let pol = if self.current_invert_polarity && self.config.mode != PhaseAlignMode::Disabled {
            -1.0
        } else {
            1.0
        };
        let delay = if self.config.mode == PhaseAlignMode::Disabled {
            0.0
        } else {
            self.current_lag_samples.max(0.0)
        };
        let aligned_l = self.wet_delay_l.process_sample(wet_l * pol, delay);
        let aligned_r = self.wet_delay_r.process_sample(wet_r * pol, delay);

        let wet_mono = 0.5 * (aligned_l + aligned_r);
        let d = sanitize_f64(dry_mono);
        let c = self.corr_coeff;
        self.corr_xy = flush_denormal(self.corr_xy + c * (d * wet_mono - self.corr_xy));
        self.corr_xx = flush_denormal(self.corr_xx + c * (d * d - self.corr_xx));
        self.corr_yy = flush_denormal(self.corr_yy + c * (wet_mono * wet_mono - self.corr_yy));

        let denom = (self.corr_xx * self.corr_yy).sqrt();
        if denom > 1e-10 {
            let inst_corr = (self.corr_xy / denom).clamp(-1.0, 1.0);
            self.smoothed_phase_correlation = flush_denormal(
                self.smoothed_phase_correlation + c * (inst_corr - self.smoothed_phase_correlation),
            )
            .clamp(-1.0, 1.0);
        }

        (aligned_l, aligned_r)
    }

    pub const fn current_lag_samples(&self) -> f64 {
        self.current_lag_samples
    }

    pub const fn voice_start_advance_samples(&self) -> f64 {
        if self.current_lag_samples < 0.0 {
            -self.current_lag_samples
        } else {
            0.0
        }
    }

    pub const fn current_invert_polarity(&self) -> bool {
        self.current_invert_polarity
    }

    pub const fn phase_locked(&self) -> bool {
        self.phase_locked
    }

    pub const fn phase_correlation(&self) -> f32 {
        self.smoothed_phase_correlation as f32
    }
}
