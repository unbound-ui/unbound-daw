use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_DITHER_AMPLITUDE_LSB: f64 = 2.0;
const MIN_DITHER_AMPLITUDE_LSB: f64 = 0.25;
const MAX_CHANNEL_COUNT: usize = 32;
const MAX_CUSTOM_TAPS: usize = 16;
const MAX_FEEDBACK_L1_NORM: f64 = 4.0;
const MAX_POLE_RADIUS_LIMIT: f64 = 0.999;
const MAX_HEADROOM_CEILING_DBFS: f64 = 0.0;
const MIN_HEADROOM_CEILING_DBFS: f64 = -24.0;
const MIN_AUTO_BYPASS_DBFS: f64 = -144.0;
const MAX_AUTO_BYPASS_DBFS: f64 = -48.0;
const STANDARD_SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const SHAPING_STANDARD_MIN_HZ: u32 = 44_100;
const HIGH_RATE_SHAPING_LIMIT_HZ: u32 = 192_000;
const INV_U64_SCALE: f64 = 1.0 / 9_007_199_254_740_992.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    Pcm8,
    Pcm16,
    Pcm24,
    Pcm32Int,
    Float32,
    Float64,
}

impl SampleFormat {
    pub fn bit_depth(self) -> u16 {
        match self {
            Self::Pcm8 => 8,
            Self::Pcm16 => 16,
            Self::Pcm24 => 24,
            Self::Pcm32Int => 32,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn is_integer_pcm(self) -> bool {
        matches!(
            self,
            Self::Pcm8 | Self::Pcm16 | Self::Pcm24 | Self::Pcm32Int
        )
    }

    pub fn is_floating_point(self) -> bool {
        !self.is_integer_pcm()
    }

    pub fn lsb_step(self) -> Option<f64> {
        if !self.is_integer_pcm() {
            return None;
        }
        let shifts = u32::from(self.bit_depth()).saturating_sub(1);
        let levels = 2.0_f64.powi(shifts as i32);
        Some(1.0 / levels)
    }

    pub fn theoretical_snr_db(self) -> Option<f64> {
        if !self.is_integer_pcm() {
            return None;
        }
        Some(6.020_599_913_279_624 * f64::from(self.bit_depth()) + 1.760_912_590_556_812_4)
    }

    pub fn requires_dither_from(self, source: Self) -> bool {
        if self.is_floating_point() {
            return false;
        }
        if source.is_floating_point() {
            return true;
        }
        self.bit_depth() < source.bit_depth()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherType {
    None,
    RectangularRpdf,
    TriangularTpdf,
    HighPassTpdf,
}

impl DitherType {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn is_triangular(self) -> bool {
        matches!(self, Self::TriangularTpdf | Self::HighPassTpdf)
    }

    pub fn expected_variance_lsb_sq(self, amplitude_lsb: f64) -> f64 {
        match self {
            Self::None => 0.0,
            Self::RectangularRpdf => (amplitude_lsb * amplitude_lsb) / 12.0,
            Self::TriangularTpdf => (amplitude_lsb * amplitude_lsb) / 6.0,
            Self::HighPassTpdf => (amplitude_lsb * amplitude_lsb) / 3.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoiseShapingProfile {
    None,
    FirstOrder,
    SecondOrder,
    FWeighted,
    LipshitzE,
    Gesemann,
    Custom {
        fir_feedback: Vec<f64>,
        max_pole_radius: f64,
    },
}

impl NoiseShapingProfile {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn preset_feedback_taps(&self) -> Option<&'static [f64]> {
        match self {
            Self::None => Some(&[]),
            Self::FirstOrder => Some(&[1.0]),
            Self::SecondOrder => Some(&[2.0, -1.0]),
            Self::FWeighted => Some(&[1.623, -0.982, 0.109]),
            Self::LipshitzE => Some(&[2.033, -2.165, 1.959, -1.590, 0.6149]),
            Self::Gesemann => Some(&[1.537, -0.836, 0.172, -0.025]),
            Self::Custom { .. } => None,
        }
    }

    pub fn feedback_taps(&self) -> &[f64] {
        match self {
            Self::Custom { fir_feedback, .. } => fir_feedback.as_slice(),
            _ => self.preset_feedback_taps().unwrap_or(&[]),
        }
    }

    pub fn feedback_l1_norm(&self) -> f64 {
        self.feedback_taps()
            .iter()
            .fold(0.0, |acc, &coeff| acc + coeff.abs())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrngSeedSpec {
    pub base_seed: u64,
    pub channel_count: usize,
    pub decorrelate_channels: bool,
    pub seed_stride: u64,
}

impl Default for PrngSeedSpec {
    fn default() -> Self {
        Self {
            base_seed: 0x9E37_79B9_7F4A_7C15,
            channel_count: 2,
            decorrelate_channels: true,
            seed_stride: 0xBF58_476D_1CE4_E5B9,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadroomGuardSpec {
    pub enabled: bool,
    pub ceiling_dbfs: f64,
    pub auto_bypass_silence: bool,
    pub silence_threshold_dbfs: f64,
}

impl Default for HeadroomGuardSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbfs: -0.3,
            auto_bypass_silence: true,
            silence_threshold_dbfs: -96.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherShapingSpec {
    pub source_format: SampleFormat,
    pub target_format: SampleFormat,
    pub sample_rate_hz: u32,
    pub dither_type: DitherType,
    pub amplitude_lsb: f64,
    pub shaping_profile: NoiseShapingProfile,
    pub prng: PrngSeedSpec,
    pub headroom: HeadroomGuardSpec,
    pub previously_dithered: bool,
    pub allow_redither: bool,
    pub allow_non_standard_rate: bool,
}

impl Default for DitherShapingSpec {
    fn default() -> Self {
        Self {
            source_format: SampleFormat::Float32,
            target_format: SampleFormat::Pcm24,
            sample_rate_hz: 48_000,
            dither_type: DitherType::TriangularTpdf,
            amplitude_lsb: 1.0,
            shaping_profile: NoiseShapingProfile::LipshitzE,
            prng: PrngSeedSpec::default(),
            headroom: HeadroomGuardSpec::default(),
            previously_dithered: false,
            allow_redither: false,
            allow_non_standard_rate: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DitherShapingError {
    InvalidSampleRate { rate_hz: u32 },
    NonStandardSampleRate { rate_hz: u32 },
    ShapingUnsupportedSampleRate { rate_hz: u32 },
    UnnecessaryFloatingDither { target: SampleFormat },
    UnnecessaryBitDepthExpansion { source_bits: u16, target_bits: u16 },
    RedundantRedither,
    InvalidAmplitude { amplitude_lsb: f64 },
    DisabledDitherNonZeroAmplitude { amplitude_lsb: f64 },
    ShapingWithoutDither,
    EmptyCustomShapingTaps,
    TooManyCustomShapingTaps { count: usize, max: usize },
    NonFiniteShapingCoefficient { index: usize, value: f64 },
    ExcessiveFeedbackNorm { l1_norm: f64, max: f64 },
    InvalidPoleRadius { radius: f64 },
    ZeroBaseSeed,
    InvalidChannelCount { count: usize },
    ZeroDecorrelationStride,
    InvalidHeadroomCeiling { ceiling_dbfs: f64 },
    InvalidSilenceThreshold { threshold_dbfs: f64 },
}

impl fmt::Display for DitherShapingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出允许范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::NonStandardSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 不在标准音频采样率列表中")
            }
            Self::ShapingUnsupportedSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 不支持开启噪声整形（需在 {SHAPING_STANDARD_MIN_HZ} 至 {HIGH_RATE_SHAPING_LIMIT_HZ} Hz 之间）"
                )
            }
            Self::UnnecessaryFloatingDither { target } => {
                write!(f, "目标格式 {target:?} 为浮点格式，不应施加抖动或噪声整形")
            }
            Self::UnnecessaryBitDepthExpansion {
                source_bits,
                target_bits,
            } => {
                write!(
                    f,
                    "从 {source_bits} 位转换至 {target_bits} 位未降低位深，无需施加抖动"
                )
            }
            Self::RedundantRedither => {
                write!(f, "输入音频已执行过抖动，禁止在未显式允许时重复抖动")
            }
            Self::InvalidAmplitude { amplitude_lsb } => {
                write!(
                    f,
                    "抖动幅度 {amplitude_lsb} LSB 无效，需为有限数值且位于 {MIN_DITHER_AMPLITUDE_LSB} 至 {MAX_DITHER_AMPLITUDE_LSB} 之间"
                )
            }
            Self::DisabledDitherNonZeroAmplitude { amplitude_lsb } => {
                write!(f, "未启用抖动时抖动幅度必须为 0.0，当前为 {amplitude_lsb}")
            }
            Self::ShapingWithoutDither => {
                write!(f, "启用噪声整形时必须同时启用抖动")
            }
            Self::EmptyCustomShapingTaps => {
                write!(f, "自定义噪声整形反馈系数不能为空")
            }
            Self::TooManyCustomShapingTaps { count, max } => {
                write!(f, "自定义噪声整形系数数量 {count} 超过上限 {max}")
            }
            Self::NonFiniteShapingCoefficient { index, value } => {
                write!(f, "第 {index} 个噪声整形系数 {value} 不是有限数值")
            }
            Self::ExcessiveFeedbackNorm { l1_norm, max } => {
                write!(
                    f,
                    "噪声整形反馈系数 L1 范数 {l1_norm:.4} 超过稳定性上限 {max:.4}"
                )
            }
            Self::InvalidPoleRadius { radius } => {
                write!(
                    f,
                    "自定义噪声整形极点半径 {radius} 无效，需为有限数值且满足 0.0 <= r <= {MAX_POLE_RADIUS_LIMIT}"
                )
            }
            Self::ZeroBaseSeed => {
                write!(f, "伪随机抖动种子不能为 0")
            }
            Self::InvalidChannelCount { count } => {
                write!(
                    f,
                    "声道数量 {count} 无效，需位于 1 至 {MAX_CHANNEL_COUNT} 之间"
                )
            }
            Self::ZeroDecorrelationStride => {
                write!(f, "多声道去相关启用时种子步长不能为 0")
            }
            Self::InvalidHeadroomCeiling { ceiling_dbfs } => {
                write!(
                    f,
                    "削波保护峰值上限 {ceiling_dbfs} dBFS 无效，需为有限数值且位于 {MIN_HEADROOM_CEILING_DBFS} 至 {MAX_HEADROOM_CEILING_DBFS} 之间"
                )
            }
            Self::InvalidSilenceThreshold { threshold_dbfs } => {
                write!(
                    f,
                    "静音自动旁路阈值 {threshold_dbfs} dBFS 无效，需为有限数值且位于 {MIN_AUTO_BYPASS_DBFS} 至 {MAX_AUTO_BYPASS_DBFS} 之间"
                )
            }
        }
    }
}

impl Error for DitherShapingError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherValidationReport {
    pub should_apply_dither: bool,
    pub should_apply_shaping: bool,
    pub target_lsb_step: Option<f64>,
    pub target_snr_db: Option<f64>,
    pub feedback_l1_norm: f64,
    pub estimated_variance_lsb_sq: f64,
    pub effective_headroom_margin_db: f64,
}

pub fn is_standard_sample_rate(rate_hz: u32) -> bool {
    STANDARD_SAMPLE_RATES.contains(&rate_hz)
}

pub fn validate_shaping_profile(
    profile: &NoiseShapingProfile,
    sample_rate_hz: u32,
) -> Result<f64, DitherShapingError> {
    if !profile.is_enabled() {
        return Ok(0.0);
    }
    if !(SHAPING_STANDARD_MIN_HZ..=HIGH_RATE_SHAPING_LIMIT_HZ).contains(&sample_rate_hz) {
        return Err(DitherShapingError::ShapingUnsupportedSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    if let NoiseShapingProfile::Custom {
        fir_feedback,
        max_pole_radius,
    } = profile
    {
        if fir_feedback.is_empty() {
            return Err(DitherShapingError::EmptyCustomShapingTaps);
        }
        if fir_feedback.len() > MAX_CUSTOM_TAPS {
            return Err(DitherShapingError::TooManyCustomShapingTaps {
                count: fir_feedback.len(),
                max: MAX_CUSTOM_TAPS,
            });
        }
        if !max_pole_radius.is_finite()
            || *max_pole_radius < 0.0
            || *max_pole_radius > MAX_POLE_RADIUS_LIMIT
        {
            return Err(DitherShapingError::InvalidPoleRadius {
                radius: *max_pole_radius,
            });
        }
        for (index, &coeff) in fir_feedback.iter().enumerate() {
            if !coeff.is_finite() {
                return Err(DitherShapingError::NonFiniteShapingCoefficient {
                    index,
                    value: coeff,
                });
            }
        }
    }
    let l1_norm = profile.feedback_l1_norm();
    let max_norm = match profile {
        NoiseShapingProfile::LipshitzE => 9.0,
        _ => MAX_FEEDBACK_L1_NORM,
    };
    if !l1_norm.is_finite() || l1_norm > max_norm {
        return Err(DitherShapingError::ExcessiveFeedbackNorm {
            l1_norm,
            max: max_norm,
        });
    }
    Ok(l1_norm)
}

pub fn validate_prng_spec(spec: &PrngSeedSpec) -> Result<(), DitherShapingError> {
    if spec.base_seed == 0 {
        return Err(DitherShapingError::ZeroBaseSeed);
    }
    if spec.channel_count == 0 || spec.channel_count > MAX_CHANNEL_COUNT {
        return Err(DitherShapingError::InvalidChannelCount {
            count: spec.channel_count,
        });
    }
    if spec.channel_count > 1 && spec.decorrelate_channels && spec.seed_stride == 0 {
        return Err(DitherShapingError::ZeroDecorrelationStride);
    }
    Ok(())
}

pub fn validate_headroom_spec(spec: &HeadroomGuardSpec) -> Result<(), DitherShapingError> {
    if spec.enabled
        && (!spec.ceiling_dbfs.is_finite()
            || spec.ceiling_dbfs < MIN_HEADROOM_CEILING_DBFS
            || spec.ceiling_dbfs > MAX_HEADROOM_CEILING_DBFS)
    {
        return Err(DitherShapingError::InvalidHeadroomCeiling {
            ceiling_dbfs: spec.ceiling_dbfs,
        });
    }
    if spec.auto_bypass_silence
        && (!spec.silence_threshold_dbfs.is_finite()
            || spec.silence_threshold_dbfs < MIN_AUTO_BYPASS_DBFS
            || spec.silence_threshold_dbfs > MAX_AUTO_BYPASS_DBFS)
    {
        return Err(DitherShapingError::InvalidSilenceThreshold {
            threshold_dbfs: spec.silence_threshold_dbfs,
        });
    }
    Ok(())
}

pub fn validate_spec(
    spec: &DitherShapingSpec,
) -> Result<DitherValidationReport, DitherShapingError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate_hz) {
        return Err(DitherShapingError::InvalidSampleRate {
            rate_hz: spec.sample_rate_hz,
        });
    }
    if !spec.allow_non_standard_rate && !is_standard_sample_rate(spec.sample_rate_hz) {
        return Err(DitherShapingError::NonStandardSampleRate {
            rate_hz: spec.sample_rate_hz,
        });
    }

    let dither_on = spec.dither_type.is_enabled();
    let shaping_on = spec.shaping_profile.is_enabled();

    if (dither_on || shaping_on) && spec.target_format.is_floating_point() {
        return Err(DitherShapingError::UnnecessaryFloatingDither {
            target: spec.target_format,
        });
    }
    if (dither_on || shaping_on)
        && spec.source_format.is_integer_pcm()
        && spec.target_format.is_integer_pcm()
        && spec.target_format.bit_depth() >= spec.source_format.bit_depth()
    {
        return Err(DitherShapingError::UnnecessaryBitDepthExpansion {
            source_bits: spec.source_format.bit_depth(),
            target_bits: spec.target_format.bit_depth(),
        });
    }
    if dither_on && spec.previously_dithered && !spec.allow_redither {
        return Err(DitherShapingError::RedundantRedither);
    }
    if shaping_on && !dither_on {
        return Err(DitherShapingError::ShapingWithoutDither);
    }

    if dither_on {
        if !spec.amplitude_lsb.is_finite()
            || spec.amplitude_lsb < MIN_DITHER_AMPLITUDE_LSB
            || spec.amplitude_lsb > MAX_DITHER_AMPLITUDE_LSB
        {
            return Err(DitherShapingError::InvalidAmplitude {
                amplitude_lsb: spec.amplitude_lsb,
            });
        }
        validate_prng_spec(&spec.prng)?;
    } else if spec.amplitude_lsb != 0.0 {
        return Err(DitherShapingError::DisabledDitherNonZeroAmplitude {
            amplitude_lsb: spec.amplitude_lsb,
        });
    }

    let feedback_l1_norm = validate_shaping_profile(&spec.shaping_profile, spec.sample_rate_hz)?;
    validate_headroom_spec(&spec.headroom)?;

    let margin_db = if spec.headroom.enabled {
        -spec.headroom.ceiling_dbfs
    } else {
        0.0
    };

    Ok(DitherValidationReport {
        should_apply_dither: dither_on,
        should_apply_shaping: shaping_on,
        target_lsb_step: spec.target_format.lsb_step(),
        target_snr_db: spec.target_format.theoretical_snr_db(),
        feedback_l1_norm,
        estimated_variance_lsb_sq: spec
            .dither_type
            .expected_variance_lsb_sq(spec.amplitude_lsb),
        effective_headroom_margin_db: margin_db,
    })
}

pub fn should_bypass_for_peak(spec: &DitherShapingSpec, block_peak_dbfs: f64) -> bool {
    if !spec.headroom.auto_bypass_silence {
        return false;
    }
    if !block_peak_dbfs.is_finite() {
        return block_peak_dbfs.is_sign_negative();
    }
    block_peak_dbfs <= spec.headroom.silence_threshold_dbfs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn from_channel_seed(spec: &PrngSeedSpec, channel_index: usize) -> Self {
        let offset = if spec.decorrelate_channels {
            (channel_index as u64).wrapping_mul(spec.seed_stride)
        } else {
            0
        };
        Self {
            state: spec.base_seed.wrapping_add(offset),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let mantissa = self.next_u64() >> 11;
        (mantissa as f64) * INV_U64_SCALE
    }

    pub fn next_rpdf_lsb(&mut self, amplitude_lsb: f64) -> f64 {
        (self.next_unit_f64() - 0.5) * amplitude_lsb
    }

    pub fn next_tpdf_lsb(&mut self, amplitude_lsb: f64) -> f64 {
        let a = self.next_unit_f64();
        let b = self.next_unit_f64();
        (a - b) * amplitude_lsb
    }
}

pub fn dc_bias_and_variance(samples: &[f64]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let n = samples.len() as f64;
    let mean = samples.iter().sum::<f64>() / n;
    let var = samples
        .iter()
        .map(|&x| {
            let d = x - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    (mean, var)
}

#[cfg(test)]
mod tests;
