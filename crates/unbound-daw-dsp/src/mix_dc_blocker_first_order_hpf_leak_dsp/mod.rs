#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_POLE_R: f64 = 0.0;
const MAX_POLE_R: f64 = 0.999_999;
const DEFAULT_DENORMAL_FLOOR: f64 = 1.0e-30;
const RATIO_40DB: f64 = 0.01;
const RATIO_60DB: f64 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidPoleCoefficient,
    InvalidSettlingTime,
    InvalidResidualRatio,
    NonFiniteSample,
    EmptyBuffer,
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(
                f,
                "采样率无效，必须为有限数值且位于 1 Hz 至 768000 Hz 范围内"
            ),
            Self::InvalidCutoffFrequency => {
                write!(f, "截止频率无效，必须大于 0 Hz 且小于奈奎斯特频率")
            }
            Self::InvalidPoleCoefficient => {
                write!(f, "极点泄漏系数 R 无效，必须位于 [0.0, 0.999999] 范围内")
            }
            Self::InvalidSettlingTime => write!(f, "收敛时间无效，必须为有限正数（毫秒）"),
            Self::InvalidResidualRatio => write!(
                f,
                "残余直流比例无效，必须为位于 (0.0, 1.0) 开区间内的有限值"
            ),
            Self::NonFiniteSample => write!(f, "输入音频采样包含 NaN 或无穷大"),
            Self::EmptyBuffer => write!(f, "输入音频缓冲区为空"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerMode {
    Standard,
    NyquistNormalized,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    sample_rate_hz: f64,
    pole_r: f64,
    mode: DcBlockerMode,
}

impl DcBlockerConfig {
    pub fn from_pole_coefficient(
        sample_rate_hz: f64,
        pole_r: f64,
        mode: DcBlockerMode,
    ) -> Result<Self, DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        if !pole_r.is_finite() || !(MIN_POLE_R..=MAX_POLE_R).contains(&pole_r) {
            return Err(DcBlockerError::InvalidPoleCoefficient);
        }
        Ok(Self {
            sample_rate_hz,
            pole_r,
            mode,
        })
    }

    pub fn from_cutoff_hz(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        mode: DcBlockerMode,
    ) -> Result<Self, DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = sample_rate_hz * 0.5;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist {
            return Err(DcBlockerError::InvalidCutoffFrequency);
        }
        let pole_r = exp_f64(-TAU * cutoff_hz / sample_rate_hz);
        let clamped = clamp_f64(pole_r, MIN_POLE_R, MAX_POLE_R);
        Ok(Self {
            sample_rate_hz,
            pole_r: clamped,
            mode,
        })
    }

    pub fn from_settling_time_ms(
        sample_rate_hz: f64,
        settling_ms: f64,
        residual_ratio: f64,
        mode: DcBlockerMode,
    ) -> Result<Self, DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        if !settling_ms.is_finite() || settling_ms <= 0.0 {
            return Err(DcBlockerError::InvalidSettlingTime);
        }
        if !residual_ratio.is_finite() || residual_ratio <= 0.0 || residual_ratio >= 1.0 {
            return Err(DcBlockerError::InvalidResidualRatio);
        }
        let settling_samples = settling_ms * 0.001 * sample_rate_hz;
        if settling_samples <= 0.0 || !settling_samples.is_finite() {
            return Err(DcBlockerError::InvalidSettlingTime);
        }
        let pole_r = exp_f64(ln_f64(residual_ratio) / settling_samples);
        let clamped = clamp_f64(pole_r, MIN_POLE_R, MAX_POLE_R);
        Ok(Self {
            sample_rate_hz,
            pole_r: clamped,
            mode,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn pole_r(&self) -> f64 {
        self.pole_r
    }

    pub fn mode(&self) -> DcBlockerMode {
        self.mode
    }

    pub fn input_gain(&self) -> f64 {
        match self.mode {
            DcBlockerMode::Standard => 1.0,
            DcBlockerMode::NyquistNormalized => 0.5 * (1.0 + self.pole_r),
        }
    }

    pub fn nyquist_gain(&self) -> f64 {
        match self.mode {
            DcBlockerMode::Standard => 2.0 / (1.0 + self.pole_r),
            DcBlockerMode::NyquistNormalized => 1.0,
        }
    }

    pub fn effective_cutoff_hz(&self) -> f64 {
        if self.pole_r <= 0.0 {
            return self.sample_rate_hz * 0.5;
        }
        -self.sample_rate_hz * ln_f64(self.pole_r) / TAU
    }

    pub fn time_constant_samples(&self) -> f64 {
        if self.pole_r <= 0.0 {
            return 0.0;
        }
        -1.0 / ln_f64(self.pole_r)
    }

    pub fn time_constant_ms(&self) -> f64 {
        self.time_constant_samples() * 1000.0 / self.sample_rate_hz
    }

    pub fn settling_samples(&self, residual_ratio: f64) -> Result<usize, DcBlockerError> {
        if !residual_ratio.is_finite() || residual_ratio <= 0.0 || residual_ratio >= 1.0 {
            return Err(DcBlockerError::InvalidResidualRatio);
        }
        if self.pole_r <= 0.0 {
            return Ok(1);
        }
        let n = ln_f64(residual_ratio) / ln_f64(self.pole_r);
        Ok(ceil_to_usize(n))
    }

    pub fn settling_time_ms(&self, residual_ratio: f64) -> Result<f64, DcBlockerError> {
        let samples = self.settling_samples(residual_ratio)?;
        Ok(samples as f64 * 1000.0 / self.sample_rate_hz)
    }

    pub fn step_response_sample(&self, step_amplitude: f64, sample_index: usize) -> f64 {
        let gain = self.input_gain();
        gain * step_amplitude * pow_usize_f64(self.pole_r, sample_index)
    }

    pub fn residual_ratio_after(&self, sample_count: usize) -> f64 {
        pow_usize_f64(self.pole_r, sample_count)
    }

    pub fn magnitude_response(&self, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, self.sample_rate_hz * 0.5) / self.sample_rate_hz;
        let cos_w = cos_f64(omega);
        let gain = self.input_gain();
        let num_sq = 2.0 - 2.0 * cos_w;
        let den_sq = 1.0 + self.pole_r * self.pole_r - 2.0 * self.pole_r * cos_w;
        if den_sq <= 0.0 {
            return 0.0;
        }
        gain * sqrt_f64(max_f64(0.0, num_sq / den_sq))
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_response(freq_hz);
        if mag <= 1.0e-12 {
            return -240.0;
        }
        20.0 * log10_f64(mag)
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, self.sample_rate_hz * 0.5) / self.sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let num_phase = atan2_f64(sin_w, 1.0 - cos_w);
        let den_phase = atan2_f64(self.pole_r * sin_w, 1.0 - self.pole_r * cos_w);
        num_phase - den_phase
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerState {
    prev_x: f64,
    prev_y: f64,
    processed_samples: u64,
}

impl Default for DcBlockerState {
    fn default() -> Self {
        Self::new()
    }
}

impl DcBlockerState {
    pub fn new() -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            processed_samples: 0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
        self.processed_samples = 0;
    }

    pub fn prev_x(&self) -> f64 {
        self.prev_x
    }

    pub fn prev_y(&self) -> f64 {
        self.prev_y
    }

    pub fn processed_samples(&self) -> u64 {
        self.processed_samples
    }

    pub fn process_sample(&mut self, config: &DcBlockerConfig, input: f64) -> f64 {
        let g = config.input_gain();
        let mut y = g * (input - self.prev_x) + config.pole_r * self.prev_y;
        if abs_f64(y) < DEFAULT_DENORMAL_FLOOR {
            y = 0.0;
        }
        self.prev_x = input;
        self.prev_y = y;
        self.processed_samples = self.processed_samples.saturating_add(1);
        y
    }

    pub fn process_sample_checked(
        &mut self,
        config: &DcBlockerConfig,
        input: f64,
    ) -> Result<f64, DcBlockerError> {
        if !input.is_finite() {
            return Err(DcBlockerError::NonFiniteSample);
        }
        Ok(self.process_sample(config, input))
    }

    pub fn process_slice(&mut self, config: &DcBlockerConfig, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(config, *sample);
        }
    }

    pub fn process_slice_checked(
        &mut self,
        config: &DcBlockerConfig,
        buffer: &mut [f64],
    ) -> Result<(), DcBlockerError> {
        if buffer.is_empty() {
            return Err(DcBlockerError::EmptyBuffer);
        }
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(DcBlockerError::NonFiniteSample);
            }
        }
        self.process_slice(config, buffer);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerProcessor {
    config: DcBlockerConfig,
    state: DcBlockerState,
}

