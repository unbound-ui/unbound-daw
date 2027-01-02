#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_READ_DELAY_SAMPLES: f32 = (MAX_DELAY_SAMPLES - 4) as f32;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_BASE_DELAY_MS: f32 = 0.5;
const MAX_BASE_DELAY_MS: f32 = 25.0;
const MAX_MOD_DEPTH_MS: f32 = 10.0;
const MIN_LFO_RATE_HZ: f32 = 0.05;
const MAX_LFO_RATE_HZ: f32 = 12.0;
const MAX_FEEDBACK: f32 = 0.85;
const MIN_FILTER_CUTOFF_HZ: f32 = 400.0;
const MAX_FILTER_NYQUIST_RATIO: f32 = 0.45;
const MIN_SAT_DRIVE: f32 = 0.25;
const MAX_SAT_DRIVE: f32 = 6.0;

const PI: f32 = core::f32::consts::PI;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const SQRT2: f32 = core::f32::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    InvalidLfoRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidFilterCutoffHz,
    InvalidDrive,
    DelayRangeExceeded,
    InvalidBlockLength,
    NonFiniteInput,
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 192000 赫兹之间",
            Self::InvalidBaseDelayMs => "基础延迟时间必须为有限值且位于 0.5 至 25.0 毫秒之间",
            Self::InvalidDepthMs => "调制深度必须为有限值且位于 0.0 至 10.0 毫秒之间",
            Self::InvalidLfoRateHz => "低频振荡速率必须为有限值且位于 0.05 至 12.0 赫兹之间",
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 -0.85 至 0.85 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidFilterCutoffHz => {
                "滤波截止频率必须为有限值且位于 400 赫兹至奈奎斯特频率 0.45 倍之间"
            }
            Self::InvalidDrive => "饱和驱动系数必须为有限值且位于 0.25 至 6.0 之间",
            Self::DelayRangeExceeded => "基础延迟与调制深度之和超出定长延迟线容量",
            Self::InvalidBlockLength => "音频缓冲块左右声道长度不一致",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
        };
        f.write_str(msg)
    }
}

