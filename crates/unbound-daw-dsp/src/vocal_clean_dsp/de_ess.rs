use crate::smoother::flush_denormal;
use crate::vocal_clean_dsp::de_breath::{db_to_linear, sanitize_sample};
use std::f64::consts::{PI, SQRT_2};

pub const DEFAULT_DE_ESS_CROSSOVER_HZ: f32 = 4_500.0;
pub const DEFAULT_SIBILANCE_GAIN_DB: f32 = -6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for BiquadStage {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadStage {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn lowpass_with_q(sample_rate: u32, cutoff_hz: f64, q: f64) -> Self {
        let sr = f64::from(sample_rate.max(1));
        let fc = cutoff_hz.clamp(20.0, sr * 0.45);
        let safe_q = q.clamp(0.1, 20.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = 0.5 * b1;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn highpass_with_q(sample_rate: u32, cutoff_hz: f64, q: f64) -> Self {
        let sr = f64::from(sample_rate.max(1));
        let fc = cutoff_hz.clamp(20.0, sr * 0.45);
        let safe_q = q.clamp(0.1, 20.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = 0.5 * (1.0 + cos_w0) * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn butterworth_lowpass(sample_rate: u32, cutoff_hz: f64) -> Self {
        Self::lowpass_with_q(sample_rate, cutoff_hz, 0.5 * SQRT_2)
    }

    pub fn butterworth_highpass(sample_rate: u32, cutoff_hz: f64) -> Self {
        Self::highpass_with_q(sample_rate, cutoff_hz, 0.5 * SQRT_2)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = flush_denormal(self.b0 * x + self.z1);
        let next_z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        let next_z2 = flush_denormal(self.b2 * x - self.a2 * y);
        self.z1 = next_z1;
        self.z2 = next_z2;
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr4Crossover {
    lp_stage1: BiquadStage,
    lp_stage2: BiquadStage,
    hp_stage1: BiquadStage,
    hp_stage2: BiquadStage,
    crossover_hz: f32,
    sample_rate: u32,
}

impl Default for Lr4Crossover {
    fn default() -> Self {
        Self::new(48_000, DEFAULT_DE_ESS_CROSSOVER_HZ)
    }
}

impl Lr4Crossover {
    pub fn new(sample_rate: u32, crossover_hz: f32) -> Self {
        let sr = sample_rate.max(1);
        let fc = if crossover_hz.is_finite() {
            f64::from(crossover_hz).clamp(500.0, f64::from(sr) * 0.45)
        } else {
            f64::from(DEFAULT_DE_ESS_CROSSOVER_HZ).min(f64::from(sr) * 0.45)
        };
        let lp = BiquadStage::butterworth_lowpass(sr, fc);
        let hp = BiquadStage::butterworth_highpass(sr, fc);
        Self {
            lp_stage1: lp,
            lp_stage2: lp,
            hp_stage1: hp,
            hp_stage2: hp,
            crossover_hz: fc as f32,
            sample_rate: sr,
        }
    }

    pub fn prepare(&mut self, sample_rate: u32, crossover_hz: f32) {
        *self = Self::new(sample_rate, crossover_hz);
    }

    pub fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    pub const fn crossover_hz(&self) -> f32 {
        self.crossover_hz
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[inline]
    pub fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp_stage2.process(self.lp_stage1.process(input));
        let high = self.hp_stage2.process(self.hp_stage1.process(input));
        (low, high)
    }

    #[inline]
    pub fn highpass(&mut self, input: f64) -> f64 {
        self.hp_stage2.process(self.hp_stage1.process(input))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr8Crossover {
    lp_stages: [BiquadStage; 4],
    hp_stages: [BiquadStage; 4],
    crossover_hz: f32,
    sample_rate: u32,
}

impl Default for Lr8Crossover {
    fn default() -> Self {
        Self::new(48_000, DEFAULT_DE_ESS_CROSSOVER_HZ)
    }
}

impl Lr8Crossover {
    pub fn new(sample_rate: u32, crossover_hz: f32) -> Self {
        const BW4_Q1: f64 = 0.541_196_100_146_197;
        const BW4_Q2: f64 = 1.306_562_964_876_376_6;
        let sr = sample_rate.max(1);
        let fc = if crossover_hz.is_finite() {
            f64::from(crossover_hz).clamp(500.0, f64::from(sr) * 0.45)
        } else {
            f64::from(DEFAULT_DE_ESS_CROSSOVER_HZ).min(f64::from(sr) * 0.45)
        };
        let lp1 = BiquadStage::lowpass_with_q(sr, fc, BW4_Q1);
        let lp2 = BiquadStage::lowpass_with_q(sr, fc, BW4_Q2);
        let hp1 = BiquadStage::highpass_with_q(sr, fc, BW4_Q1);
        let hp2 = BiquadStage::highpass_with_q(sr, fc, BW4_Q2);
        Self {
            lp_stages: [lp1, lp2, lp1, lp2],
            hp_stages: [hp1, hp2, hp1, hp2],
            crossover_hz: fc as f32,
            sample_rate: sr,
        }
    }

    pub fn prepare(&mut self, sample_rate: u32, crossover_hz: f32) {
        *self = Self::new(sample_rate, crossover_hz);
    }

    pub fn reset(&mut self) {
        for stage in &mut self.lp_stages {
            stage.reset();
        }
        for stage in &mut self.hp_stages {
            stage.reset();
        }
    }

    pub const fn crossover_hz(&self) -> f32 {
        self.crossover_hz
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[inline]
    pub fn split(&mut self, input: f64) -> (f64, f64) {
        let mut low = input;
        for stage in &mut self.lp_stages {
            low = stage.process(low);
        }
        let mut high = input;
        for stage in &mut self.hp_stages {
            high = stage.process(high);
        }
        (low, high)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEssMode {
    Broadband,
    SplitBand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicDeEsserConfig {
    pub crossover_hz: f32,
    pub threshold_dbfs: f32,
    pub ratio: f32,
    pub max_reduction_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub mode: DeEssMode,
}

impl Default for DynamicDeEsserConfig {
    fn default() -> Self {
        Self {
            crossover_hz: DEFAULT_DE_ESS_CROSSOVER_HZ,
            threshold_dbfs: -24.0,
            ratio: 4.0,
            max_reduction_db: 12.0,
            attack_ms: 1.5,
            release_ms: 35.0,
            mode: DeEssMode::SplitBand,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicDeEsser {
    config: DynamicDeEsserConfig,
    crossover: Lr4Crossover,
    env_hf: f64,
    gain_smooth: f64,
    attack_coeff: f64,
    release_coeff: f64,
    sample_rate: u32,
}

impl Default for DynamicDeEsser {
    fn default() -> Self {
        Self::new(48_000, DynamicDeEsserConfig::default())
    }
}

impl DynamicDeEsser {
    pub fn new(sample_rate: u32, config: DynamicDeEsserConfig) -> Self {
        let sr = sample_rate.max(1);
        let safe_attack = if config.attack_ms.is_finite() {
            f64::from(config.attack_ms.clamp(0.1, 50.0))
        } else {
            1.5
        };
        let safe_release = if config.release_ms.is_finite() {
            f64::from(config.release_ms.clamp(5.0, 250.0))
        } else {
            35.0
        };
        let attack_coeff = (-1.0 / (safe_attack * 0.001 * f64::from(sr))).exp();
        let release_coeff = (-1.0 / (safe_release * 0.001 * f64::from(sr))).exp();
        Self {
            config,
            crossover: Lr4Crossover::new(sr, config.crossover_hz),
            env_hf: 0.0,
            gain_smooth: 1.0,
            attack_coeff,
            release_coeff,
            sample_rate: sr,
        }
    }

    pub fn prepare(&mut self, sample_rate: u32, config: DynamicDeEsserConfig) {
        *self = Self::new(sample_rate, config);
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.env_hf = 0.0;
        self.gain_smooth = 1.0;
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        let len = input.len().min(output.len());
        let thresh_db = if self.config.threshold_dbfs.is_finite() {
            f64::from(self.config.threshold_dbfs.clamp(-60.0, 0.0))
        } else {
            -24.0
        };
        let ratio = if self.config.ratio.is_finite() {
            f64::from(self.config.ratio.clamp(1.0, 20.0))
        } else {
            4.0
        };
        let max_red = if self.config.max_reduction_db.is_finite() {
            f64::from(self.config.max_reduction_db.clamp(0.0, 36.0))
        } else {
            12.0
        };
        let inv_ratio_reduction = 1.0 - 1.0 / ratio;

        for idx in 0..len {
            let x = f64::from(sanitize_sample(input[idx]));
            let (low, high) = self.crossover.split(x);
            let hf_abs = high.abs();
            let env_coeff = if hf_abs > self.env_hf {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.env_hf = flush_denormal(env_coeff * self.env_hf + (1.0 - env_coeff) * hf_abs);
            let env_db = if self.env_hf > 1e-12 {
                20.0 * self.env_hf.log10()
            } else {
                -240.0
            };
            let over_db = (env_db - thresh_db).max(0.0);
            let reduction_db = (over_db * inv_ratio_reduction).min(max_red);
            let target_gain = f64::from(db_to_linear(-(reduction_db as f32)));
            let g_coeff = if target_gain < self.gain_smooth {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.gain_smooth =
                flush_denormal(g_coeff * self.gain_smooth + (1.0 - g_coeff) * target_gain);

            let y = match self.config.mode {
                DeEssMode::SplitBand => low + high * self.gain_smooth,
                DeEssMode::Broadband => (low + high) * self.gain_smooth,
            };
            output[idx] = flush_denormal(y) as f32;
        }
    }
}
