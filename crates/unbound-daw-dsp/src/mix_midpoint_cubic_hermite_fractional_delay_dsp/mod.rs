#![cfg_attr(not(test), no_std)]

use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayError {
    InvalidSampleRate,
    InvalidBufferSize,
    InvalidTapCount,
    InvalidDelaySamples,
    InvalidDelayMs,
    InvalidSmoothingCoeff,
    InvalidSmoothingTimeMs,
    InvalidFeedbackGain,
    InvalidDampingCoeff,
    InvalidTapGain,
    InvalidTapFeedbackWeight,
    InvalidTapIndex,
    InvalidWetMix,
    InvalidInputSample,
    BufferLengthMismatch,
}

impl DelayError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBufferSize => "环形缓冲区长度必须为不小于 8 的 2 的幂次",
            Self::InvalidTapCount => "抽头数量必须大于 0",
            Self::InvalidDelaySamples => "延迟采样数必须为有限数值且位于可插值安全范围内",
            Self::InvalidDelayMs => "延迟毫秒数必须为有限非负数且位于可插值安全范围内",
            Self::InvalidSmoothingCoeff => "平滑系数必须为有限数值且位于 [0.0, 1.0) 范围内",
            Self::InvalidSmoothingTimeMs => "平滑时间常数必须为有限非负数",
            Self::InvalidFeedbackGain => "反馈增益必须为有限数值且绝对值小于 1.0",
            Self::InvalidDampingCoeff => "阻尼系数必须为有限数值且位于 [0.0, 1.0) 范围内",
            Self::InvalidTapGain => "抽头增益必须为有限数值",
            Self::InvalidTapFeedbackWeight => "抽头反馈权重必须为有限非负数",
            Self::InvalidTapIndex => "抽头索引超出范围",
            Self::InvalidWetMix => "干湿比必须为有限数值且位于 [0.0, 1.0] 范围内",
            Self::InvalidInputSample => "输入采样包含非有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for DelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for DelayError {}

fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < 1.0e-20 {
        0.0
    } else {
        sample
    }
}

fn soft_limit_feedback(sample: f32) -> (f32, bool) {
    let clean = sanitize_sample(sample);
    let abs = clean.abs();
    if abs <= 1.0 {
        (clean, false)
    } else {
        let excess = abs - 1.0;
        let compressed = 1.0 + excess / (1.0 + excess);
        let limited = if clean >= 0.0 {
            compressed
        } else {
            -compressed
        };
        (limited, true)
    }
}

fn exp_neg_core(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 88.0 {
        return 0.0;
    }
    let ln2 = core::f32::consts::LN_2;
    let k_u32 = (x / ln2) as u32;
    if k_u32 >= 126 {
        return 0.0;
    }
    let r = x - (k_u32 as f32) * ln2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let exp_neg_r = (1.0 - r + 0.5 * r2 - r3 / 6.0 + r4 / 24.0 - r5 / 120.0 + r6 / 720.0).max(0.0);
    let mut scale = 1.0_f32;
    let mut rem = k_u32;
    while rem >= 30 {
        scale *= (1_u64 << 30) as f32;
        rem -= 30;
    }
    scale *= (1_u64 << rem) as f32;
    exp_neg_r / scale
}

pub fn smoothing_coeff_from_time_ms(time_ms: f32, sample_rate_hz: f32) -> Result<f32, DelayError> {
    if !sample_rate_hz.is_finite() || !(8000.0..=384000.0).contains(&sample_rate_hz) {
        return Err(DelayError::InvalidSampleRate);
    }
    if !time_ms.is_finite() || time_ms < 0.0 {
        return Err(DelayError::InvalidSmoothingTimeMs);
    }
    if time_ms == 0.0 {
        return Ok(0.0);
    }
    let tau_samples = time_ms * 0.001 * sample_rate_hz;
    let coeff = exp_neg_core(1.0 / tau_samples);
    Ok(coeff.clamp(0.0, 0.999999))
}

