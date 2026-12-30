use std::f64::consts::{PI, TAU};

use crate::DeterministicRng;
use crate::numeric_stability::sanitize_and_flush_f64;
use crate::smoother::flush_denormal;

const PLUCK_COMB_BUFFER_LEN: usize = 512;
const PLUCK_COMB_MASK: usize = PLUCK_COMB_BUFFER_LEN - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaveguideExciterKind {
    #[default]
    Pluck,
    Bow,
    BlownReed,
}

#[derive(Debug, Clone, Copy)]
pub struct ExciterParams {
    pub kind: WaveguideExciterKind,
    pub position: f64,
    pub hardness: f64,
    pub bow_pressure: f64,
    pub bow_velocity: f64,
    pub breath_pressure: f64,
    pub breath_noise: f64,
    pub note_pressure: f64,
    pub note_timbre: f64,
}

#[derive(Debug, Clone)]
pub struct WaveguideExciter {
    sample_rate: f64,
    pluck_remaining: usize,
    pluck_total: usize,
    pluck_velocity: f64,
    pluck_lp_state: f64,
    pluck_comb_buf: [f64; PLUCK_COMB_BUFFER_LEN],
    pluck_comb_pos: usize,
    pluck_comb_delay: usize,
    bow_env: f64,
    reed_env: f64,
    reed_noise_lp: f64,
    last_energy: f64,
}

impl WaveguideExciter {
    pub fn new(sample_rate: f64) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        Self {
            sample_rate: sr,
            pluck_remaining: 0,
            pluck_total: 1,
            pluck_velocity: 0.0,
            pluck_lp_state: 0.0,
            pluck_comb_buf: [0.0; PLUCK_COMB_BUFFER_LEN],
            pluck_comb_pos: 0,
            pluck_comb_delay: 8,
            bow_env: 0.0,
            reed_env: 0.0,
            reed_noise_lp: 0.0,
            last_energy: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
    }

    pub fn reset(&mut self) {
        self.pluck_remaining = 0;
        self.pluck_total = 1;
        self.pluck_velocity = 0.0;
        self.pluck_lp_state = 0.0;
        self.pluck_comb_buf.fill(0.0);
        self.pluck_comb_pos = 0;
        self.bow_env = 0.0;
        self.reed_env = 0.0;
        self.reed_noise_lp = 0.0;
        self.last_energy = 0.0;
    }

    pub fn trigger(
        &mut self,
        freq_hz: f64,
        velocity: f64,
        position: f64,
        kind: WaveguideExciterKind,
    ) {
        let safe_vel = if velocity.is_finite() {
            velocity.clamp(0.01, 1.0)
        } else {
            0.8
        };
        let safe_freq = if freq_hz.is_finite() {
            freq_hz.clamp(20.0, self.sample_rate * 0.42)
        } else {
            440.0
        };
        let safe_pos = if position.is_finite() {
            position.clamp(0.05, 0.95)
        } else {
            0.25
        };

        self.pluck_velocity = safe_vel;
        self.pluck_lp_state = 0.0;
        self.pluck_comb_buf.fill(0.0);
        self.pluck_comb_pos = 0;

        let period_samples = (self.sample_rate / safe_freq).clamp(4.0, 2048.0);
        let comb_delay =
            ((period_samples * safe_pos).round() as usize).clamp(1, PLUCK_COMB_BUFFER_LEN - 2);
        self.pluck_comb_delay = comb_delay;

        match kind {
            WaveguideExciterKind::Pluck => {
                let burst_len = (period_samples * 1.15)
                    .round()
                    .clamp(16.0, self.sample_rate * 0.018) as usize;
                self.pluck_total = burst_len.max(1);
                self.pluck_remaining = self.pluck_total;
            }
            WaveguideExciterKind::Bow | WaveguideExciterKind::BlownReed => {
                self.pluck_total = 1;
                self.pluck_remaining = 0;
            }
        }
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        waveguide_feedback: f64,
        gate: bool,
        params: &ExciterParams,
        rng: &mut DeterministicRng,
    ) -> f64 {
        let fb = sanitize_and_flush_f64(waveguide_feedback);
        let out = match params.kind {
            WaveguideExciterKind::Pluck => self.process_pluck(fb, params, rng),
            WaveguideExciterKind::Bow => self.process_bow(fb, gate, params, rng),
            WaveguideExciterKind::BlownReed => self.process_blown_reed(fb, gate, params, rng),
        };
        let clean = sanitize_and_flush_f64(out);
        self.last_energy = flush_denormal(self.last_energy * 0.995 + clean.abs() * 0.005);
        clean
    }

    pub const fn energy(&self) -> f64 {
        self.last_energy
    }

