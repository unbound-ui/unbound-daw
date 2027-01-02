#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_AP_STAGES: usize = 32;
const MAX_DELAY_SAMPLES: usize = 8192;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MAX_DELAY_MS: f32 = 150.0;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_AP_COEFF: f32 = 0.95;
const MAX_FEEDBACK: f32 = 0.98;
const MAX_DAMPING: f32 = 0.99;
const MIN_DC_BLOCK: f32 = 0.90;
const MAX_DC_BLOCK: f32 = 0.9999;
const MAX_FLUTTER_RATE_HZ: f32 = 12.0;
const MAX_FLUTTER_DEPTH_MS: f32 = 5.0;
const MAX_DRIVE: f32 = 4.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringReverbError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidAllpassCoeff,
    InvalidDelayMs,
    DelayExceedsBuffer,
    InvalidFeedback,
    InvalidDamping,
    InvalidDcBlock,
    InvalidFlutterRate,
    InvalidFlutterDepth,
    InvalidMix,
    InvalidDrive,
    BufferLengthMismatch,
}

impl SpringReverbError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 Hz 之间且为有限值",
            Self::InvalidStageCount => "全通级数无效，必须在 1 至 32 之间",
            Self::InvalidAllpassCoeff => "全通色散系数无效，必须在 -0.95 至 0.95 之间且为有限值",
            Self::InvalidDelayMs => "延迟时间无效，必须在 1.0 至 150.0 毫秒之间且为有限值",
            Self::DelayExceedsBuffer => "当前采样率下延迟与颤振深度超出内部缓冲区容量",
            Self::InvalidFeedback => "反馈系数无效，必须在 0.0 至 0.98 之间且为有限值",
            Self::InvalidDamping => "阻尼系数无效，必须在 0.0 至 0.99 之间且为有限值",
            Self::InvalidDcBlock => "直流阻断系数无效，必须在 0.90 至 0.9999 之间且为有限值",
            Self::InvalidFlutterRate => "颤振频率无效，必须在 0.0 至 12.0 Hz 之间且为有限值",
            Self::InvalidFlutterDepth => "颤振深度无效，必须在 0.0 至 5.0 毫秒之间且为有限值",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDrive => "激励增益无效，必须在 0.0 至 4.0 之间且为有限值",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for SpringReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringReverbConfig {
    pub sample_rate_hz: f32,
    pub ap_stages: usize,
    pub ap_coeff: f32,
    pub delay_ms: f32,
    pub feedback: f32,
    pub damping: f32,
    pub dc_block_coeff: f32,
    pub flutter_rate_hz: f32,
    pub flutter_depth_ms: f32,
    pub mix: f32,
    pub drive: f32,
}

impl Default for SpringReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ap_stages: 16,
            ap_coeff: 0.62,
            delay_ms: 38.0,
            feedback: 0.68,
            damping: 0.45,
            dc_block_coeff: 0.995,
            flutter_rate_hz: 1.8,
            flutter_depth_ms: 0.65,
            mix: 0.35,
            drive: 0.25,
        }
    }
}

