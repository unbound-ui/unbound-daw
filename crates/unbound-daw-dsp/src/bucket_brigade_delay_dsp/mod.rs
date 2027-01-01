use core::fmt;

const MAX_STAGES: usize = 4096;
const MIN_STAGES: usize = 64;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_DELAY_MS: f32 = 2000.0;
const MAX_FEEDBACK: f32 = 0.98;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 12.0;
const MAX_CLOCK_NOISE: f32 = 0.2;
const MAX_CLOCK_BLEED: f32 = 0.1;
const MIN_ROLLOFF_HZ: f32 = 200.0;
const MAX_ROLLOFF_HZ: f32 = 24000.0;
const MAX_MOD_RATE_HZ: f32 = 12.0;
const MIN_MOD_RATE_HZ: f32 = 0.01;
const MAX_BIAS: f32 = 0.5;
const TWO_PI: f32 = 6.283_185_5;
const PI: f32 = 3.141_592_7;
const COMPAND_EPS: f32 = 0.08;
const DEFAULT_NOISE_SEED: u32 = 0x5A3C_9E17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidDelayMs,
    InvalidFeedback,
    InvalidMix,
    InvalidDrive,
    InvalidCompandAmount,
    InvalidClockNoise,
    InvalidClockBleed,
    InvalidRolloffHz,
    InvalidModDepth,
    InvalidModRateHz,
    InvalidBias,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl fmt::Display for BbdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidStageCount => "电荷转移级数必须位于 64 至 4096 之间",
            Self::InvalidDelayMs => "延迟时间必须为有限值且位于 1 至 2000 毫秒之间",
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 0 至 0.98 之间",
            Self::InvalidMix => "干湿比必须为有限值且位于 0 至 1 之间",
            Self::InvalidDrive => "压扩饱和驱动必须为有限值且位于 0.1 至 12 之间",
            Self::InvalidCompandAmount => "压扩强度必须为有限值且位于 0 至 1 之间",
            Self::InvalidClockNoise => "时钟噪声强度必须为有限值且位于 0 至 0.2 之间",
            Self::InvalidClockBleed => "时钟串扰强度必须为有限值且位于 0 至 0.1 之间",
            Self::InvalidRolloffHz => "高频滚降截止频率必须为有限值且位于 200 至 24000 赫兹之间",
            Self::InvalidModDepth => "调制深度必须为有限值且位于 0 至 1 之间",
            Self::InvalidModRateHz => "调制速率必须为有限值且位于 0.01 至 12 赫兹之间",
            Self::InvalidBias => "偏置对称度必须为有限值且位于 -0.5 至 0.5 之间",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

impl core::error::Error for BbdError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdConfig {
    pub stage_count: usize,
    pub delay_ms: f32,
    pub feedback: f32,
    pub mix: f32,
    pub drive: f32,
    pub compand_amount: f32,
    pub clock_noise: f32,
    pub clock_bleed: f32,
    pub hf_rolloff_hz: f32,
    pub mod_depth: f32,
    pub mod_rate_hz: f32,
    pub bias: f32,
}

impl Default for BbdConfig {
    fn default() -> Self {
        Self {
            stage_count: 1024,
            delay_ms: 180.0,
            feedback: 0.42,
            mix: 0.45,
            drive: 1.6,
            compand_amount: 0.72,
            clock_noise: 0.008,
            clock_bleed: 0.003,
            hf_rolloff_hz: 3600.0,
            mod_depth: 0.08,
            mod_rate_hz: 0.65,
            bias: 0.04,
        }
    }
}

