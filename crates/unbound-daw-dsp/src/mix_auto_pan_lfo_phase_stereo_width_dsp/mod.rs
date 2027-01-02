#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_10_OVER_20: f64 = core::f64::consts::LN_10 / 20.0;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_STEREO_WIDTH: f64 = 2.0;
const MAX_PHASE_OFFSET_DEG: f64 = 360.0;
const MAX_FLOOR_MAGNITUDE: f64 = 9_007_199_254_740_992.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoPanError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidPhaseOffset,
    InvalidStereoWidth,
    InvalidSmoothingMs,
    InvalidInitialPhase,
    InvalidGainDb,
    InvalidPanPosition,
    NonFiniteInput,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl AutoPanError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正的有限值",
            Self::InvalidRateHz => "LFO 频率必须为非负有限值且低于奈奎斯特频率",
            Self::InvalidDepth => "调制深度必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidPhaseOffset => "左右声道相位偏移必须在 0.0 到 360.0 度之间且为有限值",
            Self::InvalidStereoWidth => "立体声宽度必须在 0.0 到 2.0 之间且为有限值",
            Self::InvalidSmoothingMs => "平滑时间常数必须为非负有限值",
            Self::InvalidInitialPhase => "初始相位必须为有限值",
            Self::InvalidGainDb => "输出增益必须在 -60.0 到 24.0 dB 之间且为有限值",
            Self::InvalidPanPosition => "声像位置必须在 -1.0 到 1.0 之间且为有限值",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for AutoPanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for AutoPanError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPanConfig {
    pub sample_rate: f64,
    pub rate_hz: f64,
    pub depth: f64,
    pub phase_offset_deg: f64,
    pub stereo_width: f64,
    pub depth_smoothing_ms: f64,
    pub waveform: LfoWaveform,
    pub output_gain_db: f64,
    pub initial_phase_turns: f64,
    pub bypass: bool,
}

impl Default for AutoPanConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            rate_hz: 1.0,
            depth: 0.5,
            phase_offset_deg: 180.0,
            stereo_width: 1.0,
            depth_smoothing_ms: 15.0,
            waveform: LfoWaveform::Sine,
            output_gain_db: 0.0,
            initial_phase_turns: 0.0,
            bypass: false,
        }
    }
}

