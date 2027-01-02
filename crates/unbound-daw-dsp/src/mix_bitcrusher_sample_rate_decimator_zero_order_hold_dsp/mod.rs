#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f32 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f32 = 256.0;
const MAX_DITHER_LSB: f32 = 2.0;
const MAX_DRIVE_GAIN: f32 = 16.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const DEFAULT_SEED: u64 = 0xD1B5_4A32_D192_ED03;
const STEREO_SEED_XOR: u64 = 0x9E37_79B9_7F4A_7C15;
const LN_2: f32 = 0.693_147_2;
const LOG10_E: f32 = 0.434_294_5;
const SNR_FLOOR_DB: f32 = -144.0;
const SNR_CEIL_DB: f32 = 144.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidTargetSampleRate,
    InvalidMix,
    InvalidDitherLevel,
    InvalidDrive,
    InvalidOutputGain,
    InvalidSmoothing,
    InvalidAntiAliasCutoff,
    InvalidBufferLength,
    InvalidQuantizerBias,
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidBitDepth => "量化位深必须在 1.0 至 24.0 之间且为有限值",
            Self::InvalidDownsampleFactor => "降采样倍率必须在 1.0 至 256.0 之间且为有限值",
            Self::InvalidTargetSampleRate => "目标降采样率必须为有限正数且不超过输入采样率",
            Self::InvalidMix => "干湿比必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDitherLevel => "抖动电平必须在 0.0 至 2.0 LSB 之间且为有限值",
            Self::InvalidDrive => "输入驱动增益必须在 0.0 至 16.0 之间且为有限值",
            Self::InvalidOutputGain => "输出增益必须在 0.0 至 4.0 之间且为有限值",
            Self::InvalidSmoothing => "重建平滑系数必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidAntiAliasCutoff => "抗混叠滤波系数必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidBufferLength => "输入输出或立体声缓冲长度不一致",
            Self::InvalidQuantizerBias => "量化偏置必须在 -1.0 至 1.0 之间且为有限值",
        };
        f.write_str(msg)
    }
}

