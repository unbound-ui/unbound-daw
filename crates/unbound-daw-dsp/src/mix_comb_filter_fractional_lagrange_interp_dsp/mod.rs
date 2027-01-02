#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_RING_CAPACITY: usize = 8;
const MAX_FEEDBACK_ABS: f64 = 0.9995;
const MAX_FEEDFORWARD_ABS: f64 = 4.0;
const MAX_DAMPING: f64 = 0.9999;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const TWO_PI: f64 = 6.283_185_307_179_586;
const LN_1000: f64 = 6.907_755_278_982_137;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombFilterError {
    InvalidSampleRate,
    BufferCapacityTooSmall,
    DelayOutOfRange,
    InvalidFeedbackGain,
    InvalidFeedforwardGain,
    InvalidDamping,
    InvalidDampingCutoff,
    InvalidMix,
    InvalidSmoothingTime,
    InvalidRt60,
    InvalidFrequency,
    InvalidStereoOffset,
    MismatchedBlockLength,
}

impl CombFilterError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于合法范围内",
            Self::BufferCapacityTooSmall => "环形缓冲容量过小，无法满足拉格朗日插值阶数要求",
            Self::DelayOutOfRange => "延迟采样数超出当前环形缓冲与插值阶数允许的范围",
            Self::InvalidFeedbackGain => "反馈增益必须为有限值且绝对值严格小于稳定上限",
            Self::InvalidFeedforwardGain => "前馈增益必须为有限值且位于允许范围内",
            Self::InvalidDamping => "阻尼系数必须为有限值且位于零到上限之间",
            Self::InvalidDampingCutoff => "阻尼截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于零到一之间",
            Self::InvalidSmoothingTime => "参数平滑时间必须为非负有限值",
            Self::InvalidRt60 => "混响衰减时间必须为有限正数",
            Self::InvalidFrequency => "目标频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidStereoOffset => "立体声延迟偏移必须为有限值",
            Self::MismatchedBlockLength => "输入与输出音频块长度不一致",
        }
    }
}

impl fmt::Display for CombFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LagrangeOrder {
    Third,
    Fourth,
}

impl LagrangeOrder {
    pub fn tap_count(self) -> usize {
        match self {
            Self::Third => 4,
            Self::Fourth => 5,
        }
    }

    pub fn min_centered_delay(self) -> f64 {
        match self {
            Self::Third => 1.0,
            Self::Fourth => 1.5,
        }
    }

