#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_STAGES: usize = 12;
const NYQUIST_RATIO_LIMIT: f32 = 0.45;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const ALLPASS_COEFF_LIMIT: f32 = 0.9995;
const FEEDBACK_SAMPLE_LIMIT: f32 = 4.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const PI_F64: f64 = core::f64::consts::PI;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN_2_F64: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequencyRange,
    InvalidRate,
    InvalidDepth,
    InvalidFeedback,
    InvalidMix,
    InvalidPhaseOffset,
    InvalidManualPhase,
    ChannelLengthMismatch,
}

impl PhaserError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidStageCount => "移相级数仅支持 4、6、8 或 12 级",
            Self::InvalidFrequencyRange => {
                "凹口扫频频率区间无效：最低频率须大于 0 且低于最高频率，且不超过奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidRate => "低频振荡器速率必须为有限值且位于 0 至 20 Hz 之间",
            Self::InvalidDepth => "调制深度必须为有限值且位于 0 至 1 之间",
            Self::InvalidFeedback => "反馈系数必须为有限值",
            Self::InvalidMix => "干湿比必须为有限值且位于 0 至 1 之间",
            Self::InvalidPhaseOffset => "立体声相位偏移必须为有限值且位于 0 至 1 之间",
            Self::InvalidManualPhase => "手动扫频位置必须为有限值且位于 0 至 1 之间",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserStages {
    Four,
    Six,
    Eight,
    Twelve,
}

impl PhaserStages {
    pub fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
            Self::Twelve => 12,
        }
    }

    pub fn notch_count(self) -> usize {
        self.count() / 2
    }

    pub fn try_from_count(stages: usize) -> Result<Self, PhaserError> {
        match stages {
            4 => Ok(Self::Four),
            6 => Ok(Self::Six),
            8 => Ok(Self::Eight),
            12 => Ok(Self::Twelve),
            _ => Err(PhaserError::InvalidStageCount),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepWaveform {
    Sine,
    Triangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackMode {
    Inverted,
    NonInverted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stages: PhaserStages,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub rate_hz: f32,
    pub depth: f32,
    pub feedback: f32,
    pub feedback_mode: FeedbackMode,
    pub mix: f32,
    pub stereo_phase_offset: f32,
    pub waveform: SweepWaveform,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: PhaserStages::Four,
            min_freq_hz: 200.0,
            max_freq_hz: 3_200.0,
            rate_hz: 0.5,
            depth: 1.0,
            feedback: 0.5,
            feedback_mode: FeedbackMode::Inverted,
            mix: 0.5,
            stereo_phase_offset: 0.25,
            waveform: SweepWaveform::Sine,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_freq_range(self.min_freq_hz, self.max_freq_hz, self.sample_rate_hz)?;
        validate_rate(self.rate_hz)?;
        validate_unit(self.depth, PhaserError::InvalidDepth)?;
        validate_feedback(self.feedback)?;
        validate_unit(self.mix, PhaserError::InvalidMix)?;
        validate_unit(self.stereo_phase_offset, PhaserError::InvalidPhaseOffset)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserSnapshot {
    pub stage_count: usize,
    pub notch_count: usize,
    pub left_freq_hz: f32,
    pub right_freq_hz: f32,
    pub left_coeff: f32,
    pub right_coeff: f32,
    pub lfo_phase: f32,
    pub effective_feedback: f32,
    pub feedback_clamped: bool,
    pub feedback_mode: FeedbackMode,
    pub mix: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct AllpassStage {
    prev_input: f32,
    prev_output: f32,
}

impl AllpassStage {
    fn reset(&mut self) {
        self.prev_input = 0.0;
        self.prev_output = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let out = sanitize_sample(coeff * (input - self.prev_output) + self.prev_input);
        self.prev_input = sanitize_sample(input);
        self.prev_output = out;
        out
    }
}

#[derive(Debug, Clone)]
pub struct AllpassPhaser {
    config: PhaserConfig,
    left_stages: [AllpassStage; MAX_STAGES],
    right_stages: [AllpassStage; MAX_STAGES],
    left_feedback_state: f32,
    right_feedback_state: f32,
    lfo_phase: f32,
    effective_feedback: f32,
    feedback_clamped: bool,
    left_freq_hz: f32,
    right_freq_hz: f32,
    left_coeff: f32,
    right_coeff: f32,
    manual_phase: Option<f32>,
}

impl AllpassPhaser {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let (effective_feedback, feedback_clamped) = clamp_feedback(config.feedback);
        let mut phaser = Self {
            config,
            left_stages: [AllpassStage::default(); MAX_STAGES],
            right_stages: [AllpassStage::default(); MAX_STAGES],
            left_feedback_state: 0.0,
            right_feedback_state: 0.0,
            lfo_phase: 0.0,
            effective_feedback,
            feedback_clamped,
            left_freq_hz: config.min_freq_hz,
            right_freq_hz: config.min_freq_hz,
            left_coeff: 0.0,
            right_coeff: 0.0,
            manual_phase: None,
        };
        phaser.refresh_coefficients();
        Ok(phaser)
    }

    pub fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn snapshot(&self) -> PhaserSnapshot {
        PhaserSnapshot {
            stage_count: self.config.stages.count(),
            notch_count: self.config.stages.notch_count(),
            left_freq_hz: self.left_freq_hz,
            right_freq_hz: self.right_freq_hz,
            left_coeff: self.left_coeff,
            right_coeff: self.right_coeff,
            lfo_phase: self.lfo_phase,
            effective_feedback: self.effective_feedback,
            feedback_clamped: self.feedback_clamped,
            feedback_mode: self.config.feedback_mode,
            mix: self.config.mix,
        }
    }

    pub fn reset(&mut self) {
        for stage in &mut self.left_stages {
            stage.reset();
        }
        for stage in &mut self.right_stages {
            stage.reset();
        }
        self.left_feedback_state = 0.0;
        self.right_feedback_state = 0.0;
        self.lfo_phase = 0.0;
        self.refresh_coefficients();
    }

    pub fn set_stages(&mut self, stages: PhaserStages) {
        if self.config.stages != stages {
            self.config.stages = stages;
            for stage in &mut self.left_stages {
                stage.reset();
            }
            for stage in &mut self.right_stages {
                stage.reset();
            }
            self.left_feedback_state = 0.0;
            self.right_feedback_state = 0.0;
        }
    }

    pub fn set_frequency_range(
        &mut self,
        min_freq_hz: f32,
        max_freq_hz: f32,
    ) -> Result<(), PhaserError> {
        validate_freq_range(min_freq_hz, max_freq_hz, self.config.sample_rate_hz)?;
        self.config.min_freq_hz = min_freq_hz;
        self.config.max_freq_hz = max_freq_hz;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), PhaserError> {
        validate_rate(rate_hz)?;
        self.config.rate_hz = rate_hz;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), PhaserError> {
        validate_unit(depth, PhaserError::InvalidDepth)?;
        self.config.depth = depth;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<bool, PhaserError> {
        validate_feedback(feedback)?;
        self.config.feedback = feedback;
        let (clamped, was_clamped) = clamp_feedback(feedback);
        self.effective_feedback = clamped;
        self.feedback_clamped = was_clamped;
        Ok(was_clamped)
    }

    pub fn set_feedback_mode(&mut self, mode: FeedbackMode) {
        self.config.feedback_mode = mode;
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PhaserError> {
        validate_unit(mix, PhaserError::InvalidMix)?;
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_stereo_phase_offset(&mut self, offset: f32) -> Result<(), PhaserError> {
        validate_unit(offset, PhaserError::InvalidPhaseOffset)?;
        self.config.stereo_phase_offset = offset;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: SweepWaveform) {
        self.config.waveform = waveform;
        self.refresh_coefficients();
    }

    pub fn set_manual_phase(&mut self, phase: Option<f32>) -> Result<(), PhaserError> {
        match phase {
            Some(value) => {
                validate_unit(value, PhaserError::InvalidManualPhase)?;
                self.manual_phase = Some(value);
                self.lfo_phase = value;
            }
            None => {
                self.manual_phase = None;
            }
        }
        self.refresh_coefficients();
        Ok(())
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.refresh_coefficients();
        let out = self.process_left_internal(input);
        self.advance_lfo();
        out
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.refresh_coefficients();
        let out_l = self.process_left_internal(left);
        let out_r = self.process_right_internal(right);
        self.advance_lfo();
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn process_left_internal(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let fb_sign = match self.config.feedback_mode {
            FeedbackMode::Inverted => -1.0,
            FeedbackMode::NonInverted => 1.0,
        };
        let fb = clamp_sample(self.left_feedback_state * self.effective_feedback * fb_sign);
        let mut sig = sanitize_sample(dry + fb);
        let count = self.config.stages.count();
        for stage in self.left_stages.iter_mut().take(count) {
            sig = stage.process(sig, self.left_coeff);
        }
        self.left_feedback_state = clamp_sample(sig);
        let mix = self.config.mix;
        sanitize_sample(dry * (1.0 - mix) + sig * mix)
    }

    fn process_right_internal(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let fb_sign = match self.config.feedback_mode {
            FeedbackMode::Inverted => -1.0,
            FeedbackMode::NonInverted => 1.0,
        };
        let fb = clamp_sample(self.right_feedback_state * self.effective_feedback * fb_sign);
        let mut sig = sanitize_sample(dry + fb);
        let count = self.config.stages.count();
        for stage in self.right_stages.iter_mut().take(count) {
            sig = stage.process(sig, self.right_coeff);
        }
        self.right_feedback_state = clamp_sample(sig);
        let mix = self.config.mix;
        sanitize_sample(dry * (1.0 - mix) + sig * mix)
    }

    fn refresh_coefficients(&mut self) {
        let base_phase = self.manual_phase.unwrap_or(self.lfo_phase);
        let right_phase = wrap_phase_01(base_phase + self.config.stereo_phase_offset);
        let mod_l = eval_waveform(base_phase, self.config.waveform);
        let mod_r = eval_waveform(right_phase, self.config.waveform);
        let center_l = mod_l * self.config.depth;
        let center_r = mod_r * self.config.depth;
        self.left_freq_hz =
            map_sweep_freq_hz(center_l, self.config.min_freq_hz, self.config.max_freq_hz);
        self.right_freq_hz =
            map_sweep_freq_hz(center_r, self.config.min_freq_hz, self.config.max_freq_hz);
        self.left_coeff = compute_allpass_coeff(self.left_freq_hz, self.config.sample_rate_hz);
        self.right_coeff = compute_allpass_coeff(self.right_freq_hz, self.config.sample_rate_hz);
    }

    fn advance_lfo(&mut self) {
        if self.manual_phase.is_some() {
            return;
        }
        let inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.lfo_phase = wrap_phase_01(self.lfo_phase + inc);
    }
}

pub fn compute_allpass_coeff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let f = (freq_hz as f64).clamp(1.0, (sample_rate_hz as f64) * (NYQUIST_RATIO_LIMIT as f64));
    let fs = (sample_rate_hz as f64).max(1.0);
    let omega = PI_F64 * f / fs;
    let t = tan_approx_f64(omega);
    let a = (t - 1.0) / (t + 1.0);
    (a as f32).clamp(-ALLPASS_COEFF_LIMIT, ALLPASS_COEFF_LIMIT)
}

pub fn clamp_feedback_value(raw_feedback: f32) -> Result<(f32, bool), PhaserError> {
    validate_feedback(raw_feedback)?;
    Ok(clamp_feedback(raw_feedback))
}

fn clamp_feedback(raw_feedback: f32) -> (f32, bool) {
    if raw_feedback > MAX_FEEDBACK_ABS {
        (MAX_FEEDBACK_ABS, true)
    } else if raw_feedback < -MAX_FEEDBACK_ABS {
        (-MAX_FEEDBACK_ABS, true)
    } else {
        (raw_feedback, false)
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), PhaserError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(PhaserError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_freq_range(
    min_freq_hz: f32,
    max_freq_hz: f32,
    sample_rate_hz: f32,
) -> Result<(), PhaserError> {
    let upper_limit = sample_rate_hz * NYQUIST_RATIO_LIMIT;
    if !min_freq_hz.is_finite()
        || !max_freq_hz.is_finite()
        || min_freq_hz <= 0.0
        || max_freq_hz <= min_freq_hz
        || max_freq_hz > upper_limit
    {
        return Err(PhaserError::InvalidFrequencyRange);
    }
    Ok(())
}

fn validate_rate(rate_hz: f32) -> Result<(), PhaserError> {
    if !rate_hz.is_finite() || rate_hz < 0.0 || rate_hz > MAX_LFO_RATE_HZ {
        return Err(PhaserError::InvalidRate);
    }
    Ok(())
}

fn validate_unit(value: f32, err: PhaserError) -> Result<(), PhaserError> {
    if !value.is_finite() || value < 0.0 || value > 1.0 {
        return Err(err);
    }
    Ok(())
}

fn validate_feedback(feedback: f32) -> Result<(), PhaserError> {
    if !feedback.is_finite() {
        return Err(PhaserError::InvalidFeedback);
    }
    Ok(())
}

fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        sample
    }
}

fn clamp_sample(sample: f32) -> f32 {
    sanitize_sample(sample).clamp(-FEEDBACK_SAMPLE_LIMIT, FEEDBACK_SAMPLE_LIMIT)
}

fn wrap_phase_01(phase: f32) -> f32 {
    let mut p = phase;
    while p >= 1.0 {
        p -= 1.0;
    }
    while p < 0.0 {
        p += 1.0;
    }
    p
}

fn eval_waveform(phase_01: f32, waveform: SweepWaveform) -> f32 {
    let p = wrap_phase_01(phase_01);
    match waveform {
        SweepWaveform::Sine => {
            let s = sin_approx_f64((p as f64) * TAU_F64);
            (0.5 + 0.5 * s) as f32
        }
        SweepWaveform::Triangle => {
            if p < 0.5 {
                p * 2.0
            } else {
                2.0 - p * 2.0
            }
        }
    }
}

fn map_sweep_freq_hz(norm_01: f32, min_freq_hz: f32, max_freq_hz: f32) -> f32 {
    let u = (norm_01 as f64).clamp(0.0, 1.0);
    let min_f = min_freq_hz as f64;
    let max_f = max_freq_hz as f64;
    let ratio = max_f / min_f;
    let freq = min_f * exp_approx_f64(u * ln_approx_f64(ratio));
    (freq as f32).clamp(min_freq_hz, max_freq_hz)
}

fn sin_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    term *= -x2 / (2.0 * 3.0);
    sum += term;
    term *= -x2 / (4.0 * 5.0);
    sum += term;
    term *= -x2 / (6.0 * 7.0);
    sum += term;
    term *= -x2 / (8.0 * 9.0);
    sum += term;
    term *= -x2 / (10.0 * 11.0);
    sum += term;
    sum
}

fn cos_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    term *= -x2 / (1.0 * 2.0);
    sum += term;
    term *= -x2 / (3.0 * 4.0);
    sum += term;
    term *= -x2 / (5.0 * 6.0);
    sum += term;
    term *= -x2 / (7.0 * 8.0);
    sum += term;
    term *= -x2 / (9.0 * 10.0);
    sum += term;
    sum
}

fn sin_approx_f64(angle: f64) -> f64 {
    let mut x = angle;
    while x > PI_F64 {
        x -= TAU_F64;
    }
    while x < -PI_F64 {
        x += TAU_F64;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = if x < 0.0 { -x } else { x };
    let reduced = if ax > FRAC_PI_2_F64 { PI_F64 - ax } else { ax };
    let val = if reduced <= FRAC_PI_4_F64 {
        sin_poly_f64(reduced)
    } else {
        cos_poly_f64(FRAC_PI_2_F64 - reduced)
    };
    sign * val
}

fn cos_approx_f64(angle: f64) -> f64 {
    sin_approx_f64(angle + FRAC_PI_2_F64)
}

fn tan_approx_f64(angle: f64) -> f64 {
    let c = cos_approx_f64(angle);
    if c.abs() < 1.0e-12 {
        return 1.0e12;
    }
    sin_approx_f64(angle) / c
}

fn exp_approx_f64(x: f64) -> f64 {
    let clamped = x.clamp(-20.0, 20.0);
    let k = (clamped / LN_2_F64) as i32;
    let r = clamped - (k as f64) * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=12 {
        term *= r / (i as f64);
        sum += term;
    }
    let mut scale = 1.0;
    if k >= 0 {
        for _ in 0..k {
            scale *= 2.0;
        }
    } else {
        for _ in 0..(-k) {
            scale *= 0.5;
        }
    }
    sum * scale
}

fn ln_approx_f64(x: f64) -> f64 {
    let mut v = x.max(1.0e-12);
    let mut k: i32 = 0;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 1.0 {
        v *= 2.0;
        k -= 1;
    }
    let y = (v - 1.0) / (v + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for n in 1..=10 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN_2_F64
}

#[cfg(test)]
mod tests;
