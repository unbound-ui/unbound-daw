#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, LN_2, PI, TAU};
use core::fmt;

const MAX_CHANNELS: usize = 16;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_HZ: f64 = 30.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-24;
const SETTLE_EPSILON: f64 = 1.0e-12;
const MAX_EXP_SERIES_TERMS: usize = 16;
const MAX_TRIG_SERIES_TERMS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    DcBlocker,
    SubsonicHighpass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidChannels,
    InvalidSmoothingMs,
    InvalidChannelIndex,
    BufferLengthMismatch,
    ChannelSliceMismatch,
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效：必须为有限值且位于 8000Hz 至 384000Hz 之间")
            }
            Self::InvalidCutoffHz => {
                f.write_str("截止频率无效：必须为有限值且位于 10Hz 至 30Hz 之间")
            }
            Self::InvalidChannels => f.write_str("声道数无效：必须位于 1 至 16 之间"),
            Self::InvalidSmoothingMs => {
                f.write_str("平滑时间无效：必须为有限值且位于 0ms 至 500ms 之间")
            }
            Self::InvalidChannelIndex => f.write_str("声道索引越界：超出当前处理器配置的声道数"),
            Self::BufferLengthMismatch => f.write_str("交错缓冲区长度必须是当前声道数的整数倍"),
            Self::ChannelSliceMismatch => f.write_str("平面缓冲区声道数或帧长度不一致"),
        }
    }
}

impl core::error::Error for FilterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn max_abs_diff(self, other: Self) -> f64 {
        let d0 = abs_f64(self.b0 - other.b0);
        let d1 = abs_f64(self.b1 - other.b1);
        let d2 = abs_f64(self.b2 - other.b2);
        let d3 = abs_f64(self.a1 - other.a1);
        let d4 = abs_f64(self.a2 - other.a2);
        max_f64(max_f64(max_f64(d0, d1), max_f64(d2, d3)), d4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterConfig {
    pub sample_rate_hz: f64,
    pub mode: FilterMode,
    pub cutoff_hz: f64,
    pub smoothing_ms: f64,
    pub channels: usize,
    pub enabled: bool,
}

impl FilterConfig {
    pub fn new(
        sample_rate_hz: f64,
        mode: FilterMode,
        cutoff_hz: f64,
        smoothing_ms: f64,
        channels: usize,
        enabled: bool,
    ) -> Self {
        Self {
            sample_rate_hz,
            mode,
            cutoff_hz,
            smoothing_ms,
            channels,
            enabled,
        }
    }

    pub fn validate(&self) -> Result<(), FilterError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_cutoff(self.cutoff_hz)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        validate_channels(self.channels)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    z1: f64,
    z2: f64,
}

impl ChannelState {
    const fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct DcBlockerSubsonicHighpass {
    sample_rate_hz: f64,
    mode: FilterMode,
    cutoff_hz: f64,
    smoothing_ms: f64,
    channels: usize,
    enabled: bool,
    smooth_alpha: f64,
    current_coeffs: BiquadCoeffs,
    target_coeffs: BiquadCoeffs,
    current_wet: f64,
    target_wet: f64,
    dc_pole: f64,
    states: [ChannelState; MAX_CHANNELS],
    sanitized_events: u64,
}

impl DcBlockerSubsonicHighpass {
    pub fn new(config: FilterConfig) -> Result<Self, FilterError> {
        config.validate()?;
        let dc_pole = compute_dc_blocker_pole(config.sample_rate_hz, config.cutoff_hz);
        let coeffs = compute_coeffs(config.mode, config.sample_rate_hz, config.cutoff_hz);
        let smooth_alpha = compute_smoothing_alpha(config.sample_rate_hz, config.smoothing_ms);
        let wet = if config.enabled { 1.0 } else { 0.0 };
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            mode: config.mode,
            cutoff_hz: config.cutoff_hz,
            smoothing_ms: config.smoothing_ms,
            channels: config.channels,
            enabled: config.enabled,
            smooth_alpha,
            current_coeffs: coeffs,
            target_coeffs: coeffs,
            current_wet: wet,
            target_wet: wet,
            dc_pole,
            states: [ChannelState::zero(); MAX_CHANNELS],
            sanitized_events: 0,
        })
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.states[ch].reset();
            ch += 1;
        }
    }

