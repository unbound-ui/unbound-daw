#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 5.0;
const MAX_CUTOFF_RATIO: f64 = 0.45;
const MIN_RESONANCE: f64 = 0.0;
const MAX_RESONANCE: f64 = 4.5;
const MIN_DRIVE: f64 = 0.01;
const MAX_DRIVE: f64 = 16.0;
const MIN_THERMAL_VOLTAGE: f64 = 0.01;
const MAX_THERMAL_VOLTAGE: f64 = 4.0;
const DEFAULT_THERMAL_VOLTAGE: f64 = 1.22;
const DEFAULT_RESONANCE_COMPENSATION: f64 = 0.5;
const SELF_OSCILLATION_THRESHOLD: f64 = 3.6;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const MIN_G: f64 = 1.0e-7;
const MAX_G: f64 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoogLadderError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidResonance,
    InvalidDrive,
    InvalidThermalVoltage,
    InvalidCompensation,
    InvalidOversampling,
    InvalidOutputMix,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl MoogLadderError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000.0 到 384000.0 Hz 范围内",
            Self::InvalidCutoff => "截止频率必须为有限正数且低于奈奎斯特上限",
            Self::InvalidResonance => "谐振系数必须为有限数值且位于 0.0 到 4.5 范围内",
            Self::InvalidDrive => "输入驱动增益必须为有限数值且位于 0.01 到 16.0 范围内",
            Self::InvalidThermalVoltage => "热电压参数必须为有限正数且位于 0.01 到 4.0 范围内",
            Self::InvalidCompensation => "通带谐振补偿系数必须为有限数值且位于 0.0 到 1.0 范围内",
            Self::InvalidOversampling => "过采样倍率必须为 1、2、4 或 8",
            Self::InvalidOutputMix => "干湿混合比例必须为有限数值且位于 0.0 到 1.0 范围内",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::NonFiniteInput => "输入采样包含 NaN 或无穷大非有限数值",
        }
    }
}

impl fmt::Display for MoogLadderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for MoogLadderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LadderMode {
    LowPass1Pole,
    LowPass2Pole,
    LowPass3Pole,
    LowPass4Pole,
}

impl LadderMode {
    pub fn pole_count(self) -> usize {
        match self {
            Self::LowPass1Pole => 1,
            Self::LowPass2Pole => 2,
            Self::LowPass3Pole => 3,
            Self::LowPass4Pole => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoogLadderConfig {
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub drive: f64,
    pub thermal_voltage: f64,
    pub resonance_compensation: f64,
    pub oversampling: u32,
    pub wet_mix: f64,
    pub mode: LadderMode,
}

impl Default for MoogLadderConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            cutoff_hz: 1_000.0,
            resonance: 0.0,
            drive: 1.0,
            thermal_voltage: DEFAULT_THERMAL_VOLTAGE,
            resonance_compensation: DEFAULT_RESONANCE_COMPENSATION,
            oversampling: 2,
            wet_mix: 1.0,
            mode: LadderMode::LowPass4Pole,
        }
    }
}