impl Error for BbdChorusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoPhaseMode {
    AntiPhase,
    Quadrature,
    InPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayInterpolation {
    Linear,
    Hermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusMode {
    ModeI,
    ModeII,
    ModeIPlusII,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_shape: LfoShape,
    pub stereo_phase: StereoPhaseMode,
    pub interpolation: DelayInterpolation,
    pub feedback: f32,
    pub mix: f32,
    pub pre_filter_hz: f32,
    pub post_filter_hz: f32,
    pub drive: f32,
}

impl BbdChorusConfig {
    pub fn from_mode(mode: BbdChorusMode, sample_rate_hz: f32) -> Result<Self, BbdChorusError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_cap = sample_rate_hz * MAX_FILTER_NYQUIST_RATIO;
        let max_ms = (MAX_READ_DELAY_SAMPLES / sample_rate_hz) * 1000.0;
        let (
            base_delay_ms,
            depth_ms,
            lfo_rate_hz,
            lfo_shape,
            stereo_phase,
            feedback,
            mix,
            pre_hz,
            post_hz,
            drive,
        ): (
            f32,
            f32,
            f32,
            LfoShape,
            StereoPhaseMode,
            f32,
            f32,
            f32,
            f32,
            f32,
        ) = match mode {
            BbdChorusMode::ModeI => (
                3.2,
                1.6,
                0.513,
                LfoShape::Sine,
                StereoPhaseMode::AntiPhase,
                0.08,
                0.5,
                8_500.0,
                7_500.0,
                1.15,
            ),
            BbdChorusMode::ModeII => (
                3.5,
                2.2,
                0.863,
                LfoShape::Triangle,
                StereoPhaseMode::AntiPhase,
                0.14,
                0.55,
                8_000.0,
                6_800.0,
                1.25,
            ),
            BbdChorusMode::ModeIPlusII => (
                4.1,
                3.2,
                1.37,
                LfoShape::Triangle,
                StereoPhaseMode::Quadrature,
                0.22,
                0.65,
                7_200.0,
                6_000.0,
                1.4,
            ),
        };
        let safe_base = base_delay_ms.min(max_ms * 0.5).max(MIN_BASE_DELAY_MS);
        let safe_depth = depth_ms.min((max_ms - safe_base - 0.5).max(0.0));
        let cfg = Self {
            sample_rate_hz,
            base_delay_ms: safe_base,
            depth_ms: safe_depth,
            lfo_rate_hz,
            lfo_shape,
            stereo_phase,
            interpolation: DelayInterpolation::Hermite,
            feedback,
            mix,
            pre_filter_hz: pre_hz.min(nyquist_cap).max(MIN_FILTER_CUTOFF_HZ),
            post_filter_hz: post_hz.min(nyquist_cap).max(MIN_FILTER_CUTOFF_HZ),
            drive,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(BbdChorusError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_MOD_DEPTH_MS {
            return Err(BbdChorusError::InvalidDepthMs);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(BbdChorusError::InvalidLfoRateHz);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(BbdChorusError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BbdChorusError::InvalidMix);
        }
        let max_cutoff = self.sample_rate_hz * MAX_FILTER_NYQUIST_RATIO;
        if !self.pre_filter_hz.is_finite()
            || self.pre_filter_hz < MIN_FILTER_CUTOFF_HZ
            || self.pre_filter_hz > max_cutoff
        {
            return Err(BbdChorusError::InvalidFilterCutoffHz);
        }
        if !self.post_filter_hz.is_finite()
            || self.post_filter_hz < MIN_FILTER_CUTOFF_HZ
            || self.post_filter_hz > max_cutoff
        {
            return Err(BbdChorusError::InvalidFilterCutoffHz);
        }
        if !self.drive.is_finite() || self.drive < MIN_SAT_DRIVE || self.drive > MAX_SAT_DRIVE {
            return Err(BbdChorusError::InvalidDrive);
        }
        let max_delay_samples = (self.base_delay_ms + self.depth_ms) * 0.001 * self.sample_rate_hz;
        let min_delay_samples = (self.base_delay_ms - self.depth_ms) * 0.001 * self.sample_rate_hz;
        if max_delay_samples > MAX_READ_DELAY_SAMPLES || min_delay_samples < MIN_DELAY_SAMPLES {
            return Err(BbdChorusError::DelayRangeExceeded);
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), BbdChorusError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BbdChorusError::InvalidSampleRate);
    }
    Ok(())
}

fn wrap_phase(phase: f32) -> f32 {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    p
}

fn sin_reduced(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5040.0)
}

fn cos_reduced(x: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    1.0 - x2 * 0.5 + x4 * (1.0 / 24.0) - x6 * (1.0 / 720.0)
}

fn fast_sin_unit(phase: f32) -> f32 {
    let p = wrap_phase(phase);
    let quadrant = (p * 4.0) as u32;
    let frac = p * 4.0 - quadrant as f32;
    let angle = frac * HALF_PI;
    match quadrant & 3 {
        0 => sin_reduced(angle),
        1 => cos_reduced(angle),
        2 => -sin_reduced(angle),
        _ => -cos_reduced(angle),
    }
}

fn triangle_unit(phase: f32) -> f32 {
    let p = wrap_phase(phase);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

fn lfo_sample(phase: f32, shape: LfoShape) -> f32 {
    match shape {
        LfoShape::Sine => fast_sin_unit(phase),
        LfoShape::Triangle => triangle_unit(phase),
    }
}

fn fast_tan_ratio(normalized_freq: f32) -> f32 {
    let clamped = normalized_freq.clamp(0.0001, MAX_FILTER_NYQUIST_RATIO);
    let theta = clamped * PI;
    let s = sin_reduced(theta);
    let c = cos_reduced(theta).max(0.05);
    s / c
}

fn soft_clip_sat(x: f32, drive: f32) -> f32 {
    let u = (x * drive).clamp(-6.0, 6.0);
    let u2 = u * u;
    (u * (27.0 + u2) / (27.0 + 9.0 * u2)).clamp(-1.0, 1.0)
}

fn floor_i32(x: f32) -> i32 {
    let i = x as i32;
    if (i as f32) > x { i - 1 } else { i }
}

#[derive(Debug, Clone, Copy)]
struct BiquadLpf {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadLpf {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn configure(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let k = fast_tan_ratio(cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2 * k + k2);
        self.b0 = k2 * norm;
        self.b1 = 2.0 * self.b0;
        self.b2 = self.b0;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - SQRT2 * k + k2) * norm;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_index] = sample;
        self.write_index = (self.write_index + 1) & DELAY_MASK;
    }

    fn at_wrapped(&self, index: i32) -> f32 {
        let masked = index.rem_euclid(MAX_DELAY_SAMPLES as i32) as usize;
        self.buffer[masked]
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let pos = self.write_index as f32 - 1.0 - delay_samples;
        let idx = floor_i32(pos);
        let frac = pos - idx as f32;
        let y0 = self.at_wrapped(idx);
        let y1 = self.at_wrapped(idx + 1);
        y0 + (y1 - y0) * frac
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let pos = self.write_index as f32 - 1.0 - delay_samples;
        let idx = floor_i32(pos);
        let t = pos - idx as f32;
        let y0 = self.at_wrapped(idx - 1);
        let y1 = self.at_wrapped(idx);
        let y2 = self.at_wrapped(idx + 1);
        let y3 = self.at_wrapped(idx + 2);
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + c0
    }

    fn read(&self, delay_samples: f32, interpolation: DelayInterpolation) -> f32 {
        let clamped = delay_samples.clamp(MIN_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
        match interpolation {
            DelayInterpolation::Linear => self.read_linear(clamped),
            DelayInterpolation::Hermite => self.read_hermite(clamped),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BbdStereoChorus {
    config: BbdChorusConfig,
    delay_l: FixedDelayLine,
    delay_r: FixedDelayLine,
    pre_lpf_l: BiquadLpf,
    pre_lpf_r: BiquadLpf,
    post_lpf_l: BiquadLpf,
    post_lpf_r: BiquadLpf,
    lfo_phase: f32,
    lfo_inc: f32,
    fb_l: f32,
    fb_r: f32,
}

impl BbdStereoChorus {
    pub fn new(config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        config.validate()?;
        let mut instance = Self {
            config,
            delay_l: FixedDelayLine::new(),
            delay_r: FixedDelayLine::new(),
            pre_lpf_l: BiquadLpf::new(),
            pre_lpf_r: BiquadLpf::new(),
            post_lpf_l: BiquadLpf::new(),
            post_lpf_r: BiquadLpf::new(),
            lfo_phase: 0.0,
            lfo_inc: config.lfo_rate_hz / config.sample_rate_hz,
            fb_l: 0.0,
            fb_r: 0.0,
        };
        instance.sync_coefficients();
        Ok(instance)
    }

    pub fn from_mode(mode: BbdChorusMode, sample_rate_hz: f32) -> Result<Self, BbdChorusError> {
        let config = BbdChorusConfig::from_mode(mode, sample_rate_hz)?;
        Self::new(config)
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        self.config = config;
        self.sync_coefficients();
        Ok(())
    }

    pub fn apply_mode(&mut self, mode: BbdChorusMode) -> Result<(), BbdChorusError> {
        let config = BbdChorusConfig::from_mode(mode, self.config.sample_rate_hz)?;
        self.set_config(config)
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), BbdChorusError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(BbdChorusError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), BbdChorusError> {
        if !feedback.is_finite() || feedback < -MAX_FEEDBACK || feedback > MAX_FEEDBACK {
            return Err(BbdChorusError::InvalidFeedback);
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn config(&self) -> BbdChorusConfig {
        self.config
    }

    pub fn current_lfo_values(&self) -> (f32, f32) {
        let right_offset = match self.config.stereo_phase {
            StereoPhaseMode::AntiPhase => 0.5,
            StereoPhaseMode::Quadrature => 0.25,
            StereoPhaseMode::InPhase => 0.0,
        };
        let l = lfo_sample(self.lfo_phase, self.config.lfo_shape);
        let r = lfo_sample(
            wrap_phase(self.lfo_phase + right_offset),
            self.config.lfo_shape,
        );
        (l, r)
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.pre_lpf_l.reset();
        self.pre_lpf_r.reset();
        self.post_lpf_l.reset();
        self.post_lpf_r.reset();
        self.lfo_phase = 0.0;
        self.fb_l = 0.0;
        self.fb_r = 0.0;
    }

    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (lfo_l, lfo_r) = self.current_lfo_values();
        let base_samples = self.config.base_delay_ms * 0.001 * self.config.sample_rate_hz;
        let depth_samples = self.config.depth_ms * 0.001 * self.config.sample_rate_hz;
        let delay_l_samples = base_samples + lfo_l * depth_samples;
        let delay_r_samples = base_samples + lfo_r * depth_samples;

        let driven_l = soft_clip_sat(
            self.pre_lpf_l
                .process(in_l + self.fb_l * self.config.feedback),
            self.config.drive,
        );
        let driven_r = soft_clip_sat(
            self.pre_lpf_r
                .process(in_r + self.fb_r * self.config.feedback),
            self.config.drive,
        );

        self.delay_l.write(driven_l);
        self.delay_r.write(driven_r);

        let raw_wet_l = self
            .delay_l
            .read(delay_l_samples, self.config.interpolation);
        let raw_wet_r = self
            .delay_r
            .read(delay_r_samples, self.config.interpolation);

        let wet_l = self.post_lpf_l.process(raw_wet_l);
        let wet_r = self.post_lpf_r.process(raw_wet_r);

        self.fb_l = wet_l;
        self.fb_r = wet_r;
        self.lfo_phase = wrap_phase(self.lfo_phase + self.lfo_inc);

        let mix = self.config.mix;
        let dry = 1.0 - mix;
        (in_l * dry + wet_l * mix, in_r * dry + wet_r * mix)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BbdChorusError> {
        if left.len() != right.len() {
            return Err(BbdChorusError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(BbdChorusError::NonFiniteInput);
            }
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn sync_coefficients(&mut self) {
        self.lfo_inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.pre_lpf_l
            .configure(self.config.sample_rate_hz, self.config.pre_filter_hz);
        self.pre_lpf_r
            .configure(self.config.sample_rate_hz, self.config.pre_filter_hz);
        self.post_lpf_l
            .configure(self.config.sample_rate_hz, self.config.post_filter_hz);
        self.post_lpf_r
            .configure(self.config.sample_rate_hz, self.config.post_filter_hz);
    }
}

#[cfg(test)]
mod tests;
