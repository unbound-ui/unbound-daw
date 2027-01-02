#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 0.5;
const MIN_POLE_RADIUS: f64 = 0.5;
const MAX_POLE_RADIUS: f64 = 0.999_99;
const POLE_CONVERGENCE_EPS: f64 = 1.0e-7;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 20.0;
const DEFAULT_CONVERGENCE_RATE: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidPoleRadius,
    InvalidConvergenceRate,
    InvalidBlockLength,
    InvalidChannelIndex,
    NonFiniteSample,
}

impl DcBlockerError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 1000Hz 至 768000Hz 范围内",
            Self::InvalidCutoffHz => "截止频率必须为有限正数且严格小于奈奎斯特频率",
            Self::InvalidPoleRadius => "极点半径必须为有限值且位于 [0.5, 0.99999] 区间",
            Self::InvalidConvergenceRate => "极点收敛系数必须为有限值且位于 (0, 1] 区间",
            Self::InvalidBlockLength => "输入与输出音频缓冲区长度不一致",
            Self::InvalidChannelIndex => "声道索引超出有效范围",
            Self::NonFiniteSample => "输入音频采样包含非有限值",
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for DcBlockerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub convergence_rate: f64,
    pub normalize_nyquist: bool,
    pub seed_first_sample: bool,
    pub bypass: bool,
}

impl Default for DcBlockerConfig {
    fn default() -> Self {
        Self::standard_48khz()
    }
}

