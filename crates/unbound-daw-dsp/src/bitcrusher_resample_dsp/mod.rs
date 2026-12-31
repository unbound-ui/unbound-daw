use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_HOLD_SAMPLES: f32 = 1.0;
const MAX_HOLD_SAMPLES: f32 = 1_024.0;
const MAX_GAIN: f32 = 16.0;
const MAX_DRIVE: f32 = 16.0;
const DC_BLOCK_CUTOFF_HZ: f32 = 20.0;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const DEFAULT_SEED_LEFT: u32 = 0x6D2B_79F5;
const DEFAULT_SEED_RIGHT: u32 = 0x9E37_79B9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidHoldSamples,
    InvalidTargetRate,
    InvalidInputGain,
    InvalidOutputGain,
    InvalidWetMix,
    InvalidDitherAmount,
    InvalidDrive,
    InvalidChannelCount,
    BufferLengthMismatch,
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 1000 Hz 至 384000 Hz 范围内",
            Self::InvalidBitDepth => "量化位深必须为有限值且处于 1.0 至 24.0 范围内",
            Self::InvalidHoldSamples => "零阶保持降采样因子必须为有限值且处于 1.0 至 1024.0 范围内",
            Self::InvalidTargetRate => "目标降采样率必须为有限正数且不超过当前采样率",
            Self::InvalidInputGain => "输入增益必须为有限非负数且不超过 16.0",
            Self::InvalidOutputGain => "输出增益必须为有限非负数且不超过 16.0",
            Self::InvalidWetMix => "干湿混合比例必须为有限值且处于 0.0 至 1.0 范围内",
            Self::InvalidDitherAmount => "抖动幅度必须为有限值且处于 0.0 至 1.0 范围内",
            Self::InvalidDrive => "软削波驱动参数必须为有限非负数且不超过 16.0",
            Self::InvalidChannelCount => "声道数必须为 1 或 2",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致或不是声道数的整数倍",
        };
        f.write_str(message)
    }
}

impl Error for BitcrusherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeMode {
    #[default]
    MidTread,
    MidRiser,
    Truncate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f32,
    pub bit_depth: f32,
    pub hold_samples: f32,
    pub input_gain: f32,
    pub output_gain: f32,
    pub wet_mix: f32,
    pub dither_amount: f32,
    pub soft_clip_drive: f32,
    pub mode: QuantizeMode,
    pub dc_block_enabled: bool,
}

impl Default for BitcrusherConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bit_depth: 16.0,
            hold_samples: 1.0,
            input_gain: 1.0,
            output_gain: 1.0,
            wet_mix: 1.0,
            dither_amount: 0.0,
            soft_clip_drive: 0.0,
            mode: QuantizeMode::MidTread,
            dc_block_enabled: false,
        }
    }
}

