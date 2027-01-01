#![no_std]

use core::fmt;

const FDN_CHANNELS: usize = 8;
const MAX_DELAY_SAMPLES: usize = 4096;
const MAX_PRE_DELAY_SAMPLES: usize = 4096;
const MIN_DELAY_SAMPLES: usize = 16;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const HADAMARD_NORM: f32 = 0.353_553_38;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_RT60_SECONDS: f32 = 0.05;
const MAX_RT60_SECONDS: f32 = 30.0;
const MIN_CROSSOVER_HZ: f32 = 100.0;
const MAX_CROSSOVER_HZ: f32 = 16_000.0;
const MAX_PRE_DELAY_MS: f32 = 85.0;
const REFERENCE_SAMPLE_RATE_HZ: f64 = 48_000.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const MAX_LOOP_GAIN: f64 = 0.999_9;
const MIN_LOOP_GAIN: f64 = 1.0e-5;
const BASE_DELAY_SAMPLES_48K: [usize; FDN_CHANNELS] =
    [1499, 1789, 2081, 2411, 2749, 3083, 3449, 3821];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FdnReverbError {
    InvalidSampleRate,
    InvalidRt60Low,
    InvalidRt60High,
    InvalidDampingCutoff,
    InvalidPreDelayMs,
    InvalidWetMix,
    InvalidStereoWidth,
    BufferLengthMismatch,
}

impl FdnReverbError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 192000 Hz 之间",
            Self::InvalidRt60Low => "低频混响衰减时间无效，必须在 0.05 秒到 30.0 秒之间",
            Self::InvalidRt60High => "高频混响衰减时间无效，必须在 0.05 秒到 30.0 秒之间",
            Self::InvalidDampingCutoff => "阻尼分频频率无效，必须在 100 Hz 到奈奎斯特上限之间",
            Self::InvalidPreDelayMs => "预延迟时间无效，必须在 0 毫秒到 85 毫秒之间",
            Self::InvalidWetMix => "干湿混合比例无效，必须在 0.0 到 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度无效，必须在 0.0 到 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for FdnReverbError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl core::error::Error for FdnReverbError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FdnReverbConfig {
    pub sample_rate_hz: f32,
    pub rt60_low_s: f32,
    pub rt60_high_s: f32,
    pub damping_crossover_hz: f32,
    pub pre_delay_ms: f32,
    pub wet_mix: f32,
    pub stereo_width: f32,
}

impl Default for FdnReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rt60_low_s: 2.4,
            rt60_high_s: 1.1,
            damping_crossover_hz: 3_200.0,
            pre_delay_ms: 12.0,
            wet_mix: 0.32,
            stereo_width: 1.0,
        }
    }
}

