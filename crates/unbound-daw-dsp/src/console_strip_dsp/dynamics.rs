use std::f64::consts::SQRT_2;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{ConsoleCompMode, DynamicsConfig, FetRatioStep};
use super::filters_eq::BiquadCoeffs;

#[derive(Debug, Clone, Copy)]
struct SidechainBiquad {
    z1: f64,
    z2: f64,
}

impl SidechainBiquad {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = flush_denormal(c.b0 * input + self.z1);
        self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicsProcessor {
    sample_rate_hz: f64,
    config: DynamicsConfig,
    sc_hpf_coeffs: BiquadCoeffs,
    sc_hpf_state: [SidechainBiquad; 2],
    vca_gr_db: f64,
    vca_auto_slow_db: f64,
    opt_fast_gr_db: f64,
    opt_slow_gr_db: f64,
    fet_gr_db: f64,
    gate_gr_db: f64,
    makeup_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    last_gr_db: f64,
    last_gate_gr_db: f64,
}

impl DynamicsProcessor {
    pub fn new(config: DynamicsConfig, sample_rate_hz: f64) -> Self {
        let sc_hpf_coeffs = BiquadCoeffs::second_order_highpass(
            config.sidechain_hpf_hz,
            1.0 / SQRT_2,
            sample_rate_hz,
        );
        Self {
            sample_rate_hz,
            config,
            sc_hpf_coeffs,
            sc_hpf_state: [SidechainBiquad::new(), SidechainBiquad::new()],
            vca_gr_db: 0.0,
            vca_auto_slow_db: 0.0,
            opt_fast_gr_db: 0.0,
            opt_slow_gr_db: 0.0,
            fet_gr_db: 0.0,
            gate_gr_db: 0.0,
            makeup_smoother: ParamSmoother::new(
                db_to_linear(config.makeup_gain_db),
                8.0,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(config.mix, 8.0, sample_rate_hz),
            last_gr_db: 0.0,
            last_gate_gr_db: 0.0,
        }
    }

    pub fn update(&mut self, config: DynamicsConfig) {
        self.config = config;
        self.sc_hpf_coeffs = BiquadCoeffs::second_order_highpass(
            config.sidechain_hpf_hz,
            1.0 / SQRT_2,
            self.sample_rate_hz,
        );
        self.makeup_smoother
            .set_target(db_to_linear(config.makeup_gain_db));
        self.mix_smoother.set_target(config.mix);
    }

    pub fn reset(&mut self) {
        self.sc_hpf_state[0].reset();
        self.sc_hpf_state[1].reset();
        self.vca_gr_db = 0.0;
        self.vca_auto_slow_db = 0.0;
        self.opt_fast_gr_db = 0.0;
        self.opt_slow_gr_db = 0.0;
        self.fet_gr_db = 0.0;
        self.gate_gr_db = 0.0;
        self.last_gr_db = 0.0;
        self.last_gate_gr_db = 0.0;
    }

    pub const fn last_gain_reduction_db(&self) -> f64 {
        self.last_gr_db
    }

    pub const fn last_gate_reduction_db(&self) -> f64 {
        self.last_gate_gr_db
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let makeup_lin = self.makeup_smoother.next();
        let mix = self.mix_smoother.next().clamp(0.0, 1.0);

        if !self.config.enabled && !self.config.gate_enabled {
            self.last_gr_db = 0.0;
            self.last_gate_gr_db = 0.0;
            return (left, right);
        }

        let (sc_l, sc_r) = if self.config.sidechain_hpf_enabled {
            (
                self.sc_hpf_state[0].process(left, self.sc_hpf_coeffs),
                self.sc_hpf_state[1].process(right, self.sc_hpf_coeffs),
            )
        } else {
            (left, right)
        };

        let det_lin = sc_l.abs().max(sc_r.abs());
        let det_db = linear_to_db(det_lin);

        let gate_att_db = if self.config.gate_enabled {
            self.step_gate(det_db)
        } else {
            self.gate_gr_db = 0.0;
            0.0
        };

        let comp_gr_db = if self.config.enabled {
            match self.config.mode {
                ConsoleCompMode::Vca => self.step_vca(det_db),
                ConsoleCompMode::Optical => self.step_optical(det_db),
                ConsoleCompMode::Fet => self.step_fet(det_db),
            }
        } else {
            0.0
        };

        self.last_gr_db = comp_gr_db;
        self.last_gate_gr_db = gate_att_db;

        let total_gain = db_to_linear(-(comp_gr_db + gate_att_db)) * makeup_lin;
        let mut wet_l = left * total_gain;
        let mut wet_r = right * total_gain;

        if self.config.enabled
            && matches!(self.config.mode, ConsoleCompMode::Fet)
            && matches!(self.config.fet_ratio, FetRatioStep::AllButtons)
        {
            wet_l = (wet_l * 1.15).tanh() / 1.15;
            wet_r = (wet_r * 1.15).tanh() / 1.15;
        }

        let out_l = flush_denormal(left * (1.0 - mix) + wet_l * mix);
        let out_r = flush_denormal(right * (1.0 - mix) + wet_r * mix);
        (out_l, out_r)
    }

    #[inline]
    fn step_gate(&mut self, det_db: f64) -> f64 {
        let target_att_db = if det_db >= self.config.gate_threshold_db {
            0.0
        } else {
            -self.config.gate_range_db
        };
        let tau_ms = if target_att_db < self.gate_gr_db {
            self.config.gate_attack_ms
        } else {
            self.config.gate_release_ms
        };
        let alpha = time_const_alpha(tau_ms, self.sample_rate_hz);
        self.gate_gr_db =
            flush_denormal(self.gate_gr_db + alpha * (target_att_db - self.gate_gr_db));
        self.gate_gr_db.max(0.0)
    }

    #[inline]
    fn step_vca(&mut self, det_db: f64) -> f64 {
        let target_gr_db = compute_gain_reduction_db(
            det_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );
        let attack_alpha = time_const_alpha(self.config.attack_ms, self.sample_rate_hz);
        if target_gr_db > self.vca_gr_db {
            self.vca_gr_db =
                flush_denormal(self.vca_gr_db + attack_alpha * (target_gr_db - self.vca_gr_db));
            if self.config.auto_release {
                let slow_attack = time_const_alpha(80.0, self.sample_rate_hz);
                self.vca_auto_slow_db = flush_denormal(
                    self.vca_auto_slow_db + slow_attack * (target_gr_db - self.vca_auto_slow_db),
                );
            }
        } else if self.config.auto_release {
            let fast_rel = time_const_alpha(65.0, self.sample_rate_hz);
            let slow_rel = time_const_alpha(self.config.release_ms.max(450.0), self.sample_rate_hz);
            self.vca_auto_slow_db = flush_denormal(
                self.vca_auto_slow_db + slow_rel * (target_gr_db - self.vca_auto_slow_db),
            );
            let floor = self.vca_auto_slow_db.min(self.vca_gr_db);
            let target = target_gr_db.max(floor * 0.65);
            self.vca_gr_db = flush_denormal(self.vca_gr_db + fast_rel * (target - self.vca_gr_db));
        } else {
            let release_alpha = time_const_alpha(self.config.release_ms, self.sample_rate_hz);
            self.vca_gr_db =
                flush_denormal(self.vca_gr_db + release_alpha * (target_gr_db - self.vca_gr_db));
        }
        self.vca_gr_db.max(0.0)
    }

    #[inline]
    fn step_optical(&mut self, det_db: f64) -> f64 {
        let opt_knee = self.config.knee_db.max(6.0);
        let opt_ratio = self.config.ratio.clamp(1.5, 10.0);
        let target_gr_db =
            compute_gain_reduction_db(det_db, self.config.threshold_db, opt_ratio, opt_knee);

        let eff_attack_ms = self.config.attack_ms.clamp(8.0, 20.0);
        let fast_attack_alpha = time_const_alpha(eff_attack_ms, self.sample_rate_hz);
        let slow_attack_alpha = time_const_alpha(eff_attack_ms * 1.6, self.sample_rate_hz);
        let fast_release_alpha = time_const_alpha(60.0, self.sample_rate_hz);
        let slow_release_alpha =
            time_const_alpha(self.config.release_ms.max(900.0), self.sample_rate_hz);

        if target_gr_db > self.opt_fast_gr_db {
            self.opt_fast_gr_db = flush_denormal(
                self.opt_fast_gr_db + fast_attack_alpha * (target_gr_db - self.opt_fast_gr_db),
            );
        } else {
            self.opt_fast_gr_db = flush_denormal(
                self.opt_fast_gr_db + fast_release_alpha * (target_gr_db - self.opt_fast_gr_db),
            );
        }

        if target_gr_db > self.opt_slow_gr_db {
            self.opt_slow_gr_db = flush_denormal(
                self.opt_slow_gr_db + slow_attack_alpha * (target_gr_db - self.opt_slow_gr_db),
            );
        } else {
            self.opt_slow_gr_db = flush_denormal(
                self.opt_slow_gr_db + slow_release_alpha * (target_gr_db - self.opt_slow_gr_db),
            );
        }

        (0.5 * self.opt_fast_gr_db + 0.5 * self.opt_slow_gr_db).max(0.0)
    }

    #[inline]
    fn step_fet(&mut self, det_db: f64) -> f64 {
        let ratio = self.config.fet_ratio.effective_ratio();
        let fb_gain = (ratio - 1.0).max(0.0);
        let eff_attack_ms = self.config.attack_ms.clamp(0.02, 0.8);
        let eff_release_ms = if matches!(self.config.fet_ratio, FetRatioStep::AllButtons) {
            (self.config.release_ms * 0.75).max(30.0)
        } else {
            self.config.release_ms.clamp(40.0, 1_200.0)
        };

        let excess_db = det_db - self.config.threshold_db;
        let steady_target_gr = if excess_db > 0.0 {
            excess_db * (fb_gain / (1.0 + fb_gain))
        } else {
            0.0
        };

        if steady_target_gr > self.fet_gr_db {
            let alpha_a = time_const_alpha(eff_attack_ms, self.sample_rate_hz);
            let denom = 1.0 + alpha_a * fb_gain;
            let next_gr = (self.fet_gr_db + alpha_a * fb_gain * excess_db.max(0.0)) / denom;
            self.fet_gr_db = flush_denormal(next_gr.max(0.0));
        } else {
            let alpha_r = time_const_alpha(eff_release_ms, self.sample_rate_hz);
            self.fet_gr_db =
                flush_denormal(self.fet_gr_db + alpha_r * (steady_target_gr - self.fet_gr_db));
        }
        self.fet_gr_db.max(0.0)
    }
}

#[inline]
pub fn compute_gain_reduction_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    let slope = 1.0 - 1.0 / ratio.max(1.0);
    if knee_db <= 1e-6 {
        let over = input_db - threshold_db;
        if over > 0.0 { over * slope } else { 0.0 }
    } else {
        let half_knee = 0.5 * knee_db;
        let diff = input_db - threshold_db;
        if diff <= -half_knee {
            0.0
        } else if diff >= half_knee {
            diff * slope
        } else {
            let x = diff + half_knee;
            (x * x / (2.0 * knee_db)) * slope
        }
    }
}

#[inline]
fn time_const_alpha(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (tau_ms.max(0.01) * 0.001 * sample_rate_hz.max(1.0)).max(0.25);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}

#[inline]
fn linear_to_db(value: f64) -> f64 {
    20.0 * value.max(1e-6).log10()
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}
