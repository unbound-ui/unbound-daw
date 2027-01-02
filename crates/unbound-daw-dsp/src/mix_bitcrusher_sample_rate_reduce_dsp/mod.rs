#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt::{self, Display, Formatter};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_BIT_DEPTH: f64 = 1.0;
const MAX_BIT_DEPTH: f64 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f64 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f64 = 128.0;
const MAX_CLOCK_JITTER: f64 = 0.5;
const MIN_DUTY_CYCLE: f64 = 0.05;
const MAX_DUTY_CYCLE: f64 = 1.0;
const MIN_INPUT_DRIVE: f64 = 0.1;
const MAX_INPUT_DRIVE: f64 = 16.0;
const MAX_DC_BIAS: f64 = 0.5;
const MIN_POST_LPF_HZ: f64 = 200.0;
const MAX_OUTPUT_TRIM: f64 = 4.0;
const DC_BLOCK_CUTOFF_HZ: f64 = 10.0;
const TAU: f64 = 6.283_185_307_179_586;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LOG2_E: f64 = 1.442_695_040_888_963_4;
const SQNR_DB_PER_BIT: f64 = 6.020_599_913_279_624;
const SQNR_BASE_DB: f64 = 1.760_912_590_556_812_4;
const DEFAULT_DITHER_SEED: u64 = 0x51A7_C3E9_2B4D_8F01;
const RIGHT_CHANNEL_SEED_XOR: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeTopology {
    MidTread,
    MidRiser,
    AsymmetricWarm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherMode {
    None,
    Rectangular,
    Triangular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldOrderMode {
    ZeroOrderHold,
    DutyCycleGate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    Linked,
    DualIndependent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidClockJitter,
    InvalidDutyCycle,
    InvalidInputDrive,
    InvalidDcBias,
    InvalidPostLpfCutoff,
    InvalidWetMix,
    InvalidOutputTrim,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl BitcrusherError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 赫兹之间的有限数值",
            Self::InvalidBitDepth => "量化位深无效，必须为 1.0 至 24.0 比特之间的有限数值",
            Self::InvalidDownsampleFactor => "降采样倍率无效，必须为 1.0 至 128.0 之间的有限数值",
            Self::InvalidClockJitter => "时钟抖动幅度无效，必须为 0.0 至 0.5 之间的有限数值",
            Self::InvalidDutyCycle => "保持占空比无效，必须为 0.05 至 1.0 之间的有限数值",
            Self::InvalidInputDrive => "输入激励增益无效，必须为 0.1 至 16.0 之间的有限数值",
            Self::InvalidDcBias => "直流偏置无效，必须为 -0.5 至 0.5 之间的有限数值",
            Self::InvalidPostLpfCutoff => {
                "后置低通截止频率无效，必须为 0.0（旁路）或 200 赫兹至奈奎斯特安全上限之间"
            }
            Self::InvalidWetMix => "干湿混合比无效，必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidOutputTrim => "输出微调增益无效，必须为 0.0 至 4.0 之间的有限数值",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::NonFiniteSample => "音频输入缓冲区包含非有限浮点样本（NaN 或无穷大）",
        }
    }
}

impl Display for BitcrusherError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BitcrusherError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f64,
    pub bit_depth: f64,
    pub downsample_factor: f64,
    pub clock_jitter: f64,
    pub duty_cycle: f64,
    pub input_drive_gain: f64,
    pub dc_bias: f64,
    pub dc_block_enabled: bool,
    pub post_lpf_cutoff_hz: f64,
    pub wet_mix: f64,
    pub output_trim_gain: f64,
    pub topology: QuantizeTopology,
    pub dither_mode: DitherMode,
    pub hold_mode: HoldOrderMode,
    pub channel_link: ChannelLinkMode,
    pub dither_seed: u64,
}

impl Default for BitcrusherConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bit_depth: 8.0,
            downsample_factor: 4.0,
            clock_jitter: 0.0,
            duty_cycle: 1.0,
            input_drive_gain: 1.0,
            dc_bias: 0.0,
            dc_block_enabled: true,
            post_lpf_cutoff_hz: 0.0,
            wet_mix: 1.0,
            output_trim_gain: 1.0,
            topology: QuantizeTopology::MidTread,
            dither_mode: DitherMode::Triangular,
            hold_mode: HoldOrderMode::ZeroOrderHold,
            channel_link: ChannelLinkMode::Linked,
            dither_seed: DEFAULT_DITHER_SEED,
        }
    }
}

