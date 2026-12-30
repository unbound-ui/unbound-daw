use std::f64::consts::{PI, TAU};

use super::config::{
    BrickwallLimiterConfig, LIMITER_LOOKAHEAD_MAX_SAMPLES, db_to_linear, linear_to_db, sanitize_f64,
};
use super::error::FoleyDspError;

const TP_FIR_TAPS: usize = 12;
const TP_PHASES: usize = 4;
const LIMITER_AUDIO_DELAY_CAP: usize = LIMITER_LOOKAHEAD_MAX_SAMPLES + 16;
const LIMITER_SAFETY_MARGIN_DB: f64 = 0.03;

#[derive(Debug, Clone)]
pub(crate) struct TruePeakDetector4x {
    taps: [[f64; TP_FIR_TAPS]; TP_PHASES],
    hist_l: [f64; TP_FIR_TAPS],
    hist_r: [f64; TP_FIR_TAPS],
    pos: usize,
}

impl TruePeakDetector4x {
    pub(crate) fn new() -> Self {
        let mut taps = [[0.0_f64; TP_FIR_TAPS]; TP_PHASES];
        for (phase_idx, phase_taps) in taps.iter_mut().enumerate() {
            let delta = (phase_idx as f64) * 0.25;
            let mut sum = 0.0_f64;
            for (k, slot) in phase_taps.iter_mut().enumerate() {
                let t = (k as f64 - 5.0) - delta;
                let sinc = if t.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * t).sin() / (PI * t)
                };
                let u = ((t + 6.0) / (TP_FIR_TAPS as f64)).clamp(0.0, 1.0);
                let window = 0.42 - 0.5 * (TAU * u).cos() + 0.08 * (2.0 * TAU * u).cos();
                let coeff = sinc * window;
                *slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                let inv = 1.0 / sum;
                for slot in phase_taps.iter_mut() {
                    *slot *= inv;
                }
            }
        }
        Self {
            taps,
            hist_l: [0.0; TP_FIR_TAPS],
            hist_r: [0.0; TP_FIR_TAPS],
            pos: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.hist_l.fill(0.0);
        self.hist_r.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, in_l: f64, in_r: f64) -> f64 {
        let xl = sanitize_f64(in_l);
        let xr = sanitize_f64(in_r);
        self.hist_l[self.pos] = xl;
        self.hist_r[self.pos] = xr;

        let mut max_tp = 0.0_f64;
        for phase_taps in &self.taps {
            let mut acc_l = 0.0_f64;
            let mut acc_r = 0.0_f64;
            for (k, &coeff) in phase_taps.iter().enumerate() {
                let idx = (self.pos + TP_FIR_TAPS - k) % TP_FIR_TAPS;
                acc_l += coeff * self.hist_l[idx];
                acc_r += coeff * self.hist_r[idx];
            }
            max_tp = max_tp.max(acc_l.abs()).max(acc_r.abs());
        }

        self.pos = (self.pos + 1) % TP_FIR_TAPS;
        sanitize_f64(max_tp)
    }
}

pub fn measure_stereo_true_peak_dbtp(left: &[f32], right: &[f32]) -> f64 {
    let mut detector = TruePeakDetector4x::new();
    let len = left.len().min(right.len());
    let mut peak = 0.0_f64;
    for i in 0..len {
        let tp = detector.process_sample(left[i] as f64, right[i] as f64);
        peak = peak.max(tp);
    }
    for _ in 0..TP_FIR_TAPS {
        let tp = detector.process_sample(0.0, 0.0);
        peak = peak.max(tp);
    }
    linear_to_db(peak)
}

#[derive(Debug, Clone)]
pub struct TruePeakBrickwallLimiter {
    sample_rate_hz: f64,
    config: BrickwallLimiterConfig,
    ceiling_linear: f64,
    lookahead_samples: usize,
    audio_delay_samples: usize,
    release_coeff: f64,
    release_gain: f64,
    detector: TruePeakDetector4x,
    delay_l: [f64; LIMITER_AUDIO_DELAY_CAP],
    delay_r: [f64; LIMITER_AUDIO_DELAY_CAP],
    delay_pos: usize,
    min_buf: [f64; LIMITER_LOOKAHEAD_MAX_SAMPLES],
    avg_buf: [f64; LIMITER_LOOKAHEAD_MAX_SAMPLES],
    win_pos: usize,
}

