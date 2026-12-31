use core::fmt;

pub const FDN_CHANNELS: usize = 4;
pub const MAX_DELAY_SAMPLES: usize = 4096;
pub const MAX_PREDELAY_SAMPLES: usize = 4096;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
pub const MIN_DECAY_TIME_S: f32 = 0.1;
pub const MAX_DECAY_TIME_S: f32 = 20.0;
pub const MIN_SIZE: f32 = 0.25;
pub const MAX_SIZE: f32 = 2.0;
pub const MAX_PRE_DELAY_MS: f32 = 85.0;
pub const MAX_HIGH_DAMPING: f32 = 0.99;
pub const MAX_LOW_DAMPING: f32 = 0.95;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;
pub const MAX_ABS_SAMPLE: f32 = 16.0;
pub const BASE_PRIME_DELAYS_48K: [usize; FDN_CHANNELS] = [1487, 1877, 2311, 2909];
const LN_10: f32 = 2.302_585_1;
const MIN_DELAY_PRIME: usize = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateReverbError {
    InvalidSampleRate,
    InvalidDecayTime,
    InvalidSize,
    InvalidPreDelay,
    InvalidHighDamping,
    InvalidLowDamping,
    InvalidMix,
    BlockLengthMismatch,
}

impl PlateReverbError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDecayTime => "混响衰减时间必须为有限值且位于 0.1 秒 至 20.0 秒 之间",
            Self::InvalidSize => "板式混响尺寸系数必须为有限值且位于 0.25 至 2.0 之间",
            Self::InvalidPreDelay => "预延迟时间必须为有限值且位于 0.0 毫秒 至 85.0 毫秒 之间",
            Self::InvalidHighDamping => "高频阻尼系数必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidLowDamping => "低频阻尼系数必须为有限值且位于 0.0 至 0.95 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::BlockLengthMismatch => "输入与输出缓冲区的采样长度不一致",
        }
    }
}

impl fmt::Display for PlateReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateReverbConfig {
    pub sample_rate_hz: f32,
    pub decay_time_s: f32,
    pub size: f32,
    pub pre_delay_ms: f32,
    pub high_damping: f32,
    pub low_damping: f32,
    pub mix: f32,
}

impl Default for PlateReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            decay_time_s: 2.2,
            size: 1.0,
            pre_delay_ms: 12.0,
            high_damping: 0.35,
            low_damping: 0.15,
            mix: 0.3,
        }
    }
}

impl PlateReverbConfig {
    pub fn validate(&self) -> Result<(), PlateReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PlateReverbError::InvalidSampleRate);
        }
        if !self.decay_time_s.is_finite()
            || self.decay_time_s < MIN_DECAY_TIME_S
            || self.decay_time_s > MAX_DECAY_TIME_S
        {
            return Err(PlateReverbError::InvalidDecayTime);
        }
        if !self.size.is_finite() || self.size < MIN_SIZE || self.size > MAX_SIZE {
            return Err(PlateReverbError::InvalidSize);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        if !self.high_damping.is_finite()
            || self.high_damping < 0.0
            || self.high_damping > MAX_HIGH_DAMPING
        {
            return Err(PlateReverbError::InvalidHighDamping);
        }
        if !self.low_damping.is_finite()
            || self.low_damping < 0.0
            || self.low_damping > MAX_LOW_DAMPING
        {
            return Err(PlateReverbError::InvalidLowDamping);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PlateReverbError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateReverbTelemetry {
    pub delay_lengths: [usize; FDN_CHANNELS],
    pub pre_delay_samples: usize,
    pub feedback_gains: [f32; FDN_CHANNELS],
    pub sanitized_events: u64,
    pub peak_wet: f32,
}

#[inline]
const fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    let clamped = x.clamp(-20.0, 20.0);
    let mut scaled = clamped;
    let mut squarings = 0u32;
    while abs_f32(scaled) > 0.25 && squarings < 8 {
        scaled *= 0.5;
        squarings += 1;
    }
    let mut term = 1.0f32;
    let mut sum = 1.0f32;
    let mut k = 1u32;
    while k <= 8 {
        term *= scaled / (k as f32);
        sum += term;
        k += 1;
    }
    let mut i = 0u32;
    while i < squarings {
        sum *= sum;
        i += 1;
    }
    sum
}

#[inline]
fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN_10)
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.is_subnormal() || abs_f32(sample) < DENORMAL_THRESHOLD {
        return 0.0;
    }
    sample.clamp(-MAX_ABS_SAMPLE, MAX_ABS_SAMPLE)
}

#[inline]
fn sanitize_tracked(sample: f32, counter: &mut u64) -> f32 {
    if !sample.is_finite() || sample.is_subnormal() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if abs_f32(sample) < DENORMAL_THRESHOLD {
        return 0.0;
    }
    if sample > MAX_ABS_SAMPLE {
        *counter = counter.saturating_add(1);
        return MAX_ABS_SAMPLE;
    }
    if sample < -MAX_ABS_SAMPLE {
        *counter = counter.saturating_add(1);
        return -MAX_ABS_SAMPLE;
    }
    sample
}

