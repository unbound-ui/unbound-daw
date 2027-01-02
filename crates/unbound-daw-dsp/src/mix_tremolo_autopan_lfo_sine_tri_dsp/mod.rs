#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_SMOOTHING_MS: f64 = 10_000.0;
const FULL_TURN_DEG: f64 = 360.0;
const QUARTER_TURN: f64 = 0.25;
const MAX_PAN_ANGLE: f64 = PI * 0.25;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Blended,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ModulationMode {
    Tremolo,
    AutoPan,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TremoloAutoPanError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidPhaseOffset,
    InvalidWaveformBlend,
    InvalidSmoothingMs,
    InvalidBufferLength,
    NonFiniteInput,
    InvalidPhase,
}

impl fmt::Display for TremoloAutoPanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidRateHz => "调制频率必须为有限非负数且低于奈奎斯特频率",
            Self::InvalidDepth => "调制深度必须为有限值且位于零到一之间",
            Self::InvalidPhaseOffset => "立体声相位差必须为有限值且位于零到三百六十度之间",
            Self::InvalidWaveformBlend => "波形混合比例必须为有限值且位于零到一之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限非负数且不超过上限",
            Self::InvalidBufferLength => "立体声缓冲区长度不一致或交错缓冲区长度为奇数",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::InvalidPhase => "相位值必须为有限数值",
        };
        f.write_str(message)
    }
}

impl core::error::Error for TremoloAutoPanError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TremoloAutoPanParams {
    pub sample_rate: f64,
    pub rate_hz: f64,
    pub depth: f64,
    pub phase_offset_deg: f64,
    pub waveform: LfoWaveform,
    pub waveform_blend: f64,
    pub mode: ModulationMode,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl Default for TremoloAutoPanParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            rate_hz: 4.0,
            depth: 0.5,
            phase_offset_deg: 180.0,
            waveform: LfoWaveform::Sine,
            waveform_blend: 0.0,
            mode: ModulationMode::Tremolo,
            smoothing_ms: 5.0,
            bypass: false,
        }
    }
}

