#![cfg_attr(not(test), no_std)]

use core::f32::consts::{FRAC_PI_2, PI, TAU};
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const INTERP_GUARD_SAMPLES: usize = 4;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DELAY_MS: f32 = 0.1;
const MAX_DELAY_MS: f32 = 20.0;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.98;
const FEEDBACK_CLAMP_LIMIT: f32 = 4.0;
const DENORMAL_GUARD: f32 = 1.0e-20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombFlangerError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidDepthMs,
    InvalidLfoRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidPhaseOffset,
    DelayExceedsBuffer,
    BufferTooSmall,
    OddStereoLength,
    NonFiniteInput,
}

impl CombFlangerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 Hz 至 192000 Hz 之间的有限数值",
            Self::InvalidDelayMs => "基础延迟时间必须是 0.1 ms 至 20.0 ms 之间的有限数值",
            Self::InvalidDepthMs => "调制深度必须是 0.0 ms 至 20.0 ms 之间的有限数值",
            Self::InvalidLfoRateHz => "低频振荡器速率必须是 0.0 Hz 至 20.0 Hz 之间的有限数值",
            Self::InvalidFeedback => "反馈系数必须是 -0.98 至 0.98 之间的有限数值",
            Self::InvalidMix => "干湿混合比必须是 0.0 至 1.0 之间的有限数值",
            Self::InvalidPhaseOffset => "声道相位偏移必须是 0.0 至 1.0 之间的有限数值",
            Self::DelayExceedsBuffer => "基础延迟与调制深度之和超过缓冲区安全上限",
            Self::BufferTooSmall => "输出缓冲区长度小于输入缓冲区长度",
            Self::OddStereoLength => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for CombFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombFlangerConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub feedback: f32,
    pub polarity: FeedbackPolarity,
    pub mix: f32,
    pub lfo_phase_offset: f32,
    pub interpolation: InterpolationMode,
}