    pub fn max_delay_for_capacity(self, capacity: usize) -> f64 {
        if capacity <= self.tap_count() {
            0.0
        } else {
            (capacity - 1) as f64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombTopology {
    Feedforward,
    Feedback,
    Universal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

impl FeedbackPolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterConfig {
    pub sample_rate_hz: f64,
    pub order: LagrangeOrder,
    pub topology: CombTopology,
    pub polarity: FeedbackPolarity,
    pub delay_samples: f64,
    pub feedforward_gain: f64,
    pub feedback_gain: f64,
    pub damping: f64,
    pub wet_mix: f64,
    pub smoothing_ms: f64,
}

impl CombFilterConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            order: LagrangeOrder::Third,
            topology: CombTopology::Feedback,
            polarity: FeedbackPolarity::Positive,
            delay_samples: 64.0,
            feedforward_gain: 0.5,
            feedback_gain: 0.5,
            damping: 0.2,
            wet_mix: 1.0,
            smoothing_ms: 5.0,
        }
    }

    pub fn validate(&self, capacity: usize) -> Result<(), CombFilterError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_capacity(capacity, self.order)?;
        validate_comb_delay(self.delay_samples, capacity)?;
        validate_feedforward_gain(self.feedforward_gain)?;
        validate_feedback_gain(self.feedback_gain)?;
        validate_damping(self.damping)?;
        validate_mix(self.wet_mix)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombFilterTelemetry {
    pub samples_processed: u64,
    pub current_delay_samples: f64,
    pub current_feedback_gain: f64,
    pub current_feedforward_gain: f64,
    pub current_damping: f64,
    pub current_wet_mix: f64,
    pub damping_filter_state: f64,
    pub peak_input: f64,
    pub peak_output: f64,
    pub sanitized_non_finite_count: u64,
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn exp_neg(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 700.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut squarings: u32 = 0;
    while scaled > 0.125 {
        scaled *= 0.5;
        squarings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while k <= 10.0 {
        term = -term * scaled / k;
        sum += term;
        k += 1.0;
    }
    let mut result = if sum < 0.0 { 0.0 } else { sum };
    let mut i = 0;
    while i < squarings {
        result *= result;
        i += 1;
    }
    result
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), CombFilterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CombFilterError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_capacity(capacity: usize, order: LagrangeOrder) -> Result<(), CombFilterError> {
    let required = if MIN_RING_CAPACITY > order.tap_count() + 1 {
        MIN_RING_CAPACITY
    } else {
        order.tap_count() + 1
    };
    if capacity < required {
        return Err(CombFilterError::BufferCapacityTooSmall);
    }
    Ok(())
}

fn validate_comb_delay(delay_samples: f64, capacity: usize) -> Result<(), CombFilterError> {
    if capacity < MIN_RING_CAPACITY {
        return Err(CombFilterError::BufferCapacityTooSmall);
    }
    let max_delay = capacity as f64;
    if !delay_samples.is_finite() || delay_samples < 1.0 || delay_samples > max_delay {
        return Err(CombFilterError::DelayOutOfRange);
    }
    Ok(())
}

fn validate_feedback_gain(gain: f64) -> Result<(), CombFilterError> {
    if !gain.is_finite() || abs_f64(gain) > MAX_FEEDBACK_ABS {
        return Err(CombFilterError::InvalidFeedbackGain);
    }
    Ok(())
}

fn validate_feedforward_gain(gain: f64) -> Result<(), CombFilterError> {
    if !gain.is_finite() || abs_f64(gain) > MAX_FEEDFORWARD_ABS {
        return Err(CombFilterError::InvalidFeedforwardGain);
    }
    Ok(())
}

fn validate_damping(damping: f64) -> Result<(), CombFilterError> {
    if !damping.is_finite() || damping < 0.0 || damping > MAX_DAMPING {
        return Err(CombFilterError::InvalidDamping);
    }
    Ok(())
}

fn validate_mix(wet_mix: f64) -> Result<(), CombFilterError> {
    if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
        return Err(CombFilterError::InvalidMix);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), CombFilterError> {
    if !smoothing_ms.is_finite() || smoothing_ms < 0.0 {
        return Err(CombFilterError::InvalidSmoothingTime);
    }
    Ok(())
}

fn smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * smoothing_ms * 0.001;
    if tau_samples <= 1.0e-9 {
        return 1.0;
    }
    1.0 - exp_neg(1.0 / tau_samples)
}

pub fn lagrange3_weights(t: f64) -> [f64; 4] {
    let tm1 = t - 1.0;
    let tm2 = t - 2.0;
    let tm3 = t - 3.0;
    let h0 = -(tm1 * tm2 * tm3) / 6.0;
    let h1 = (t * tm2 * tm3) * 0.5;
    let h2 = -(t * tm1 * tm3) * 0.5;
    let h3 = (t * tm1 * tm2) / 6.0;
    [h0, h1, h2, h3]
}

pub fn lagrange4_weights(t: f64) -> [f64; 5] {
    let tm1 = t - 1.0;
    let tm2 = t - 2.0;
    let tm3 = t - 3.0;
    let tm4 = t - 4.0;
    let h0 = (tm1 * tm2 * tm3 * tm4) / 24.0;
    let h1 = -(t * tm2 * tm3 * tm4) / 6.0;
    let h2 = (t * tm1 * tm3 * tm4) * 0.25;
    let h3 = -(t * tm1 * tm2 * tm4) / 6.0;
    let h4 = (t * tm1 * tm2 * tm3) / 24.0;
    [h0, h1, h2, h3, h4]
}

pub fn eval_lagrange3(samples: [f64; 4], t: f64) -> f64 {
    let w = lagrange3_weights(t);
    samples[0] * w[0] + samples[1] * w[1] + samples[2] * w[2] + samples[3] * w[3]
}

pub fn eval_lagrange4(samples: [f64; 5], t: f64) -> f64 {
    let w = lagrange4_weights(t);
    samples[0] * w[0]
        + samples[1] * w[1]
        + samples[2] * w[2]
        + samples[3] * w[3]
        + samples[4] * w[4]
}

pub fn delay_samples_from_ms(sample_rate_hz: f64, delay_ms: f64) -> Result<f64, CombFilterError> {
    validate_sample_rate(sample_rate_hz)?;
    if !delay_ms.is_finite() || delay_ms <= 0.0 {
        return Err(CombFilterError::DelayOutOfRange);
    }
    Ok(sample_rate_hz * delay_ms * 0.001)
}

pub fn delay_samples_from_hz(sample_rate_hz: f64, freq_hz: f64) -> Result<f64, CombFilterError> {
    validate_sample_rate(sample_rate_hz)?;
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= sample_rate_hz * 0.5 {
        return Err(CombFilterError::InvalidFrequency);
    }
    Ok(sample_rate_hz / freq_hz)
}

pub fn damping_coeff_from_cutoff_hz(
    sample_rate_hz: f64,
    cutoff_hz: f64,
) -> Result<f64, CombFilterError> {
    validate_sample_rate(sample_rate_hz)?;
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= sample_rate_hz * 0.5 {
        return Err(CombFilterError::InvalidDampingCutoff);
    }
    let coeff = exp_neg(TWO_PI * cutoff_hz / sample_rate_hz);
    if coeff > MAX_DAMPING {
        Ok(MAX_DAMPING)
    } else {
        Ok(coeff)
    }
}

pub fn feedback_gain_from_rt60(
    sample_rate_hz: f64,
    delay_samples: f64,
    rt60_seconds: f64,
) -> Result<f64, CombFilterError> {
    validate_sample_rate(sample_rate_hz)?;
    if !delay_samples.is_finite() || delay_samples < 1.0 {
        return Err(CombFilterError::DelayOutOfRange);
    }
    if !rt60_seconds.is_finite() || rt60_seconds <= 0.0 {
        return Err(CombFilterError::InvalidRt60);
    }
    let exponent = LN_1000 * delay_samples / (rt60_seconds * sample_rate_hz);
    let gain = exp_neg(exponent);
    if gain > MAX_FEEDBACK_ABS {
        Ok(MAX_FEEDBACK_ABS)
    } else {
        Ok(gain)
    }
}

#[derive(Debug, Clone)]
pub struct FixedRingBuffer<const CAP: usize> {
    data: [f64; CAP],
    write_index: usize,
}

impl<const CAP: usize> FixedRingBuffer<CAP> {
    pub fn new() -> Result<Self, CombFilterError> {
        if CAP < MIN_RING_CAPACITY {
            return Err(CombFilterError::BufferCapacityTooSmall);
        }
        Ok(Self {
            data: [0.0; CAP],
            write_index: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        CAP
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < CAP {
            self.data[i] = 0.0;
            i += 1;
        }
        self.write_index = 0;
    }

    pub fn push(&mut self, sample: f64) {
        let clean = flush_denormal(sample);
        self.data[self.write_index] = clean;
        self.write_index += 1;
        if self.write_index >= CAP {
            self.write_index = 0;
        }
    }

    pub fn read_integer(&self, offset: usize) -> f64 {
        let clamped = if offset >= CAP { CAP - 1 } else { offset };
        let back = clamped + 1;
        let idx = if self.write_index >= back {
            self.write_index - back
        } else {
            CAP + self.write_index - back
        };
        self.data[idx]
    }

    pub fn read_fractional(
        &self,
        offset: f64,
        order: LagrangeOrder,
    ) -> Result<f64, CombFilterError> {
        let max_offset = (CAP - 1) as f64;
        if !offset.is_finite() || offset < 0.0 || offset > max_offset {
            return Err(CombFilterError::DelayOutOfRange);
        }
        match order {
            LagrangeOrder::Third => {
                if CAP < 4 {
                    return Err(CombFilterError::BufferCapacityTooSmall);
                }
                let max_base = CAP - 4;
                let base = if offset < 1.0 {
                    0
                } else {
                    let raw = (offset as usize).saturating_sub(1);
                    if raw > max_base { max_base } else { raw }
                };
                let t = offset - (base as f64);
                let samples = [
                    self.read_integer(base),
                    self.read_integer(base + 1),
                    self.read_integer(base + 2),
                    self.read_integer(base + 3),
                ];
                Ok(eval_lagrange3(samples, t))
            }
            LagrangeOrder::Fourth => {
                if CAP < 5 {
                    return Err(CombFilterError::BufferCapacityTooSmall);
                }
                let max_base = CAP - 5;
                let base = if offset < 1.5 {
                    0
                } else {
                    let raw = (offset - 1.5) as usize;
                    if raw > max_base { max_base } else { raw }
                };
                let t = offset - (base as f64);
                let samples = [
                    self.read_integer(base),
                    self.read_integer(base + 1),
                    self.read_integer(base + 2),
                    self.read_integer(base + 3),
                    self.read_integer(base + 4),
                ];
                Ok(eval_lagrange4(samples, t))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct LagrangeCombFilter<const CAP: usize> {
    ring: FixedRingBuffer<CAP>,
    config: CombFilterConfig,
    smooth_alpha: f64,
    current_delay_samples: f64,
    current_feedforward_gain: f64,
    current_feedback_gain: f64,
    current_damping: f64,
    current_wet_mix: f64,
    damping_state: f64,
    samples_processed: u64,
    peak_input: f64,
    peak_output: f64,
    sanitized_non_finite_count: u64,
}

impl<const CAP: usize> LagrangeCombFilter<CAP> {
    pub fn new(config: CombFilterConfig) -> Result<Self, CombFilterError> {
        config.validate(CAP)?;
        let ring = FixedRingBuffer::<CAP>::new()?;
        let smooth_alpha = smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        Ok(Self {
            ring,
            config,
            smooth_alpha,
            current_delay_samples: config.delay_samples,
            current_feedforward_gain: config.feedforward_gain,
            current_feedback_gain: config.feedback_gain,
            current_damping: config.damping,
            current_wet_mix: config.wet_mix,
            damping_state: 0.0,
            samples_processed: 0,
            peak_input: 0.0,
            peak_output: 0.0,
            sanitized_non_finite_count: 0,
        })
    }

    pub fn config(&self) -> CombFilterConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.ring.reset();
        self.damping_state = 0.0;
        self.current_delay_samples = self.config.delay_samples;
        self.current_feedforward_gain = self.config.feedforward_gain;
        self.current_feedback_gain = self.config.feedback_gain;
        self.current_damping = self.config.damping;
        self.current_wet_mix = self.config.wet_mix;
        self.samples_processed = 0;
        self.peak_input = 0.0;
        self.peak_output = 0.0;
        self.sanitized_non_finite_count = 0;
    }

    pub fn snap_parameters(&mut self) {
        self.current_delay_samples = self.config.delay_samples;
        self.current_feedforward_gain = self.config.feedforward_gain;
        self.current_feedback_gain = self.config.feedback_gain;
        self.current_damping = self.config.damping;
        self.current_wet_mix = self.config.wet_mix;
    }

    pub fn set_config(&mut self, config: CombFilterConfig) -> Result<(), CombFilterError> {
        config.validate(CAP)?;
        self.config = config;
        self.smooth_alpha = smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        Ok(())
    }

    pub fn set_delay_samples(&mut self, delay_samples: f64) -> Result<(), CombFilterError> {
        validate_comb_delay(delay_samples, CAP)?;
        self.config.delay_samples = delay_samples;
        Ok(())
    }

    pub fn set_delay_ms(&mut self, delay_ms: f64) -> Result<(), CombFilterError> {
        let samples = delay_samples_from_ms(self.config.sample_rate_hz, delay_ms)?;
        self.set_delay_samples(samples)
    }

    pub fn set_delay_hz(&mut self, freq_hz: f64) -> Result<(), CombFilterError> {
        let samples = delay_samples_from_hz(self.config.sample_rate_hz, freq_hz)?;
        self.set_delay_samples(samples)
    }

    pub fn set_feedback_gain(&mut self, feedback_gain: f64) -> Result<(), CombFilterError> {
        validate_feedback_gain(feedback_gain)?;
        self.config.feedback_gain = feedback_gain;
        Ok(())
    }

    pub fn set_feedforward_gain(&mut self, feedforward_gain: f64) -> Result<(), CombFilterError> {
        validate_feedforward_gain(feedforward_gain)?;
        self.config.feedforward_gain = feedforward_gain;
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f64) -> Result<(), CombFilterError> {
        validate_damping(damping)?;
        self.config.damping = damping;
        Ok(())
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), CombFilterError> {
        let coeff = damping_coeff_from_cutoff_hz(self.config.sample_rate_hz, cutoff_hz)?;
        self.config.damping = coeff;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), CombFilterError> {
        validate_mix(wet_mix)?;
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_order(&mut self, order: LagrangeOrder) -> Result<(), CombFilterError> {
        validate_capacity(CAP, order)?;
        self.config.order = order;
        Ok(())
    }

    pub fn set_topology(&mut self, topology: CombTopology) {
        self.config.topology = topology;
    }

    pub fn set_polarity(&mut self, polarity: FeedbackPolarity) {
        self.config.polarity = polarity;
    }

    pub fn telemetry(&self) -> CombFilterTelemetry {
        CombFilterTelemetry {
            samples_processed: self.samples_processed,
            current_delay_samples: self.current_delay_samples,
            current_feedback_gain: self.current_feedback_gain,
            current_feedforward_gain: self.current_feedforward_gain,
            current_damping: self.current_damping,
            current_wet_mix: self.current_wet_mix,
            damping_filter_state: self.damping_state,
            peak_input: self.peak_input,
            peak_output: self.peak_output,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
        }
    }

    fn advance_smoothing(&mut self) {
        let a = self.smooth_alpha;
        self.current_delay_samples += (self.config.delay_samples - self.current_delay_samples) * a;
        self.current_feedforward_gain +=
            (self.config.feedforward_gain - self.current_feedforward_gain) * a;
        self.current_feedback_gain += (self.config.feedback_gain - self.current_feedback_gain) * a;
        self.current_damping += (self.config.damping - self.current_damping) * a;
        self.current_wet_mix += (self.config.wet_mix - self.current_wet_mix) * a;
    }

    fn read_delayed_sample(&self, delay_samples: f64) -> f64 {
        let mut offset = delay_samples - 1.0;
        let max_offset = (CAP - 1) as f64;
        if offset < 0.0 {
            offset = 0.0;
        } else if offset > max_offset {
            offset = max_offset;
        }
        match self.ring.read_fractional(offset, self.config.order) {
            Ok(v) => flush_denormal(v),
            Err(_) => 0.0,
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean_in = if input.is_finite() {
            flush_denormal(input)
        } else {
            self.sanitized_non_finite_count += 1;
            0.0
        };
        let in_abs = abs_f64(clean_in);
        if in_abs > self.peak_input {
            self.peak_input = in_abs;
        }

        self.advance_smoothing();

        let delayed = self.read_delayed_sample(self.current_delay_samples);
        let damped = flush_denormal(
            (1.0 - self.current_damping) * delayed + self.current_damping * self.damping_state,
        );
        self.damping_state = damped;

        let signed_fb = self.current_feedback_gain * self.config.polarity.sign();

        let (write_sample, wet_signal) = match self.config.topology {
            CombTopology::Feedforward => {
                let wet = clean_in + self.current_feedforward_gain * damped;
                (clean_in, wet)
            }
            CombTopology::Feedback => {
                let fb_in = clean_in + signed_fb * damped;
                (fb_in, fb_in)
            }
            CombTopology::Universal => {
                let fb_in = clean_in + signed_fb * damped;
                let wet = fb_in + self.current_feedforward_gain * damped;
                (fb_in, wet)
            }
        };

        self.ring.push(write_sample);

        let mixed = (1.0 - self.current_wet_mix) * clean_in + self.current_wet_mix * wet_signal;
        let out = if mixed.is_finite() {
            flush_denormal(mixed)
        } else {
            self.sanitized_non_finite_count += 1;
            0.0
        };

        let out_abs = abs_f64(out);
        if out_abs > self.peak_output {
            self.peak_output = out_abs;
        }
        self.samples_processed += 1;
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), CombFilterError> {
        if input.len() != output.len() {
            return Err(CombFilterError::MismatchedBlockLength);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoLagrangeCombFilter<const CAP: usize> {
    left: LagrangeCombFilter<CAP>,
    right: LagrangeCombFilter<CAP>,
    stereo_delay_offset_samples: f64,
}

impl<const CAP: usize> StereoLagrangeCombFilter<CAP> {
    pub fn new(
        config: CombFilterConfig,
        stereo_delay_offset_samples: f64,
    ) -> Result<Self, CombFilterError> {
        if !stereo_delay_offset_samples.is_finite() {
            return Err(CombFilterError::InvalidStereoOffset);
        }
        let half = stereo_delay_offset_samples * 0.5;
        let mut left_cfg = config;
        let mut right_cfg = config;
        left_cfg.delay_samples = config.delay_samples - half;
        right_cfg.delay_samples = config.delay_samples + half;
        let left = LagrangeCombFilter::<CAP>::new(left_cfg)?;
        let right = LagrangeCombFilter::<CAP>::new(right_cfg)?;
        Ok(Self {
            left,
            right,
            stereo_delay_offset_samples,
        })
    }

    pub fn stereo_delay_offset_samples(&self) -> f64 {
        self.stereo_delay_offset_samples
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn snap_parameters(&mut self) {
        self.left.snap_parameters();
        self.right.snap_parameters();
    }

    pub fn set_delay_samples(
        &mut self,
        center_delay_samples: f64,
        stereo_offset_samples: f64,
    ) -> Result<(), CombFilterError> {
        if !stereo_offset_samples.is_finite() {
            return Err(CombFilterError::InvalidStereoOffset);
        }
        let half = stereo_offset_samples * 0.5;
        let left_delay = center_delay_samples - half;
        let right_delay = center_delay_samples + half;
        validate_comb_delay(left_delay, CAP)?;
        validate_comb_delay(right_delay, CAP)?;
        self.left.set_delay_samples(left_delay)?;
        self.right.set_delay_samples(right_delay)?;
        self.stereo_delay_offset_samples = stereo_offset_samples;
        Ok(())
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), CombFilterError> {
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(CombFilterError::MismatchedBlockLength);
        }
        let mut i = 0;
        while i < in_left.len() {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> (CombFilterTelemetry, CombFilterTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

#[cfg(test)]
mod tests;
