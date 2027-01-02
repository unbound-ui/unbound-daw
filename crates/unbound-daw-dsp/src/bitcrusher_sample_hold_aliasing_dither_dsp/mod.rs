#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LOG2_E, LOG10_E, PI, SQRT_2};
use core::fmt::{Display, Formatter, Result as FmtResult};

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_BIT_DEPTH: f64 = 1.0;
const MAX_BIT_DEPTH: f64 = 24.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_JITTER: f64 = 0.5;
const MAX_DITHER_LSB: f64 = 2.0;
const MAX_NOISE_SHAPING: f64 = 0.85;
const MU_LAW_MU: f64 = 255.0;
const SUBNORMAL_FLOOR_F64: f64 = 1.0e-30;
const SUBNORMAL_FLOOR_F32: f32 = 1.0e-30;
const DC_BLOCK_POLE: f64 = 0.995;
const STEREO_SEED_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidTargetRate,
    InvalidBitDepth,
    InvalidMix,
    InvalidDrive,
    InvalidOutputTrim,
    InvalidJitter,
    InvalidDitherLevel,
    InvalidNoiseShaping,
    InvalidPreFilterCutoff,
    InvalidPostFilterCutoff,
    ChannelLengthMismatch,
}

impl BitcrusherError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidTargetRate => "目标降采样率必须为有限正数且不高于当前采样率",
            Self::InvalidBitDepth => "比特深度必须为有限值且位于 1.0 至 24.0 之间",
            Self::InvalidMix => "干湿混合比例必须位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "输入驱动增益必须位于 0.0 至 24.0 dB 之间",
            Self::InvalidOutputTrim => "输出微调增益必须位于 -24.0 至 24.0 dB 之间",
            Self::InvalidJitter => "时钟抖动比例必须位于 0.0 至 0.5 之间",
            Self::InvalidDitherLevel => "抖动噪声幅度必须位于 0.0 至 2.0 LSB 之间",
            Self::InvalidNoiseShaping => "噪声整形反馈系数必须位于 0.0 至 0.85 之间",
            Self::InvalidPreFilterCutoff => {
                "前置抗混叠滤波截止频率必须为有限正数且低于奈奎斯特频率"
            }
            Self::InvalidPostFilterCutoff => "后置重建滤波截止频率必须为有限正数且低于奈奎斯特频率",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl Display for BitcrusherError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherMode {
    Off,
    Rpdf,
    Tpdf,
    HighPassTpdf,
}

impl DitherMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭抖动",
            Self::Rpdf => "矩形分布抖动",
            Self::Tpdf => "三角分布抖动",
            Self::HighPassTpdf => "高通整形三角抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizerTopology {
    MidTread,
    MidRiser,
    MuLawCompanded,
}

impl QuantizerTopology {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MidTread => "中踏板线性量化",
            Self::MidRiser => "中升板线性量化",
            Self::MuLawCompanded => "μ律压扩非线性量化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleHoldMode {
    ZeroOrderHold,
    FirstOrderHold,
    PhaseJitteredHold,
}

impl SampleHoldMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ZeroOrderHold => "零阶采样保持",
            Self::FirstOrderHold => "一阶线性保持",
            Self::PhaseJitteredHold => "时钟抖动采样保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f64,
    pub target_rate_hz: f64,
    pub bit_depth: f64,
    pub quantizer: QuantizerTopology,
    pub dither_mode: DitherMode,
    pub dither_amplitude_lsb: f64,
    pub noise_shaping_feedback: f64,
    pub hold_mode: SampleHoldMode,
    pub clock_jitter: f64,
    pub pre_antialias_enabled: bool,
    pub pre_cutoff_hz: f64,
    pub post_reconstruct_enabled: bool,
    pub post_cutoff_hz: f64,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub dc_block_enabled: bool,
    pub seed: u64,
}