impl DcBlockerProcessor {
    pub fn new(config: DcBlockerConfig) -> Self {
        Self {
            config,
            state: DcBlockerState::new(),
        }
    }

    pub fn config(&self) -> &DcBlockerConfig {
        &self.config
    }

    pub fn state(&self) -> &DcBlockerState {
        &self.state
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        self.config = DcBlockerConfig::from_cutoff_hz(
            self.config.sample_rate_hz,
            cutoff_hz,
            self.config.mode,
        )?;
        Ok(())
    }

    pub fn set_pole_coefficient(&mut self, pole_r: f64) -> Result<(), DcBlockerError> {
        self.config = DcBlockerConfig::from_pole_coefficient(
            self.config.sample_rate_hz,
            pole_r,
            self.config.mode,
        )?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.state.process_sample(&self.config, input)
    }

    pub fn process_buffer(&mut self, buffer: &mut [f64]) {
        self.state.process_slice(&self.config, buffer);
    }

    pub fn process_buffer_checked(&mut self, buffer: &mut [f64]) -> Result<(), DcBlockerError> {
        self.state.process_slice_checked(&self.config, buffer)
    }

    pub fn measure_mean_dc(buffer: &[f64]) -> Result<f64, DcBlockerError> {
        if buffer.is_empty() {
            return Err(DcBlockerError::EmptyBuffer);
        }
        let mut sum = 0.0;
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(DcBlockerError::NonFiniteSample);
            }
            sum += *sample;
        }
        Ok(sum / buffer.len() as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoDcBlocker {
    config: DcBlockerConfig,
    left: DcBlockerState,
    right: DcBlockerState,
}

impl StereoDcBlocker {
    pub fn new(config: DcBlockerConfig) -> Self {
        Self {
            config,
            left: DcBlockerState::new(),
            right: DcBlockerState::new(),
        }
    }

    pub fn config(&self) -> &DcBlockerConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        (
            self.left.process_sample(&self.config, left_in),
            self.right.process_sample(&self.config, right_in),
        )
    }

    pub fn process_planar(
        &mut self,
        left_buf: &mut [f64],
        right_buf: &mut [f64],
    ) -> Result<(), DcBlockerError> {
        if left_buf.is_empty() || right_buf.is_empty() {
            return Err(DcBlockerError::EmptyBuffer);
        }
        self.left.process_slice_checked(&self.config, left_buf)?;
        self.right.process_slice_checked(&self.config, right_buf)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvergenceReport {
    pub pole_r: f64,
    pub cutoff_hz: f64,
    pub time_constant_samples: f64,
    pub time_constant_ms: f64,
    pub settling_samples_40db: usize,
    pub settling_samples_60db: usize,
    pub residual_after_10ms: f64,
    pub residual_after_100ms: f64,
    pub nyquist_gain: f64,
}

pub fn analyze_convergence(config: &DcBlockerConfig) -> ConvergenceReport {
    let samples_10ms = ceil_to_usize(config.sample_rate_hz * 0.01);
    let samples_100ms = ceil_to_usize(config.sample_rate_hz * 0.1);
    let settling_40 = match config.settling_samples(RATIO_40DB) {
        Ok(v) => v,
        Err(_) => 0,
    };
    let settling_60 = match config.settling_samples(RATIO_60DB) {
        Ok(v) => v,
        Err(_) => 0,
    };
    ConvergenceReport {
        pole_r: config.pole_r(),
        cutoff_hz: config.effective_cutoff_hz(),
        time_constant_samples: config.time_constant_samples(),
        time_constant_ms: config.time_constant_ms(),
        settling_samples_40db: settling_40,
        settling_samples_60db: settling_60,
        residual_after_10ms: config.residual_ratio_after(samples_10ms),
        residual_after_100ms: config.residual_ratio_after(samples_100ms),
        nyquist_gain: config.nyquist_gain(),
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DcBlockerError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(DcBlockerError::InvalidSampleRate);
    }
    Ok(())
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn ceil_to_usize(x: f64) -> usize {
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    let truncated = x as usize;
    if (truncated as f64) < x {
        truncated.saturating_add(1)
    } else {
        truncated
    }
}

fn pow_usize_f64(mut base: f64, mut exp: usize) -> f64 {
    let mut acc = 1.0;
    while exp > 0 {
        if (exp & 1) == 1 {
            acc *= base;
        }
        exp >>= 1;
        if exp > 0 {
            base *= base;
        }
    }
    acc
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..48 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        g = next;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=24 {
        term *= r / (i as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        let step = if exp > 16 { 16 } else { exp };
        value *= (1u64 << step) as f64;
        exp -= step;
    }
    while exp < 0 {
        let step = if exp < -16 { 16 } else { -exp };
        value /= (1u64 << step) as f64;
        exp += step;
    }
    value
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let mut v = x;
    let mut k: i32 = 0;
    while v >= 1.414_213_562_373_095_1 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.707_106_781_186_547_6 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    for i in 1..=30 {
        term *= t2;
        let add = term / ((2 * i + 1) as f64);
        sum += add;
        if abs_f64(add) < 1.0e-16 {
            break;
        }
    }
    2.0 * sum + (k as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn wrap_pi(mut x: f64) -> f64 {
    let turns = (x / TAU) as i64;
    x -= (turns as f64) * TAU;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    x
}

fn sin_f64(x: f64) -> f64 {
    let r = wrap_pi(x);
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    for i in 1..=16 {
        let d = ((2 * i) * (2 * i + 1)) as f64;
        term *= -r2 / d;
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    let r = wrap_pi(x);
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=16 {
        let d = ((2 * i - 1) * (2 * i)) as f64;
        term *= -r2 / d;
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
    }
    sum
}

fn atan_unit(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for i in 1..=40 {
        term *= -x2;
        let add = term / ((2 * i + 1) as f64);
        sum += add;
        if abs_f64(add) < 1.0e-16 {
            break;
        }
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if x > 1.0 {
        return PI * 0.5 - atan_f64(1.0 / x);
    }
    if x < -1.0 {
        return -PI * 0.5 - atan_f64(1.0 / x);
    }
    let ax = abs_f64(x);
    if ax > 0.414_213_562_373_095_1 {
        let reduced = (ax - 1.0) / (ax + 1.0);
        let val = PI * 0.25 + atan_unit(reduced);
        if x < 0.0 { -val } else { val }
    } else {
        atan_unit(x)
    }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        PI * 0.5
    } else if y < 0.0 {
        -PI * 0.5
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
