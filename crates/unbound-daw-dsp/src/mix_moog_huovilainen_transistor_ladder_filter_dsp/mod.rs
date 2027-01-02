#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_RESONANCE: f64 = 1.2;
const MIN_DRIVE: f64 = 0.01;
const MAX_DRIVE: f64 = 24.0;
const MIN_THERMAL_VOLTAGE: f64 = 0.01;
const MAX_THERMAL_VOLTAGE: f64 = 10.0;
const MAX_PASSBAND_COMP: f64 = 1.0;
const TWO_PI: f64 = 6.283_185_307_179_586;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const STATE_CLAMP: f64 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuovilainenFilterError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidResonance,
    InvalidDrive,
    InvalidThermalVoltage,
    InvalidPassbandComp,
    InvalidOversampling,
}

impl fmt::Display for HuovilainenFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率必须为有限正数且位于 8000 到 768000 Hz 之间")
            }
            Self::InvalidCutoff => f.write_str("截止频率必须为有限正数且低于奈奎斯特频率"),
            Self::InvalidResonance => f.write_str("共振参数必须为有限值且位于 0.0 到 1.2 之间"),
            Self::InvalidDrive => f.write_str("输入驱动增益必须为有限正数且位于 0.01 到 24.0 之间"),
            Self::InvalidThermalVoltage => {
                f.write_str("热电压参数必须为有限正数且位于 0.01 到 10.0 之间")
            }
            Self::InvalidPassbandComp => {
                f.write_str("通带增益补偿系数必须为有限值且位于 0.0 到 1.0 之间")
            }
            Self::InvalidOversampling => f.write_str("过采样倍率必须为 1、2、4 或 8"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadderSlope {
    Pole1,
    Pole2,
    Pole3,
    Pole4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuovilainenFilterConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub drive: f64,
    pub thermal_voltage: f64,
    pub passband_comp: f64,
    pub oversampling: usize,
    pub slope: LadderSlope,
}

impl Default for HuovilainenFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 1_000.0,
            resonance: 0.0,
            drive: 1.0,
            thermal_voltage: 0.5,
            passband_comp: 0.5,
            oversampling: 2,
            slope: LadderSlope::Pole4,
        }
    }
}

