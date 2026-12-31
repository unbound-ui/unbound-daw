use core::fmt;

#[cfg(test)]
mod tests;

pub const MAX_SHAPING_CHANNELS: usize = 8;
pub const MAX_ERROR_ORDER: usize = 3;
pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-30;
pub const ERROR_FEEDBACK_CLAMP_LSB: f64 = 1.5;
pub const DEFAULT_MASTERING_SEED: u64 = 0x51A7_E0D1_74E5_9C3B;
pub const CHANNEL_SEED_STRIDE: u64 = 0xD1B5_4A32_D192_ED03;
pub const SPLITMIX_ZERO_SEED_FALLBACK: u64 = 0x9E37_79B9_7F4A_7C15;
pub const PCM16_MAX: i32 = 32_767;
pub const PCM16_MIN: i32 = -32_768;
pub const PCM24_MAX: i32 = 8_388_607;
pub const PCM24_MIN: i32 = -8_388_608;
pub const PCM16_FULL_SCALE: f64 = 32_767.0;
pub const PCM24_FULL_SCALE: f64 = 8_388_607.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_DITHER_AMPLITUDE_LSB: f64 = 1.0;
pub const MAX_DITHER_AMPLITUDE_LSB: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherError {
    InvalidChannelCount { channels: usize },
    InvalidSampleRate,
    InvalidDitherAmplitude,
    InvalidBitDepth { bit_depth: u16 },
    ChannelIndexOutOfRange { channel: usize, channels: usize },
    BufferLengthMismatch { input_len: usize, output_len: usize },
    StereoRequiresAtLeastTwoChannels { channels: usize },
}

impl fmt::Display for DitherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数 {channels} 超出允许范围（必须为 1 至 {MAX_SHAPING_CHANNELS}）"
                )
            }
            Self::InvalidSampleRate => {
                write!(
                    f,
                    "采样率无效或超出支持范围（必须为有限数值且介于 8000 Hz 至 384000 Hz）"
                )
            }
            Self::InvalidDitherAmplitude => {
                write!(f, "抖动幅度无效（必须为有限数值且介于 0.0 至 2.0 LSB）")
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "目标位深 {bit_depth} 不受支持（仅支持 16 位或 24 位）")
            }
            Self::ChannelIndexOutOfRange { channel, channels } => {
                write!(
                    f,
                    "声道索引 {channel} 越界（当前配置有效声道数为 {channels}）"
                )
            }
            Self::BufferLengthMismatch {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "输入缓冲长度 {input_len} 与输出缓冲长度 {output_len} 不一致"
                )
            }
            Self::StereoRequiresAtLeastTwoChannels { channels } => {
                write!(
                    f,
                    "立体声处理至少需要 2 个声道，当前配置为 {channels} 个声道"
                )
            }
        }
    }
}

impl std::error::Error for DitherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetBitDepth {
    Bit16,
    #[default]
    Bit24,
}

impl TargetBitDepth {
    pub const fn from_u16(bit_depth: u16) -> Result<Self, DitherError> {
        match bit_depth {
            16 => Ok(Self::Bit16),
            24 => Ok(Self::Bit24),
            other => Err(DitherError::InvalidBitDepth { bit_depth: other }),
        }
    }

    pub const fn bits(self) -> u16 {
        match self {
            Self::Bit16 => 16,
            Self::Bit24 => 24,
        }
    }

    pub const fn full_scale(self) -> f64 {
        match self {
            Self::Bit16 => PCM16_FULL_SCALE,
            Self::Bit24 => PCM24_FULL_SCALE,
        }
    }

    pub const fn min_pcm(self) -> i32 {
        match self {
            Self::Bit16 => PCM16_MIN,
            Self::Bit24 => PCM24_MIN,
        }
    }