#[inline]
pub fn hadamard_mix_4(input: [f32; FDN_CHANNELS]) -> [f32; FDN_CHANNELS] {
    let a = input[0] + input[1];
    let b = input[0] - input[1];
    let c = input[2] + input[3];
    let d = input[2] - input[3];
    [0.5 * (a + c), 0.5 * (b + d), 0.5 * (a - c), 0.5 * (b - d)]
}

pub const fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut d = 5usize;
    while d * d <= n {
        if n.is_multiple_of(d) || n.is_multiple_of(d + 2) {
            return false;
        }
        d += 6;
    }
    true
}

fn nearest_distinct_prime(target: usize, used: &[usize; FDN_CHANNELS], count: usize) -> usize {
    let max_prime = MAX_DELAY_SAMPLES - 1;
    let clamped = target.clamp(MIN_DELAY_PRIME, max_prime);
    let mut candidate = clamped;
    while candidate <= max_prime {
        if is_prime(candidate) && !used_contains(used, count, candidate) {
            return candidate;
        }
        candidate += 1;
    }
    let mut down = clamped;
    while down >= MIN_DELAY_PRIME {
        if is_prime(down) && !used_contains(used, count, down) {
            return down;
        }
        down -= 1;
    }
    BASE_PRIME_DELAYS_48K[count.min(FDN_CHANNELS - 1)]
}

fn used_contains(used: &[usize; FDN_CHANNELS], count: usize, value: usize) -> bool {
    let mut i = 0usize;
    while i < count {
        if used[i] == value {
            return true;
        }
        i += 1;
    }
    false
}

fn compute_delay_lengths(sample_rate_hz: f32, size: f32) -> [usize; FDN_CHANNELS] {
    let scale = (sample_rate_hz / 48000.0) * size;
    let mut lengths = [0usize; FDN_CHANNELS];
    let mut i = 0usize;
    while i < FDN_CHANNELS {
        let raw = (BASE_PRIME_DELAYS_48K[i] as f32) * scale;
        let rounded = if raw.is_finite() && raw > 0.0 {
            (raw + 0.5) as usize
        } else {
            BASE_PRIME_DELAYS_48K[i]
        };
        lengths[i] = nearest_distinct_prime(rounded, &lengths, i);
        i += 1;
    }
    lengths
}

fn compute_feedback_gains(
    delay_lengths: [usize; FDN_CHANNELS],
    sample_rate_hz: f32,
    decay_time_s: f32,
) -> [f32; FDN_CHANNELS] {
    let denom = sample_rate_hz * decay_time_s;
    let mut gains = [0.0f32; FDN_CHANNELS];
    let mut i = 0usize;
    while i < FDN_CHANNELS {
        let exponent = -3.0 * (delay_lengths[i] as f32) / denom;
        gains[i] = pow10_f32(exponent).clamp(0.0, 0.995);
        i += 1;
    }
    gains
}

fn compute_pre_delay_samples(sample_rate_hz: f32, pre_delay_ms: f32) -> usize {
    let raw = pre_delay_ms * 0.001 * sample_rate_hz;
    if !raw.is_finite() || raw <= 0.0 {
        return 0;
    }
    let rounded = (raw + 0.5) as usize;
    rounded.min(MAX_PREDELAY_SAMPLES - 1)
}

#[derive(Debug, Clone)]
pub struct PlateReverbFdnDsp {
    config: PlateReverbConfig,
    delay_buffers: [[f32; MAX_DELAY_SAMPLES]; FDN_CHANNELS],
    delay_indices: [usize; FDN_CHANNELS],
    delay_lengths: [usize; FDN_CHANNELS],
    feedback_gains: [f32; FDN_CHANNELS],
    pre_delay_buffer: [f32; MAX_PREDELAY_SAMPLES],
    pre_delay_index: usize,
    pre_delay_samples: usize,
    hf_states: [f32; FDN_CHANNELS],
    lf_states: [f32; FDN_CHANNELS],
    sanitized_events: u64,
    peak_wet: f32,
}

impl PlateReverbFdnDsp {
    pub fn try_new(config: PlateReverbConfig) -> Result<Self, PlateReverbError> {
        config.validate()?;
        let delay_lengths = compute_delay_lengths(config.sample_rate_hz, config.size);
        let feedback_gains =
            compute_feedback_gains(delay_lengths, config.sample_rate_hz, config.decay_time_s);
        let pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        Ok(Self {
            config,
            delay_buffers: [[0.0; MAX_DELAY_SAMPLES]; FDN_CHANNELS],
            delay_indices: [0; FDN_CHANNELS],
            delay_lengths,
            feedback_gains,
            pre_delay_buffer: [0.0; MAX_PREDELAY_SAMPLES],
            pre_delay_index: 0,
            pre_delay_samples,
            hf_states: [0.0; FDN_CHANNELS],
            lf_states: [0.0; FDN_CHANNELS],
            sanitized_events: 0,
            peak_wet: 0.0,
        })
    }