impl TremoloAutoPanParams {
    pub fn validate(&self) -> Result<(), TremoloAutoPanError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(TremoloAutoPanError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz >= nyquist {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(TremoloAutoPanError::InvalidDepth);
        }
        if !self.phase_offset_deg.is_finite()
            || self.phase_offset_deg < 0.0
            || self.phase_offset_deg > FULL_TURN_DEG
        {
            return Err(TremoloAutoPanError::InvalidPhaseOffset);
        }
        if !self.waveform_blend.is_finite()
            || self.waveform_blend < 0.0
            || self.waveform_blend > 1.0
        {
            return Err(TremoloAutoPanError::InvalidWaveformBlend);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TremoloAutoPanError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LfoSnapshot {
    pub left_lfo: f64,
    pub right_lfo: f64,
    pub left_quadrature: f64,
    pub right_quadrature: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub phase: f64,
}

#[derive(Copy, Clone, Debug)]
pub struct TremoloAutoPanDsp {
    params: TremoloAutoPanParams,
    phase: f64,
    smoothed_rate_hz: f64,
    smoothed_depth: f64,
    smoothed_phase_offset_deg: f64,
    smoothed_blend: f64,
    smoothing_coeff: f64,
    total_frames: u64,
}

impl TremoloAutoPanDsp {
    pub fn new(params: TremoloAutoPanParams) -> Result<Self, TremoloAutoPanError> {
        params.validate()?;
        let smoothing_coeff = compute_smoothing_coeff(params.smoothing_ms, params.sample_rate);
        Ok(Self {
            params,
            phase: 0.0,
            smoothed_rate_hz: params.rate_hz,
            smoothed_depth: params.depth,
            smoothed_phase_offset_deg: params.phase_offset_deg,
            smoothed_blend: params.waveform_blend,
            smoothing_coeff,
            total_frames: 0,
        })
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.smoothed_rate_hz = self.params.rate_hz;
        self.smoothed_depth = self.params.depth;
        self.smoothed_phase_offset_deg = self.params.phase_offset_deg;
        self.smoothed_blend = self.params.waveform_blend;
        self.total_frames = 0;
    }

    pub fn set_params(&mut self, params: TremoloAutoPanParams) -> Result<(), TremoloAutoPanError> {
        params.validate()?;
        self.params = params;
        self.smoothing_coeff = compute_smoothing_coeff(params.smoothing_ms, params.sample_rate);
        Ok(())
    }

    pub fn set_phase(&mut self, phase: f64) -> Result<(), TremoloAutoPanError> {
        if !phase.is_finite() {
            return Err(TremoloAutoPanError::InvalidPhase);
        }
        self.phase = wrap_unit_phase(phase);
        Ok(())
    }

    pub fn params(&self) -> TremoloAutoPanParams {
        self.params
    }

    pub fn current_phase(&self) -> f64 {
        self.phase
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn snapshot(&self) -> LfoSnapshot {
        let right_phase =
            wrap_unit_phase(self.phase + self.smoothed_phase_offset_deg / FULL_TURN_DEG);
        let left_lfo = eval_waveform(self.phase, self.params.waveform, self.smoothed_blend);
        let right_lfo = eval_waveform(right_phase, self.params.waveform, self.smoothed_blend);
        let left_quadrature = eval_waveform(
            wrap_unit_phase(self.phase + QUARTER_TURN),
            self.params.waveform,
            self.smoothed_blend,
        );
        let right_quadrature = eval_waveform(
            wrap_unit_phase(right_phase + QUARTER_TURN),
            self.params.waveform,
            self.smoothed_blend,
        );
        let (left_gain, right_gain) = if self.params.bypass {
            (1.0, 1.0)
        } else {
            compute_gains(left_lfo, right_lfo, self.smoothed_depth, self.params.mode)
        };
        LfoSnapshot {
            left_lfo,
            right_lfo,
            left_quadrature,
            right_quadrature,
            left_gain,
            right_gain,
            phase: self.phase,
        }
    }

    pub fn process_frame(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), TremoloAutoPanError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(TremoloAutoPanError::NonFiniteInput);
        }
        self.advance_smoothers();
        let snap = self.snapshot();
        let out_left = left * snap.left_gain;
        let out_right = right * snap.right_gain;
        let phase_inc = self.smoothed_rate_hz / self.params.sample_rate;
        self.phase = wrap_unit_phase(self.phase + phase_inc);
        self.total_frames = self.total_frames.wrapping_add(1);
        Ok((out_left, out_right))
    }

    pub fn process_stereo_slice(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<usize, TremoloAutoPanError> {
        if left.len() != right.len() {
            return Err(TremoloAutoPanError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(left.len())
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f64],
    ) -> Result<usize, TremoloAutoPanError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(TremoloAutoPanError::InvalidBufferLength);
        }
        let frames = interleaved.len() / 2;
        let mut frame = 0;
        while frame < frames {
            let base = frame * 2;
            let (out_l, out_r) = self.process_frame(interleaved[base], interleaved[base + 1])?;
            interleaved[base] = out_l;
            interleaved[base + 1] = out_r;
            frame += 1;
        }
        Ok(frames)
    }

    fn advance_smoothers(&mut self) {
        let c = self.smoothing_coeff;
        self.smoothed_rate_hz += c * (self.params.rate_hz - self.smoothed_rate_hz);
        self.smoothed_depth += c * (self.params.depth - self.smoothed_depth);
        self.smoothed_phase_offset_deg +=
            c * (self.params.phase_offset_deg - self.smoothed_phase_offset_deg);
        self.smoothed_blend += c * (self.params.waveform_blend - self.smoothed_blend);
    }
}

pub fn evaluate_lfo_pair(
    phase: f64,
    phase_offset_deg: f64,
    waveform: LfoWaveform,
    waveform_blend: f64,
) -> (f64, f64) {
    let left_phase = wrap_unit_phase(phase);
    let right_phase = wrap_unit_phase(left_phase + phase_offset_deg / FULL_TURN_DEG);
    let blend = clamp_unit(waveform_blend);
    (
        eval_waveform(left_phase, waveform, blend),
        eval_waveform(right_phase, waveform, blend),
    )
}

pub fn compute_gains(
    left_lfo: f64,
    right_lfo: f64,
    depth: f64,
    mode: ModulationMode,
) -> (f64, f64) {
    let d = clamp_unit(depth);
    match mode {
        ModulationMode::Tremolo => {
            let left_mod = clamp_unit(0.5 * (1.0 - clamp_bipolar(left_lfo)));
            let right_mod = clamp_unit(0.5 * (1.0 - clamp_bipolar(right_lfo)));
            (1.0 - d * left_mod, 1.0 - d * right_mod)
        }
        ModulationMode::AutoPan => {
            let pan = clamp_bipolar(0.5 * (left_lfo - right_lfo));
            let angle = (pan * d + 1.0) * MAX_PAN_ANGLE;
            let unit_phase = angle / (2.0 * PI);
            let left_gain = cos_unit_phase(unit_phase);
            let right_gain = sin_unit_phase(unit_phase);
            (left_gain, right_gain)
        }
    }
}

fn eval_waveform(phase: f64, waveform: LfoWaveform, blend: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    match waveform {
        LfoWaveform::Sine => sin_unit_phase(p),
        LfoWaveform::Triangle => triangle_unit_phase(p),
        LfoWaveform::Blended => {
            let s = sin_unit_phase(p);
            let t = triangle_unit_phase(p);
            s + clamp_unit(blend) * (t - s)
        }
    }
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let frac = phase - floor_f64(phase);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64 as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn clamp_unit(x: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

fn clamp_bipolar(x: f64) -> f64 {
    if x < -1.0 {
        -1.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

fn triangle_unit_phase(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

fn sin_unit_phase(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    let x = if p <= 0.25 {
        2.0 * PI * p
    } else if p <= 0.75 {
        PI - 2.0 * PI * p
    } else {
        2.0 * PI * (p - 1.0)
    };
    let x2 = x * x;
    let t3 = x2 / 6.0;
    let t5 = x2 * x2 / 120.0;
    let t7 = x2 * t5 / 42.0;
    let t9 = x2 * t7 / 72.0;
    let t11 = x2 * t9 / 110.0;
    let t13 = x2 * t11 / 156.0;
    let result = x * (1.0 - t3 + t5 - t7 + t9 - t11 + t13);
    clamp_bipolar(result)
}

fn cos_unit_phase(phase: f64) -> f64 {
    sin_unit_phase(phase + QUARTER_TURN)
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate;
    if tau_samples <= 1.0 {
        return 1.0;
    }
    let exponent = -1.0 / tau_samples;
    clamp_unit(1.0 - exp_neg_small(exponent))
}

fn exp_neg_small(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while k <= 12.0 {
        term *= x / k;
        sum += term;
        k += 1.0;
    }
    clamp_unit(sum)
}

#[cfg(test)]
mod tests;
