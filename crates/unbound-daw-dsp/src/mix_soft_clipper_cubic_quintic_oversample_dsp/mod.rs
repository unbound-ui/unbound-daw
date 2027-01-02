#![cfg_attr(not(test), no_std)]

use core::fmt;

const HALF_BAND_TAPS: usize = 15;
const HALF_BAND_KERNEL: [f32; HALF_BAND_TAPS] = [
    -0.002_609_4,
    0.0,
    0.015_975_6,
    0.0,
    -0.068_708_2,
    0.0,
    0.305_342_0,
    0.5,
    0.305_342_0,
    0.0,
    -0.068_708_2,
    0.0,
    0.015_975_6,
    0.0,
    -0.002_609_4,
];

const DB_TO_LOG2: f32 = 0.166_096_4;
const LN2_INV_20_LOG10: f32 = 6.020_6;
const TWO_PI: f32 = core::f32::consts::TAU;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_THRESHOLD: f32 = 0.05;
const MAX_THRESHOLD: f32 = 2.0;
const MAX_BIAS: f32 = 0.5;
const MIN_OUTPUT_GAIN_DB: f32 = -36.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_DC_CUTOFF_HZ: f32 = 5.0;
const MAX_DC_CUTOFF_HZ: f32 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftClipperError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidThreshold,
    InvalidBias,
    InvalidMix,
    InvalidOutputGain,
    InvalidQuinticBlend,
    InvalidDcCutoff,
    BufferLengthMismatch,
    UnsupportedOversampleFactor,
}