impl MoogLadderConfig {
    pub fn new(sample_rate: f64) -> Result<Self, MoogLadderError> {
        let cfg = Self {
            sample_rate,
            ..Self::default()
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MoogLadderError> {
        validate_sample_rate(self.sample_rate)?;
        validate_cutoff(self.cutoff_hz, self.sample_rate)?;
        validate_resonance(self.resonance)?;
        validate_drive(self.drive)?;
        validate_thermal_voltage(self.thermal_voltage)?;
        validate_compensation(self.resonance_compensation)?;
        validate_oversampling(self.oversampling)?;
        validate_wet_mix(self.wet_mix)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LadderDiagnostics {
    pub cutoff_hz: f64,
    pub effective_g: f64,
    pub compensated_resonance: f64,
    pub passband_dc_gain: f64,
    pub peak_stage_abs: f64,
    pub saturation_ratio: f64,
    pub self_oscillating: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct MoogLadderFilter {
    config: MoogLadderConfig,
    stages: [f64; 4],
    tanh_stages: [f64; 4],
    prev_s3: f64,
    prev_input: f64,
    g: f64,
    k_eff: f64,
    peak_stage_abs: f64,
    last_saturation_ratio: f64,
}

impl MoogLadderFilter {
    pub fn new(config: MoogLadderConfig) -> Result<Self, MoogLadderError> {
        config.validate()?;
        let (g, k_eff) = compute_coefficients(&config);
        Ok(Self {
            config,
            stages: [0.0; 4],
            tanh_stages: [0.0; 4],
            prev_s3: 0.0,
            prev_input: 0.0,
            g,
            k_eff,
            peak_stage_abs: 0.0,
            last_saturation_ratio: 0.0,
        })
    }

    pub fn from_sample_rate(sample_rate: f64) -> Result<Self, MoogLadderError> {
        Self::new(MoogLadderConfig::new(sample_rate)?)
    }

    pub fn reset(&mut self) {
        self.stages = [0.0; 4];
        self.tanh_stages = [0.0; 4];
        self.prev_s3 = 0.0;
        self.prev_input = 0.0;
        self.peak_stage_abs = 0.0;
        self.last_saturation_ratio = 0.0;
    }

    pub fn config(&self) -> MoogLadderConfig {
        self.config
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), MoogLadderError> {
        validate_cutoff(cutoff_hz, self.config.sample_rate)?;
        self.config.cutoff_hz = cutoff_hz;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), MoogLadderError> {
        validate_resonance(resonance)?;
        self.config.resonance = resonance;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), MoogLadderError> {
        validate_drive(drive)?;
        self.config.drive = drive;
        Ok(())
    }

    pub fn set_thermal_voltage(&mut self, thermal_voltage: f64) -> Result<(), MoogLadderError> {
        validate_thermal_voltage(thermal_voltage)?;
        self.config.thermal_voltage = thermal_voltage;
        Ok(())
    }

    pub fn set_resonance_compensation(&mut self, comp: f64) -> Result<(), MoogLadderError> {
        validate_compensation(comp)?;
        self.config.resonance_compensation = comp;
        Ok(())
    }

    pub fn set_oversampling(&mut self, oversampling: u32) -> Result<(), MoogLadderError> {
        validate_oversampling(oversampling)?;
        self.config.oversampling = oversampling;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), MoogLadderError> {
        validate_wet_mix(wet_mix)?;
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: LadderMode) {
        self.config.mode = mode;
    }

    pub fn stage_outputs(&self) -> [f64; 4] {
        self.stages
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, MoogLadderError> {
        if !input.is_finite() {
            return Err(MoogLadderError::NonFiniteInput);
        }

        let steps = self.config.oversampling;
        let inv_steps = 1.0 / (steps as f64);
        let vt = self.config.thermal_voltage;
        let two_vt = 2.0 * vt;
        let inv_2vt = 1.0 / two_vt;
        let drive = self.config.drive;
        let comp = self.config.resonance_compensation;
        let g = self.g;
        let k_eff = self.k_eff;
        let step_scale = g * two_vt;

        let mut wet_accum = 0.0;
        let mut max_sat = 0.0_f64;
        let mut peak_abs = self.peak_stage_abs;

        for idx in 0..steps {
            let frac = ((idx + 1) as f64) * inv_steps;
            let x_interp = self.prev_input + (input - self.prev_input) * frac;
            let driven = x_interp * drive;
            let feedback_state = 0.5 * (self.stages[3] + self.prev_s3);
            let feedback_input = driven - k_eff * (feedback_state - comp * driven);
            let norm_in = feedback_input * inv_2vt;
            let t0 = tanh_approx(norm_in);
            let abs_norm = norm_in.abs();
            if abs_norm > 1.0e-12 {
                let sat = (1.0 - (t0.abs() / abs_norm)).clamp(0.0, 1.0);
                if sat > max_sat {
                    max_sat = sat;
                }
            }

            self.prev_s3 = self.stages[3];

            self.stages[0] += step_scale * (t0 - self.tanh_stages[0]);
            self.tanh_stages[0] = tanh_approx(self.stages[0] * inv_2vt);

            self.stages[1] += step_scale * (self.tanh_stages[0] - self.tanh_stages[1]);
            self.tanh_stages[1] = tanh_approx(self.stages[1] * inv_2vt);

            self.stages[2] += step_scale * (self.tanh_stages[1] - self.tanh_stages[2]);
            self.tanh_stages[2] = tanh_approx(self.stages[2] * inv_2vt);

            self.stages[3] += step_scale * (self.tanh_stages[2] - self.tanh_stages[3]);
            self.tanh_stages[3] = tanh_approx(self.stages[3] * inv_2vt);

            for stage in self.stages {
                let mag = stage.abs();
                if mag > peak_abs {
                    peak_abs = mag;
                }
            }

            let tap = match self.config.mode {
                LadderMode::LowPass1Pole => self.stages[0],
                LadderMode::LowPass2Pole => self.stages[1],
                LadderMode::LowPass3Pole => self.stages[2],
                LadderMode::LowPass4Pole => self.stages[3],
            };
            wet_accum += tap;
        }

        self.prev_input = input;
        self.peak_stage_abs = peak_abs;
        self.last_saturation_ratio = max_sat;

        let wet = wet_accum * inv_steps;
        let out = input * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        Ok(out)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> Result<f32, MoogLadderError> {
        let out = self.process_sample(input as f64)?;
        Ok(out as f32)
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) -> Result<(), MoogLadderError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample)?;
        }
        Ok(())
    }

    pub fn process_block_into(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), MoogLadderError> {
        if input.len() != output.len() {
            return Err(MoogLadderError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src)?;
        }
        Ok(())
    }

    pub fn estimate_linear_magnitude(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz < 0.0 {
            return 0.0;
        }
        let ratio = (freq_hz / self.config.cutoff_hz).max(0.0);
        let poles = self.config.mode.pole_count();
        let (dr, di) = (1.0, ratio);
        let (mut p4r, mut p4i) = (1.0, 0.0);
        for _ in 0..4 {
            let nr = p4r * dr - p4i * di;
            let ni = p4r * di + p4i * dr;
            p4r = nr;
            p4i = ni;
        }
        let k = self.config.resonance;
        let comp = self.config.resonance_compensation;
        let fb_den_r = p4r + k;
        let fb_den_i = p4i;
        let fb_den_mag = sqrt_approx(fb_den_r * fb_den_r + fb_den_i * fb_den_i);
        if fb_den_mag <= 1.0e-15 {
            return 0.0;
        }
        let missing_poles = 4 - poles;
        let mut num_r = 1.0;
        let mut num_i = 0.0;
        for _ in 0..missing_poles {
            let nr = num_r * dr - num_i * di;
            let ni = num_r * di + num_i * dr;
            num_r = nr;
            num_i = ni;
        }
        let num_mag = sqrt_approx(num_r * num_r + num_i * num_i);
        let dc_comp = 1.0 + k * comp;
        self.config.drive * dc_comp * (num_mag / fb_den_mag)
    }

    pub fn diagnostics(&self) -> LadderDiagnostics {
        let k = self.config.resonance;
        let comp = self.config.resonance_compensation;
        let passband_dc_gain = self.config.drive * ((1.0 + k * comp) / (1.0 + k));
        LadderDiagnostics {
            cutoff_hz: self.config.cutoff_hz,
            effective_g: self.g,
            compensated_resonance: self.k_eff,
            passband_dc_gain,
            peak_stage_abs: self.peak_stage_abs,
            saturation_ratio: self.last_saturation_ratio,
            self_oscillating: k >= SELF_OSCILLATION_THRESHOLD,
        }
    }

    fn refresh_coefficients(&mut self) {
        let (g, k_eff) = compute_coefficients(&self.config);
        self.g = g;
        self.k_eff = k_eff;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoMoogLadderFilter {
    left: MoogLadderFilter,
    right: MoogLadderFilter,
}

impl StereoMoogLadderFilter {
    pub fn new(config: MoogLadderConfig) -> Result<Self, MoogLadderError> {
        let left = MoogLadderFilter::new(config)?;
        let right = MoogLadderFilter::new(config)?;
        Ok(Self { left, right })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), MoogLadderError> {
        self.left.set_cutoff_hz(cutoff_hz)?;
        self.right.set_cutoff_hz(cutoff_hz)
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), MoogLadderError> {
        self.left.set_resonance(resonance)?;
        self.right.set_resonance(resonance)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), MoogLadderError> {
        self.left.set_drive(drive)?;
        self.right.set_drive(drive)
    }

    pub fn set_resonance_compensation(&mut self, comp: f64) -> Result<(), MoogLadderError> {
        self.left.set_resonance_compensation(comp)?;
        self.right.set_resonance_compensation(comp)
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), MoogLadderError> {
        let out_l = self.left.process_sample(left)?;
        let out_r = self.right.process_sample(right)?;
        Ok((out_l, out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), MoogLadderError> {
        if left.len() != right.len() {
            return Err(MoogLadderError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r)?;
            *l = ol;
            *r = or;
        }
        Ok(())
    }
}

fn compute_coefficients(config: &MoogLadderConfig) -> (f64, f64) {
    let os_rate = config.sample_rate * (config.oversampling as f64);
    let f_norm = (config.cutoff_hz / os_rate).clamp(1.0e-6, MAX_CUTOFF_RATIO);
    let g_raw = 1.0 - exp_approx(-TAU * f_norm * (1.0 - 0.167 * f_norm * f_norm));
    let g = g_raw.clamp(MIN_G, MAX_G);
    let acr = 1.0 + 0.35 * f_norm * f_norm;
    let k_eff = (config.resonance * acr).clamp(0.0, 5.2);
    (g, k_eff)
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), MoogLadderError> {
    if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(MoogLadderError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(cutoff_hz: f64, sample_rate: f64) -> Result<(), MoogLadderError> {
    let max_cutoff = sample_rate * MAX_CUTOFF_RATIO;
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > max_cutoff {
        return Err(MoogLadderError::InvalidCutoff);
    }
    Ok(())
}

fn validate_resonance(resonance: f64) -> Result<(), MoogLadderError> {
    if !resonance.is_finite() || !(MIN_RESONANCE..=MAX_RESONANCE).contains(&resonance) {
        return Err(MoogLadderError::InvalidResonance);
    }
    Ok(())
}

fn validate_drive(drive: f64) -> Result<(), MoogLadderError> {
    if !drive.is_finite() || !(MIN_DRIVE..=MAX_DRIVE).contains(&drive) {
        return Err(MoogLadderError::InvalidDrive);
    }
    Ok(())
}

fn validate_thermal_voltage(vt: f64) -> Result<(), MoogLadderError> {
    if !vt.is_finite() || !(MIN_THERMAL_VOLTAGE..=MAX_THERMAL_VOLTAGE).contains(&vt) {
        return Err(MoogLadderError::InvalidThermalVoltage);
    }
    Ok(())
}

fn validate_compensation(comp: f64) -> Result<(), MoogLadderError> {
    if !comp.is_finite() || !(0.0..=1.0).contains(&comp) {
        return Err(MoogLadderError::InvalidCompensation);
    }
    Ok(())
}

fn validate_oversampling(oversampling: u32) -> Result<(), MoogLadderError> {
    match oversampling {
        1 | 2 | 4 | 8 => Ok(()),
        _ => Err(MoogLadderError::InvalidOversampling),
    }
}

fn validate_wet_mix(wet_mix: f64) -> Result<(), MoogLadderError> {
    if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
        return Err(MoogLadderError::InvalidOutputMix);
    }
    Ok(())
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -709.0 {
        return 0.0;
    }
    let scaled = x * INV_LN_2;
    let k_f = floor_approx(scaled + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let biased = k.saturating_add(1023);
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

fn floor_approx(x: f64) -> f64 {
    let truncated = x as i64;
    let tf = truncated as f64;
    if x < tf { tf - 1.0 } else { tf }
}

fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let abs_x = x.abs();
    if abs_x >= 18.0 {
        return if x >= 0.0 { 1.0 } else { -1.0 };
    }
    if abs_x < 1.0e-5 {
        return x;
    }
    let e = exp_approx(-2.0 * abs_x);
    let mag = (1.0 - e) / (1.0 + e);
    if x >= 0.0 { mag } else { -mag }
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let half = (bits >> 1).wrapping_add(0x1ff8_0000_0000_0000);
    let mut guess = f64::from_bits(half);
    for _ in 0..5 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

pub fn huovilainen_sin_approx(x: f64) -> f64 {
    let cycles = floor_approx((x + PI) / TAU);
    let r = x - cycles * TAU;
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

#[cfg(test)]
mod tests;
