#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_DELAY_SAMPLES: f32 = 1.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MAX_ABS_FEEDBACK: f32 = 0.995;
const MAX_DAMPING: f32 = 0.99;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombFilterError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidFeedbackGain,
    InvalidDamping,
    InvalidMix,
    InvalidBufferLength,
}

impl CombFilterError {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000.0 至 384000.0 Hz 之间",
            Self::InvalidDelayMs => {
                "延迟时间无效：必须为有限正数且换算后的采样点数不得超过缓冲区上限"
            }
            Self::InvalidFeedbackGain => "反馈增益无效：必须为有限值且位于 -0.995 至 0.995 之间",
            Self::InvalidDamping => "阻尼系数无效：必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidMix => "干湿比无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidBufferLength => "缓冲区长度无效：输入与输出切片长度必须一致",
        }
    }
}

impl fmt::Display for CombFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterConfig {
    pub sample_rate_hz: f32,
    pub delay_ms: f32,
    pub feedback_gain: f32,
    pub damping: f32,
    pub mix: f32,
    pub polarity_invert: bool,
    pub bypassed: bool,
}

impl Default for CombFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            delay_ms: 10.0,
            feedback_gain: 0.5,
            damping: 0.25,
            mix: 0.5,
            polarity_invert: false,
            bypassed: false,
        }
    }
}

impl CombFilterConfig {
    pub fn delay_samples(&self) -> f32 {
        self.delay_ms * 0.001 * self.sample_rate_hz
    }

    pub fn validate(&self) -> Result<(), CombFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CombFilterError::InvalidSampleRate);
        }

        let max_delay = (MAX_DELAY_SAMPLES - 2) as f32;
        let samples = self.delay_samples();
        if !self.delay_ms.is_finite()
            || self.delay_ms <= 0.0
            || !samples.is_finite()
            || samples < MIN_DELAY_SAMPLES
            || samples > max_delay
        {
            return Err(CombFilterError::InvalidDelayMs);
        }

        if !self.feedback_gain.is_finite() || self.feedback_gain.abs() > MAX_ABS_FEEDBACK {
            return Err(CombFilterError::InvalidFeedbackGain);
        }

        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(CombFilterError::InvalidDamping);
        }

        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(CombFilterError::InvalidMix);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterTelemetry {
    pub delay_samples: f32,
    pub effective_feedback: f32,
    pub damping_state: f32,
    pub last_output: f32,
    pub peak_output: f32,
    pub processed_samples: u64,
    pub non_finite_input_count: u64,
    pub fundamental_freq_hz: f32,
}

#[derive(Clone)]
pub struct CombFilterDsp {
    config: CombFilterConfig,
    delay_samples: f32,
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
    damp_state: f32,
    last_output: f32,
    peak_output: f32,
    processed_samples: u64,
    non_finite_input_count: u64,
}

impl CombFilterDsp {
    pub fn max_delay_samples() -> usize {
        MAX_DELAY_SAMPLES - 2
    }

    pub fn new(config: CombFilterConfig) -> Result<Self, CombFilterError> {
        config.validate()?;
        Ok(Self {
            delay_samples: config.delay_samples(),
            config,
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            damp_state: 0.0,
            last_output: 0.0,
            peak_output: 0.0,
            processed_samples: 0,
            non_finite_input_count: 0,
        })
    }

    pub fn with_defaults() -> Self {
        let config = CombFilterConfig::default();
        Self {
            delay_samples: config.delay_samples(),
            config,
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            damp_state: 0.0,
            last_output: 0.0,
            peak_output: 0.0,
            processed_samples: 0,
            non_finite_input_count: 0,
        }
    }

    pub fn config(&self) -> CombFilterConfig {
        self.config
    }

    pub fn set_config(&mut self, config: CombFilterConfig) -> Result<(), CombFilterError> {
        config.validate()?;
        self.config = config;
        self.delay_samples = config.delay_samples();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
        self.damp_state = 0.0;
        self.last_output = 0.0;
        self.peak_output = 0.0;
        self.processed_samples = 0;
        self.non_finite_input_count = 0;
    }

