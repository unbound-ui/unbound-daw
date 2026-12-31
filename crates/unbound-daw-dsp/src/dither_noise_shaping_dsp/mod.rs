use core::fmt;

pub const MAX_SHAPING_ORDER: usize = 9;
pub const MAX_CHANNELS: usize = 8;
pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1.0e-30;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_AUTO_BLANK_SAMPLES: u32 = 4_096;
pub const MAX_CUSTOM_COEFF_ABS: f64 = 4.5;
pub const MAX_DITHER_AMPLITUDE_LSB: f64 = 4.0;
const CHANNEL_SEED_STRIDE: u64 = 0xD1B5_4A32_D192_ED03;
const DEFAULT_SEED_FALLBACK: u64 = 0x9E37_79B9_7F4A_7C15;
const SEED_SCRAMBLE: u64 = 0xA076_1D64_78BD_642F;
const XORSHIFT_MULT: u64 = 0x2545_F491_4F6C_DD1D;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherError {
    InvalidBitDepth(u8),
    InvalidSampleRate(u32),
    InvalidChannelCount(usize),
    ChannelLengthMismatch,
    CustomCoefficientOutOfRange,
    InvalidDitherAmplitude,
    ChannelIndexOutOfRange(usize),
}

impl fmt::Display for DitherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidBitDepth(depth) => {
                write!(
                    f,
                    "不支持的目标位深（{depth} 位）：仅支持 8、16、20 或 24 位 PCM"
                )
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "无效采样率（{rate} Hz）：必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
                )
            }
            Self::InvalidChannelCount(count) => {
                write!(
                    f,
                    "声道数超出支持范围（{count}）：必须在 1 至 {MAX_CHANNELS} 之间"
                )
            }
            Self::ChannelLengthMismatch => f.write_str("多声道输入与输出缓冲区长度不一致"),
            Self::CustomCoefficientOutOfRange => {
                f.write_str("自定义噪声整形系数必须为有限值且绝对值不超过稳定阈值")
            }
            Self::InvalidDitherAmplitude => {
                f.write_str("抖动幅度必须为有限值且位于 0.0 至 4.0 LSB 之间")
            }
            Self::ChannelIndexOutOfRange(ch) => {
                write!(
                    f,
                    "声道索引越界（{ch}）：最大允许索引为 {}",
                    MAX_CHANNELS - 1
                )
            }
        }
    }
}

impl core::error::Error for DitherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TargetBitDepth {
    Bits8,
    #[default]
    Bits16,
    Bits20,
    Bits24,
}

impl TargetBitDepth {
    pub const fn from_bits(bits: u8) -> Result<Self, DitherError> {
        match bits {
            8 => Ok(Self::Bits8),
            16 => Ok(Self::Bits16),
            20 => Ok(Self::Bits20),
            24 => Ok(Self::Bits24),
            other => Err(DitherError::InvalidBitDepth(other)),
        }
    }

    pub const fn bits(self) -> u8 {
        match self {
            Self::Bits8 => 8,
            Self::Bits16 => 16,
            Self::Bits20 => 20,
            Self::Bits24 => 24,
        }
    }

    pub const fn full_scale(self) -> f64 {
        match self {
            Self::Bits8 => 127.0,
            Self::Bits16 => 32_767.0,
            Self::Bits20 => 524_287.0,
            Self::Bits24 => 8_388_607.0,
        }
    }

    pub const fn min_i32(self) -> i32 {
        match self {
            Self::Bits8 => -128,
            Self::Bits16 => -32_768,
            Self::Bits20 => -524_288,
            Self::Bits24 => -8_388_608,
        }
    }

    pub const fn max_i32(self) -> i32 {
        match self {
            Self::Bits8 => 127,
            Self::Bits16 => 32_767,
            Self::Bits20 => 524_287,
            Self::Bits24 => 8_388_607,
        }
    }