impl TruePeakBrickwallLimiter {
    pub fn new(config: BrickwallLimiterConfig, sample_rate_hz: f64) -> Result<Self, FoleyDspError> {
        config.validate(sample_rate_hz)?;
        let lookahead_samples = ((config.lookahead_ms * 0.001 * sample_rate_hz).round() as usize)
            .clamp(1, LIMITER_LOOKAHEAD_MAX_SAMPLES);
        let release_samples = (config.release_ms * 0.001 * sample_rate_hz).max(1.0);
        let release_coeff = (-1.0 / release_samples).exp();
        Ok(Self {
            sample_rate_hz,
            config,
            ceiling_linear: db_to_linear(config.ceiling_dbtp - LIMITER_SAFETY_MARGIN_DB),
            lookahead_samples,
            audio_delay_samples: lookahead_samples + 4,
            release_coeff,
            release_gain: 1.0,
            detector: TruePeakDetector4x::new(),
            delay_l: [0.0; LIMITER_AUDIO_DELAY_CAP],
            delay_r: [0.0; LIMITER_AUDIO_DELAY_CAP],
            delay_pos: 0,
            min_buf: [1.0; LIMITER_LOOKAHEAD_MAX_SAMPLES],
            avg_buf: [1.0; LIMITER_LOOKAHEAD_MAX_SAMPLES],
            win_pos: 0,
        })
    }

    pub fn set_config(&mut self, config: BrickwallLimiterConfig) -> Result<(), FoleyDspError> {
        config.validate(self.sample_rate_hz)?;
        let new_lookahead = ((config.lookahead_ms * 0.001 * self.sample_rate_hz).round() as usize)
            .clamp(1, LIMITER_LOOKAHEAD_MAX_SAMPLES);
        if new_lookahead != self.lookahead_samples {
            self.lookahead_samples = new_lookahead;
            self.audio_delay_samples = new_lookahead + 4;
            self.min_buf.fill(1.0);
            self.avg_buf.fill(1.0);
            self.win_pos = 0;
        }
        let release_samples = (config.release_ms * 0.001 * self.sample_rate_hz).max(1.0);
        self.release_coeff = (-1.0 / release_samples).exp();
        self.ceiling_linear = db_to_linear(config.ceiling_dbtp - LIMITER_SAFETY_MARGIN_DB);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.release_gain = 1.0;
        self.detector.reset();
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_pos = 0;
        self.min_buf.fill(1.0);
        self.avg_buf.fill(1.0);
        self.win_pos = 0;
    }

    pub const fn latency_samples(&self) -> usize {
        if self.config.enabled {
            self.audio_delay_samples
        } else {
            0
        }
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64, f64) {
        let xl = sanitize_f64(in_l);
        let xr = sanitize_f64(in_r);
        if !self.config.enabled {
            return (xl, xr, 0.0);
        }

        let tp = self.detector.process_sample(xl, xr);
        let req_gain = if tp > self.ceiling_linear {
            (self.ceiling_linear / tp).clamp(1e-6, 1.0)
        } else {
            1.0
        };

        if req_gain < self.release_gain {
            self.release_gain = req_gain;
        } else {
            self.release_gain = req_gain + (self.release_gain - req_gain) * self.release_coeff;
        }

        let len = self.lookahead_samples;
        self.min_buf[self.win_pos] = self.release_gain;
        let mut win_min = 1.0_f64;
        for &g in &self.min_buf[..len] {
            if g < win_min {
                win_min = g;
            }
        }

        self.avg_buf[self.win_pos] = win_min;
        let mut sum = 0.0_f64;
        for &g in &self.avg_buf[..len] {
            sum += g;
        }
        let smooth_gain = (sum / (len as f64)).clamp(1e-6, 1.0);
        self.win_pos = (self.win_pos + 1) % len;

        self.delay_l[self.delay_pos] = xl;
        self.delay_r[self.delay_pos] = xr;
        let read_idx = (self.delay_pos + LIMITER_AUDIO_DELAY_CAP - self.audio_delay_samples)
            % LIMITER_AUDIO_DELAY_CAP;
        let del_l = self.delay_l[read_idx];
        let del_r = self.delay_r[read_idx];
        self.delay_pos = (self.delay_pos + 1) % LIMITER_AUDIO_DELAY_CAP;

        let out_l = sanitize_f64(del_l * smooth_gain);
        let out_r = sanitize_f64(del_r * smooth_gain);
        let gr_db = (-linear_to_db(smooth_gain)).max(0.0);
        (out_l, out_r, gr_db)
    }
}
