use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::config::CrosstalkConfig;
use super::filters_eq::BiquadCoeffs;

pub const CROSSTALK_HPF_HZ: f64 = 1_500.0;
pub const CROSSTALK_REF_FREQ_HZ: f64 = 10_000.0;
const TOLERANCE_SALT: u64 = 0x544F_4C45_5241_4E43;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelToleranceProfile {
    pub gain_linear: [f64; 2],
    pub eq_freq_scale: [[f64; 4]; 2],
}

impl ChannelToleranceProfile {
    pub const fn symmetric() -> Self {
        Self {
            gain_linear: [1.0, 1.0],
            eq_freq_scale: [[1.0; 4]; 2],
        }
    }

    pub fn derive(seed: u64, enabled: bool) -> Self {
        if !enabled {
            return Self::symmetric();
        }
        let mut rng = DeterministicRng::derive(RenderSeed::new(seed), TOLERANCE_SALT);
        let gain_l_db = rng.next_f64_bipolar() * 0.15;
        let gain_r_db = rng.next_f64_bipolar() * 0.15;
        let mut eq_freq_scale = [[1.0; 4]; 2];
        for ch in &mut eq_freq_scale {
            for band in ch {
                *band = 1.0 + rng.next_f64_bipolar() * 0.015;
            }
        }
        Self {
            gain_linear: [
                10.0_f64.powf(gain_l_db * 0.05),
                10.0_f64.powf(gain_r_db * 0.05),
            ],
            eq_freq_scale,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpfState {
    z1: f64,
}

impl OnePoleHpfState {
    const fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeffs: BiquadCoeffs) -> f64 {
        let out = flush_denormal(coeffs.b0 * input + self.z1);
        self.z1 = flush_denormal(coeffs.b1 * input - coeffs.a1 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BusCrosstalkProcessor {
    sample_rate_hz: f64,
    enabled: bool,
    coupling_gain: f64,
    hpf_coeffs: BiquadCoeffs,
    hpf_state: [OnePoleHpfState; 2],
}

impl BusCrosstalkProcessor {
    pub fn new(config: CrosstalkConfig, sample_rate_hz: f64) -> Self {
        let mut proc = Self {
            sample_rate_hz,
            enabled: config.enabled,
            coupling_gain: 0.0,
            hpf_coeffs: BiquadCoeffs::bypass(),
            hpf_state: [OnePoleHpfState::new(), OnePoleHpfState::new()],
        };
        proc.update(config);
        proc
    }

    pub fn update(&mut self, config: CrosstalkConfig) {
        self.enabled = config.enabled;
        self.hpf_coeffs = BiquadCoeffs::first_order_highpass(CROSSTALK_HPF_HZ, self.sample_rate_hz);
        let ref_freq = CROSSTALK_REF_FREQ_HZ.min(self.sample_rate_hz * 0.45);
        let hpf_mag_at_ref = self
            .hpf_coeffs
            .magnitude_squared(ref_freq, self.sample_rate_hz)
            .sqrt()
            .max(1e-6);
        let target_lin = 10.0_f64.powf(config.isolation_10khz_db * 0.05);
        self.coupling_gain = target_lin / hpf_mag_at_ref;
    }

    pub fn reset(&mut self) {
        self.hpf_state[0].reset();
        self.hpf_state[1].reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let hp_l = self.hpf_state[0].process(left, self.hpf_coeffs);
        let hp_r = self.hpf_state[1].process(right, self.hpf_coeffs);
        if !self.enabled {
            return (left, right);
        }
        let out_l = flush_denormal(left + self.coupling_gain * hp_r);
        let out_r = flush_denormal(right + self.coupling_gain * hp_l);
        (out_l, out_r)
    }
}
