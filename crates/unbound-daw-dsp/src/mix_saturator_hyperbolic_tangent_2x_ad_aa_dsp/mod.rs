#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_ASYMMETRY_BIAS: f64 = -0.5;
const MAX_ASYMMETRY_BIAS: f64 = 0.5;
const MAX_SINGULARITY_TOLERANCE: f64 = 0.1;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_DRIVE_DB: f64 = 6.0;
const DEFAULT_MIX: f64 = 1.0;
const DEFAULT_OUTPUT_TRIM_DB: f64 = 0.0;
const DEFAULT_ASYMMETRY_BIAS: f64 = 0.0;
const DEFAULT_SINGULARITY_TOLERANCE: f64 = 1.0e-5;
const DEFAULT_OVERSAMPLE_FACTOR: u8 = 2;
const DC_BLOCKER_CUTOFF_HZ: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TanhAdaaError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidAsymmetryBias,
    InvalidSingularityTolerance,
    InvalidOversampleFactor,
}

impl TanhAdaaError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为 8000 至 768000 Hz 之间的有限正数",
            Self::InvalidDriveDb => "驱动增益必须为 0.0 至 36.0 dB 之间的有限数值",
            Self::InvalidMix => "干湿比必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidOutputTrimDb => "输出微调增益必须为 -24.0 至 24.0 dB 之间的有限数值",
            Self::InvalidAsymmetryBias => "磁带不对称偏置必须为 -0.5 至 0.5 之间的有限数值",
            Self::InvalidSingularityTolerance => "奇点回退阈值必须为 0.0 至 0.1 之间的有限正数",
            Self::InvalidOversampleFactor => "过采样倍率仅支持 1 或 2",
        }
    }
}

impl fmt::Display for TanhAdaaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TanhAdaaConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub asymmetry_bias: f64,
    pub enable_drive_compensation: bool,
    pub singularity_tolerance: f64,
    pub oversample_factor: u8,
}

impl Default for TanhAdaaConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            drive_db: DEFAULT_DRIVE_DB,
            mix: DEFAULT_MIX,
            output_trim_db: DEFAULT_OUTPUT_TRIM_DB,
            asymmetry_bias: DEFAULT_ASYMMETRY_BIAS,
            enable_drive_compensation: true,
            singularity_tolerance: DEFAULT_SINGULARITY_TOLERANCE,
            oversample_factor: DEFAULT_OVERSAMPLE_FACTOR,
        }
    }
}