impl BitcrusherConfig {
    pub fn new(sample_rate_hz: f32) -> Result<Self, BitcrusherError> {
        let cfg = Self {
            sample_rate_hz,
            ..Self::default()
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BitcrusherError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.hold_samples.is_finite()
            || self.hold_samples < MIN_HOLD_SAMPLES
            || self.hold_samples > MAX_HOLD_SAMPLES
        {
            return Err(BitcrusherError::InvalidHoldSamples);
        }
        if !self.input_gain.is_finite() || self.input_gain < 0.0 || self.input_gain > MAX_GAIN {
            return Err(BitcrusherError::InvalidInputGain);
        }
        if !self.output_gain.is_finite() || self.output_gain < 0.0 || self.output_gain > MAX_GAIN {
            return Err(BitcrusherError::InvalidOutputGain);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(BitcrusherError::InvalidWetMix);
        }
        if !self.dither_amount.is_finite() || self.dither_amount < 0.0 || self.dither_amount > 1.0 {
            return Err(BitcrusherError::InvalidDitherAmount);
        }
        if !self.soft_clip_drive.is_finite()
            || self.soft_clip_drive < 0.0
            || self.soft_clip_drive > MAX_DRIVE
        {
            return Err(BitcrusherError::InvalidDrive);
        }
        Ok(())
    }

    pub fn with_bit_depth(mut self, bit_depth: f32) -> Result<Self, BitcrusherError> {
        self.bit_depth = bit_depth;
        self.validate()?;
        Ok(self)
    }

    pub fn with_hold_samples(mut self, hold_samples: f32) -> Result<Self, BitcrusherError> {
        self.hold_samples = hold_samples;
        self.validate()?;
        Ok(self)
    }

    pub fn with_target_sample_rate(mut self, target_rate_hz: f32) -> Result<Self, BitcrusherError> {
        let hold = compute_hold_from_target_rate(self.sample_rate_hz, target_rate_hz)?;
        self.hold_samples = hold;
        self.validate()?;
        Ok(self)
    }

    pub fn with_gains(
        mut self,
        input_gain: f32,
        output_gain: f32,
    ) -> Result<Self, BitcrusherError> {
        self.input_gain = input_gain;
        self.output_gain = output_gain;
        self.validate()?;
        Ok(self)
    }

    pub fn with_wet_mix(mut self, wet_mix: f32) -> Result<Self, BitcrusherError> {
        self.wet_mix = wet_mix;
        self.validate()?;
        Ok(self)
    }

    pub fn with_dither(mut self, dither_amount: f32) -> Result<Self, BitcrusherError> {
        self.dither_amount = dither_amount;
        self.validate()?;
        Ok(self)
    }

    pub fn with_soft_clip_drive(mut self, soft_clip_drive: f32) -> Result<Self, BitcrusherError> {
        self.soft_clip_drive = soft_clip_drive;
        self.validate()?;
        Ok(self)
    }

    pub fn with_mode(mut self, mode: QuantizeMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_dc_block(mut self, enabled: bool) -> Self {
        self.dc_block_enabled = enabled;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ProcessStats {
    pub frames_processed: u64,
    pub hold_updates: u64,
    pub peak_in: f32,
    pub peak_out: f32,
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    held_sample: f32,
    phase: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    rng_seed: u32,
    rng_state: u32,
}

impl ChannelState {
    fn new(seed: u32) -> Self {
        let safe_seed = if seed == 0 { DEFAULT_SEED_LEFT } else { seed };
        Self {
            held_sample: 0.0,
            phase: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            rng_seed: safe_seed,
            rng_state: safe_seed,
        }
    }

    fn reset(&mut self) {
        self.held_sample = 0.0;
        self.phase = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.rng_state = self.rng_seed;
    }

    fn next_uniform_bipolar(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = if x == 0 { self.rng_seed } else { x };
        let norm = (x >> 8) as f32 * (1.0 / 16_777_216.0);
        norm - 0.5
    }

    fn next_tpdf_dither(&mut self) -> f32 {
        self.next_uniform_bipolar() + self.next_uniform_bipolar()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BitcrusherResampler {
    config: BitcrusherConfig,
    left: ChannelState,
    right: ChannelState,
    levels: f32,
    step: f32,
    dc_coeff: f32,
    bypass: bool,
    stats: ProcessStats,
}

impl BitcrusherResampler {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let levels = pow2_f32(config.bit_depth - 1.0);
        let step = 1.0 / levels;
        let dc_coeff = compute_dc_coeff(config.sample_rate_hz);
        Ok(Self {
            config,
            left: ChannelState::new(DEFAULT_SEED_LEFT),
            right: ChannelState::new(DEFAULT_SEED_RIGHT),
            levels,
            step,
            dc_coeff,
            bypass: false,
            stats: ProcessStats::default(),
        })
    }

    pub fn config(&self) -> &BitcrusherConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        self.config = config;
        self.levels = pow2_f32(config.bit_depth - 1.0);
        self.step = 1.0 / self.levels;
        self.dc_coeff = compute_dc_coeff(config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bit_depth(&mut self, bit_depth: f32) -> Result<(), BitcrusherError> {
        let updated = self.config.with_bit_depth(bit_depth)?;
        self.set_config(updated)
    }

    pub fn set_hold_samples(&mut self, hold_samples: f32) -> Result<(), BitcrusherError> {
        let updated = self.config.with_hold_samples(hold_samples)?;
        self.set_config(updated)
    }

    pub fn set_target_sample_rate(&mut self, target_rate_hz: f32) -> Result<(), BitcrusherError> {
        let updated = self.config.with_target_sample_rate(target_rate_hz)?;
        self.set_config(updated)
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), BitcrusherError> {
        let updated = self.config.with_wet_mix(wet_mix)?;
        self.set_config(updated)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.stats = ProcessStats::default();
    }

    pub fn stats(&self) -> ProcessStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = ProcessStats::default();
    }

    pub fn quantization_step(&self) -> f32 {
        self.step
    }

    pub fn quantization_levels(&self) -> f32 {
        self.levels
    }

    pub fn effective_sample_rate_hz(&self) -> f32 {
        self.config.sample_rate_hz / self.config.hold_samples
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let in_abs = abs_f32(dry);
        if in_abs > self.stats.peak_in {
            self.stats.peak_in = in_abs;
        }
        self.stats.frames_processed = self.stats.frames_processed.saturating_add(1);
        if self.bypass {
            if in_abs > self.stats.peak_out {
                self.stats.peak_out = in_abs;
            }
            return dry;
        }
        let out = process_channel(
            dry,
            &mut self.left,
            &self.config,
            self.levels,
            self.step,
            self.dc_coeff,
            &mut self.stats,
        );
        let out_abs = abs_f32(out);
        if out_abs > self.stats.peak_out {
            self.stats.peak_out = out_abs;
        }
        out
    }

    pub fn process_frame_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left_in);
        let dry_r = sanitize_sample(right_in);
        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.stats.peak_in {
            self.stats.peak_in = in_peak;
        }
        self.stats.frames_processed = self.stats.frames_processed.saturating_add(1);
        if self.bypass {
            if in_peak > self.stats.peak_out {
                self.stats.peak_out = in_peak;
            }
            return (dry_l, dry_r);
        }
        let out_l = process_channel(
            dry_l,
            &mut self.left,
            &self.config,
            self.levels,
            self.step,
            self.dc_coeff,
            &mut self.stats,
        );
        let out_r = process_channel(
            dry_r,
            &mut self.right,
            &self.config,
            self.levels,
            self.step,
            self.dc_coeff,
            &mut self.stats,
        );
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.stats.peak_out {
            self.stats.peak_out = out_peak;
        }
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_mono_slice(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if input.len() != output.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_mono(*src);
        }
        Ok(())
    }

    pub fn process_stereo_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for frame in buffer.chunks_exact_mut(2) {
            let (l, r) = self.process_frame_stereo(frame[0], frame[1]);
            frame[0] = l;
            frame[1] = r;
        }
        Ok(())
    }

    pub fn process_stereo_planar_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        channels: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if input.len() != output.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        match channels {
            1 => self.process_mono_slice(input, output),
            2 => {
                if !input.len().is_multiple_of(2) {
                    return Err(BitcrusherError::BufferLengthMismatch);
                }
                for (src, dst) in input.chunks_exact(2).zip(output.chunks_exact_mut(2)) {
                    let (ol, or) = self.process_frame_stereo(src[0], src[1]);
                    dst[0] = ol;
                    dst[1] = or;
                }
                Ok(())
            }
            _ => Err(BitcrusherError::InvalidChannelCount),
        }
    }
}

fn process_channel(
    dry: f32,
    state: &mut ChannelState,
    config: &BitcrusherConfig,
    levels: f32,
    step: f32,
    dc_coeff: f32,
    stats: &mut ProcessStats,
) -> f32 {
    if state.phase <= 0.0 {
        let driven = dry * config.input_gain;
        let shaped = if config.soft_clip_drive > 0.0 {
            soft_clip_f32(driven, config.soft_clip_drive)
        } else {
            if abs_f32(driven) > 1.0 {
                stats.clipped_samples = stats.clipped_samples.saturating_add(1);
            }
            clamp_unit(driven)
        };
        let dithered = if config.dither_amount > 0.0 {
            clamp_unit(shaped + state.next_tpdf_dither() * config.dither_amount * step)
        } else {
            shaped
        };
        state.held_sample = quantize_sample(dithered, levels, step, config.mode);
        stats.hold_updates = stats.hold_updates.saturating_add(1);
        state.phase += config.hold_samples;
    }
    state.phase -= 1.0;

    let mut wet = state.held_sample;
    if config.dc_block_enabled {
        let blocked = wet - state.dc_prev_in + dc_coeff * state.dc_prev_out;
        state.dc_prev_in = wet;
        state.dc_prev_out = sanitize_sample(blocked);
        wet = state.dc_prev_out;
    }
    wet = sanitize_sample(wet * config.output_gain);
    let mix = config.wet_mix;
    sanitize_sample(dry * (1.0 - mix) + wet * mix)
}

fn quantize_sample(sample: f32, levels: f32, step: f32, mode: QuantizeMode) -> f32 {
    let scaled = sample * levels;
    let q = match mode {
        QuantizeMode::MidTread => round_f32(scaled) * step,
        QuantizeMode::MidRiser => (floor_f32(scaled) + 0.5) * step,
        QuantizeMode::Truncate => trunc_f32(scaled) * step,
    };
    clamp_unit(q)
}

fn compute_hold_from_target_rate(
    sample_rate_hz: f32,
    target_rate_hz: f32,
) -> Result<f32, BitcrusherError> {
    if !target_rate_hz.is_finite() || target_rate_hz <= 0.0 || target_rate_hz > sample_rate_hz {
        return Err(BitcrusherError::InvalidTargetRate);
    }
    let hold = sample_rate_hz / target_rate_hz;
    if !hold.is_finite() || hold < MIN_HOLD_SAMPLES || hold > MAX_HOLD_SAMPLES {
        return Err(BitcrusherError::InvalidHoldSamples);
    }
    Ok(hold)
}

fn compute_dc_coeff(sample_rate_hz: f32) -> f32 {
    let raw = 1.0 - (TAU_F32 * DC_BLOCK_CUTOFF_HZ / sample_rate_hz);
    raw.clamp(0.9, 0.9999)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn clamp_unit(x: f32) -> f32 {
    sanitize_sample(x).clamp(-1.0, 1.0)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn trunc_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f32(x) >= 8_388_608.0 {
        return x;
    }
    (x as i32) as f32
}

fn floor_f32(x: f32) -> f32 {
    let t = trunc_f32(x);
    if x < t { t - 1.0 } else { t }
}

fn round_f32(x: f32) -> f32 {
    if x >= 0.0 {
        trunc_f32(x + 0.5)
    } else {
        trunc_f32(x - 0.5)
    }
}

fn soft_clip_f32(x: f32, drive: f32) -> f32 {
    let u = sanitize_sample(x * drive);
    u / (1.0 + abs_f32(u))
}

fn pow2_f32(exp: f32) -> f32 {
    if !exp.is_finite() {
        return 1.0;
    }
    let clamped = exp.clamp(-126.0, 126.0);
    let k_f = floor_f32(clamped);
    let f = clamped - k_f;
    let k = k_f as i32;
    let pow_int = f32::from_bits(((k + 127) as u32) << 23);
    if f == 0.0 {
        return pow_int;
    }
    let z = f * LN2_F32;
    let z2 = z * z;
    let z3 = z2 * z;
    let z4 = z3 * z;
    let z5 = z4 * z;
    let poly = 1.0 + z + z2 * 0.5 + z3 * (1.0 / 6.0) + z4 * (1.0 / 24.0) + z5 * (1.0 / 120.0);
    pow_int * poly
}

#[cfg(test)]
mod tests;