    pub const fn lsb_db(self) -> f64 {
        match self {
            Self::Bits8 => -48.164_799_306_236_99,
            Self::Bits16 => -96.329_598_612_473_98,
            Self::Bits20 => -120.411_998_265_592_48,
            Self::Bits24 => -144.494_397_918_710_98,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DitherKind {
    Off,
    Rpdf,
    #[default]
    Tpdf,
    HighPassTpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoiseShapingCurve {
    None,
    FirstOrder,
    SecondOrder,
    Wannamaker3,
    Wannamaker5,
    #[default]
    Wannamaker9,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapingCoefficients {
    pub taps: [f64; MAX_SHAPING_ORDER],
    pub order: usize,
}

impl ShapingCoefficients {
    pub const fn from_curve(
        curve: NoiseShapingCurve,
        custom_coeffs: [f64; MAX_SHAPING_ORDER],
        custom_order: usize,
    ) -> Self {
        match curve {
            NoiseShapingCurve::None => Self {
                taps: [0.0; MAX_SHAPING_ORDER],
                order: 0,
            },
            NoiseShapingCurve::FirstOrder => Self {
                taps: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                order: 1,
            },
            NoiseShapingCurve::SecondOrder => Self {
                taps: [1.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                order: 2,
            },
            NoiseShapingCurve::Wannamaker3 => Self {
                taps: [1.623, -0.982, 0.109, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                order: 3,
            },
            NoiseShapingCurve::Wannamaker5 => Self {
                taps: [2.033, -2.165, 1.959, -1.590, 0.6149, 0.0, 0.0, 0.0, 0.0],
                order: 5,
            },
            NoiseShapingCurve::Wannamaker9 => Self {
                taps: [
                    2.412, -3.370, 3.937, -4.174, 3.353, -2.205, 1.281, -0.569, 0.0847,
                ],
                order: 9,
            },
            NoiseShapingCurve::Custom => {
                let order = if custom_order > MAX_SHAPING_ORDER {
                    MAX_SHAPING_ORDER
                } else {
                    custom_order
                };
                Self {
                    taps: custom_coeffs,
                    order,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DitherConfig {
    pub bit_depth: TargetBitDepth,
    pub sample_rate_hz: u32,
    pub dither_kind: DitherKind,
    pub shaping_curve: NoiseShapingCurve,
    pub dither_amplitude_lsb: f64,
    pub auto_blank_silence: bool,
    pub auto_blank_samples: u32,
    pub custom_coeffs: [f64; MAX_SHAPING_ORDER],
    pub custom_order: usize,
    pub seed: u64,
}

impl Default for DitherConfig {
    fn default() -> Self {
        Self {
            bit_depth: TargetBitDepth::Bits16,
            sample_rate_hz: 44_100,
            dither_kind: DitherKind::Tpdf,
            shaping_curve: NoiseShapingCurve::Wannamaker9,
            dither_amplitude_lsb: 1.0,
            auto_blank_silence: true,
            auto_blank_samples: DEFAULT_AUTO_BLANK_SAMPLES,
            custom_coeffs: [0.0; MAX_SHAPING_ORDER],
            custom_order: 0,
            seed: DEFAULT_SEED_FALLBACK,
        }
    }
}

impl DitherConfig {
    pub const fn validate(&self) -> Result<(), DitherError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(DitherError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.dither_amplitude_lsb.is_finite()
            || self.dither_amplitude_lsb < 0.0
            || self.dither_amplitude_lsb > MAX_DITHER_AMPLITUDE_LSB
        {
            return Err(DitherError::InvalidDitherAmplitude);
        }
        if matches!(self.shaping_curve, NoiseShapingCurve::Custom) {
            if self.custom_order > MAX_SHAPING_ORDER {
                return Err(DitherError::CustomCoefficientOutOfRange);
            }
            let mut idx = 0;
            while idx < self.custom_order {
                let c = self.custom_coeffs[idx];
                if !c.is_finite() || c.abs() > MAX_CUSTOM_COEFF_ABS {
                    return Err(DitherError::CustomCoefficientOutOfRange);
                }
                idx += 1;
            }
        }
        Ok(())
    }

    pub const fn coefficients(&self) -> ShapingCoefficients {
        ShapingCoefficients::from_curve(self.shaping_curve, self.custom_coeffs, self.custom_order)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DitherStats {
    pub frames_processed: u64,
    pub clipped_samples: u64,
    pub sanitized_non_finite: u64,
    pub auto_blanked_samples: u64,
    pub peak_error_lsb: f64,
    pub sum_sq_error_lsb: f64,
    pub sum_error_lsb: f64,
}

impl DitherStats {
    pub fn rms_error_lsb(&self) -> f64 {
        if self.frames_processed == 0 {
            return 0.0;
        }
        (self.sum_sq_error_lsb / (self.frames_processed as f64)).sqrt()
    }

    pub fn mean_error_lsb(&self) -> f64 {
        if self.frames_processed == 0 {
            return 0.0;
        }
        self.sum_error_lsb / (self.frames_processed as f64)
    }
}

#[derive(Debug, Clone, Copy)]
struct DeterministicPrng {
    state: u64,
    prev_unit: f64,
}

impl DeterministicPrng {
    const fn new(seed: u64) -> Self {
        let init = if seed == 0 {
            DEFAULT_SEED_FALLBACK
        } else {
            seed ^ SEED_SCRAMBLE
        };
        Self {
            state: init,
            prev_unit: 0.5,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(XORSHIFT_MULT)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    fn next_dither_lsb(&mut self, kind: DitherKind, amplitude_lsb: f64) -> f64 {
        let raw = match kind {
            DitherKind::Off => 0.0,
            DitherKind::Rpdf => self.next_unit_f64() - 0.5,
            DitherKind::Tpdf => self.next_unit_f64() - self.next_unit_f64(),
            DitherKind::HighPassTpdf => {
                let current = self.next_unit_f64();
                let diff = current - self.prev_unit;
                self.prev_unit = current;
                diff
            }
        };
        normalize_zero(raw * amplitude_lsb)
    }

    fn reset(&mut self, seed: u64) {
        let init = if seed == 0 {
            DEFAULT_SEED_FALLBACK
        } else {
            seed ^ SEED_SCRAMBLE
        };
        self.state = init;
        self.prev_unit = 0.5;
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelDitherState {
    prng: DeterministicPrng,
    error_history: [f64; MAX_SHAPING_ORDER],
    silence_run: u32,
}

impl ChannelDitherState {
    const fn new(seed: u64) -> Self {
        Self {
            prng: DeterministicPrng::new(seed),
            error_history: [0.0; MAX_SHAPING_ORDER],
            silence_run: 0,
        }
    }

    fn reset(&mut self, seed: u64) {
        self.prng.reset(seed);
        self.error_history = [0.0; MAX_SHAPING_ORDER];
        self.silence_run = 0;
    }

    fn decay_history(&mut self) {
        for slot in &mut self.error_history {
            *slot = flush_denormal(*slot * 0.5);
        }
    }

    fn push_error(&mut self, err: f64) {
        let clean = flush_denormal(err);
        let mut idx = MAX_SHAPING_ORDER - 1;
        while idx > 0 {
            self.error_history[idx] = self.error_history[idx - 1];
            idx -= 1;
        }
        self.error_history[0] = clean;
    }
}

#[inline]
const fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else if x == 0.0 {
        0.0
    } else {
        x
    }
}

#[inline]
const fn normalize_zero(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x }
}

#[inline]
const fn channel_seed(base_seed: u64, channel_index: usize) -> u64 {
    base_seed.wrapping_add((channel_index as u64).wrapping_mul(CHANNEL_SEED_STRIDE))
}

#[derive(Debug, Clone)]
pub struct DitherNoiseShaper {
    config: DitherConfig,
    coeffs: ShapingCoefficients,
    channels: [ChannelDitherState; MAX_CHANNELS],
    stats: DitherStats,
}

impl DitherNoiseShaper {
    pub fn new(config: DitherConfig) -> Result<Self, DitherError> {
        config.validate()?;
        let coeffs = config.coefficients();
        let channels = [
            ChannelDitherState::new(channel_seed(config.seed, 0)),
            ChannelDitherState::new(channel_seed(config.seed, 1)),
            ChannelDitherState::new(channel_seed(config.seed, 2)),
            ChannelDitherState::new(channel_seed(config.seed, 3)),
            ChannelDitherState::new(channel_seed(config.seed, 4)),
            ChannelDitherState::new(channel_seed(config.seed, 5)),
            ChannelDitherState::new(channel_seed(config.seed, 6)),
            ChannelDitherState::new(channel_seed(config.seed, 7)),
        ];
        Ok(Self {
            config,
            coeffs,
            channels,
            stats: DitherStats::default(),
        })
    }

    pub const fn config(&self) -> DitherConfig {
        self.config
    }

    pub const fn coefficients(&self) -> ShapingCoefficients {
        self.coeffs
    }

    pub const fn stats(&self) -> DitherStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = DitherStats::default();
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.channels[ch].reset(channel_seed(self.config.seed, ch));
            ch += 1;
        }
        self.stats = DitherStats::default();
    }

    pub fn set_config(&mut self, config: DitherConfig) -> Result<(), DitherError> {
        config.validate()?;
        self.config = config;
        self.coeffs = config.coefficients();
        self.reset();
        Ok(())
    }

    pub fn process_sample_pcm(&mut self, channel: usize, sample: f32) -> Result<i32, DitherError> {
        if channel >= MAX_CHANNELS {
            return Err(DitherError::ChannelIndexOutOfRange(channel));
        }

        let clean_f64 = if sample.is_finite() {
            flush_denormal(f64::from(sample))
        } else {
            self.stats.sanitized_non_finite += 1;
            0.0
        };

        let clamped_in = clean_f64.clamp(-1.0, 1.0);
        let state = &mut self.channels[channel];

        if clamped_in == 0.0 {
            state.silence_run = state.silence_run.saturating_add(1);
        } else {
            state.silence_run = 0;
        }

        if self.config.auto_blank_silence && state.silence_run > self.config.auto_blank_samples {
            state.decay_history();
            self.stats.frames_processed += 1;
            self.stats.auto_blanked_samples += 1;
            return Ok(0);
        }

        let scale = self.config.bit_depth.full_scale();
        let min_q = self.config.bit_depth.min_i32();
        let max_q = self.config.bit_depth.max_i32();
        let scaled = clamped_in * scale;

        let mut feedback = 0.0_f64;
        let mut idx = 0;
        while idx < self.coeffs.order {
            feedback += self.coeffs.taps[idx] * state.error_history[idx];
            idx += 1;
        }
        feedback = flush_denormal(feedback);

        let shaped = scaled - feedback;
        let dither = state
            .prng
            .next_dither_lsb(self.config.dither_kind, self.config.dither_amplitude_lsb);
        let rounded = (shaped + dither).round();

        let q_i64 = rounded as i64;
        let min_i64 = i64::from(min_q);
        let max_i64 = i64::from(max_q);
        let clipped = q_i64 < min_i64 || q_i64 > max_i64;
        let pcm = q_i64.clamp(min_i64, max_i64) as i32;
        if clipped {
            self.stats.clipped_samples += 1;
        }

        let quant_f64 = f64::from(pcm);
        let feedback_err = if clipped { 0.0 } else { quant_f64 - shaped };
        state.push_error(feedback_err);

        let total_err = normalize_zero(quant_f64 - scaled);
        self.stats.frames_processed += 1;
        self.stats.sum_error_lsb += total_err;
        self.stats.sum_sq_error_lsb += total_err * total_err;
        let abs_err = total_err.abs();
        if abs_err > self.stats.peak_error_lsb {
            self.stats.peak_error_lsb = abs_err;
        }

        Ok(pcm)
    }

    pub fn process_sample_f32(&mut self, channel: usize, sample: f32) -> Result<f32, DitherError> {
        let pcm = self.process_sample_pcm(channel, sample)?;
        let inv_scale = 1.0 / self.config.bit_depth.full_scale();
        let out = (f64::from(pcm) * inv_scale) as f32;
        Ok(if out == 0.0 { 0.0 } else { out })
    }

    pub fn process_block_pcm(
        &mut self,
        channel: usize,
        input: &[f32],
        output: &mut [i32],
    ) -> Result<DitherStats, DitherError> {
        if input.len() != output.len() {
            return Err(DitherError::ChannelLengthMismatch);
        }
        if channel >= MAX_CHANNELS {
            return Err(DitherError::ChannelIndexOutOfRange(channel));
        }
        let start = self.stats;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_pcm(channel, *src)?;
        }
        Ok(delta_stats(start, self.stats))
    }

    pub fn process_block_f32(
        &mut self,
        channel: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<DitherStats, DitherError> {
        if input.len() != output.len() {
            return Err(DitherError::ChannelLengthMismatch);
        }
        if channel >= MAX_CHANNELS {
            return Err(DitherError::ChannelIndexOutOfRange(channel));
        }
        let start = self.stats;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_f32(channel, *src)?;
        }
        Ok(delta_stats(start, self.stats))
    }

    pub fn process_stereo_pcm(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [i32],
        out_r: &mut [i32],
    ) -> Result<DitherStats, DitherError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(DitherError::ChannelLengthMismatch);
        }
        let start = self.stats;
        let frames = in_l.len();
        let mut i = 0;
        while i < frames {
            out_l[i] = self.process_sample_pcm(0, in_l[i])?;
            out_r[i] = self.process_sample_pcm(1, in_r[i])?;
            i += 1;
        }
        Ok(delta_stats(start, self.stats))
    }

    pub fn process_stereo_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<DitherStats, DitherError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(DitherError::ChannelLengthMismatch);
        }
        let start = self.stats;
        let frames = in_l.len();
        let mut i = 0;
        while i < frames {
            out_l[i] = self.process_sample_f32(0, in_l[i])?;
            out_r[i] = self.process_sample_f32(1, in_r[i])?;
            i += 1;
        }
        Ok(delta_stats(start, self.stats))
    }

    pub fn process_multichannel_f32<const N: usize>(
        &mut self,
        inputs: [&[f32]; N],
        outputs: [&mut [f32]; N],
    ) -> Result<DitherStats, DitherError> {
        if N == 0 || N > MAX_CHANNELS {
            return Err(DitherError::InvalidChannelCount(N));
        }
        let frames = inputs[0].len();
        let mut ch = 0;
        while ch < N {
            if inputs[ch].len() != frames || outputs[ch].len() != frames {
                return Err(DitherError::ChannelLengthMismatch);
            }
            ch += 1;
        }
        let start = self.stats;
        let mut frame = 0;
        while frame < frames {
            let mut c = 0;
            while c < N {
                outputs[c][frame] = self.process_sample_f32(c, inputs[c][frame])?;
                c += 1;
            }
            frame += 1;
        }
        Ok(delta_stats(start, self.stats))
    }
}

fn delta_stats(before: DitherStats, after: DitherStats) -> DitherStats {
    DitherStats {
        frames_processed: after
            .frames_processed
            .saturating_sub(before.frames_processed),
        clipped_samples: after.clipped_samples.saturating_sub(before.clipped_samples),
        sanitized_non_finite: after
            .sanitized_non_finite
            .saturating_sub(before.sanitized_non_finite),
        auto_blanked_samples: after
            .auto_blanked_samples
            .saturating_sub(before.auto_blanked_samples),
        peak_error_lsb: after.peak_error_lsb,
        sum_sq_error_lsb: (after.sum_sq_error_lsb - before.sum_sq_error_lsb).max(0.0),
        sum_error_lsb: after.sum_error_lsb - before.sum_error_lsb,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ErrorAnalysis {
    pub rms_error: f64,
    pub mean_error: f64,
    pub high_freq_ratio: f64,
    pub low_freq_ratio: f64,
    pub signal_error_correlation: f64,
}

pub fn analyze_quantization_error(original: &[f32], quantized: &[f32]) -> ErrorAnalysis {
    let n = original.len().min(quantized.len());
    if n == 0 {
        return ErrorAnalysis::default();
    }

    let mut sum_err = 0.0_f64;
    let mut sum_sq_err = 0.0_f64;
    let mut sum_sig = 0.0_f64;
    let mut i = 0;
    while i < n {
        let s = f64::from(original[i]);
        let e = f64::from(quantized[i]) - s;
        sum_err += e;
        sum_sq_err += e * e;
        sum_sig += s;
        i += 1;
    }

    let n_f = n as f64;
    let mean_error = sum_err / n_f;
    let rms_error = (sum_sq_err / n_f).sqrt();
    let mean_sig = sum_sig / n_f;

    let mut cov = 0.0_f64;
    let mut var_sig = 0.0_f64;
    let mut var_err = 0.0_f64;
    let mut diff_energy = 0.0_f64;
    let mut sum_energy = 0.0_f64;
    let mut prev_err = f64::from(quantized[0]) - f64::from(original[0]);

    i = 0;
    while i < n {
        let s = f64::from(original[i]);
        let e = f64::from(quantized[i]) - s;
        let ds = s - mean_sig;
        let de = e - mean_error;
        cov += ds * de;
        var_sig += ds * ds;
        var_err += de * de;
        if i > 0 {
            let d = e - prev_err;
            let a = e + prev_err;
            diff_energy += d * d;
            sum_energy += a * a;
        }
        prev_err = e;
        i += 1;
    }

    let denom = (var_sig * var_err).sqrt();
    let signal_error_correlation = if denom > 1.0e-18 {
        (cov / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    let total_pair_energy = diff_energy + sum_energy;
    let high_freq_ratio = if total_pair_energy > 1.0e-24 {
        (diff_energy / total_pair_energy).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let low_freq_ratio = (1.0 - high_freq_ratio).clamp(0.0, 1.0);

    ErrorAnalysis {
        rms_error,
        mean_error,
        high_freq_ratio,
        low_freq_ratio,
        signal_error_correlation,
    }
}

pub fn band_error_energy(
    original: &[f32],
    quantized: &[f32],
    sample_rate_hz: f64,
    low_hz: f64,
    high_hz: f64,
    bins: usize,
) -> f64 {
    let n = original.len().min(quantized.len());
    if n == 0 || bins == 0 || sample_rate_hz <= 0.0 || high_hz <= low_hz {
        return 0.0;
    }

    let mut total_power = 0.0_f64;
    let inv_n = 1.0 / (n as f64);
    let tau = core::f64::consts::TAU;
    let mut b = 0;
    while b < bins {
        let frac = if bins == 1 {
            0.5
        } else {
            (b as f64) / ((bins - 1) as f64)
        };
        let freq = low_hz + frac * (high_hz - low_hz);
        let omega = tau * freq / sample_rate_hz;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        let mut idx = 0;
        while idx < n {
            let e = f64::from(quantized[idx]) - f64::from(original[idx]);
            let angle = omega * (idx as f64);
            let (s, c) = angle.sin_cos();
            re += e * c;
            im -= e * s;
            idx += 1;
        }
        total_power += (re * re + im * im) * inv_n * inv_n;
        b += 1;
    }
    total_power / (bins as f64)
}

#[cfg(test)]
mod tests;
