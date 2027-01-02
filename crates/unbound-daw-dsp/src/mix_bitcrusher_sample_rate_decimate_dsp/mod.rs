#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f32 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f32 = 64.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_DITHER_AMOUNT: f32 = 0.0;
const MAX_DITHER_AMOUNT: f32 = 2.0;
const MAX_NOISE_SHAPING_COEFF: f32 = 0.95;
const LOG2_10_DIV_20: f32 = 0.166_096_4;
const ERROR_EMA_ALPHA: f32 = 0.01;
const DEFAULT_SEED_R_OFFSET: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidDriveDb,
    InvalidOutputGainDb,
    InvalidMix,
    InvalidDitherAmount,
    InvalidNoiseShapingCoeff,
    InvalidBufferLength,
}

impl BitcrusherError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidBitDepth => "量化位深必须在 1.0 至 24.0 bit 之间且为有限数值",
            Self::InvalidDownsampleFactor => "降采样因子必须在 1.0 至 64.0 之间且为有限数值",
            Self::InvalidDriveDb => "输入驱动增益必须在 -24.0 dB 至 36.0 dB 之间且为有限数值",
            Self::InvalidOutputGainDb => "输出补偿增益必须在 -24.0 dB 至 24.0 dB 之间且为有限数值",
            Self::InvalidMix => "干湿比混合度必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidDitherAmount => "抖动幅度必须在 0.0 至 2.0 LSB 之间且为有限数值",
            Self::InvalidNoiseShapingCoeff => "噪声整形系数必须在 0.0 至 0.95 之间且为有限数值",
            Self::InvalidBufferLength => "音频缓冲区长度无效或左右声道长度不一致",
        }
    }
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DitherMode {
    Off,
    Rpdf,
    #[default]
    Tpdf,
    NoiseShapedTpdf,
}

impl DitherMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "无抖动",
            Self::Rpdf => "矩形抖动 (RPDF)",
            Self::Tpdf => "三角抖动 (TPDF)",
            Self::NoiseShapedTpdf => "一阶噪声整形三角抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeMode {
    #[default]
    MidTread,
    MidRiser,
    SymmetricTruncate,
}

impl QuantizeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MidTread => "中踏步对称量化",
            Self::MidRiser => "中升沿量化",
            Self::SymmetricTruncate => "对称截断量化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f32,
    pub bit_depth: f32,
    pub downsample_factor: f32,
    pub drive_db: f32,
    pub output_gain_db: f32,
    pub mix: f32,
    pub dither_mode: DitherMode,
    pub dither_amount: f32,
    pub noise_shaping_coeff: f32,
    pub quantize_mode: QuantizeMode,
    pub soft_clip_pre: bool,
    pub stereo_link: bool,
    pub seed: u64,
}

