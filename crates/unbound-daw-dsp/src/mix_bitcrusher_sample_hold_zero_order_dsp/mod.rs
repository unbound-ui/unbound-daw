#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_BIT_DEPTH: f64 = 1.0;
const MAX_BIT_DEPTH: f64 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f64 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f64 = 256.0;
const MAX_DITHER_LEVEL: f64 = 2.0;
const MAX_JITTER_RATIO: f64 = 0.5;
const MAX_NOISE_SHAPING: f64 = 0.95;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_TRIM_DB: f64 = -36.0;
const MAX_TRIM_DB: f64 = 18.0;
const EPSILON: f64 = 1.0e-12;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DEFAULT_SEED_L: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_SEED_R: u64 = 0xD1B5_4A32_D192_ED03;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidTargetRate,
    InvalidDitherLevel,
    InvalidMix,
    InvalidDrive,
    InvalidOutputTrim,
    InvalidJitter,
    InvalidNoiseShaping,
    InvalidThreshold,
    MismatchedChannelLength,
    InvalidState,
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 1000 至 768000 赫兹之间",
            Self::InvalidBitDepth => "量化位深必须为有限数且位于 1.0 至 24.0 之间",
            Self::InvalidDownsampleFactor => "降采样因子必须为有限数且位于 1.0 至 256.0 之间",
            Self::InvalidTargetRate => "目标采样率必须为有限正数且不高于当前采样率",
            Self::InvalidDitherLevel => "抖动电平必须为有限数且位于 0.0 至 2.0 之间",
            Self::InvalidMix => "干湿比参数必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "输入驱动增益必须为有限数且位于 -24 至 36 分贝之间",
            Self::InvalidOutputTrim => "输出微调增益必须为有限数且位于 -36 至 18 分贝之间",
            Self::InvalidJitter => "时钟抖动比例必须为有限数且位于 0.0 至 0.5 之间",
            Self::InvalidNoiseShaping => "噪声整形反馈系数必须为有限数且位于 0.0 至 0.95 之间",
            Self::InvalidThreshold => "静音门限必须为有限数且位于 0.0 至 1.0 之间",
            Self::MismatchedChannelLength => "双声道音频缓冲长度不一致",
            Self::InvalidState => "处理器内部状态参数无效",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizeMode {
    MidTread,
    MidRiser,
    Truncate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DitherMode {
    None,
    Rpdf,
    Tpdf,
    ShapedTpdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldMode {
    ZeroOrder,
    FractionalZeroOrder,
    JitteredZeroOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetKind {
    LoFiTape,
    Classic12Bit,
    Arcade8Bit,
    Extreme4Bit,
    SubtleDither16,
    AliasedHold,
}

impl PresetKind {
    pub fn config_for_sample_rate(
        self,
        sample_rate_hz: f64,
    ) -> Result<BitcrusherConfig, BitcrusherError> {
        let mut cfg = BitcrusherConfig::default_for_rate(sample_rate_hz)?;
        match self {
            Self::LoFiTape => {
                cfg.bit_depth = 12.0;
                cfg.downsample_factor = 2.0;
                cfg.dither_mode = DitherMode::ShapedTpdf;
                cfg.dither_level = 0.85;
                cfg.noise_shaping = 0.35;
                cfg.drive_db = 3.0;
                cfg.output_trim_db = -1.5;
                cfg.mix = 0.75;
                cfg.hold_mode = HoldMode::ZeroOrder;
                cfg.quantize_mode = QuantizeMode::MidTread;
            }
            Self::Classic12Bit => {
                cfg.bit_depth = 12.0;
                cfg.downsample_factor = 1.84;
                cfg.dither_mode = DitherMode::Tpdf;
                cfg.dither_level = 1.0;
                cfg.noise_shaping = 0.0;
                cfg.drive_db = 1.5;
                cfg.output_trim_db = -0.5;
                cfg.mix = 1.0;
                cfg.hold_mode = HoldMode::FractionalZeroOrder;
                cfg.quantize_mode = QuantizeMode::MidTread;
            }
            Self::Arcade8Bit => {
                cfg.bit_depth = 8.0;
                cfg.downsample_factor = 4.0;
                cfg.dither_mode = DitherMode::Rpdf;
                cfg.dither_level = 0.5;
                cfg.noise_shaping = 0.0;
                cfg.drive_db = 2.0;
                cfg.output_trim_db = -1.0;
                cfg.mix = 1.0;
                cfg.hold_mode = HoldMode::ZeroOrder;
                cfg.quantize_mode = QuantizeMode::MidRiser;
            }
            Self::Extreme4Bit => {
                cfg.bit_depth = 4.0;
                cfg.downsample_factor = 8.0;
                cfg.dither_mode = DitherMode::None;
                cfg.dither_level = 0.0;
                cfg.noise_shaping = 0.0;
                cfg.drive_db = 6.0;
                cfg.output_trim_db = -3.0;
                cfg.mix = 0.8;
                cfg.hold_mode = HoldMode::JitteredZeroOrder;
                cfg.clock_jitter = 0.12;
                cfg.quantize_mode = QuantizeMode::Truncate;
            }
            Self::SubtleDither16 => {
                cfg.bit_depth = 16.0;
                cfg.downsample_factor = 1.0;
                cfg.dither_mode = DitherMode::ShapedTpdf;
                cfg.dither_level = 1.0;
                cfg.noise_shaping = 0.5;
                cfg.drive_db = 0.0;
                cfg.output_trim_db = 0.0;
                cfg.mix = 1.0;
                cfg.hold_mode = HoldMode::ZeroOrder;
                cfg.quantize_mode = QuantizeMode::MidTread;
            }
            Self::AliasedHold => {
                cfg.bit_depth = 10.0;
                cfg.downsample_factor = 6.5;
                cfg.dither_mode = DitherMode::Tpdf;
                cfg.dither_level = 0.7;
                cfg.noise_shaping = 0.15;
                cfg.clock_jitter = 0.2;
                cfg.hold_mode = HoldMode::JitteredZeroOrder;
                cfg.quantize_mode = QuantizeMode::MidTread;
                cfg.mix = 0.9;
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f64,
    pub bit_depth: f64,
    pub downsample_factor: f64,
    pub dither_level: f64,
    pub noise_shaping: f64,
    pub clock_jitter: f64,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub gate_threshold: f64,
    pub mix: f64,
    pub quantize_mode: QuantizeMode,
    pub dither_mode: DitherMode,
    pub hold_mode: HoldMode,
    pub soft_clip_input: bool,
    pub dc_center_bypass: bool,
}

impl BitcrusherConfig {
    pub fn default_for_rate(sample_rate_hz: f64) -> Result<Self, BitcrusherError> {
        let cfg = Self {
            sample_rate_hz,
            bit_depth: 12.0,
            downsample_factor: 1.0,
            dither_level: 1.0,
            noise_shaping: 0.0,
            clock_jitter: 0.0,
            drive_db: 0.0,
            output_trim_db: 0.0,
            gate_threshold: 0.0,
            mix: 1.0,
            quantize_mode: QuantizeMode::MidTread,
            dither_mode: DitherMode::Tpdf,
            hold_mode: HoldMode::ZeroOrder,
            soft_clip_input: true,
            dc_center_bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_target_rate_hz(mut self, target_rate_hz: f64) -> Result<Self, BitcrusherError> {
        if !target_rate_hz.is_finite()
            || target_rate_hz <= 0.0
            || target_rate_hz > self.sample_rate_hz
        {
            return Err(BitcrusherError::InvalidTargetRate);
        }
        let factor = self.sample_rate_hz / target_rate_hz;
        if !factor.is_finite() || factor < MIN_DOWNSAMPLE_FACTOR || factor > MAX_DOWNSAMPLE_FACTOR {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        self.downsample_factor = factor;
        Ok(self)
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
        if !self.downsample_factor.is_finite()
            || self.downsample_factor < MIN_DOWNSAMPLE_FACTOR
            || self.downsample_factor > MAX_DOWNSAMPLE_FACTOR
        {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        if !self.dither_level.is_finite()
            || self.dither_level < 0.0
            || self.dither_level > MAX_DITHER_LEVEL
        {
            return Err(BitcrusherError::InvalidDitherLevel);
        }
        if !self.noise_shaping.is_finite()
            || self.noise_shaping < 0.0
            || self.noise_shaping > MAX_NOISE_SHAPING
        {
            return Err(BitcrusherError::InvalidNoiseShaping);
        }
        if !self.clock_jitter.is_finite()
            || self.clock_jitter < 0.0
            || self.clock_jitter > MAX_JITTER_RATIO
        {
            return Err(BitcrusherError::InvalidJitter);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(BitcrusherError::InvalidDrive);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(BitcrusherError::InvalidOutputTrim);
        }
        if !self.gate_threshold.is_finite()
            || self.gate_threshold < 0.0
            || self.gate_threshold > 1.0
        {
            return Err(BitcrusherError::InvalidThreshold);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        Ok(())
    }

    pub fn effective_levels(&self) -> f64 {
        pow2_f64(self.bit_depth)
    }

    pub fn step_size(&self) -> f64 {
        2.0 / self.effective_levels()
    }

    pub fn effective_sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz / self.downsample_factor
    }

    pub fn nyquist_fold_hz(&self) -> f64 {
        0.5 * self.effective_sample_rate_hz()
    }

    pub fn theoretical_sqnr_db(&self) -> f64 {
        6.020_599_913 * self.bit_depth + 1.760_912_591
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitcrusherMetrics {
    pub effective_levels: f64,
    pub step_size: f64,
    pub theoretical_sqnr_db: f64,
    pub effective_sample_rate_hz: f64,
    pub nyquist_fold_hz: f64,
    pub processed_frames: u64,
    pub hold_updates: u64,
    pub clipped_samples: u64,
    pub peak_in: f64,
    pub peak_out: f64,
    pub peak_quant_error: f64,
    signal_sum_sq: f64,
    error_sum_sq: f64,
    sample_count: u64,
}

impl BitcrusherMetrics {
    fn from_config(cfg: &BitcrusherConfig) -> Self {
        Self {
            effective_levels: cfg.effective_levels(),
            step_size: cfg.step_size(),
            theoretical_sqnr_db: cfg.theoretical_sqnr_db(),
            effective_sample_rate_hz: cfg.effective_sample_rate_hz(),
            nyquist_fold_hz: cfg.nyquist_fold_hz(),
            processed_frames: 0,
            hold_updates: 0,
            clipped_samples: 0,
            peak_in: 0.0,
            peak_out: 0.0,
            peak_quant_error: 0.0,
            signal_sum_sq: 0.0,
            error_sum_sq: 0.0,
            sample_count: 0,
        }
    }

    pub fn rms_quant_error(&self) -> f64 {
        if self.sample_count == 0 {
            return 0.0;
        }
        sqrt_f64(self.error_sum_sq / (self.sample_count as f64))
    }

    pub fn measured_snr_db(&self) -> f64 {
        if self.sample_count == 0 || self.error_sum_sq <= EPSILON {
            return 144.0;
        }
        if self.signal_sum_sq <= EPSILON {
            return -144.0;
        }
        10.0 * log10_f64(self.signal_sum_sq / self.error_sum_sq)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    held_sample: f64,
    phase_accum: f64,
    next_threshold: f64,
    error_prev: f64,
    rng_state: u64,
    initialized: bool,
}

impl ChannelState {
    fn new(seed: u64) -> Self {
        let safe_seed = if seed == 0 { DEFAULT_SEED_L } else { seed };
        Self {
            held_sample: 0.0,
            phase_accum: 0.0,
            next_threshold: 1.0,
            error_prev: 0.0,
            rng_state: safe_seed,
            initialized: false,
        }
    }

    fn reset(&mut self) {
        self.held_sample = 0.0;
        self.phase_accum = 0.0;
        self.next_threshold = 1.0;
        self.error_prev = 0.0;
        self.initialized = false;
    }

    fn next_uniform_bipolar(&mut self) -> f64 {
        let bits = xorshift64_step(&mut self.rng_state);
        let unit = ((bits >> 11) as f64) * (1.0 / 9_007_199_254_740_992.0);
        unit * 2.0 - 1.0
    }

    fn next_dither(&mut self, mode: DitherMode, level: f64, step: f64) -> f64 {
        let amp = level * step;
        match mode {
            DitherMode::None => 0.0,
            DitherMode::Rpdf => self.next_uniform_bipolar() * (0.5 * amp),
            DitherMode::Tpdf | DitherMode::ShapedTpdf => {
                let u1 = self.next_uniform_bipolar();
                let u2 = self.next_uniform_bipolar();
                (u1 + u2) * (0.5 * amp)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DerivedParams {
    step: f64,
    inv_step: f64,
    drive_lin: f64,
    trim_lin: f64,
    integer_hold: u64,
}

impl DerivedParams {
    fn from_config(cfg: &BitcrusherConfig) -> Self {
        let levels = cfg.effective_levels();
        let step = 2.0 / levels;
        let inv_step = levels * 0.5;
        let int_f = floor_f64(cfg.downsample_factor + 0.5);
        let integer_hold = if int_f < 1.0 { 1 } else { int_f as u64 };
        Self {
            step,
            inv_step,
            drive_lin: db_to_linear(cfg.drive_db),
            trim_lin: db_to_linear(cfg.output_trim_db),
            integer_hold,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BitcrusherProcessor {
    config: BitcrusherConfig,
    derived: DerivedParams,
    left: ChannelState,
    right: ChannelState,
    metrics: BitcrusherMetrics,
}

impl BitcrusherProcessor {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let derived = DerivedParams::from_config(&config);
        let metrics = BitcrusherMetrics::from_config(&config);
        Ok(Self {
            config,
            derived,
            left: ChannelState::new(DEFAULT_SEED_L),
            right: ChannelState::new(DEFAULT_SEED_R),
            metrics,
        })
    }

    pub fn config(&self) -> BitcrusherConfig {
        self.config
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        self.config = config;
        self.derived = DerivedParams::from_config(&config);
        self.metrics.effective_levels = config.effective_levels();
        self.metrics.step_size = config.step_size();
        self.metrics.theoretical_sqnr_db = config.theoretical_sqnr_db();
        self.metrics.effective_sample_rate_hz = config.effective_sample_rate_hz();
        self.metrics.nyquist_fold_hz = config.nyquist_fold_hz();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn reseed(&mut self, seed: u64) {
        let s_l = if seed == 0 { DEFAULT_SEED_L } else { seed };
        let s_r = s_l ^ DEFAULT_SEED_R;
        self.left.rng_state = if s_l == 0 { DEFAULT_SEED_L } else { s_l };
        self.right.rng_state = if s_r == 0 { DEFAULT_SEED_R } else { s_r };
    }

    pub fn metrics(&self) -> BitcrusherMetrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = BitcrusherMetrics::from_config(&self.config);
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let out = self.process_channel(input, true);
        self.metrics.processed_frames = self.metrics.processed_frames.saturating_add(1);
        out
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let out_l = self.process_channel(left, true);
        let out_r = self.process_channel(right, false);
        self.metrics.processed_frames = self.metrics.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::MismatchedChannelLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn process_channel(&mut self, raw_input: f64, is_left: bool) -> f64 {
        let dry = if raw_input.is_finite() {
            raw_input
        } else {
            0.0
        };
        let dry_abs = abs_f64(dry);
        if dry_abs > self.metrics.peak_in {
            self.metrics.peak_in = dry_abs;
        }

        if self.config.dc_center_bypass && dry_abs <= EPSILON {
            self.metrics.sample_count = self.metrics.sample_count.saturating_add(1);
            return 0.0;
        }

        let driven = dry * self.derived.drive_lin;
        let shaped_in = if self.config.soft_clip_input {
            soft_clip_tanh(driven)
        } else if abs_f64(driven) > 1.0 {
            self.metrics.clipped_samples = self.metrics.clipped_samples.saturating_add(1);
            clamp_f64(driven, -1.0, 1.0)
        } else {
            driven
        };

        let mut held_updated = false;
        let quant_input = {
            let state = if is_left {
                &mut self.left
            } else {
                &mut self.right
            };

            if !state.initialized {
                state.held_sample = shaped_in;
                state.phase_accum = 0.0;
                state.next_threshold = self.config.downsample_factor;
                state.initialized = true;
                held_updated = true;
            } else {
                match self.config.hold_mode {
                    HoldMode::ZeroOrder => {
                        state.phase_accum += 1.0;
                        let period = self.derived.integer_hold as f64;
                        if state.phase_accum >= period {
                            state.phase_accum -= period;
                            state.held_sample = shaped_in;
                            held_updated = true;
                        }
                    }
                    HoldMode::FractionalZeroOrder => {
                        state.phase_accum += 1.0;
                        if state.phase_accum >= self.config.downsample_factor {
                            state.phase_accum -= self.config.downsample_factor;
                            if state.phase_accum >= self.config.downsample_factor {
                                state.phase_accum = 0.0;
                            }
                            state.held_sample = shaped_in;
                            held_updated = true;
                        }
                    }
                    HoldMode::JitteredZeroOrder => {
                        state.phase_accum += 1.0;
                        if state.phase_accum >= state.next_threshold {
                            state.phase_accum -= state.next_threshold;
                            if state.phase_accum < 0.0 {
                                state.phase_accum = 0.0;
                            }
                            let jitter_val = state.next_uniform_bipolar()
                                * self.config.clock_jitter
                                * self.config.downsample_factor;
                            let next = self.config.downsample_factor + jitter_val;
                            state.next_threshold = if next < 1.0 { 1.0 } else { next };
                            state.held_sample = shaped_in;
                            held_updated = true;
                        }
                    }
                }
            }
            state.held_sample
        };

        if held_updated {
            self.metrics.hold_updates = self.metrics.hold_updates.saturating_add(1);
        }

        let quantized = if abs_f64(quant_input) < self.config.gate_threshold {
            let state = if is_left {
                &mut self.left
            } else {
                &mut self.right
            };
            state.error_prev = 0.0;
            0.0
        } else {
            let state = if is_left {
                &mut self.left
            } else {
                &mut self.right
            };
            let dither = state.next_dither(
                self.config.dither_mode,
                self.config.dither_level,
                self.derived.step,
            );
            let feedback = if self.config.dither_mode == DitherMode::ShapedTpdf {
                self.config.noise_shaping * state.error_prev
            } else {
                0.0
            };
            let pre_q = clamp_f64(quant_input + dither - feedback, -1.0, 1.0);
            let q = quantize_scalar(
                pre_q,
                self.derived.step,
                self.derived.inv_step,
                self.config.quantize_mode,
            );
            let err = q - quant_input;
            state.error_prev = clamp_f64(err, -self.derived.step, self.derived.step);
            q
        };

        let err_abs = abs_f64(quantized - quant_input);
        if err_abs > self.metrics.peak_quant_error {
            self.metrics.peak_quant_error = err_abs;
        }
        self.metrics.error_sum_sq += err_abs * err_abs;
        self.metrics.signal_sum_sq += quant_input * quant_input;
        self.metrics.sample_count = self.metrics.sample_count.saturating_add(1);

        let wet = quantized * self.derived.trim_lin;
        let mixed = dry + (wet - dry) * self.config.mix;
        let out = clamp_f64(mixed, -1.0, 1.0);
        let out_abs = abs_f64(out);
        if out_abs > self.metrics.peak_out {
            self.metrics.peak_out = out_abs;
        }
        if abs_f64(mixed) > 1.0 {
            self.metrics.clipped_samples = self.metrics.clipped_samples.saturating_add(1);
        }
        out
    }
}

pub fn theoretical_sqnr_for_bits(bit_depth: f64) -> Result<f64, BitcrusherError> {
    if !bit_depth.is_finite() || bit_depth < MIN_BIT_DEPTH || bit_depth > MAX_BIT_DEPTH {
        return Err(BitcrusherError::InvalidBitDepth);
    }
    Ok(6.020_599_913 * bit_depth + 1.760_912_591)
}

pub fn quantize_sample_static(
    sample: f64,
    bit_depth: f64,
    mode: QuantizeMode,
) -> Result<f64, BitcrusherError> {
    if !bit_depth.is_finite() || bit_depth < MIN_BIT_DEPTH || bit_depth > MAX_BIT_DEPTH {
        return Err(BitcrusherError::InvalidBitDepth);
    }
    let clean = if sample.is_finite() {
        clamp_f64(sample, -1.0, 1.0)
    } else {
        0.0
    };
    let levels = pow2_f64(bit_depth);
    let step = 2.0 / levels;
    let inv_step = levels * 0.5;
    Ok(quantize_scalar(clean, step, inv_step, mode))
}

fn quantize_scalar(value: f64, step: f64, inv_step: f64, mode: QuantizeMode) -> f64 {
    let scaled = value * inv_step;
    let q = match mode {
        QuantizeMode::MidTread => round_nearest(scaled) * step,
        QuantizeMode::MidRiser => (floor_f64(scaled) + 0.5) * step,
        QuantizeMode::Truncate => {
            let truncated = if scaled >= 0.0 {
                floor_f64(scaled)
            } else {
                -floor_f64(-scaled)
            };
            truncated * step
        }
    };
    clamp_f64(q, -1.0, 1.0)
}

fn xorshift64_step(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = DEFAULT_SEED_L;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF)
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64;
    let tf = trunc as f64;
    if x < tf { tf - 1.0 } else { tf }
}

fn round_nearest(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * next {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -100.0;
    }
    let mut m = x;
    let mut exp2 = 0i32;
    while m >= 2.0 {
        m *= 0.5;
        exp2 += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        exp2 -= 1;
    }
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let mut term = z;
    let mut sum = z;
    let mut k = 3.0;
    let mut idx = 0;
    while idx < 18 {
        term *= z2;
        sum += term / k;
        k += 2.0;
        idx += 1;
    }
    2.0 * sum + (exp2 as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k = round_nearest(clamped / LN_2);
    let r = clamped - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let ki = k as i32;
    let scale = if ki >= 0 {
        let mut p = 1.0;
        let mut j = 0;
        while j < ki {
            p *= 2.0;
            j += 1;
        }
        p
    } else {
        let mut p = 1.0;
        let mut j = 0;
        let count = -ki;
        while j < count {
            p *= 0.5;
            j += 1;
        }
        p
    };
    sum * scale
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 * 0.05))
}

fn soft_clip_tanh(x: f64) -> f64 {
    if x > 5.0 {
        return 1.0;
    }
    if x < -5.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