    #[inline]
    fn process_pluck(
        &mut self,
        fb: f64,
        params: &ExciterParams,
        rng: &mut DeterministicRng,
    ) -> f64 {
        if self.pluck_remaining == 0 {
            return fb;
        }
        let elapsed = self.pluck_total.saturating_sub(self.pluck_remaining);
        self.pluck_remaining -= 1;

        let phase = (elapsed as f64) / (self.pluck_total.max(1) as f64);
        let window = (PI * phase).sin().max(0.0);
        let noise = rng.next_f64_bipolar();
        let impulse_body = 0.72 * noise + 0.28 * (TAU * phase).sin();
        let raw_exc = impulse_body * window * self.pluck_velocity;

        let hardness = (params.hardness * 0.7 + params.note_timbre * 0.3).clamp(0.0, 1.0);
        let cutoff = 800.0 * (16_000.0_f64 / 800.0).powf(hardness);
        let alpha = (1.0 - (-TAU * cutoff / self.sample_rate).exp()).clamp(0.01, 1.0);
        self.pluck_lp_state =
            flush_denormal(self.pluck_lp_state + alpha * (raw_exc - self.pluck_lp_state));

        if let Some(slot) = self.pluck_comb_buf.get_mut(self.pluck_comb_pos) {
            *slot = self.pluck_lp_state;
        }
        let delayed_idx = self.pluck_comb_pos.wrapping_sub(self.pluck_comb_delay) & PLUCK_COMB_MASK;
        let delayed = self.pluck_comb_buf.get(delayed_idx).copied().unwrap_or(0.0);
        self.pluck_comb_pos = (self.pluck_comb_pos + 1) & PLUCK_COMB_MASK;

        let shaped = (self.pluck_lp_state - 0.85 * delayed) * 0.65;
        fb + shaped
    }

    #[inline]
    fn process_bow(
        &mut self,
        fb: f64,
        gate: bool,
        params: &ExciterParams,
        rng: &mut DeterministicRng,
    ) -> f64 {
        let target_env = if gate { 1.0 } else { 0.0 };
        let tau_secs = if gate { 0.035 } else { 0.025 };
        let coeff = (1.0 - (-1.0 / (tau_secs * self.sample_rate)).exp()).clamp(1e-5, 1.0);
        self.bow_env = flush_denormal(self.bow_env + (target_env - self.bow_env) * coeff);

        if self.bow_env < 1e-6 {
            return fb;
        }

        let pressure = (params.bow_pressure * 0.7 + params.note_pressure * 0.3).clamp(0.05, 1.0);
        let bow_vel =
            (0.08 + 0.55 * params.bow_velocity) * self.pluck_velocity.max(0.25) * self.bow_env;
        let pos_coupling =
            (0.4 + 0.6 * (PI * params.position.clamp(0.05, 0.95)).sin()).clamp(0.2, 1.0);

        let delta_v = bow_vel - fb;
        let mu = friedlander_keller_friction(delta_v);
        let rosin_noise = rng.next_f64_bipolar() * 0.008 * pressure * self.bow_env;
        let friction_force = delta_v.signum() * mu * pressure * pos_coupling * 0.42;
        let excited = fb + friction_force * self.bow_env + rosin_noise;
        (excited * 0.92).tanh() / 0.92
    }

    #[inline]
    fn process_blown_reed(
        &mut self,
        fb: f64,
        gate: bool,
        params: &ExciterParams,
        rng: &mut DeterministicRng,
    ) -> f64 {
        let target_env = if gate { 1.0 } else { 0.0 };
        let tau_secs = if gate { 0.028 } else { 0.022 };
        let coeff = (1.0 - (-1.0 / (tau_secs * self.sample_rate)).exp()).clamp(1e-5, 1.0);
        self.reed_env = flush_denormal(self.reed_env + (target_env - self.reed_env) * coeff);

        if self.reed_env < 1e-6 {
            return fb;
        }

        let raw_noise = rng.next_f64_bipolar();
        self.reed_noise_lp =
            flush_denormal(self.reed_noise_lp + 0.25 * (raw_noise - self.reed_noise_lp));
        let breath_amp = (params.breath_pressure * 0.65 + params.note_pressure * 0.35)
            .clamp(0.1, 1.0)
            * self.pluck_velocity.max(0.25)
            * self.reed_env;
        let noise_term =
            self.reed_noise_lp * params.breath_noise.clamp(0.0, 1.0) * 0.14 * breath_amp;
        let p_mouth = (breath_amp * 0.65 + noise_term).clamp(0.0, 1.2);

        let delta_p = p_mouth - fb;
        let reflection = reed_reflection(delta_p, params.hardness, params.note_timbre);
        let outgoing = reflection * fb + (1.0 - reflection) * p_mouth * 0.45 + noise_term;
        (outgoing * 0.95).tanh() / 0.95
    }
}

#[inline]
pub fn friedlander_keller_friction(delta_v: f64) -> f64 {
    let dv = if delta_v.is_finite() {
        delta_v.abs()
    } else {
        0.0
    };
    let mu_d = 0.25_f64;
    let mu_s = 0.85_f64;
    let v0 = 0.18_f64;
    mu_d + (mu_s - mu_d) / (1.0 + dv / v0)
}

#[inline]
pub fn reed_reflection(delta_p: f64, stiffness: f64, timbre: f64) -> f64 {
    let dp = if delta_p.is_finite() { delta_p } else { 0.0 };
    let slope = 0.55 + 0.35 * (stiffness * 0.7 + timbre * 0.3).clamp(0.0, 1.0);
    let offset = 0.25;
    (slope * dp + offset).tanh().clamp(-1.0, 1.0)
}