impl fmt::Display for SoftClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 之间的有限值",
            Self::InvalidDrive => "驱动增益无效，必须为 -24 至 36 dB 之间的有限值",
            Self::InvalidThreshold => "削波阈值无效，必须为 0.05 至 2.0 之间的有限值",
            Self::InvalidBias => "非对称偏置无效，必须为 -0.5 至 0.5 之间的有限值",
            Self::InvalidMix => "干湿混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益无效，必须为 -36 至 24 dB 之间的有限值",
            Self::InvalidQuinticBlend => "五次曲线权重无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidDcCutoff => "直流阻断截止频率无效，必须位于 5 至 120 Hz 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::UnsupportedOversampleFactor => "不支持的过采样倍率",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipCurve {
    #[default]
    Cubic,
    Quintic,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OversampleFactor {
    X1,
    X2,
    #[default]
    X4,
}

impl OversampleFactor {
    #[inline]
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn from_usize(value: usize) -> Result<Self, SoftClipperError> {
        match value {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            _ => Err(SoftClipperError::UnsupportedOversampleFactor),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftClipperConfig {
    pub sample_rate_hz: f32,
    pub curve: ClipCurve,
    pub oversample: OversampleFactor,
    pub drive_db: f32,
    pub threshold: f32,
    pub asymmetry_bias: f32,
    pub quintic_blend: f32,
    pub dc_block_enabled: bool,
    pub dc_block_cutoff_hz: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub auto_makeup: bool,
}

impl Default for SoftClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            curve: ClipCurve::Cubic,
            oversample: OversampleFactor::X4,
            drive_db: 0.0,
            threshold: 1.0,
            asymmetry_bias: 0.0,
            quintic_blend: 0.5,
            dc_block_enabled: true,
            dc_block_cutoff_hz: 20.0,
            mix: 1.0,
            output_gain_db: 0.0,
            auto_makeup: false,
        }
    }
}

impl SoftClipperConfig {
    pub fn validate(&self) -> Result<(), SoftClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SoftClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(SoftClipperError::InvalidDrive);
        }
        if !self.threshold.is_finite()
            || self.threshold < MIN_THRESHOLD
            || self.threshold > MAX_THRESHOLD
        {
            return Err(SoftClipperError::InvalidThreshold);
        }
        if !self.asymmetry_bias.is_finite()
            || self.asymmetry_bias < -MAX_BIAS
            || self.asymmetry_bias > MAX_BIAS
        {
            return Err(SoftClipperError::InvalidBias);
        }
        if !self.quintic_blend.is_finite() || self.quintic_blend < 0.0 || self.quintic_blend > 1.0 {
            return Err(SoftClipperError::InvalidQuinticBlend);
        }
        if !self.dc_block_cutoff_hz.is_finite()
            || self.dc_block_cutoff_hz < MIN_DC_CUTOFF_HZ
            || self.dc_block_cutoff_hz > MAX_DC_CUTOFF_HZ
        {
            return Err(SoftClipperError::InvalidDcCutoff);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SoftClipperError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(SoftClipperError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SoftClipperTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub max_gain_reduction_db: f32,
    pub clipped_sample_count: u64,
    pub processed_samples: u64,
}

#[inline]
pub fn pow2_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { f32::INFINITY } else { 0.0 };
    }
    let clamped = x.clamp(-126.0, 126.0);
    let whole = if clamped >= 0.0 {
        clamped as i32
    } else {
        let truncated = clamped as i32;
        if (truncated as f32) == clamped {
            truncated
        } else {
            truncated - 1
        }
    };
    let frac = clamped - (whole as f32);
    let c0 = 1.0_f32;
    let c1 = 0.693_147_2_f32;
    let c2 = 0.240_226_5_f32;
    let c3 = 0.055_504_1_f32;
    let c4 = 0.009_618_1_f32;
    let c5 = 0.001_333_4_f32;
    let poly = c0 + frac * (c1 + frac * (c2 + frac * (c3 + frac * (c4 + frac * c5))));
    let exp_bits = ((whole + 127) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

#[inline]
pub fn log2_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return -126.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m = 2.0 * t * (1.0 + t2 * (0.333_333_34 + t2 * (0.2 + t2 * 0.142_857_15)));
    (exp as f32) + ln_m * 1.442_695
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    pow2_approx(db * DB_TO_LOG2)
}

#[inline]
pub fn linear_to_db_approx(linear: f32) -> f32 {
    if linear <= 1.0e-7 {
        -140.0
    } else {
        log2_approx(linear) * LN2_INV_20_LOG10
    }
}

#[inline]
pub fn soft_clip_cubic(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { -1.0 };
    }
    let u = (x * (2.0 / 3.0)).clamp(-1.0, 1.0);
    1.5 * (u - (u * u * u) / 3.0)
}

#[inline]
pub fn soft_clip_quintic(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { -1.0 };
    }
    let u = (x * (8.0 / 15.0)).clamp(-1.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    let u5 = u3 * u2;
    (15.0 * u - 10.0 * u3 + 3.0 * u5) * 0.125
}

#[inline]
pub fn apply_curve(x: f32, curve: ClipCurve, quintic_blend: f32) -> f32 {
    match curve {
        ClipCurve::Cubic => soft_clip_cubic(x),
        ClipCurve::Quintic => soft_clip_quintic(x),
        ClipCurve::Hybrid => {
            let b = quintic_blend.clamp(0.0, 1.0);
            let cubic = soft_clip_cubic(x);
            let quintic = soft_clip_quintic(x);
            cubic + b * (quintic - cubic)
        }
    }
}

#[inline]
pub fn shape_with_bias(
    input: f32,
    threshold: f32,
    bias: f32,
    curve: ClipCurve,
    quintic_blend: f32,
) -> f32 {
    let inv_thr = 1.0 / threshold;
    let normalized = input * inv_thr;
    let biased = normalized + bias;
    let center = apply_curve(bias, curve, quintic_blend);
    let shaped = apply_curve(biased, curve, quintic_blend) - center;
    shaped * threshold
}

#[derive(Debug, Clone, Copy)]
struct HalfBandFir {
    history: [f32; HALF_BAND_TAPS],
    write_pos: usize,
}

