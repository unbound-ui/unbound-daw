#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_FEEDBACK_MAG: f64 = 0.9999;
const MIN_DELAY_SAMPLES: f64 = 1.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-18;
const LN_1000: f64 = 6.907755278982137;
const MIN_CUBIC_MARGIN: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombError {
    InvalidSampleRate,
    InvalidDelaySamples,
    InvalidDelayMs,
    InvalidFeedback,
    InvalidDamping,
    InvalidMix,
    InvalidFrequency,
    InvalidDecayTime,
    InvalidSmoothingCoeff,
    NonFiniteInput,
    BufferLengthMismatch,
    CapacityExceeded,
}

impl CombError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为大于零的有限值",
            Self::InvalidDelaySamples => "延迟采样数无效，必须大于等于最小延迟且为有限值",
            Self::InvalidDelayMs => "延迟毫秒数无效，必须为非负有限值且对应延迟合法",
            Self::InvalidFeedback => "反馈系数无效，必须位于区间 (-1, 1) 内",
            Self::InvalidDamping => "阻尼系数无效，必须位于闭区间 [0, 1] 内",
            Self::InvalidMix => "干湿比无效，必须位于闭区间 [0, 1] 内",
            Self::InvalidFrequency => "谐振频率无效，必须为大于零且低于奈奎斯特频率的有限值",
            Self::InvalidDecayTime => "衰减时间无效，必须为大于零的有限值",
            Self::InvalidSmoothingCoeff => "平滑系数无效，必须位于闭区间 [0, 1] 内",
            Self::NonFiniteInput => "输入采样包含非有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::CapacityExceeded => "延迟采样数超过滤波器固定缓冲区容量上限",
        }
    }
}

impl fmt::Display for CombError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    Allpass,
    Cubic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombConfig {
    pub sample_rate: f64,
    pub delay_samples: f64,
    pub feedback: f64,
    pub damping: f64,
    pub wet_mix: f64,
    pub interpolation: InterpolationMode,
    pub smoothing_coeff: f64,
    pub polarity_invert: bool,
}

impl CombConfig {
    pub fn default_for_sample_rate(sample_rate: f64) -> Result<Self, CombError> {
        validate_sample_rate(sample_rate)?;
        Ok(Self {
            sample_rate,
            delay_samples: sample_rate * 0.01,
            feedback: 0.75,
            damping: 0.25,
            wet_mix: 0.5,
            interpolation: InterpolationMode::Cubic,
            smoothing_coeff: 0.0,
            polarity_invert: false,
        })
    }

    pub fn validate(&self) -> Result<(), CombError> {
        validate_sample_rate(self.sample_rate)?;
        validate_delay_samples(self.delay_samples)?;
        validate_feedback(self.feedback)?;
        validate_unit_interval(self.damping, CombError::InvalidDamping)?;
        validate_unit_interval(self.wet_mix, CombError::InvalidMix)?;
        validate_unit_interval(self.smoothing_coeff, CombError::InvalidSmoothingCoeff)?;
        Ok(())
    }

    pub fn with_frequency(mut self, freq_hz: f64) -> Result<Self, CombError> {
        self.delay_samples = frequency_to_delay_samples(self.sample_rate, freq_hz)?;
        Ok(self)
    }

