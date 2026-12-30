use std::f64::consts::TAU;

use crate::{DeterministicRng, RenderSeed};

use super::config::{SubImpactSynthConfig, db_to_linear, sanitize_f64};
use super::error::FoleyDspError;
use super::transient_shaper::BiquadF64;

const SUB_DC_HPF_HZ: f64 = 20.0;
const SUB_CLICK_TAU_S: f64 = 0.0025;
const SUB_SILENCE_ENV: f64 = 1e-6;
const SUB_RNG_SALT: u64 = 0x51B1_4C7A_29D0_E3F1;

#[derive(Debug, Clone)]
pub struct SubImpactSynthesizer {
    sample_rate_hz: f64,
    config: SubImpactSynthConfig,
    active: bool,
    elapsed_samples: u64,
    phase: f64,
    velocity: f64,
    gain_linear: f64,
    rng: DeterministicRng,
    dc_hpf: BiquadF64,
}

impl SubImpactSynthesizer {
    pub fn new(
        config: SubImpactSynthConfig,
        sample_rate_hz: f64,
        seed: RenderSeed,
    ) -> Result<Self, FoleyDspError> {
        config.validate()?;
        Ok(Self {
            sample_rate_hz,
            config,
            active: false,
            elapsed_samples: 0,
            phase: 0.0,
            velocity: 0.0,
            gain_linear: db_to_linear(config.gain_db),
            rng: DeterministicRng::derive(seed, SUB_RNG_SALT),
            dc_hpf: BiquadF64::butterworth_highpass(SUB_DC_HPF_HZ, sample_rate_hz),
        })
    }

    pub fn set_config(&mut self, config: SubImpactSynthConfig) -> Result<(), FoleyDspError> {
        config.validate()?;
        self.config = config;
        self.gain_linear = db_to_linear(config.gain_db);
        Ok(())
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.active = false;
        self.elapsed_samples = 0;
        self.phase = 0.0;
        self.velocity = 0.0;
        self.rng = DeterministicRng::derive(seed, SUB_RNG_SALT);
        self.dc_hpf.reset();
    }

    pub fn trigger(&mut self, velocity: f64) {
        if !self.config.enabled || !velocity.is_finite() || velocity <= 0.0 {
            return;
        }
        self.active = true;
        self.elapsed_samples = 0;
        self.phase = 0.0;
        self.velocity = velocity.clamp(0.0, 1.0);
        self.dc_hpf.reset();
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        if !self.active || !self.config.enabled {
            return 0.0;
        }

        let t = (self.elapsed_samples as f64) / self.sample_rate_hz;
        let attack_s = (self.config.attack_ms * 0.001).max(1e-4);
        let decay_tau_s = (self.config.amp_decay_ms * 0.001).max(1e-4);
        let pitch_tau_s = (self.config.pitch_decay_ms * 0.001).max(1e-4);

        let env = if t < attack_s {
            t / attack_s
        } else {
            (-(t - attack_s) / decay_tau_s).exp()
        };

        if t >= attack_s && env < SUB_SILENCE_ENV {
            let tail = sanitize_f64(self.dc_hpf.process(0.0));
            self.elapsed_samples = self.elapsed_samples.saturating_add(1);
            if tail.abs() < 1e-7 {
                self.active = false;
                return 0.0;
            }
            return tail;
        }

        let freq = self.config.end_freq_hz
            + (self.config.start_freq_hz - self.config.end_freq_hz) * (-t / pitch_tau_s).exp();
        self.phase += TAU * freq / self.sample_rate_hz;
        if self.phase >= TAU {
            self.phase -= TAU;
        }

        let base = self.phase.sin();
        let shaped = if self.config.harmonic_drive > 1e-6 {
            let drive = self.config.harmonic_drive.clamp(0.0, 1.0);
            let alpha = 1.0 + drive * 4.0;
            let sat_odd = (alpha * base).tanh() / alpha.tanh();
            let second_harm = (2.0 * self.phase).sin() * (0.28 * drive);
            (sat_odd + second_harm) / (1.0 + 0.28 * drive)
        } else {
            base
        };

        let click = if self.config.click_mix > 1e-6 && t < 0.02 {
            let noise = self.rng.next_f64_bipolar();
            noise * (-t / SUB_CLICK_TAU_S).exp() * self.config.click_mix * 0.5
        } else {
            0.0
        };

        self.elapsed_samples = self.elapsed_samples.saturating_add(1);
        let raw = (shaped * env + click) * self.velocity * self.gain_linear;
        sanitize_f64(self.dc_hpf.process(raw))
    }
}