impl BitcrusherConfig {
    pub fn default_clean(sample_rate_hz: f64) -> Self {
        let nyquist_margin = sample_rate_hz * 0.45;
        Self {
            sample_rate_hz,
            target_rate_hz: sample_rate_hz,
            bit_depth: 16.0,
            quantizer: QuantizerTopology::MidTread,
            dither_mode: DitherMode::Tpdf,
            dither_amplitude_lsb: 1.0,
            noise_shaping_feedback: 0.0,
            hold_mode: SampleHoldMode::ZeroOrderHold,
            clock_jitter: 0.0,
            pre_antialias_enabled: false,
            pre_cutoff_hz: nyquist_margin,
            post_reconstruct_enabled: false,
            post_cutoff_hz: nyquist_margin,
            drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            dc_block_enabled: true,
            seed: 0x51A7_9C23_D408_F11B,
        }
    }

    pub fn preset_vintage_12bit_sampler(sample_rate_hz: f64) -> Self {
        let target = if sample_rate_hz > 26_040.0 {
            26_040.0
        } else {
            sample_rate_hz * 0.5
        };
        Self {
            sample_rate_hz,
            target_rate_hz: target,
            bit_depth: 12.0,
            quantizer: QuantizerTopology::MidTread,
            dither_mode: DitherMode::Tpdf,
            dither_amplitude_lsb: 0.85,
            noise_shaping_feedback: 0.25,
            hold_mode: SampleHoldMode::ZeroOrderHold,
            clock_jitter: 0.02,
            pre_antialias_enabled: true,
            pre_cutoff_hz: target * 0.45,
            post_reconstruct_enabled: true,
            post_cutoff_hz: target * 0.48,
            drive_db: 3.0,
            output_trim_db: -0.5,
            mix: 1.0,
            dc_block_enabled: true,
            seed: 0x12B1_75A9_8842_3011,
        }
    }

    pub fn preset_lofi_8bit_aliasing(sample_rate_hz: f64) -> Self {
        let target = if sample_rate_hz > 11_025.0 {
            11_025.0
        } else {
            sample_rate_hz * 0.25
        };
        Self {
            sample_rate_hz,
            target_rate_hz: target,
            bit_depth: 8.0,
            quantizer: QuantizerTopology::MuLawCompanded,
            dither_mode: DitherMode::Rpdf,
            dither_amplitude_lsb: 0.6,
            noise_shaping_feedback: 0.0,
            hold_mode: SampleHoldMode::PhaseJitteredHold,
            clock_jitter: 0.12,
            pre_antialias_enabled: false,
            pre_cutoff_hz: sample_rate_hz * 0.42,
            post_reconstruct_enabled: false,
            post_cutoff_hz: sample_rate_hz * 0.42,
            drive_db: 6.0,
            output_trim_db: -1.5,
            mix: 1.0,
            dc_block_enabled: true,
            seed: 0x8B17_C0DE_4421_9903,
        }
    }