impl TanhAdaaConfig {
    pub fn validate(&self) -> Result<(), TanhAdaaError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TanhAdaaError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TanhAdaaError::InvalidDriveDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TanhAdaaError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TanhAdaaError::InvalidOutputTrimDb);
        }
        if !self.asymmetry_bias.is_finite()
            || self.asymmetry_bias < MIN_ASYMMETRY_BIAS
            || self.asymmetry_bias > MAX_ASYMMETRY_BIAS
        {
            return Err(TanhAdaaError::InvalidAsymmetryBias);
        }
        if !self.singularity_tolerance.is_finite()
            || self.singularity_tolerance <= 0.0
            || self.singularity_tolerance > MAX_SINGULARITY_TOLERANCE
        {
            return Err(TanhAdaaError::InvalidSingularityTolerance);
        }
        if self.oversample_factor != 1 && self.oversample_factor != 2 {
            return Err(TanhAdaaError::InvalidOversampleFactor);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TanhAdaaMetrics {
    pub processed_samples: u64,
    pub singularity_fallbacks: u64,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub drive_gain_linear: f64,
    pub compensation_linear: f64,
    pub last_sample_used_fallback: bool,
}

#[derive(Debug, Clone, Copy)]
struct TanhAdaaDerived {
    drive_linear: f64,
    compensation_linear: f64,
    output_trim_linear: f64,
    bias_tanh: f64,
    dc_pole: f64,
}

impl TanhAdaaDerived {
    fn from_config(config: &TanhAdaaConfig) -> Self {
        let drive_linear = db_to_linear_f64(config.drive_db);
        let compensation_linear = if config.enable_drive_compensation {
            compute_drive_compensation_linear(drive_linear)
        } else {
            1.0
        };
        let output_trim_linear = db_to_linear_f64(config.output_trim_db);
        let bias_tanh = tanh_f64(config.asymmetry_bias);
        let omega = 2.0 * core::f64::consts::PI * DC_BLOCKER_CUTOFF_HZ / config.sample_rate_hz;
        let dc_pole = (1.0 - omega).clamp(0.90, 0.9999);
        Self {
            drive_linear,
            compensation_linear,
            output_trim_linear,
            bias_tanh,
            dc_pole,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    prev_x: f64,
    prev_f1: f64,
    prev_raw_driven: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    has_history: bool,
}

impl ChannelState {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TanhAdaaSaturatorDsp {
    config: TanhAdaaConfig,
    derived: TanhAdaaDerived,
    state: ChannelState,
    metrics: TanhAdaaMetrics,
}

impl TanhAdaaSaturatorDsp {
    pub fn new(config: TanhAdaaConfig) -> Result<Self, TanhAdaaError> {
        config.validate()?;
        let derived = TanhAdaaDerived::from_config(&config);
        let metrics = TanhAdaaMetrics {
            drive_gain_linear: derived.drive_linear,
            compensation_linear: derived.compensation_linear,
            ..TanhAdaaMetrics::default()
        };
        Ok(Self {
            config,
            derived,
            state: ChannelState::default(),
            metrics,
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f64) -> Result<Self, TanhAdaaError> {
        let config = TanhAdaaConfig {
            sample_rate_hz,
            ..TanhAdaaConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> TanhAdaaConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TanhAdaaConfig) -> Result<(), TanhAdaaError> {
        config.validate()?;
        self.config = config;
        self.derived = TanhAdaaDerived::from_config(&self.config);
        self.metrics.drive_gain_linear = self.derived.drive_linear;
        self.metrics.compensation_linear = self.derived.compensation_linear;
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), TanhAdaaError> {
        let next = TanhAdaaConfig {
            drive_db,
            ..self.config
        };
        self.set_config(next)
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), TanhAdaaError> {
        let next = TanhAdaaConfig { mix, ..self.config };
        self.set_config(next)
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f64) -> Result<(), TanhAdaaError> {
        let next = TanhAdaaConfig {
            output_trim_db,
            ..self.config
        };
        self.set_config(next)
    }

    pub fn set_asymmetry_bias(&mut self, asymmetry_bias: f64) -> Result<(), TanhAdaaError> {
        let next = TanhAdaaConfig {
            asymmetry_bias,
            ..self.config
        };
        self.set_config(next)
    }

    pub fn set_drive_compensation(&mut self, enabled: bool) {
        self.config.enable_drive_compensation = enabled;
        self.derived = TanhAdaaDerived::from_config(&self.config);
        self.metrics.drive_gain_linear = self.derived.drive_linear;
        self.metrics.compensation_linear = self.derived.compensation_linear;
    }

    pub fn set_oversample_factor(&mut self, oversample_factor: u8) -> Result<(), TanhAdaaError> {
        let next = TanhAdaaConfig {
            oversample_factor,
            ..self.config
        };
        self.set_config(next)
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.metrics.last_sample_used_fallback = false;
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = TanhAdaaMetrics {
            drive_gain_linear: self.derived.drive_linear,
            compensation_linear: self.derived.compensation_linear,
            ..TanhAdaaMetrics::default()
        };
    }

    pub fn metrics(&self) -> TanhAdaaMetrics {
        self.metrics
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.oversample_factor == 2 {
            1
        } else {
            0
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        let out = self.process_sample_f64(safe_in as f64) as f32;
        if out.is_finite() { out } else { 0.0 }
    }

    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample_f64(input);
        let in_abs = dry.abs() as f32;
        if in_abs > self.metrics.peak_input_abs {
            self.metrics.peak_input_abs = in_abs;
        }

        let driven = dry * self.derived.drive_linear;
        let wet_raw = if self.config.oversample_factor == 2 {
            if !self.state.has_history {
                self.state.prev_raw_driven = driven;
            }
            let mid_driven = 0.5 * (self.state.prev_raw_driven + driven);
            let s0 = self.step_adaa(mid_driven);
            let s1 = self.step_adaa(driven);
            self.state.prev_raw_driven = driven;
            0.5 * (s0 + s1)
        } else {
            let s = self.step_adaa(driven);
            self.state.prev_raw_driven = driven;
            s
        };

        let dc_cleaned = if self.config.asymmetry_bias.abs() > 0.0 {
            let y = wet_raw - self.state.dc_prev_in + self.derived.dc_pole * self.state.dc_prev_out;
            self.state.dc_prev_in = wet_raw;
            self.state.dc_prev_out = sanitize_sample_f64(y);
            self.state.dc_prev_out
        } else {
            wet_raw
        };

        let compensated = dc_cleaned * self.derived.compensation_linear;
        let blended = dry + self.config.mix * (compensated - dry);
        let out = sanitize_sample_f64(blended * self.derived.output_trim_linear);

        let out_abs = out.abs() as f32;
        if out_abs > self.metrics.peak_output_abs {
            self.metrics.peak_output_abs = out_abs;
        }
        self.metrics.processed_samples = self.metrics.processed_samples.saturating_add(1);
        out
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_into(&mut self, input: &[f32], output: &mut [f32]) -> usize {
        let count = input.len().min(output.len());
        let mut idx = 0;
        while idx < count {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        count
    }

    fn step_adaa(&mut self, x: f64) -> f64 {
        let shifted = x + self.config.asymmetry_bias;
        let f1 = ln_cosh_f64(shifted) - x * self.derived.bias_tanh;

        if !self.state.has_history {
            self.state.prev_x = x;
            self.state.prev_f1 = f1;
            self.state.has_history = true;
            let initial = tanh_f64(shifted) - self.derived.bias_tanh;
            self.metrics.last_sample_used_fallback = true;
            self.metrics.singularity_fallbacks =
                self.metrics.singularity_fallbacks.saturating_add(1);
            return initial;
        }

        let dx = x - self.state.prev_x;
        let (y, used_fallback) = if dx.abs() <= self.config.singularity_tolerance {
            let x_mid = 0.5 * (x + self.state.prev_x);
            (
                tanh_f64(x_mid + self.config.asymmetry_bias) - self.derived.bias_tanh,
                true,
            )
        } else {
            let raw = (f1 - self.state.prev_f1) / dx;
            if raw.is_finite() {
                (raw, false)
            } else {
                let x_mid = 0.5 * (x + self.state.prev_x);
                (
                    tanh_f64(x_mid + self.config.asymmetry_bias) - self.derived.bias_tanh,
                    true,
                )
            }
        };

        self.state.prev_x = x;
        self.state.prev_f1 = f1;
        self.metrics.last_sample_used_fallback = used_fallback;
        if used_fallback {
            self.metrics.singularity_fallbacks =
                self.metrics.singularity_fallbacks.saturating_add(1);
        }
        sanitize_sample_f64(y)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoTanhAdaaSaturatorDsp {
    left: TanhAdaaSaturatorDsp,
    right: TanhAdaaSaturatorDsp,
}

impl StereoTanhAdaaSaturatorDsp {
    pub fn new(config: TanhAdaaConfig) -> Result<Self, TanhAdaaError> {
        let left = TanhAdaaSaturatorDsp::new(config)?;
        let right = TanhAdaaSaturatorDsp::new(config)?;
        Ok(Self { left, right })
    }

    pub fn with_sample_rate(sample_rate_hz: f64) -> Result<Self, TanhAdaaError> {
        let config = TanhAdaaConfig {
            sample_rate_hz,
            ..TanhAdaaConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> TanhAdaaConfig {
        self.left.config()
    }

    pub fn set_config(&mut self, config: TanhAdaaConfig) -> Result<(), TanhAdaaError> {
        self.left.set_config(config)?;
        self.right.set_config(config)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_blocks(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let count = left.len().min(right.len());
        let mut idx = 0;
        while idx < count {
            left[idx] = self.left.process_sample(left[idx]);
            right[idx] = self.right.process_sample(right[idx]);
            idx += 1;
        }
        count
    }

    pub fn left_metrics(&self) -> TanhAdaaMetrics {
        self.left.metrics()
    }

    pub fn right_metrics(&self) -> TanhAdaaMetrics {
        self.right.metrics()
    }

    pub fn latency_samples(&self) -> usize {
        self.left.latency_samples()
    }
}

pub fn tanh_adaa_antiderivative_sat(x: f64, prev_x: f64, bias: f64, tolerance: f64) -> (f64, bool) {
    let x_safe = sanitize_sample_f64(x);
    let prev_safe = sanitize_sample_f64(prev_x);
    let bias_safe = if bias.is_finite() {
        bias.clamp(MIN_ASYMMETRY_BIAS, MAX_ASYMMETRY_BIAS)
    } else {
        0.0
    };
    let tol = if tolerance.is_finite() && tolerance > 0.0 {
        tolerance
    } else {
        DEFAULT_SINGULARITY_TOLERANCE
    };
    let bias_tanh = tanh_f64(bias_safe);
    let dx = x_safe - prev_safe;
    if dx.abs() <= tol {
        let mid = 0.5 * (x_safe + prev_safe);
        let y = tanh_f64(mid + bias_safe) - bias_tanh;
        return (sanitize_sample_f64(y), true);
    }
    let f1_curr = ln_cosh_f64(x_safe + bias_safe) - x_safe * bias_tanh;
    let f1_prev = ln_cosh_f64(prev_safe + bias_safe) - prev_safe * bias_tanh;
    let diff = (f1_curr - f1_prev) / dx;
    if diff.is_finite() {
        (sanitize_sample_f64(diff), false)
    } else {
        let mid = 0.5 * (x_safe + prev_safe);
        let y = tanh_f64(mid + bias_safe) - bias_tanh;
        (sanitize_sample_f64(y), true)
    }
}

pub fn compute_drive_compensation_linear(drive_linear: f64) -> f64 {
    let safe_drive = if drive_linear.is_finite() && drive_linear > 0.0 {
        drive_linear
    } else {
        1.0
    };
    let ref_out = tanh_f64(safe_drive);
    if !ref_out.is_finite() || ref_out < 1.0e-6 {
        return 1.0;
    }
    let unity_norm = tanh_f64(1.0);
    let comp = unity_norm / ref_out;
    if comp.is_finite() && comp > 0.0 {
        comp.clamp(0.05, 4.0)
    } else {
        1.0
    }
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    exp_f64(db * (LN_10 / 20.0))
}

pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { -1.0 };
    }
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let ax = x.abs();
    if ax < 1.0e-4 {
        let x2 = x * x;
        return x * (1.0 - x2 * (1.0 / 3.0));
    }
    let e = exp_f64(-2.0 * ax);
    let y = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -y } else { y }
}

pub fn ln_cosh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax < 0.05 {
        let x2 = x * x;
        return x2 * (0.5 + x2 * (-1.0 / 12.0 + x2 * (1.0 / 45.0 - x2 * (17.0 / 2520.0))));
    }
    if ax > 20.0 {
        return ax - LN_2;
    }
    let t = exp_f64(-2.0 * ax);
    ax - LN_2 + ln_f64(1.0 + t)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_f = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i64;
    let r = clamped - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let exp_bits = (k + 1023).clamp(1, 2046) as u64;
    let scale = f64::from_bits(exp_bits << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut exp = raw_exp - 1023;
    let mut m = f64::from_bits(mant_bits | (1023u64 << 52));
    if m < SQRT_HALF {
        m *= 2.0;
        exp -= 1;
    } else if m > 1.0 / SQRT_HALF {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut pow = u;
    let mut sum = u;
    let mut k = 3;
    while k <= 17 {
        pow *= u2;
        sum += pow / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn sanitize_sample_f64(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

#[cfg(test)]
mod tests;