impl HalfBandFir {
    fn new() -> Self {
        Self {
            history: [0.0; HALF_BAND_TAPS],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; HALF_BAND_TAPS];
        self.write_pos = 0;
    }

    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        self.history[self.write_pos] = sample;
        let mut acc = 0.0_f32;
        let mut idx = self.write_pos;
        let mut k = 0;
        while k < HALF_BAND_TAPS {
            acc += self.history[idx] * HALF_BAND_KERNEL[k];
            idx = if idx == 0 {
                HALF_BAND_TAPS - 1
            } else {
                idx - 1
            };
            k += 1;
        }
        self.write_pos += 1;
        if self.write_pos == HALF_BAND_TAPS {
            self.write_pos = 0;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        Self {
            coeff: Self::compute_coeff(sample_rate_hz, cutoff_hz),
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn compute_coeff(sample_rate_hz: f32, cutoff_hz: f32) -> f32 {
        let omega = TWO_PI * cutoff_hz / sample_rate_hz;
        (1.0 - omega).clamp(0.90, 0.999_9)
    }

    fn update(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.coeff = Self::compute_coeff(sample_rate_hz, cutoff_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = input - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = input;
        self.prev_out = if out.is_finite() { out } else { 0.0 };
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoftClipperProcessor {
    config: SoftClipperConfig,
    drive_lin: f32,
    output_lin: f32,
    up_stage1: HalfBandFir,
    up_stage2: HalfBandFir,
    down_stage1: HalfBandFir,
    down_stage2: HalfBandFir,
    dc_blocker: DcBlocker,
    telemetry: SoftClipperTelemetry,
}

impl SoftClipperProcessor {
    pub fn new(config: SoftClipperConfig) -> Result<Self, SoftClipperError> {
        config.validate()?;
        let drive_lin = db_to_linear(config.drive_db);
        let makeup = if config.auto_makeup {
            Self::compute_auto_makeup(config.drive_db)
        } else {
            1.0
        };
        let output_lin = db_to_linear(config.output_gain_db) * makeup;
        Ok(Self {
            config,
            drive_lin,
            output_lin,
            up_stage1: HalfBandFir::new(),
            up_stage2: HalfBandFir::new(),
            down_stage1: HalfBandFir::new(),
            down_stage2: HalfBandFir::new(),
            dc_blocker: DcBlocker::new(config.sample_rate_hz, config.dc_block_cutoff_hz),
            telemetry: SoftClipperTelemetry::default(),
        })
    }

    fn compute_auto_makeup(drive_db: f32) -> f32 {
        if drive_db > 0.0 {
            db_to_linear(-drive_db * 0.5)
        } else {
            1.0
        }
    }

    pub fn update_config(&mut self, config: SoftClipperConfig) -> Result<(), SoftClipperError> {
        config.validate()?;
        self.drive_lin = db_to_linear(config.drive_db);
        let makeup = if config.auto_makeup {
            Self::compute_auto_makeup(config.drive_db)
        } else {
            1.0
        };
        self.output_lin = db_to_linear(config.output_gain_db) * makeup;
        self.dc_blocker
            .update(config.sample_rate_hz, config.dc_block_cutoff_hz);
        self.config = config;
        Ok(())
    }

    #[inline]
    pub fn config(&self) -> &SoftClipperConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.up_stage1.reset();
        self.up_stage2.reset();
        self.down_stage1.reset();
        self.down_stage2.reset();
        self.dc_blocker.reset();
    }

    #[inline]
    pub fn telemetry(&self) -> SoftClipperTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = SoftClipperTelemetry::default();
    }

    #[inline]
    pub fn latency_samples(&self) -> usize {
        let half = (HALF_BAND_TAPS - 1) / 2;
        match self.config.oversample {
            OversampleFactor::X1 => 0,
            OversampleFactor::X2 => half,
            OversampleFactor::X4 => half + (half + 1) / 2,
        }
    }

    #[inline]
    fn shape_core(&self, x: f32) -> f32 {
        shape_with_bias(
            x * self.drive_lin,
            self.config.threshold,
            self.config.asymmetry_bias,
            self.config.curve,
            self.config.quintic_blend,
        )
    }

    #[inline]
    fn process_oversampled(&mut self, input: f32) -> f32 {
        match self.config.oversample {
            OversampleFactor::X1 => self.shape_core(input),
            OversampleFactor::X2 => {
                let u0 = self.up_stage1.process(input * 2.0);
                let u1 = self.up_stage1.process(0.0);
                let s0 = self.shape_core(u0);
                let s1 = self.shape_core(u1);
                let y0 = self.down_stage1.process(s0);
                let _y1 = self.down_stage1.process(s1);
                y0
            }
            OversampleFactor::X4 => {
                let u0 = self.up_stage1.process(input * 2.0);
                let u1 = self.up_stage1.process(0.0);

                let v0 = self.up_stage2.process(u0 * 2.0);
                let v1 = self.up_stage2.process(0.0);
                let v2 = self.up_stage2.process(u1 * 2.0);
                let v3 = self.up_stage2.process(0.0);

                let s0 = self.shape_core(v0);
                let s1 = self.shape_core(v1);
                let s2 = self.shape_core(v2);
                let s3 = self.shape_core(v3);

                let w0 = self.down_stage2.process(s0);
                let _w1 = self.down_stage2.process(s1);
                let w2 = self.down_stage2.process(s2);
                let _w3 = self.down_stage2.process(s3);

                let y0 = self.down_stage1.process(w0);
                let _y1 = self.down_stage1.process(w2);
                y0
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = if input.is_finite() { input } else { 0.0 };
        let abs_in = dry.abs();
        if abs_in > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_in;
        }

        let mut wet = self.process_oversampled(dry);
        if self.config.dc_block_enabled {
            wet = self.dc_blocker.process(wet);
        }

        let driven_abs = abs_in * self.drive_lin;
        if driven_abs > self.config.threshold {
            self.telemetry.clipped_sample_count += 1;
        }
        let wet_abs = wet.abs();
        if driven_abs > 1.0e-5 && wet_abs > 1.0e-7 && wet_abs < driven_abs {
            let gr_db = linear_to_db_approx(driven_abs / wet_abs);
            if gr_db > self.telemetry.max_gain_reduction_db {
                self.telemetry.max_gain_reduction_db = gr_db;
            }
        }

        let scaled_wet = wet * self.output_lin;
        let mix = self.config.mix;
        let out = dry + mix * (scaled_wet - dry);
        let safe_out = if out.is_finite() { out } else { 0.0 };
        let abs_out = safe_out.abs();
        if abs_out > self.telemetry.output_peak {
            self.telemetry.output_peak = abs_out;
        }
        self.telemetry.processed_samples += 1;
        safe_out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SoftClipperError> {
        if input.len() != output.len() {
            return Err(SoftClipperError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoSoftClipper {
    left: SoftClipperProcessor,
    right: SoftClipperProcessor,
}

impl StereoSoftClipper {
    pub fn new(config: SoftClipperConfig) -> Result<Self, SoftClipperError> {
        let left = SoftClipperProcessor::new(config)?;
        let right = SoftClipperProcessor::new(config)?;
        Ok(Self { left, right })
    }

    pub fn update_config(&mut self, config: SoftClipperConfig) -> Result<(), SoftClipperError> {
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn left_telemetry(&self) -> SoftClipperTelemetry {
        self.left.telemetry()
    }

    #[inline]
    pub fn right_telemetry(&self) -> SoftClipperTelemetry {
        self.right.telemetry()
    }

    #[inline]
    pub fn latency_samples(&self) -> usize {
        self.left.latency_samples()
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_blocks(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), SoftClipperError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
        {
            return Err(SoftClipperError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left_in.len() {
            let (l, r) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