    pub fn with_decay_rt60(mut self, rt60_sec: f64) -> Result<Self, CombError> {
        self.feedback = rt60_to_feedback(self.sample_rate, self.delay_samples, rt60_sec)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterStats {
    pub processed_samples: u64,
    pub peak_output: f64,
    pub last_delay_samples: f64,
    pub last_feedback_state: f64,
}

impl CombFilterStats {
    fn zeroed(delay_samples: f64) -> Self {
        Self {
            processed_samples: 0,
            peak_output: 0.0,
            last_delay_samples: delay_samples,
            last_feedback_state: 0.0,
        }
    }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64 as f64;
    if value < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
pub fn sanitize_denormal(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let mut scaled = x;
    let mut halvings = 0u32;
    while abs_f64(scaled) > 0.25 && halvings < 16 {
        scaled *= 0.5;
        halvings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= scaled / n;
        sum += term;
        n += 1.0;
    }
    let mut idx = 0u32;
    while idx < halvings {
        sum *= sum;
        idx += 1;
    }
    sum
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NAN;
    }
    let mut val = x;
    let mut exp_bias = 0.0;
    let ln2 = core::f64::consts::LN_2;
    while val >= 2.0 {
        val *= 0.5;
        exp_bias += ln2;
    }
    while val < 0.5 {
        val *= 2.0;
        exp_bias -= ln2;
    }
    let y = (val - 1.0) / (val + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = 0.0;
    let mut k = 1.0;
    while k <= 31.0 {
        sum += power / k;
        power *= y2;
        k += 2.0;
    }
    exp_bias + 2.0 * sum
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), CombError> {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return Err(CombError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_delay_samples(delay_samples: f64) -> Result<(), CombError> {
    if !delay_samples.is_finite() || delay_samples < MIN_DELAY_SAMPLES {
        return Err(CombError::InvalidDelaySamples);
    }
    Ok(())
}

fn validate_feedback(feedback: f64) -> Result<(), CombError> {
    if !feedback.is_finite() || abs_f64(feedback) > MAX_FEEDBACK_MAG {
        return Err(CombError::InvalidFeedback);
    }
    Ok(())
}

fn validate_unit_interval(value: f64, err: CombError) -> Result<(), CombError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(err);
    }
    Ok(())
}

pub fn frequency_to_delay_samples(sample_rate: f64, freq_hz: f64) -> Result<f64, CombError> {
    validate_sample_rate(sample_rate)?;
    let nyquist = sample_rate * 0.5;
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
        return Err(CombError::InvalidFrequency);
    }
    let delay = sample_rate / freq_hz;
    validate_delay_samples(delay)?;
    Ok(delay)
}

pub fn delay_ms_to_samples(sample_rate: f64, delay_ms: f64) -> Result<f64, CombError> {
    validate_sample_rate(sample_rate)?;
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(CombError::InvalidDelayMs);
    }
    let samples = sample_rate * (delay_ms * 0.001);
    if !samples.is_finite() || samples < MIN_DELAY_SAMPLES {
        return Err(CombError::InvalidDelayMs);
    }
    Ok(samples)
}

pub fn rt60_to_feedback(
    sample_rate: f64,
    delay_samples: f64,
    rt60_sec: f64,
) -> Result<f64, CombError> {
    validate_sample_rate(sample_rate)?;
    validate_delay_samples(delay_samples)?;
    if !rt60_sec.is_finite() || rt60_sec <= 0.0 {
        return Err(CombError::InvalidDecayTime);
    }
    let exponent = -LN_1000 * delay_samples / (rt60_sec * sample_rate);
    let gain = exp_f64(exponent);
    if !gain.is_finite() {
        return Err(CombError::InvalidDecayTime);
    }
    Ok(gain.clamp(0.0, MAX_FEEDBACK_MAG))
}

#[inline]
pub fn damping_one_pole(input: f64, prev_state: f64, damping: f64) -> f64 {
    let clamped = damping.clamp(0.0, 1.0);
    sanitize_denormal(input * (1.0 - clamped) + prev_state * clamped)
}

pub struct CombFilterResonator<const N: usize> {
    buffer: [f64; N],
    write_index: usize,
    sample_rate: f64,
    target_delay: f64,
    current_delay: f64,
    feedback: f64,
    damping: f64,
    wet_mix: f64,
    smoothing_coeff: f64,
    interpolation: InterpolationMode,
    polarity_invert: bool,
    damp_state: f64,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
    stats: CombFilterStats,
}

impl<const N: usize> CombFilterResonator<N> {
    pub fn new(config: CombConfig) -> Result<Self, CombError> {
        config.validate()?;
        if N < MIN_CUBIC_MARGIN {
            return Err(CombError::CapacityExceeded);
        }
        let max_delay = Self::max_delay_for_mode(config.interpolation);
        if config.delay_samples > max_delay {
            return Err(CombError::CapacityExceeded);
        }
        Ok(Self {
            buffer: [0.0; N],
            write_index: 0,
            sample_rate: config.sample_rate,
            target_delay: config.delay_samples,
            current_delay: config.delay_samples,
            feedback: config.feedback,
            damping: config.damping,
            wet_mix: config.wet_mix,
            smoothing_coeff: config.smoothing_coeff,
            interpolation: config.interpolation,
            polarity_invert: config.polarity_invert,
            damp_state: 0.0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
            stats: CombFilterStats::zeroed(config.delay_samples),
        })
    }

