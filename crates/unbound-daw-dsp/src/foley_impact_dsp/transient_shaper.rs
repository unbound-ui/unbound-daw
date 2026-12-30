use std::f64::consts::{SQRT_2, TAU};

use super::config::{MultibandTransientConfig, db_to_linear, sanitize_f64};
use super::error::FoleyDspError;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BiquadF64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadF64 {
    pub(crate) fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(crate) fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(crate) fn butterworth_allpass_2nd(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: 1.0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(crate) fn update_coefficients(&mut self, coeffs: Self) {
        self.b0 = coeffs.b0;
        self.b1 = coeffs.b1;
        self.b2 = coeffs.b2;
        self.a1 = coeffs.a1;
        self.a2 = coeffs.a2;
    }

    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = sanitize_f64(self.b0 * x + self.z1);
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4Stage {
    s1: BiquadF64,
    s2: BiquadF64,
}

impl Lr4Stage {
    fn lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let c = BiquadF64::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        Self { s1: c, s2: c }
    }

    fn highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let c = BiquadF64::butterworth_highpass(cutoff_hz, sample_rate_hz);
        Self { s1: c, s2: c }
    }

    fn update_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let c = BiquadF64::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        self.s1.update_coefficients(c);
        self.s2.update_coefficients(c);
    }

    fn update_highpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let c = BiquadF64::butterworth_highpass(cutoff_hz, sample_rate_hz);
        self.s1.update_coefficients(c);
        self.s2.update_coefficients(c);
    }

    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.s2.process(self.s1.process(input))
    }
}

#[derive(Debug, Clone, Copy)]
struct ThreeBandLr4Channel {
    low_lp: Lr4Stage,
    low_hp: Lr4Stage,
    low_allpass_hi: BiquadF64,
    high_lp: Lr4Stage,
    high_hp: Lr4Stage,
}