impl BitcrusherConfig {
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
        if !self.clock_jitter.is_finite()
            || self.clock_jitter < 0.0
            || self.clock_jitter > MAX_CLOCK_JITTER
        {
            return Err(BitcrusherError::InvalidClockJitter);
        }
        if !self.duty_cycle.is_finite()
            || self.duty_cycle < MIN_DUTY_CYCLE
            || self.duty_cycle > MAX_DUTY_CYCLE
        {
            return Err(BitcrusherError::InvalidDutyCycle);
        }
        if !self.input_drive_gain.is_finite()
            || self.input_drive_gain < MIN_INPUT_DRIVE
            || self.input_drive_gain > MAX_INPUT_DRIVE
        {
            return Err(BitcrusherError::InvalidInputDrive);
        }
        if !self.dc_bias.is_finite() || abs_f64(self.dc_bias) > MAX_DC_BIAS {
            return Err(BitcrusherError::InvalidDcBias);
        }
        let max_lpf = self.sample_rate_hz * 0.49;
        if !self.post_lpf_cutoff_hz.is_finite()
            || (self.post_lpf_cutoff_hz != 0.0
                && (self.post_lpf_cutoff_hz < MIN_POST_LPF_HZ || self.post_lpf_cutoff_hz > max_lpf))
        {
            return Err(BitcrusherError::InvalidPostLpfCutoff);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(BitcrusherError::InvalidWetMix);
        }
        if !self.output_trim_gain.is_finite()
            || self.output_trim_gain < 0.0
            || self.output_trim_gain > MAX_OUTPUT_TRIM
        {
            return Err(BitcrusherError::InvalidOutputTrim);
        }
        Ok(())
    }

    pub fn quantization_metrics(&self) -> Result<QuantizationMetrics, BitcrusherError> {
        self.validate()?;
        Ok(compute_quantization_metrics(self))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizationMetrics {
    pub levels: f64,
    pub step_size: f64,
    pub theoretical_sqnr_db: f64,
    pub effective_sample_rate_hz: f64,
    pub effective_nyquist_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherTelemetry {
    pub samples_processed: u64,
    pub hold_updates: u64,
    pub clip_events: u64,
    pub quantization_error_sq_sum: f64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
}

impl Default for BitcrusherTelemetry {
    fn default() -> Self {
        Self {
            samples_processed: 0,
            hold_updates: 0,
            clip_events: 0,
            quantization_error_sq_sum: 0.0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
        }
    }
}

impl BitcrusherTelemetry {
    pub fn quantization_error_rms(&self) -> f64 {
        if self.hold_updates == 0 {
            return 0.0;
        }
        sqrt_f64(self.quantization_error_sq_sum / (self.hold_updates as f64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct XorShift64Star {
    state: u64,
}

impl XorShift64Star {
    fn new(seed: u64) -> Self {
        let safe_seed = if seed == 0 { DEFAULT_DITHER_SEED } else { seed };
        Self { state: safe_seed }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_unit_open(&mut self) -> f64 {
        let top53 = self.next_u64() >> 11;
        (top53 as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn next_bipolar(&mut self) -> f64 {
        self.next_unit_open() * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherProcessor {
    config: BitcrusherConfig,
    metrics: QuantizationMetrics,
    dc_block_pole: f64,
    post_lpf_alpha: f64,
    phase: f64,
    current_period: f64,
    held_sample: f64,
    has_held: bool,
    dc_prev_in: f64,
    dc_prev_out: f64,
    lpf_state: f64,
    dither_prng: XorShift64Star,
    clock_prng: XorShift64Star,
    telemetry: BitcrusherTelemetry,
}

impl BitcrusherProcessor {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let metrics = compute_quantization_metrics(&config);
        let dc_block_pole = compute_dc_block_pole(config.sample_rate_hz);
        let post_lpf_alpha = compute_lpf_alpha(config.sample_rate_hz, config.post_lpf_cutoff_hz);
        Ok(Self {
            config,
            metrics,
            dc_block_pole,
            post_lpf_alpha,
            phase: 0.0,
            current_period: config.downsample_factor,
            held_sample: 0.0,
            has_held: false,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            lpf_state: 0.0,
            dither_prng: XorShift64Star::new(config.dither_seed),
            clock_prng: XorShift64Star::new(config.dither_seed ^ 0xA5A5_5A5A_1357_9BDF),
            telemetry: BitcrusherTelemetry::default(),
        })
    }

    pub fn config(&self) -> BitcrusherConfig {
        self.config
    }

    pub fn update_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        self.config = config;
        self.metrics = compute_quantization_metrics(&config);
        self.dc_block_pole = compute_dc_block_pole(config.sample_rate_hz);
        self.post_lpf_alpha = compute_lpf_alpha(config.sample_rate_hz, config.post_lpf_cutoff_hz);
        if self.current_period > config.downsample_factor * 1.5 {
            self.current_period = config.downsample_factor;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.current_period = self.config.downsample_factor;
        self.held_sample = 0.0;
        self.has_held = false;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.lpf_state = 0.0;
        self.dither_prng = XorShift64Star::new(self.config.dither_seed);
        self.clock_prng = XorShift64Star::new(self.config.dither_seed ^ 0xA5A5_5A5A_1357_9BDF);
        self.telemetry = BitcrusherTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = BitcrusherTelemetry::default();
    }

    pub fn telemetry(&self) -> BitcrusherTelemetry {
        self.telemetry
    }

    pub fn quantization_metrics(&self) -> QuantizationMetrics {
        self.metrics
    }

    pub fn quantize_scalar(&mut self, input: f64) -> f64 {
        let clamped = clamp_f64(sanitize_sample(input), -1.0, 1.0);
        self.quantize_clamped(clamped)
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (out, _) = self.process_sample_internal(input, None);
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), BitcrusherError> {
        if input.len() != output.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_checked(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), BitcrusherError> {
        if input.len() != output.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for &sample in input {
            if !sample.is_finite() {
                return Err(BitcrusherError::NonFiniteSample);
            }
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    fn process_sample_internal(
        &mut self,
        input: f64,
        linked_trigger: Option<(bool, f64)>,
    ) -> (f64, (bool, f64)) {
        let dry = sanitize_sample(input);
        let dry_abs = abs_f64(dry);
        if dry_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = dry_abs;
        }

        let triggered = match linked_trigger {
            Some((force_trigger, forced_period)) => {
                self.current_period = forced_period;
                if force_trigger {
                    self.phase = 0.0;
                }
                force_trigger
            }
            None => {
                if !self.has_held {
                    true
                } else if self.phase >= self.current_period {
                    self.phase -= self.current_period;
                    if self.phase >= self.current_period {
                        self.phase = 0.0;
                    }
                    true
                } else {
                    false
                }
            }
        };

        if triggered {
            let driven = dry * self.config.input_drive_gain + self.config.dc_bias;
            let clamped = if driven > 1.0 {
                self.telemetry.clip_events = self.telemetry.clip_events.saturating_add(1);
                1.0
            } else if driven < -1.0 {
                self.telemetry.clip_events = self.telemetry.clip_events.saturating_add(1);
                -1.0
            } else {
                driven
            };
            let quantized = self.quantize_clamped(clamped);
            let err = quantized - clamped;
            self.telemetry.quantization_error_sq_sum += err * err;
            self.held_sample = quantized;
            self.has_held = true;
            self.telemetry.hold_updates = self.telemetry.hold_updates.saturating_add(1);
            if linked_trigger.is_none() {
                let jitter_unit = if self.config.clock_jitter > 0.0 {
                    self.clock_prng.next_bipolar()
                } else {
                    0.0
                };
                self.current_period = clamp_f64(
                    self.config.downsample_factor * (1.0 + jitter_unit * self.config.clock_jitter),
                    MIN_DOWNSAMPLE_FACTOR,
                    MAX_DOWNSAMPLE_FACTOR * 1.5,
                );
            }
        }

        let active_period = self.current_period;
        let held_out = match self.config.hold_mode {
            HoldOrderMode::ZeroOrderHold => self.held_sample,
            HoldOrderMode::DutyCycleGate => {
                if active_period <= 1.0 || self.phase < active_period * self.config.duty_cycle {
                    self.held_sample
                } else {
                    0.0
                }
            }
        };

        self.phase += 1.0;

        let mut wet = held_out;
        if self.config.dc_block_enabled {
            let y = wet - self.dc_prev_in + self.dc_block_pole * self.dc_prev_out;
            self.dc_prev_in = wet;
            self.dc_prev_out = sanitize_sample(y);
            wet = self.dc_prev_out;
        }

        if self.post_lpf_alpha > 0.0 {
            self.lpf_state =
                sanitize_sample(self.lpf_state + self.post_lpf_alpha * (wet - self.lpf_state));
            wet = self.lpf_state;
        }

        let mixed = dry * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        let out = sanitize_sample(mixed * self.config.output_trim_gain);
        let out_abs = abs_f64(out);
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);
        (out, (triggered, active_period))
    }

    fn quantize_clamped(&mut self, clamped: f64) -> f64 {
        let step = self.metrics.step_size;
        let dither = match self.config.dither_mode {
            DitherMode::None => 0.0,
            DitherMode::Rectangular => self.dither_prng.next_bipolar() * (0.5 * step),
            DitherMode::Triangular => {
                let r1 = self.dither_prng.next_unit_open();
                let r2 = self.dither_prng.next_unit_open();
                (r1 - r2) * step
            }
        };
        let x = clamp_f64(clamped + dither, -1.0, 1.0);
        let q = match self.config.topology {
            QuantizeTopology::MidTread => round_f64(x / step) * step,
            QuantizeTopology::MidRiser => (floor_f64(x / step) + 0.5) * step,
            QuantizeTopology::AsymmetricWarm => {
                let scale = if x >= 0.0 { 1.0 } else { 0.85 };
                let warped = x * scale;
                let stepped = round_f64(warped / step) * step;
                stepped / scale
            }
        };
        clamp_f64(sanitize_sample(q), -1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoBitcrusherProcessor {
    left: BitcrusherProcessor,
    right: BitcrusherProcessor,
}

impl StereoBitcrusherProcessor {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        let left = BitcrusherProcessor::new(config)?;
        let mut right_config = config;
        right_config.dither_seed = config.dither_seed ^ RIGHT_CHANNEL_SEED_XOR;
        let mut right = BitcrusherProcessor::new(right_config)?;
        if config.channel_link == ChannelLinkMode::DualIndependent && config.downsample_factor > 1.0
        {
            right.phase = config.downsample_factor * 0.5;
        }
        Ok(Self { left, right })
    }

    pub fn config(&self) -> BitcrusherConfig {
        self.left.config()
    }

    pub fn update_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        self.left.update_config(config)?;
        let mut right_config = config;
        right_config.dither_seed = config.dither_seed ^ RIGHT_CHANNEL_SEED_XOR;
        self.right.update_config(right_config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        let cfg = self.left.config();
        if cfg.channel_link == ChannelLinkMode::DualIndependent && cfg.downsample_factor > 1.0 {
            self.right.phase = cfg.downsample_factor * 0.5;
        }
    }

    pub fn reset_telemetry(&mut self) {
        self.left.reset_telemetry();
        self.right.reset_telemetry();
    }

    pub fn telemetry_left(&self) -> BitcrusherTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> BitcrusherTelemetry {
        self.right.telemetry()
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (out_l, sync_state) = self.left.process_sample_internal(left, None);
        let linked_arg = match self.left.config().channel_link {
            ChannelLinkMode::Linked => Some(sync_state),
            ChannelLinkMode::DualIndependent => None,
        };
        let (out_r, _) = self.right.process_sample_internal(right, linked_arg);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), BitcrusherError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for i in 0..in_l.len() {
            let (l, r) = self.process_frame(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_stereo_block_checked(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), BitcrusherError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(BitcrusherError::BufferLengthMismatch);
        }
        for i in 0..in_l.len() {
            if !in_l[i].is_finite() || !in_r[i].is_finite() {
                return Err(BitcrusherError::NonFiniteSample);
            }
        }
        for i in 0..in_l.len() {
            let (l, r) = self.process_frame(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }
}

fn compute_quantization_metrics(config: &BitcrusherConfig) -> QuantizationMetrics {
    let levels = pow2_f64(config.bit_depth);
    let step_size = 2.0 / levels;
    let theoretical_sqnr_db = SQNR_DB_PER_BIT * config.bit_depth + SQNR_BASE_DB;
    let effective_sample_rate_hz = config.sample_rate_hz / config.downsample_factor;
    let effective_nyquist_hz = effective_sample_rate_hz * 0.5;
    QuantizationMetrics {
        levels,
        step_size,
        theoretical_sqnr_db,
        effective_sample_rate_hz,
        effective_nyquist_hz,
    }
}

fn compute_dc_block_pole(sample_rate_hz: f64) -> f64 {
    clamp_f64(
        exp_f64(-TAU * DC_BLOCK_CUTOFF_HZ / sample_rate_hz),
        0.9,
        0.9999,
    )
}

fn compute_lpf_alpha(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    if cutoff_hz <= 0.0 {
        return 0.0;
    }
    clamp_f64(1.0 - exp_f64(-TAU * cutoff_hz / sample_rate_hz), 0.0, 1.0)
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        if abs_f64(x) < 1.0e-30 { 0.0 } else { x }
    } else {
        0.0
    }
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
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k = round_f64(x * LOG2_E) as i64;
    let r = x - (k as f64) * LN_2;
    let mut poly = 1.0 / 479_001_600.0;
    poly = poly * r + 1.0 / 39_916_800.0;
    poly = poly * r + 1.0 / 3_628_800.0;
    poly = poly * r + 1.0 / 362_880.0;
    poly = poly * r + 1.0 / 40_320.0;
    poly = poly * r + 1.0 / 5_040.0;
    poly = poly * r + 1.0 / 720.0;
    poly = poly * r + 1.0 / 120.0;
    poly = poly * r + 1.0 / 24.0;
    poly = poly * r + 1.0 / 6.0;
    poly = poly * r + 0.5;
    poly = poly * r + 1.0;
    poly = poly * r + 1.0;
    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    poly * scale
}

fn pow2_f64(x: f64) -> f64 {
    let k = floor_f64(x) as i64;
    let frac = x - (k as f64);
    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    if frac == 0.0 {
        scale
    } else {
        scale * exp_f64(frac * LN_2)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1FF8_0000_0000_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

#[cfg(test)]
mod tests;