impl Default for BitcrusherConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bit_depth: 8.0,
            downsample_factor: 4.0,
            drive_db: 0.0,
            output_gain_db: 0.0,
            mix: 1.0,
            dither_mode: DitherMode::Tpdf,
            dither_amount: 1.0,
            noise_shaping_coeff: 0.5,
            quantize_mode: QuantizeMode::MidTread,
            soft_clip_pre: true,
            stereo_link: true,
            seed: 0x51A7_E9C3_2B4D_8061,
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
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(BitcrusherError::InvalidDriveDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(BitcrusherError::InvalidOutputGainDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.dither_amount.is_finite()
            || self.dither_amount < MIN_DITHER_AMOUNT
            || self.dither_amount > MAX_DITHER_AMOUNT
        {
            return Err(BitcrusherError::InvalidDitherAmount);
        }
        if !self.noise_shaping_coeff.is_finite()
            || self.noise_shaping_coeff < 0.0
            || self.noise_shaping_coeff > MAX_NOISE_SHAPING_COEFF
        {
            return Err(BitcrusherError::InvalidNoiseShapingCoeff);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BitcrusherTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub hold_updates: u64,
    pub processed_samples: u64,
    pub quantization_error_rms: f32,
    pub effective_levels: f32,
    pub effective_sample_rate_hz: f32,
}

#[derive(Debug, Clone, Copy)]
struct DitherRng {
    state: u64,
}

impl DitherRng {
    fn new(seed: u64) -> Self {
        let initial = if seed == 0 {
            0xA5A5_5A5A_1234_5678
        } else {
            seed
        };
        Self { state: initial }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_uniform_bipolar(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        let norm = (bits as f32) * (1.0 / 16_777_216.0);
        norm - 0.5
    }

    fn next_tpdf(&mut self) -> f32 {
        self.next_uniform_bipolar() + self.next_uniform_bipolar()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BitcrusherChannel {
    hold_sample: f32,
    phase: f32,
    last_error: f32,
    rng: DitherRng,
    hold_updates: u64,
}

impl BitcrusherChannel {
    fn new(seed: u64) -> Self {
        Self {
            hold_sample: 0.0,
            phase: 0.0,
            last_error: 0.0,
            rng: DitherRng::new(seed),
            hold_updates: 0,
        }
    }

    fn reset(&mut self, seed: u64) {
        self.hold_sample = 0.0;
        self.phase = 0.0;
        self.last_error = 0.0;
        self.rng = DitherRng::new(seed);
        self.hold_updates = 0;
    }

    fn quantize_sample(
        &mut self,
        input: f32,
        levels: f32,
        step: f32,
        config: &BitcrusherConfig,
    ) -> (f32, f32) {
        let shaped = if matches!(config.dither_mode, DitherMode::NoiseShapedTpdf) {
            input - config.noise_shaping_coeff * self.last_error
        } else {
            input
        };

        let dither = match config.dither_mode {
            DitherMode::Off => 0.0,
            DitherMode::Rpdf => self.rng.next_uniform_bipolar() * step * config.dither_amount,
            DitherMode::Tpdf | DitherMode::NoiseShapedTpdf => {
                self.rng.next_tpdf() * step * config.dither_amount
            }
        };

        let dithered = shaped + dither;
        let scaled = dithered * levels;
        let quantized_scaled = match config.quantize_mode {
            QuantizeMode::MidTread => round_f32(scaled),
            QuantizeMode::MidRiser => floor_f32(scaled) + 0.5,
            QuantizeMode::SymmetricTruncate => trunc_f32(scaled),
        };
        let quantized = clamp_f32(quantized_scaled * step, -1.0, 1.0);
        let q_err = quantized - dithered;
        self.last_error = if matches!(config.dither_mode, DitherMode::NoiseShapedTpdf) {
            clamp_f32(q_err, -step * 4.0, step * 4.0)
        } else {
            0.0
        };
        (quantized, q_err)
    }
}

#[derive(Debug, Clone)]
pub struct BitcrusherProcessor {
    config: BitcrusherConfig,
    drive_gain: f32,
    output_gain: f32,
    levels: f32,
    step: f32,
    channels: [BitcrusherChannel; 2],
    telemetry: BitcrusherTelemetry,
    error_sq_ema: f32,
}

impl BitcrusherProcessor {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let (drive_gain, output_gain, levels, step) = compute_coeffs(&config);
        let telemetry = BitcrusherTelemetry {
            effective_levels: levels * 2.0,
            effective_sample_rate_hz: config.sample_rate_hz / config.downsample_factor,
            ..BitcrusherTelemetry::default()
        };
        Ok(Self {
            config,
            drive_gain,
            output_gain,
            levels,
            step,
            channels: [
                BitcrusherChannel::new(config.seed),
                BitcrusherChannel::new(config.seed ^ DEFAULT_SEED_R_OFFSET),
            ],
            telemetry,
            error_sq_ema: 0.0,
        })
    }

    pub fn config(&self) -> BitcrusherConfig {
        self.config
    }

    pub fn set_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        let seed_changed = config.seed != self.config.seed;
        self.config = config;
        let (drive_gain, output_gain, levels, step) = compute_coeffs(&config);
        self.drive_gain = drive_gain;
        self.output_gain = output_gain;
        self.levels = levels;
        self.step = step;
        self.telemetry.effective_levels = levels * 2.0;
        self.telemetry.effective_sample_rate_hz = config.sample_rate_hz / config.downsample_factor;
        if seed_changed {
            self.channels[0].rng = DitherRng::new(config.seed);
            self.channels[1].rng = DitherRng::new(config.seed ^ DEFAULT_SEED_R_OFFSET);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channels[0].reset(self.config.seed);
        self.channels[1].reset(self.config.seed ^ DEFAULT_SEED_R_OFFSET);
        self.error_sq_ema = 0.0;
        self.telemetry = BitcrusherTelemetry {
            effective_levels: self.levels * 2.0,
            effective_sample_rate_hz: self.config.sample_rate_hz / self.config.downsample_factor,
            ..BitcrusherTelemetry::default()
        };
    }

    pub fn telemetry(&self) -> BitcrusherTelemetry {
        self.telemetry
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        let in_abs = abs_f32(dry);
        if in_abs > self.telemetry.input_peak {
            self.telemetry.input_peak = in_abs;
        }

        let driven = self.prepare_sample(dry);
        let factor = self.config.downsample_factor;
        let should_update = if self.telemetry.processed_samples == 0 {
            true
        } else {
            self.channels[0].phase += 1.0;
            if self.channels[0].phase >= factor {
                self.channels[0].phase -= factor;
                true
            } else {
                false
            }
        };

        let mut q_err = 0.0;
        if should_update {
            let (q, err) =
                self.channels[0].quantize_sample(driven, self.levels, self.step, &self.config);
            self.channels[0].hold_sample = q;
            self.channels[0].hold_updates = self.channels[0].hold_updates.saturating_add(1);
            self.telemetry.hold_updates = self.telemetry.hold_updates.saturating_add(1);
            q_err = err;
        }

        let wet = self.channels[0].hold_sample * self.output_gain;
        let out = sanitize_f32(dry + (wet - dry) * self.config.mix);
        self.update_error_telemetry(q_err, should_update, abs_f32(out), 1);
        out
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);
        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.telemetry.input_peak {
            self.telemetry.input_peak = in_peak;
        }

        let driven_l = self.prepare_sample(dry_l);
        let driven_r = self.prepare_sample(dry_r);
        let factor = self.config.downsample_factor;
        let first_sample = self.telemetry.processed_samples == 0;

        let (update_l, update_r) = if self.config.stereo_link {
            let trig = if first_sample {
                true
            } else {
                self.channels[0].phase += 1.0;
                if self.channels[0].phase >= factor {
                    self.channels[0].phase -= factor;
                    true
                } else {
                    false
                }
            };
            (trig, trig)
        } else {
            let trig_l = if first_sample {
                true
            } else {
                self.channels[0].phase += 1.0;
                if self.channels[0].phase >= factor {
                    self.channels[0].phase -= factor;
                    true
                } else {
                    false
                }
            };
            let trig_r = if first_sample {
                true
            } else {
                self.channels[1].phase += 1.0;
                if self.channels[1].phase >= factor {
                    self.channels[1].phase -= factor;
                    true
                } else {
                    false
                }
            };
            (trig_l, trig_r)
        };

        let mut err_accum = 0.0;
        let mut err_count = 0u32;

        if update_l {
            let (q, err) =
                self.channels[0].quantize_sample(driven_l, self.levels, self.step, &self.config);
            self.channels[0].hold_sample = q;
            self.channels[0].hold_updates = self.channels[0].hold_updates.saturating_add(1);
            self.telemetry.hold_updates = self.telemetry.hold_updates.saturating_add(1);
            err_accum += err * err;
            err_count += 1;
        }
        if update_r {
            let (q, err) =
                self.channels[1].quantize_sample(driven_r, self.levels, self.step, &self.config);
            self.channels[1].hold_sample = q;
            self.channels[1].hold_updates = self.channels[1].hold_updates.saturating_add(1);
            if !self.config.stereo_link {
                self.telemetry.hold_updates = self.telemetry.hold_updates.saturating_add(1);
            }
            err_accum += err * err;
            err_count += 1;
        }

        let wet_l = self.channels[0].hold_sample * self.output_gain;
        let wet_r = self.channels[1].hold_sample * self.output_gain;
        let out_l = sanitize_f32(dry_l + (wet_l - dry_l) * self.config.mix);
        let out_r = sanitize_f32(dry_r + (wet_r - dry_r) * self.config.mix);
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if err_count > 0 {
            let mean_sq = err_accum / (err_count as f32);
            self.error_sq_ema += ERROR_EMA_ALPHA * (mean_sq - self.error_sq_ema);
            self.telemetry.quantization_error_rms = sqrt_f32(self.error_sq_ema);
        }
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_stereo_buffers(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if buffer.len() % 2 != 0 {
            return Err(BitcrusherError::InvalidBufferLength);
        }
        let mut idx = 0usize;
        while idx < buffer.len() {
            let (ol, or) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    fn prepare_sample(&self, dry: f32) -> f32 {
        let scaled = dry * self.drive_gain;
        if self.config.soft_clip_pre {
            soft_clip(scaled)
        } else {
            clamp_f32(scaled, -1.0, 1.0)
        }
    }

    fn update_error_telemetry(&mut self, q_err: f32, updated: bool, out_peak: f32, frames: u64) {
        if updated {
            let sq = q_err * q_err;
            self.error_sq_ema += ERROR_EMA_ALPHA * (sq - self.error_sq_ema);
            self.telemetry.quantization_error_rms = sqrt_f32(self.error_sq_ema);
        }
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(frames);
    }
}

fn compute_coeffs(config: &BitcrusherConfig) -> (f32, f32, f32, f32) {
    let drive_gain = db_to_linear(config.drive_db);
    let output_gain = db_to_linear(config.output_gain_db);
    let levels = exp2_f32(config.bit_depth - 1.0);
    let step = if levels > 0.0 { 1.0 / levels } else { 1.0 };
    (drive_gain, output_gain, levels, step)
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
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
    if t > x { t - 1.0 } else { t }
}

fn round_f32(x: f32) -> f32 {
    if x >= 0.0 {
        floor_f32(x + 0.5)
    } else {
        -floor_f32(-x + 0.5)
    }
}

fn exp2_f32(x: f32) -> f32 {
    let cx = clamp_f32(x, -126.0, 126.0);
    let fi = floor_f32(cx);
    let frac = cx - fi;
    let i_part = fi as i32;
    let pow2_int = f32::from_bits(((i_part + 127) as u32) << 23);
    let p = 1.0
        + frac
            * (0.693_147_2
                + frac
                    * (0.240_226_5
                        + frac * (0.055_504_1 + frac * (0.009_618_1 + frac * 0.001_540_4))));
    pow2_int * p
}

fn db_to_linear(db: f32) -> f32 {
    exp2_f32(db * LOG2_10_DIV_20)
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1FBF_1200);
    if !g.is_finite() || g <= 0.0 {
        g = x;
    }
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn soft_clip(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 3.0 {
        return 1.0;
    }
    if x < -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    let y = x * (27.0 + x2) / (27.0 + 9.0 * x2);
    clamp_f32(y, -1.0, 1.0)
}

#[cfg(test)]
mod tests;
