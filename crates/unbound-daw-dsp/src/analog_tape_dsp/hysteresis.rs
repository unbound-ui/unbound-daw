use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::config::TapeFormulaPhysics;
use super::error::sanitize_f64;

const LANGEVIN_SMALL_THRESHOLD: f64 = 1e-3;
const DENOM_GUARD_EPS: f64 = 1e-9;
const DC_BLOCKER_CUTOFF_HZ: f64 = 10.0;
const MAX_MAGNETIZATION_RATIO: f64 = 0.999;

#[inline]
pub fn langevin(x: f64) -> f64 {
    let ax = x.abs();
    if ax < LANGEVIN_SMALL_THRESHOLD {
        let x2 = x * x;
        x * ((1.0 / 3.0) + x2 * ((-1.0 / 45.0) + x2 * (2.0 / 945.0)))
    } else if ax > 20.0 {
        x.signum() - (1.0 / x)
    } else {
        (1.0 / x.tanh()) - (1.0 / x)
    }
}

#[inline]
pub fn langevin_derivative(x: f64) -> f64 {
    let ax = x.abs();
    if ax < LANGEVIN_SMALL_THRESHOLD {
        let x2 = x * x;
        (1.0 / 3.0) + x2 * ((-1.0 / 15.0) + x2 * (2.0 / 189.0))
    } else if ax > 20.0 {
        1.0 / (x * x)
    } else {
        let sinh_x = x.sinh();
        (1.0 / (x * x)) - (1.0 / (sinh_x * sinh_x))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct JilesAthertonCore {
    physics: TapeFormulaPhysics,
    bias_trim: f64,
    saturation_amount: f64,
    linear_gain_inv: f64,
    magnetization: f64,
    prev_h: f64,
    dc_x_prev: f64,
    dc_y_prev: f64,
    dc_coeff: f64,
}

impl JilesAthertonCore {
    pub fn new(
        internal_sample_rate_hz: f64,
        physics: TapeFormulaPhysics,
        bias_trim: f64,
        saturation_amount: f64,
    ) -> Self {
        let dc_coeff = compute_dc_blocker_coeff(internal_sample_rate_hz);
        let linear_gain_inv = compute_linear_gain_inv(&physics);
        let mut core = Self {
            physics,
            bias_trim,
            saturation_amount,
            linear_gain_inv,
            magnetization: 0.0,
            prev_h: 0.0,
            dc_x_prev: 0.0,
            dc_y_prev: 0.0,
            dc_coeff,
        };
        core.set_initial_bias_equilibrium();
        core
    }

    pub fn update_params(
        &mut self,
        internal_sample_rate_hz: f64,
        physics: TapeFormulaPhysics,
        bias_trim: f64,
        saturation_amount: f64,
    ) {
        self.dc_coeff = compute_dc_blocker_coeff(internal_sample_rate_hz);
        self.physics = physics;
        self.bias_trim = bias_trim;
        self.saturation_amount = saturation_amount;
        self.linear_gain_inv = compute_linear_gain_inv(&physics);
    }

    pub fn reset(&mut self) {
        self.magnetization = 0.0;
        self.prev_h = 0.0;
        self.dc_x_prev = 0.0;
        self.dc_y_prev = 0.0;
        self.set_initial_bias_equilibrium();
    }

    fn set_initial_bias_equilibrium(&mut self) {
        let bias_h = self.bias_trim * self.physics.bias_offset_scale;
        self.prev_h = bias_h;
        let m_eq =
            self.physics.saturation_ms * langevin(bias_h / self.physics.anhysteretic_scale_a);
        let limit = MAX_MAGNETIZATION_RATIO * self.physics.saturation_ms;
        self.magnetization = m_eq.clamp(-limit, limit);
        self.dc_x_prev = self.magnetization * self.linear_gain_inv;
        self.dc_y_prev = 0.0;
    }

    #[inline]
    fn dm_dh(&self, h: f64, m: f64, delta: f64) -> f64 {
        let ms = self.physics.saturation_ms;
        let a = self.physics.anhysteretic_scale_a;
        let alpha = self.physics.domain_coupling_alpha;
        let k = self.physics.coercivity_k;
        let c = self.physics.reversibility_c;

        let h_eff = h + alpha * m;
        let q = h_eff / a;
        let m_an = ms * langevin(q);
        let dm_an_dhe = (ms / a) * langevin_derivative(q);

        let diff = m_an - m;
        let delta_m = if delta * diff > 0.0 { 1.0 } else { 0.0 };

        let one_minus_c = 1.0 - c;
        let raw_denom = one_minus_c * delta * k - alpha * diff;
        let safe_denom = if raw_denom.abs() < DENOM_GUARD_EPS {
            if raw_denom >= 0.0 {
                DENOM_GUARD_EPS
            } else {
                -DENOM_GUARD_EPS
            }
        } else {
            raw_denom
        };

        let irrev = (one_minus_c * delta_m * diff) / safe_denom;
        let rev_denom = (1.0 - alpha * c * dm_an_dhe).max(0.1);
        let rev = (c * dm_an_dhe) / rev_denom;

        (irrev + rev).clamp(-8.0 * ms / a, 8.0 * ms / a)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let sat = self.saturation_amount.clamp(0.0, 1.0);
        if sat <= 1e-9 {
            return x;
        }

        let effective_drive = self.physics.drive_scale * (0.2 + 0.8 * sat);
        let bias_h = self.bias_trim * self.physics.bias_offset_scale;
        let h_target = x * effective_drive + bias_h;
        let dh = h_target - self.prev_h;
        let delta = if dh >= 0.0 { 1.0 } else { -1.0 };

        let limit = MAX_MAGNETIZATION_RATIO * self.physics.saturation_ms;
        let m0 = self.magnetization;
        let h0 = self.prev_h;

        let k1 = self.dm_dh(h0, m0, delta) * dh;
        let m_mid = (m0 + 0.5 * k1).clamp(-limit, limit);
        let h_mid = h0 + 0.5 * dh;
        let k2 = self.dm_dh(h_mid, m_mid, delta) * dh;

        let m_next = flush_denormal((m0 + k2).clamp(-limit, limit));
        self.magnetization = m_next;
        self.prev_h = flush_denormal(h_target);

        let normalized = m_next * (self.linear_gain_inv / effective_drive);
        let dc_out = flush_denormal(normalized - self.dc_x_prev + self.dc_coeff * self.dc_y_prev);
        self.dc_x_prev = normalized;
        self.dc_y_prev = dc_out;

        x * (1.0 - sat) + dc_out * sat
    }
}

fn compute_dc_blocker_coeff(sample_rate_hz: f64) -> f64 {
    let sr = sample_rate_hz.max(1.0);
    let r = (-2.0 * PI * DC_BLOCKER_CUTOFF_HZ / sr).exp();
    r.clamp(0.9, 0.99999)
}

fn compute_linear_gain_inv(physics: &TapeFormulaPhysics) -> f64 {
    let ms = physics.saturation_ms;
    let a = physics.anhysteretic_scale_a;
    let alpha = physics.domain_coupling_alpha;
    let c = physics.reversibility_c;
    let dm_an_zero = ms / (3.0 * a);
    let rev_slope = (c * dm_an_zero) / (1.0 - alpha * c * dm_an_zero).max(0.1);
    let effective_slope = rev_slope.max(0.05);
    1.0 / effective_slope
}