impl DcBlockerConfig {
    pub fn standard_48khz() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            convergence_rate: DEFAULT_CONVERGENCE_RATE,
            normalize_nyquist: true,
            seed_first_sample: false,
            bypass: false,
        }
    }

    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Result<Self, DcBlockerError> {
        let cfg = Self {
            sample_rate_hz,
            cutoff_hz,
            convergence_rate: DEFAULT_CONVERGENCE_RATE,
            normalize_nyquist: true,
            seed_first_sample: false,
            bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_sample_rate(mut self, sample_rate_hz: f64) -> Result<Self, DcBlockerError> {
        self.sample_rate_hz = sample_rate_hz;
        self.validate()?;
        Ok(self)
    }

    pub fn with_cutoff_hz(mut self, cutoff_hz: f64) -> Result<Self, DcBlockerError> {
        self.cutoff_hz = cutoff_hz;
        self.validate()?;
        Ok(self)
    }

    pub fn with_convergence_rate(mut self, convergence_rate: f64) -> Result<Self, DcBlockerError> {
        self.convergence_rate = convergence_rate;
        self.validate()?;
        Ok(self)
    }

    pub fn with_normalize_nyquist(mut self, normalize_nyquist: bool) -> Self {
        self.normalize_nyquist = normalize_nyquist;
        self
    }

    pub fn with_seed_first_sample(mut self, seed_first_sample: bool) -> Self {
        self.seed_first_sample = seed_first_sample;
        self
    }

    pub fn with_bypass(mut self, bypass: bool) -> Self {
        self.bypass = bypass;
        self
    }

    pub fn validate(&self) -> Result<(), DcBlockerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz >= nyquist
        {
            return Err(DcBlockerError::InvalidCutoffHz);
        }
        if !self.convergence_rate.is_finite()
            || self.convergence_rate <= 0.0
            || self.convergence_rate > 1.0
        {
            return Err(DcBlockerError::InvalidConvergenceRate);
        }
        Ok(())
    }

    pub fn target_pole_radius(&self) -> f64 {
        let omega = 2.0 * PI * self.cutoff_hz / self.sample_rate_hz;
        clamp_pole(exp_neg(omega))
    }

    pub fn nyquist_gain(&self) -> f64 {
        if self.normalize_nyquist {
            0.5 * (1.0 + self.target_pole_radius())
        } else {
            1.0
        }
    }

    pub fn estimated_settle_samples(&self, tolerance_ratio: f64) -> usize {
        let tol = if tolerance_ratio.is_finite() && tolerance_ratio > 0.0 && tolerance_ratio < 1.0 {
            tolerance_ratio
        } else {
            0.001
        };
        let r = self.target_pole_radius();
        let ln_r = ln_approx(r);
        if !ln_r.is_finite() || ln_r >= 0.0 {
            return 1;
        }
        let n = ln_approx(tol) / ln_r;
        if !n.is_finite() || n <= 1.0 {
            1
        } else {
            n as usize + 1
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerTelemetry {
    pub current_pole: f64,
    pub target_pole: f64,
    pub pole_error: f64,
    pub is_converged: bool,
    pub nyquist_gain: f64,
    pub last_dc_estimate: f64,
    pub peak_abs_output: f64,
    pub samples_processed: u64,
    pub non_finite_sanitized: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleDcBlocker {
    config: DcBlockerConfig,
    prev_input: f64,
    prev_output: f64,
    current_pole: f64,
    target_pole: f64,
    last_dc_estimate: f64,
    peak_abs_output: f64,
    samples_processed: u64,
    non_finite_sanitized: u64,
    primed: bool,
}

impl OnePoleDcBlocker {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        config.validate()?;
        let pole = config.target_pole_radius();
        Ok(Self {
            config,
            prev_input: 0.0,
            prev_output: 0.0,
            current_pole: pole,
            target_pole: pole,
            last_dc_estimate: 0.0,
            peak_abs_output: 0.0,
            samples_processed: 0,
            non_finite_sanitized: 0,
            primed: false,
        })
    }

    pub fn from_pole_radius(sample_rate_hz: f64, pole_radius: f64) -> Result<Self, DcBlockerError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if !pole_radius.is_finite()
            || pole_radius < MIN_POLE_RADIUS
            || pole_radius > MAX_POLE_RADIUS
        {
            return Err(DcBlockerError::InvalidPoleRadius);
        }
        let cutoff_hz = (-ln_approx(pole_radius) * sample_rate_hz / (2.0 * PI))
            .clamp(MIN_CUTOFF_HZ, 0.49 * sample_rate_hz);
        let config = DcBlockerConfig {
            sample_rate_hz,
            cutoff_hz,
            convergence_rate: DEFAULT_CONVERGENCE_RATE,
            normalize_nyquist: true,
            seed_first_sample: false,
            bypass: false,
        };
        Ok(Self {
            config,
            prev_input: 0.0,
            prev_output: 0.0,
            current_pole: pole_radius,
            target_pole: pole_radius,
            last_dc_estimate: 0.0,
            peak_abs_output: 0.0,
            samples_processed: 0,
            non_finite_sanitized: 0,
            primed: false,
        })
    }

    pub fn config(&self) -> &DcBlockerConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.prev_input = 0.0;
        self.prev_output = 0.0;
        self.current_pole = self.target_pole;
        self.last_dc_estimate = 0.0;
        self.peak_abs_output = 0.0;
        self.samples_processed = 0;
        self.non_finite_sanitized = 0;
        self.primed = false;
    }

    pub fn reconfigure(&mut self, config: DcBlockerConfig) -> Result<(), DcBlockerError> {
        config.validate()?;
        self.config = config;
        self.target_pole = config.target_pole_radius();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), DcBlockerError> {
        let updated = self.config.with_sample_rate(sample_rate_hz)?;
        self.reconfigure(updated)
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        let updated = self.config.with_cutoff_hz(cutoff_hz)?;
        self.reconfigure(updated)
    }

    pub fn set_pole_radius(&mut self, pole_radius: f64) -> Result<(), DcBlockerError> {
        if !pole_radius.is_finite()
            || pole_radius < MIN_POLE_RADIUS
            || pole_radius > MAX_POLE_RADIUS
        {
            return Err(DcBlockerError::InvalidPoleRadius);
        }
        self.target_pole = pole_radius;
        let cutoff_hz = (-ln_approx(pole_radius) * self.config.sample_rate_hz / (2.0 * PI))
            .clamp(MIN_CUTOFF_HZ, 0.49 * self.config.sample_rate_hz);
        self.config.cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_pole_to_target(&mut self) {
        self.current_pole = self.target_pole;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            input
        } else {
            self.non_finite_sanitized = self.non_finite_sanitized.saturating_add(1);
            0.0
        };

        self.samples_processed = self.samples_processed.saturating_add(1);
        self.advance_pole();

        if self.config.bypass {
            self.prev_input = x;
            self.prev_output = 0.0;
            self.last_dc_estimate = 0.0;
            self.primed = true;
            let abs_x = abs_f64(x);
            if abs_x > self.peak_abs_output {
                self.peak_abs_output = abs_x;
            }
            return x;
        }

        if !self.primed && self.config.seed_first_sample {
            self.prev_input = x;
            self.prev_output = 0.0;
            self.last_dc_estimate = x;
            self.primed = true;
            return 0.0;
        }

        self.primed = true;
        let r = self.current_pole;
        let raw_y = x - self.prev_input + r * self.prev_output;
        let safe_raw_y = if raw_y.is_finite() { raw_y } else { 0.0 };

        self.prev_input = x;
        self.prev_output = safe_raw_y;

        let gain = if self.config.normalize_nyquist {
            0.5 * (1.0 + r)
        } else {
            1.0
        };
        let out = safe_raw_y * gain;
        self.last_dc_estimate = x - out;
        let abs_out = abs_f64(out);
        if abs_out > self.peak_abs_output {
            self.peak_abs_output = abs_out;
        }
        out
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(input as f64) as f32
    }

    pub fn process_sample_checked(&mut self, input: f64) -> Result<f64, DcBlockerError> {
        if !input.is_finite() {
            return Err(DcBlockerError::NonFiniteSample);
        }
        Ok(self.process_sample(input))
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DcBlockerError> {
        if input.len() != output.len() {
            return Err(DcBlockerError::InvalidBlockLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f32_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f32(*sample);
        }
    }

    pub fn magnitude_response_at(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        let nyquist = 0.5 * self.config.sample_rate_hz;
        let clamped_f = freq_hz.min(nyquist);
        let omega = 2.0 * PI * clamped_f / self.config.sample_rate_hz;
        let cos_w = cos_approx(omega);
        let r = self.current_pole;
        let gain = if self.config.normalize_nyquist {
            0.5 * (1.0 + r)
        } else {
            1.0
        };
        let num_sq = (2.0 * (1.0 - cos_w)).max(0.0);
        let den_sq = (1.0 + r * r - 2.0 * r * cos_w).max(1.0e-18);
        gain * sqrt_approx(num_sq / den_sq)
    }

    pub fn dc_estimate(&self) -> f64 {
        self.last_dc_estimate
    }

    pub fn telemetry(&self) -> DcBlockerTelemetry {
        let pole_error = abs_f64(self.target_pole - self.current_pole);
        let nyquist_gain = if self.config.normalize_nyquist {
            0.5 * (1.0 + self.current_pole)
        } else {
            1.0
        };
        DcBlockerTelemetry {
            current_pole: self.current_pole,
            target_pole: self.target_pole,
            pole_error,
            is_converged: pole_error <= POLE_CONVERGENCE_EPS,
            nyquist_gain,
            last_dc_estimate: self.last_dc_estimate,
            peak_abs_output: self.peak_abs_output,
            samples_processed: self.samples_processed,
            non_finite_sanitized: self.non_finite_sanitized,
        }
    }

    fn advance_pole(&mut self) {
        let diff = self.target_pole - self.current_pole;
        if abs_f64(diff) <= POLE_CONVERGENCE_EPS {
            self.current_pole = self.target_pole;
        } else {
            self.current_pole = clamp_pole(self.current_pole + diff * self.config.convergence_rate);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerBank<const CHANNELS: usize> {
    channels: [OnePoleDcBlocker; CHANNELS],
}

impl<const CHANNELS: usize> DcBlockerBank<CHANNELS> {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        let blocker = OnePoleDcBlocker::new(config)?;
        Ok(Self {
            channels: [blocker; CHANNELS],
        })
    }

    pub fn reset(&mut self) {
        for ch in self.channels.iter_mut() {
            ch.reset();
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), DcBlockerError> {
        for ch in self.channels.iter_mut() {
            ch.set_sample_rate(sample_rate_hz)?;
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        for ch in self.channels.iter_mut() {
            ch.set_cutoff_hz(cutoff_hz)?;
        }
        Ok(())
    }

    pub fn process_frame(&mut self, input: &[f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut out = [0.0; CHANNELS];
        for idx in 0..CHANNELS {
            out[idx] = self.channels[idx].process_sample(input[idx]);
        }
        out
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), DcBlockerError> {
        if CHANNELS == 0 || buffer.len() % CHANNELS != 0 {
            return Err(DcBlockerError::InvalidBlockLength);
        }
        for frame in buffer.chunks_exact_mut(CHANNELS) {
            for idx in 0..CHANNELS {
                frame[idx] = self.channels[idx].process_sample(frame[idx]);
            }
        }
        Ok(())
    }

    pub fn channel(&self, index: usize) -> Result<&OnePoleDcBlocker, DcBlockerError> {
        self.channels
            .get(index)
            .ok_or(DcBlockerError::InvalidChannelIndex)
    }

    pub fn channel_mut(&mut self, index: usize) -> Result<&mut OnePoleDcBlocker, DcBlockerError> {
        self.channels
            .get_mut(index)
            .ok_or(DcBlockerError::InvalidChannelIndex)
    }
}

fn clamp_pole(pole: f64) -> f64 {
    if !pole.is_finite() {
        MAX_POLE_RADIUS
    } else {
        pole.clamp(MIN_POLE_RADIUS, MAX_POLE_RADIUS)
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn exp_neg(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x > 40.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut halvings: u32 = 0;
    while scaled > 0.25 {
        scaled *= 0.5;
        halvings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=12 {
        term *= -scaled / (k as f64);
        sum += term;
    }
    let mut result = sum.max(0.0);
    for _ in 0..halvings {
        result *= result;
    }
    result
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NAN;
    }
    let mut v = x;
    let mut exp2_adj: i32 = 0;
    while v > 1.414_213_562_373_095_1 {
        v *= 0.5;
        exp2_adj += 1;
    }
    while v < 0.707_106_781_186_547_6 {
        v *= 2.0;
        exp2_adj -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    for k in 0..10 {
        let denom = (2 * k + 1) as f64;
        sum += power / denom;
        power *= t2;
    }
    2.0 * sum + (exp2_adj as f64) * core::f64::consts::LN_2
}

fn cos_approx(x: f64) -> f64 {
    let mut a = abs_f64(x);
    let two_pi = 2.0 * PI;
    if a >= two_pi {
        let turns = (a / two_pi) as u64;
        a -= (turns as f64) * two_pi;
    }
    if a > PI {
        a = two_pi - a;
    }
    let sign = if a > 0.5 * PI {
        a = PI - a;
        -1.0
    } else {
        1.0
    };
    let a2 = a * a;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=8 {
        let n = (2 * k - 1) as f64;
        let m = (2 * k) as f64;
        term *= -a2 / (n * m);
        sum += term;
    }
    sign * sum
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x } else { 1.0 };
    for _ in 0..24 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * next {
            return next;
        }
        guess = next;
    }
    guess
}

#[cfg(test)]
mod tests;