    pub const fn max_pcm(self) -> i32 {
        match self {
            Self::Bit16 => PCM16_MAX,
            Self::Bit24 => PCM24_MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DitherDistribution {
    Off,
    Rpdf,
    #[default]
    Tpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseShapingOrder {
    Off,
    FirstOrder,
    SecondOrder,
    #[default]
    ThirdOrder,
}

impl NoiseShapingOrder {
    pub const fn coefficients(self) -> [f64; MAX_ERROR_ORDER] {
        match self {
            Self::Off => [0.0, 0.0, 0.0],
            Self::FirstOrder => [1.0, 0.0, 0.0],
            Self::SecondOrder => [2.0, -1.0, 0.0],
            Self::ThirdOrder => [1.623, -0.982, 0.109],
        }
    }

    pub const fn order(self) -> usize {
        match self {
            Self::Off => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::ThirdOrder => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub const fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            SPLITMIX_ZERO_SEED_FALLBACK
        } else {
            seed ^ 0xA076_1D64_78BD_642F
        };
        let state = if state == 0 {
            SPLITMIX_ZERO_SEED_FALLBACK
        } else {
            state
        };
        Self { state }
    }

    pub const fn for_channel(base_seed: u64, channel: usize) -> Self {
        let channel_seed =
            base_seed.wrapping_add((channel as u64).wrapping_mul(CHANNEL_SEED_STRIDE));
        Self::new(channel_seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn next_rpdf_lsb(&mut self) -> f64 {
        self.next_unit_f64() - 0.5
    }

    pub fn next_tpdf_lsb(&mut self) -> f64 {
        self.next_unit_f64() - self.next_unit_f64()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DitherNoiseShapingConfig {
    pub bit_depth: TargetBitDepth,
    pub distribution: DitherDistribution,
    pub shaping_order: NoiseShapingOrder,
    pub sample_rate_hz: f64,
    pub seed: u64,
    pub channels: usize,
    pub dither_amplitude_lsb: f64,
}

impl Default for DitherNoiseShapingConfig {
    fn default() -> Self {
        Self {
            bit_depth: TargetBitDepth::Bit24,
            distribution: DitherDistribution::Tpdf,
            shaping_order: NoiseShapingOrder::ThirdOrder,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            seed: DEFAULT_MASTERING_SEED,
            channels: 2,
            dither_amplitude_lsb: DEFAULT_DITHER_AMPLITUDE_LSB,
        }
    }
}

impl DitherNoiseShapingConfig {
    pub fn validate(self) -> Result<Self, DitherError> {
        if self.channels == 0 || self.channels > MAX_SHAPING_CHANNELS {
            return Err(DitherError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DitherError::InvalidSampleRate);
        }
        if !self.dither_amplitude_lsb.is_finite()
            || self.dither_amplitude_lsb < 0.0
            || self.dither_amplitude_lsb > MAX_DITHER_AMPLITUDE_LSB
        {
            return Err(DitherError::InvalidDitherAmplitude);
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct QuantizationStats {
    pub processed_samples: u64,
    pub clipped_positive_count: u64,
    pub clipped_negative_count: u64,
    pub sanitized_non_finite_count: u64,
    pub flushed_denormal_count: u64,
    pub max_abs_error_lsb: f64,
    pub error_energy_lsb2: f64,
}

impl QuantizationStats {
    pub fn rms_error_lsb(&self) -> f64 {
        if self.processed_samples == 0 {
            return 0.0;
        }
        (self.error_energy_lsb2 / (self.processed_samples as f64)).sqrt()
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelShaperState {
    error_history: [f64; MAX_ERROR_ORDER],
    prng: DeterministicPrng,
}

impl ChannelShaperState {
    const fn new(base_seed: u64, channel: usize) -> Self {
        Self {
            error_history: [0.0; MAX_ERROR_ORDER],
            prng: DeterministicPrng::for_channel(base_seed, channel),
        }
    }

    fn reset(&mut self, base_seed: u64, channel: usize) {
        self.error_history = [0.0; MAX_ERROR_ORDER];
        self.prng = DeterministicPrng::for_channel(base_seed, channel);
    }
}

pub fn normalize_negative_zero(sample: f64) -> f64 {
    if sample == 0.0 { 0.0 } else { sample }
}

pub fn flush_denormal(sample: f64) -> (f64, bool) {
    if sample != 0.0 && sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        (0.0, true)
    } else {
        (normalize_negative_zero(sample), false)
    }
}

pub fn sanitize_input_sample(sample: f64) -> (f64, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    let (flushed, was_denormal) = flush_denormal(sample);
    (flushed, false, was_denormal)
}

pub const fn pack_pcm24_le(sample: i32) -> [u8; 3] {
    let clamped = if sample > PCM24_MAX {
        PCM24_MAX
    } else if sample < PCM24_MIN {
        PCM24_MIN
    } else {
        sample
    };
    let bytes = clamped.to_le_bytes();
    [bytes[0], bytes[1], bytes[2]]
}

pub const fn pack_pcm16_le(sample: i32) -> [u8; 2] {
    let clamped = if sample > PCM16_MAX {
        PCM16_MAX
    } else if sample < PCM16_MIN {
        PCM16_MIN
    } else {
        sample
    };
    let bytes = clamped.to_le_bytes();
    [bytes[0], bytes[1]]
}

#[derive(Debug, Clone)]
pub struct DitherNoiseShapingDsp {
    config: DitherNoiseShapingConfig,
    coeffs: [f64; MAX_ERROR_ORDER],
    channels: [ChannelShaperState; MAX_SHAPING_CHANNELS],
    stats: QuantizationStats,
}

impl DitherNoiseShapingDsp {
    pub fn new(config: DitherNoiseShapingConfig) -> Result<Self, DitherError> {
        let validated = config.validate()?;
        let coeffs = validated.shaping_order.coefficients();
        let channels = [
            ChannelShaperState::new(validated.seed, 0),
            ChannelShaperState::new(validated.seed, 1),
            ChannelShaperState::new(validated.seed, 2),
            ChannelShaperState::new(validated.seed, 3),
            ChannelShaperState::new(validated.seed, 4),
            ChannelShaperState::new(validated.seed, 5),
            ChannelShaperState::new(validated.seed, 6),
            ChannelShaperState::new(validated.seed, 7),
        ];
        Ok(Self {
            config: validated,
            coeffs,
            channels,
            stats: QuantizationStats::default(),
        })
    }

    pub const fn config(&self) -> DitherNoiseShapingConfig {
        self.config
    }

    pub const fn stats(&self) -> QuantizationStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = QuantizationStats::default();
    }

    pub fn reset(&mut self) {
        let seed = self.config.seed;
        for (idx, state) in self.channels.iter_mut().enumerate() {
            state.reset(seed, idx);
        }
        self.stats = QuantizationStats::default();
    }

    pub fn reconfigure(&mut self, config: DitherNoiseShapingConfig) -> Result<(), DitherError> {
        let validated = config.validate()?;
        self.config = validated;
        self.coeffs = validated.shaping_order.coefficients();
        self.reset();
        Ok(())
    }

    pub fn process_sample_pcm(&mut self, channel: usize, sample: f64) -> Result<i32, DitherError> {
        if channel >= self.config.channels {
            return Err(DitherError::ChannelIndexOutOfRange {
                channel,
                channels: self.config.channels,
            });
        }

        let (sanitized, was_non_finite, was_denormal) = sanitize_input_sample(sample);
        if was_non_finite {
            self.stats.sanitized_non_finite_count += 1;
        }
        if was_denormal {
            self.stats.flushed_denormal_count += 1;
        }

        let full_scale = self.config.bit_depth.full_scale();
        let min_pcm = self.config.bit_depth.min_pcm();
        let max_pcm = self.config.bit_depth.max_pcm();
        let distribution = self.config.distribution;
        let dither_amp = self.config.dither_amplitude_lsb;
        let coeffs = self.coeffs;

        let state = &mut self.channels[channel];
        let scaled = sanitized * full_scale;
        let feedback = coeffs[0] * state.error_history[0]
            + coeffs[1] * state.error_history[1]
            + coeffs[2] * state.error_history[2];
        let (shaped_raw, _) = flush_denormal(scaled - feedback);

        let dither = match distribution {
            DitherDistribution::Off => 0.0,
            DitherDistribution::Rpdf => state.prng.next_rpdf_lsb() * dither_amp,
            DitherDistribution::Tpdf => state.prng.next_tpdf_lsb() * dither_amp,
        };

        let rounded = (shaped_raw + dither).round();
        let (clamped_f64, clipped_pos, clipped_neg) = if rounded >= max_pcm as f64 {
            (max_pcm as f64, true, false)
        } else if rounded <= min_pcm as f64 {
            (min_pcm as f64, false, true)
        } else {
            (rounded, false, false)
        };
        let quantized = clamped_f64 as i32;

        let raw_error = clamped_f64 - shaped_raw;
        let next_error = if clipped_pos || clipped_neg || !raw_error.is_finite() {
            0.0
        } else {
            let clamped_err = raw_error.clamp(-ERROR_FEEDBACK_CLAMP_LSB, ERROR_FEEDBACK_CLAMP_LSB);
            let (flushed_err, _) = flush_denormal(clamped_err);
            flushed_err
        };

        state.error_history[2] = state.error_history[1];
        state.error_history[1] = state.error_history[0];
        state.error_history[0] = next_error;

        let total_error_lsb = clamped_f64 - scaled;
        self.stats.processed_samples += 1;
        if clipped_pos {
            self.stats.clipped_positive_count += 1;
        }
        if clipped_neg {
            self.stats.clipped_negative_count += 1;
        }
        let abs_err = total_error_lsb.abs();
        if abs_err > self.stats.max_abs_error_lsb {
            self.stats.max_abs_error_lsb = abs_err;
        }
        self.stats.error_energy_lsb2 += total_error_lsb * total_error_lsb;

        Ok(quantized)
    }

    pub fn process_sample_f64(&mut self, channel: usize, sample: f64) -> Result<f64, DitherError> {
        let pcm = self.process_sample_pcm(channel, sample)?;
        let full_scale = self.config.bit_depth.full_scale();
        Ok(normalize_negative_zero((pcm as f64) / full_scale))
    }

    pub fn process_block_pcm_f64(
        &mut self,
        channel: usize,
        input: &[f64],
        output: &mut [i32],
    ) -> Result<(), DitherError> {
        if channel >= self.config.channels {
            return Err(DitherError::ChannelIndexOutOfRange {
                channel,
                channels: self.config.channels,
            });
        }
        if input.len() != output.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_pcm(channel, *src)?;
        }
        Ok(())
    }

    pub fn process_block_pcm_f32(
        &mut self,
        channel: usize,
        input: &[f32],
        output: &mut [i32],
    ) -> Result<(), DitherError> {
        if channel >= self.config.channels {
            return Err(DitherError::ChannelIndexOutOfRange {
                channel,
                channels: self.config.channels,
            });
        }
        if input.len() != output.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_pcm(channel, f64::from(*src))?;
        }
        Ok(())
    }

    pub fn process_block_normalized_f64(
        &mut self,
        channel: usize,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DitherError> {
        if channel >= self.config.channels {
            return Err(DitherError::ChannelIndexOutOfRange {
                channel,
                channels: self.config.channels,
            });
        }
        if input.len() != output.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        let full_scale = self.config.bit_depth.full_scale();
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            let pcm = self.process_sample_pcm(channel, *src)?;
            *dst = normalize_negative_zero((pcm as f64) / full_scale);
        }
        Ok(())
    }

    pub fn process_stereo_pcm_f64(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [i32],
        out_r: &mut [i32],
    ) -> Result<(), DitherError> {
        if self.config.channels < 2 {
            return Err(DitherError::StereoRequiresAtLeastTwoChannels {
                channels: self.config.channels,
            });
        }
        if in_l.len() != out_l.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: in_l.len(),
                output_len: out_l.len(),
            });
        }
        if in_r.len() != out_r.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: in_r.len(),
                output_len: out_r.len(),
            });
        }
        if in_l.len() != in_r.len() {
            return Err(DitherError::BufferLengthMismatch {
                input_len: in_l.len(),
                output_len: in_r.len(),
            });
        }
        for i in 0..in_l.len() {
            out_l[i] = self.process_sample_pcm(0, in_l[i])?;
            out_r[i] = self.process_sample_pcm(1, in_r[i])?;
        }
        Ok(())
    }
}
