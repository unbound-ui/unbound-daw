#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::{LN_2, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_STAGES: usize = 2;
const MAX_STAGES: usize = 12;
const MIN_FREQ_HZ: f32 = 20.0;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK: f32 = 0.98;
const DENORMAL_EPS: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequencyRange,
    InvalidLfoRate,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoPhase,
    InvalidDepth,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl PhaserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "全通级数无效，必须为 2 至 12 之间的偶数",
            Self::InvalidFrequencyRange => {
                "扫频频率范围无效，必须满足 20 Hz <= 最低频率 < 最高频率 < 奈奎斯特频率"
            }
            Self::InvalidLfoRate => "低频振荡器频率无效，必须在 0.01 Hz 至 20 Hz 之间",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.98 至 0.98 之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoPhase => "立体声相位偏移无效，必须在 0.0 至 1.0 之间",
            Self::InvalidDepth => "调制深度无效，必须在 0.0 至 1.0 之间",
            Self::NonFiniteInput => "输入采样包含非有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserLfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
}

impl PhaserLfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stages: usize,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: PhaserLfoWaveform,
    pub depth: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_phase_offset: f32,
    pub inverted_wet: bool,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: 6,
            min_freq_hz: 200.0,
            max_freq_hz: 3_200.0,
            lfo_rate_hz: 0.45,
            lfo_waveform: PhaserLfoWaveform::Sine,
            depth: 1.0,
            feedback: 0.45,
            mix: 0.5,
            stereo_phase_offset: 0.25,
            inverted_wet: false,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserError::InvalidSampleRate);
        }
        if self.stages < MIN_STAGES || self.stages > MAX_STAGES || !self.stages.is_multiple_of(2) {
            return Err(PhaserError::InvalidStageCount);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_FREQ_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz >= nyquist
        {
            return Err(PhaserError::InvalidFrequencyRange);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(PhaserError::InvalidLfoRate);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(PhaserError::InvalidDepth);
        }
        if !self.feedback.is_finite() || abs_f32(self.feedback) > MAX_FEEDBACK {
            return Err(PhaserError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaserError::InvalidMix);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > 1.0
        {
            return Err(PhaserError::InvalidStereoPhase);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserTelemetry {
    pub left_freq_hz: f32,
    pub right_freq_hz: f32,
    pub lfo_phase_left: f32,
    pub lfo_phase_right: f32,
    pub allpass_coeff_left: f32,
    pub allpass_coeff_right: f32,
    pub processed_frames: u64,
    pub non_finite_guard_hits: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct FirstOrderAllpass {
    zm1: f32,
}

impl FirstOrderAllpass {
    fn reset(&mut self) {
        self.zm1 = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let y = coeff * input + self.zm1;
        let next_zm1 = input - coeff * y;
        self.zm1 = if !next_zm1.is_finite() || abs_f32(next_zm1) < DENORMAL_EPS {
            0.0
        } else {
            next_zm1
        };
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Debug, Clone)]
pub struct PhaserAllpassLfoDsp {
    config: PhaserConfig,
    left_stages: [FirstOrderAllpass; MAX_STAGES],
    right_stages: [FirstOrderAllpass; MAX_STAGES],
    feedback_left: f32,
    feedback_right: f32,
    lfo_phase: f32,
    last_left_freq_hz: f32,
    last_right_freq_hz: f32,
    last_left_coeff: f32,
    last_right_coeff: f32,
    processed_frames: u64,
    non_finite_guard_hits: u64,
}

impl PhaserAllpassLfoDsp {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let init_left_freq = sweep_freq_hz(
            config.min_freq_hz,
            config.max_freq_hz,
            lfo_value_01(0.0, config.lfo_waveform),
            config.depth,
        );
        let init_right_phase = wrap_phase_01(config.stereo_phase_offset);
        let init_right_freq = sweep_freq_hz(
            config.min_freq_hz,
            config.max_freq_hz,
            lfo_value_01(init_right_phase, config.lfo_waveform),
            config.depth,
        );
        let init_left_coeff = allpass_coeff(init_left_freq, config.sample_rate_hz);
        let init_right_coeff = allpass_coeff(init_right_freq, config.sample_rate_hz);
        Ok(Self {
            config,
            left_stages: [FirstOrderAllpass::default(); MAX_STAGES],
            right_stages: [FirstOrderAllpass::default(); MAX_STAGES],
            feedback_left: 0.0,
            feedback_right: 0.0,
            lfo_phase: 0.0,
            last_left_freq_hz: init_left_freq,
            last_right_freq_hz: init_right_freq,
            last_left_coeff: init_left_coeff,
            last_right_coeff: init_right_coeff,
            processed_frames: 0,
            non_finite_guard_hits: 0,
        })
    }

    pub fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.left_stages[i].reset();
            self.right_stages[i].reset();
            i += 1;
        }
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.lfo_phase = 0.0;
        self.processed_frames = 0;
        self.non_finite_guard_hits = 0;
        let left_freq = sweep_freq_hz(
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            lfo_value_01(0.0, self.config.lfo_waveform),
            self.config.depth,
        );
        let right_phase = wrap_phase_01(self.config.stereo_phase_offset);
        let right_freq = sweep_freq_hz(
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            lfo_value_01(right_phase, self.config.lfo_waveform),
            self.config.depth,
        );
        self.last_left_freq_hz = left_freq;
        self.last_right_freq_hz = right_freq;
        self.last_left_coeff = allpass_coeff(left_freq, self.config.sample_rate_hz);
        self.last_right_coeff = allpass_coeff(right_freq, self.config.sample_rate_hz);
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        PhaserTelemetry {
            left_freq_hz: self.last_left_freq_hz,
            right_freq_hz: self.last_right_freq_hz,
            lfo_phase_left: self.lfo_phase,
            lfo_phase_right: wrap_phase_01(self.lfo_phase + self.config.stereo_phase_offset),
            allpass_coeff_left: self.last_left_coeff,
            allpass_coeff_right: self.last_right_coeff,
            processed_frames: self.processed_frames,
            non_finite_guard_hits: self.non_finite_guard_hits,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let safe_left = if left.is_finite() {
            left
        } else {
            self.non_finite_guard_hits = self.non_finite_guard_hits.saturating_add(1);
            0.0
        };
        let safe_right = if right.is_finite() {
            right
        } else {
            self.non_finite_guard_hits = self.non_finite_guard_hits.saturating_add(1);
            0.0
        };

        let left_phase = self.lfo_phase;
        let right_phase = wrap_phase_01(self.lfo_phase + self.config.stereo_phase_offset);
        let left_mod = lfo_value_01(left_phase, self.config.lfo_waveform);
        let right_mod = lfo_value_01(right_phase, self.config.lfo_waveform);

        let left_freq = sweep_freq_hz(
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            left_mod,
            self.config.depth,
        );
        let right_freq = sweep_freq_hz(
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            right_mod,
            self.config.depth,
        );
        let left_coeff = allpass_coeff(left_freq, self.config.sample_rate_hz);
        let right_coeff = allpass_coeff(right_freq, self.config.sample_rate_hz);

        let mut wet_left = safe_left + self.feedback_left * self.config.feedback;
        let mut wet_right = safe_right + self.feedback_right * self.config.feedback;

        let mut stage_idx = 0;
        while stage_idx < self.config.stages {
            wet_left = self.left_stages[stage_idx].process(wet_left, left_coeff);
            wet_right = self.right_stages[stage_idx].process(wet_right, right_coeff);
            stage_idx += 1;
        }

        self.feedback_left = soft_guard_feedback(wet_left, &mut self.non_finite_guard_hits);
        self.feedback_right = soft_guard_feedback(wet_right, &mut self.non_finite_guard_hits);

        let polarity = if self.config.inverted_wet { -1.0 } else { 1.0 };
        let mix = self.config.mix;
        let out_left = safe_left * (1.0 - mix) + wet_left * polarity * mix;
        let out_right = safe_right * (1.0 - mix) + wet_right * polarity * mix;

        let phase_inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.lfo_phase = wrap_phase_01(self.lfo_phase + phase_inc);
        self.last_left_freq_hz = left_freq;
        self.last_right_freq_hz = right_freq;
        self.last_left_coeff = left_coeff;
        self.last_right_coeff = right_coeff;
        self.processed_frames = self.processed_frames.saturating_add(1);

        let final_left = if out_left.is_finite() { out_left } else { 0.0 };
        let final_right = if out_right.is_finite() {
            out_right
        } else {
            0.0
        };
        (final_left, final_right)
    }

    pub fn process_frame_checked(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), PhaserError> {
        if !left.is_finite() || !right.is_finite() {
            self.non_finite_guard_hits = self.non_finite_guard_hits.saturating_add(1);
            return Err(PhaserError::NonFiniteInput);
        }
        Ok(self.process_frame(left, right))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

fn soft_guard_feedback(value: f32, guard_hits: &mut u64) -> f32 {
    if !value.is_finite() {
        *guard_hits = guard_hits.saturating_add(1);
        0.0
    } else if abs_f32(value) < DENORMAL_EPS {
        0.0
    } else {
        clamp_f32(value, -8.0, 8.0)
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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

fn wrap_phase_01(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let mut p = phase - floor_f32(phase);
    if p >= 1.0 {
        p -= 1.0;
    }
    if p < 0.0 {
        p += 1.0;
    }
    p
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn sin_f32(angle: f32) -> f32 {
    let turns = floor_f32((angle + PI) / TAU);
    let mut x = angle - turns * TAU;
    if x > PI * 0.5 {
        x = PI - x;
    } else if x < -PI * 0.5 {
        x = -PI - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0
}

fn cos_f32(angle: f32) -> f32 {
    sin_f32(angle + PI * 0.5)
}

fn tan_half_angle_f32(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = clamp_f32(PI * freq_hz / sample_rate_hz, 1.0e-5, PI * 0.495);
    let s = sin_f32(omega);
    let c = cos_f32(omega);
    let safe_c = if abs_f32(c) < 1.0e-5 { 1.0e-5 } else { c };
    clamp_f32(s / safe_c, 1.0e-5, 1.0e5)
}

fn allpass_coeff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let t = tan_half_angle_f32(freq_hz, sample_rate_hz);
    clamp_f32((t - 1.0) / (t + 1.0), -0.9999, 0.9999)
}

fn log2_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut m = x;
    let mut exp = 0.0;
    while m >= 2.0 {
        m *= 0.5;
        exp += 1.0;
    }
    while m < 1.0 {
        m *= 2.0;
        exp -= 1.0;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    term *= u2;
    sum += term / 3.0;
    term *= u2;
    sum += term / 5.0;
    term *= u2;
    sum += term / 7.0;
    term *= u2;
    sum += term / 9.0;
    exp + (2.0 * sum) / LN_2
}

fn pow2_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let k = floor_f32(clamped);
    let f = clamped - k;
    let y = f * LN_2;
    let mut p = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 7 {
        term *= y / (n as f32);
        p += term;
        n += 1;
    }
    let mut steps = k as i32;
    while steps > 0 {
        p *= 2.0;
        steps -= 1;
    }
    while steps < 0 {
        p *= 0.5;
        steps += 1;
    }
    p
}

fn lfo_value_01(phase_01: f32, waveform: PhaserLfoWaveform) -> f32 {
    let p = wrap_phase_01(phase_01);
    let raw = match waveform {
        PhaserLfoWaveform::Sine => 0.5 + 0.5 * sin_f32(p * TAU),
        PhaserLfoWaveform::Triangle => {
            if p < 0.5 {
                p * 2.0
            } else {
                2.0 - p * 2.0
            }
        }
        PhaserLfoWaveform::SawUp => p,
        PhaserLfoWaveform::SawDown => 1.0 - p,
    };
    clamp_f32(raw, 0.0, 1.0)
}

fn sweep_freq_hz(min_hz: f32, max_hz: f32, mod_01: f32, depth: f32) -> f32 {
    let ratio_log2 = log2_f32(max_hz / min_hz);
    let offset = clamp_f32(mod_01 * depth, 0.0, 1.0);
    clamp_f32(min_hz * pow2_f32(ratio_log2 * offset), min_hz, max_hz)
}

#[cfg(test)]
mod tests;
