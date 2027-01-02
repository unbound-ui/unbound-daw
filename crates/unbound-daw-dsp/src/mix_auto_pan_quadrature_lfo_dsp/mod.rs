#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = 2.0 * PI_F64;
const HALF_PI_F64: f64 = 0.5 * PI_F64;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_RATE_HZ: f32 = 1.0;
const DEFAULT_PHASE_OFFSET_DEG: f32 = 90.0;
const DEFAULT_DEPTH: f32 = 0.75;
const DEFAULT_DEPTH_SMOOTH_MS: f32 = 20.0;
const DEFAULT_STEREO_WIDTH: f32 = 1.0;
const MAX_STEREO_WIDTH: f32 = 2.0;
const INV_SQRT_HALF_F64: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoPanError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidPhaseOffsetDeg,
    InvalidDepth,
    InvalidSmoothingMs,
    InvalidStereoWidth,
    InvalidBufferLength,
}

impl fmt::Display for AutoPanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为大于零的有限值",
            Self::InvalidRateHz => "低频振荡器频率无效，必须为非负有限值且低于奈奎斯特频率",
            Self::InvalidPhaseOffsetDeg => "正交相位差无效，必须为有限值",
            Self::InvalidDepth => "调制深度无效，必须位于 0.0 到 1.0 之间",
            Self::InvalidSmoothingMs => "平滑时间常数无效，必须为非负有限值",
            Self::InvalidStereoWidth => "立体声宽度无效，必须位于 0.0 到 2.0 之间",
            Self::InvalidBufferLength => "声道缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanLaw {
    #[default]
    ConstantPowerNeg3Db,
    ConstantPowerNeg4p5Db,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    SmoothSquare,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPanConfig {
    pub sample_rate_hz: f32,
    pub rate_hz: f32,
    pub phase_offset_deg: f32,
    pub depth: f32,
    pub depth_smooth_ms: f32,
    pub stereo_width: f32,
    pub pan_law: PanLaw,
    pub waveform: LfoWaveform,
}

impl Default for AutoPanConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: DEFAULT_RATE_HZ,
            phase_offset_deg: DEFAULT_PHASE_OFFSET_DEG,
            depth: DEFAULT_DEPTH,
            depth_smooth_ms: DEFAULT_DEPTH_SMOOTH_MS,
            stereo_width: DEFAULT_STEREO_WIDTH,
            pan_law: PanLaw::default(),
            waveform: LfoWaveform::default(),
        }
    }
}