    fn max_delay_for_mode(mode: InterpolationMode) -> f64 {
        let reserve = match mode {
            InterpolationMode::Linear => 2,
            InterpolationMode::Allpass => 2,
            InterpolationMode::Cubic => 3,
        };
        if N <= reserve {
            0.0
        } else {
            (N - reserve) as f64
        }
    }

    pub fn capacity(&self) -> usize {
        N
    }

    pub fn config(&self) -> CombConfig {
        CombConfig {
            sample_rate: self.sample_rate,
            delay_samples: self.target_delay,
            feedback: self.feedback,
            damping: self.damping,
            wet_mix: self.wet_mix,
            interpolation: self.interpolation,
            smoothing_coeff: self.smoothing_coeff,
            polarity_invert: self.polarity_invert,
        }
    }

    pub fn stats(&self) -> CombFilterStats {
        self.stats
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
        self.current_delay = self.target_delay;
        self.damp_state = 0.0;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
        self.stats = CombFilterStats::zeroed(self.target_delay);
    }

    pub fn set_delay_samples(&mut self, delay_samples: f64) -> Result<(), CombError> {
        validate_delay_samples(delay_samples)?;
        if delay_samples > Self::max_delay_for_mode(self.interpolation) {
            return Err(CombError::CapacityExceeded);
        }
        self.target_delay = delay_samples;
        if self.smoothing_coeff == 0.0 {
            self.current_delay = delay_samples;
        }
        Ok(())
    }

    pub fn set_delay_ms(&mut self, delay_ms: f64) -> Result<(), CombError> {
        let samples = delay_ms_to_samples(self.sample_rate, delay_ms)?;
        self.set_delay_samples(samples)
    }

    pub fn set_resonance_frequency(&mut self, freq_hz: f64) -> Result<(), CombError> {
        let samples = frequency_to_delay_samples(self.sample_rate, freq_hz)?;
        self.set_delay_samples(samples)
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), CombError> {
        validate_feedback(feedback)?;
        self.feedback = feedback;
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f64) -> Result<(), CombError> {
        validate_unit_interval(damping, CombError::InvalidDamping)?;
        self.damping = damping;
        Ok(())
    }

