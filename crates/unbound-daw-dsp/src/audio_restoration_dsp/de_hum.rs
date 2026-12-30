use crate::audio_restoration_dsp::config::{
    DeHumConfig, MAX_HUM_HARMONICS, RestorationDspError, flush_denormal_f64, validate_sample_rate,
};
use std::f64::consts::PI;

const PROBE_COUNT: usize = 11;
const PROBE_BLOCK_FRAMES: usize = 4096;

#[derive(Debug, Clone, Copy)]
struct BiquadNotch {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    active: bool,
}

impl Default for BiquadNotch {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            active: false,
        }
    }
}

impl BiquadNotch {
    fn configure(&mut self, freq_hz: f64, q_factor: f64, sample_rate_hz: f64) {
        if !freq_hz.is_finite() || freq_hz <= 1.0 || freq_hz >= 0.48 * sample_rate_hz {
            self.active = false;
            return;
        }
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q_factor.max(1.0));
        let a0 = 1.0 + alpha;
        self.b0 = 1.0 / a0;
        self.b1 = (-2.0 * cos_w) / a0;
        self.b2 = 1.0 / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
        self.active = true;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process_sample(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let y = self.b0 * x + self.z1;
        let z1_next = self.b1 * x - self.a1 * y + self.z2;
        let z2_next = self.b2 * x - self.a2 * y;
        let (clean_z1, _) = flush_denormal_f64(if z1_next.is_finite() { z1_next } else { 0.0 });
        let (clean_z2, _) = flush_denormal_f64(if z2_next.is_finite() { z2_next } else { 0.0 });
        self.z1 = clean_z1;
        self.z2 = clean_z2;
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct GoertzelProbe {
    freq_hz: f64,
    coeff: f64,
    s1: f64,
    s2: f64,
}

impl GoertzelProbe {
    fn configure(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        self.freq_hz = freq_hz;
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        self.coeff = 2.0 * omega.cos();
        self.reset();
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline]
    fn push(&mut self, sample: f64) {
        let s0 = sample + self.coeff * self.s1 - self.s2;
        let (clean_s0, _) = flush_denormal_f64(if s0.is_finite() { s0 } else { 0.0 });
        self.s2 = self.s1;
        self.s1 = clean_s0;
    }

    fn power(&self) -> f64 {
        let p = self.s1 * self.s1 + self.s2 * self.s2 - self.coeff * self.s1 * self.s2;
        if p.is_finite() && p > 0.0 { p } else { 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct DeHumProcessor {
    sample_rate_hz: f64,
    config: DeHumConfig,
    detected_hz: f64,
    stages: [BiquadNotch; MAX_HUM_HARMONICS],
    probes: [GoertzelProbe; PROBE_COUNT],
    probe_samples: usize,
}

impl DeHumProcessor {
    pub fn new(sample_rate_hz: f64, config: DeHumConfig) -> Result<Self, RestorationDspError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let mut proc = Self {
            sample_rate_hz,
            detected_hz: config.fundamental_hz,
            config,
            stages: [BiquadNotch::default(); MAX_HUM_HARMONICS],
            probes: [GoertzelProbe::default(); PROBE_COUNT],
            probe_samples: 0,
        };
        proc.reconfigure_probes();
        proc.reconfigure_notches(proc.detected_hz);
        Ok(proc)
    }

    pub fn set_config(&mut self, config: DeHumConfig) -> Result<(), RestorationDspError> {
        config.validate()?;
        let fundamental_changed =
            (config.fundamental_hz - self.config.fundamental_hz).abs() > 1.0e-6;
        let drift_changed = (config.max_drift_hz - self.config.max_drift_hz).abs() > 1.0e-6;
        self.config = config;
        if fundamental_changed || drift_changed {
            self.detected_hz = self.config.fundamental_hz;
            self.reconfigure_probes();
        }
        self.reconfigure_notches(self.detected_hz);
        Ok(())
    }

    pub fn config(&self) -> &DeHumConfig {
        &self.config
    }

    pub fn detected_hz(&self) -> f64 {
        self.detected_hz
    }

    pub fn notch_depth_db(&self) -> f64 {
        if self.config.enabled { -60.0 } else { 0.0 }
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        for probe in &mut self.probes {
            probe.reset();
        }
        self.probe_samples = 0;
        self.detected_hz = self.config.fundamental_hz;
        self.reconfigure_notches(self.detected_hz);
    }

    fn reconfigure_probes(&mut self) {
        let half = (PROBE_COUNT - 1) as f64 * 0.5;
        let max_drift = self.config.max_drift_hz;
        for (i, probe) in self.probes.iter_mut().enumerate() {
            let offset = if max_drift > 0.0 {
                ((i as f64) - half) * (max_drift / half)
            } else {
                0.0
            };
            probe.configure(self.config.fundamental_hz + offset, self.sample_rate_hz);
        }
    }

    fn reconfigure_notches(&mut self, fundamental_hz: f64) {
        let n_harmonics = self.config.num_harmonics.min(MAX_HUM_HARMONICS);
        for (idx, stage) in self.stages.iter_mut().enumerate() {
            let harmonic = (idx + 1) as f64;
            if idx < n_harmonics {
                let harmonic_q = self.config.q_factor * harmonic;
                stage.configure(fundamental_hz * harmonic, harmonic_q, self.sample_rate_hz);
            } else {
                stage.active = false;
            }
        }
    }

    fn update_tracker(&mut self) {
        let mut best_idx = 0usize;
        let mut best_power = -1.0_f64;
        for (idx, probe) in self.probes.iter().enumerate() {
            let p = probe.power();
            if p > best_power {
                best_power = p;
                best_idx = idx;
            }
        }

        if best_power > 1.0e-6 {
            let mut target_hz = self.probes[best_idx].freq_hz;
            if best_idx > 0 && best_idx + 1 < PROBE_COUNT {
                let p_l = self.probes[best_idx - 1].power();
                let p_c = best_power;
                let p_r = self.probes[best_idx + 1].power();
                let denom = p_l - 2.0 * p_c + p_r;
                if denom.abs() > 1.0e-12 {
                    let delta = (0.5 * (p_l - p_r) / denom).clamp(-0.5, 0.5);
                    let step = self.probes[best_idx + 1].freq_hz - self.probes[best_idx].freq_hz;
                    target_hz += delta * step;
                }
            }
            let min_hz = self.config.fundamental_hz - self.config.max_drift_hz;
            let max_hz = self.config.fundamental_hz + self.config.max_drift_hz;
            target_hz = target_hz.clamp(min_hz, max_hz);
            self.detected_hz += self.config.tracking_alpha * (target_hz - self.detected_hz);
            self.reconfigure_notches(self.detected_hz);
        }

        for probe in &mut self.probes {
            probe.reset();
        }
        self.probe_samples = 0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (clean_in, _) = flush_denormal_f64(if input.is_finite() { input } else { 0.0 });
        if !self.config.enabled {
            return clean_in;
        }

        if self.config.adaptive_tracking && self.config.max_drift_hz > 0.0 {
            for probe in &mut self.probes {
                probe.push(clean_in);
            }
            self.probe_samples += 1;
            if self.probe_samples >= PROBE_BLOCK_FRAMES {
                self.update_tracker();
            }
        }

        let mut x = clean_in;
        for stage in &mut self.stages {
            x = stage.process_sample(x);
        }
        x
    }

    pub fn process_slice(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}
