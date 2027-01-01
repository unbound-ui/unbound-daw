#![no_std]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_SWEEP_FREQ_HZ: f32 = 10.0;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_STEREO_PHASE_DEG: f32 = 360.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const MIN_FEEDBACK_DRIVE: f32 = 0.25;
const MAX_FEEDBACK_DRIVE: f32 = 4.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const MAX_STAGES: usize = 12;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN_2_F32: f32 = core::f32::consts::LN_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserStages {
    Two = 2,
    Four = 4,
    Six = 6,
    Eight = 8,
    Twelve = 12,
}

impl PhaserStages {
    pub fn count(self) -> usize {
        self as usize
    }

    pub fn from_count(stages: usize) -> Result<Self, PhaserError> {
        match stages {
            2 => Ok(Self::Two),
            4 => Ok(Self::Four),
            6 => Ok(Self::Six),
            8 => Ok(Self::Eight),
            12 => Ok(Self::Twelve),
            _ => Err(PhaserError::InvalidStageCount),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequencyRange,
    InvalidLfoRate,
    InvalidStereoPhaseOffset,
    InvalidFeedback,
    InvalidMix,
    InvalidFeedbackDrive,
}

impl PhaserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000.0 Hz 至 384000.0 Hz 之间",
            Self::InvalidStageCount => "移相器级数仅支持 2、4、6、8 或 12 级",
            Self::InvalidFrequencyRange => {
                "扫频频率区间无效：最低频率需为有限正数且高于 10.0 Hz，低于最高频率且低于奈奎斯特频率"
            }
            Self::InvalidLfoRate => "LFO 频率必须为有限非负数且不超过 20.0 Hz",
            Self::InvalidStereoPhaseOffset => "立体声相位差必须为有限值且位于 0.0 至 360.0 度之间",
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedbackDrive => "反馈软限幅驱动增益必须为有限值且位于 0.25 至 4.0 之间",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stages: PhaserStages,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: LfoWaveform,
    pub stereo_phase_offset_deg: f32,
    pub feedback: f32,
    pub feedback_drive: f32,
    pub mix: f32,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: PhaserStages::Four,
            min_freq_hz: 200.0,
            max_freq_hz: 4_000.0,
            lfo_rate_hz: 0.5,
            lfo_waveform: LfoWaveform::Sine,
            stereo_phase_offset_deg: 90.0,
            feedback: 0.5,
            feedback_drive: 1.0,
            mix: 0.5,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_frequency_range(self.min_freq_hz, self.max_freq_hz, self.sample_rate_hz)?;
        validate_lfo_rate(self.lfo_rate_hz)?;
        validate_stereo_phase_offset(self.stereo_phase_offset_deg)?;
        validate_feedback(self.feedback)?;
        validate_feedback_drive(self.feedback_drive)?;
        validate_mix(self.mix)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AllpassStage {
    z1: f32,
}

impl AllpassStage {
    fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32, sanitized: &mut u64) -> f32 {
        let x = sanitize_sample(input, sanitized);
        let y = sanitize_sample(coeff * x + self.z1, sanitized);
        self.z1 = sanitize_sample(x - coeff * y, sanitized);
        y
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PhaserChannel {
    stages: [AllpassStage; MAX_STAGES],
    feedback_state: f32,
    last_cutoff_hz: f32,
}

impl PhaserChannel {
    fn new(initial_cutoff_hz: f32) -> Self {
        Self {
            stages: [AllpassStage::new(); MAX_STAGES],
            feedback_state: 0.0,
            last_cutoff_hz: initial_cutoff_hz,
        }
    }

    fn reset(&mut self, initial_cutoff_hz: f32) {
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
        self.feedback_state = 0.0;
        self.last_cutoff_hz = initial_cutoff_hz;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserStats {
    pub left_cutoff_hz: f32,
    pub right_cutoff_hz: f32,
    pub sanitized_events: u64,
    pub feedback_limited_events: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserProcessor {
    config: PhaserConfig,
    left: PhaserChannel,
    right: PhaserChannel,
    lfo_phase_turns: f32,
    log2_min_freq: f32,
    log2_freq_span: f32,
    sanitized_events: u64,
    feedback_limited_events: u64,
    processed_frames: u64,
}

impl PhaserProcessor {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let log2_min_freq = log2_f32(config.min_freq_hz);
        let log2_max_freq = log2_f32(config.max_freq_hz);
        let log2_freq_span = log2_max_freq - log2_min_freq;
        Ok(Self {
            config,
            left: PhaserChannel::new(config.min_freq_hz),
            right: PhaserChannel::new(config.min_freq_hz),
            lfo_phase_turns: 0.0,
            log2_min_freq,
            log2_freq_span,
            sanitized_events: 0,
            feedback_limited_events: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> &PhaserConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        self.recompute_freq_bounds();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), PhaserError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_frequency_range(
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            sample_rate_hz,
        )?;
        self.config.sample_rate_hz = sample_rate_hz;
        Ok(())
    }

    pub fn set_stages(&mut self, stages: PhaserStages) {
        self.config.stages = stages;
    }

    pub fn set_frequency_range(
        &mut self,
        min_freq_hz: f32,
        max_freq_hz: f32,
    ) -> Result<(), PhaserError> {
        validate_frequency_range(min_freq_hz, max_freq_hz, self.config.sample_rate_hz)?;
        self.config.min_freq_hz = min_freq_hz;
        self.config.max_freq_hz = max_freq_hz;
        self.recompute_freq_bounds();
        Ok(())
    }

    pub fn set_lfo_rate_hz(&mut self, lfo_rate_hz: f32) -> Result<(), PhaserError> {
        validate_lfo_rate(lfo_rate_hz)?;
        self.config.lfo_rate_hz = lfo_rate_hz;
        Ok(())
    }

    pub fn set_lfo_waveform(&mut self, waveform: LfoWaveform) {
        self.config.lfo_waveform = waveform;
    }

    pub fn set_stereo_phase_offset_deg(
        &mut self,
        stereo_phase_offset_deg: f32,
    ) -> Result<(), PhaserError> {
        validate_stereo_phase_offset(stereo_phase_offset_deg)?;
        self.config.stereo_phase_offset_deg = stereo_phase_offset_deg;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PhaserError> {
        validate_feedback(feedback)?;
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_feedback_drive(&mut self, feedback_drive: f32) -> Result<(), PhaserError> {
        validate_feedback_drive(feedback_drive)?;
        self.config.feedback_drive = feedback_drive;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PhaserError> {
        validate_mix(mix)?;
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_lfo_phase_turns(&mut self, phase_turns: f32) {
        if phase_turns.is_finite() {
            self.lfo_phase_turns = wrap_turns(phase_turns);
        } else {
            self.lfo_phase_turns = 0.0;
            self.sanitized_events += 1;
        }
    }

    pub fn lfo_phase_turns(&self) -> f32 {
        self.lfo_phase_turns
    }

    pub fn stats(&self) -> PhaserStats {
        PhaserStats {
            left_cutoff_hz: self.left.last_cutoff_hz,
            right_cutoff_hz: self.right.last_cutoff_hz,
            sanitized_events: self.sanitized_events,
            feedback_limited_events: self.feedback_limited_events,
            processed_frames: self.processed_frames,
        }
    }

    pub fn reset(&mut self) {
        self.left.reset(self.config.min_freq_hz);
        self.right.reset(self.config.min_freq_hz);
        self.lfo_phase_turns = 0.0;
        self.sanitized_events = 0;
        self.feedback_limited_events = 0;
        self.processed_frames = 0;
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let phase_left = self.lfo_phase_turns;
        let offset_turns = self.config.stereo_phase_offset_deg / MAX_STEREO_PHASE_DEG;
        let phase_right = wrap_turns(phase_left + offset_turns);

        let cutoff_left = self.cutoff_for_phase(phase_left);
        let cutoff_right = self.cutoff_for_phase(phase_right);

        let stage_count = self.config.stages.count();
        let coeff_left = allpass_coeff(cutoff_left, self.config.sample_rate_hz);
        let coeff_right = allpass_coeff(cutoff_right, self.config.sample_rate_hz);

        let left_out = process_channel(
            &mut self.left,
            left_in,
            cutoff_left,
            coeff_left,
            stage_count,
            self.config.feedback,
            self.config.feedback_drive,
            self.config.mix,
            &mut self.sanitized_events,
            &mut self.feedback_limited_events,
        );
        let right_out = process_channel(
            &mut self.right,
            right_in,
            cutoff_right,
            coeff_right,
            stage_count,
            self.config.feedback,
            self.config.feedback_drive,
            self.config.mix,
            &mut self.sanitized_events,
            &mut self.feedback_limited_events,
        );

        let phase_inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.lfo_phase_turns = wrap_turns(self.lfo_phase_turns + phase_inc);
        self.processed_frames += 1;
        (left_out, right_out)
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_sample(input, input);
        out_l
    }

    pub fn process_mono_block(&mut self, samples: &mut [f32]) {
        let mut idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_mono_sample(samples[idx]);
            idx += 1;
        }
    }

    fn recompute_freq_bounds(&mut self) {
        self.log2_min_freq = log2_f32(self.config.min_freq_hz);
        let log2_max_freq = log2_f32(self.config.max_freq_hz);
        self.log2_freq_span = log2_max_freq - self.log2_min_freq;
    }

    fn cutoff_for_phase(&self, phase_turns: f32) -> f32 {
        let unipolar = lfo_unipolar(phase_turns, self.config.lfo_waveform);
        let log2_cutoff = self.log2_min_freq + unipolar * self.log2_freq_span;
        let cutoff = exp2_f32(log2_cutoff);
        clamp_f32(cutoff, self.config.min_freq_hz, self.config.max_freq_hz)
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel(
    channel: &mut PhaserChannel,
    input: f32,
    cutoff_hz: f32,
    coeff: f32,
    stage_count: usize,
    feedback: f32,
    feedback_drive: f32,
    mix: f32,
    sanitized: &mut u64,
    feedback_limited: &mut u64,
) -> f32 {
    let dry = sanitize_sample(input, sanitized);
    let fb_raw = sanitize_sample(
        channel.feedback_state * feedback * feedback_drive,
        sanitized,
    );
    if fb_raw.abs() > 0.75 {
        *feedback_limited += 1;
    }
    let fb_shaped = soft_limit(fb_raw) / feedback_drive;
    let mut signal = sanitize_sample(dry + fb_shaped, sanitized);

    let mut idx = 0;
    while idx < stage_count {
        signal = channel.stages[idx].process(signal, coeff, sanitized);
        idx += 1;
    }

    channel.feedback_state = sanitize_sample(signal, sanitized);
    channel.last_cutoff_hz = cutoff_hz;

    let out = dry * (1.0 - mix) + signal * mix;
    sanitize_sample(out, sanitized)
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

fn validate_frequency_range(
    min_freq_hz: f32,
    max_freq_hz: f32,
    sample_rate_hz: f32,
) -> Result<(), PhaserError> {
    let nyquist_limit = sample_rate_hz * 0.45;
    if !min_freq_hz.is_finite()
        || !max_freq_hz.is_finite()
        || min_freq_hz < MIN_SWEEP_FREQ_HZ
        || max_freq_hz <= min_freq_hz
        || max_freq_hz > nyquist_limit
    {
        return Err(PhaserError::InvalidFrequencyRange);
    }
    Ok(())
}

fn validate_lfo_rate(lfo_rate_hz: f32) -> Result<(), PhaserError> {
    if !lfo_rate_hz.is_finite() || lfo_rate_hz < 0.0 || lfo_rate_hz > MAX_LFO_RATE_HZ {
        return Err(PhaserError::InvalidLfoRate);
    }
    Ok(())
}

fn validate_stereo_phase_offset(offset_deg: f32) -> Result<(), PhaserError> {
    if !offset_deg.is_finite() || offset_deg < 0.0 || offset_deg > MAX_STEREO_PHASE_DEG {
        return Err(PhaserError::InvalidStereoPhaseOffset);
    }
    Ok(())
}

fn validate_feedback(feedback: f32) -> Result<(), PhaserError> {
    if !feedback.is_finite() || feedback < -MAX_FEEDBACK_ABS || feedback > MAX_FEEDBACK_ABS {
        return Err(PhaserError::InvalidFeedback);
    }
    Ok(())
}

fn validate_feedback_drive(feedback_drive: f32) -> Result<(), PhaserError> {
    if !feedback_drive.is_finite()
        || feedback_drive < MIN_FEEDBACK_DRIVE
        || feedback_drive > MAX_FEEDBACK_DRIVE
    {
        return Err(PhaserError::InvalidFeedbackDrive);
    }
    Ok(())
}

fn validate_mix(mix: f32) -> Result<(), PhaserError> {
    if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
        return Err(PhaserError::InvalidMix);
    }
    Ok(())
}

fn sanitize_sample(x: f32, sanitized: &mut u64) -> f32 {
    if !x.is_finite() {
        *sanitized += 1;
        return 0.0;
    }
    if x.abs() < DENORMAL_THRESHOLD {
        if x != 0.0 {
            *sanitized += 1;
        }
        return 0.0;
    }
    x
}

fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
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

fn wrap_turns(turns: f32) -> f32 {
    let wrapped = turns - floor_f32(turns);
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

fn floor_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -2_000_000.0, 2_000_000.0);
    let truncated = clamped as i32;
    let as_f32 = truncated as f32;
    if as_f32 > clamped {
        (truncated - 1) as f32
    } else {
        as_f32
    }
}

fn sin_turns(turns: f32) -> f32 {
    let t = wrap_turns(turns);
    let (sign, reduced) = if t < 0.25 {
        (1.0, t)
    } else if t < 0.5 {
        (1.0, 0.5 - t)
    } else if t < 0.75 {
        (-1.0, t - 0.5)
    } else {
        (-1.0, 1.0 - t)
    };
    let x = reduced * TAU_F32;
    let x2 = x * x;
    let poly = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 / 5_040.0)));
    sign * poly
}

fn lfo_unipolar(phase_turns: f32, waveform: LfoWaveform) -> f32 {
    let t = wrap_turns(phase_turns);
    match waveform {
        LfoWaveform::Sine => clamp_f32(0.5 + 0.5 * sin_turns(t), 0.0, 1.0),
        LfoWaveform::Triangle => {
            if t < 0.5 {
                clamp_f32(t * 2.0, 0.0, 1.0)
            } else {
                clamp_f32((1.0 - t) * 2.0, 0.0, 1.0)
            }
        }
    }
}

fn allpass_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = clamp_f32(cutoff_hz / sample_rate_hz, 1.0e-5, 0.45);
    let half_turns = ratio * 0.5;
    let s = sin_turns(half_turns);
    let c = sin_turns(half_turns + 0.25);
    let t = if c.abs() < 1.0e-6 { 1.0e6 } else { s / c };
    let coeff = (t - 1.0) / (t + 1.0);
    clamp_f32(coeff, -0.999_9, 0.999_9)
}

fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 23) & 0xff) as i32;
    let exp = exp_bits - 127;
    let mant_bits = (bits & 0x007f_ffff) | (127_u32 << 23);
    let mant = f32::from_bits(mant_bits);
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let ln_mant =
        2.0 * u * (1.0 + u2 * (1.0 / 3.0 + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0 + u2 / 9.0))));
    (exp as f32) + ln_mant / LN_2_F32
}

fn exp2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -120.0, 120.0);
    let n = floor_f32(clamped);
    let frac = clamped - n;
    let u = frac * LN_2_F32;
    let e_frac = 1.0
        + u * (1.0
            + u * (0.5 + u * ((1.0 / 6.0) + u * ((1.0 / 24.0) + u * ((1.0 / 120.0) + u / 720.0)))));
    let pow2_bits = (((n as i32) + 127) as u32) << 23;
    let pow2_n = f32::from_bits(pow2_bits);
    let _ = PI_F32;
    pow2_n * e_frac
}

#[cfg(test)]
mod tests;