impl BbdConfig {
    pub fn validate(&self) -> Result<(), BbdError> {
        if self.stage_count < MIN_STAGES || self.stage_count > MAX_STAGES {
            return Err(BbdError::InvalidStageCount);
        }
        if !in_range_finite(self.delay_ms, MIN_DELAY_MS, MAX_DELAY_MS) {
            return Err(BbdError::InvalidDelayMs);
        }
        if !in_range_finite(self.feedback, 0.0, MAX_FEEDBACK) {
            return Err(BbdError::InvalidFeedback);
        }
        if !in_range_finite(self.mix, 0.0, 1.0) {
            return Err(BbdError::InvalidMix);
        }
        if !in_range_finite(self.drive, MIN_DRIVE, MAX_DRIVE) {
            return Err(BbdError::InvalidDrive);
        }
        if !in_range_finite(self.compand_amount, 0.0, 1.0) {
            return Err(BbdError::InvalidCompandAmount);
        }
        if !in_range_finite(self.clock_noise, 0.0, MAX_CLOCK_NOISE) {
            return Err(BbdError::InvalidClockNoise);
        }
        if !in_range_finite(self.clock_bleed, 0.0, MAX_CLOCK_BLEED) {
            return Err(BbdError::InvalidClockBleed);
        }
        if !in_range_finite(self.hf_rolloff_hz, MIN_ROLLOFF_HZ, MAX_ROLLOFF_HZ) {
            return Err(BbdError::InvalidRolloffHz);
        }
        if !in_range_finite(self.mod_depth, 0.0, 1.0) {
            return Err(BbdError::InvalidModDepth);
        }
        if !in_range_finite(self.mod_rate_hz, MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ) {
            return Err(BbdError::InvalidModRateHz);
        }
        if !in_range_finite(self.bias, -MAX_BIAS, MAX_BIAS) {
            return Err(BbdError::InvalidBias);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdTelemetry {
    pub effective_delay_ms: f32,
    pub effective_clock_hz: f32,
    pub active_cutoff_hz: f32,
    pub compressor_envelope: f32,
    pub expander_envelope: f32,
    pub peak_bucket_abs: f32,
    pub processed_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLp {
    state: f32,
}

impl OnePoleLp {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let next = self.state + coeff * (input - self.state);
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct TwoPoleLp {
    stage1: OnePoleLp,
    stage2: OnePoleLp,
}

impl TwoPoleLp {
    fn new() -> Self {
        Self {
            stage1: OnePoleLp::new(),
            stage2: OnePoleLp::new(),
        }
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let mid = self.stage1.process(input, coeff);
        self.stage2.process(mid, coeff)
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    level: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl EnvelopeFollower {
    fn new(sample_rate_hz: f32, attack_ms: f32, release_ms: f32) -> Self {
        Self {
            level: 0.0,
            attack_coeff: one_pole_time_coeff(sample_rate_hz, attack_ms),
            release_coeff: one_pole_time_coeff(sample_rate_hz, release_ms),
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let mag = abs_f32(input);
        let coeff = if mag > self.level {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = self.level + coeff * (mag - self.level);
        self.level = flush_denormal(next);
        self.level
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BbdEngine {
    sample_rate_hz: f32,
    config: BbdConfig,
    buckets: [f32; MAX_STAGES],
    write_idx: usize,
    clock_accum: f32,
    held_sample: f32,
    prev_held_sample: f32,
    lfo_phase: f32,
    bleed_phase: f32,
    noise_state: u32,
    comp_env: EnvelopeFollower,
    exp_env: EnvelopeFollower,
    anti_alias: TwoPoleLp,
    reconstruct: TwoPoleLp,
    feedback_lp: OnePoleLp,
    dc_prev_in: f32,
    dc_prev_out: f32,
    effective_delay_ms: f32,
    effective_clock_hz: f32,
    active_cutoff_hz: f32,
    peak_bucket_abs: f32,
    processed_samples: u64,
}

impl BbdEngine {
    pub fn new(sample_rate_hz: f32, config: BbdConfig) -> Result<Self, BbdError> {
        if !in_range_finite(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(BbdError::InvalidSampleRate);
        }
        config.validate()?;
        let initial_clock_hz = compute_clock_hz(config.stage_count, config.delay_ms);
        let initial_cutoff_hz =
            compute_active_cutoff(config.hf_rolloff_hz, initial_clock_hz, sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            config,
            buckets: [0.0; MAX_STAGES],
            write_idx: 0,
            clock_accum: 0.0,
            held_sample: 0.0,
            prev_held_sample: 0.0,
            lfo_phase: 0.0,
            bleed_phase: 0.0,
            noise_state: DEFAULT_NOISE_SEED,
            comp_env: EnvelopeFollower::new(sample_rate_hz, 3.0, 65.0),
            exp_env: EnvelopeFollower::new(sample_rate_hz, 3.5, 72.0),
            anti_alias: TwoPoleLp::new(),
            reconstruct: TwoPoleLp::new(),
            feedback_lp: OnePoleLp::new(),
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            effective_delay_ms: config.delay_ms,
            effective_clock_hz: initial_clock_hz,
            active_cutoff_hz: initial_cutoff_hz,
            peak_bucket_abs: 0.0,
            processed_samples: 0,
        })
    }

    pub fn set_config(&mut self, config: BbdConfig) -> Result<(), BbdError> {
        config.validate()?;
        self.config = config;
        let clock_hz = compute_clock_hz(config.stage_count, config.delay_ms);
        self.effective_delay_ms = config.delay_ms;
        self.effective_clock_hz = clock_hz;
        self.active_cutoff_hz =
            compute_active_cutoff(config.hf_rolloff_hz, clock_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn config(&self) -> BbdConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn effective_clock_hz(&self) -> f32 {
        self.effective_clock_hz
    }

    pub fn active_cutoff_hz(&self) -> f32 {
        self.active_cutoff_hz
    }

    pub fn seed_noise(&mut self, seed: u32) {
        self.noise_state = if seed == 0 { DEFAULT_NOISE_SEED } else { seed };
    }

    pub fn reset(&mut self) {
        self.buckets = [0.0; MAX_STAGES];
        self.write_idx = 0;
        self.clock_accum = 0.0;
        self.held_sample = 0.0;
        self.prev_held_sample = 0.0;
        self.lfo_phase = 0.0;
        self.bleed_phase = 0.0;
        self.comp_env.reset();
        self.exp_env.reset();
        self.anti_alias.reset();
        self.reconstruct.reset();
        self.feedback_lp.reset();
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.peak_bucket_abs = 0.0;
        self.processed_samples = 0;
    }

    pub fn telemetry(&self) -> BbdTelemetry {
        BbdTelemetry {
            effective_delay_ms: self.effective_delay_ms,
            effective_clock_hz: self.effective_clock_hz,
            active_cutoff_hz: self.active_cutoff_hz,
            compressor_envelope: self.comp_env.level,
            expander_envelope: self.exp_env.level,
            peak_bucket_abs: self.peak_bucket_abs,
            processed_samples: self.processed_samples,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> Result<f32, BbdError> {
        if !input.is_finite() {
            return Err(BbdError::NonFiniteInput);
        }

        let lfo_value = fast_sin(self.lfo_phase * TWO_PI);
        self.lfo_phase += self.config.mod_rate_hz / self.sample_rate_hz;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }

        let mod_ratio = 1.0 + lfo_value * self.config.mod_depth * 0.12;
        let mod_delay_ms = clamp_f32(self.config.delay_ms * mod_ratio, MIN_DELAY_MS, MAX_DELAY_MS);
        let clock_hz = compute_clock_hz(self.config.stage_count, mod_delay_ms);
        let cutoff_hz =
            compute_active_cutoff(self.config.hf_rolloff_hz, clock_hz, self.sample_rate_hz);
        let filter_coeff = one_pole_freq_coeff(self.sample_rate_hz, cutoff_hz);
        let fb_coeff = one_pole_freq_coeff(self.sample_rate_hz, cutoff_hz * 0.72);

        self.effective_delay_ms = mod_delay_ms;
        self.effective_clock_hz = clock_hz;
        self.active_cutoff_hz = cutoff_hz;

        let fb_signal = self.feedback_lp.process(self.held_sample, fb_coeff) * self.config.feedback;
        let sum_in = input + fb_signal;
        let pre_filtered = self.anti_alias.process(sum_in, filter_coeff);

        let c_env = self.comp_env.process(pre_filtered);
        let comp_gain = 1.0 / (c_env + COMPAND_EPS);
        let comp_blend = 1.0 + self.config.compand_amount * (clamp_f32(comp_gain, 0.2, 4.0) - 1.0);
        let compressed = pre_filtered * comp_blend;
        let saturated = saturate_bucket(compressed, self.config.drive, self.config.bias);

        let noise = self.next_bipolar_noise() * self.config.clock_noise;
        self.bleed_phase += clock_hz / self.sample_rate_hz;
        if self.bleed_phase >= 1.0 {
            self.bleed_phase -= 1.0;
        }
        let bleed_wave = if self.bleed_phase < 0.5 { 1.0 } else { -1.0 };
        let bleed = bleed_wave * self.config.clock_bleed * 0.25;
        let to_bucket = clamp_f32(saturated + noise + bleed, -1.5, 1.5);

        let mag = abs_f32(to_bucket);
        if mag > self.peak_bucket_abs {
            self.peak_bucket_abs = mag;
        }

        let stages = self.config.stage_count;
        let step_rate = clock_hz / self.sample_rate_hz;
        self.clock_accum += step_rate;
        let mut ticks = 0usize;
        while self.clock_accum >= 1.0 && ticks < 16 {
            self.clock_accum -= 1.0;
            self.prev_held_sample = self.held_sample;
            self.held_sample = self.buckets[self.write_idx];
            self.buckets[self.write_idx] = to_bucket;
            self.write_idx += 1;
            if self.write_idx >= stages {
                self.write_idx = 0;
            }
            ticks += 1;
        }

        let frac = clamp_f32(self.clock_accum, 0.0, 1.0);
        let interp = self.prev_held_sample + (self.held_sample - self.prev_held_sample) * frac;

        let e_env = self.exp_env.process(interp);
        let exp_target = clamp_f32((e_env + COMPAND_EPS) * 1.15, 0.25, 2.5);
        let exp_blend = 1.0 + self.config.compand_amount * (exp_target - 1.0);
        let expanded = interp * exp_blend;

        let reconstructed = self.reconstruct.process(expanded, filter_coeff);
        let dc_blocked = self.process_dc_block(reconstructed);
        let wet = clamp_f32(dc_blocked, -1.5, 1.5);
        let out = input * (1.0 - self.config.mix) + wet * self.config.mix;

        self.processed_samples = self.processed_samples.saturating_add(1);
        Ok(flush_denormal(out))
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), BbdError> {
        if input.len() != output.len() {
            return Err(BbdError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src)?;
        }
        Ok(())
    }

    fn process_dc_block(&mut self, input: f32) -> f32 {
        let out = input - self.dc_prev_in + 0.995 * self.dc_prev_out;
        self.dc_prev_in = flush_denormal(input);
        self.dc_prev_out = flush_denormal(out);
        self.dc_prev_out
    }

    fn next_bipolar_noise(&mut self) -> f32 {
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = if x == 0 { DEFAULT_NOISE_SEED } else { x };
        let norm = (x as f32) / (u32::MAX as f32);
        norm * 2.0 - 1.0
    }
}

fn in_range_finite(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < 1.0e-20 { 0.0 } else { x }
}

fn compute_clock_hz(stage_count: usize, delay_ms: f32) -> f32 {
    let delay_sec = clamp_f32(delay_ms * 0.001, 0.001, 2.0);
    let raw = (stage_count as f32) / (2.0 * delay_sec);
    clamp_f32(raw, 250.0, 200000.0)
}

fn compute_active_cutoff(requested_hz: f32, clock_hz: f32, sample_rate_hz: f32) -> f32 {
    let clock_nyquist = clock_hz * 0.42;
    let sr_limit = sample_rate_hz * 0.45;
    let upper = if clock_nyquist < sr_limit {
        clock_nyquist
    } else {
        sr_limit
    };
    let capped = if requested_hz < upper {
        requested_hz
    } else {
        upper
    };
    clamp_f32(capped, 150.0, sr_limit)
}

fn one_pole_freq_coeff(sample_rate_hz: f32, cutoff_hz: f32) -> f32 {
    let omega = TWO_PI * clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.45) / sample_rate_hz;
    omega / (1.0 + omega)
}

fn one_pole_time_coeff(sample_rate_hz: f32, time_ms: f32) -> f32 {
    let seconds = clamp_f32(time_ms * 0.001, 0.0001, 5.0);
    let samples = seconds * sample_rate_hz;
    1.0 / (1.0 + samples)
}

fn fast_tanh(x: f32) -> f32 {
    let clamped = clamp_f32(x, -3.5, 3.5);
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn saturate_bucket(input: f32, drive: f32, bias: f32) -> f32 {
    let biased = input * drive + bias;
    let center = fast_tanh(bias);
    let shaped = fast_tanh(biased) - center;
    let norm = fast_tanh(drive);
    if abs_f32(norm) > 1.0e-5 {
        shaped / norm
    } else {
        shaped
    }
}

fn fast_sin(phase_rad: f32) -> f32 {
    let mut x = phase_rad;
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    let y = (4.0 / PI) * x - (4.0 / (PI * PI)) * x * abs_f32(x);
    0.225 * (y * abs_f32(y) - y) + y
}

#[cfg(test)]
mod tests;