impl AutoPanConfig {
    pub fn validate(&self) -> Result<(), AutoPanError> {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(AutoPanError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate;
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz >= nyquist {
            return Err(AutoPanError::InvalidRateHz);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(AutoPanError::InvalidDepth);
        }
        if !self.phase_offset_deg.is_finite()
            || !(0.0..=MAX_PHASE_OFFSET_DEG).contains(&self.phase_offset_deg)
        {
            return Err(AutoPanError::InvalidPhaseOffset);
        }
        if !self.stereo_width.is_finite() || !(0.0..=MAX_STEREO_WIDTH).contains(&self.stereo_width)
        {
            return Err(AutoPanError::InvalidStereoWidth);
        }
        if !self.depth_smoothing_ms.is_finite() || self.depth_smoothing_ms < 0.0 {
            return Err(AutoPanError::InvalidSmoothingMs);
        }
        if !self.initial_phase_turns.is_finite() {
            return Err(AutoPanError::InvalidInitialPhase);
        }
        if !self.output_gain_db.is_finite()
            || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.output_gain_db)
        {
            return Err(AutoPanError::InvalidGainDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoPanSnapshot {
    pub phase_turns: f64,
    pub smoothed_depth: f64,
    pub left_pan: f64,
    pub right_pan: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl DepthSmoother {
    pub fn new(initial: f64, time_ms: f64, sample_rate: f64) -> Result<Self, AutoPanError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(AutoPanError::InvalidSampleRate);
        }
        if !initial.is_finite() || !(0.0..=1.0).contains(&initial) {
            return Err(AutoPanError::InvalidDepth);
        }
        if !time_ms.is_finite() || time_ms < 0.0 {
            return Err(AutoPanError::InvalidSmoothingMs);
        }
        Ok(Self {
            current: initial,
            target: initial,
            coeff: one_pole_coeff(time_ms, sample_rate),
        })
    }

    pub fn set_target(&mut self, target: f64) -> Result<(), AutoPanError> {
        if !target.is_finite() || !(0.0..=1.0).contains(&target) {
            return Err(AutoPanError::InvalidDepth);
        }
        self.target = target;
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, time_ms: f64, sample_rate: f64) -> Result<(), AutoPanError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(AutoPanError::InvalidSampleRate);
        }
        if !time_ms.is_finite() || time_ms < 0.0 {
            return Err(AutoPanError::InvalidSmoothingMs);
        }
        self.coeff = one_pole_coeff(time_ms, sample_rate);
        Ok(())
    }

    pub fn snap_to(&mut self, value: f64) -> Result<(), AutoPanError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(AutoPanError::InvalidDepth);
        }
        self.current = value;
        self.target = value;
        Ok(())
    }

    pub fn next_sample(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1e-12 {
            self.current = self.target;
        }
        self.current
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn target(&self) -> f64 {
        self.target
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AutoPanProcessor {
    config: AutoPanConfig,
    phase_turns: f64,
    phase_inc: f64,
    output_gain_lin: f64,
    depth_smoother: DepthSmoother,
    last_left_pan: f64,
    last_right_pan: f64,
    last_left_gain: f64,
    last_right_gain: f64,
    processed_frames: u64,
}

impl AutoPanProcessor {
    pub fn new(config: AutoPanConfig) -> Result<Self, AutoPanError> {
        config.validate()?;
        let depth_smoother =
            DepthSmoother::new(config.depth, config.depth_smoothing_ms, config.sample_rate)?;
        let phase_turns = wrap_unit_phase(config.initial_phase_turns);
        let (center_l, center_r) = equal_power_gains(0.0)?;
        Ok(Self {
            phase_inc: config.rate_hz / config.sample_rate,
            output_gain_lin: db_to_linear(config.output_gain_db),
            config,
            phase_turns,
            depth_smoother,
            last_left_pan: 0.0,
            last_right_pan: 0.0,
            last_left_gain: center_l,
            last_right_gain: center_r,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> AutoPanConfig {
        self.config
    }

    pub fn update_config(&mut self, config: AutoPanConfig) -> Result<(), AutoPanError> {
        config.validate()?;
        self.depth_smoother
            .set_smoothing_ms(config.depth_smoothing_ms, config.sample_rate)?;
        self.depth_smoother.set_target(config.depth)?;
        self.phase_inc = config.rate_hz / config.sample_rate;
        self.output_gain_lin = db_to_linear(config.output_gain_db);
        self.config = config;
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f64) -> Result<(), AutoPanError> {
        let nyquist = 0.5 * self.config.sample_rate;
        if !rate_hz.is_finite() || rate_hz < 0.0 || rate_hz >= nyquist {
            return Err(AutoPanError::InvalidRateHz);
        }
        self.config.rate_hz = rate_hz;
        self.phase_inc = rate_hz / self.config.sample_rate;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) -> Result<(), AutoPanError> {
        self.depth_smoother.set_target(depth)?;
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_depth_immediate(&mut self, depth: f64) -> Result<(), AutoPanError> {
        self.depth_smoother.snap_to(depth)?;
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_phase_offset_deg(&mut self, phase_offset_deg: f64) -> Result<(), AutoPanError> {
        if !phase_offset_deg.is_finite()
            || !(0.0..=MAX_PHASE_OFFSET_DEG).contains(&phase_offset_deg)
        {
            return Err(AutoPanError::InvalidPhaseOffset);
        }
        self.config.phase_offset_deg = phase_offset_deg;
        Ok(())
    }

    pub fn set_stereo_width(&mut self, stereo_width: f64) -> Result<(), AutoPanError> {
        if !stereo_width.is_finite() || !(0.0..=MAX_STEREO_WIDTH).contains(&stereo_width) {
            return Err(AutoPanError::InvalidStereoWidth);
        }
        self.config.stereo_width = stereo_width;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
    }

    pub fn set_output_gain_db(&mut self, output_gain_db: f64) -> Result<(), AutoPanError> {
        if !output_gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&output_gain_db) {
            return Err(AutoPanError::InvalidGainDb);
        }
        self.config.output_gain_db = output_gain_db;
        self.output_gain_lin = db_to_linear(output_gain_db);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.phase_turns = wrap_unit_phase(self.config.initial_phase_turns);
        let _ = self.depth_smoother.snap_to(self.config.depth);
        self.last_left_pan = 0.0;
        self.last_right_pan = 0.0;
        if let Ok((center_l, center_r)) = equal_power_gains(0.0) {
            self.last_left_gain = center_l;
            self.last_right_gain = center_r;
        }
        self.processed_frames = 0;
    }

    pub fn snapshot(&self) -> AutoPanSnapshot {
        AutoPanSnapshot {
            phase_turns: self.phase_turns,
            smoothed_depth: self.depth_smoother.current(),
            left_pan: self.last_left_pan,
            right_pan: self.last_right_pan,
            left_gain: self.last_left_gain,
            right_gain: self.last_right_gain,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), AutoPanError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(AutoPanError::NonFiniteInput);
        }
        if self.config.bypass {
            self.processed_frames = self.processed_frames.saturating_add(1);
            return Ok((left, right));
        }

        let depth = self.depth_smoother.next_sample();
        let offset_turns = self.config.phase_offset_deg / MAX_PHASE_OFFSET_DEG;
        let lfo_left = eval_lfo(self.config.waveform, self.phase_turns);
        let lfo_right = eval_lfo(self.config.waveform, self.phase_turns + offset_turns);

        let left_pan = (depth * lfo_left).clamp(-1.0, 1.0);
        let right_pan = (depth * lfo_right).clamp(-1.0, 1.0);

        let (left_gain, _) = equal_power_gains(left_pan)?;
        let (_, right_gain) = equal_power_gains(right_pan)?;

        let panned_l = left * left_gain;
        let panned_r = right * right_gain;
        let (wide_l, wide_r) = apply_stereo_width(panned_l, panned_r, self.config.stereo_width);

        let out_l = wide_l * self.output_gain_lin;
        let out_r = wide_r * self.output_gain_lin;

        self.last_left_pan = left_pan;
        self.last_right_pan = right_pan;
        self.last_left_gain = left_gain;
        self.last_right_gain = right_gain;
        self.phase_turns = wrap_unit_phase(self.phase_turns + self.phase_inc);
        self.processed_frames = self.processed_frames.saturating_add(1);

        Ok((out_l, out_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), AutoPanError> {
        if left.len() != right.len() {
            return Err(AutoPanError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutoPanError> {
        if left.len() != right.len() {
            return Err(AutoPanError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(f64::from(*l), f64::from(*r))?;
            *l = out_l as f32;
            *r = out_r as f32;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, interleaved: &mut [f32]) -> Result<(), AutoPanError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(AutoPanError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let (out_l, out_r) =
                self.process_frame(f64::from(interleaved[idx]), f64::from(interleaved[idx + 1]))?;
            interleaved[idx] = out_l as f32;
            interleaved[idx + 1] = out_r as f32;
            idx += 2;
        }
        Ok(())
    }
}

pub fn eval_lfo(waveform: LfoWaveform, turns: f64) -> f64 {
    match waveform {
        LfoWaveform::Sine => sin_turns(turns),
        LfoWaveform::Triangle => triangle_turns(turns),
    }
}

pub fn equal_power_gains(pan: f64) -> Result<(f64, f64), AutoPanError> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(AutoPanError::InvalidPanPosition);
    }
    let angle_turns = (pan + 1.0) * 0.125;
    let left_gain = cos_turns(angle_turns);
    let right_gain = sin_turns(angle_turns);
    Ok((left_gain, right_gain))
}

pub fn apply_stereo_width(left: f64, right: f64, width: f64) -> (f64, f64) {
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    (mid + side, mid - side)
}

pub fn db_to_linear(db: f64) -> f64 {
    let x = db * LN_10_OVER_20;
    exp_f64(x)
}

pub fn wrap_unit_phase(phase: f64) -> f64 {
    let frac = phase - floor_f64(phase);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

pub fn triangle_turns(turns: f64) -> f64 {
    let p = wrap_unit_phase(turns);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

pub fn sin_turns(turns: f64) -> f64 {
    let p = wrap_unit_phase(turns);
    let (reduced, sign) = if p <= 0.25 {
        (p, 1.0)
    } else if p <= 0.5 {
        (0.5 - p, 1.0)
    } else if p <= 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = reduced * TAU;
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let coeffs = [
        -1.0 / 6.0,
        -1.0 / 20.0,
        -1.0 / 42.0,
        -1.0 / 72.0,
        -1.0 / 110.0,
        -1.0 / 156.0,
        -1.0 / 210.0,
    ];
    for c in coeffs {
        term *= x2 * c;
        sum += term;
    }
    (sign * sum).clamp(-1.0, 1.0)
}

pub fn cos_turns(turns: f64) -> f64 {
    sin_turns(turns + 0.25)
}

fn one_pole_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let exponent = -1000.0 / (time_ms * sample_rate);
    (1.0 - exp_f64(exponent)).clamp(0.0, 1.0)
}

fn exp_f64(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    if x < 0.0 {
        let pos = exp_positive(-x);
        if pos == 0.0 { 0.0 } else { 1.0 / pos }
    } else {
        exp_positive(x)
    }
}

fn exp_positive(x: f64) -> f64 {
    let mut reduced = x;
    let mut halvings = 0u32;
    while reduced > 0.125 && halvings < 24 {
        reduced *= 0.5;
        halvings += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1u32;
    while idx <= 12 {
        term *= reduced / f64::from(idx);
        sum += term;
        idx += 1;
    }
    let mut step = 0u32;
    while step < halvings {
        sum *= sum;
        step += 1;
    }
    if sum.is_finite() { sum } else { PI * 0.0 }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= MAX_FLOOR_MAGNITUDE {
        return x;
    }
    let truncated = x as i64;
    let as_f64 = truncated as f64;
    if as_f64 > x { as_f64 - 1.0 } else { as_f64 }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[cfg(test)]
mod tests;
