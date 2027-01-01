use std::error::Error;
use std::fmt;

const MAX_SHAPING_TAPS: usize = 16;
const MAX_CHANNELS: usize = 64;
const MAX_AMPLITUDE_LSB: f64 = 4.0;
const MIN_HEADROOM_DB: f64 = -24.0;
const MAX_HEADROOM_DB: f64 = 0.0;
const MAX_CUSTOM_TAP_ABS: f64 = 4.0;
const MAX_SHAPING_L1_NORM: f64 = 12.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum ExportDitherError {
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidChannelCount {
        channels: usize,
    },
    EmptyAudioBatch,
    ChannelLengthMismatch {
        channel: usize,
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        channel: usize,
        frame: usize,
    },
    InvalidDitherAmplitude {
        amplitude_lsb: f64,
    },
    InvalidHeadroomDb {
        headroom_db: f64,
    },
    InvalidSoftKneeRatio {
        ratio: f64,
    },
    InvalidShapingCoefficientsEmpty,
    TooManyShapingTaps {
        count: usize,
        max: usize,
    },
    NonFiniteShapingTap {
        index: usize,
    },
    ShapingTapOutOfRange {
        index: usize,
        value: f64,
        limit: f64,
    },
    UnstableShapingCurve {
        l1_norm: f64,
        max_l1_norm: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ClippingRejected {
        channel: usize,
        frame: usize,
        sample: f64,
    },
    InvalidSilenceThresholdDb {
        threshold_db: f64,
    },
}

impl ExportDitherError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBitDepth { bit_depth } => {
                format!("不支持的目标导出位深：{bit_depth} 位，仅支持 16、24 或 32 位整型")
            }
            Self::InvalidChannelCount { channels } => {
                format!("声道数量无效：{channels}，必须在 1 到 {MAX_CHANNELS} 之间")
            }
            Self::EmptyAudioBatch => "待导出音频批次为空，至少需要 1 帧采样数据".to_string(),
            Self::ChannelLengthMismatch {
                channel,
                expected,
                actual,
            } => {
                format!("第 {channel} 声道采样帧数不一致：期望 {expected} 帧，实际 {actual} 帧")
            }
            Self::NonFiniteSample { channel, frame } => {
                format!("第 {channel} 声道第 {frame} 帧检测到非有限采样值（NaN 或无穷大）")
            }
            Self::InvalidDitherAmplitude { amplitude_lsb } => {
                format!(
                    "抖动幅度无效：{amplitude_lsb} LSB，必须为有限值且位于 0.0 到 {MAX_AMPLITUDE_LSB} 之间"
                )
            }
            Self::InvalidHeadroomDb { headroom_db } => {
                format!(
                    "削波保护余量无效：{headroom_db} dB，必须为有限值且位于 {MIN_HEADROOM_DB} 到 {MAX_HEADROOM_DB} dB 之间"
                )
            }
            Self::InvalidSoftKneeRatio { ratio } => {
                format!("软削波拐点比例无效：{ratio}，必须为有限值且位于 0.0 到 1.0 之间")
            }
            Self::InvalidShapingCoefficientsEmpty => {
                "自定义噪声整形曲线的反馈系数不能为空".to_string()
            }
            Self::TooManyShapingTaps { count, max } => {
                format!("噪声整形阶数超限：当前 {count} 阶，最大允许 {max} 阶")
            }
            Self::NonFiniteShapingTap { index } => {
                format!("第 {index} 个噪声整形反馈系数不是有限浮点数")
            }
            Self::ShapingTapOutOfRange {
                index,
                value,
                limit,
            } => {
                format!("第 {index} 个噪声整形反馈系数 {value} 超出安全范围 [-{limit}, {limit}]")
            }
            Self::UnstableShapingCurve {
                l1_norm,
                max_l1_norm,
            } => {
                format!("噪声整形曲线反馈 L1 范数 {l1_norm:.4} 超过稳定性上限 {max_l1_norm:.4}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率无效：{sample_rate_hz} Hz，必须在 8000 到 384000 Hz 之间")
            }
            Self::ClippingRejected {
                channel,
                frame,
                sample,
            } => {
                format!(
                    "严格削波保护触发：第 {channel} 声道第 {frame} 帧采样值 {sample:.6} 超出满量程"
                )
            }
            Self::InvalidSilenceThresholdDb { threshold_db } => {
                format!(
                    "静音旁路阈值无效：{threshold_db} dB，必须为有限值且位于 -160.0 到 -24.0 dB 之间"
                )
            }
        }
    }
}