impl CombFlangerConfig {
    pub fn new_default(sample_rate_hz: f32) -> Result<Self, CombFlangerError> {
        let cfg = Self {
            sample_rate_hz,
            base_delay_ms: 1.5,
            depth_ms: 2.0,
            lfo_rate_hz: 0.4,
            feedback: 0.5,
            polarity: FeedbackPolarity::Positive,
            mix: 0.5,
            lfo_phase_offset: 0.25,
            interpolation: InterpolationMode::CubicHermite,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CombFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CombFlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_DELAY_MS
            || self.base_delay_ms > MAX_DELAY_MS
        {
            return Err(CombFlangerError::InvalidDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DELAY_MS {
            return Err(CombFlangerError::InvalidDepthMs);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.0
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(CombFlangerError::InvalidLfoRateHz);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(CombFlangerError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(CombFlangerError::InvalidMix);
        }
        if !self.lfo_phase_offset.is_finite()
            || self.lfo_phase_offset < 0.0
            || self.lfo_phase_offset > 1.0
        {
            return Err(CombFlangerError::InvalidPhaseOffset);
        }
        let max_delay_ms = self.base_delay_ms + self.depth_ms;
        let max_delay_samples = max_delay_ms * 0.001 * self.sample_rate_hz;
        let safe_limit = (MAX_DELAY_SAMPLES - INTERP_GUARD_SAMPLES) as f32;
        if max_delay_samples > safe_limit {
            return Err(CombFlangerError::DelayExceedsBuffer);
        }
        Ok(())
    }
}

fn wrap_unit_phase(mut phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    while phase >= 1.0 {
        phase -= 1.0;
    }
    while phase < 0.0 {
        phase += 1.0;
    }
    phase
}

fn sin_radians_approx(radians: f32) -> f32 {
    let mut x = radians;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0
}

fn cos_radians_approx(radians: f32) -> f32 {
    sin_radians_approx(radians + FRAC_PI_2)
}

fn sine_unit_phase(phase: f32) -> f32 {
    let wrapped = wrap_unit_phase(phase);
    sin_radians_approx(wrapped * TAU)
}

fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_GUARD {
        0.0
    } else {
        sample
    }
}

fn lerp(a: f32, b: f32, frac: f32) -> f32 {
    a + (b - a) * frac
}

fn cubic_hermite(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

fn sqrt_approx(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut est = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let mut iter = 0;
    while iter < 12 {
        est = 0.5 * (est + value / est);
        iter += 1;
    }
    est
}

#[derive(Clone, Debug)]
pub struct CombFlangerCore {
    config: CombFlangerConfig,
    delay_line: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    lfo_phase: f32,
}

impl CombFlangerCore {
    pub fn new(config: CombFlangerConfig) -> Result<Self, CombFlangerError> {
        config.validate()?;
        Ok(Self {
            config,
            delay_line: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            lfo_phase: 0.0,
        })
    }

    pub fn config(&self) -> CombFlangerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: CombFlangerConfig) -> Result<(), CombFlangerError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn set_lfo_phase(&mut self, phase: f32) -> Result<(), CombFlangerError> {
        if !phase.is_finite() {
            return Err(CombFlangerError::InvalidPhaseOffset);
        }
        self.lfo_phase = wrap_unit_phase(phase);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_line = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
        self.lfo_phase = 0.0;
    }

    pub fn current_lfo_phase(&self) -> f32 {
        self.lfo_phase
    }

    pub fn effective_feedback(&self) -> f32 {
        let sign = match self.config.polarity {
            FeedbackPolarity::Positive => 1.0,
            FeedbackPolarity::Negative => -1.0,
        };
        (self.config.feedback * sign).clamp(-MAX_FEEDBACK_ABS, MAX_FEEDBACK_ABS)
    }

    pub fn current_delay_samples(&self) -> f32 {
        let lfo = sine_unit_phase(self.lfo_phase);
        let mod_ms = self.config.base_delay_ms + self.config.depth_ms * 0.5 * (1.0 + lfo);
        let clamped_ms = mod_ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS);
        let safe_limit = (MAX_DELAY_SAMPLES - INTERP_GUARD_SAMPLES) as f32;
        (clamped_ms * 0.001 * self.config.sample_rate_hz).clamp(1.0, safe_limit)
    }

    fn read_ring(&self, offset_from_write: isize) -> f32 {
        let len = MAX_DELAY_SAMPLES as isize;
        let idx = ((self.write_index as isize) - offset_from_write).rem_euclid(len) as usize;
        self.delay_line[idx]
    }

    fn read_delayed(&self, delay_samples: f32) -> f32 {
        let whole = delay_samples as isize;
        let frac = delay_samples - (whole as f32);
        match self.config.interpolation {
            InterpolationMode::Linear => {
                let s0 = self.read_ring(whole);
                let s1 = self.read_ring(whole + 1);
                lerp(s0, s1, frac)
            }
            InterpolationMode::CubicHermite => {
                let y0 = self.read_ring(whole - 1);
                let y1 = self.read_ring(whole);
                let y2 = self.read_ring(whole + 1);
                let y3 = self.read_ring(whole + 2);
                cubic_hermite(y0, y1, y2, y3, frac)
            }
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let delay_samples = self.current_delay_samples();
        let delayed = sanitize_sample(self.read_delayed(delay_samples));
        let fb = self.effective_feedback();
        let fed = (dry + fb * delayed).clamp(-FEEDBACK_CLAMP_LIMIT, FEEDBACK_CLAMP_LIMIT);
        self.delay_line[self.write_index] = sanitize_sample(fed);
        self.write_index = (self.write_index + 1) % MAX_DELAY_SAMPLES;
        let step = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.lfo_phase = wrap_unit_phase(self.lfo_phase + step);
        let out = dry * (1.0 - self.config.mix) + delayed * self.config.mix;
        sanitize_sample(out)
    }

    pub fn process_sample_checked(&mut self, input: f32) -> Result<f32, CombFlangerError> {
        if !input.is_finite() {
            return Err(CombFlangerError::NonFiniteInput);
        }
        Ok(self.process_sample(input))
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CombFlangerError> {
        if output.len() < input.len() {
            return Err(CombFlangerError::BufferTooSmall);
        }
        let mut idx = 0;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        let mut idx = 0;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx]);
            idx += 1;
        }
    }

    pub fn static_magnitude_response(&self, freq_hz: f32, delay_samples: f32) -> f32 {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let angle = omega * delay_samples;
        let c = cos_radians_approx(angle);
        let s = sin_radians_approx(angle);
        let g = self.effective_feedback();
        let m = self.config.mix;
        let dry = 1.0 - m;
        let num_re = dry + (m - g * dry) * c;
        let num_im = -(m - g * dry) * s;
        let den_re = 1.0 - g * c;
        let den_im = g * s;
        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= DENORMAL_GUARD {
            return 0.0;
        }
        sqrt_approx(num_mag_sq / den_mag_sq)
    }
}

#[derive(Clone, Debug)]
pub struct StereoCombFlanger {
    left: CombFlangerCore,
    right: CombFlangerCore,
}

impl StereoCombFlanger {
    pub fn new(config: CombFlangerConfig) -> Result<Self, CombFlangerError> {
        let left = CombFlangerCore::new(config)?;
        let mut right = CombFlangerCore::new(config)?;
        right.set_lfo_phase(config.lfo_phase_offset)?;
        Ok(Self { left, right })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        let offset = self.left.config().lfo_phase_offset;
        self.right.lfo_phase = wrap_unit_phase(offset);
    }

    pub fn set_config(&mut self, config: CombFlangerConfig) -> Result<(), CombFlangerError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn left_delay_samples(&self) -> f32 {
        self.left.current_delay_samples()
    }

    pub fn right_delay_samples(&self) -> f32 {
        self.right.current_delay_samples()
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let l = self.left.process_sample(left_in);
        let r = self.right.process_sample(right_in);
        (l, r)
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), CombFlangerError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(CombFlangerError::OddStereoLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (l, r) = self.process_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = l;
            buffer[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
