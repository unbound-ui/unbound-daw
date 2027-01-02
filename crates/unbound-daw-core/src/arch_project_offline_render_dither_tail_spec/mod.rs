use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Int32,
    Float32,
    Float64,
}

impl TargetBitDepth {
    pub fn is_integer(self) -> bool {
        matches!(self, Self::Int16 | Self::Int24 | Self::Int32)
    }

    pub fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Int32 => 32,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn lsb_step(self) -> Option<f64> {
        match self {
            Self::Int16 => Some(1.0 / 32768.0),
            Self::Int24 => Some(1.0 / 8_388_608.0),
            Self::Int32 => Some(1.0 / 2_147_483_648.0),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn max_positive_code(self) -> Option<i64> {
        match self {
            Self::Int16 => Some(32_767),
            Self::Int24 => Some(8_388_607),
            Self::Int32 => Some(2_147_483_647),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn min_negative_code(self) -> Option<i64> {
        match self {
            Self::Int16 => Some(-32_768),
            Self::Int24 => Some(-8_388_608),
            Self::Int32 => Some(-2_147_483_648),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn theoretical_snr_db(self) -> f64 {
        match self {
            Self::Int16 => 6.0206 * 16.0 + 1.7609,
            Self::Int24 => 6.0206 * 24.0 + 1.7609,
            Self::Int32 => 6.0206 * 32.0 + 1.7609,
            Self::Float32 => 152.8,
            Self::Float64 => 318.0,
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::Int16 => "int16",
            Self::Int24 => "int24",
            Self::Int32 => "int32",
            Self::Float32 => "float32",
            Self::Float64 => "float64",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherMode {
    None,
    Rpdf,
    Tpdf,
    GaussianApprox,
}

impl DitherMode {
    pub fn requires_prng(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn default_amplitude_lsb(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Rpdf => 0.5,
            Self::Tpdf => 1.0,
            Self::GaussianApprox => 0.5,
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rpdf => "rpdf",
            Self::Tpdf => "tpdf",
            Self::GaussianApprox => "gaussian_approx",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingProfile {
    Flat,
    FirstOrder,
    SecondOrder,
    PsychoacousticEwm,
    Custom,
}

impl NoiseShapingProfile {
    pub fn filter_order(self, custom_len: usize) -> usize {
        match self {
            Self::Flat => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::PsychoacousticEwm => 3,
            Self::Custom => custom_len,
        }
    }

    pub fn coefficients<'a>(self, custom: &'a [f64]) -> &'a [f64] {
        match self {
            Self::Flat => &[],
            Self::FirstOrder => &[1.0],
            Self::SecondOrder => &[2.0, -1.0],
            Self::PsychoacousticEwm => &[1.623, -0.982, 0.109],
            Self::Custom => custom,
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::FirstOrder => "first_order",
            Self::SecondOrder => "second_order",
            Self::PsychoacousticEwm => "psychoacoustic_ewm",
            Self::Custom => "custom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipMode {
    HardClamp,
    SoftSaturation,
}

impl ClipMode {
    pub fn code_name(self) -> &'static str {
        match self {
            Self::HardClamp => "hard_clamp",
            Self::SoftSaturation => "soft_saturation",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum TailPolicy {
    StrictRegionEnd,
    FixedTailMs {
        tail_ms: f64,
        fade_out_ms: f64,
    },
    AutoThresholdSilence {
        threshold_dbfs: f64,
        hold_silence_ms: f64,
        fade_out_ms: f64,
    },
    AutoThresholdWithHardCap {
        threshold_dbfs: f64,
        hold_silence_ms: f64,
        fade_out_ms: f64,
        max_tail_ms: f64,
    },
}

impl TailPolicy {
    pub fn code_name(&self) -> &'static str {
        match self {
            Self::StrictRegionEnd => "strict_region_end",
            Self::FixedTailMs { .. } => "fixed_tail_ms",
            Self::AutoThresholdSilence { .. } => "auto_threshold_silence",
            Self::AutoThresholdWithHardCap { .. } => "auto_threshold_with_hard_cap",
        }
    }

    pub fn fade_out_ms(&self) -> f64 {
        match self {
            Self::StrictRegionEnd => 0.0,
            Self::FixedTailMs { fade_out_ms, .. }
            | Self::AutoThresholdSilence { fade_out_ms, .. }
            | Self::AutoThresholdWithHardCap { fade_out_ms, .. } => *fade_out_ms,
        }
    }

    pub fn threshold_dbfs(&self) -> Option<f64> {
        match self {
            Self::AutoThresholdSilence { threshold_dbfs, .. }
            | Self::AutoThresholdWithHardCap { threshold_dbfs, .. } => Some(*threshold_dbfs),
            Self::StrictRegionEnd | Self::FixedTailMs { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailPhase {
    ActiveRegion,
    ScanningTail,
    SilenceConfirmed,
    FadingOut,
    Truncated,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelDitherOverride {
    pub dither_enabled: bool,
    pub shaping_enabled: bool,
    pub amplitude_scale: f64,
}

impl Default for ChannelDitherOverride {
    fn default() -> Self {
        Self {
            dither_enabled: true,
            shaping_enabled: true,
            amplitude_scale: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfflineRenderDitherTailSpec {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub block_size_frames: u32,
    pub region_end_frame: u64,
    pub target_bit_depth: TargetBitDepth,
    pub dither_mode: DitherMode,
    pub dither_amplitude_lsb: f64,
    pub noise_shaping: NoiseShapingProfile,
    pub custom_shaping_coeffs: Vec<f64>,
    pub tail_policy: TailPolicy,
    pub clip_mode: ClipMode,
    pub channel_linked_tail: bool,
    pub seed: u64,
    pub channel_overrides: BTreeMap<u16, ChannelDitherOverride>,
    pub bypass_channels: BTreeSet<u16>,
}

impl Default for OfflineRenderDitherTailSpec {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            channel_count: 2,
            block_size_frames: 512,
            region_end_frame: 48_000,
            target_bit_depth: TargetBitDepth::Int24,
            dither_mode: DitherMode::Tpdf,
            dither_amplitude_lsb: 1.0,
            noise_shaping: NoiseShapingProfile::SecondOrder,
            custom_shaping_coeffs: Vec::new(),
            tail_policy: TailPolicy::AutoThresholdWithHardCap {
                threshold_dbfs: -90.0,
                hold_silence_ms: 200.0,
                fade_out_ms: 10.0,
                max_tail_ms: 5_000.0,
            },
            clip_mode: ClipMode::HardClamp,
            channel_linked_tail: true,
            seed: 0x9E37_79B9_7F4A_7C15,
            channel_overrides: BTreeMap::new(),
            bypass_channels: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: u16,
    },
    InvalidBlockSize {
        block_size_frames: u32,
    },
    InvalidDitherAmplitude {
        amplitude_lsb: f64,
    },
    DitherOnFloatTarget {
        target_bit_depth: TargetBitDepth,
    },
    ShapingWithoutIntegerTarget {
        target_bit_depth: TargetBitDepth,
    },
    EmptyCustomShapingCoefficients,
    CustomShapingTooLong {
        len: usize,
        max_len: usize,
    },
    NonFiniteShapingCoefficient {
        index: usize,
        value: f64,
    },
    UnstableShapingCoefficients {
        abs_sum: f64,
        max_abs_sum: f64,
    },
    InvalidTailThreshold {
        threshold_dbfs: f64,
    },
    InvalidTailDuration {
        field: &'static str,
        value_ms: f64,
    },
    FadeLongerThanTail {
        fade_out_ms: f64,
        tail_ms: f64,
    },
    ChannelIndexOutOfRange {
        channel_index: u16,
        channel_count: u16,
    },
    InvalidOverrideScale {
        channel_index: u16,
        amplitude_scale: f64,
    },
    InvalidInputFrameLayout {
        required_channels: usize,
        actual_channels: usize,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 8000..=384000 Hz"
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "声道数无效：{channel_count}，允许范围为 1..=64")
            }
            Self::InvalidBlockSize { block_size_frames } => {
                write!(
                    f,
                    "块大小无效：{block_size_frames} 帧，允许范围为 16..=65536"
                )
            }
            Self::InvalidDitherAmplitude { amplitude_lsb } => {
                write!(
                    f,
                    "抖动幅度无效：{amplitude_lsb} LSB，必须为有限值且在 0.0..=4.0 之间"
                )
            }
            Self::DitherOnFloatTarget { target_bit_depth } => {
                write!(
                    f,
                    "浮点目标位深 {} 不允许启用非零抖动",
                    target_bit_depth.code_name()
                )
            }
            Self::ShapingWithoutIntegerTarget { target_bit_depth } => {
                write!(
                    f,
                    "浮点目标位深 {} 不允许启用噪声整形",
                    target_bit_depth.code_name()
                )
            }
            Self::EmptyCustomShapingCoefficients => {
                write!(f, "自定义噪声整形系数不能为空")
            }
            Self::CustomShapingTooLong { len, max_len } => {
                write!(f, "自定义噪声整形系数过长：{len}，最大允许 {max_len}")
            }
            Self::NonFiniteShapingCoefficient { index, value } => {
                write!(f, "自定义噪声整形系数[{index}]不是有限数值：{value}")
            }
            Self::UnstableShapingCoefficients {
                abs_sum,
                max_abs_sum,
            } => {
                write!(
                    f,
                    "自定义噪声整形系数绝对值之和 {abs_sum:.4} 超出稳定上限 {max_abs_sum:.4}"
                )
            }
            Self::InvalidTailThreshold { threshold_dbfs } => {
                write!(
                    f,
                    "尾音静音阈值无效：{threshold_dbfs} dBFS，允许范围为 -144.0..=-12.0"
                )
            }
            Self::InvalidTailDuration { field, value_ms } => {
                write!(f, "尾音参数 {field} 无效：{value_ms} ms，必须为有限且非负")
            }
            Self::FadeLongerThanTail {
                fade_out_ms,
                tail_ms,
            } => {
                write!(
                    f,
                    "淡出时长 {fade_out_ms} ms 不能大于尾音总时长 {tail_ms} ms"
                )
            }
            Self::ChannelIndexOutOfRange {
                channel_index,
                channel_count,
            } => {
                write!(
                    f,
                    "声道索引 {channel_index} 超出范围（总声道数 {channel_count}）"
                )
            }
            Self::InvalidOverrideScale {
                channel_index,
                amplitude_scale,
            } => {
                write!(
                    f,
                    "声道 {channel_index} 的抖动缩放系数无效：{amplitude_scale}，必须为有限值且在 0.0..=4.0 之间"
                )
            }
            Self::InvalidInputFrameLayout {
                required_channels,
                actual_channels,
            } => {
                write!(
                    f,
                    "输入音频块声道数不匹配：期望 {required_channels}，实际 {actual_channels}"
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderPlan {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub block_size_frames: u32,
    pub region_end_frame: u64,
    pub max_tail_frames: u64,
    pub hold_silence_frames: u64,
    pub fade_out_frames: u64,
    pub effective_dither_channels: Vec<u16>,
    pub effective_shaping_channels: Vec<u16>,
    pub bypassed_channels: Vec<u16>,
}

impl OfflineRenderDitherTailSpec {
    pub fn max_custom_shaping_order() -> usize {
        16
    }

    pub fn max_custom_shaping_abs_sum() -> f64 {
        4.0
    }

    pub fn ms_to_frames(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let frames = (ms * f64::from(self.sample_rate_hz) / 1000.0).ceil();
        if frames <= 0.0 { 0 } else { frames as u64 }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(SpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(1..=64).contains(&self.channel_count) {
            return Err(SpecError::InvalidChannelCount {
                channel_count: self.channel_count,
            });
        }
        if !(16..=65_536).contains(&self.block_size_frames) {
            return Err(SpecError::InvalidBlockSize {
                block_size_frames: self.block_size_frames,
            });
        }
        if !self.dither_amplitude_lsb.is_finite()
            || self.dither_amplitude_lsb < 0.0
            || self.dither_amplitude_lsb > 4.0
        {
            return Err(SpecError::InvalidDitherAmplitude {
                amplitude_lsb: self.dither_amplitude_lsb,
            });
        }
        if !self.target_bit_depth.is_integer() {
            if self.dither_mode != DitherMode::None && self.dither_amplitude_lsb > 0.0 {
                return Err(SpecError::DitherOnFloatTarget {
                    target_bit_depth: self.target_bit_depth,
                });
            }
            if self.noise_shaping != NoiseShapingProfile::Flat {
                return Err(SpecError::ShapingWithoutIntegerTarget {
                    target_bit_depth: self.target_bit_depth,
                });
            }
        }
        if self.noise_shaping == NoiseShapingProfile::Custom {
            if self.custom_shaping_coeffs.is_empty() {
                return Err(SpecError::EmptyCustomShapingCoefficients);
            }
            let max_len = Self::max_custom_shaping_order();
            if self.custom_shaping_coeffs.len() > max_len {
                return Err(SpecError::CustomShapingTooLong {
                    len: self.custom_shaping_coeffs.len(),
                    max_len,
                });
            }
            let mut abs_sum = 0.0;
            for (index, &value) in self.custom_shaping_coeffs.iter().enumerate() {
                if !value.is_finite() {
                    return Err(SpecError::NonFiniteShapingCoefficient { index, value });
                }
                abs_sum += value.abs();
            }
            let max_abs_sum = Self::max_custom_shaping_abs_sum();
            if abs_sum > max_abs_sum {
                return Err(SpecError::UnstableShapingCoefficients {
                    abs_sum,
                    max_abs_sum,
                });
            }
        }
        self.validate_tail_policy()?;
        for &channel_index in &self.bypass_channels {
            if channel_index >= self.channel_count {
                return Err(SpecError::ChannelIndexOutOfRange {
                    channel_index,
                    channel_count: self.channel_count,
                });
            }
        }
        for (&channel_index, override_cfg) in &self.channel_overrides {
            if channel_index >= self.channel_count {
                return Err(SpecError::ChannelIndexOutOfRange {
                    channel_index,
                    channel_count: self.channel_count,
                });
            }
            if !override_cfg.amplitude_scale.is_finite()
                || override_cfg.amplitude_scale < 0.0
                || override_cfg.amplitude_scale > 4.0
            {
                return Err(SpecError::InvalidOverrideScale {
                    channel_index,
                    amplitude_scale: override_cfg.amplitude_scale,
                });
            }
        }
        Ok(())
    }

    fn validate_tail_policy(&self) -> Result<(), SpecError> {
        match self.tail_policy {
            TailPolicy::StrictRegionEnd => Ok(()),
            TailPolicy::FixedTailMs {
                tail_ms,
                fade_out_ms,
            } => {
                validate_duration("tail_ms", tail_ms)?;
                validate_duration("fade_out_ms", fade_out_ms)?;
                if fade_out_ms > tail_ms {
                    return Err(SpecError::FadeLongerThanTail {
                        fade_out_ms,
                        tail_ms,
                    });
                }
                Ok(())
            }
            TailPolicy::AutoThresholdSilence {
                threshold_dbfs,
                hold_silence_ms,
                fade_out_ms,
            } => {
                validate_threshold(threshold_dbfs)?;
                validate_duration("hold_silence_ms", hold_silence_ms)?;
                validate_duration("fade_out_ms", fade_out_ms)?;
                Ok(())
            }
            TailPolicy::AutoThresholdWithHardCap {
                threshold_dbfs,
                hold_silence_ms,
                fade_out_ms,
                max_tail_ms,
            } => {
                validate_threshold(threshold_dbfs)?;
                validate_duration("hold_silence_ms", hold_silence_ms)?;
                validate_duration("fade_out_ms", fade_out_ms)?;
                validate_duration("max_tail_ms", max_tail_ms)?;
                if fade_out_ms > max_tail_ms {
                    return Err(SpecError::FadeLongerThanTail {
                        fade_out_ms,
                        tail_ms: max_tail_ms,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn build_plan(&self) -> Result<RenderPlan, SpecError> {
        self.validate()?;
        let (max_tail_frames, hold_silence_frames, fade_out_frames) = match self.tail_policy {
            TailPolicy::StrictRegionEnd => (0, 0, 0),
            TailPolicy::FixedTailMs {
                tail_ms,
                fade_out_ms,
            } => (
                self.ms_to_frames(tail_ms),
                0,
                self.ms_to_frames(fade_out_ms),
            ),
            TailPolicy::AutoThresholdSilence {
                hold_silence_ms,
                fade_out_ms,
                ..
            } => (
                u64::MAX,
                self.ms_to_frames(hold_silence_ms),
                self.ms_to_frames(fade_out_ms),
            ),
            TailPolicy::AutoThresholdWithHardCap {
                hold_silence_ms,
                fade_out_ms,
                max_tail_ms,
                ..
            } => (
                self.ms_to_frames(max_tail_ms),
                self.ms_to_frames(hold_silence_ms),
                self.ms_to_frames(fade_out_ms),
            ),
        };
        let mut effective_dither_channels = Vec::new();
        let mut effective_shaping_channels = Vec::new();
        let mut bypassed_channels = Vec::new();
        for ch in 0..self.channel_count {
            if self.bypass_channels.contains(&ch) {
                bypassed_channels.push(ch);
                continue;
            }
            let cfg = match self.channel_overrides.get(&ch) {
                Some(&c) => c,
                None => ChannelDitherOverride::default(),
            };
            if self.target_bit_depth.is_integer()
                && self.dither_mode != DitherMode::None
                && self.dither_amplitude_lsb > 0.0
                && cfg.dither_enabled
                && cfg.amplitude_scale > 0.0
            {
                effective_dither_channels.push(ch);
            }
            if self.target_bit_depth.is_integer()
                && self.noise_shaping != NoiseShapingProfile::Flat
                && cfg.shaping_enabled
            {
                effective_shaping_channels.push(ch);
            }
        }
        Ok(RenderPlan {
            sample_rate_hz: self.sample_rate_hz,
            channel_count: self.channel_count,
            block_size_frames: self.block_size_frames,
            region_end_frame: self.region_end_frame,
            max_tail_frames,
            hold_silence_frames,
            fade_out_frames,
            effective_dither_channels,
            effective_shaping_channels,
            bypassed_channels,
        })
    }

    pub fn digest_snapshot(&self) -> String {
        let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
        let feed_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01B3);
            }
        };
        feed_bytes(&mut hash, &self.sample_rate_hz.to_le_bytes());
        feed_bytes(&mut hash, &self.channel_count.to_le_bytes());
        feed_bytes(&mut hash, &self.block_size_frames.to_le_bytes());
        feed_bytes(&mut hash, &self.region_end_frame.to_le_bytes());
        feed_bytes(&mut hash, self.target_bit_depth.code_name().as_bytes());
        feed_bytes(&mut hash, self.dither_mode.code_name().as_bytes());
        feed_bytes(
            &mut hash,
            &self.dither_amplitude_lsb.to_bits().to_le_bytes(),
        );
        feed_bytes(&mut hash, self.noise_shaping.code_name().as_bytes());
        for coeff in &self.custom_shaping_coeffs {
            feed_bytes(&mut hash, &coeff.to_bits().to_le_bytes());
        }
        feed_bytes(&mut hash, self.tail_policy.code_name().as_bytes());
        feed_bytes(&mut hash, self.clip_mode.code_name().as_bytes());
        feed_bytes(&mut hash, &[u8::from(self.channel_linked_tail)]);
        feed_bytes(&mut hash, &self.seed.to_le_bytes());
        for ch in &self.bypass_channels {
            feed_bytes(&mut hash, &ch.to_le_bytes());
        }
        for (ch, cfg) in &self.channel_overrides {
            feed_bytes(&mut hash, &ch.to_le_bytes());
            feed_bytes(&mut hash, &[u8::from(cfg.dither_enabled)]);
            feed_bytes(&mut hash, &[u8::from(cfg.shaping_enabled)]);
            feed_bytes(&mut hash, &cfg.amplitude_scale.to_bits().to_le_bytes());
        }
        format!("fnv1a64:{hash:016x}")
    }
}

fn validate_threshold(threshold_dbfs: f64) -> Result<(), SpecError> {
    if !threshold_dbfs.is_finite() || !(-144.0..=-12.0).contains(&threshold_dbfs) {
        return Err(SpecError::InvalidTailThreshold { threshold_dbfs });
    }
    Ok(())
}

fn validate_duration(field: &'static str, value_ms: f64) -> Result<(), SpecError> {
    if !value_ms.is_finite() || value_ms < 0.0 {
        return Err(SpecError::InvalidTailDuration { field, value_ms });
    }
    Ok(())
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    let abs = amplitude.abs();
    if !abs.is_finite() || abs <= 1e-12 {
        -240.0
    } else {
        20.0 * abs.log10()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        let initialized = if seed == 0 {
            0xA076_1D64_78BD_642F
        } else {
            seed
        };
        Self { state: initialized }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let top53 = self.next_u64() >> 11;
        (top53 as f64) / ((1_u64 << 53) as f64)
    }

    pub fn next_bipolar_f64(&mut self) -> f64 {
        self.next_unit_f64() * 2.0 - 1.0
    }

    pub fn sample_offset(&mut self, mode: DitherMode, amplitude_lsb: f64) -> f64 {
        if amplitude_lsb <= 0.0 || !amplitude_lsb.is_finite() {
            return 0.0;
        }
        match mode {
            DitherMode::None => 0.0,
            DitherMode::Rpdf => self.next_bipolar_f64() * amplitude_lsb,
            DitherMode::Tpdf => {
                let a = self.next_unit_f64();
                let b = self.next_unit_f64();
                (a - b) * amplitude_lsb
            }
            DitherMode::GaussianApprox => {
                let mut sum = 0.0;
                for _ in 0..6 {
                    sum += self.next_unit_f64();
                }
                ((sum - 3.0) / 1.5) * amplitude_lsb
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoiseShaperState {
    history: Vec<f64>,
    write_pos: usize,
}

impl NoiseShaperState {
    pub fn new(order: usize) -> Self {
        Self {
            history: vec![0.0; order],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history.fill(0.0);
        self.write_pos = 0;
    }

    pub fn feedback(&self, coeffs: &[f64]) -> f64 {
        if self.history.is_empty() || coeffs.is_empty() {
            return 0.0;
        }
        let len = self.history.len();
        let mut acc = 0.0;
        for (k, &coeff) in coeffs.iter().enumerate() {
            let idx = (self.write_pos + len - 1 - (k % len)) % len;
            acc += coeff * self.history[idx];
        }
        acc
    }

    pub fn push_error(&mut self, err: f64) {
        if self.history.is_empty() {
            return;
        }
        let sanitized = if err.is_finite() { err } else { 0.0 };
        self.history[self.write_pos] = sanitized;
        self.write_pos = (self.write_pos + 1) % self.history.len();
    }

    pub fn history_snapshot(&self) -> &[f64] {
        &self.history
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TailDetector {
    region_end_frame: u64,
    threshold_linear: f64,
    hold_silence_frames: u64,
    fade_out_frames: u64,
    max_tail_frames: u64,
    policy_kind: TailPolicy,
    phase: TailPhase,
    current_frame: u64,
    consecutive_silence_frames: u64,
    fade_progress_frames: u64,
    truncated_at_frame: Option<u64>,
}

impl TailDetector {
    pub fn from_plan(spec: &OfflineRenderDitherTailSpec, plan: &RenderPlan) -> Self {
        let threshold_linear = match spec.tail_policy.threshold_dbfs() {
            Some(db) => dbfs_to_linear(db),
            None => 0.0,
        };
        Self {
            region_end_frame: plan.region_end_frame,
            threshold_linear,
            hold_silence_frames: plan.hold_silence_frames,
            fade_out_frames: plan.fade_out_frames,
            max_tail_frames: plan.max_tail_frames,
            policy_kind: spec.tail_policy,
            phase: TailPhase::ActiveRegion,
            current_frame: 0,
            consecutive_silence_frames: 0,
            fade_progress_frames: 0,
            truncated_at_frame: None,
        }
    }

    pub fn phase(&self) -> TailPhase {
        self.phase
    }

    pub fn truncated_at_frame(&self) -> Option<u64> {
        self.truncated_at_frame
    }

    pub fn step_frame(&mut self, frame_peak: f64) -> Option<f64> {
        if self.phase == TailPhase::Truncated {
            return None;
        }
        let frame_idx = self.current_frame;
        self.current_frame = self.current_frame.saturating_add(1);

        if frame_idx < self.region_end_frame {
            self.phase = TailPhase::ActiveRegion;
            return Some(1.0);
        }

        let tail_elapsed = frame_idx.saturating_sub(self.region_end_frame);
        match self.policy_kind {
            TailPolicy::StrictRegionEnd => {
                self.phase = TailPhase::Truncated;
                self.truncated_at_frame = Some(frame_idx);
                None
            }
            TailPolicy::FixedTailMs { .. } => {
                if tail_elapsed >= self.max_tail_frames {
                    self.phase = TailPhase::Truncated;
                    self.truncated_at_frame = Some(frame_idx);
                    return None;
                }
                let remaining = self.max_tail_frames.saturating_sub(tail_elapsed);
                if self.fade_out_frames > 0 && remaining <= self.fade_out_frames {
                    self.phase = TailPhase::FadingOut;
                    let gain = (remaining as f64) / (self.fade_out_frames as f64);
                    Some(gain.clamp(0.0, 1.0))
                } else {
                    self.phase = TailPhase::ScanningTail;
                    Some(1.0)
                }
            }
            TailPolicy::AutoThresholdSilence { .. }
            | TailPolicy::AutoThresholdWithHardCap { .. } => {
                let is_capped =
                    self.max_tail_frames != u64::MAX && tail_elapsed >= self.max_tail_frames;
                if is_capped {
                    self.phase = TailPhase::Truncated;
                    self.truncated_at_frame = Some(frame_idx);
                    return None;
                }

                if self.phase == TailPhase::FadingOut {
                    return self.advance_fade(frame_idx);
                }

                let abs_peak = if frame_peak.is_finite() {
                    frame_peak.abs()
                } else {
                    1.0
                };
                if abs_peak <= self.threshold_linear {
                    self.consecutive_silence_frames =
                        self.consecutive_silence_frames.saturating_add(1);
                } else {
                    self.consecutive_silence_frames = 0;
                    self.phase = TailPhase::ScanningTail;
                }

                let cap_fade_start = self.max_tail_frames != u64::MAX
                    && self.fade_out_frames > 0
                    && self.max_tail_frames.saturating_sub(tail_elapsed) <= self.fade_out_frames;

                if self.consecutive_silence_frames >= self.hold_silence_frames || cap_fade_start {
                    self.phase = TailPhase::SilenceConfirmed;
                    if self.fade_out_frames == 0 {
                        self.phase = TailPhase::Truncated;
                        self.truncated_at_frame = Some(frame_idx);
                        None
                    } else {
                        self.phase = TailPhase::FadingOut;
                        self.fade_progress_frames = 0;
                        self.advance_fade(frame_idx)
                    }
                } else {
                    self.phase = TailPhase::ScanningTail;
                    Some(1.0)
                }
            }
        }
    }

    fn advance_fade(&mut self, frame_idx: u64) -> Option<f64> {
        if self.fade_progress_frames >= self.fade_out_frames {
            self.phase = TailPhase::Truncated;
            self.truncated_at_frame = Some(frame_idx);
            return None;
        }
        let remaining = self
            .fade_out_frames
            .saturating_sub(self.fade_progress_frames);
        self.fade_progress_frames = self.fade_progress_frames.saturating_add(1);
        let gain = (remaining as f64) / (self.fade_out_frames as f64);
        Some(gain.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderBlockResult {
    pub frames_written: usize,
    pub channels: Vec<Vec<f64>>,
    pub clipped_samples: u64,
    pub peak_abs: f64,
    pub sum_squares: f64,
    pub fade_frames_applied: u64,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderSummary {
    pub total_frames_written: u64,
    pub region_frames: u64,
    pub tail_frames_written: u64,
    pub clipped_samples: u64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub fade_frames_applied: u64,
    pub final_phase: TailPhase,
    pub truncated_at_frame: Option<u64>,
    pub dither_applied_samples: u64,
    pub shaping_applied_samples: u64,
    pub spec_digest: String,
    pub output_checksum: u64,
}

#[derive(Clone, Debug)]
pub struct OfflineRenderEngine {
    spec: OfflineRenderDitherTailSpec,
    plan: RenderPlan,
    prngs: Vec<DeterministicPrng>,
    shapers: Vec<NoiseShaperState>,
    tail_detector: TailDetector,
    total_frames_written: u64,
    clipped_samples: u64,
    peak_abs: f64,
    sum_squares: f64,
    total_samples: u64,
    fade_frames_applied: u64,
    dither_applied_samples: u64,
    shaping_applied_samples: u64,
    output_checksum: u64,
}

impl OfflineRenderEngine {
    pub fn new(spec: OfflineRenderDitherTailSpec) -> Result<Self, SpecError> {
        let plan = spec.build_plan()?;
        let coeffs_len = spec
            .noise_shaping
            .filter_order(spec.custom_shaping_coeffs.len());
        let mut prngs = Vec::with_capacity(usize::from(spec.channel_count));
        let mut shapers = Vec::with_capacity(usize::from(spec.channel_count));
        for ch in 0..spec.channel_count {
            let mixed_seed = spec
                .seed
                .wrapping_add(u64::from(ch).wrapping_mul(0xD6E8_FEB8_6659_FD93));
            prngs.push(DeterministicPrng::new(mixed_seed));
            shapers.push(NoiseShaperState::new(coeffs_len));
        }
        let tail_detector = TailDetector::from_plan(&spec, &plan);
        Ok(Self {
            spec,
            plan,
            prngs,
            shapers,
            tail_detector,
            total_frames_written: 0,
            clipped_samples: 0,
            peak_abs: 0.0,
            sum_squares: 0.0,
            total_samples: 0,
            fade_frames_applied: 0,
            dither_applied_samples: 0,
            shaping_applied_samples: 0,
            output_checksum: 0xCBF2_9CE4_8422_2325,
        })
    }

    pub fn plan(&self) -> &RenderPlan {
        &self.plan
    }

    pub fn is_truncated(&self) -> bool {
        self.tail_detector.phase() == TailPhase::Truncated
    }

    pub fn process_block(&mut self, input: &[Vec<f64>]) -> Result<RenderBlockResult, SpecError> {
        let required_channels = usize::from(self.spec.channel_count);
        if input.len() != required_channels {
            return Err(SpecError::InvalidInputFrameLayout {
                required_channels,
                actual_channels: input.len(),
            });
        }
        let frame_count = match input.first() {
            Some(ch) => ch.len(),
            None => 0,
        };
        let mut output_channels = vec![Vec::with_capacity(frame_count); required_channels];
        let mut block_clipped = 0_u64;
        let mut block_peak = 0.0_f64;
        let mut block_sum_sq = 0.0_f64;
        let mut block_fade_frames = 0_u64;
        let mut truncated = false;
        let mut frames_written = 0_usize;

        for frame_idx in 0..frame_count {
            let mut frame_peak = 0.0_f64;
            if self.spec.channel_linked_tail {
                for ch_buf in input.iter().take(required_channels) {
                    if let Some(&s) = ch_buf.get(frame_idx) {
                        let a = if s.is_finite() { s.abs() } else { 1.0 };
                        if a > frame_peak {
                            frame_peak = a;
                        }
                    }
                }
            } else if let Some(&s) = input.first().and_then(|c| c.get(frame_idx)) {
                frame_peak = if s.is_finite() { s.abs() } else { 1.0 };
            }

            let Some(tail_gain) = self.tail_detector.step_frame(frame_peak) else {
                truncated = true;
                break;
            };
            if self.tail_detector.phase() == TailPhase::FadingOut {
                block_fade_frames = block_fade_frames.saturating_add(1);
                self.fade_frames_applied = self.fade_frames_applied.saturating_add(1);
            }

            for ch in 0..required_channels {
                let raw = match input[ch].get(frame_idx) {
                    Some(&v) => v,
                    None => 0.0,
                };
                let finite_raw = if raw.is_finite() { raw } else { 0.0 };
                let faded = finite_raw * tail_gain;
                let (processed, clipped) = self.quantize_sample(ch, faded);
                if clipped {
                    block_clipped = block_clipped.saturating_add(1);
                    self.clipped_samples = self.clipped_samples.saturating_add(1);
                }
                let abs_val = processed.abs();
                if abs_val > block_peak {
                    block_peak = abs_val;
                }
                if abs_val > self.peak_abs {
                    self.peak_abs = abs_val;
                }
                block_sum_sq += processed * processed;
                self.sum_squares += processed * processed;
                self.total_samples = self.total_samples.saturating_add(1);
                for b in processed.to_bits().to_le_bytes() {
                    self.output_checksum ^= u64::from(b);
                    self.output_checksum = self.output_checksum.wrapping_mul(0x0100_0000_01B3);
                }
                output_channels[ch].push(processed);
            }

            frames_written = frames_written.saturating_add(1);
            self.total_frames_written = self.total_frames_written.saturating_add(1);
        }

        if self.tail_detector.phase() == TailPhase::Truncated {
            truncated = true;
        }

        Ok(RenderBlockResult {
            frames_written,
            channels: output_channels,
            clipped_samples: block_clipped,
            peak_abs: block_peak,
            sum_squares: block_sum_sq,
            fade_frames_applied: block_fade_frames,
            truncated,
        })
    }

    fn quantize_sample(&mut self, ch: usize, sample: f64) -> (f64, bool) {
        let coeffs = self
            .spec
            .noise_shaping
            .coefficients(&self.spec.custom_shaping_coeffs);
        let ch_u16 = ch as u16;
        let is_bypassed = self.spec.bypass_channels.contains(&ch_u16);
        let override_cfg = match self.spec.channel_overrides.get(&ch_u16) {
            Some(&c) => c,
            None => ChannelDitherOverride::default(),
        };

        let (shaped_input, clipped) = self.apply_clip(sample);

        let Some(lsb) = self.spec.target_bit_depth.lsb_step() else {
            return match self.spec.target_bit_depth {
                TargetBitDepth::Float32 => ((shaped_input as f32) as f64, clipped),
                _ => (shaped_input, clipped),
            };
        };

        let shaping_active = !is_bypassed
            && self.spec.noise_shaping != NoiseShapingProfile::Flat
            && override_cfg.shaping_enabled
            && !coeffs.is_empty();
        let feedback = if shaping_active {
            self.shaping_applied_samples = self.shaping_applied_samples.saturating_add(1);
            self.shapers[ch].feedback(coeffs)
        } else {
            0.0
        };

        let dither_active = !is_bypassed
            && self.spec.dither_mode != DitherMode::None
            && self.spec.dither_amplitude_lsb > 0.0
            && override_cfg.dither_enabled
            && override_cfg.amplitude_scale > 0.0;
        let dither_offset = if dither_active {
            self.dither_applied_samples = self.dither_applied_samples.saturating_add(1);
            let amp = self.spec.dither_amplitude_lsb * override_cfg.amplitude_scale;
            self.prngs[ch].sample_offset(self.spec.dither_mode, amp) * lsb
        } else {
            0.0
        };

        let pre_quant = shaped_input + feedback + dither_offset;
        let scaled = pre_quant / lsb;
        let rounded = scaled.round();

        let min_code = match self.spec.target_bit_depth.min_negative_code() {
            Some(v) => v,
            None => i64::MIN,
        };
        let max_code = match self.spec.target_bit_depth.max_positive_code() {
            Some(v) => v,
            None => i64::MAX,
        };
        let mut final_clipped = clipped;
        let clamped_code = if rounded < (min_code as f64) {
            final_clipped = true;
            min_code
        } else if rounded > (max_code as f64) {
            final_clipped = true;
            max_code
        } else {
            rounded as i64
        };

        let quantized = (clamped_code as f64) * lsb;
        if shaping_active {
            let err = pre_quant - quantized;
            self.shapers[ch].push_error(err);
        }
        (quantized, final_clipped)
    }

    fn apply_clip(&self, sample: f64) -> (f64, bool) {
        match self.spec.clip_mode {
            ClipMode::HardClamp => {
                if sample > 1.0 {
                    (1.0, true)
                } else if sample < -1.0 {
                    (-1.0, true)
                } else {
                    (sample, false)
                }
            }
            ClipMode::SoftSaturation => {
                let saturated = sample.tanh();
                let was_over = sample.abs() > 1.0;
                (saturated, was_over)
            }
        }
    }

    pub fn finalize(&self) -> RenderSummary {
        let region_frames = self.total_frames_written.min(self.spec.region_end_frame);
        let tail_frames_written = self
            .total_frames_written
            .saturating_sub(self.spec.region_end_frame);
        let rms_linear = if self.total_samples == 0 {
            0.0
        } else {
            (self.sum_squares / (self.total_samples as f64)).sqrt()
        };
        RenderSummary {
            total_frames_written: self.total_frames_written,
            region_frames,
            tail_frames_written,
            clipped_samples: self.clipped_samples,
            peak_dbfs: linear_to_dbfs(self.peak_abs),
            rms_dbfs: linear_to_dbfs(rms_linear),
            fade_frames_applied: self.fade_frames_applied,
            final_phase: self.tail_detector.phase(),
            truncated_at_frame: self.tail_detector.truncated_at_frame(),
            dither_applied_samples: self.dither_applied_samples,
            shaping_applied_samples: self.shaping_applied_samples,
            spec_digest: self.spec.digest_snapshot(),
            output_checksum: self.output_checksum,
        }
    }
}

#[cfg(test)]
mod tests;
