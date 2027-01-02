#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_STAGES: usize = 12;
const MAX_VOICES: usize = 4;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MIN_RATE_HZ: f32 = 0.0;
const MAX_RATE_HZ: f32 = 40.0;
const MAX_ABS_FEEDBACK: f32 = 0.95;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const LN2: f32 = core::f32::consts::LN_2;
const LOG2_E: f32 = core::f32::consts::LOG2_E;
const ALLPASS_COEFF_LIMIT: f32 = 0.9995;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarberpoleDirection {
    Rising,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowShape {
    Hann,
    Sinusoidal,
    Triangular,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidStageCount,
    InvalidVoiceCount,
    InvalidRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoSpread,
    InvalidOutputGain,
    InvalidChannelLayout,
    NonFiniteInput,
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidFrequencyRange => {
                "频率范围无效，下限必须大于等于 20 Hz 且低于上限及奈奎斯特频率"
            }
            Self::InvalidStageCount => "全通级数无效，必须为 2 到 12 之间的偶数",
            Self::InvalidVoiceCount => "理发杆声部数量无效，必须在 2 到 4 之间",
            Self::InvalidRateHz => "调制速率无效，必须在 0 Hz 到 40 Hz 之间",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.95 到 0.95 之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 到 1.0 之间",
            Self::InvalidStereoSpread => "立体声相位展宽无效，必须在 0.0 到 1.0 之间",
            Self::InvalidOutputGain => "输出增益无效，必须在 0.0 到 4.0 之间",
            Self::InvalidChannelLayout => "音频声道布局或缓冲区长度无效",
            Self::NonFiniteInput => "输入采样包含非有限数值（NaN 或无穷大）",
        };
        f.write_str(message)
    }
}

impl Error for PhaserError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarberpolePhaserConfig {
    pub sample_rate_hz: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub rate_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub stereo_spread: f32,
    pub output_gain: f32,
    pub stage_count: usize,
    pub voice_count: usize,
    pub direction: BarberpoleDirection,
    pub window_shape: WindowShape,
    pub inverted_notch: bool,
}