impl ThreeBandLr4Channel {
    fn new(low_hz: f64, high_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            low_lp: Lr4Stage::lowpass(low_hz, sample_rate_hz),
            low_hp: Lr4Stage::highpass(low_hz, sample_rate_hz),
            low_allpass_hi: BiquadF64::butterworth_allpass_2nd(high_hz, sample_rate_hz),
            high_lp: Lr4Stage::lowpass(high_hz, sample_rate_hz),
            high_hp: Lr4Stage::highpass(high_hz, sample_rate_hz),
        }
    }

    fn update(&mut self, low_hz: f64, high_hz: f64, sample_rate_hz: f64) {
        self.low_lp.update_lowpass(low_hz, sample_rate_hz);
        self.low_hp.update_highpass(low_hz, sample_rate_hz);
        self.low_allpass_hi
            .update_coefficients(BiquadF64::butterworth_allpass_2nd(high_hz, sample_rate_hz));
        self.high_lp.update_lowpass(high_hz, sample_rate_hz);
        self.high_hp.update_highpass(high_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.low_lp.reset();
        self.low_hp.reset();
        self.low_allpass_hi.reset();
        self.high_lp.reset();
        self.high_hp.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64, f64) {
        let low_raw = self.low_lp.process(input);
        let low = self.low_allpass_hi.process(low_raw);
        let upper = self.low_hp.process(input);
        let mid = self.high_lp.process(upper);
        let high = self.high_hp.process(upper);
        (low, mid, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct BandTransientDetector {
    fast_env: f64,
    slow_env: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    slow_attack_coeff: f64,
    slow_release_coeff: f64,
}

impl BandTransientDetector {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            fast_attack_coeff: one_pole_coeff(0.5, sample_rate_hz),
            fast_release_coeff: one_pole_coeff(15.0, sample_rate_hz),
            slow_attack_coeff: one_pole_coeff(25.0, sample_rate_hz),
            slow_release_coeff: one_pole_coeff(180.0, sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
    }

    #[inline]
    fn compute_gain(&mut self, level: f64, attack_db: f64, sustain_db: f64) -> f64 {
        let x = sanitize_f64(level.abs());
        let fast_c = if x > self.fast_env {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_c = if x > self.slow_env {
            self.slow_attack_coeff
        } else {
            self.slow_release_coeff
        };
        self.fast_env = sanitize_f64(self.fast_env + (x - self.fast_env) * fast_c);
        self.slow_env = sanitize_f64(self.slow_env + (x - self.slow_env) * slow_c);

        if attack_db.abs() < 1e-9 && sustain_db.abs() < 1e-9 {
            return 1.0;
        }

        const FLOOR: f64 = 1e-5;
        let fast_db = 20.0 * self.fast_env.max(FLOOR).log10();
        let slow_db = 20.0 * self.slow_env.max(FLOOR).log10();
        let diff_db = (fast_db - slow_db - 1.5).max(0.0);
        let attack_activity = (diff_db / 6.0).clamp(0.0, 1.0);
        let sustain_gate = ((slow_db + 60.0) / 24.0).clamp(0.0, 1.0);
        let sustain_activity = (1.0 - attack_activity) * sustain_gate;
        let gain_db =
            (attack_activity * attack_db + sustain_activity * sustain_db).clamp(-24.0, 24.0);
        db_to_linear(gain_db)
    }
}

#[inline]
fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}

#[derive(Debug, Clone)]
pub struct MultibandTransientShaper {
    sample_rate_hz: f64,
    config: MultibandTransientConfig,
    xover_l: ThreeBandLr4Channel,
    xover_r: ThreeBandLr4Channel,
    detectors: [BandTransientDetector; 3],
}

impl MultibandTransientShaper {
    pub fn new(
        config: MultibandTransientConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, FoleyDspError> {
        config.validate(sample_rate_hz)?;
        let det = BandTransientDetector::new(sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            config,
            xover_l: ThreeBandLr4Channel::new(
                config.low_crossover_hz,
                config.high_crossover_hz,
                sample_rate_hz,
            ),
            xover_r: ThreeBandLr4Channel::new(
                config.low_crossover_hz,
                config.high_crossover_hz,
                sample_rate_hz,
            ),
            detectors: [det, det, det],
        })
    }

    pub fn set_config(&mut self, config: MultibandTransientConfig) -> Result<(), FoleyDspError> {
        config.validate(self.sample_rate_hz)?;
        self.xover_l.update(
            config.low_crossover_hz,
            config.high_crossover_hz,
            self.sample_rate_hz,
        );
        self.xover_r.update(
            config.low_crossover_hz,
            config.high_crossover_hz,
            self.sample_rate_hz,
        );
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.xover_l.reset();
        self.xover_r.reset();
        for det in &mut self.detectors {
            det.reset();
        }
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let xl = sanitize_f64(in_l);
        let xr = sanitize_f64(in_r);
        if !self.config.enabled {
            return (xl, xr);
        }
        let (low_l, mid_l, high_l) = self.xover_l.split(xl);
        let (low_r, mid_r, high_r) = self.xover_r.split(xr);

        let low_gain = self.detectors[0].compute_gain(
            low_l.abs().max(low_r.abs()),
            self.config.low_attack_db,
            self.config.low_sustain_db,
        );
        let mid_gain = self.detectors[1].compute_gain(
            mid_l.abs().max(mid_r.abs()),
            self.config.mid_attack_db,
            self.config.mid_sustain_db,
        );
        let high_gain = self.detectors[2].compute_gain(
            high_l.abs().max(high_r.abs()),
            self.config.high_attack_db,
            self.config.high_sustain_db,
        );

        let out_l = sanitize_f64(low_l * low_gain + mid_l * mid_gain + high_l * high_gain);
        let out_r = sanitize_f64(low_r * low_gain + mid_r * mid_gain + high_r * high_gain);
        (out_l, out_r)
    }
}