impl SpringReverbConfig {
    pub fn validate(&self) -> Result<(), SpringReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpringReverbError::InvalidSampleRate);
        }
        if self.ap_stages == 0 || self.ap_stages > MAX_AP_STAGES {
            return Err(SpringReverbError::InvalidStageCount);
        }
        if !self.ap_coeff.is_finite()
            || self.ap_coeff < -MAX_AP_COEFF
            || self.ap_coeff > MAX_AP_COEFF
        {
            return Err(SpringReverbError::InvalidAllpassCoeff);
        }
        if !self.delay_ms.is_finite()
            || self.delay_ms < MIN_DELAY_MS
            || self.delay_ms > MAX_DELAY_MS
        {
            return Err(SpringReverbError::InvalidDelayMs);
        }
        if !self.feedback.is_finite() || self.feedback < 0.0 || self.feedback > MAX_FEEDBACK {
            return Err(SpringReverbError::InvalidFeedback);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(SpringReverbError::InvalidDamping);
        }
        if !self.dc_block_coeff.is_finite()
            || self.dc_block_coeff < MIN_DC_BLOCK
            || self.dc_block_coeff > MAX_DC_BLOCK
        {
            return Err(SpringReverbError::InvalidDcBlock);
        }
        if !self.flutter_rate_hz.is_finite()
            || self.flutter_rate_hz < 0.0
            || self.flutter_rate_hz > MAX_FLUTTER_RATE_HZ
        {
            return Err(SpringReverbError::InvalidFlutterRate);
        }
        if !self.flutter_depth_ms.is_finite()
            || self.flutter_depth_ms < 0.0
            || self.flutter_depth_ms > MAX_FLUTTER_DEPTH_MS
        {
            return Err(SpringReverbError::InvalidFlutterDepth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SpringReverbError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(SpringReverbError::InvalidDrive);
        }
        let max_delay_samples =
            (self.delay_ms + self.flutter_depth_ms) * self.sample_rate_hz * 0.001;
        if !max_delay_samples.is_finite() || max_delay_samples + 4.0 >= (MAX_DELAY_SAMPLES as f32) {
            return Err(SpringReverbError::DelayExceedsBuffer);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringReverbMetrics {
    pub frames_processed: usize,
    pub peak_output: f32,
    pub rms_output: f32,
    pub sanitized_count: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct FirstOrderAllpass {
    state: f32,
}

impl FirstOrderAllpass {
    #[inline]
    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let out = sanitize(coeff * input + self.state);
        self.state = sanitize(input - coeff * out);
        out
    }
}

pub struct SpringReverbDispersiveAp {
    config: SpringReverbConfig,
    stages: [FirstOrderAllpass; MAX_AP_STAGES],
    delay_line: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    base_delay_samples: f32,
    flutter_depth_samples: f32,
    flutter_phase: f32,
    flutter_phase_inc: f32,
    damping_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    feedback_sample: f32,
}

impl SpringReverbDispersiveAp {
    pub fn new(config: SpringReverbConfig) -> Result<Self, SpringReverbError> {
        config.validate()?;
        let mut instance = Self {
            config,
            stages: [FirstOrderAllpass::default(); MAX_AP_STAGES],
            delay_line: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            base_delay_samples: 0.0,
            flutter_depth_samples: 0.0,
            flutter_phase: 0.0,
            flutter_phase_inc: 0.0,
            damping_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            feedback_sample: 0.0,
        };
        instance.recompute_derived();
        Ok(instance)
    }

    pub fn config(&self) -> SpringReverbConfig {
        self.config
    }

    pub fn set_config(&mut self, config: SpringReverbConfig) -> Result<(), SpringReverbError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_AP_STAGES {
            self.stages[i].reset();
            i += 1;
        }
        let mut j = 0usize;
        while j < MAX_DELAY_SAMPLES {
            self.delay_line[j] = 0.0;
            j += 1;
        }
        self.write_pos = 0;
        self.flutter_phase = 0.0;
        self.damping_state = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.feedback_sample = 0.0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (out, _) = self.process_sample_tracked(input);
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<SpringReverbMetrics, SpringReverbError> {
        if input.len() != output.len() {
            return Err(SpringReverbError::BufferLengthMismatch);
        }
        let mut metrics = SpringReverbMetrics::default();
        let mut sum_sq = 0.0f64;
        let mut i = 0usize;
        while i < input.len() {
            let (out, sanitized) = self.process_sample_tracked(input[i]);
            output[i] = out;
            if sanitized {
                metrics.sanitized_count += 1;
            }
            let mag = out.abs();
            if mag > metrics.peak_output {
                metrics.peak_output = mag;
            }
            let sample_f64 = out as f64;
            sum_sq += sample_f64 * sample_f64;
            i += 1;
        }
        metrics.frames_processed = input.len();
        if !input.is_empty() {
            metrics.rms_output = sqrt_f64(sum_sq / (input.len() as f64)) as f32;
        }
        Ok(metrics)
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) -> SpringReverbMetrics {
        let mut metrics = SpringReverbMetrics::default();
        let mut sum_sq = 0.0f64;
        let mut i = 0usize;
        while i < buffer.len() {
            let (out, sanitized) = self.process_sample_tracked(buffer[i]);
            buffer[i] = out;
            if sanitized {
                metrics.sanitized_count += 1;
            }
            let mag = out.abs();
            if mag > metrics.peak_output {
                metrics.peak_output = mag;
            }
            let sample_f64 = out as f64;
            sum_sq += sample_f64 * sample_f64;
            i += 1;
        }
        metrics.frames_processed = buffer.len();
        if !buffer.is_empty() {
            metrics.rms_output = sqrt_f64(sum_sq / (buffer.len() as f64)) as f32;
        }
        metrics
    }

    fn recompute_derived(&mut self) {
        self.base_delay_samples = self.config.delay_ms * self.config.sample_rate_hz * 0.001;
        self.flutter_depth_samples =
            self.config.flutter_depth_ms * self.config.sample_rate_hz * 0.001;
        self.flutter_phase_inc = self.config.flutter_rate_hz / self.config.sample_rate_hz;
    }

    fn process_sample_tracked(&mut self, raw_input: f32) -> (f32, bool) {
        let mut sanitized = !raw_input.is_finite();
        let dry = if sanitized { 0.0 } else { sanitize(raw_input) };

        let excited = dry + self.feedback_sample * self.config.feedback;
        let driven = if self.config.drive > 0.0 {
            let pre = excited * (1.0 + self.config.drive);
            soft_clip(pre) / (1.0 + self.config.drive * 0.5)
        } else {
            excited
        };

        let mut dispersed = sanitize(driven);
        let stage_count = self.config.ap_stages;
        let ap_coeff = self.config.ap_coeff;
        let mut stage_idx = 0usize;
        while stage_idx < stage_count {
            dispersed = self.stages[stage_idx].process(dispersed, ap_coeff);
            stage_idx += 1;
        }

        self.delay_line[self.write_pos] = sanitize(dispersed);

        let lfo = fast_sin_turns(self.flutter_phase);
        self.flutter_phase += self.flutter_phase_inc;
        if self.flutter_phase >= 1.0 {
            self.flutter_phase -= 1.0;
        } else if self.flutter_phase < 0.0 {
            self.flutter_phase += 1.0;
        }

        let max_valid_delay = (MAX_DELAY_SAMPLES - 3) as f32;
        let mod_delay = clamp_f32(
            self.base_delay_samples + lfo * self.flutter_depth_samples,
            1.0,
            max_valid_delay,
        );
        let delayed = self.read_delay_linear(mod_delay);

        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }

        let damp = self.config.damping;
        self.damping_state = sanitize((1.0 - damp) * delayed + damp * self.damping_state);

        let dc_out = sanitize(
            self.damping_state - self.dc_prev_in + self.config.dc_block_coeff * self.dc_prev_out,
        );
        self.dc_prev_in = self.damping_state;
        self.dc_prev_out = dc_out;
        self.feedback_sample = clamp_f32(dc_out, -4.0, 4.0);

        let mix = self.config.mix;
        let raw_out = dry * (1.0 - mix) + delayed * mix;
        if !raw_out.is_finite() {
            sanitized = true;
            self.reset();
            return (0.0, sanitized);
        }
        (sanitize(raw_out), sanitized)
    }

    #[inline]
    fn read_delay_linear(&self, delay_samples: f32) -> f32 {
        let int_delay = delay_samples as usize;
        let frac = delay_samples - (int_delay as f32);
        let idx0 = (self.write_pos + MAX_DELAY_SAMPLES - int_delay) % MAX_DELAY_SAMPLES;
        let idx1 = if idx0 == 0 {
            MAX_DELAY_SAMPLES - 1
        } else {
            idx0 - 1
        };
        let s0 = self.delay_line[idx0];
        let s1 = self.delay_line[idx1];
        sanitize(s0 + frac * (s1 - s0))
    }
}

#[inline]
fn sanitize(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    let xc = clamp_f32(x, -3.0, 3.0);
    let x2 = xc * xc;
    xc * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn fast_sin_turns(phase_01: f32) -> f32 {
    let mut p = phase_01;
    while p >= 1.0 {
        p -= 1.0;
    }
    while p < 0.0 {
        p += 1.0;
    }
    let folded = if p < 0.25 {
        p
    } else if p < 0.75 {
        0.5 - p
    } else {
        p - 1.0
    };
    let x = folded * 2.0 * PI;
    let x2 = x * x;
    x * (1.0 - x2 * (0.166_666_67 - x2 * (0.008_333_334 - x2 * 0.000_198_412_7)))
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut est = if value > 1.0 { value * 0.5 } else { 1.0 };
    let mut i = 0usize;
    while i < 16 {
        est = 0.5 * (est + value / est);
        i += 1;
    }
    est
}

#[cfg(test)]
mod tests;