impl BarberpolePhaserConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            min_freq_hz: 160.0,
            max_freq_hz: 3600.0,
            rate_hz: 0.35,
            feedback: 0.55,
            mix: 0.85,
            stereo_spread: 0.125,
            output_gain: 1.0,
            stage_count: 6,
            voice_count: 4,
            direction: BarberpoleDirection::Rising,
            window_shape: WindowShape::Hann,
            inverted_notch: false,
        }
    }

    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserError::InvalidSampleRate);
        }
        let nyquist_limit = self.sample_rate_hz * 0.45;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_CUTOFF_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz > nyquist_limit
        {
            return Err(PhaserError::InvalidFrequencyRange);
        }
        if self.stage_count < 2
            || self.stage_count > MAX_STAGES
            || !self.stage_count.is_multiple_of(2)
        {
            return Err(PhaserError::InvalidStageCount);
        }
        if self.voice_count < 2 || self.voice_count > MAX_VOICES {
            return Err(PhaserError::InvalidVoiceCount);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(PhaserError::InvalidRateHz);
        }
        if !self.feedback.is_finite() || abs_f32(self.feedback) > MAX_ABS_FEEDBACK {
            return Err(PhaserError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaserError::InvalidMix);
        }
        if !self.stereo_spread.is_finite() || self.stereo_spread < 0.0 || self.stereo_spread > 1.0 {
            return Err(PhaserError::InvalidStereoSpread);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(PhaserError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct VoiceState {
    stages: [f32; MAX_STAGES],
    feedback_state: f32,
    last_cutoff_hz: f32,
    last_weight: f32,
}

impl VoiceState {
    const fn zeroed() -> Self {
        Self {
            stages: [0.0; MAX_STAGES],
            feedback_state: 0.0,
            last_cutoff_hz: MIN_CUTOFF_HZ,
            last_weight: 0.0,
        }
    }

    fn reset(&mut self) {
        self.stages = [0.0; MAX_STAGES];
        self.feedback_state = 0.0;
        self.last_weight = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ChannelState {
    voices: [VoiceState; MAX_VOICES],
}

impl ChannelState {
    const fn zeroed() -> Self {
        Self {
            voices: [VoiceState::zeroed(); MAX_VOICES],
        }
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarberpolePhaserTelemetry {
    pub lfo_phase: f32,
    pub right_lfo_phase: f32,
    pub voice_count: usize,
    pub stage_count: usize,
    pub voice_weights: [f32; MAX_VOICES],
    pub voice_cutoffs_hz: [f32; MAX_VOICES],
    pub peak_output_abs: f32,
    pub feedback_energy: f32,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct BarberpoleAllpassNotchPhaser {
    config: BarberpolePhaserConfig,
    phase: f32,
    log2_ratio: f32,
    inv_sample_rate: f32,
    left: ChannelState,
    right: ChannelState,
    peak_output_abs: f32,
    feedback_energy: f32,
    processed_frames: u64,
}

impl BarberpoleAllpassNotchPhaser {
    pub fn new(config: BarberpolePhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let log2_ratio = log2_f32(config.max_freq_hz / config.min_freq_hz);
        let inv_sample_rate = 1.0 / config.sample_rate_hz;
        Ok(Self {
            config,
            phase: 0.0,
            log2_ratio,
            inv_sample_rate,
            left: ChannelState::zeroed(),
            right: ChannelState::zeroed(),
            peak_output_abs: 0.0,
            feedback_energy: 0.0,
            processed_frames: 0,
        })
    }

    pub fn from_defaults(sample_rate_hz: f32) -> Result<Self, PhaserError> {
        Self::new(BarberpolePhaserConfig::default_for_sample_rate(
            sample_rate_hz,
        ))
    }

    pub fn config(&self) -> BarberpolePhaserConfig {
        self.config
    }

    pub fn set_config(&mut self, config: BarberpolePhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        let sr_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3;
        let stage_changed = config.stage_count != self.config.stage_count;
        let voice_changed = config.voice_count != self.config.voice_count;
        self.config = config;
        self.log2_ratio = log2_f32(config.max_freq_hz / config.min_freq_hz);
        self.inv_sample_rate = 1.0 / config.sample_rate_hz;
        if sr_changed || stage_changed || voice_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), PhaserError> {
        if !rate_hz.is_finite() || rate_hz < MIN_RATE_HZ || rate_hz > MAX_RATE_HZ {
            return Err(PhaserError::InvalidRateHz);
        }
        self.config.rate_hz = rate_hz;
        Ok(())
    }

    pub fn set_frequency_range(&mut self, min_hz: f32, max_hz: f32) -> Result<(), PhaserError> {
        let nyquist_limit = self.config.sample_rate_hz * 0.45;
        if !min_hz.is_finite()
            || !max_hz.is_finite()
            || min_hz < MIN_CUTOFF_HZ
            || max_hz <= min_hz
            || max_hz > nyquist_limit
        {
            return Err(PhaserError::InvalidFrequencyRange);
        }
        self.config.min_freq_hz = min_hz;
        self.config.max_freq_hz = max_hz;
        self.log2_ratio = log2_f32(max_hz / min_hz);
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PhaserError> {
        if !feedback.is_finite() || abs_f32(feedback) > MAX_ABS_FEEDBACK {
            return Err(PhaserError::InvalidFeedback);
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), PhaserError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(PhaserError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_direction(&mut self, direction: BarberpoleDirection) {
        self.config.direction = direction;
    }

    pub fn set_window_shape(&mut self, window_shape: WindowShape) {
        self.config.window_shape = window_shape;
    }

    pub fn set_inverted_notch(&mut self, inverted: bool) {
        self.config.inverted_notch = inverted;
    }

    pub fn set_stereo_spread(&mut self, stereo_spread: f32) -> Result<(), PhaserError> {
        if !stereo_spread.is_finite() || stereo_spread < 0.0 || stereo_spread > 1.0 {
            return Err(PhaserError::InvalidStereoSpread);
        }
        self.config.stereo_spread = stereo_spread;
        Ok(())
    }

    pub fn set_output_gain(&mut self, output_gain: f32) -> Result<(), PhaserError> {
        if !output_gain.is_finite() || output_gain < 0.0 || output_gain > MAX_OUTPUT_GAIN {
            return Err(PhaserError::InvalidOutputGain);
        }
        self.config.output_gain = output_gain;
        Ok(())
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.left.reset();
        self.right.reset();
        self.peak_output_abs = 0.0;
        self.feedback_energy = 0.0;
        self.processed_frames = 0;
    }

    pub fn process_sample_mono(&mut self, input: f32) -> Result<f32, PhaserError> {
        if !input.is_finite() {
            return Err(PhaserError::NonFiniteInput);
        }
        let phase_now = self.phase;
        let out = process_channel(
            &self.config,
            &mut self.left,
            input,
            phase_now,
            self.log2_ratio,
            self.inv_sample_rate,
        );
        let abs_out = abs_f32(out);
        if abs_out > self.peak_output_abs {
            self.peak_output_abs = abs_out;
        }
        self.feedback_energy = channel_feedback_energy(&self.left, self.config.voice_count);
        self.advance_phase();
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(out)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), PhaserError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(PhaserError::NonFiniteInput);
        }
        let phase_l = self.phase;
        let phase_r = wrap_unit(self.phase + self.config.stereo_spread);
        let out_l = process_channel(
            &self.config,
            &mut self.left,
            left,
            phase_l,
            self.log2_ratio,
            self.inv_sample_rate,
        );
        let out_r = process_channel(
            &self.config,
            &mut self.right,
            right,
            phase_r,
            self.log2_ratio,
            self.inv_sample_rate,
        );
        let peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak > self.peak_output_abs {
            self.peak_output_abs = peak;
        }
        let fb_l = channel_feedback_energy(&self.left, self.config.voice_count);
        let fb_r = channel_feedback_energy(&self.right, self.config.voice_count);
        self.feedback_energy = 0.5 * (fb_l + fb_r);
        self.advance_phase();
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok((out_l, out_r))
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) -> Result<(), PhaserError> {
        for sample in samples.iter_mut() {
            *sample = self.process_sample_mono(*sample)?;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::InvalidChannelLayout);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_block_interleaved(
        &mut self,
        interleaved: &mut [f32],
        channels: usize,
    ) -> Result<(), PhaserError> {
        if channels != 1 && channels != 2 {
            return Err(PhaserError::InvalidChannelLayout);
        }
        if !interleaved.len().is_multiple_of(channels) {
            return Err(PhaserError::InvalidChannelLayout);
        }
        if channels == 1 {
            return self.process_block_mono(interleaved);
        }
        let frames = interleaved.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) =
                self.process_sample_stereo(interleaved[idx], interleaved[idx + 1])?;
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BarberpolePhaserTelemetry {
        let mut voice_weights = [0.0; MAX_VOICES];
        let mut voice_cutoffs_hz = [0.0; MAX_VOICES];
        let count = self.config.voice_count;
        let inv_count = 1.0 / (count as f32);
        for idx in 0..count {
            let voice_phase = wrap_unit(self.phase + (idx as f32) * inv_count);
            voice_weights[idx] = window_weight(voice_phase, self.config.window_shape);
            voice_cutoffs_hz[idx] =
                cutoff_for_phase(self.config.min_freq_hz, self.log2_ratio, voice_phase);
        }
        BarberpolePhaserTelemetry {
            lfo_phase: self.phase,
            right_lfo_phase: wrap_unit(self.phase + self.config.stereo_spread),
            voice_count: count,
            stage_count: self.config.stage_count,
            voice_weights,
            voice_cutoffs_hz,
            peak_output_abs: self.peak_output_abs,
            feedback_energy: self.feedback_energy,
            processed_frames: self.processed_frames,
        }
    }

    pub fn estimate_notch_hz(&self, voice_index: usize) -> Option<f32> {
        if voice_index >= self.config.voice_count {
            return None;
        }
        let inv_count = 1.0 / (self.config.voice_count as f32);
        let voice_phase = wrap_unit(self.phase + (voice_index as f32) * inv_count);
        Some(cutoff_for_phase(
            self.config.min_freq_hz,
            self.log2_ratio,
            voice_phase,
        ))
    }

    pub fn magnitude_response_at(&self, freq_hz: f32, voice_phase: f32) -> f32 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.config.sample_rate_hz * 0.5 {
            return 0.0;
        }
        let p = wrap_unit(voice_phase);
        let cutoff = cutoff_for_phase(self.config.min_freq_hz, self.log2_ratio, p);
        let coeff = allpass_coeff(cutoff, self.inv_sample_rate);
        let omega = TAU * freq_hz * self.inv_sample_rate;
        let cos_w = cos_rad(omega);
        let sin_w = sin_rad(omega);
        let num_re = coeff + cos_w;
        let num_im = -sin_w;
        let den_re = 1.0 + coeff * cos_w;
        let den_im = -coeff * sin_w;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        let stage_re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let stage_im = (num_im * den_re - num_re * den_im) / den_mag_sq;

        let mut ap_re = 1.0;
        let mut ap_im = 0.0;
        for _ in 0..self.config.stage_count {
            let next_re = ap_re * stage_re - ap_im * stage_im;
            let next_im = ap_re * stage_im + ap_im * stage_re;
            ap_re = next_re;
            ap_im = next_im;
        }

        let polarity = if self.config.inverted_notch {
            -1.0
        } else {
            1.0
        };
        let dry_weight = 1.0 - 0.5 * self.config.mix;
        let wet_weight = 0.5 * self.config.mix * polarity;
        let total_re = dry_weight + wet_weight * ap_re;
        let total_im = wet_weight * ap_im;
        sqrt_f32(total_re * total_re + total_im * total_im) * self.config.output_gain
    }

    fn advance_phase(&mut self) {
        let delta = self.config.rate_hz * self.inv_sample_rate;
        match self.config.direction {
            BarberpoleDirection::Rising => {
                self.phase = wrap_unit(self.phase + delta);
            }
            BarberpoleDirection::Falling => {
                self.phase = wrap_unit(self.phase - delta);
            }
        }
    }
}

fn process_channel(
    config: &BarberpolePhaserConfig,
    state: &mut ChannelState,
    input: f32,
    base_phase: f32,
    log2_ratio: f32,
    inv_sample_rate: f32,
) -> f32 {
    let voice_count = config.voice_count;
    let inv_count = 1.0 / (voice_count as f32);
    let polarity = if config.inverted_notch { -1.0 } else { 1.0 };
    let mut weighted_allpass = 0.0;
    let mut weight_sum = 0.0;

    for idx in 0..voice_count {
        let voice_phase = wrap_unit(base_phase + (idx as f32) * inv_count);
        let weight = window_weight(voice_phase, config.window_shape);
        let cutoff = cutoff_for_phase(config.min_freq_hz, log2_ratio, voice_phase);
        let coeff = allpass_coeff(cutoff, inv_sample_rate);
        let voice = &mut state.voices[idx];
        let fb = config.feedback * tanh_f32(voice.feedback_state);
        let mut x = input + fb;

        for stage in 0..config.stage_count {
            let y = coeff * x + voice.stages[stage];
            let next_state = x - coeff * y;
            voice.stages[stage] = flush_denormal(next_state);
            x = y;
        }

        let clean_x = flush_denormal(x);
        voice.feedback_state = clean_x;
        voice.last_cutoff_hz = cutoff;
        voice.last_weight = weight;
        weighted_allpass += clean_x * weight;
        weight_sum += weight;
    }

    let ap_out = if weight_sum > 1.0e-6 {
        weighted_allpass / weight_sum
    } else {
        0.0
    };
    let notch_wet = 0.5 * (input + polarity * ap_out);
    let mixed = input * (1.0 - config.mix) + notch_wet * config.mix;
    flush_denormal(mixed * config.output_gain)
}

fn channel_feedback_energy(state: &ChannelState, voice_count: usize) -> f32 {
    let mut acc = 0.0;
    for idx in 0..voice_count {
        let v = state.voices[idx].feedback_state;
        acc += v * v;
    }
    acc / (voice_count as f32)
}

fn cutoff_for_phase(min_freq_hz: f32, log2_ratio: f32, voice_phase: f32) -> f32 {
    min_freq_hz * exp2_f32(voice_phase * log2_ratio)
}

fn allpass_coeff(cutoff_hz: f32, inv_sample_rate: f32) -> f32 {
    let normalized = clamp_f32(cutoff_hz * inv_sample_rate, 1.0e-4, 0.45);
    let t = tan_rad(PI * normalized);
    let raw = (t - 1.0) / (t + 1.0);
    clamp_f32(raw, -ALLPASS_COEFF_LIMIT, ALLPASS_COEFF_LIMIT)
}

fn window_weight(phase: f32, shape: WindowShape) -> f32 {
    let p = wrap_unit(phase);
    match shape {
        WindowShape::Hann => 0.5 * (1.0 - cos_rad(TAU * p)),
        WindowShape::Sinusoidal => sin_rad(PI * p),
        WindowShape::Triangular => {
            if p < 0.5 {
                2.0 * p
            } else {
                2.0 * (1.0 - p)
            }
        }
    }
}

fn wrap_unit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let frac = x - floor_f32(x);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let trunc = (x as i32) as f32;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn sin_rad(x: f32) -> f32 {
    let turns = x / TAU;
    let wrapped = wrap_unit(turns);
    let q = wrapped * 4.0;
    let (sign, reduced) = if q < 1.0 {
        (1.0, q)
    } else if q < 2.0 {
        (1.0, 2.0 - q)
    } else if q < 3.0 {
        (-1.0, q - 2.0)
    } else {
        (-1.0, 4.0 - q)
    };
    let u = reduced * (PI * 0.5);
    let u2 = u * u;
    let poly = 1.0
        + u2 * (-1.666_665_7e-1 + u2 * (8.333_025e-3 + u2 * (-1.980_741_9e-4 + u2 * 2.601_903e-6)));
    sign * u * poly
}

fn cos_rad(x: f32) -> f32 {
    sin_rad(x + PI * 0.5)
}

fn tan_rad(x: f32) -> f32 {
    let c = cos_rad(x);
    let safe_c = if abs_f32(c) < 1.0e-5 {
        if c < 0.0 { -1.0e-5 } else { 1.0e-5 }
    } else {
        c
    };
    sin_rad(x) / safe_c
}

fn exp2_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -120.0, 120.0);
    let fl = floor_f32(clamped);
    let frac = clamped - fl;
    let n = fl as i32;
    let t = frac * LN2;
    let t2 = t * t;
    let poly =
        1.0 + t + t2 * (0.5 + t * (1.0 / 6.0 + t * (1.0 / 24.0 + t * (1.0 / 120.0 + t / 720.0))));
    let pow2_n = f32::from_bits(((n + 127) as u32) << 23);
    pow2_n * poly
}

fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let ln_mant =
        2.0 * y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0 + y2 * (1.0 / 9.0)))));
    (exp as f32) + ln_mant * LOG2_E
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn tanh_f32(x: f32) -> f32 {
    let c = clamp_f32(x, -3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

#[cfg(test)]
mod tests;