impl AutoPanConfig {
    pub fn validate(&self) -> Result<(), AutoPanError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(AutoPanError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz >= nyquist {
            return Err(AutoPanError::InvalidRateHz);
        }
        if !self.phase_offset_deg.is_finite() {
            return Err(AutoPanError::InvalidPhaseOffsetDeg);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(AutoPanError::InvalidDepth);
        }
        if !self.depth_smooth_ms.is_finite() || self.depth_smooth_ms < 0.0 {
            return Err(AutoPanError::InvalidSmoothingMs);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(AutoPanError::InvalidStereoWidth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPanFrame {
    pub left: f32,
    pub right: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub pan_left: f32,
    pub pan_right: f32,
    pub smoothed_depth: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct QuadratureLfoAutoPan {
    config: AutoPanConfig,
    phase_turns: f64,
    phase_inc: f64,
    smoothed_depth: f32,
    depth_coeff: f32,
}

impl QuadratureLfoAutoPan {
    pub fn new(config: AutoPanConfig) -> Result<Self, AutoPanError> {
        config.validate()?;
        let phase_inc = (config.rate_hz as f64) / (config.sample_rate_hz as f64);
        let depth_coeff = compute_smoothing_coeff(config.depth_smooth_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            phase_turns: 0.0,
            phase_inc,
            smoothed_depth: config.depth,
            depth_coeff,
        })
    }

    pub fn config(&self) -> AutoPanConfig {
        self.config
    }

    pub fn current_phase_turns(&self) -> f64 {
        self.phase_turns
    }

    pub fn current_smoothed_depth(&self) -> f32 {
        self.smoothed_depth
    }

    pub fn reset(&mut self) {
        self.phase_turns = 0.0;
        self.smoothed_depth = self.config.depth;
    }

    pub fn reset_with_phase(&mut self, phase_turns: f64) {
        self.phase_turns = if phase_turns.is_finite() {
            wrap_turns(phase_turns)
        } else {
            0.0
        };
        self.smoothed_depth = self.config.depth;
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), AutoPanError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !rate_hz.is_finite() || rate_hz < 0.0 || rate_hz >= nyquist {
            return Err(AutoPanError::InvalidRateHz);
        }
        self.config.rate_hz = rate_hz;
        self.phase_inc = (rate_hz as f64) / (self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn set_phase_offset_deg(&mut self, phase_offset_deg: f32) -> Result<(), AutoPanError> {
        if !phase_offset_deg.is_finite() {
            return Err(AutoPanError::InvalidPhaseOffsetDeg);
        }
        self.config.phase_offset_deg = phase_offset_deg;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), AutoPanError> {
        if !depth.is_finite() || depth < 0.0 || depth > 1.0 {
            return Err(AutoPanError::InvalidDepth);
        }
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_depth_smooth_ms(&mut self, depth_smooth_ms: f32) -> Result<(), AutoPanError> {
        if !depth_smooth_ms.is_finite() || depth_smooth_ms < 0.0 {
            return Err(AutoPanError::InvalidSmoothingMs);
        }
        self.config.depth_smooth_ms = depth_smooth_ms;
        self.depth_coeff = compute_smoothing_coeff(depth_smooth_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_stereo_width(&mut self, stereo_width: f32) -> Result<(), AutoPanError> {
        if !stereo_width.is_finite() || stereo_width < 0.0 || stereo_width > MAX_STEREO_WIDTH {
            return Err(AutoPanError::InvalidStereoWidth);
        }
        self.config.stereo_width = stereo_width;
        Ok(())
    }

    pub fn set_pan_law(&mut self, pan_law: PanLaw) {
        self.config.pan_law = pan_law;
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
    }

    pub fn process_sample(&mut self, input_left: f32, input_right: f32) -> AutoPanFrame {
        let in_l = if input_left.is_finite() {
            input_left
        } else {
            0.0
        };
        let in_r = if input_right.is_finite() {
            input_right
        } else {
            0.0
        };

        let phase_l = self.phase_turns;
        let phase_r = wrap_turns(phase_l + (self.config.phase_offset_deg as f64) / 360.0);

        let lfo_left = evaluate_lfo(phase_l, self.config.waveform);
        let lfo_right = evaluate_lfo(phase_r, self.config.waveform);

        self.smoothed_depth += self.depth_coeff * (self.config.depth - self.smoothed_depth);
        let depth = clamp_f32(self.smoothed_depth, 0.0, 1.0);

        let pan_left = clamp_f32(lfo_left * depth, -1.0, 1.0);
        let pan_right = clamp_f32(lfo_right * depth, -1.0, 1.0);

        let norm = center_gain_inverse(self.config.pan_law);
        let gain_l = compute_pan_gains(pan_left, self.config.pan_law).0 * norm;
        let gain_r = compute_pan_gains(pan_right, self.config.pan_law).1 * norm;

        let panned_l = in_l * gain_l;
        let panned_r = in_r * gain_r;

        let mid = 0.5 * (panned_l + panned_r);
        let side = 0.5 * (panned_l - panned_r) * self.config.stereo_width;
        let left = mid + side;
        let right = mid - side;

        self.phase_turns = wrap_turns(self.phase_turns + self.phase_inc);

        AutoPanFrame {
            left,
            right,
            lfo_left,
            lfo_right,
            pan_left,
            pan_right,
            smoothed_depth: depth,
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutoPanError> {
        if left.len() != right.len() {
            return Err(AutoPanError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let frame = self.process_sample(*l, *r);
            *l = frame.left;
            *r = frame.right;
        }
        Ok(())
    }

    pub fn process_mono_to_stereo(
        &mut self,
        mono: &[f32],
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutoPanError> {
        if mono.len() != left.len() || mono.len() != right.len() {
            return Err(AutoPanError::InvalidBufferLength);
        }
        for ((&m, l), r) in mono.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
            let sample = if m.is_finite() { m } else { 0.0 };
            let lfo_left = evaluate_lfo(self.phase_turns, self.config.waveform);
            self.smoothed_depth += self.depth_coeff * (self.config.depth - self.smoothed_depth);
            let depth = clamp_f32(self.smoothed_depth, 0.0, 1.0);
            let pan = clamp_f32(lfo_left * depth, -1.0, 1.0);
            let (gl, gr) = compute_pan_gains(pan, self.config.pan_law);
            let panned_l = sample * gl;
            let panned_r = sample * gr;
            let mid = 0.5 * (panned_l + panned_r);
            let side = 0.5 * (panned_l - panned_r) * self.config.stereo_width;
            *l = mid + side;
            *r = mid - side;
            self.phase_turns = wrap_turns(self.phase_turns + self.phase_inc);
        }
        Ok(())
    }
}

pub fn evaluate_lfo(phase_turns: f64, waveform: LfoWaveform) -> f32 {
    let wrapped = wrap_turns(phase_turns);
    let value = match waveform {
        LfoWaveform::Sine => sin_turns_f64(wrapped),
        LfoWaveform::Triangle => {
            if wrapped < 0.25 {
                4.0 * wrapped
            } else if wrapped < 0.75 {
                2.0 - 4.0 * wrapped
            } else {
                4.0 * wrapped - 4.0
            }
        }
        LfoWaveform::SmoothSquare => {
            let s = sin_turns_f64(wrapped);
            let k = 4.0;
            let raw = (k * s) / sqrt_f64(1.0 + (k * s) * (k * s));
            let scale = k / sqrt_f64(1.0 + k * k);
            raw / scale
        }
    };
    clamp_f32(value as f32, -1.0, 1.0)
}

pub fn compute_pan_gains(pan: f32, law: PanLaw) -> (f32, f32) {
    let p = clamp_f32(if pan.is_finite() { pan } else { 0.0 }, -1.0, 1.0) as f64;
    let u = 0.5 * (p + 1.0);
    let angle = u * HALF_PI_F64;
    match law {
        PanLaw::ConstantPowerNeg3Db => {
            let gl = cos_rad_f64(angle);
            let gr = sin_rad_f64(angle);
            (gl as f32, gr as f32)
        }
        PanLaw::ConstantPowerNeg4p5Db => {
            let lin_l = 1.0 - u;
            let lin_r = u;
            let cp_l = cos_rad_f64(angle);
            let cp_r = sin_rad_f64(angle);
            let gl = sqrt_f64(lin_l * cp_l);
            let gr = sqrt_f64(lin_r * cp_r);
            (gl as f32, gr as f32)
        }
        PanLaw::Linear => ((1.0 - u) as f32, u as f32),
    }
}

fn center_gain_inverse(law: PanLaw) -> f32 {
    match law {
        PanLaw::ConstantPowerNeg3Db => INV_SQRT_HALF_F64 as f32,
        PanLaw::ConstantPowerNeg4p5Db => {
            let center = sqrt_f64(0.5 * cos_rad_f64(0.25 * PI_F64));
            (1.0 / center) as f32
        }
        PanLaw::Linear => 2.0,
    }
}

fn compute_smoothing_coeff(smooth_ms: f32, sample_rate_hz: f32) -> f32 {
    if smooth_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smooth_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if tau_samples <= 0.0 {
        return 1.0;
    }
    let exponent = 1.0 / tau_samples;
    let coeff = 1.0 - exp_neg_f64(exponent);
    clamp_f32(coeff as f32, 0.0, 1.0)
}

fn wrap_turns(turns: f64) -> f64 {
    let mut wrapped = turns - floor_f64(turns);
    if wrapped >= 1.0 || wrapped < 0.0 {
        wrapped = 0.0;
    }
    wrapped
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let truncated_f64 = truncated as f64;
    if truncated_f64 > x {
        truncated_f64 - 1.0
    } else {
        truncated_f64
    }
}

fn clamp_f32(x: f32, min_val: f32, max_val: f32) -> f32 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn sin_turns_f64(phase_turns: f64) -> f64 {
    let w = wrap_turns(phase_turns);
    let shifted = if w > 0.5 { w - 1.0 } else { w };
    let folded = if shifted > 0.25 {
        0.5 - shifted
    } else if shifted < -0.25 {
        -0.5 - shifted
    } else {
        shifted
    };
    sin_rad_f64(folded * TWO_PI_F64)
}

fn sin_rad_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 - x2 / 156.0;
    acc = 1.0 - (x2 / 110.0) * acc;
    acc = 1.0 - (x2 / 72.0) * acc;
    acc = 1.0 - (x2 / 42.0) * acc;
    acc = 1.0 - (x2 / 20.0) * acc;
    acc = 1.0 - (x2 / 6.0) * acc;
    x * acc
}

fn cos_rad_f64(x: f64) -> f64 {
    sin_turns_f64((x / TWO_PI_F64) + 0.25)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn exp_neg_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x > 700.0 {
        return 0.0;
    }
    let s = x / 64.0;
    let mut t = 1.0 - s / 5.0;
    t = 1.0 - (s / 4.0) * t;
    t = 1.0 - (s / 3.0) * t;
    t = 1.0 - (s / 2.0) * t;
    t = 1.0 - s * t;
    let mut r = t;
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r *= r;
    r
}

#[cfg(test)]
mod tests;