impl HuovilainenFilterConfig {
    pub fn validate(&self) -> Result<(), HuovilainenFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HuovilainenFilterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(HuovilainenFilterError::InvalidCutoff);
        }
        if !self.resonance.is_finite() || self.resonance < 0.0 || self.resonance > MAX_RESONANCE {
            return Err(HuovilainenFilterError::InvalidResonance);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(HuovilainenFilterError::InvalidDrive);
        }
        if !self.thermal_voltage.is_finite()
            || self.thermal_voltage < MIN_THERMAL_VOLTAGE
            || self.thermal_voltage > MAX_THERMAL_VOLTAGE
        {
            return Err(HuovilainenFilterError::InvalidThermalVoltage);
        }
        if !self.passband_comp.is_finite()
            || self.passband_comp < 0.0
            || self.passband_comp > MAX_PASSBAND_COMP
        {
            return Err(HuovilainenFilterError::InvalidPassbandComp);
        }
        if !matches!(self.oversampling, 1 | 2 | 4 | 8) {
            return Err(HuovilainenFilterError::InvalidOversampling);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HuovilainenLadderFilter {
    config: HuovilainenFilterConfig,
    stage: [f64; 4],
    stage_tanh: [f64; 4],
    prev_out: f64,
    g: f64,
    feedback_k: f64,
    two_vt: f64,
    inv_two_vt: f64,
}

impl HuovilainenLadderFilter {
    pub fn new(config: HuovilainenFilterConfig) -> Result<Self, HuovilainenFilterError> {
        config.validate()?;
        let mut filter = Self {
            config,
            stage: [0.0; 4],
            stage_tanh: [0.0; 4],
            prev_out: 0.0,
            g: 0.0,
            feedback_k: 0.0,
            two_vt: 1.0,
            inv_two_vt: 1.0,
        };
        filter.recompute_coeffs();
        Ok(filter)
    }

    pub fn config(&self) -> HuovilainenFilterConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: HuovilainenFilterConfig,
    ) -> Result<(), HuovilainenFilterError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), HuovilainenFilterError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        self.set_config(next)
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), HuovilainenFilterError> {
        let mut next = self.config;
        next.resonance = resonance;
        self.set_config(next)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), HuovilainenFilterError> {
        let mut next = self.config;
        next.drive = drive;
        self.set_config(next)
    }

    pub fn set_thermal_voltage(
        &mut self,
        thermal_voltage: f64,
    ) -> Result<(), HuovilainenFilterError> {
        let mut next = self.config;
        next.thermal_voltage = thermal_voltage;
        self.set_config(next)
    }

    pub fn set_passband_comp(&mut self, passband_comp: f64) -> Result<(), HuovilainenFilterError> {
        let mut next = self.config;
        next.passband_comp = passband_comp;
        self.set_config(next)
    }

    pub fn set_slope(&mut self, slope: LadderSlope) {
        self.config.slope = slope;
    }

    pub fn reset(&mut self) {
        self.stage = [0.0; 4];
        self.stage_tanh = [0.0; 4];
        self.prev_out = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let safe_input = if input.is_finite() { input } else { 0.0 };
        let driven = safe_input * self.config.drive;
        let steps = self.config.oversampling;
        let comp = self.config.passband_comp;
        let k = self.feedback_k;
        let g = self.g;
        let two_vt = self.two_vt;
        let inv_two_vt = self.inv_two_vt;

        let mut acc = 0.0;
        let mut step_index = 0usize;
        while step_index < steps {
            let fb_norm = 0.5 * (self.stage_tanh[3] + self.prev_out);
            self.prev_out = self.stage_tanh[3];
            let u = driven - k * (fb_norm * two_vt - comp * driven);
            let t_in = tanh_f64(u * inv_two_vt);

            let s0 = clamp_state(self.stage[0] + g * (t_in - self.stage_tanh[0]));
            let t0 = tanh_f64(s0);

            let s1 = clamp_state(self.stage[1] + g * (t0 - self.stage_tanh[1]));
            let t1 = tanh_f64(s1);

            let s2 = clamp_state(self.stage[2] + g * (t1 - self.stage_tanh[2]));
            let t2 = tanh_f64(s2);

            let s3 = clamp_state(self.stage[3] + g * (t2 - self.stage_tanh[3]));
            let t3 = tanh_f64(s3);

            self.stage[0] = flush_denormal(s0);
            self.stage[1] = flush_denormal(s1);
            self.stage[2] = flush_denormal(s2);
            self.stage[3] = flush_denormal(s3);
            self.stage_tanh[0] = flush_denormal(t0);
            self.stage_tanh[1] = flush_denormal(t1);
            self.stage_tanh[2] = flush_denormal(t2);
            self.stage_tanh[3] = flush_denormal(t3);

            let tapped = match self.config.slope {
                LadderSlope::Pole1 => self.stage_tanh[0],
                LadderSlope::Pole2 => self.stage_tanh[1],
                LadderSlope::Pole3 => self.stage_tanh[2],
                LadderSlope::Pole4 => self.stage_tanh[3],
            };
            acc += tapped * two_vt;
            step_index += 1;
        }
        acc / (steps as f64)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(input as f64) as f32
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) {
        let count = if input.len() < output.len() {
            input.len()
        } else {
            output.len()
        };
        let mut idx = 0usize;
        while idx < count {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f64]) {
        let mut idx = 0usize;
        while idx < samples.len() {
            samples[idx] = self.process_sample(samples[idx]);
            idx += 1;
        }
    }

    pub fn process_block_in_place_f32(&mut self, samples: &mut [f32]) {
        let mut idx = 0usize;
        while idx < samples.len() {
            samples[idx] = self.process_sample_f32(samples[idx]);
            idx += 1;
        }
    }

    pub fn stage_outputs(&self) -> [f64; 4] {
        [
            self.stage_tanh[0] * self.two_vt,
            self.stage_tanh[1] * self.two_vt,
            self.stage_tanh[2] * self.two_vt,
            self.stage_tanh[3] * self.two_vt,
        ]
    }

    pub fn theoretical_dc_gain(&self) -> f64 {
        (1.0 + self.feedback_k * self.config.passband_comp) / (1.0 + self.feedback_k)
    }

    fn recompute_coeffs(&mut self) {
        let os_rate = self.config.sample_rate_hz * (self.config.oversampling as f64);
        let fc_norm = self.config.cutoff_hz / os_rate;
        let raw_g = 1.0 - exp_f64(-TWO_PI * fc_norm);
        self.two_vt = 2.0 * self.config.thermal_voltage;
        self.inv_two_vt = 1.0 / self.two_vt;
        self.g = raw_g.clamp(1.0e-6, 0.99);
        self.feedback_k = 4.0 * self.config.resonance;
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn clamp_state(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(-STATE_CLAMP, STATE_CLAMP)
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k_float = x * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0
                    + r * (1.0 / 120.0
                        + r * (1.0 / 720.0
                            + r * (1.0 / 5_040.0
                                + r * (1.0 / 40_320.0 + r * (1.0 / 362_880.0))))))));
    let biased_exp = (k + 1023).clamp(1, 2046) as u64;
    let scale = f64::from_bits(biased_exp << 52);
    p * scale
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let abs_x = x.abs();
    if abs_x < 1.0e-4 {
        return x - (x * x * x) / 3.0;
    }
    let e2 = exp_f64(-2.0 * abs_x);
    let mag = (1.0 - e2) / (1.0 + e2);
    if x < 0.0 { -mag } else { mag }
}

#[cfg(test)]
mod tests;