    pub fn preset_mastering_16bit_tpdf(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            target_rate_hz: sample_rate_hz,
            bit_depth: 16.0,
            quantizer: QuantizerTopology::MidTread,
            dither_mode: DitherMode::HighPassTpdf,
            dither_amplitude_lsb: 1.0,
            noise_shaping_feedback: 0.45,
            hold_mode: SampleHoldMode::ZeroOrderHold,
            clock_jitter: 0.0,
            pre_antialias_enabled: false,
            pre_cutoff_hz: sample_rate_hz * 0.45,
            post_reconstruct_enabled: false,
            post_cutoff_hz: sample_rate_hz * 0.45,
            drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            dc_block_enabled: false,
            seed: 0x16D1_74E2_7731_55AA,
        }
    }

    pub fn validate(&self) -> Result<(), BitcrusherError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !self.target_rate_hz.is_finite()
            || self.target_rate_hz <= 0.0
            || self.target_rate_hz > self.sample_rate_hz
        {
            return Err(BitcrusherError::InvalidTargetRate);
        }
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.drive_db.is_finite() || self.drive_db < 0.0 || self.drive_db > MAX_DRIVE_DB {
            return Err(BitcrusherError::InvalidDrive);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -MAX_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(BitcrusherError::InvalidOutputTrim);
        }
        if !self.clock_jitter.is_finite()
            || self.clock_jitter < 0.0
            || self.clock_jitter > MAX_JITTER
        {
            return Err(BitcrusherError::InvalidJitter);
        }
        if !self.dither_amplitude_lsb.is_finite()
            || self.dither_amplitude_lsb < 0.0
            || self.dither_amplitude_lsb > MAX_DITHER_LSB
        {
            return Err(BitcrusherError::InvalidDitherLevel);
        }
        if !self.noise_shaping_feedback.is_finite()
            || self.noise_shaping_feedback < 0.0
            || self.noise_shaping_feedback > MAX_NOISE_SHAPING
        {
            return Err(BitcrusherError::InvalidNoiseShaping);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.pre_cutoff_hz.is_finite()
            || self.pre_cutoff_hz <= 0.0
            || self.pre_cutoff_hz >= nyquist
        {
            return Err(BitcrusherError::InvalidPreFilterCutoff);
        }
        if !self.post_cutoff_hz.is_finite()
            || self.post_cutoff_hz <= 0.0
            || self.post_cutoff_hz >= nyquist
        {
            return Err(BitcrusherError::InvalidPostFilterCutoff);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherTelemetry {
    pub processed_frames: u64,
    pub hold_updates_l: u64,
    pub hold_updates_r: u64,
    pub effective_downsample_ratio: f64,
    pub quantization_step_lsb: f64,
    pub peak_in: f64,
    pub peak_out: f64,
    pub rms_quant_error: f64,
    pub estimated_sqnr_db: f64,
}

impl BitcrusherTelemetry {
    pub fn status_summary_zh(&self) -> &'static str {
        if self.processed_frames == 0 {
            "等待音频帧输入"
        } else if self.effective_downsample_ratio > 2.0 && self.quantization_step_lsb > 0.01 {
            "强降频混叠与低比特量化激活中"
        } else if self.effective_downsample_ratio > 1.05 {
            "采样保持降频混叠处理中"
        } else if self.quantization_step_lsb > 0.002 {
            "比特量化与抖动整形处理中"
        } else {
            "高精度母带抖动直通处理中"
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DeterministicPrng {
    state: u64,
    prev_uniform: f64,
}

impl DeterministicPrng {
    fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            0xA076_1D64_78BD_642F
        } else {
            seed
        };
        Self {
            state: initial,
            prev_uniform: 0.0,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_uniform_bipolar_half(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let unit = (bits as f64) * (1.0 / 9_007_199_254_740_992.0);
        unit - 0.5
    }

    fn next_dither(&mut self, mode: DitherMode) -> f64 {
        match mode {
            DitherMode::Off => 0.0,
            DitherMode::Rpdf => self.next_uniform_bipolar_half(),
            DitherMode::Tpdf => {
                let u1 = self.next_uniform_bipolar_half();
                let u2 = self.next_uniform_bipolar_half();
                u1 + u2
            }
            DitherMode::HighPassTpdf => {
                let u = self.next_uniform_bipolar_half();
                let hp = u - self.prev_uniform;
                self.prev_uniform = u;
                hp
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ButterworthBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl ButterworthBiquad {
    fn lowpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = 2.0 * PI * clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn update_lowpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let fresh = Self::lowpass(sample_rate_hz, cutoff_hz);
        self.b0 = fresh.b0;
        self.b1 = fresh.b1;
        self.b2 = fresh.b2;
        self.a1 = fresh.a1;
        self.a2 = fresh.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = sanitize_f64(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = sanitize_f64(self.b2 * input - self.a2 * out);
        sanitize_f64(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct BitcrusherChannelState {
    pre_filter: ButterworthBiquad,
    post_filter: ButterworthBiquad,
    prng: DeterministicPrng,
    jitter_prng: DeterministicPrng,
    phase: f64,
    held_sample: f64,
    prev_held_sample: f64,
    hold_initialized: bool,
    quant_error_state: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    hold_updates: u64,
}

impl BitcrusherChannelState {
    fn new(config: &BitcrusherConfig, seed_offset: u64) -> Self {
        let base_seed = config.seed.wrapping_add(seed_offset);
        Self {
            pre_filter: ButterworthBiquad::lowpass(config.sample_rate_hz, config.pre_cutoff_hz),
            post_filter: ButterworthBiquad::lowpass(config.sample_rate_hz, config.post_cutoff_hz),
            prng: DeterministicPrng::new(base_seed),
            jitter_prng: DeterministicPrng::new(base_seed ^ 0xD1B5_4A32_D192_ED03),
            phase: 1.0,
            held_sample: 0.0,
            prev_held_sample: 0.0,
            hold_initialized: false,
            quant_error_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            hold_updates: 0,
        }
    }

    fn update_filters(&mut self, config: &BitcrusherConfig) {
        self.pre_filter
            .update_lowpass(config.sample_rate_hz, config.pre_cutoff_hz);
        self.post_filter
            .update_lowpass(config.sample_rate_hz, config.post_cutoff_hz);
    }

    fn reset(&mut self, seed: u64) {
        self.pre_filter.reset();
        self.post_filter.reset();
        self.prng = DeterministicPrng::new(seed);
        self.jitter_prng = DeterministicPrng::new(seed ^ 0xD1B5_4A32_D192_ED03);
        self.phase = 1.0;
        self.held_sample = 0.0;
        self.prev_held_sample = 0.0;
        self.hold_initialized = false;
        self.quant_error_state = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.hold_updates = 0;
    }

    fn process_sample(
        &mut self,
        dry_in: f64,
        config: &BitcrusherConfig,
        drive_lin: f64,
        trim_lin: f64,
        quant_levels: f64,
        quant_step: f64,
        rate_step: f64,
    ) -> (f64, f64) {
        let clean_in = sanitize_f64(dry_in);
        let pre_sig = if config.pre_antialias_enabled {
            self.pre_filter.process(clean_in)
        } else {
            clean_in
        };

        let driven = if config.drive_db > 0.0 {
            tanh_f64(pre_sig * drive_lin)
        } else {
            pre_sig
        };

        let held =
            self.process_sample_hold(driven, config.hold_mode, rate_step, config.clock_jitter);

        let shaped = held - config.noise_shaping_feedback * self.quant_error_state;
        let dither =
            self.prng.next_dither(config.dither_mode) * config.dither_amplitude_lsb * quant_step;
        let quantized =
            quantize_sample(shaped + dither, config.quantizer, quant_levels, quant_step);
        let err = clamp_f64(quantized - shaped, -2.0 * quant_step, 2.0 * quant_step);
        self.quant_error_state = sanitize_f64(err);

        let post_sig = if config.post_reconstruct_enabled {
            self.post_filter.process(quantized)
        } else {
            quantized
        };

        let blocked = if config.dc_block_enabled {
            let y = post_sig - self.dc_prev_in + DC_BLOCK_POLE * self.dc_prev_out;
            self.dc_prev_in = post_sig;
            self.dc_prev_out = sanitize_f64(y);
            self.dc_prev_out
        } else {
            post_sig
        };

        let wet = blocked * trim_lin;
        let out = sanitize_f64(clean_in * (1.0 - config.mix) + wet * config.mix);
        (out, abs_f64(quantized - held))
    }

    fn process_sample_hold(
        &mut self,
        input: f64,
        mode: SampleHoldMode,
        rate_step: f64,
        jitter: f64,
    ) -> f64 {
        if !self.hold_initialized {
            self.held_sample = input;
            self.prev_held_sample = input;
            self.hold_initialized = true;
            self.phase = 0.0;
            self.hold_updates = self.hold_updates.saturating_add(1);
            return self.held_sample;
        }

        let effective_step = match mode {
            SampleHoldMode::PhaseJitteredHold => {
                let delta = self.jitter_prng.next_uniform_bipolar_half() * 2.0 * jitter;
                clamp_f64(rate_step * (1.0 + delta), 1.0e-5, 1.0)
            }
            SampleHoldMode::ZeroOrderHold | SampleHoldMode::FirstOrderHold => rate_step,
        };

        self.phase += effective_step;
        if self.phase >= 1.0 {
            self.phase -= floor_f64(self.phase);
            self.prev_held_sample = self.held_sample;
            self.held_sample = input;
            self.hold_updates = self.hold_updates.saturating_add(1);
        }

        match mode {
            SampleHoldMode::ZeroOrderHold | SampleHoldMode::PhaseJitteredHold => self.held_sample,
            SampleHoldMode::FirstOrderHold => {
                let frac = clamp_f64(self.phase, 0.0, 1.0);
                self.prev_held_sample + (self.held_sample - self.prev_held_sample) * frac
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BitcrusherDsp {
    config: BitcrusherConfig,
    drive_lin: f64,
    trim_lin: f64,
    quant_levels: f64,
    quant_step: f64,
    rate_step: f64,
    left: BitcrusherChannelState,
    right: BitcrusherChannelState,
    processed_frames: u64,
    peak_in: f64,
    peak_out: f64,
    sig_energy_acc: f64,
    err_energy_acc: f64,
}

impl BitcrusherDsp {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let (drive_lin, trim_lin, quant_levels, quant_step, rate_step) = derive_coeffs(&config);
        let left = BitcrusherChannelState::new(&config, 0);
        let right = BitcrusherChannelState::new(&config, STEREO_SEED_MIX);
        Ok(Self {
            config,
            drive_lin,
            trim_lin,
            quant_levels,
            quant_step,
            rate_step,
            left,
            right,
            processed_frames: 0,
            peak_in: 0.0,
            peak_out: 0.0,
            sig_energy_acc: 0.0,
            err_energy_acc: 0.0,
        })
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        let (drive_lin, trim_lin, quant_levels, quant_step, rate_step) = derive_coeffs(&config);
        self.config = config;
        self.drive_lin = drive_lin;
        self.trim_lin = trim_lin;
        self.quant_levels = quant_levels;
        self.quant_step = quant_step;
        self.rate_step = rate_step;
        self.left.update_filters(&self.config);
        self.right.update_filters(&self.config);
        Ok(())
    }

    pub fn config(&self) -> BitcrusherConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.left.reset(self.config.seed);
        self.right
            .reset(self.config.seed.wrapping_add(STEREO_SEED_MIX));
        self.processed_frames = 0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.sig_energy_acc = 0.0;
        self.err_energy_acc = 0.0;
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_f64(f64::from(input));
        let (out, q_err) = self.left.process_sample(
            dry,
            &self.config,
            self.drive_lin,
            self.trim_lin,
            self.quant_levels,
            self.quant_step,
            self.rate_step,
        );
        self.record_metrics(dry, out, q_err);
        sanitize_f32(out as f32)
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f64(f64::from(left));
        let dry_r = sanitize_f64(f64::from(right));
        let (out_l, err_l) = self.left.process_sample(
            dry_l,
            &self.config,
            self.drive_lin,
            self.trim_lin,
            self.quant_levels,
            self.quant_step,
            self.rate_step,
        );
        let (out_r, err_r) = self.right.process_sample(
            dry_r,
            &self.config,
            self.drive_lin,
            self.trim_lin,
            self.quant_levels,
            self.quant_step,
            self.rate_step,
        );
        let avg_in = 0.5 * (abs_f64(dry_l) + abs_f64(dry_r));
        let avg_out = 0.5 * (abs_f64(out_l) + abs_f64(out_r));
        let avg_err = 0.5 * (err_l + err_r);
        self.record_metrics(avg_in, avg_out, avg_err);
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BitcrusherTelemetry {
        let frames_f = if self.processed_frames > 0 {
            self.processed_frames as f64
        } else {
            1.0
        };
        let rms_err = sqrt_f64(self.err_energy_acc / frames_f);
        let rms_sig = sqrt_f64(self.sig_energy_acc / frames_f);
        let sqnr_db = if rms_sig > 1.0e-12 && rms_err > 1.0e-12 {
            20.0 * log10_f64(rms_sig / rms_err)
        } else if rms_sig > 1.0e-12 {
            144.0
        } else {
            0.0
        };
        BitcrusherTelemetry {
            processed_frames: self.processed_frames,
            hold_updates_l: self.left.hold_updates,
            hold_updates_r: self.right.hold_updates,
            effective_downsample_ratio: self.config.sample_rate_hz / self.config.target_rate_hz,
            quantization_step_lsb: self.quant_step,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            rms_quant_error: rms_err,
            estimated_sqnr_db: sqnr_db,
        }
    }

    fn record_metrics(&mut self, in_val: f64, out_val: f64, q_err: f64) {
        self.processed_frames = self.processed_frames.saturating_add(1);
        let a_in = abs_f64(in_val);
        let a_out = abs_f64(out_val);
        if a_in > self.peak_in {
            self.peak_in = a_in;
        }
        if a_out > self.peak_out {
            self.peak_out = a_out;
        }
        self.sig_energy_acc += in_val * in_val;
        self.err_energy_acc += q_err * q_err;
    }
}

fn derive_coeffs(config: &BitcrusherConfig) -> (f64, f64, f64, f64, f64) {
    let drive_lin = db_to_linear_f64(config.drive_db);
    let trim_lin = db_to_linear_f64(config.output_trim_db);
    let quant_levels = exp2_f64(config.bit_depth - 1.0);
    let quant_step = 1.0 / quant_levels;
    let rate_step = clamp_f64(config.target_rate_hz / config.sample_rate_hz, 1.0e-5, 1.0);
    (drive_lin, trim_lin, quant_levels, quant_step, rate_step)
}

fn quantize_sample(x: f64, topology: QuantizerTopology, levels: f64, step: f64) -> f64 {
    let clamped = clamp_f64(x, -1.0, 1.0);
    match topology {
        QuantizerTopology::MidTread => {
            let q = round_f64(clamped * levels) * step;
            clamp_f64(q, -1.0, 1.0)
        }
        QuantizerTopology::MidRiser => {
            let q = (floor_f64(clamped * levels) + 0.5) * step;
            clamp_f64(q, -1.0, 1.0)
        }
        QuantizerTopology::MuLawCompanded => {
            let sign = if clamped < 0.0 { -1.0 } else { 1.0 };
            let mag = abs_f64(clamped);
            let denom = ln_f64(1.0 + MU_LAW_MU);
            let companded = sign * ln_f64(1.0 + MU_LAW_MU * mag) / denom;
            let q_comp = clamp_f64(round_f64(companded * levels) * step, -1.0, 1.0);
            let q_sign = if q_comp < 0.0 { -1.0 } else { 1.0 };
            let q_mag = abs_f64(q_comp);
            let expanded = (exp2_f64(q_mag * denom * LOG2_E) - 1.0) / MU_LAW_MU;
            clamp_f64(q_sign * expanded, -1.0, 1.0)
        }
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF)
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < SUBNORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || x.is_subnormal() || (x > -SUBNORMAL_FLOOR_F32 && x < SUBNORMAL_FLOOR_F32) {
        0.0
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
    let trunc = (x as i64) as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1FF8_0000_0000_0000);
    let mut i = 0_u8;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn exp2_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -126.0, 126.0);
    let k = floor_f64(xc) as i32;
    let f = xc - (k as f64);
    let pow2_k = f64::from_bits(((k + 1023) as u64) << 52);
    let u = f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 10 {
        term *= u / (n as f64);
        sum += term;
        n += 1;
    }
    pow2_k * sum
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp2_f64(db * (LOG2_E * 0.115_129_254_649_702_29))
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp_val = ((bits >> 52) as i64) - 1023;
    let mantissa = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut acc = t;
    let mut denom = 3_u32;
    while denom <= 15 {
        power *= t2;
        acc += power / (denom as f64);
        denom += 2;
    }
    (exp_val as f64) * LN_2 + 2.0 * acc
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let e2x = exp2_f64(2.0 * x * LOG2_E);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_f64(theta: f64) -> (f64, f64) {
    let tau = 2.0 * PI;
    let mut x = theta - floor_f64((theta + PI) / tau) * tau;
    let mut cos_sign = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0 - x2 * (1.0 / 362_880.0 - x2 * (1.0 / 39_916_800.0))))));
    let cos_val = cos_sign
        * (1.0
            - x2 * (0.5
                - x2 * (1.0 / 24.0
                    - x2 * (1.0 / 720.0 - x2 * (1.0 / 40_320.0 - x2 * (1.0 / 3_628_800.0))))));
    (sin_val, cos_val)
}
