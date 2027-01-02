#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, PI};
use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;
const MIN_RESONANCE: f64 = 0.0;
const MAX_RESONANCE: f64 = 2.0;
const MIN_DRIVE: f64 = 0.0;
const MAX_DRIVE: f64 = 12.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const TANH_SAT_LIMIT: f64 = 20.0;
const INV_LN_2: f64 = 1.0 / LN_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oversampling {
    Off,
    X2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidResonance,
    InvalidDrive,
    BufferLengthMismatch,
}

impl FilterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoff => "截止频率必须为有限数值且在 10 Hz 至奈奎斯特频率的 0.49 倍之间",
            Self::InvalidResonance => "共振系数必须为有限数值且在 0.0 至 2.0 之间",
            Self::InvalidDrive => "饱和驱动量必须为有限数值且在 0.0 至 12.0 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Korg35Config {
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub drive: f64,
    pub mode: FilterMode,
    pub oversampling: Oversampling,
    pub saturation_enabled: bool,
}

impl Korg35Config {
    pub fn new_default(sample_rate: f64) -> Result<Self, FilterError> {
        let cfg = Self {
            sample_rate,
            cutoff_hz: 1_000.0,
            resonance: 0.5,
            drive: 1.0,
            mode: FilterMode::LowPass,
            oversampling: Oversampling::Off,
            saturation_enabled: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), FilterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(FilterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(FilterError::InvalidCutoff);
        }
        if !self.resonance.is_finite()
            || self.resonance < MIN_RESONANCE
            || self.resonance > MAX_RESONANCE
        {
            return Err(FilterError::InvalidResonance);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(FilterError::InvalidDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Korg35Filter {
    config: Korg35Config,
    g_tan: f64,
    g_one_pole: f64,
    one_minus_g: f64,
    alpha0: f64,
    z1: f64,
    z2: f64,
    z3: f64,
    prev_input: f64,
}

impl Korg35Filter {
    pub fn new(config: Korg35Config) -> Result<Self, FilterError> {
        config.validate()?;
        let mut filter = Self {
            config,
            g_tan: 0.0,
            g_one_pole: 0.0,
            one_minus_g: 1.0,
            alpha0: 1.0,
            z1: 0.0,
            z2: 0.0,
            z3: 0.0,
            prev_input: 0.0,
        };
        filter.recompute_coefficients();
        Ok(filter)
    }

    pub fn config(&self) -> Korg35Config {
        self.config
    }

    pub fn coefficients(&self) -> (f64, f64) {
        (self.g_tan, self.g_one_pole)
    }

    pub fn states(&self) -> [f64; 3] {
        [self.z1, self.z2, self.z3]
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), FilterError> {
        let mut next = self.config;
        next.sample_rate = sample_rate;
        next.validate()?;
        self.config = next;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), FilterError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        next.validate()?;
        self.config = next;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), FilterError> {
        let mut next = self.config;
        next.resonance = resonance;
        next.validate()?;
        self.config = next;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), FilterError> {
        let mut next = self.config;
        next.drive = drive;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        if self.config.mode != mode {
            self.config.mode = mode;
            self.reset();
        }
    }

    pub fn set_oversampling(&mut self, oversampling: Oversampling) -> Result<(), FilterError> {
        self.config.oversampling = oversampling;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_saturation_enabled(&mut self, enabled: bool) {
        self.config.saturation_enabled = enabled;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
        self.z3 = 0.0;
        self.prev_input = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        let out = match self.config.oversampling {
            Oversampling::Off => self.tick_core(clean),
            Oversampling::X2 => {
                let mid = 0.5 * (self.prev_input + clean);
                let y_mid = self.tick_core(mid);
                let y_cur = self.tick_core(clean);
                0.5 * (y_mid + y_cur)
            }
        };
        self.prev_input = clean;
        sanitize_sample(out)
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), FilterError> {
        if input.len() != output.len() {
            return Err(FilterError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn recompute_coefficients(&mut self) {
        let factor = match self.config.oversampling {
            Oversampling::Off => 1.0,
            Oversampling::X2 => 2.0,
        };
        let eff_rate = self.config.sample_rate * factor;
        let omega = PI * self.config.cutoff_hz / eff_rate;
        let g_tan = tan_positive_acute(omega);
        let g_one_pole = g_tan / (1.0 + g_tan);
        let one_minus_g = 1.0 - g_one_pole;
        let denom = 1.0 - self.config.resonance * g_one_pole * one_minus_g;
        let safe_denom = if denom < 1.0e-6 { 1.0e-6 } else { denom };
        self.g_tan = g_tan;
        self.g_one_pole = g_one_pole;
        self.one_minus_g = one_minus_g;
        self.alpha0 = 1.0 / safe_denom;
    }

    fn tick_core(&mut self, x: f64) -> f64 {
        let k = self.config.resonance;
        let g = self.g_one_pole;
        let omp = self.one_minus_g;
        let s1 = omp * self.z1;
        let s2 = omp * self.z2;
        let s3 = omp * self.z3;

        match self.config.mode {
            FilterMode::LowPass => {
                let y1_pred = g * x + s1;
                let u_lin = self.alpha0 * (y1_pred + k * omp * s2 - k * s3);
                let u_nl = self.saturate(u_lin);

                let v1 = g * (x - self.z1);
                let y1 = v1 + self.z1;
                self.z1 = sanitize_sample(y1 + v1);

                let v2 = g * (u_nl - self.z2);
                let y2 = v2 + self.z2;
                self.z2 = sanitize_sample(y2 + v2);

                let v3 = g * (y2 - self.z3);
                let y3_lp = v3 + self.z3;
                self.z3 = sanitize_sample(y3_lp + v3);

                y2
            }
            FilterMode::HighPass => {
                let y1_pred = omp * x - s1;
                let u_lin = self.alpha0 * (y1_pred - k * g * s2 + k * s3);
                let u_nl = self.saturate(u_lin);

                let v1 = g * (x - self.z1);
                let y1_lp = v1 + self.z1;
                self.z1 = sanitize_sample(y1_lp + v1);

                let v2 = g * (u_nl - self.z2);
                let y2_lp = v2 + self.z2;
                self.z2 = sanitize_sample(y2_lp + v2);
                let y2 = u_nl - y2_lp;

                let v3 = g * (y2 - self.z3);
                let y3_lp = v3 + self.z3;
                self.z3 = sanitize_sample(y3_lp + v3);

                y2
            }
        }
    }

    fn saturate(&self, x: f64) -> f64 {
        if !self.config.saturation_enabled || self.config.drive <= 0.0 {
            return x;
        }
        let gain = 1.0 + self.config.drive;
        tanh_f64(x * gain)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Korg35StereoFilter {
    left: Korg35Filter,
    right: Korg35Filter,
}

impl Korg35StereoFilter {
    pub fn new(config: Korg35Config) -> Result<Self, FilterError> {
        Ok(Self {
            left: Korg35Filter::new(config)?,
            right: Korg35Filter::new(config)?,
        })
    }

    pub fn left(&self) -> &Korg35Filter {
        &self.left
    }

    pub fn right(&self) -> &Korg35Filter {
        &self.right
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), FilterError> {
        self.left.set_sample_rate(sample_rate)?;
        self.right.set_sample_rate(sample_rate)
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), FilterError> {
        self.left.set_cutoff_hz(cutoff_hz)?;
        self.right.set_cutoff_hz(cutoff_hz)
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), FilterError> {
        self.left.set_resonance(resonance)?;
        self.right.set_resonance(resonance)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), FilterError> {
        self.left.set_drive(drive)?;
        self.right.set_drive(drive)
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        self.left.set_mode(mode);
        self.right.set_mode(mode);
    }

    pub fn set_oversampling(&mut self, oversampling: Oversampling) -> Result<(), FilterError> {
        self.left.set_oversampling(oversampling)?;
        self.right.set_oversampling(oversampling)
    }

    pub fn set_saturation_enabled(&mut self, enabled: bool) {
        self.left.set_saturation_enabled(enabled);
        self.right.set_saturation_enabled(enabled);
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), FilterError> {
        if left.len() != right.len() {
            return Err(FilterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.left.process_sample(*l);
            *r = self.right.process_sample(*r);
        }
        Ok(())
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn sin_small(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1u32;
    while k <= 8 {
        let a = f64::from(2 * k);
        let b = f64::from(2 * k + 1);
        term *= -x2 / (a * b);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_small(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1u32;
    while k <= 8 {
        let a = f64::from(2 * k - 1);
        let b = f64::from(2 * k);
        term *= -x2 / (a * b);
        sum += term;
        k += 1;
    }
    sum
}

fn tan_positive_acute(x: f64) -> f64 {
    let clamped = if x < 1.0e-7 {
        1.0e-7
    } else if x > FRAC_PI_2 - 1.0e-4 {
        FRAC_PI_2 - 1.0e-4
    } else {
        x
    };
    if clamped > FRAC_PI_4 {
        let r = FRAC_PI_2 - clamped;
        cos_small(r) / sin_small(r)
    } else {
        sin_small(clamped) / cos_small(clamped)
    }
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let scaled = x * INV_LN_2;
    let k_i = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k_i as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 14 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k_i + 1023) as u64) << 52;
    let pow2 = f64::from_bits(exp_bits);
    sum * pow2
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let ax = abs_f64(x);
    if ax >= TANH_SAT_LIMIT {
        return if x >= 0.0 { 1.0 } else { -1.0 };
    }
    if ax < 1.0e-4 {
        return x - (x * x * x) / 3.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[cfg(test)]
mod tests;
