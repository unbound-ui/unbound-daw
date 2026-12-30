use std::f64::consts::TAU;

use crate::numeric_stability::sanitize_and_flush_f64;
use crate::smoother::flush_denormal;

pub const DISPERSION_STAGES: usize = 4;
pub const MAX_DISPERSION_COEFF: f64 = 0.72;
const DC_BLOCKER_CUTOFF_HZ: f64 = 3.0;

#[derive(Debug, Clone, Copy, Default)]
struct DispersionStage {
    prev_in: f64,
    prev_out: f64,
}

impl DispersionStage {
    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let y = coeff * input + self.prev_in - coeff * self.prev_out;
        let y_clean = sanitize_and_flush_f64(y);
        self.prev_in = flush_denormal(input);
        self.prev_out = y_clean;
        y_clean
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct WaveguideLoopFilter {
    sample_rate: f64,
    lp_coeff: f64,
    loop_gain: f64,
    lp_state: f64,
    dispersion_coeff: f64,
    dispersion_active: bool,
    dispersion_stages: [DispersionStage; DISPERSION_STAGES],
    dc_r: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
}

impl WaveguideLoopFilter {
    pub fn new(sample_rate: f64) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        let dc_r = compute_dc_r(sr);
        Self {
            sample_rate: sr,
            lp_coeff: 0.15,
            loop_gain: 0.996,
            lp_state: 0.0,
            dispersion_coeff: 0.0,
            dispersion_active: false,
            dispersion_stages: [DispersionStage::default(); DISPERSION_STAGES],
            dc_r,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        self.sample_rate = sr;
        self.dc_r = compute_dc_r(sr);
    }

    pub fn reset(&mut self) {
        self.lp_state = 0.0;
        for stage in &mut self.dispersion_stages {
            stage.reset();
        }
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
    }

    pub fn configure(
        &mut self,
        freq_hz: f64,
        damping: f64,
        brightness: f64,
        dispersion: f64,
        decay_secs: f64,
    ) {
        let f0 = if freq_hz.is_finite() {
            freq_hz.clamp(16.0, self.sample_rate * 0.42)
        } else {
            440.0
        };
        let damp = if damping.is_finite() {
            damping.clamp(0.0, 1.0)
        } else {
            0.25
        };
        let bright = if brightness.is_finite() {
            brightness.clamp(0.0, 1.0)
        } else {
            0.75
        };
        let disp = if dispersion.is_finite() {
            dispersion.clamp(0.0, MAX_DISPERSION_COEFF)
        } else {
            0.0
        };
        let t60 = if decay_secs.is_finite() {
            decay_secs.clamp(0.02, 20.0)
        } else {
            2.5
        };

        let min_cutoff = (f0 * 2.5).clamp(1_200.0, self.sample_rate * 0.42);
        let max_cutoff = (self.sample_rate * 0.44).max(min_cutoff);
        let tone_norm = (bright * (1.0 - 0.65 * damp)).clamp(0.0, 1.0);
        let cutoff_hz = min_cutoff * (max_cutoff / min_cutoff).powf(tone_norm);
        let lp_b = (-TAU * cutoff_hz / self.sample_rate).exp().clamp(0.0, 0.88);
        self.lp_coeff = lp_b;

        let omega = TAU * f0 / self.sample_rate;
        let lp_mag_at_f0 = (1.0 - lp_b)
            / (1.0 - 2.0 * lp_b * omega.cos() + lp_b * lp_b)
                .max(1e-12)
                .sqrt();
        let target_period_gain = 10.0_f64.powf(-3.0 / (f0 * t60).max(1.0));
        let compensated_gain = (target_period_gain / lp_mag_at_f0.max(0.25)).clamp(0.5, 0.9997);
        self.loop_gain = compensated_gain.min(0.9997);

        self.dispersion_active = disp > 1e-4;
        self.dispersion_coeff = if self.dispersion_active { disp } else { 0.0 };
    }

    pub fn phase_delay_samples(&self, freq_hz: f64) -> f64 {
        let f0 = if freq_hz.is_finite() {
            freq_hz.clamp(16.0, self.sample_rate * 0.42)
        } else {
            440.0
        };
        let omega = TAU * f0 / self.sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();

        let lp_phase = -(self.lp_coeff * sin_w).atan2(1.0 - self.lp_coeff * cos_w);
        let lp_delay = -lp_phase / omega;

        let disp_delay = if self.dispersion_active {
            let a = self.dispersion_coeff;
            let num_phase = (-sin_w).atan2(a + cos_w);
            let den_phase = (-a * sin_w).atan2(1.0 + a * cos_w);
            let stage_phase = num_phase - den_phase;
            (DISPERSION_STAGES as f64) * (-stage_phase / omega)
        } else {
            0.0
        };

        let dc_num_phase = sin_w.atan2(1.0 - cos_w);
        let dc_den_phase = (self.dc_r * sin_w).atan2(1.0 - self.dc_r * cos_w);
        let dc_phase = dc_num_phase - dc_den_phase;
        let dc_delay = -dc_phase / omega;

        sanitize_and_flush_f64(lp_delay + disp_delay + dc_delay)
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_and_flush_f64(input);
        let lp = (1.0 - self.lp_coeff) * x + self.lp_coeff * self.lp_state;
        self.lp_state = sanitize_and_flush_f64(lp);
        let mut sig = self.lp_state * self.loop_gain;

        if self.dispersion_active {
            for stage in &mut self.dispersion_stages {
                sig = stage.process(sig, self.dispersion_coeff);
            }
        }

        let dc_out = sig - self.dc_prev_in + self.dc_r * self.dc_prev_out;
        let dc_clean = sanitize_and_flush_f64(dc_out);
        self.dc_prev_in = flush_denormal(sig);
        self.dc_prev_out = dc_clean;
        dc_clean
    }
}

fn compute_dc_r(sample_rate: f64) -> f64 {
    (1.0 - TAU * DC_BLOCKER_CUTOFF_HZ / sample_rate.max(8_000.0)).clamp(0.990, 0.9999)
}