    pub fn reset_peak(&mut self) {
        self.peak_output = 0.0;
    }

    fn read_fractional(&self) -> f32 {
        let base_int = self.delay_samples as usize;
        let frac = self.delay_samples - (base_int as f32);
        let idx_a = (self.write_index + MAX_DELAY_SAMPLES - base_int) % MAX_DELAY_SAMPLES;
        let idx_b = (idx_a + MAX_DELAY_SAMPLES - 1) % MAX_DELAY_SAMPLES;
        let sample_a = self.buffer[idx_a];
        let sample_b = self.buffer[idx_b];
        sample_a + (sample_b - sample_a) * frac
    }

    fn flush_denormal(value: f32) -> f32 {
        if value.abs() < DENORMAL_THRESHOLD {
            0.0
        } else {
            value
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean_input = if input.is_finite() {
            input
        } else {
            self.non_finite_input_count = self.non_finite_input_count.saturating_add(1);
            0.0
        };

        self.processed_samples = self.processed_samples.saturating_add(1);

        if self.config.bypassed {
            self.last_output = clean_input;
            let abs_out = clean_input.abs();
            if abs_out > self.peak_output {
                self.peak_output = abs_out;
            }
            return clean_input;
        }

        let delayed = self.read_fractional();
        let damp = self.config.damping;
        let filtered = delayed * (1.0 - damp) + self.damp_state * damp;
        self.damp_state = Self::flush_denormal(filtered);

        let effective_fb = if self.config.polarity_invert {
            -self.config.feedback_gain
        } else {
            self.config.feedback_gain
        };

        let write_val = Self::flush_denormal(clean_input + self.damp_state * effective_fb);
        self.buffer[self.write_index] = if write_val.is_finite() {
            write_val
        } else {
            0.0
        };
        self.write_index = (self.write_index + 1) % MAX_DELAY_SAMPLES;

        let wet = self.config.mix;
        let dry = 1.0 - wet;
        let out = dry * clean_input + wet * delayed;
        let safe_out = if out.is_finite() { out } else { 0.0 };

        self.last_output = safe_out;
        let abs_out = safe_out.abs();
        if abs_out > self.peak_output {
            self.peak_output = abs_out;
        }

        safe_out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CombFilterError> {
        if input.len() != output.len() {
            return Err(CombFilterError::InvalidBufferLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn telemetry(&self) -> CombFilterTelemetry {
        let effective_feedback = if self.config.polarity_invert {
            -self.config.feedback_gain
        } else {
            self.config.feedback_gain
        };
        let fundamental_freq_hz = if self.delay_samples > 0.0 {
            let base = self.config.sample_rate_hz / self.delay_samples;
            if effective_feedback < 0.0 {
                base * 0.5
            } else {
                base
            }
        } else {
            0.0
        };

        CombFilterTelemetry {
            delay_samples: self.delay_samples,
            effective_feedback,
            damping_state: self.damp_state,
            last_output: self.last_output,
            peak_output: self.peak_output,
            processed_samples: self.processed_samples,
            non_finite_input_count: self.non_finite_input_count,
            fundamental_freq_hz,
        }
    }
}

#[derive(Clone)]
pub struct StereoCombFilterDsp {
    left: CombFilterDsp,
    right: CombFilterDsp,
}

impl StereoCombFilterDsp {
    pub fn new(
        left_config: CombFilterConfig,
        right_config: CombFilterConfig,
    ) -> Result<Self, CombFilterError> {
        Ok(Self {
            left: CombFilterDsp::new(left_config)?,
            right: CombFilterDsp::new(right_config)?,
        })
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

    pub fn process_blocks(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), CombFilterError> {
        if left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
            || left_in.len() != right_in.len()
        {
            return Err(CombFilterError::InvalidBufferLength);
        }
        for i in 0..left_in.len() {
            left_out[i] = self.left.process_sample(left_in[i]);
            right_out[i] = self.right.process_sample(right_in[i]);
        }
        Ok(())
    }

    pub fn telemetry(&self) -> (CombFilterTelemetry, CombFilterTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

#[cfg(test)]
mod tests;