    pub fn set_decay_rt60(&mut self, rt60_sec: f64) -> Result<(), CombError> {
        let gain = rt60_to_feedback(self.sample_rate, self.target_delay, rt60_sec)?;
        self.feedback = gain;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), CombError> {
        validate_unit_interval(wet_mix, CombError::InvalidMix)?;
        self.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_interpolation(&mut self, mode: InterpolationMode) -> Result<(), CombError> {
        let max_delay = Self::max_delay_for_mode(mode);
        if self.target_delay > max_delay {
            return Err(CombError::CapacityExceeded);
        }
        self.interpolation = mode;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
        Ok(())
    }

    pub fn set_smoothing_coeff(&mut self, coeff: f64) -> Result<(), CombError> {
        validate_unit_interval(coeff, CombError::InvalidSmoothingCoeff)?;
        self.smoothing_coeff = coeff;
        Ok(())
    }

    pub fn set_polarity_invert(&mut self, invert: bool) {
        self.polarity_invert = invert;
    }

    pub fn estimate_rt60_seconds(&self) -> f64 {
        let mag = abs_f64(self.feedback);
        if mag <= DENORMAL_THRESHOLD {
            return 0.0;
        }
        if mag >= 1.0 {
            return f64::INFINITY;
        }
        let denom = -ln_f64(mag) * self.sample_rate;
        if denom <= 0.0 || !denom.is_finite() {
            return f64::INFINITY;
        }
        LN_1000 * self.target_delay / denom
    }

    pub fn dc_gain(&self) -> f64 {
        let effective_fb = if self.polarity_invert {
            -self.feedback
        } else {
            self.feedback
        };
        let wet_dc = 1.0 / (1.0 - effective_fb);
        (1.0 - self.wet_mix) + self.wet_mix * wet_dc
    }

    #[inline]
    fn read_ring(&self, back_samples: usize) -> f64 {
        let offset = back_samples % N;
        let idx = (self.write_index + N - offset) % N;
        self.buffer[idx]
    }

    fn read_delayed_sample(&mut self, delay: f64) -> f64 {
        let max_delay = Self::max_delay_for_mode(self.interpolation);
        let safe_delay = delay.clamp(MIN_DELAY_SAMPLES, max_delay);
        let int_part = floor_f64(safe_delay);
        let frac = safe_delay - int_part;
        let base = int_part as usize;

        match self.interpolation {
            InterpolationMode::Linear => {
                let y0 = self.read_ring(base);
                let y1 = self.read_ring(base + 1);
                y0 + frac * (y1 - y0)
            }
            InterpolationMode::Allpass => {
                let x = self.read_ring(base);
                let coeff = (1.0 - frac) / (1.0 + frac);
                let out = sanitize_denormal(
                    coeff * x + self.allpass_prev_in - coeff * self.allpass_prev_out,
                );
                self.allpass_prev_in = x;
                self.allpass_prev_out = out;
                out
            }
            InterpolationMode::Cubic => {
                let xm1 = self.read_ring(base.saturating_sub(1));
                let x0 = self.read_ring(base);
                let x1 = self.read_ring(base + 1);
                let x2 = self.read_ring(base + 2);
                let c0 = x0;
                let c1 = 0.5 * (x1 - xm1);
                let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
                let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
        }
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, CombError> {
        if !input.is_finite() {
            return Err(CombError::NonFiniteInput);
        }
        if self.smoothing_coeff > 0.0 {
            let alpha = 1.0 - self.smoothing_coeff;
            self.current_delay += alpha * (self.target_delay - self.current_delay);
        } else {
            self.current_delay = self.target_delay;
        }

        let delayed = self.read_delayed_sample(self.current_delay);
        let damped = damping_one_pole(delayed, self.damp_state, self.damping);
        self.damp_state = damped;

        let effective_fb = if self.polarity_invert {
            -self.feedback
        } else {
            self.feedback
        };
        let loop_sample = sanitize_denormal(input + effective_fb * damped);
        self.buffer[self.write_index] = loop_sample;
        self.write_index = (self.write_index + 1) % N;

        let output = sanitize_denormal(input * (1.0 - self.wet_mix) + delayed * self.wet_mix);
        let peak = abs_f64(output);
        if peak > self.stats.peak_output {
            self.stats.peak_output = peak;
        }
        self.stats.processed_samples = self.stats.processed_samples.saturating_add(1);
        self.stats.last_delay_samples = self.current_delay;
        self.stats.last_feedback_state = damped;
        Ok(output)
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) -> Result<(), CombError> {
        for slot in buffer.iter_mut() {
            *slot = self.process_sample(*slot)?;
        }
        Ok(())
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), CombError> {
        if input.len() != output.len() {
            return Err(CombError::BufferLengthMismatch);
        }
        for (in_sample, out_sample) in input.iter().zip(output.iter_mut()) {
            *out_sample = self.process_sample(*in_sample)?;
        }
        Ok(())
    }
}

pub struct StereoCombResonator<const N: usize> {
    left: CombFilterResonator<N>,
    right: CombFilterResonator<N>,
}

impl<const N: usize> StereoCombResonator<N> {
    pub fn new(config: CombConfig) -> Result<Self, CombError> {
        Ok(Self {
            left: CombFilterResonator::new(config)?,
            right: CombFilterResonator::new(config)?,
        })
    }

    pub fn new_with_spread(
        config: CombConfig,
        right_delay_offset_samples: f64,
    ) -> Result<Self, CombError> {
        if !right_delay_offset_samples.is_finite() {
            return Err(CombError::InvalidDelaySamples);
        }
        let mut right_config = config;
        right_config.delay_samples = config.delay_samples + right_delay_offset_samples;
        Ok(Self {
            left: CombFilterResonator::new(config)?,
            right: CombFilterResonator::new(right_config)?,
        })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> Result<(f64, f64), CombError> {
        let out_l = self.left.process_sample(left_in)?;
        let out_r = self.right.process_sample(right_in)?;
        Ok((out_l, out_r))
    }

    pub fn process_stereo_blocks(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), CombError> {
        self.left.process_block(left_in, left_out)?;
        self.right.process_block(right_in, right_out)?;
        Ok(())
    }

    pub fn left(&self) -> &CombFilterResonator<N> {
        &self.left
    }

    pub fn right(&self) -> &CombFilterResonator<N> {
        &self.right
    }

    pub fn left_mut(&mut self) -> &mut CombFilterResonator<N> {
        &mut self.left
    }

    pub fn right_mut(&mut self) -> &mut CombFilterResonator<N> {
        &mut self.right
    }
}

#[cfg(test)]
mod tests;