impl Error for BitcrusherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeMode {
    #[default]
    MidTread,
    MidRise,
    Truncate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DitherMode {
    None,
    Rpdf,
    #[default]
    Tpdf,
    HighPassTpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseShapingMode {
    #[default]
    None,
    FirstOrder,
    SecondOrder,
    PsyWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DecimateMode {
    #[default]
    ZeroOrderHold,
    InterpolatedHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f32,
    pub bit_depth: f32,
    pub downsample_factor: f32,
    pub quantize_mode: QuantizeMode,
    pub dither_mode: DitherMode,
    pub dither_lsb: f32,
    pub noise_shaping_mode: NoiseShapingMode,
    pub decimate_mode: DecimateMode,
    pub anti_alias_alpha: f32,
    pub post_smooth_alpha: f32,
    pub drive_gain: f32,
    pub output_gain: f32,
    pub wet_mix: f32,
    pub quantizer_bias: f32,
    pub seed: u64,
}

impl BitcrusherConfig {
    pub fn new(sample_rate_hz: f32) -> Result<Self, BitcrusherError> {
        let cfg = Self {
            sample_rate_hz,
            bit_depth: 12.0,
            downsample_factor: 1.0,
            quantize_mode: QuantizeMode::MidTread,
            dither_mode: DitherMode::Tpdf,
            dither_lsb: 1.0,
            noise_shaping_mode: NoiseShapingMode::None,
            decimate_mode: DecimateMode::ZeroOrderHold,
            anti_alias_alpha: 1.0,
            post_smooth_alpha: 1.0,
            drive_gain: 1.0,
            output_gain: 1.0,
            wet_mix: 1.0,
            quantizer_bias: 0.0,
            seed: DEFAULT_SEED,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BitcrusherError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.downsample_factor.is_finite()
            || self.downsample_factor < MIN_DOWNSAMPLE_FACTOR
            || self.downsample_factor > MAX_DOWNSAMPLE_FACTOR
        {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        if !self.dither_lsb.is_finite() || self.dither_lsb < 0.0 || self.dither_lsb > MAX_DITHER_LSB
        {
            return Err(BitcrusherError::InvalidDitherLevel);
        }
        if !self.drive_gain.is_finite() || self.drive_gain < 0.0 || self.drive_gain > MAX_DRIVE_GAIN
        {
            return Err(BitcrusherError::InvalidDrive);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(BitcrusherError::InvalidOutputGain);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.anti_alias_alpha.is_finite()
            || self.anti_alias_alpha <= 0.0
            || self.anti_alias_alpha > 1.0
        {
            return Err(BitcrusherError::InvalidAntiAliasCutoff);
        }
        if !self.post_smooth_alpha.is_finite()
            || self.post_smooth_alpha <= 0.0
            || self.post_smooth_alpha > 1.0
        {
            return Err(BitcrusherError::InvalidSmoothing);
        }
        if !self.quantizer_bias.is_finite()
            || self.quantizer_bias < -1.0
            || self.quantizer_bias > 1.0
        {
            return Err(BitcrusherError::InvalidQuantizerBias);
        }
        Ok(())
    }

    pub fn quantization_step(&self) -> f32 {
        let half_levels = pow2_f32((self.bit_depth - 1.0).max(0.0));
        1.0 / half_levels.max(1.0)
    }

    pub fn effective_target_rate_hz(&self) -> f32 {
        self.sample_rate_hz / self.downsample_factor.max(1.0)
    }

    pub fn with_bit_depth(mut self, bit_depth: f32) -> Result<Self, BitcrusherError> {
        self.bit_depth = bit_depth;
        self.validate()?;
        Ok(self)
    }

    pub fn with_downsample_factor(mut self, factor: f32) -> Result<Self, BitcrusherError> {
        self.downsample_factor = factor;
        self.validate()?;
        Ok(self)
    }

    pub fn with_target_rate_hz(mut self, target_rate_hz: f32) -> Result<Self, BitcrusherError> {
        if !target_rate_hz.is_finite()
            || target_rate_hz <= 0.0
            || target_rate_hz > self.sample_rate_hz
        {
            return Err(BitcrusherError::InvalidTargetSampleRate);
        }
        let factor = self.sample_rate_hz / target_rate_hz;
        if !factor.is_finite() || factor > MAX_DOWNSAMPLE_FACTOR {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        self.downsample_factor = factor.max(MIN_DOWNSAMPLE_FACTOR);
        Ok(self)
    }

    pub fn with_quantize_mode(mut self, mode: QuantizeMode) -> Self {
        self.quantize_mode = mode;
        self
    }

    pub fn with_dither(mut self, mode: DitherMode, lsb: f32) -> Result<Self, BitcrusherError> {
        self.dither_mode = mode;
        self.dither_lsb = lsb;
        self.validate()?;
        Ok(self)
    }

    pub fn with_noise_shaping(mut self, mode: NoiseShapingMode) -> Self {
        self.noise_shaping_mode = mode;
        self
    }

    pub fn with_decimate_mode(mut self, mode: DecimateMode) -> Self {
        self.decimate_mode = mode;
        self
    }

    pub fn with_anti_alias_alpha(mut self, alpha: f32) -> Result<Self, BitcrusherError> {
        self.anti_alias_alpha = alpha;
        self.validate()?;
        Ok(self)
    }

    pub fn with_post_smooth_alpha(mut self, alpha: f32) -> Result<Self, BitcrusherError> {
        self.post_smooth_alpha = alpha;
        self.validate()?;
        Ok(self)
    }

    pub fn with_drive_gain(mut self, drive: f32) -> Result<Self, BitcrusherError> {
        self.drive_gain = drive;
        self.validate()?;
        Ok(self)
    }

    pub fn with_output_gain(mut self, gain: f32) -> Result<Self, BitcrusherError> {
        self.output_gain = gain;
        self.validate()?;
        Ok(self)
    }

    pub fn with_wet_mix(mut self, wet_mix: f32) -> Result<Self, BitcrusherError> {
        self.wet_mix = wet_mix;
        self.validate()?;
        Ok(self)
    }

    pub fn with_quantizer_bias(mut self, bias: f32) -> Result<Self, BitcrusherError> {
        self.quantizer_bias = bias;
        self.validate()?;
        Ok(self)
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherMetrics {
    pub processed_samples: u64,
    pub hold_updates: u64,
    pub peak_in: f32,
    pub peak_out: f32,
    pub quantization_step: f32,
    pub effective_target_rate_hz: f32,
    pub snr_db: f32,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    rng_state: u64,
    prev_dither_u: f32,
    err_z1: f32,
    err_z2: f32,
    hold_initialized: bool,
    hold_phase: f32,
    held_sample: f32,
    prev_held_sample: f32,
    pre_lp_state: f32,
    post_lp_state: f32,
    peak_in: f32,
    peak_out: f32,
    sum_sq_in: f64,
    sum_sq_err: f64,
    processed_samples: u64,
    hold_updates: u64,
}

impl ChannelState {
    fn new(seed: u64) -> Self {
        let initial_seed = if seed == 0 { DEFAULT_SEED } else { seed };
        Self {
            rng_state: initial_seed,
            prev_dither_u: 0.0,
            err_z1: 0.0,
            err_z2: 0.0,
            hold_initialized: false,
            hold_phase: 0.0,
            held_sample: 0.0,
            prev_held_sample: 0.0,
            pre_lp_state: 0.0,
            post_lp_state: 0.0,
            peak_in: 0.0,
            peak_out: 0.0,
            sum_sq_in: 0.0,
            sum_sq_err: 0.0,
            processed_samples: 0,
            hold_updates: 0,
        }
    }

    fn reset(&mut self, seed: u64) {
        *self = Self::new(seed);
    }

    fn next_u64(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_signed(&mut self) -> f32 {
        let top24 = (self.next_u64() >> 40) as u32;
        (top24 as f32) * (1.0 / 16_777_216.0) - 0.5
    }

    fn sample_dither(&mut self, mode: DitherMode, dither_lsb: f32) -> f32 {
        if dither_lsb <= 0.0 {
            return 0.0;
        }
        match mode {
            DitherMode::None => 0.0,
            DitherMode::Rpdf => self.next_unit_signed() * dither_lsb,
            DitherMode::Tpdf => (self.next_unit_signed() + self.next_unit_signed()) * dither_lsb,
            DitherMode::HighPassTpdf => {
                let current = self.next_unit_signed();
                let diff = current - self.prev_dither_u;
                self.prev_dither_u = current;
                diff * dither_lsb
            }
        }
    }

    fn shaping_feedback(&self, mode: NoiseShapingMode) -> f32 {
        match mode {
            NoiseShapingMode::None => 0.0,
            NoiseShapingMode::FirstOrder => -self.err_z1,
            NoiseShapingMode::SecondOrder => -2.0 * self.err_z1 + self.err_z2,
            NoiseShapingMode::PsyWeighted => -1.5 * self.err_z1 + 0.6 * self.err_z2,
        }
    }

    fn process_sample(&mut self, input: f32, cfg: &BitcrusherConfig, step: f32) -> f32 {
        let dry = sanitize_sample(input);
        let dry_abs = dry.abs();
        if dry_abs > self.peak_in {
            self.peak_in = dry_abs;
        }

        let driven = soft_clamp(dry * cfg.drive_gain + cfg.quantizer_bias);
        self.pre_lp_state += cfg.anti_alias_alpha * (driven - self.pre_lp_state);
        let pre_filtered = if cfg.anti_alias_alpha >= 1.0 {
            driven
        } else {
            self.pre_lp_state
        };

        let factor = cfg.downsample_factor.max(1.0);
        let held = if factor <= 1.0 + 1.0e-6 {
            self.hold_initialized = true;
            self.hold_phase = 0.0;
            self.prev_held_sample = self.held_sample;
            self.held_sample = pre_filtered;
            self.hold_updates = self.hold_updates.saturating_add(1);
            pre_filtered
        } else if !self.hold_initialized {
            self.hold_initialized = true;
            self.hold_phase = 0.0;
            self.prev_held_sample = pre_filtered;
            self.held_sample = pre_filtered;
            self.hold_updates = self.hold_updates.saturating_add(1);
            pre_filtered
        } else {
            self.hold_phase += 1.0;
            if self.hold_phase >= factor {
                self.hold_phase -= factor;
                if self.hold_phase >= factor {
                    self.hold_phase = 0.0;
                }
                self.prev_held_sample = self.held_sample;
                self.held_sample = pre_filtered;
                self.hold_updates = self.hold_updates.saturating_add(1);
            }
            match cfg.decimate_mode {
                DecimateMode::ZeroOrderHold => self.held_sample,
                DecimateMode::InterpolatedHold => {
                    let frac = (self.hold_phase / factor).clamp(0.0, 1.0);
                    let blend = (frac * 4.0).min(1.0);
                    self.prev_held_sample + (self.held_sample - self.prev_held_sample) * blend
                }
            }
        };

        let feedback = self
            .shaping_feedback(cfg.noise_shaping_mode)
            .clamp(-1.0, 1.0);
        let shaped_input = held + feedback;
        let dither = self.sample_dither(cfg.dither_mode, cfg.dither_lsb) * step;
        let quantized = quantize_scalar(shaped_input + dither, step, cfg.quantize_mode);

        let err = (quantized - shaped_input).clamp(-step * 4.0, step * 4.0);
        self.err_z2 = self.err_z1;
        self.err_z1 = err;

        self.post_lp_state += cfg.post_smooth_alpha * (quantized - self.post_lp_state);
        let wet_core = if cfg.post_smooth_alpha >= 1.0 {
            quantized
        } else {
            self.post_lp_state
        };

        let wet = soft_clamp(wet_core * cfg.output_gain);
        let out = sanitize_sample(dry + (wet - dry) * cfg.wet_mix);

        let out_abs = out.abs();
        if out_abs > self.peak_out {
            self.peak_out = out_abs;
        }
        let diff = (out - dry) as f64;
        let dry_f64 = dry as f64;
        self.sum_sq_in += dry_f64 * dry_f64;
        self.sum_sq_err += diff * diff;
        self.processed_samples = self.processed_samples.saturating_add(1);
        out
    }

    fn metrics(&self, cfg: &BitcrusherConfig, step: f32) -> BitcrusherMetrics {
        let snr_db = if self.sum_sq_in <= 1.0e-18 {
            0.0
        } else if self.sum_sq_err <= 1.0e-18 {
            SNR_CEIL_DB
        } else {
            let ratio = (self.sum_sq_in / self.sum_sq_err) as f32;
            (10.0 * log10_f32(ratio)).clamp(SNR_FLOOR_DB, SNR_CEIL_DB)
        };
        BitcrusherMetrics {
            processed_samples: self.processed_samples,
            hold_updates: self.hold_updates,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            quantization_step: step,
            effective_target_rate_hz: cfg.effective_target_rate_hz(),
            snr_db,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BitcrusherDecimator {
    config: BitcrusherConfig,
    step: f32,
    state: ChannelState,
}

impl BitcrusherDecimator {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let step = config.quantization_step();
        let state = ChannelState::new(config.seed);
        Ok(Self {
            config,
            step,
            state,
        })
    }

    pub fn config(&self) -> &BitcrusherConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        self.step = config.quantization_step();
        self.config = config;
        Ok(())
    }

    pub fn set_bit_depth(&mut self, bit_depth: f32) -> Result<(), BitcrusherError> {
        let next = self.config.with_bit_depth(bit_depth)?;
        self.config = next;
        self.step = next.quantization_step();
        Ok(())
    }

    pub fn set_downsample_factor(&mut self, factor: f32) -> Result<(), BitcrusherError> {
        self.config = self.config.with_downsample_factor(factor)?;
        Ok(())
    }

    pub fn set_target_rate_hz(&mut self, target_rate_hz: f32) -> Result<(), BitcrusherError> {
        self.config = self.config.with_target_rate_hz(target_rate_hz)?;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), BitcrusherError> {
        self.config = self.config.with_wet_mix(wet_mix)?;
        Ok(())
    }

    pub fn set_dither(&mut self, mode: DitherMode, lsb: f32) -> Result<(), BitcrusherError> {
        self.config = self.config.with_dither(mode, lsb)?;
        Ok(())
    }

    pub fn set_noise_shaping(&mut self, mode: NoiseShapingMode) {
        self.config.noise_shaping_mode = mode;
    }

    pub fn reset(&mut self) {
        self.state.reset(self.config.seed);
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.state.process_sample(input, &self.config, self.step)
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.state.process_sample(*sample, &self.config, self.step);
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if input.len() != output.len() {
            return Err(BitcrusherError::InvalidBufferLength);
        }
        for (dst, src) in output.iter_mut().zip(input.iter()) {
            *dst = self.state.process_sample(*src, &self.config, self.step);
        }
        Ok(())
    }

    pub fn metrics(&self) -> BitcrusherMetrics {
        self.state.metrics(&self.config, self.step)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoBitcrusherDecimator {
    config: BitcrusherConfig,
    step: f32,
    left: ChannelState,
    right: ChannelState,
}

impl StereoBitcrusherDecimator {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let step = config.quantization_step();
        let left = ChannelState::new(config.seed);
        let right = ChannelState::new(config.seed ^ STEREO_SEED_XOR);
        Ok(Self {
            config,
            step,
            left,
            right,
        })
    }

    pub fn config(&self) -> &BitcrusherConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        self.step = config.quantization_step();
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset(self.config.seed);
        self.right.reset(self.config.seed ^ STEREO_SEED_XOR);
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = self.left.process_sample(left, &self.config, self.step);
        let out_r = self.right.process_sample(right, &self.config, self.step);
        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.left.process_sample(*l, &self.config, self.step);
            *r = self.right.process_sample(*r, &self.config, self.step);
        }
        Ok(())
    }

    pub fn metrics_left(&self) -> BitcrusherMetrics {
        self.left.metrics(&self.config, self.step)
    }

    pub fn metrics_right(&self) -> BitcrusherMetrics {
        self.right.metrics(&self.config, self.step)
    }
}

pub fn preset_lofi_12bit(sample_rate_hz: f32) -> Result<BitcrusherConfig, BitcrusherError> {
    BitcrusherConfig::new(sample_rate_hz)?
        .with_bit_depth(12.0)?
        .with_downsample_factor(2.0)?
        .with_dither(DitherMode::Tpdf, 1.0)?
        .with_noise_shaping(NoiseShapingMode::FirstOrder)
        .with_anti_alias_alpha(0.65)?
        .with_post_smooth_alpha(0.85)
}

pub fn preset_retro_8bit(sample_rate_hz: f32) -> Result<BitcrusherConfig, BitcrusherError> {
    BitcrusherConfig::new(sample_rate_hz)?
        .with_bit_depth(8.0)?
        .with_downsample_factor(4.0)?
        .with_quantize_mode(QuantizeMode::MidTread)
        .with_dither(DitherMode::HighPassTpdf, 0.75)?
        .with_noise_shaping(NoiseShapingMode::PsyWeighted)
        .with_decimate_mode(DecimateMode::ZeroOrderHold)
        .with_anti_alias_alpha(0.5)?
        .with_post_smooth_alpha(0.9)
}

pub fn preset_crush_4bit(sample_rate_hz: f32) -> Result<BitcrusherConfig, BitcrusherError> {
    BitcrusherConfig::new(sample_rate_hz)?
        .with_bit_depth(4.0)?
        .with_downsample_factor(8.0)?
        .with_quantize_mode(QuantizeMode::Truncate)
        .with_dither(DitherMode::None, 0.0)?
        .with_noise_shaping(NoiseShapingMode::None)
        .with_decimate_mode(DecimateMode::ZeroOrderHold)
        .with_drive_gain(1.4)
}

pub fn preset_telephone_zoh(sample_rate_hz: f32) -> Result<BitcrusherConfig, BitcrusherError> {
    BitcrusherConfig::new(sample_rate_hz)?
        .with_bit_depth(10.0)?
        .with_target_rate_hz(8_000.0_f32.min(sample_rate_hz))?
        .with_quantize_mode(QuantizeMode::MidTread)
        .with_dither(DitherMode::Tpdf, 0.5)?
        .with_noise_shaping(NoiseShapingMode::SecondOrder)
        .with_decimate_mode(DecimateMode::InterpolatedHold)
        .with_anti_alias_alpha(0.35)?
        .with_post_smooth_alpha(0.55)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn soft_clamp(x: f32) -> f32 {
    sanitize_sample(x).clamp(-1.0, 1.0)
}

fn quantize_scalar(x: f32, step: f32, mode: QuantizeMode) -> f32 {
    if !x.is_finite() || step <= 0.0 {
        return 0.0;
    }
    let scaled = x / step;
    let q = match mode {
        QuantizeMode::MidTread => round_f32(scaled),
        QuantizeMode::MidRise => floor_f32(scaled) + 0.5,
        QuantizeMode::Truncate => trunc_f32(scaled),
    };
    (q * step).clamp(-1.0, 1.0)
}

fn floor_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() >= 8_388_608.0 {
        return x;
    }
    let i = x as i32;
    let f = i as f32;
    if f > x { (i - 1) as f32 } else { f }
}

fn trunc_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() >= 8_388_608.0 {
        return x;
    }
    (x as i32) as f32
}

fn round_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 0.0 {
        floor_f32(x + 0.5)
    } else {
        -floor_f32(-x + 0.5)
    }
}

fn pow2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = x.clamp(-120.0, 120.0);
    let n = floor_f32(clamped);
    let frac = clamped - n;
    let u = frac * LN_2;
    let exp_u = 1.0
        + u * (1.0
            + u * (0.5
                + u * (1.0 / 6.0
                    + u * (1.0 / 24.0
                        + u * (1.0 / 120.0 + u * (1.0 / 720.0 + u * (1.0 / 5040.0)))))));
    let exp_i = n as i32;
    let biased = (exp_i + 127).clamp(1, 254) as u32;
    let scale = f32::from_bits(biased << 23);
    scale * exp_u
}

fn log10_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -14.4;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 23) & 0xFF) as i32 - 127;
    let mantissa = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let m = (mantissa - 1.0) / (mantissa + 1.0);
    let m2 = m * m;
    let ln_mant = 2.0 * m * (1.0 + m2 * (1.0 / 3.0 + m2 * (1.0 / 5.0 + m2 * (1.0 / 7.0))));
    let ln_x = (exp_unbiased as f32) * LN_2 + ln_mant;
    ln_x * LOG10_E
}

#[cfg(test)]
mod tests;