    pub fn reset_channel(&mut self, channel: usize) -> Result<(), FilterError> {
        if channel >= self.channels {
            return Err(FilterError::InvalidChannelIndex);
        }
        self.states[channel].reset();
        Ok(())
    }

    pub fn set_mode(&mut self, mode: FilterMode) {
        if self.mode != mode {
            self.mode = mode;
            self.refresh_targets();
        }
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), FilterError> {
        validate_cutoff(cutoff_hz)?;
        self.cutoff_hz = cutoff_hz;
        self.refresh_targets();
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), FilterError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.smoothing_ms = smoothing_ms;
        self.smooth_alpha = compute_smoothing_alpha(self.sample_rate_hz, self.smoothing_ms);
        Ok(())
    }

    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f64) -> Result<(), FilterError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.smooth_alpha = compute_smoothing_alpha(self.sample_rate_hz, self.smoothing_ms);
        self.refresh_targets();
        Ok(())
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.target_wet = if enabled { 1.0 } else { 0.0 };
    }

    pub fn snap_parameters(&mut self) {
        self.current_coeffs = self.target_coeffs;
        self.current_wet = self.target_wet;
    }

    pub fn mode(&self) -> FilterMode {
        self.mode
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn active_coefficients(&self) -> BiquadCoeffs {
        self.current_coeffs
    }

    pub fn target_coefficients(&self) -> BiquadCoeffs {
        self.target_coeffs
    }

    pub fn dc_blocker_pole(&self) -> f64 {
        self.dc_pole
    }

    pub fn sanitized_event_count(&self) -> u64 {
        self.sanitized_events
    }

    pub fn is_settled(&self) -> bool {
        self.current_coeffs.max_abs_diff(self.target_coeffs) <= SETTLE_EPSILON
            && abs_f64(self.current_wet - self.target_wet) <= SETTLE_EPSILON
    }

    pub fn process_sample(&mut self, channel: usize, input: f32) -> Result<f32, FilterError> {
        if channel >= self.channels {
            return Err(FilterError::InvalidChannelIndex);
        }
        self.advance_smoothing();
        let out = self.process_channel_f64(channel, f64::from(input));
        Ok(clamp_output_f32(out, &mut self.sanitized_events))
    }

    pub fn process_frame(&mut self, frame: &mut [f32]) -> Result<(), FilterError> {
        if frame.len() != self.channels {
            return Err(FilterError::BufferLengthMismatch);
        }
        self.advance_smoothing();
        let mut ch = 0;
        while ch < self.channels {
            let out = self.process_channel_f64(ch, f64::from(frame[ch]));
            frame[ch] = clamp_output_f32(out, &mut self.sanitized_events);
            ch += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), FilterError> {
        if !buffer.len().is_multiple_of(self.channels) {
            return Err(FilterError::BufferLengthMismatch);
        }
        let frames = buffer.len() / self.channels;
        let mut frame_idx = 0;
        while frame_idx < frames {
            self.advance_smoothing();
            let base = frame_idx * self.channels;
            let mut ch = 0;
            while ch < self.channels {
                let sample = f64::from(buffer[base + ch]);
                let out = self.process_channel_f64(ch, sample);
                buffer[base + ch] = clamp_output_f32(out, &mut self.sanitized_events);
                ch += 1;
            }
            frame_idx += 1;
        }
        Ok(())
    }

    pub fn process_planar(&mut self, channels: &mut [&mut [f32]]) -> Result<(), FilterError> {
        if channels.len() != self.channels {
            return Err(FilterError::ChannelSliceMismatch);
        }
        let frames = channels[0].len();
        let mut ch_check = 1;
        while ch_check < channels.len() {
            if channels[ch_check].len() != frames {
                return Err(FilterError::ChannelSliceMismatch);
            }
            ch_check += 1;
        }
        let mut frame_idx = 0;
        while frame_idx < frames {
            self.advance_smoothing();
            let mut ch = 0;
            while ch < self.channels {
                let sample = f64::from(channels[ch][frame_idx]);
                let out = self.process_channel_f64(ch, sample);
                channels[ch][frame_idx] = clamp_output_f32(out, &mut self.sanitized_events);
                ch += 1;
            }
            frame_idx += 1;
        }
        Ok(())
    }

    pub fn process_block_f64(
        &mut self,
        channel: usize,
        samples: &mut [f64],
    ) -> Result<(), FilterError> {
        if channel >= self.channels {
            return Err(FilterError::InvalidChannelIndex);
        }
        let mut i = 0;
        while i < samples.len() {
            self.advance_smoothing();
            samples[i] = self.process_channel_f64(channel, samples[i]);
            i += 1;
        }
        Ok(())
    }

    fn refresh_targets(&mut self) {
        self.dc_pole = compute_dc_blocker_pole(self.sample_rate_hz, self.cutoff_hz);
        self.target_coeffs = compute_coeffs(self.mode, self.sample_rate_hz, self.cutoff_hz);
    }

    fn advance_smoothing(&mut self) {
        if self.smooth_alpha >= 1.0 {
            self.current_coeffs = self.target_coeffs;
            self.current_wet = self.target_wet;
            return;
        }
        let a = self.smooth_alpha;
        self.current_coeffs.b0 = lerp_f64(self.current_coeffs.b0, self.target_coeffs.b0, a);
        self.current_coeffs.b1 = lerp_f64(self.current_coeffs.b1, self.target_coeffs.b1, a);
        self.current_coeffs.b2 = lerp_f64(self.current_coeffs.b2, self.target_coeffs.b2, a);
        self.current_coeffs.a1 = lerp_f64(self.current_coeffs.a1, self.target_coeffs.a1, a);
        self.current_coeffs.a2 = lerp_f64(self.current_coeffs.a2, self.target_coeffs.a2, a);
        self.current_wet = lerp_f64(self.current_wet, self.target_wet, a);

        if self.is_settled() {
            self.current_coeffs = self.target_coeffs;
            self.current_wet = self.target_wet;
        }
    }

    fn process_channel_f64(&mut self, channel: usize, raw_input: f64) -> f64 {
        let x = sanitize_f64(raw_input, &mut self.sanitized_events);
        let c = self.current_coeffs;
        let state = &mut self.states[channel];

        let z1_prev = sanitize_f64(state.z1, &mut self.sanitized_events);
        let z2_prev = sanitize_f64(state.z2, &mut self.sanitized_events);

        let wet_raw = c.b0 * x + z1_prev;
        let wet = sanitize_f64(wet_raw, &mut self.sanitized_events);

        let z1_next = sanitize_f64(c.b1 * x - c.a1 * wet + z2_prev, &mut self.sanitized_events);
        let z2_next = sanitize_f64(c.b2 * x - c.a2 * wet, &mut self.sanitized_events);

        state.z1 = z1_next;
        state.z2 = z2_next;

        let mix = self.current_wet;
        let dry_weight = 1.0 - mix;
        sanitize_f64(dry_weight * x + mix * wet, &mut self.sanitized_events)
    }
}

pub fn compute_dc_blocker_pole(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    let omega = TAU * cutoff_hz / sample_rate_hz;
    let pole = exp_neg_f64(omega);
    clamp_f64(pole, 0.5, 0.999_999)
}

pub fn compute_coeffs(mode: FilterMode, sample_rate_hz: f64, cutoff_hz: f64) -> BiquadCoeffs {
    match mode {
        FilterMode::DcBlocker => {
            let pole = compute_dc_blocker_pole(sample_rate_hz, cutoff_hz);
            BiquadCoeffs {
                b0: 1.0,
                b1: -1.0,
                b2: 0.0,
                a1: -pole,
                a2: 0.0,
            }
        }
        FilterMode::SubsonicHighpass => {
            compute_subsonic_butterworth_coeffs(sample_rate_hz, cutoff_hz)
        }
    }
}

pub fn compute_subsonic_butterworth_coeffs(sample_rate_hz: f64, cutoff_hz: f64) -> BiquadCoeffs {
    let omega = TAU * cutoff_hz / sample_rate_hz;
    let (sin_w, cos_w) = sin_cos_f64(omega);
    let q = FRAC_1_SQRT_2;
    let alpha = sin_w / (2.0 * q);
    let a0 = 1.0 + alpha;
    if !a0.is_finite() || abs_f64(a0) <= DENORMAL_THRESHOLD_F64 {
        return BiquadCoeffs::bypass();
    }
    let inv_a0 = 1.0 / a0;
    let one_plus_cos = 1.0 + cos_w;
    let b0 = (0.5 * one_plus_cos) * inv_a0;
    let b1 = -one_plus_cos * inv_a0;
    let b2 = b0;
    let a1 = (-2.0 * cos_w) * inv_a0;
    let a2 = (1.0 - alpha) * inv_a0;
    BiquadCoeffs { b0, b1, b2, a1, a2 }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), FilterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(FilterError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(cutoff_hz: f64) -> Result<(), FilterError> {
    if !cutoff_hz.is_finite() || !(MIN_CUTOFF_HZ..=MAX_CUTOFF_HZ).contains(&cutoff_hz) {
        return Err(FilterError::InvalidCutoffHz);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), FilterError> {
    if !smoothing_ms.is_finite() || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
        return Err(FilterError::InvalidSmoothingMs);
    }
    Ok(())
}

fn validate_channels(channels: usize) -> Result<(), FilterError> {
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(FilterError::InvalidChannels);
    }
    Ok(())
}

fn compute_smoothing_alpha(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * (smoothing_ms * 0.001);
    if tau_samples <= 1.0 {
        return 1.0;
    }
    let alpha = 1.0 - exp_neg_f64(1.0 / tau_samples);
    clamp_f64(alpha, 1.0e-6, 1.0)
}

fn sanitize_f64(value: f64, events: &mut u64) -> f64 {
    if !value.is_finite() {
        *events = events.saturating_add(1);
        return 0.0;
    }
    if abs_f64(value) < DENORMAL_THRESHOLD_F64 {
        if value != 0.0 {
            *events = events.saturating_add(1);
        }
        return 0.0;
    }
    value
}

fn clamp_output_f32(value: f64, events: &mut u64) -> f32 {
    let clean = sanitize_f64(value, events);
    let out = clean as f32;
    if !out.is_finite() {
        *events = events.saturating_add(1);
        return 0.0;
    }
    if out == 0.0 { 0.0 } else { out }
}

const fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

const fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

const fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

const fn lerp_f64(current: f64, target: f64, alpha: f64) -> f64 {
    current + alpha * (target - current)
}

fn exp_neg_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x > 700.0 {
        return 0.0;
    }
    let scaled = x / LN_2;
    let k = scaled as u32;
    let r = x - f64::from(k) * LN_2;
    let neg_r = -r;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= MAX_EXP_SERIES_TERMS {
        term *= neg_r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    let mut pow2 = 1.0;
    let mut i = 0;
    while i < k {
        pow2 *= 0.5;
        i += 1;
    }
    sum * pow2
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle % TAU;
    if x < 0.0 {
        x += TAU;
    }
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if x > PI {
        x = TAU - x;
        sign_sin = -1.0;
    }
    if x > 0.5 * PI {
        x = PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;

    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut n = 1;
    while n <= MAX_TRIG_SERIES_TERMS {
        let s_den = ((2 * n) * (2 * n + 1)) as f64;
        sin_term *= -x2 / s_den;
        sin_sum += sin_term;

        let c_den = ((2 * n - 1) * (2 * n)) as f64;
        cos_term *= -x2 / c_den;
        cos_sum += cos_term;

        if abs_f64(sin_term) < 1.0e-16 && abs_f64(cos_term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    (sign_sin * sin_sum, sign_cos * cos_sum)
}

#[cfg(test)]
mod tests;