impl FdnReverbConfig {
    pub fn validate(&self) -> Result<(), FdnReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FdnReverbError::InvalidSampleRate);
        }
        if !self.rt60_low_s.is_finite()
            || self.rt60_low_s < MIN_RT60_SECONDS
            || self.rt60_low_s > MAX_RT60_SECONDS
        {
            return Err(FdnReverbError::InvalidRt60Low);
        }
        if !self.rt60_high_s.is_finite()
            || self.rt60_high_s < MIN_RT60_SECONDS
            || self.rt60_high_s > MAX_RT60_SECONDS
        {
            return Err(FdnReverbError::InvalidRt60High);
        }
        let max_cutoff = (self.sample_rate_hz * 0.45).min(MAX_CROSSOVER_HZ);
        if !self.damping_crossover_hz.is_finite()
            || self.damping_crossover_hz < MIN_CROSSOVER_HZ
            || self.damping_crossover_hz > max_cutoff
        {
            return Err(FdnReverbError::InvalidDampingCutoff);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(FdnReverbError::InvalidPreDelayMs);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(FdnReverbError::InvalidWetMix);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 1.0 {
            return Err(FdnReverbError::InvalidStereoWidth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FdnReverbTelemetry {
    pub active_delay_lengths: [usize; FDN_CHANNELS],
    pub pre_delay_samples: usize,
    pub low_gains: [f32; FDN_CHANNELS],
    pub high_gains: [f32; FDN_CHANNELS],
    pub peak_output: f32,
    pub sanitized_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleShelfDamping {
    b0: f32,
    b1: f32,
    a1: f32,
    x1: f32,
    y1: f32,
    low_gain: f32,
    high_gain: f32,
}

impl OnePoleShelfDamping {
    fn from_rt60(
        delay_samples: usize,
        sample_rate_hz: f32,
        rt60_low_s: f32,
        rt60_high_s: f32,
        crossover_hz: f32,
    ) -> Self {
        let g_low = loop_gain_for_rt60(delay_samples, sample_rate_hz, rt60_low_s);
        let g_high = loop_gain_for_rt60(delay_samples, sample_rate_hz, rt60_high_s);
        let omega_half = PI * (crossover_hz as f64) / (sample_rate_hz as f64);
        let clamped_omega = omega_half.clamp(1.0e-5, PI * 0.5 - 1.0e-5);
        let tangent = tan_pos_lt_half_pi(clamped_omega);
        let inv_denom = 1.0 / (tangent + 1.0);
        let b0 = ((g_low * tangent + g_high) * inv_denom) as f32;
        let b1 = ((g_low * tangent - g_high) * inv_denom) as f32;
        let a1 = ((tangent - 1.0) * inv_denom) as f32;
        Self {
            b0,
            b1,
            a1,
            x1: 0.0,
            y1: 0.0,
            low_gain: g_low as f32,
            high_gain: g_high as f32,
        }
    }

    fn process(&mut self, input: f32, sanitized_count: &mut u64) -> f32 {
        let x = sanitize_sample(input, sanitized_count);
        let raw = self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1;
        let y = sanitize_sample(raw, sanitized_count);
        self.x1 = x;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct HadamardFdnReverbDsp {
    config: FdnReverbConfig,
    delay_buffers: [[f32; MAX_DELAY_SAMPLES]; FDN_CHANNELS],
    delay_lengths: [usize; FDN_CHANNELS],
    delay_write_indices: [usize; FDN_CHANNELS],
    damping_filters: [OnePoleShelfDamping; FDN_CHANNELS],
    pre_delay_left: [f32; MAX_PRE_DELAY_SAMPLES],
    pre_delay_right: [f32; MAX_PRE_DELAY_SAMPLES],
    pre_delay_samples: usize,
    pre_delay_write_idx: usize,
    peak_output: f32,
    sanitized_count: u64,
}

impl HadamardFdnReverbDsp {
    pub fn new(config: FdnReverbConfig) -> Result<Self, FdnReverbError> {
        config.validate()?;
        let delay_lengths = compute_coprime_delays(config.sample_rate_hz);
        let damping_filters = build_damping_filters(&delay_lengths, &config);
        let pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        Ok(Self {
            config,
            delay_buffers: [[0.0; MAX_DELAY_SAMPLES]; FDN_CHANNELS],
            delay_lengths,
            delay_write_indices: [0; FDN_CHANNELS],
            damping_filters,
            pre_delay_left: [0.0; MAX_PRE_DELAY_SAMPLES],
            pre_delay_right: [0.0; MAX_PRE_DELAY_SAMPLES],
            pre_delay_samples,
            pre_delay_write_idx: 0,
            peak_output: 0.0,
            sanitized_count: 0,
        })
    }

    pub fn config(&self) -> FdnReverbConfig {
        self.config
    }

    pub fn delay_lengths(&self) -> [usize; FDN_CHANNELS] {
        self.delay_lengths
    }

    pub fn set_config(&mut self, config: FdnReverbConfig) -> Result<(), FdnReverbError> {
        config.validate()?;
        let new_lengths = compute_coprime_delays(config.sample_rate_hz);
        let sample_rate_changed = new_lengths != self.delay_lengths;
        self.delay_lengths = new_lengths;
        self.damping_filters = build_damping_filters(&self.delay_lengths, &config);
        self.pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        self.config = config;
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < FDN_CHANNELS {
            self.delay_buffers[ch].fill(0.0);
            self.delay_write_indices[ch] = 0;
            self.damping_filters[ch].reset();
            ch += 1;
        }
        self.pre_delay_left.fill(0.0);
        self.pre_delay_right.fill(0.0);
        self.pre_delay_write_idx = 0;
        self.peak_output = 0.0;
        self.sanitized_count = 0;
    }

    pub fn telemetry(&self) -> FdnReverbTelemetry {
        let mut low_gains = [0.0f32; FDN_CHANNELS];
        let mut high_gains = [0.0f32; FDN_CHANNELS];
        let mut ch = 0usize;
        while ch < FDN_CHANNELS {
            low_gains[ch] = self.damping_filters[ch].low_gain;
            high_gains[ch] = self.damping_filters[ch].high_gain;
            ch += 1;
        }
        FdnReverbTelemetry {
            active_delay_lengths: self.delay_lengths,
            pre_delay_samples: self.pre_delay_samples,
            low_gains,
            high_gains,
            peak_output: self.peak_output,
            sanitized_count: self.sanitized_count,
        }
    }

    pub fn process_frame(&mut self, input_left: f32, input_right: f32) -> (f32, f32) {
        let dry_left = sanitize_sample(input_left, &mut self.sanitized_count);
        let dry_right = sanitize_sample(input_right, &mut self.sanitized_count);

        let (delayed_left, delayed_right) = self.read_write_pre_delay(dry_left, dry_right);

        let mut tapped = [0.0f32; FDN_CHANNELS];
        let mut ch = 0usize;
        while ch < FDN_CHANNELS {
            let write_idx = self.delay_write_indices[ch];
            let raw_sample = self.delay_buffers[ch][write_idx];
            let damped = self.damping_filters[ch].process(raw_sample, &mut self.sanitized_count);
            tapped[ch] = damped;
            ch += 1;
        }

        let mut mixed = tapped;
        fwht8_normalized(&mut mixed);

        let input_drive = [
            0.5 * delayed_left,
            0.5 * delayed_right,
            -0.5 * delayed_left,
            -0.5 * delayed_right,
            0.5 * delayed_left,
            -0.5 * delayed_right,
            -0.5 * delayed_left,
            0.5 * delayed_right,
        ];

        ch = 0;
        while ch < FDN_CHANNELS {
            let next_sample =
                sanitize_sample(mixed[ch] + input_drive[ch], &mut self.sanitized_count);
            let write_idx = self.delay_write_indices[ch];
            self.delay_buffers[ch][write_idx] = next_sample;
            let len = self.delay_lengths[ch];
            let next_idx = write_idx + 1;
            self.delay_write_indices[ch] = if next_idx >= len { 0 } else { next_idx };
            ch += 1;
        }

        let raw_wet_left = (tapped[0] + tapped[2] - tapped[4] - tapped[6]) * 0.5;
        let raw_wet_right = (tapped[1] - tapped[3] + tapped[5] - tapped[7]) * 0.5;

        let mid = 0.5 * (raw_wet_left + raw_wet_right);
        let side = 0.5 * (raw_wet_left - raw_wet_right) * self.config.stereo_width;
        let wet_left = mid + side;
        let wet_right = mid - side;

        let dry_gain = 1.0 - self.config.wet_mix;
        let wet_gain = self.config.wet_mix;
        let out_left = sanitize_sample(
            dry_left * dry_gain + wet_left * wet_gain,
            &mut self.sanitized_count,
        );
        let out_right = sanitize_sample(
            dry_right * dry_gain + wet_right * wet_gain,
            &mut self.sanitized_count,
        );

        let frame_peak = abs_f32(out_left).max(abs_f32(out_right));
        if frame_peak > self.peak_output {
            self.peak_output = frame_peak;
        }

        (out_left, out_right)
    }

    pub fn process_stereo_buffers(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), FdnReverbError> {
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(FdnReverbError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < in_left.len() {
            let (left, right) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = left;
            out_right[idx] = right;
            idx += 1;
        }
        Ok(())
    }

    fn read_write_pre_delay(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.pre_delay_samples == 0 {
            return (left, right);
        }
        let idx = self.pre_delay_write_idx;
        let read_left = self.pre_delay_left[idx];
        let read_right = self.pre_delay_right[idx];
        self.pre_delay_left[idx] = left;
        self.pre_delay_right[idx] = right;
        let next = idx + 1;
        self.pre_delay_write_idx = if next >= self.pre_delay_samples {
            0
        } else {
            next
        };
        (read_left, read_right)
    }
}

pub fn fwht8_normalized(values: &mut [f32; FDN_CHANNELS]) {
    let mut i = 0usize;
    while i < FDN_CHANNELS {
        let a = values[i];
        let b = values[i + 1];
        values[i] = a + b;
        values[i + 1] = a - b;
        i += 2;
    }

    let mut base = 0usize;
    while base < FDN_CHANNELS {
        let mut offset = 0usize;
        while offset < 2 {
            let a = values[base + offset];
            let b = values[base + offset + 2];
            values[base + offset] = a + b;
            values[base + offset + 2] = a - b;
            offset += 1;
        }
        base += 4;
    }

    let mut offset = 0usize;
    while offset < 4 {
        let a = values[offset];
        let b = values[offset + 4];
        values[offset] = (a + b) * HADAMARD_NORM;
        values[offset + 4] = (a - b) * HADAMARD_NORM;
        offset += 1;
    }
}

pub fn loop_gain_for_rt60(delay_samples: usize, sample_rate_hz: f32, rt60_seconds: f32) -> f64 {
    let delay_seconds = (delay_samples as f64) / (sample_rate_hz as f64);
    let exponent = -3.0 * delay_seconds / (rt60_seconds as f64);
    let raw = pow10_f64(exponent);
    raw.clamp(MIN_LOOP_GAIN, MAX_LOOP_GAIN)
}

fn build_damping_filters(
    delay_lengths: &[usize; FDN_CHANNELS],
    config: &FdnReverbConfig,
) -> [OnePoleShelfDamping; FDN_CHANNELS] {
    let mut filters = [OnePoleShelfDamping::from_rt60(
        delay_lengths[0],
        config.sample_rate_hz,
        config.rt60_low_s,
        config.rt60_high_s,
        config.damping_crossover_hz,
    ); FDN_CHANNELS];
    let mut ch = 1usize;
    while ch < FDN_CHANNELS {
        filters[ch] = OnePoleShelfDamping::from_rt60(
            delay_lengths[ch],
            config.sample_rate_hz,
            config.rt60_low_s,
            config.rt60_high_s,
            config.damping_crossover_hz,
        );
        ch += 1;
    }
    filters
}

fn compute_pre_delay_samples(sample_rate_hz: f32, pre_delay_ms: f32) -> usize {
    let raw = (sample_rate_hz as f64) * (pre_delay_ms as f64) * 0.001;
    let rounded = round_non_negative_f64(raw);
    rounded.min(MAX_PRE_DELAY_SAMPLES - 1)
}

fn compute_coprime_delays(sample_rate_hz: f32) -> [usize; FDN_CHANNELS] {
    let scale = (sample_rate_hz as f64) / REFERENCE_SAMPLE_RATE_HZ;
    let mut lengths = [MIN_DELAY_SAMPLES; FDN_CHANNELS];
    let mut ch = 0usize;
    while ch < FDN_CHANNELS {
        let scaled = round_non_negative_f64((BASE_DELAY_SAMPLES_48K[ch] as f64) * scale);
        let mut candidate = scaled.clamp(MIN_DELAY_SAMPLES, MAX_DELAY_SAMPLES - 1);
        if candidate % 2 == 0 {
            candidate = if candidate + 1 < MAX_DELAY_SAMPLES {
                candidate + 1
            } else {
                candidate - 1
            };
        }
        while !is_coprime_with_prefix(candidate, &lengths, ch) {
            if candidate + 2 < MAX_DELAY_SAMPLES {
                candidate += 2;
            } else {
                candidate = MIN_DELAY_SAMPLES + 1;
                while !is_coprime_with_prefix(candidate, &lengths, ch)
                    && candidate + 2 < MAX_DELAY_SAMPLES
                {
                    candidate += 2;
                }
                break;
            }
        }
        lengths[ch] = candidate;
        ch += 1;
    }
    lengths
}

fn is_coprime_with_prefix(candidate: usize, lengths: &[usize; FDN_CHANNELS], count: usize) -> bool {
    let mut i = 0usize;
    while i < count {
        if candidate == lengths[i] || gcd_usize(candidate, lengths[i]) != 1 {
            return false;
        }
        i += 1;
    }
    true
}

fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

fn sanitize_sample(sample: f32, sanitized_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if abs_f32(sample) < DENORMAL_FLOOR {
        if sample != 0.0 {
            *sanitized_count = sanitized_count.saturating_add(1);
        }
        return 0.0;
    }
    sample
}

fn abs_f32(value: f32) -> f32 {
    f32::from_bits(value.to_bits() & 0x7fff_ffff)
}

fn round_non_negative_f64(value: f64) -> usize {
    if value <= 0.0 {
        0
    } else {
        (value + 0.5) as usize
    }
}

fn round_to_i64(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}

fn pow10_f64(exponent: f64) -> f64 {
    exp_f64(exponent * LN_10)
}

fn exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(-700.0, 700.0);
    let k = round_to_i64(clamped / LN_2);
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut n = 1usize;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    sum * scale
}

fn tan_pos_lt_half_pi(angle: f64) -> f64 {
    if angle <= PI * 0.25 {
        sin_poly(angle) / cos_poly(angle)
    } else {
        let comp = PI * 0.5 - angle;
        cos_poly(comp) / sin_poly(comp)
    }
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1usize;
    while n <= 6 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut n = 1usize;
    while n <= 6 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

#[cfg(test)]
mod tests;
