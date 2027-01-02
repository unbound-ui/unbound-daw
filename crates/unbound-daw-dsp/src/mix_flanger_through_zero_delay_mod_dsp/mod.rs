#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BASE_DELAY_MS: f32 = 0.2;
const MAX_BASE_DELAY_MS: f32 = 15.0;
const MAX_DEPTH_MS: f32 = 15.0;
const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 20.0;
const MAX_ABS_FEEDBACK: f32 = 0.95;
const MAX_OUTPUT_TRIM: f32 = 2.0;
const CUBIC_GUARD_SAMPLES: f32 = 4.0;
const SMOOTH_TIME_MS: f32 = 5.0;
const TAU_F64: f64 = PI * 2.0;
const HALF_PI_F64: f64 = PI * 0.5;
const ZERO_CROSS_EPS: f32 = 1e-6;

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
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

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i64;
    let tf = truncated as f32;
    if tf > x { tf - 1.0 } else { tf }
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let tf = truncated as f64;
    if tf > x { tf - 1.0 } else { tf }
}

fn sin_f64(radians: f64) -> f64 {
    let k = floor_f64((radians + PI) / TAU_F64);
    let mut x = radians - k * TAU_F64;
    if x > HALF_PI_F64 {
        x = PI - x;
    } else if x < -HALF_PI_F64 {
        x = -PI - x;
    }
    let x2 = x * x;
    let p = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0))));
    x * p
}

fn exp_neg_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 40.0 {
        return 0.0;
    }
    let steps = 8;
    let scaled = x / 256.0;
    let mut e = 1.0 - scaled + scaled * scaled * 0.5 - scaled * scaled * scaled / 6.0
        + scaled * scaled * scaled * scaled / 24.0;
    if e < 0.0 {
        e = 0.0;
    }
    let mut idx = 0;
    while idx < steps {
        e *= e;
        idx += 1;
    }
    e
}

fn tanh_soft_f32(x: f32) -> f32 {
    let xc = clamp_f64(x as f64, -4.0, 4.0);
    let x2 = xc * xc;
    let num = xc * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    clamp_f32((num / den) as f32, -1.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerError {
    InvalidSampleRate,
    InvalidBaseDelay,
    InvalidDepth,
    DepthExceedsBaseDelay,
    InvalidRate,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoPhase,
    InvalidManualOffset,
    InvalidOutputTrim,
    BufferTooShort,
    NonFiniteInput,
    ChannelLengthMismatch,
}

impl FlangerError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且处于 8000 到 384000 Hz 范围内",
            Self::InvalidBaseDelay => "基准延迟时间必须为有限值且处于 0.2 到 15.0 ms 范围内",
            Self::InvalidDepth => "调制深度必须为有限值且处于 0.0 到 15.0 ms 范围内",
            Self::DepthExceedsBaseDelay => "调制深度不能超过基准延迟时间",
            Self::InvalidRate => "调制频率必须为有限值且处于 0.01 到 20.0 Hz 范围内",
            Self::InvalidFeedback => "反馈系数必须为有限值且处于 -0.95 到 0.95 范围内",
            Self::InvalidMix => "干湿混合比例必须为有限值且处于 0.0 到 1.0 范围内",
            Self::InvalidStereoPhase => "立体声相位差必须为有限值且处于 0.0 到 180.0 度范围内",
            Self::InvalidManualOffset => "手动延迟偏移必须为有限值且处于 -1.0 到 1.0 范围内",
            Self::InvalidOutputTrim => "输出增益必须为有限值且处于 0.0 到 2.0 范围内",
            Self::BufferTooShort => "延迟缓冲区容量不足以覆盖当前采样率下的最大延迟",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for FlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    RampUp,
    RampDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityMode {
    Additive,
    Subtractive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroFlangerConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_phase_deg: f32,
    pub manual_offset: f32,
    pub output_trim: f32,
    pub waveform: LfoWaveform,
    pub polarity: PolarityMode,
}

impl Default for ThroughZeroFlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            base_delay_ms: 2.5,
            depth_ms: 2.5,
            rate_hz: 0.35,
            feedback: 0.35,
            mix: 0.5,
            stereo_phase_deg: 90.0,
            manual_offset: 0.0,
            output_trim: 1.0,
            waveform: LfoWaveform::Sine,
            polarity: PolarityMode::Subtractive,
        }
    }
}