    pub fn update_config(&mut self, config: PlateReverbConfig) -> Result<(), PlateReverbError> {
        config.validate()?;
        let delay_lengths = compute_delay_lengths(config.sample_rate_hz, config.size);
        let feedback_gains =
            compute_feedback_gains(delay_lengths, config.sample_rate_hz, config.decay_time_s);
        let pre_delay_samples =
            compute_pre_delay_samples(config.sample_rate_hz, config.pre_delay_ms);
        let mut i = 0usize;
        while i < FDN_CHANNELS {
            if self.delay_indices[i] >= delay_lengths[i] {
                self.delay_indices[i] = 0;
            }
            i += 1;
        }
        self.config = config;
        self.delay_lengths = delay_lengths;
        self.feedback_gains = feedback_gains;
        self.pre_delay_samples = pre_delay_samples;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < FDN_CHANNELS {
            self.delay_buffers[ch].fill(0.0);
            self.delay_indices[ch] = 0;
            self.hf_states[ch] = 0.0;
            self.lf_states[ch] = 0.0;
            ch += 1;
        }
        self.pre_delay_buffer.fill(0.0);
        self.pre_delay_index = 0;
        self.sanitized_events = 0;
        self.peak_wet = 0.0;
    }

    pub const fn config(&self) -> PlateReverbConfig {
        self.config
    }

    pub const fn delay_lengths(&self) -> [usize; FDN_CHANNELS] {
        self.delay_lengths
    }

    pub const fn pre_delay_samples(&self) -> usize {
        self.pre_delay_samples
    }

    pub const fn feedback_gains(&self) -> [f32; FDN_CHANNELS] {
        self.feedback_gains
    }

    pub const fn telemetry(&self) -> PlateReverbTelemetry {
        PlateReverbTelemetry {
            delay_lengths: self.delay_lengths,
            pre_delay_samples: self.pre_delay_samples,
            feedback_gains: self.feedback_gains,
            sanitized_events: self.sanitized_events,
            peak_wet: self.peak_wet,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_tracked(left, &mut self.sanitized_events);
        let dry_r = sanitize_tracked(right, &mut self.sanitized_events);
        let mono_in = 0.5 * (dry_l + dry_r);

        let pre_delayed = if self.pre_delay_samples == 0 {
            mono_in
        } else {
            let read_idx = (self.pre_delay_index + MAX_PREDELAY_SAMPLES - self.pre_delay_samples)
                % MAX_PREDELAY_SAMPLES;
            let delayed = self.pre_delay_buffer[read_idx];
            self.pre_delay_buffer[self.pre_delay_index] = mono_in;
            self.pre_delay_index += 1;
            if self.pre_delay_index >= MAX_PREDELAY_SAMPLES {
                self.pre_delay_index = 0;
            }
            sanitize_tracked(delayed, &mut self.sanitized_events)
        };

        let mut taps = [0.0f32; FDN_CHANNELS];
        let mut ch = 0usize;
        while ch < FDN_CHANNELS {
            let idx = self.delay_indices[ch];
            taps[ch] = sanitize_tracked(self.delay_buffers[ch][idx], &mut self.sanitized_events);
            ch += 1;
        }

        let mixed = hadamard_mix_4(taps);
        let hf_damp = self.config.high_damping;
        let hf_keep = 1.0 - hf_damp;
        let lf_damp = self.config.low_damping;
        let lf_pole = 0.015;
        let input_signs = [0.5f32, -0.5f32, 0.5f32, -0.5f32];

        ch = 0;
        while ch < FDN_CHANNELS {
            let hf_out = hf_keep * mixed[ch] + hf_damp * self.hf_states[ch];
            self.hf_states[ch] = sanitize_tracked(hf_out, &mut self.sanitized_events);

            let lf_lp = self.lf_states[ch] + lf_pole * (self.hf_states[ch] - self.lf_states[ch]);
            self.lf_states[ch] = sanitize_tracked(lf_lp, &mut self.sanitized_events);
            let damped = self.hf_states[ch] - lf_damp * self.lf_states[ch];

            let feedback = pre_delayed * input_signs[ch] + self.feedback_gains[ch] * damped;
            let clean_fb = sanitize_tracked(feedback, &mut self.sanitized_events);

            let idx = self.delay_indices[ch];
            self.delay_buffers[ch][idx] = clean_fb;
            let next_idx = idx + 1;
            self.delay_indices[ch] = if next_idx >= self.delay_lengths[ch] {
                0
            } else {
                next_idx
            };
            ch += 1;
        }

        let wet_l = sanitize_tracked(0.5 * (taps[0] + taps[2]), &mut self.sanitized_events);
        let wet_r = sanitize_tracked(0.5 * (taps[1] + taps[3]), &mut self.sanitized_events);

        let peak = abs_f32(wet_l).max(abs_f32(wet_r));
        if peak > self.peak_wet {
            self.peak_wet = peak;
        }

        let mix = self.config.mix;
        let dry_gain = 1.0 - mix;
        let out_l = sanitize_tracked(dry_l * dry_gain + wet_l * mix, &mut self.sanitized_events);
        let out_r = sanitize_tracked(dry_r * dry_gain + wet_r * mix, &mut self.sanitized_events);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(PlateReverbError::BlockLengthMismatch);
        }
        let mut i = 0usize;
        while i < len {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