impl fmt::Display for ExportDitherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ExportDitherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Int32,
}

impl TargetBitDepth {
    pub fn from_bits(bits: u16) -> Result<Self, ExportDitherError> {
        match bits {
            16 => Ok(Self::Int16),
            24 => Ok(Self::Int24),
            32 => Ok(Self::Int32),
            _ => Err(ExportDitherError::InvalidBitDepth { bit_depth: bits }),
        }
    }

    pub fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 => 32,
        }
    }

    pub fn min_code(self) -> i32 {
        match self {
            Self::Int16 => -32_768,
            Self::Int24 => -8_388_608,
            Self::Int32 => i32::MIN,
        }
    }

    pub fn max_code(self) -> i32 {
        match self {
            Self::Int16 => 32_767,
            Self::Int24 => 8_388_607,
            Self::Int32 => i32::MAX,
        }
    }

    pub fn full_scale_positive(self) -> f64 {
        match self {
            Self::Int16 => 32_767.0,
            Self::Int24 => 8_388_607.0,
            Self::Int32 => 2_147_483_647.0,
        }
    }

    pub fn lsb_step(self) -> f64 {
        1.0 / self.full_scale_positive()
    }

    pub fn theoretical_snr_db(self) -> f64 {
        6.020_599_913_279_624 * f64::from(self.bits()) + 1.760_912_590_556_812
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherDistribution {
    None,
    Rpdf,
    Tpdf,
    HighPassTpdf,
    Gaussian,
}

impl DitherDistribution {
    pub fn expected_variance_lsb2(self, amplitude_lsb: f64) -> f64 {
        let a2 = amplitude_lsb * amplitude_lsb;
        match self {
            Self::None => 0.0,
            Self::Rpdf => a2 / 12.0,
            Self::Tpdf => a2 / 6.0,
            Self::HighPassTpdf => a2 / 6.0,
            Self::Gaussian => a2 / 4.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoiseShapingCurve {
    None,
    FirstOrder,
    SecondOrder,
    PowR1,
    PowR2,
    PowR3,
    Lipshitz,
    FWeighted,
    Custom(Vec<f64>),
}

impl NoiseShapingCurve {
    pub fn feedback_taps(&self) -> Vec<f64> {
        match self {
            Self::None => Vec::new(),
            Self::FirstOrder => vec![1.0],
            Self::SecondOrder => vec![2.0, -1.0],
            Self::PowR1 => vec![1.35, -0.45],
            Self::PowR2 => vec![1.62, -0.92, 0.14],
            Self::PowR3 => vec![
                2.033, -2.165, 1.959, -1.590, 0.6149, 0.09, -0.05, 0.02, -0.01,
            ],
            Self::Lipshitz => vec![2.033, -2.165, 1.959, -1.590, 0.6149],
            Self::FWeighted => vec![1.623, -0.982, 0.109],
            Self::Custom(taps) => taps.clone(),
        }
    }

    pub fn order(&self) -> usize {
        match self {
            Self::None => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::PowR1 => 2,
            Self::PowR2 => 3,
            Self::PowR3 => 9,
            Self::Lipshitz => 5,
            Self::FWeighted => 3,
            Self::Custom(taps) => taps.len(),
        }
    }

    pub fn validate(&self) -> Result<f64, ExportDitherError> {
        let taps = self.feedback_taps();
        if let Self::Custom(raw) = self
            && raw.is_empty()
        {
            return Err(ExportDitherError::InvalidShapingCoefficientsEmpty);
        }
        if taps.len() > MAX_SHAPING_TAPS {
            return Err(ExportDitherError::TooManyShapingTaps {
                count: taps.len(),
                max: MAX_SHAPING_TAPS,
            });
        }
        let mut l1_norm = 0.0;
        for (index, value) in taps.iter().copied().enumerate() {
            if !value.is_finite() {
                return Err(ExportDitherError::NonFiniteShapingTap { index });
            }
            if value.abs() > MAX_CUSTOM_TAP_ABS {
                return Err(ExportDitherError::ShapingTapOutOfRange {
                    index,
                    value,
                    limit: MAX_CUSTOM_TAP_ABS,
                });
            }
            l1_norm += value.abs();
        }
        if l1_norm > MAX_SHAPING_L1_NORM {
            return Err(ExportDitherError::UnstableShapingCurve {
                l1_norm,
                max_l1_norm: MAX_SHAPING_L1_NORM,
            });
        }
        Ok(l1_norm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClipProtectionMode {
    HardClamp,
    SoftKnee { knee_ratio: f64 },
    Reject,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportDitherConfig {
    pub bit_depth: TargetBitDepth,
    pub sample_rate_hz: u32,
    pub dither: DitherDistribution,
    pub amplitude_lsb: f64,
    pub shaping: NoiseShapingCurve,
    pub clip_protection: ClipProtectionMode,
    pub headroom_db: f64,
    pub auto_silence_bypass: bool,
    pub silence_threshold_db: f64,
    pub seed: u64,
}

impl Default for ExportDitherConfig {
    fn default() -> Self {
        Self {
            bit_depth: TargetBitDepth::Int16,
            sample_rate_hz: 48_000,
            dither: DitherDistribution::Tpdf,
            amplitude_lsb: 1.0,
            shaping: NoiseShapingCurve::Lipshitz,
            clip_protection: ClipProtectionMode::HardClamp,
            headroom_db: -0.1,
            auto_silence_bypass: true,
            silence_threshold_db: -120.0,
            seed: 0x2027_0101_cafe_babe,
        }
    }
}

impl ExportDitherConfig {
    pub fn validate(&self) -> Result<f64, ExportDitherError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(ExportDitherError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.amplitude_lsb.is_finite()
            || self.amplitude_lsb < 0.0
            || self.amplitude_lsb > MAX_AMPLITUDE_LSB
        {
            return Err(ExportDitherError::InvalidDitherAmplitude {
                amplitude_lsb: self.amplitude_lsb,
            });
        }
        if !self.headroom_db.is_finite()
            || self.headroom_db < MIN_HEADROOM_DB
            || self.headroom_db > MAX_HEADROOM_DB
        {
            return Err(ExportDitherError::InvalidHeadroomDb {
                headroom_db: self.headroom_db,
            });
        }
        if let ClipProtectionMode::SoftKnee { knee_ratio } = self.clip_protection
            && (!knee_ratio.is_finite() || knee_ratio <= 0.0 || knee_ratio > 1.0)
        {
            return Err(ExportDitherError::InvalidSoftKneeRatio { ratio: knee_ratio });
        }
        if !self.silence_threshold_db.is_finite()
            || self.silence_threshold_db < -160.0
            || self.silence_threshold_db > -24.0
        {
            return Err(ExportDitherError::InvalidSilenceThresholdDb {
                threshold_db: self.silence_threshold_db,
            });
        }
        self.shaping.validate()
    }

    pub fn ceiling_linear(&self) -> f64 {
        10.0_f64.powf(self.headroom_db / 20.0)
    }

    pub fn silence_threshold_linear(&self) -> f64 {
        10.0_f64.powf(self.silence_threshold_db / 20.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelErrorMetrics {
    pub channel: usize,
    pub frame_count: usize,
    pub signal_energy: f64,
    pub error_energy: f64,
    pub error_energy_lsb2: f64,
    pub error_rms_lsb: f64,
    pub peak_error_lsb: f64,
    pub dc_error_lsb: f64,
    pub snr_db: f64,
    pub clipped_samples: usize,
    pub bypassed_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportDitherReport {
    pub bit_depth: TargetBitDepth,
    pub shaping_order: usize,
    pub shaping_l1_norm: f64,
    pub total_frames_per_channel: usize,
    pub total_samples: usize,
    pub total_clipped_samples: usize,
    pub total_bypassed_samples: usize,
    pub aggregate_error_rms_lsb: f64,
    pub aggregate_error_energy_lsb2: f64,
    pub aggregate_peak_error_lsb: f64,
    pub aggregate_snr_db: f64,
    pub channel_metrics: Vec<ChannelErrorMetrics>,
    pub quantized_channels: Vec<Vec<i32>>,
    pub digest_fnv1a64: u64,
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) / ((1_u64 << 53) as f64)
    }

    fn next_bipolar_f64(&mut self) -> f64 {
        self.next_unit_f64() - 0.5
    }
}

struct ChannelNoiseState {
    prng: SplitMix64,
    prev_tpdf: f64,
    error_history: [f64; MAX_SHAPING_TAPS],
}

impl ChannelNoiseState {
    fn new(base_seed: u64, channel: usize) -> Self {
        let mix = base_seed
            ^ ((channel as u64)
                .wrapping_add(1)
                .wrapping_mul(0x517c_c1b7_2722_0a95));
        Self {
            prng: SplitMix64::new(mix),
            prev_tpdf: 0.0,
            error_history: [0.0; MAX_SHAPING_TAPS],
        }
    }

    fn next_dither_lsb(&mut self, distribution: DitherDistribution, amplitude_lsb: f64) -> f64 {
        if amplitude_lsb == 0.0 {
            return 0.0;
        }
        match distribution {
            DitherDistribution::None => 0.0,
            DitherDistribution::Rpdf => self.prng.next_bipolar_f64() * amplitude_lsb,
            DitherDistribution::Tpdf => {
                (self.prng.next_bipolar_f64() + self.prng.next_bipolar_f64()) * amplitude_lsb
            }
            DitherDistribution::HighPassTpdf => {
                let raw = self.prng.next_bipolar_f64();
                let hp = raw - self.prev_tpdf;
                self.prev_tpdf = raw;
                hp * amplitude_lsb
            }
            DitherDistribution::Gaussian => {
                let u1 = self.prng.next_unit_f64().max(1.0e-12);
                let u2 = self.prng.next_unit_f64();
                let radius = (-2.0 * u1.ln()).sqrt();
                let theta = std::f64::consts::TAU * u2;
                let z = radius * theta.cos();
                let clamped = z.clamp(-4.0, 4.0);
                clamped * 0.5 * amplitude_lsb
            }
        }
    }

    fn shaping_feedback(&self, taps: &[f64]) -> f64 {
        let mut sum = 0.0;
        for (idx, tap) in taps.iter().copied().enumerate() {
            sum += tap * self.error_history[idx];
        }
        sum
    }

    fn push_error(&mut self, err_lsb: f64, tap_count: usize) {
        if tap_count == 0 {
            return;
        }
        let mut idx = tap_count - 1;
        while idx > 0 {
            self.error_history[idx] = self.error_history[idx - 1];
            idx -= 1;
        }
        self.error_history[0] = err_lsb.clamp(-8.0, 8.0);
    }

    fn reset_error_history(&mut self) {
        self.error_history = [0.0; MAX_SHAPING_TAPS];
    }
}

pub fn validate_audio_batch(channels: &[&[f64]]) -> Result<usize, ExportDitherError> {
    if channels.is_empty() || channels.len() > MAX_CHANNELS {
        return Err(ExportDitherError::InvalidChannelCount {
            channels: channels.len(),
        });
    }
    let expected = channels[0].len();
    if expected == 0 {
        return Err(ExportDitherError::EmptyAudioBatch);
    }
    for (channel_idx, samples) in channels.iter().enumerate() {
        if samples.len() != expected {
            return Err(ExportDitherError::ChannelLengthMismatch {
                channel: channel_idx,
                expected,
                actual: samples.len(),
            });
        }
        for (frame_idx, sample) in samples.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(ExportDitherError::NonFiniteSample {
                    channel: channel_idx,
                    frame: frame_idx,
                });
            }
        }
    }
    Ok(expected)
}

fn apply_clip_protection(
    sample: f64,
    ceiling: f64,
    mode: ClipProtectionMode,
    channel: usize,
    frame: usize,
) -> Result<(f64, bool), ExportDitherError> {
    let abs_sample = sample.abs();
    match mode {
        ClipProtectionMode::HardClamp => {
            if abs_sample > ceiling {
                Ok((sample.signum() * ceiling, true))
            } else {
                Ok((sample, false))
            }
        }
        ClipProtectionMode::SoftKnee { knee_ratio } => {
            let knee_start = ceiling * (1.0 - knee_ratio);
            if abs_sample <= knee_start {
                Ok((sample, false))
            } else {
                let excess = abs_sample - knee_start;
                let span = (ceiling - knee_start).max(1.0e-12);
                let compressed = knee_start + span * (excess / span).tanh();
                let clamped = compressed.min(ceiling);
                Ok((sample.signum() * clamped, abs_sample > ceiling))
            }
        }
        ClipProtectionMode::Reject => {
            if abs_sample > ceiling {
                Err(ExportDitherError::ClippingRejected {
                    channel,
                    frame,
                    sample,
                })
            } else {
                Ok((sample, false))
            }
        }
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_snr_db(signal_energy: f64, error_energy: f64) -> f64 {
    if error_energy <= 0.0 {
        return f64::INFINITY;
    }
    if signal_energy <= 0.0 {
        return f64::NEG_INFINITY;
    }
    10.0 * (signal_energy / error_energy).log10()
}

pub fn quantize_export_batch(
    channels: &[&[f64]],
    config: &ExportDitherConfig,
) -> Result<ExportDitherReport, ExportDitherError> {
    let shaping_l1_norm = config.validate()?;
    let frame_count = validate_audio_batch(channels)?;
    let taps = config.shaping.feedback_taps();
    let tap_count = taps.len();
    let scale = config.bit_depth.full_scale_positive();
    let min_code = config.bit_depth.min_code() as f64;
    let max_code = config.bit_depth.max_code() as f64;
    let ceiling = config.ceiling_linear();
    let silence_lin = config.silence_threshold_linear();

    let mut channel_metrics = Vec::with_capacity(channels.len());
    let mut quantized_channels = Vec::with_capacity(channels.len());
    let mut total_clipped = 0usize;
    let mut total_bypassed = 0usize;
    let mut total_signal_energy = 0.0;
    let mut total_error_energy = 0.0;
    let mut total_error_energy_lsb2 = 0.0;
    let mut aggregate_peak_error_lsb = 0.0_f64;
    let mut digest = FNV_OFFSET_BASIS;

    fnv1a_update_u64(&mut digest, u64::from(config.bit_depth.bits()));
    fnv1a_update_u64(&mut digest, tap_count as u64);
    fnv1a_update_u64(&mut digest, config.seed);

    for (channel_idx, input) in channels.iter().enumerate() {
        let mut state = ChannelNoiseState::new(config.seed, channel_idx);
        let mut out = Vec::with_capacity(frame_count);
        let mut sig_energy = 0.0;
        let mut err_energy = 0.0;
        let mut err_energy_lsb2 = 0.0;
        let mut peak_err_lsb = 0.0_f64;
        let mut dc_err_lsb_sum = 0.0;
        let mut clipped = 0usize;
        let mut bypassed = 0usize;

        for (frame_idx, raw_sample) in input.iter().copied().enumerate() {
            let (protected, was_clipped) = apply_clip_protection(
                raw_sample,
                ceiling,
                config.clip_protection,
                channel_idx,
                frame_idx,
            )?;
            if was_clipped {
                clipped += 1;
            }

            let sanitized = if protected == 0.0 { 0.0 } else { protected };
            let target_lsb = sanitized * scale;

            let (quantized_f, quant_err_lsb) = if config.auto_silence_bypass
                && sanitized.abs() <= silence_lin
                && config.dither != DitherDistribution::None
            {
                bypassed += 1;
                state.reset_error_history();
                (0.0, 0.0)
            } else {
                let shaped = target_lsb + state.shaping_feedback(&taps);
                let dither = state.next_dither_lsb(config.dither, config.amplitude_lsb);
                let candidate = (shaped + dither).round();
                let clamped_code = candidate.clamp(min_code, max_code);
                let saturated = (candidate - clamped_code).abs() > 0.0;
                if saturated {
                    if !was_clipped {
                        clipped += 1;
                    }
                    state.reset_error_history();
                } else {
                    let feedback_err = shaped - clamped_code;
                    state.push_error(feedback_err, tap_count);
                }
                let err_lsb = clamped_code - target_lsb;
                (clamped_code, err_lsb)
            };

            let code_i32 = quantized_f as i32;
            out.push(code_i32);
            fnv1a_update_u64(&mut digest, code_i32 as u64);

            let recon = quantized_f / scale;
            let err_norm = recon - sanitized;
            sig_energy += sanitized * sanitized;
            err_energy += err_norm * err_norm;
            err_energy_lsb2 += quant_err_lsb * quant_err_lsb;
            dc_err_lsb_sum += quant_err_lsb;
            let abs_err_lsb = quant_err_lsb.abs();
            if abs_err_lsb > peak_err_lsb {
                peak_err_lsb = abs_err_lsb;
            }
        }

        let frames_f = frame_count as f64;
        let error_rms_lsb = (err_energy_lsb2 / frames_f).sqrt();
        let dc_error_lsb = dc_err_lsb_sum / frames_f;
        let snr_db = compute_snr_db(sig_energy, err_energy);

        total_clipped += clipped;
        total_bypassed += bypassed;
        total_signal_energy += sig_energy;
        total_error_energy += err_energy;
        total_error_energy_lsb2 += err_energy_lsb2;
        if peak_err_lsb > aggregate_peak_error_lsb {
            aggregate_peak_error_lsb = peak_err_lsb;
        }

        channel_metrics.push(ChannelErrorMetrics {
            channel: channel_idx,
            frame_count,
            signal_energy: sig_energy,
            error_energy: err_energy,
            error_energy_lsb2: err_energy_lsb2,
            error_rms_lsb,
            peak_error_lsb: peak_err_lsb,
            dc_error_lsb,
            snr_db,
            clipped_samples: clipped,
            bypassed_samples: bypassed,
        });
        quantized_channels.push(out);
    }

    let total_samples = channels.len() * frame_count;
    let aggregate_error_rms_lsb = (total_error_energy_lsb2 / (total_samples as f64)).sqrt();
    let aggregate_snr_db = compute_snr_db(total_signal_energy, total_error_energy);

    Ok(ExportDitherReport {
        bit_depth: config.bit_depth,
        shaping_order: tap_count,
        shaping_l1_norm,
        total_frames_per_channel: frame_count,
        total_samples,
        total_clipped_samples: total_clipped,
        total_bypassed_samples: total_bypassed,
        aggregate_error_rms_lsb,
        aggregate_error_energy_lsb2: total_error_energy_lsb2,
        aggregate_peak_error_lsb,
        aggregate_snr_db,
        channel_metrics,
        quantized_channels,
        digest_fnv1a64: digest,
    })
}

pub fn recommended_config(bit_depth: TargetBitDepth, sample_rate_hz: u32) -> ExportDitherConfig {
    let (dither, shaping) = match bit_depth {
        TargetBitDepth::Int16 => (DitherDistribution::Tpdf, NoiseShapingCurve::Lipshitz),
        TargetBitDepth::Int24 => (DitherDistribution::Tpdf, NoiseShapingCurve::FirstOrder),
        TargetBitDepth::Int32 => (DitherDistribution::None, NoiseShapingCurve::None),
    };
    ExportDitherConfig {
        bit_depth,
        sample_rate_hz,
        dither,
        amplitude_lsb: match bit_depth {
            TargetBitDepth::Int32 => 0.0,
            _ => 1.0,
        },
        shaping,
        ..ExportDitherConfig::default()
    }
}

#[cfg(test)]
mod tests;