impl ThroughZeroFlangerConfig {
    pub fn validate(&self) -> Result<(), FlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(FlangerError::InvalidBaseDelay);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(FlangerError::InvalidDepth);
        }
        if self.depth_ms > self.base_delay_ms {
            return Err(FlangerError::DepthExceedsBaseDelay);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(FlangerError::InvalidRate);
        }
        if !self.feedback.is_finite() || abs_f32(self.feedback) > MAX_ABS_FEEDBACK {
            return Err(FlangerError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(FlangerError::InvalidMix);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 180.0
        {
            return Err(FlangerError::InvalidStereoPhase);
        }
        if !self.manual_offset.is_finite() || abs_f32(self.manual_offset) > 1.0 {
            return Err(FlangerError::InvalidManualOffset);
        }
        if !self.output_trim.is_finite()
            || self.output_trim < 0.0
            || self.output_trim > MAX_OUTPUT_TRIM
        {
            return Err(FlangerError::InvalidOutputTrim);
        }
        let max_delay_samples = (self.base_delay_ms + self.depth_ms) * 0.001 * self.sample_rate_hz
            + CUBIC_GUARD_SAMPLES;
        if !max_delay_samples.is_finite() || max_delay_samples >= (MAX_DELAY_SAMPLES - 1) as f32 {
            return Err(FlangerError::BufferTooShort);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossingTelemetry {
    pub dry_delay_samples: f32,
    pub wet_delay_samples: f32,
    pub relative_offset_samples: f32,
    pub is_wet_leading: bool,
    pub zero_crossing_count: u64,
    pub last_cross_detected: bool,
}

#[derive(Debug, Clone)]
pub struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl DelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    pub fn capacity(&self) -> usize {
        MAX_DELAY_SAMPLES
    }

    pub fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;
    }

    fn fetch_offset(&self, offset: usize) -> f32 {
        let idx = (self.write_pos + MAX_DELAY_SAMPLES - 1 - (offset % MAX_DELAY_SAMPLES))
            % MAX_DELAY_SAMPLES;
        self.buffer[idx]
    }

    pub fn read_linear(&self, delay_samples: f32) -> f32 {
        let clamped = clamp_f32(delay_samples, 0.0, (MAX_DELAY_SAMPLES - 2) as f32);
        let base = floor_f32(clamped);
        let frac = clamped - base;
        let idx = base as usize;
        let s0 = self.fetch_offset(idx);
        let s1 = self.fetch_offset(idx + 1);
        s0 + (s1 - s0) * frac
    }

    pub fn read_cubic(&self, delay_samples: f32) -> f32 {
        let clamped = clamp_f32(delay_samples, 1.0, (MAX_DELAY_SAMPLES - 3) as f32);
        let base = floor_f32(clamped);
        let t = clamped - base;
        let idx = base as usize;
        let xm1 = self.fetch_offset(idx - 1);
        let x0 = self.fetch_offset(idx);
        let x1 = self.fetch_offset(idx + 1);
        let x2 = self.fetch_offset(idx + 2);
        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        ((c3 * t + c2) * t + c1) * t + c0
    }
}

impl Default for DelayLine {
    fn default() -> Self {
        Self::new()
    }
}

fn evaluate_lfo(waveform: LfoWaveform, phase: f64) -> f32 {
    let p = phase - floor_f64(phase);
    let val = match waveform {
        LfoWaveform::Sine => sin_f64(p * TAU_F64),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::RampUp => p * 2.0 - 1.0,
        LfoWaveform::RampDown => 1.0 - p * 2.0,
    };
    clamp_f32(val as f32, -1.0, 1.0)
}

fn compute_smooth_coeff(sample_rate_hz: f32) -> f32 {
    let tau_samples = SMOOTH_TIME_MS * 0.001 * sample_rate_hz;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    let alpha = 1.0 - exp_neg_f64(1.0 / (tau_samples as f64));
    clamp_f32(alpha as f32, 0.0001, 1.0)
}

fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> f32 {
    ms * 0.001 * sample_rate_hz
}

#[derive(Debug, Clone)]
pub struct ThroughZeroFlanger {
    config: ThroughZeroFlangerConfig,
    dry_left: DelayLine,
    dry_right: DelayLine,
    wet_left: DelayLine,
    wet_right: DelayLine,
    lfo_phase: f64,
    prev_fb_left: f32,
    prev_fb_right: f32,
    smoothed_base_samples: f32,
    smoothed_depth_samples: f32,
    smoothed_mix: f32,
    smoothed_feedback: f32,
    smoothed_manual: f32,
    smooth_coeff: f32,
    last_dry_delay_left: f32,
    last_wet_delay_left: f32,
    last_dry_delay_right: f32,
    last_wet_delay_right: f32,
    prev_offset_left: f32,
    prev_offset_right: f32,
    has_prev_offset: bool,
    zero_crossing_count_left: u64,
    zero_crossing_count_right: u64,
    last_cross_left: bool,
    last_cross_right: bool,
}

impl ThroughZeroFlanger {
    pub fn new(config: ThroughZeroFlangerConfig) -> Result<Self, FlangerError> {
        config.validate()?;
        let base_samples = ms_to_samples(config.base_delay_ms, config.sample_rate_hz);
        let depth_samples = ms_to_samples(config.depth_ms, config.sample_rate_hz);
        Ok(Self {
            smooth_coeff: compute_smooth_coeff(config.sample_rate_hz),
            config,
            dry_left: DelayLine::new(),
            dry_right: DelayLine::new(),
            wet_left: DelayLine::new(),
            wet_right: DelayLine::new(),
            lfo_phase: 0.0,
            prev_fb_left: 0.0,
            prev_fb_right: 0.0,
            smoothed_base_samples: base_samples,
            smoothed_depth_samples: depth_samples,
            smoothed_mix: config.mix,
            smoothed_feedback: config.feedback,
            smoothed_manual: config.manual_offset,
            last_dry_delay_left: base_samples,
            last_wet_delay_left: base_samples,
            last_dry_delay_right: base_samples,
            last_wet_delay_right: base_samples,
            prev_offset_left: 0.0,
            prev_offset_right: 0.0,
            has_prev_offset: false,
            zero_crossing_count_left: 0,
            zero_crossing_count_right: 0,
            last_cross_left: false,
            last_cross_right: false,
        })
    }

    pub fn config(&self) -> &ThroughZeroFlangerConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ThroughZeroFlangerConfig) -> Result<(), FlangerError> {
        config.validate()?;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.dry_left.reset();
        self.dry_right.reset();
        self.wet_left.reset();
        self.wet_right.reset();
        self.lfo_phase = 0.0;
        self.prev_fb_left = 0.0;
        self.prev_fb_right = 0.0;
        let base_samples = ms_to_samples(self.config.base_delay_ms, self.config.sample_rate_hz);
        let depth_samples = ms_to_samples(self.config.depth_ms, self.config.sample_rate_hz);
        self.smoothed_base_samples = base_samples;
        self.smoothed_depth_samples = depth_samples;
        self.smoothed_mix = self.config.mix;
        self.smoothed_feedback = self.config.feedback;
        self.smoothed_manual = self.config.manual_offset;
        self.last_dry_delay_left = base_samples;
        self.last_wet_delay_left = base_samples;
        self.last_dry_delay_right = base_samples;
        self.last_wet_delay_right = base_samples;
        self.prev_offset_left = 0.0;
        self.prev_offset_right = 0.0;
        self.has_prev_offset = false;
        self.zero_crossing_count_left = 0;
        self.zero_crossing_count_right = 0;
        self.last_cross_left = false;
        self.last_cross_right = false;
    }

    pub fn current_lfo_phase(&self) -> f64 {
        self.lfo_phase
    }

    pub fn zero_crossing_count_left(&self) -> u64 {
        self.zero_crossing_count_left
    }

    pub fn zero_crossing_count_right(&self) -> u64 {
        self.zero_crossing_count_right
    }

    pub fn telemetry_left(&self) -> ZeroCrossingTelemetry {
        let offset = self.last_wet_delay_left - self.last_dry_delay_left;
        ZeroCrossingTelemetry {
            dry_delay_samples: self.last_dry_delay_left,
            wet_delay_samples: self.last_wet_delay_left,
            relative_offset_samples: offset,
            is_wet_leading: offset < -ZERO_CROSS_EPS,
            zero_crossing_count: self.zero_crossing_count_left,
            last_cross_detected: self.last_cross_left,
        }
    }

    pub fn telemetry_right(&self) -> ZeroCrossingTelemetry {
        let offset = self.last_wet_delay_right - self.last_dry_delay_right;
        ZeroCrossingTelemetry {
            dry_delay_samples: self.last_dry_delay_right,
            wet_delay_samples: self.last_wet_delay_right,
            relative_offset_samples: offset,
            is_wet_leading: offset < -ZERO_CROSS_EPS,
            zero_crossing_count: self.zero_crossing_count_right,
            last_cross_detected: self.last_cross_right,
        }
    }

    fn detect_crossing(prev_offset: f32, curr_offset: f32) -> bool {
        (prev_offset < -ZERO_CROSS_EPS && curr_offset >= -ZERO_CROSS_EPS)
            || (prev_offset > ZERO_CROSS_EPS && curr_offset <= ZERO_CROSS_EPS)
    }

    fn update_smoothing(&mut self) {
        let c = self.smooth_coeff;
        let target_base = ms_to_samples(self.config.base_delay_ms, self.config.sample_rate_hz);
        let target_depth = ms_to_samples(self.config.depth_ms, self.config.sample_rate_hz);
        self.smoothed_base_samples += c * (target_base - self.smoothed_base_samples);
        self.smoothed_depth_samples += c * (target_depth - self.smoothed_depth_samples);
        self.smoothed_mix += c * (self.config.mix - self.smoothed_mix);
        self.smoothed_feedback += c * (self.config.feedback - self.smoothed_feedback);
        self.smoothed_manual += c * (self.config.manual_offset - self.smoothed_manual);
    }

    fn mix_pair(&self, dry_out: f32, wet_out: f32) -> f32 {
        let wet_signed = match self.config.polarity {
            PolarityMode::Additive => wet_out,
            PolarityMode::Subtractive => -wet_out,
        };
        let dry_gain = 1.0 - self.smoothed_mix;
        let wet_gain = self.smoothed_mix;
        (dry_gain * dry_out + wet_gain * wet_signed) * self.config.output_trim
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> Result<(f32, f32), FlangerError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(FlangerError::NonFiniteInput);
        }
        self.update_smoothing();

        let phase_l = self.lfo_phase;
        let phase_r = phase_l + (self.config.stereo_phase_deg as f64) / 360.0;
        let lfo_l = evaluate_lfo(self.config.waveform, phase_l);
        let lfo_r = evaluate_lfo(self.config.waveform, phase_r);

        let mod_l = clamp_f32(lfo_l + self.smoothed_manual, -1.0, 1.0);
        let mod_r = clamp_f32(lfo_r + self.smoothed_manual, -1.0, 1.0);

        let d_dry = clamp_f32(
            self.smoothed_base_samples,
            1.0,
            (MAX_DELAY_SAMPLES - 3) as f32,
        );
        let max_swing = self.smoothed_depth_samples;
        let d_wet_l = clamp_f32(
            d_dry + mod_l * max_swing,
            1.0,
            (MAX_DELAY_SAMPLES - 3) as f32,
        );
        let d_wet_r = clamp_f32(
            d_dry + mod_r * max_swing,
            1.0,
            (MAX_DELAY_SAMPLES - 3) as f32,
        );

        self.dry_left.push(left);
        self.dry_right.push(right);

        let fb_l = tanh_soft_f32(self.prev_fb_left * self.smoothed_feedback);
        let fb_r = tanh_soft_f32(self.prev_fb_right * self.smoothed_feedback);
        self.wet_left.push(left + fb_l);
        self.wet_right.push(right + fb_r);

        let dry_out_l = self.dry_left.read_cubic(d_dry);
        let dry_out_r = self.dry_right.read_cubic(d_dry);
        let wet_out_l = self.wet_left.read_cubic(d_wet_l);
        let wet_out_r = self.wet_right.read_cubic(d_wet_r);

        self.prev_fb_left = wet_out_l;
        self.prev_fb_right = wet_out_r;

        let out_l = self.mix_pair(dry_out_l, wet_out_l);
        let out_r = self.mix_pair(dry_out_r, wet_out_r);

        let offset_l = d_wet_l - d_dry;
        let offset_r = d_wet_r - d_dry;
        if self.has_prev_offset {
            self.last_cross_left = Self::detect_crossing(self.prev_offset_left, offset_l);
            self.last_cross_right = Self::detect_crossing(self.prev_offset_right, offset_r);
            if self.last_cross_left {
                self.zero_crossing_count_left = self.zero_crossing_count_left.saturating_add(1);
            }
            if self.last_cross_right {
                self.zero_crossing_count_right = self.zero_crossing_count_right.saturating_add(1);
            }
        } else {
            self.last_cross_left = false;
            self.last_cross_right = false;
            self.has_prev_offset = true;
        }
        self.prev_offset_left = offset_l;
        self.prev_offset_right = offset_r;
        self.last_dry_delay_left = d_dry;
        self.last_wet_delay_left = d_wet_l;
        self.last_dry_delay_right = d_dry;
        self.last_wet_delay_right = d_wet_r;

        let inc = (self.config.rate_hz as f64) / (self.config.sample_rate_hz as f64);
        self.lfo_phase = (self.lfo_phase + inc) - floor_f64(self.lfo_phase + inc);

        Ok((out_l, out_r))
    }

    pub fn process_mono(&mut self, input: f32) -> Result<f32, FlangerError> {
        let (left, _) = self.process_sample(input, input)?;
        Ok(left)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), FlangerError> {
        if left.len() != right.len() {
            return Err(FlangerError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