pub fn ms_to_samples(delay_ms: f32, sample_rate_hz: f32) -> Result<f32, DelayError> {
    if !sample_rate_hz.is_finite() || !(8000.0..=384000.0).contains(&sample_rate_hz) {
        return Err(DelayError::InvalidSampleRate);
    }
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(DelayError::InvalidDelayMs);
    }
    Ok(delay_ms * 0.001 * sample_rate_hz)
}

pub fn samples_to_ms(delay_samples: f32, sample_rate_hz: f32) -> Result<f32, DelayError> {
    if !sample_rate_hz.is_finite() || !(8000.0..=384000.0).contains(&sample_rate_hz) {
        return Err(DelayError::InvalidSampleRate);
    }
    if !delay_samples.is_finite() || delay_samples < 0.0 {
        return Err(DelayError::InvalidDelaySamples);
    }
    Ok(delay_samples * 1000.0 / sample_rate_hz)
}

pub fn hermite_catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let t = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let s0 = sanitize_sample(y0);
    let s1 = sanitize_sample(y1);
    let s2 = sanitize_sample(y2);
    let s3 = sanitize_sample(y3);
    let c0 = s1;
    let c1 = 0.5 * (s2 - s0);
    let c2 = s0 - 2.5 * s1 + 2.0 * s2 - 0.5 * s3;
    let c3 = 0.5 * (s3 - s0) + 1.5 * (s1 - s2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayConfig {
    sample_rate_hz: f32,
    delay_smoothing_coeff: f32,
    feedback_gain: f32,
    damping_coeff: f32,
    wet_mix: f32,
    soft_limit_feedback: bool,
}

impl DelayConfig {
    pub fn new(
        sample_rate_hz: f32,
        delay_smoothing_coeff: f32,
        feedback_gain: f32,
        damping_coeff: f32,
        wet_mix: f32,
        soft_limit_feedback: bool,
    ) -> Result<Self, DelayError> {
        if !sample_rate_hz.is_finite() || !(8000.0..=384000.0).contains(&sample_rate_hz) {
            return Err(DelayError::InvalidSampleRate);
        }
        if !delay_smoothing_coeff.is_finite() || !(0.0..1.0).contains(&delay_smoothing_coeff) {
            return Err(DelayError::InvalidSmoothingCoeff);
        }
        if !feedback_gain.is_finite() || feedback_gain.abs() >= 1.0 {
            return Err(DelayError::InvalidFeedbackGain);
        }
        if !damping_coeff.is_finite() || !(0.0..1.0).contains(&damping_coeff) {
            return Err(DelayError::InvalidDampingCoeff);
        }
        if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
            return Err(DelayError::InvalidWetMix);
        }
        Ok(Self {
            sample_rate_hz,
            delay_smoothing_coeff,
            feedback_gain,
            damping_coeff,
            wet_mix,
            soft_limit_feedback,
        })
    }

    pub fn sample_rate_hz(self) -> f32 {
        self.sample_rate_hz
    }

    pub fn delay_smoothing_coeff(self) -> f32 {
        self.delay_smoothing_coeff
    }

    pub fn feedback_gain(self) -> f32 {
        self.feedback_gain
    }

    pub fn damping_coeff(self) -> f32 {
        self.damping_coeff
    }

    pub fn wet_mix(self) -> f32 {
        self.wet_mix
    }

    pub fn soft_limit_feedback(self) -> bool {
        self.soft_limit_feedback
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapConfig {
    target_delay_samples: f32,
    gain: f32,
    feedback_weight: f32,
    enabled: bool,
}

impl TapConfig {
    pub fn new(
        target_delay_samples: f32,
        gain: f32,
        feedback_weight: f32,
        enabled: bool,
    ) -> Result<Self, DelayError> {
        if !target_delay_samples.is_finite() || target_delay_samples < 2.0 {
            return Err(DelayError::InvalidDelaySamples);
        }
        if !gain.is_finite() {
            return Err(DelayError::InvalidTapGain);
        }
        if !feedback_weight.is_finite() || feedback_weight < 0.0 {
            return Err(DelayError::InvalidTapFeedbackWeight);
        }
        Ok(Self {
            target_delay_samples,
            gain,
            feedback_weight,
            enabled,
        })
    }

    pub fn disabled(default_delay_samples: f32) -> Result<Self, DelayError> {
        Self::new(default_delay_samples, 0.0, 0.0, false)
    }

    pub fn target_delay_samples(self) -> f32 {
        self.target_delay_samples
    }

    pub fn gain(self) -> f32 {
        self.gain
    }

    pub fn feedback_weight(self) -> f32 {
        self.feedback_weight
    }

    pub fn is_enabled(self) -> bool {
        self.enabled
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayTelemetry {
    processed_frames: u64,
    last_peak: f32,
    feedback_lp_state: f32,
    feedback_clipped_count: u64,
    write_pos: usize,
}

impl DelayTelemetry {
    pub fn processed_frames(self) -> u64 {
        self.processed_frames
    }

    pub fn last_peak(self) -> f32 {
        self.last_peak
    }

    pub fn feedback_lp_state(self) -> f32 {
        self.feedback_lp_state
    }

    pub fn feedback_clipped_count(self) -> u64 {
        self.feedback_clipped_count
    }

    pub fn write_pos(self) -> usize {
        self.write_pos
    }
}

#[derive(Clone, Debug)]
pub struct CubicHermiteDelayLine<const N: usize, const TAPS: usize> {
    buffer: [f32; N],
    write_pos: usize,
    mask: usize,
    config: DelayConfig,
    taps: [TapConfig; TAPS],
    current_delays: [f32; TAPS],
    last_doppler_ratios: [f32; TAPS],
    feedback_lp_state: f32,
    processed_frames: u64,
    last_peak: f32,
    feedback_clipped_count: u64,
}

impl<const N: usize, const TAPS: usize> CubicHermiteDelayLine<N, TAPS> {
    pub fn min_delay_samples() -> f32 {
        2.0
    }

    pub fn max_delay_samples() -> f32 {
        if N <= 6 { 0.0 } else { (N - 4) as f32 }
    }

    fn validate_delay_range(delay_samples: f32) -> Result<f32, DelayError> {
        let min_d = Self::min_delay_samples();
        let max_d = Self::max_delay_samples();
        if !delay_samples.is_finite() || delay_samples < min_d || delay_samples > max_d {
            return Err(DelayError::InvalidDelaySamples);
        }
        Ok(delay_samples)
    }

    pub fn new(config: DelayConfig, taps: [TapConfig; TAPS]) -> Result<Self, DelayError> {
        if N < 8 || !N.is_power_of_two() {
            return Err(DelayError::InvalidBufferSize);
        }
        if TAPS == 0 {
            return Err(DelayError::InvalidTapCount);
        }
        let mut current_delays = [2.0_f32; TAPS];
        let mut i = 0;
        while i < TAPS {
            current_delays[i] = Self::validate_delay_range(taps[i].target_delay_samples)?;
            i += 1;
        }
        Ok(Self {
            buffer: [0.0; N],
            write_pos: 0,
            mask: N - 1,
            config,
            taps,
            current_delays,
            last_doppler_ratios: [1.0; TAPS],
            feedback_lp_state: 0.0,
            processed_frames: 0,
            last_peak: 0.0,
            feedback_clipped_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.feedback_lp_state = 0.0;
        self.processed_frames = 0;
        self.last_peak = 0.0;
        self.feedback_clipped_count = 0;
        let mut i = 0;
        while i < TAPS {
            self.current_delays[i] = self.taps[i].target_delay_samples;
            self.last_doppler_ratios[i] = 1.0;
            i += 1;
        }
    }

    pub fn config(&self) -> DelayConfig {
        self.config
    }

    pub fn tap(&self, index: usize) -> Result<TapConfig, DelayError> {
        self.taps
            .get(index)
            .copied()
            .ok_or(DelayError::InvalidTapIndex)
    }

    pub fn current_delay_samples(&self, index: usize) -> Result<f32, DelayError> {
        self.current_delays
            .get(index)
            .copied()
            .ok_or(DelayError::InvalidTapIndex)
    }

    pub fn last_doppler_ratio(&self, index: usize) -> Result<f32, DelayError> {
        self.last_doppler_ratios
            .get(index)
            .copied()
            .ok_or(DelayError::InvalidTapIndex)
    }

    pub fn set_tap_delay_samples(
        &mut self,
        index: usize,
        delay_samples: f32,
    ) -> Result<(), DelayError> {
        let valid = Self::validate_delay_range(delay_samples)?;
        let tap = self
            .taps
            .get_mut(index)
            .ok_or(DelayError::InvalidTapIndex)?;
        tap.target_delay_samples = valid;
        Ok(())
    }

    pub fn set_tap_delay_ms(&mut self, index: usize, delay_ms: f32) -> Result<(), DelayError> {
        let samples = ms_to_samples(delay_ms, self.config.sample_rate_hz)?;
        self.set_tap_delay_samples(index, samples)
    }

    pub fn set_tap_gain(&mut self, index: usize, gain: f32) -> Result<(), DelayError> {
        if !gain.is_finite() {
            return Err(DelayError::InvalidTapGain);
        }
        let tap = self
            .taps
            .get_mut(index)
            .ok_or(DelayError::InvalidTapIndex)?;
        tap.gain = gain;
        Ok(())
    }

    pub fn set_tap_feedback_weight(&mut self, index: usize, weight: f32) -> Result<(), DelayError> {
        if !weight.is_finite() || weight < 0.0 {
            return Err(DelayError::InvalidTapFeedbackWeight);
        }
        let tap = self
            .taps
            .get_mut(index)
            .ok_or(DelayError::InvalidTapIndex)?;
        tap.feedback_weight = weight;
        Ok(())
    }

    pub fn set_tap_enabled(&mut self, index: usize, enabled: bool) -> Result<(), DelayError> {
        let tap = self
            .taps
            .get_mut(index)
            .ok_or(DelayError::InvalidTapIndex)?;
        tap.enabled = enabled;
        Ok(())
    }

    pub fn set_feedback_gain(&mut self, feedback_gain: f32) -> Result<(), DelayError> {
        if !feedback_gain.is_finite() || feedback_gain.abs() >= 1.0 {
            return Err(DelayError::InvalidFeedbackGain);
        }
        self.config.feedback_gain = feedback_gain;
        Ok(())
    }

    pub fn set_damping_coeff(&mut self, damping_coeff: f32) -> Result<(), DelayError> {
        if !damping_coeff.is_finite() || !(0.0..1.0).contains(&damping_coeff) {
            return Err(DelayError::InvalidDampingCoeff);
        }
        self.config.damping_coeff = damping_coeff;
        Ok(())
    }

    pub fn set_delay_smoothing_coeff(&mut self, smoothing_coeff: f32) -> Result<(), DelayError> {
        if !smoothing_coeff.is_finite() || !(0.0..1.0).contains(&smoothing_coeff) {
            return Err(DelayError::InvalidSmoothingCoeff);
        }
        self.config.delay_smoothing_coeff = smoothing_coeff;
        Ok(())
    }

    pub fn set_delay_smoothing_time_ms(&mut self, time_ms: f32) -> Result<(), DelayError> {
        let coeff = smoothing_coeff_from_time_ms(time_ms, self.config.sample_rate_hz)?;
        self.config.delay_smoothing_coeff = coeff;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), DelayError> {
        if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
            return Err(DelayError::InvalidWetMix);
        }
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn snap_delays_to_target(&mut self) {
        let mut i = 0;
        while i < TAPS {
            self.current_delays[i] = self.taps[i].target_delay_samples;
            self.last_doppler_ratios[i] = 1.0;
            i += 1;
        }
    }

    pub fn read_tap_at_delay(&self, delay_samples: f32) -> Result<f32, DelayError> {
        let d = Self::validate_delay_range(delay_samples)?;
        Ok(self.read_unchecked_clamped(d))
    }

    fn read_unchecked_clamped(&self, delay_samples: f32) -> f32 {
        let min_d = Self::min_delay_samples();
        let max_d = Self::max_delay_samples();
        let clamped = delay_samples.clamp(min_d, max_d);
        let int_delay = clamped as usize;
        let frac = clamped - (int_delay as f32);
        let idx0 = self.write_pos.wrapping_sub(int_delay - 1) & self.mask;
        let idx1 = self.write_pos.wrapping_sub(int_delay) & self.mask;
        let idx2 = self.write_pos.wrapping_sub(int_delay + 1) & self.mask;
        let idx3 = self.write_pos.wrapping_sub(int_delay + 2) & self.mask;
        hermite_catmull_rom(
            self.buffer[idx0],
            self.buffer[idx1],
            self.buffer[idx2],
            self.buffer[idx3],
            frac,
        )
    }

    pub fn process_sample_multitap(
        &mut self,
        input: f32,
    ) -> Result<(f32, [f32; TAPS]), DelayError> {
        if !input.is_finite() {
            return Err(DelayError::InvalidInputSample);
        }
        let dry = sanitize_sample(input);
        let smooth = self.config.delay_smoothing_coeff;
        let one_minus_smooth = 1.0 - smooth;
        let mut tap_outputs = [0.0_f32; TAPS];
        let mut wet_sum = 0.0_f32;
        let mut fb_sum = 0.0_f32;
        let mut fb_weight_sum = 0.0_f32;
        let mut i = 0;
        while i < TAPS {
            let prev_delay = self.current_delays[i];
            let target = self.taps[i].target_delay_samples;
            let next_delay = prev_delay + one_minus_smooth * (target - prev_delay);
            let min_d = Self::min_delay_samples();
            let max_d = Self::max_delay_samples();
            let bounded_delay = next_delay.clamp(min_d, max_d);
            self.last_doppler_ratios[i] = 1.0 - (bounded_delay - prev_delay);
            self.current_delays[i] = bounded_delay;
            if self.taps[i].enabled {
                let raw = sanitize_sample(self.read_unchecked_clamped(bounded_delay));
                let scaled = raw * self.taps[i].gain;
                tap_outputs[i] = scaled;
                wet_sum += scaled;
                let w = self.taps[i].feedback_weight;
                if w > 0.0 {
                    fb_sum += raw * w;
                    fb_weight_sum += w;
                }
            }
            i += 1;
        }
        let fb_input = if fb_weight_sum > 0.0 {
            fb_sum / fb_weight_sum
        } else {
            0.0
        };
        let damp = self.config.damping_coeff;
        self.feedback_lp_state =
            sanitize_sample((1.0 - damp) * fb_input + damp * self.feedback_lp_state);
        let mut write_sample = dry + self.feedback_lp_state * self.config.feedback_gain;
        if self.config.soft_limit_feedback {
            let (limited, clipped) = soft_limit_feedback(write_sample);
            write_sample = limited;
            if clipped {
                self.feedback_clipped_count = self.feedback_clipped_count.saturating_add(1);
            }
        } else {
            write_sample = sanitize_sample(write_sample);
        }
        self.buffer[self.write_pos] = write_sample;
        self.write_pos = (self.write_pos + 1) & self.mask;
        let out =
            sanitize_sample((1.0 - self.config.wet_mix) * dry + self.config.wet_mix * wet_sum);
        let peak = out.abs();
        if peak > self.last_peak {
            self.last_peak = peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok((out, tap_outputs))
    }

    pub fn process_sample(&mut self, input: f32) -> Result<f32, DelayError> {
        let (out, _) = self.process_sample_multitap(input)?;
        Ok(out)
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), DelayError> {
        if input.len() != output.len() {
            return Err(DelayError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> DelayTelemetry {
        DelayTelemetry {
            processed_frames: self.processed_frames,
            last_peak: self.last_peak,
            feedback_lp_state: self.feedback_lp_state,
            feedback_clipped_count: self.feedback_clipped_count,
            write_pos: self.write_pos,
        }
    }
}

#[cfg(test)]
mod tests;
