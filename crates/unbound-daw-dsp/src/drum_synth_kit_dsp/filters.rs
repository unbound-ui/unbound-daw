use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::{MAX_CHOKE_FADE_MS, MIN_CHOKE_FADE_MS};

#[derive(Debug, Clone, Copy)]
pub(crate) struct SvfOutput {
    pub low: f64,
    pub band: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadSvf {
    ic1eq: f64,
    ic2eq: f64,
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl BiquadSvf {
    pub(crate) fn new(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let mut filter = Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            g: 0.1,
            k: 1.0,
            a1: 0.5,
            a2: 0.1,
            a3: 0.01,
        };
        filter.set_params(sample_rate, cutoff_hz, q);
        filter
    }

    pub(crate) fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    pub(crate) fn set_params(&mut self, sample_rate: f64, cutoff_hz: f64, q: f64) {
        let sr = sample_rate.max(8000.0);
        let max_cutoff = sr * 0.44;
        let clamped_cutoff = cutoff_hz.clamp(20.0, max_cutoff);
        let clamped_q = q.clamp(0.5, 16.0);
        self.g = (PI * clamped_cutoff / sr).tan();
        self.k = 1.0 / clamped_q;
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64) -> SvfOutput {
        let v3 = input - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        let low = flush_denormal(v2);
        let band = flush_denormal(v1);
        let high = flush_denormal(input - self.k * v1 - v2);
        SvfOutput { low, band, high }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadTransientShaper {
    env_fast: f64,
    env_slow: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    slow_attack_coeff: f64,
    slow_release_coeff: f64,
}

impl PadTransientShaper {
    pub fn new(sample_rate: f32) -> Self {
        let sr = f64::from(if sample_rate.is_finite() {
            sample_rate.max(8000.0)
        } else {
            48_000.0
        });
        Self {
            env_fast: 0.0,
            env_slow: 0.0,
            fast_attack_coeff: one_pole_coeff(0.5, sr),
            fast_release_coeff: one_pole_coeff(24.0, sr),
            slow_attack_coeff: one_pole_coeff(16.0, sr),
            slow_release_coeff: one_pole_coeff(110.0, sr),
        }
    }

    pub fn reset(&mut self) {
        self.env_fast = 0.0;
        self.env_slow = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, attack_amt: f64, sustain_amt: f64) -> f64 {
        let rect = input.abs();
        let fast_c = if rect > self.env_fast {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_c = if rect > self.env_slow {
            self.slow_attack_coeff
        } else {
            self.slow_release_coeff
        };
        self.env_fast = flush_denormal(self.env_fast + fast_c * (rect - self.env_fast));
        self.env_slow = flush_denormal(self.env_slow + slow_c * (rect - self.env_slow));

        let atk = attack_amt.clamp(-1.0, 1.0);
        let sus = sustain_amt.clamp(-1.0, 1.0);
        let transient_delta = (self.env_fast - self.env_slow).max(0.0);
        let sustain_delta = (self.env_slow - self.env_fast).max(0.0);
        let gain = (1.0 + atk * transient_delta * 4.5 + sus * sustain_delta * 4.5).clamp(0.15, 3.5);
        flush_denormal(input * gain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroClickChokeGate {
    fade_frames: usize,
    cursor: usize,
    choking: bool,
    finished: bool,
}

impl ZeroClickChokeGate {
    pub fn new(sample_rate: f32, fade_ms: f32) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.max(8000.0)
        } else {
            48_000.0
        };
        let clamped_ms = if fade_ms.is_finite() {
            fade_ms.clamp(MIN_CHOKE_FADE_MS, MAX_CHOKE_FADE_MS)
        } else {
            3.0
        };
        let frames = ((f64::from(sr) * f64::from(clamped_ms) * 0.001).round() as usize).max(16);
        Self {
            fade_frames: frames,
            cursor: 0,
            choking: false,
            finished: false,
        }
    }

    pub fn reset(&mut self) {
        self.cursor = 0;
        self.choking = false;
        self.finished = false;
    }

    pub fn trigger_choke(&mut self) {
        if !self.choking && !self.finished {
            self.choking = true;
            self.cursor = 0;
        }
    }

    pub const fn is_choking(&self) -> bool {
        self.choking
    }

    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    pub const fn fade_frames(&self) -> usize {
        self.fade_frames
    }

    #[inline]
    pub fn next_gain(&mut self) -> f64 {
        if self.finished {
            return 0.0;
        }
        if !self.choking {
            return 1.0;
        }
        if self.cursor >= self.fade_frames {
            self.finished = true;
            self.choking = false;
            return 0.0;
        }
        let progress = (self.cursor as f64) / (self.fade_frames as f64);
        let gain = 0.5 * (1.0 + (PI * progress).cos());
        self.cursor += 1;
        if self.cursor >= self.fade_frames {
            self.finished = true;
            self.choking = false;
        }
        flush_denormal(gain)
    }
}

#[inline]
pub(crate) fn one_pole_coeff(tau_ms: f64, sample_rate: f64) -> f64 {
    let samples = (tau_ms.max(0.05) * 0.001 * sample_rate.max(8000.0)).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}

#[inline]
pub(crate) fn soft_clip_tanh(sample: f64, drive: f64) -> f64 {
    let d = drive.clamp(0.0, 1.0);
    if d <= 1e-6 {
        return sample;
    }
    let pre_gain = 1.0 + d * 4.0;
    let norm = pre_gain.tanh().max(1e-6);
    flush_denormal((sample * pre_gain).tanh() / norm)
}
