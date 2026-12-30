use std::f64::consts::TAU;

use crate::DeterministicRng;
use crate::numeric_stability::sanitize_and_flush_f64;

pub const MIN_AUTO_CUTOFF_HZ: f64 = 120.0;
pub const MAX_AUTO_CUTOFF_HZ: f64 = 18_000.0;
pub const MIN_AUTO_GAIN: f64 = 0.05;
pub const MAX_AUTO_GAIN: f64 = 1.65;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackAutomationParams {
    pub gain_base: f64,
    pub gain_depth: f64,
    pub gain_rate_hz: f64,
    pub gain_phase_rad: f64,
    pub cutoff_base_hz: f64,
    pub cutoff_span_hz: f64,
    pub cutoff_rate_hz: f64,
    pub cutoff_phase_rad: f64,
    pub steep_step_period_samples: u64,
    pub steep_step_width_samples: u64,
    pub steep_step_boost: f64,
}

impl TrackAutomationParams {
    pub fn from_rng(rng: &mut DeterministicRng, track_index: usize) -> Self {
        let gain_base = 0.45 + rng.next_f64_unit() * 0.45;
        let gain_depth = 0.15 + rng.next_f64_unit() * 0.35;
        let gain_rate_hz = 0.25 + rng.next_f64_unit() * 7.75;
        let gain_phase_rad = rng.next_f64_unit() * TAU;

        let cutoff_base_hz = 320.0 + rng.next_f64_unit() * 4_200.0;
        let cutoff_span_hz = 200.0 + rng.next_f64_unit() * 6_500.0;
        let cutoff_rate_hz = 0.15 + rng.next_f64_unit() * 5.85;
        let cutoff_phase_rad = rng.next_f64_unit() * TAU;

        let steep_step_period_samples = 192 + ((track_index as u64) * 37) % 640;
        let steep_step_width_samples = 8 + ((track_index as u64) * 5) % 24;
        let steep_step_boost = 0.20 + rng.next_f64_unit() * 0.35;

        Self {
            gain_base,
            gain_depth,
            gain_rate_hz,
            gain_phase_rad,
            cutoff_base_hz,
            cutoff_span_hz,
            cutoff_rate_hz,
            cutoff_phase_rad,
            steep_step_period_samples,
            steep_step_width_samples,
            steep_step_boost,
        }
    }
}

#[inline]
pub fn evaluate_track_gain(
    params: &TrackAutomationParams,
    sample_index: u64,
    sample_rate_hz: f64,
    enable_sweep: bool,
) -> f64 {
    if !enable_sweep {
        return sanitize_and_flush_f64(params.gain_base).clamp(MIN_AUTO_GAIN, MAX_AUTO_GAIN);
    }

    let t = (sample_index as f64) / sample_rate_hz.max(1.0);
    let lfo = (TAU * params.gain_rate_hz * t + params.gain_phase_rad).sin();
    let period = params.steep_step_period_samples.max(2);
    let pos = sample_index % period;
    let ramp = if pos < params.steep_step_width_samples {
        let denom = params.steep_step_width_samples.max(1) as f64;
        (pos as f64) / denom
    } else if pos < params.steep_step_width_samples.saturating_mul(2) {
        let denom = params.steep_step_width_samples.max(1) as f64;
        1.0 - ((pos - params.steep_step_width_samples) as f64) / denom
    } else {
        0.0
    };

    let raw = params.gain_base + params.gain_depth * lfo + params.steep_step_boost * ramp;
    sanitize_and_flush_f64(raw).clamp(MIN_AUTO_GAIN, MAX_AUTO_GAIN)
}

#[inline]
pub fn evaluate_track_cutoff_hz(
    params: &TrackAutomationParams,
    sample_index: u64,
    sample_rate_hz: f64,
    enable_sweep: bool,
) -> f64 {
    let nyquist_cap = (sample_rate_hz * 0.44).clamp(MIN_AUTO_CUTOFF_HZ, MAX_AUTO_CUTOFF_HZ);
    if !enable_sweep {
        return sanitize_and_flush_f64(params.cutoff_base_hz)
            .clamp(MIN_AUTO_CUTOFF_HZ, nyquist_cap);
    }

    let t = (sample_index as f64) / sample_rate_hz.max(1.0);
    let mod_wave = 0.5 * (1.0 + (TAU * params.cutoff_rate_hz * t + params.cutoff_phase_rad).sin());
    let period = params.steep_step_period_samples.max(2);
    let pos = sample_index % period;
    let impulse_sweep = if pos < params.steep_step_width_samples {
        1.0
    } else {
        0.0
    };

    let raw =
        params.cutoff_base_hz + params.cutoff_span_hz * (0.75 * mod_wave + 0.25 * impulse_sweep);
    sanitize_and_flush_f64(raw).clamp(MIN_AUTO_CUTOFF_HZ, nyquist_cap)
}

#[inline]
pub fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let sr = sample_rate_hz.max(1.0);
    let clamped = sanitize_and_flush_f64(cutoff_hz).clamp(20.0, sr * 0.45);
    let coeff = 1.0 - (-TAU * clamped / sr).exp();
    sanitize_and_flush_f64(coeff).clamp(1e-5, 0.99)
}
