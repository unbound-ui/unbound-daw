#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_STAGES: usize = 8;
const MAX_VOICES: usize = 6;
const MIN_VOICES: usize = 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SWEEP_FREQ_HZ: f64 = 20.0;
const MAX_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK_ABS: f64 = 0.98;
const MIN_DRIVE: f64 = 0.25;
const MAX_DRIVE: f64 = 8.0;
const MAX_OUTPUT_TRIM: f64 = 4.0;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const PI: f64 = 3.141_592_653_589_793;
const TWO_PI: f64 = 6.283_185_307_179_586;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const QUARTER_PI: f64 = 0.785_398_163_397_448_3;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const SQRT2: f64 = 1.414_213_562_373_095_1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarberpolePhaserError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidRateHz,
    InvalidFeedback,
    InvalidMix,
    InvalidDepth,
    InvalidStereoOffset,
    InvalidStageCount,
    InvalidVoiceCount,
    InvalidDrive,
    InvalidOutputTrim,
    BufferLengthMismatch,
    StereoChannelMismatch,
}

impl fmt::Display for BarberpolePhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequencyRange => {
                "扫频下限频率必须大于或等于 20 Hz 且严格小于扫频上限频率及奈奎斯特频率"
            }
            Self::InvalidRateHz => "调制速率必须为有限数且绝对值不超过 20 Hz",
            Self::InvalidFeedback => "反馈系数必须为有限数且位于 -0.98 至 0.98 之间",
            Self::InvalidMix => "干湿比必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidDepth => "调制深度必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidStereoOffset => "立体声正交相位偏移必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidStageCount => "全通级数仅支持 6 级或 8 级",
            Self::InvalidVoiceCount => "交错声部数量必须位于 2 至 6 之间",
            Self::InvalidDrive => "反馈饱和驱动增益必须为有限数且位于 0.25 至 8.0 之间",
            Self::InvalidOutputTrim => "输出微调增益必须为有限数且位于 0.0 至 4.0 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::StereoChannelMismatch => "左右声道缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

impl Error for BarberpolePhaserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassStageCount {
    Stages6,
    Stages8,
}

impl AllpassStageCount {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Stages6 => 6,
            Self::Stages8 => 8,
        }
    }

    pub fn from_usize(stages: usize) -> Result<Self, BarberpolePhaserError> {
        match stages {
            6 => Ok(Self::Stages6),
            8 => Ok(Self::Stages8),
            _ => Err(BarberpolePhaserError::InvalidStageCount),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarberpoleDirection {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationMode {
    Tanh,
    SoftCubic,
    Algebraic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarberpolePhaserParams {
    pub sample_rate: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub rate_hz: f64,
    pub direction: BarberpoleDirection,
    pub stage_count: AllpassStageCount,
    pub voice_count: usize,
    pub feedback: f64,
    pub feedback_polarity: FeedbackPolarity,
    pub feedback_drive: f64,
    pub saturation_mode: SaturationMode,
    pub depth: f64,
    pub mix: f64,
    pub stereo_phase_offset: f64,
    pub output_trim: f64,
    pub bypass: bool,
}

impl Default for BarberpolePhaserParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            min_freq_hz: 120.0,
            max_freq_hz: 4_800.0,
            rate_hz: 0.35,
            direction: BarberpoleDirection::Ascending,
            stage_count: AllpassStageCount::Stages8,
            voice_count: 4,
            feedback: 0.55,
            feedback_polarity: FeedbackPolarity::Positive,
            feedback_drive: 1.25,
            saturation_mode: SaturationMode::Tanh,
            depth: 1.0,
            mix: 0.5,
            stereo_phase_offset: 0.25,
            output_trim: 1.0,
            bypass: false,
        }
    }
}

impl BarberpolePhaserParams {
    pub fn validate(&self) -> Result<(), BarberpolePhaserError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(BarberpolePhaserError::InvalidSampleRate);
        }
        let nyquist_limit = self.sample_rate * 0.48;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_SWEEP_FREQ_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz >= nyquist_limit
        {
            return Err(BarberpolePhaserError::InvalidFrequencyRange);
        }
        if !self.rate_hz.is_finite() || self.rate_hz.abs() > MAX_RATE_HZ {
            return Err(BarberpolePhaserError::InvalidRateHz);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(BarberpolePhaserError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BarberpolePhaserError::InvalidMix);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(BarberpolePhaserError::InvalidDepth);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > 1.0
        {
            return Err(BarberpolePhaserError::InvalidStereoOffset);
        }
        if self.voice_count < MIN_VOICES || self.voice_count > MAX_VOICES {
            return Err(BarberpolePhaserError::InvalidVoiceCount);
        }
        if !self.feedback_drive.is_finite()
            || self.feedback_drive < MIN_DRIVE
            || self.feedback_drive > MAX_DRIVE
        {
            return Err(BarberpolePhaserError::InvalidDrive);
        }
        if !self.output_trim.is_finite()
            || self.output_trim < 0.0
            || self.output_trim > MAX_OUTPUT_TRIM
        {
            return Err(BarberpolePhaserError::InvalidOutputTrim);
        }
        Ok(())
    }

    fn signed_feedback(&self) -> f64 {
        match self.feedback_polarity {
            FeedbackPolarity::Positive => self.feedback,
            FeedbackPolarity::Negative => -self.feedback,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessReport {
    pub processed_frames: usize,
    pub non_finite_inputs: usize,
    pub non_finite_outputs: usize,
    pub peak_output_abs: f32,
    pub limiter_engaged_samples: usize,
}

impl Default for ProcessReport {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            non_finite_inputs: 0,
            non_finite_outputs: 0,
            peak_output_abs: 0.0,
            limiter_engaged_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderAllpass {
    state: f64,
}

impl FirstOrderAllpass {
    fn zero() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> (f64, bool) {
        let (clean_in, bad_in) = sanitize_f64(input);
        let (clean_state, bad_state) = sanitize_f64(self.state);
        let raw_out = coeff * clean_in + clean_state;
        let (clean_out, bad_out) = sanitize_f64(raw_out);
        let next_state = clean_in - coeff * clean_out;
        let (clean_next, bad_next) = sanitize_f64(next_state);
        self.state = if bad_out || bad_next {
            0.0
        } else {
            flush_denormal_f64(clean_next)
        };
        let sanitized = bad_in || bad_state || bad_out || bad_next;
        (flush_denormal_f64(clean_out), sanitized)
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassChain {
    stages: [FirstOrderAllpass; MAX_STAGES],
}

impl AllpassChain {
    fn zero() -> Self {
        Self {
            stages: [FirstOrderAllpass::zero(); MAX_STAGES],
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
    }

    fn process(&mut self, input: f64, coeff: f64, stage_count: usize) -> (f64, bool) {
        let mut signal = input;
        let mut had_non_finite = false;
        let mut idx = 0;
        while idx < stage_count {
            let (out, bad) = self.stages[idx].process(signal, coeff);
            signal = out;
            if bad {
                had_non_finite = true;
            }
            idx += 1;
        }
        (signal, had_non_finite)
    }
}

#[derive(Debug, Clone, Copy)]
struct ShepardVoice {
    chain: AllpassChain,
    feedback_state: f64,
}

impl ShepardVoice {
    fn zero() -> Self {
        Self {
            chain: AllpassChain::zero(),
            feedback_state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.chain.reset();
        self.feedback_state = 0.0;
    }

    fn process(
        &mut self,
        input: f64,
        coeff: f64,
        stage_count: usize,
        signed_feedback: f64,
        drive: f64,
        mode: SaturationMode,
    ) -> (f64, bool, bool) {
        let (clean_fb_state, bad_fb) = sanitize_f64(self.feedback_state);
        let pre_drive = clean_fb_state * drive;
        let limiter_engaged = pre_drive.abs() > 0.75;
        let saturated_fb = apply_saturation(pre_drive, mode) * signed_feedback;
        let driven_in = input + saturated_fb;
        let (out, bad_chain) = self.chain.process(driven_in, coeff, stage_count);
        let (clean_out, bad_out) = sanitize_f64(out);
        let had_non_finite = bad_fb || bad_chain || bad_out;
        self.feedback_state = if had_non_finite {
            0.0
        } else {
            flush_denormal_f64(clean_out)
        };
        (self.feedback_state, had_non_finite, limiter_engaged)
    }
}

#[derive(Debug, Clone)]
pub struct BarberpolePhaserDsp {
    params: BarberpolePhaserParams,
    log_min_freq: f64,
    log_max_freq: f64,
    phase: f64,
    phase_inc: f64,
    voices: [[ShepardVoice; MAX_VOICES]; 2],
}

impl BarberpolePhaserDsp {
    pub fn new(params: BarberpolePhaserParams) -> Result<Self, BarberpolePhaserError> {
        params.validate()?;
        let log_min_freq = ln_approx(params.min_freq_hz);
        let log_max_freq = ln_approx(params.max_freq_hz);
        let phase_inc = params.rate_hz / params.sample_rate;
        Ok(Self {
            params,
            log_min_freq,
            log_max_freq,
            phase: 0.0,
            phase_inc,
            voices: [[ShepardVoice::zero(); MAX_VOICES]; 2],
        })
    }

    pub fn set_params(
        &mut self,
        params: BarberpolePhaserParams,
    ) -> Result<(), BarberpolePhaserError> {
        params.validate()?;
        self.params = params;
        self.log_min_freq = ln_approx(params.min_freq_hz);
        self.log_max_freq = ln_approx(params.max_freq_hz);
        self.phase_inc = params.rate_hz / params.sample_rate;
        Ok(())
    }

    pub fn params(&self) -> &BarberpolePhaserParams {
        &self.params
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        let mut ch = 0;
        while ch < 2 {
            let mut v = 0;
            while v < MAX_VOICES {
                self.voices[ch][v].reset();
                v += 1;
            }
            ch += 1;
        }
    }

    pub fn instantaneous_voice_weights(&self, channel: usize) -> [f64; MAX_VOICES] {
        let mut weights = [0.0; MAX_VOICES];
        let count = self.params.voice_count;
        let ch_offset = if channel == 0 {
            0.0
        } else {
            self.params.stereo_phase_offset
        };
        let norm = 2.0 / (count as f64);
        let mut idx = 0;
        while idx < count {
            let voice_phase =
                wrap_unit_phase(self.phase + ch_offset + (idx as f64) / (count as f64));
            weights[idx] = hann_window(voice_phase) * norm;
            idx += 1;
        }
        weights
    }

    pub fn instantaneous_voice_freqs_hz(&self, channel: usize) -> [f64; MAX_VOICES] {
        let mut freqs = [0.0; MAX_VOICES];
        let count = self.params.voice_count;
        let ch_offset = if channel == 0 {
            0.0
        } else {
            self.params.stereo_phase_offset
        };
        let mut idx = 0;
        while idx < count {
            let voice_phase =
                wrap_unit_phase(self.phase + ch_offset + (idx as f64) / (count as f64));
            freqs[idx] = self.voice_freq_hz(voice_phase);
            idx += 1;
        }
        freqs
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r, _, _, _) = self.process_frame_internal(left, right);
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) -> ProcessReport {
        let mut report = ProcessReport::default();
        let mut idx = 0;
        while idx < buffer.len() {
            let sample = buffer[idx];
            let (out_l, _, bad_in, bad_out, limited) = self.process_frame_internal(sample, sample);
            buffer[idx] = out_l;
            report.processed_frames += 1;
            if bad_in {
                report.non_finite_inputs += 1;
            }
            if bad_out {
                report.non_finite_outputs += 1;
            }
            if limited {
                report.limiter_engaged_samples += 1;
            }
            let mag = out_l.abs();
            if mag > report.peak_output_abs {
                report.peak_output_abs = mag;
            }
            idx += 1;
        }
        report
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ProcessReport, BarberpolePhaserError> {
        if input.len() != output.len() {
            return Err(BarberpolePhaserError::BufferLengthMismatch);
        }
        let mut report = ProcessReport::default();
        let mut idx = 0;
        while idx < input.len() {
            let sample = input[idx];
            let (out_l, _, bad_in, bad_out, limited) = self.process_frame_internal(sample, sample);
            output[idx] = out_l;
            report.processed_frames += 1;
            if bad_in {
                report.non_finite_inputs += 1;
            }
            if bad_out {
                report.non_finite_outputs += 1;
            }
            if limited {
                report.limiter_engaged_samples += 1;
            }
            let mag = out_l.abs();
            if mag > report.peak_output_abs {
                report.peak_output_abs = mag;
            }
            idx += 1;
        }
        Ok(report)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ProcessReport, BarberpolePhaserError> {
        if left.len() != right.len() {
            return Err(BarberpolePhaserError::StereoChannelMismatch);
        }
        let mut report = ProcessReport::default();
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r, bad_in, bad_out, limited) =
                self.process_frame_internal(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            report.processed_frames += 1;
            if bad_in {
                report.non_finite_inputs += 1;
            }
            if bad_out {
                report.non_finite_outputs += 1;
            }
            if limited {
                report.limiter_engaged_samples += 1;
            }
            let mag_l = out_l.abs();
            let mag_r = out_r.abs();
            let peak = if mag_l > mag_r { mag_l } else { mag_r };
            if peak > report.peak_output_abs {
                report.peak_output_abs = peak;
            }
            idx += 1;
        }
        Ok(report)
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<ProcessReport, BarberpolePhaserError> {
        if in_left.len() != in_right.len() || out_left.len() != out_right.len() {
            return Err(BarberpolePhaserError::StereoChannelMismatch);
        }
        if in_left.len() != out_left.len() {
            return Err(BarberpolePhaserError::BufferLengthMismatch);
        }
        let mut report = ProcessReport::default();
        let mut idx = 0;
        while idx < in_left.len() {
            let (out_l, out_r, bad_in, bad_out, limited) =
                self.process_frame_internal(in_left[idx], in_right[idx]);
            out_left[idx] = out_l;
            out_right[idx] = out_r;
            report.processed_frames += 1;
            if bad_in {
                report.non_finite_inputs += 1;
            }
            if bad_out {
                report.non_finite_outputs += 1;
            }
            if limited {
                report.limiter_engaged_samples += 1;
            }
            let mag_l = out_l.abs();
            let mag_r = out_r.abs();
            let peak = if mag_l > mag_r { mag_l } else { mag_r };
            if peak > report.peak_output_abs {
                report.peak_output_abs = peak;
            }
            idx += 1;
        }
        Ok(report)
    }

    fn process_frame_internal(&mut self, left: f32, right: f32) -> (f32, f32, bool, bool, bool) {
        let (clean_l_f32, bad_l) = sanitize_f32(left);
        let (clean_r_f32, bad_r) = sanitize_f32(right);
        let bad_in = bad_l || bad_r;
        if self.params.bypass {
            self.advance_phase();
            return (clean_l_f32, clean_r_f32, bad_in, false, false);
        }

        let in_l = clean_l_f32 as f64;
        let in_r = clean_r_f32 as f64;
        let (wet_l, bad_out_l, lim_l) = self.process_channel(0, in_l, 0.0);
        let (wet_r, bad_out_r, lim_r) =
            self.process_channel(1, in_r, self.params.stereo_phase_offset);
        self.advance_phase();

        let mix = self.params.mix;
        let dry_gain = 1.0 - mix;
        let trim = self.params.output_trim;

        let raw_l = (in_l * dry_gain + wet_l * mix) * trim;
        let raw_r = (in_r * dry_gain + wet_r * mix) * trim;
        let (safe_l, bad_final_l) = sanitize_f64(raw_l);
        let (safe_r, bad_final_r) = sanitize_f64(raw_r);
        let out_l = flush_denormal_f32(safe_l as f32);
        let out_r = flush_denormal_f32(safe_r as f32);
        let bad_out = bad_out_l || bad_out_r || bad_final_l || bad_final_r;
        let limited = lim_l || lim_r;
        (out_l, out_r, bad_in, bad_out, limited)
    }

    fn process_channel(&mut self, channel: usize, input: f64, ch_offset: f64) -> (f64, bool, bool) {
        let count = self.params.voice_count;
        let stages = self.params.stage_count.as_usize();
        let signed_fb = self.params.signed_feedback();
        let drive = self.params.feedback_drive;
        let mode = self.params.saturation_mode;
        let norm = 2.0 / (count as f64);

        let mut wet_sum = 0.0;
        let mut had_bad = false;
        let mut limiter_hit = false;

        let mut idx = 0;
        while idx < count {
            let voice_phase =
                wrap_unit_phase(self.phase + ch_offset + (idx as f64) / (count as f64));
            let weight = hann_window(voice_phase) * norm;
            let fc = self.voice_freq_hz(voice_phase);
            let coeff = allpass_coeff(fc, self.params.sample_rate);
            let (voice_out, bad_voice, limited) =
                self.voices[channel][idx].process(input, coeff, stages, signed_fb, drive, mode);
            wet_sum += voice_out * weight;
            if bad_voice {
                had_bad = true;
            }
            if limited {
                limiter_hit = true;
            }
            idx += 1;
        }
        let (clean_wet, bad_sum) = sanitize_f64(wet_sum);
        (clean_wet, had_bad || bad_sum, limiter_hit)
    }

    fn voice_freq_hz(&self, voice_phase: f64) -> f64 {
        let directional = match self.params.direction {
            BarberpoleDirection::Ascending => voice_phase,
            BarberpoleDirection::Descending => 1.0 - voice_phase,
        };
        let modulated = 0.5 + (directional - 0.5) * self.params.depth;
        let log_fc = self.log_min_freq + modulated * (self.log_max_freq - self.log_min_freq);
        let fc = exp_approx(log_fc);
        clamp_f64(fc, 10.0, self.params.sample_rate * 0.48)
    }

    fn advance_phase(&mut self) {
        self.phase = wrap_unit_phase(self.phase + self.phase_inc);
    }
}

pub fn allpass_coeff(freq_hz: f64, sample_rate: f64) -> f64 {
    let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let safe_fc = clamp_f64(freq_hz, 10.0, safe_sr * 0.48);
    let tan_w = tan_approx(PI * safe_fc / safe_sr);
    let denom = 1.0 + tan_w;
    if !denom.is_finite() || denom.abs() < 1.0e-12 {
        return 0.0;
    }
    clamp_f64((1.0 - tan_w) / denom, -0.999_999, 0.999_999)
}

pub fn hann_window(unit_phase: f64) -> f64 {
    let wrapped = wrap_unit_phase(unit_phase);
    0.5 * (1.0 - cos_unit(wrapped))
}

pub fn apply_saturation(x: f64, mode: SaturationMode) -> f64 {
    let (clean, _) = sanitize_f64(x);
    match mode {
        SaturationMode::Tanh => tanh_approx(clean),
        SaturationMode::SoftCubic => {
            if clean >= 1.5 {
                1.0
            } else if clean <= -1.5 {
                -1.0
            } else {
                let scaled = clean * (2.0 / 3.0);
                scaled * (1.5 - 0.5 * scaled * scaled)
            }
        }
        SaturationMode::Algebraic => clean / sqrt_approx(1.0 + clean * clean),
    }
}

fn sanitize_f64(x: f64) -> (f64, bool) {
    if x.is_finite() {
        (flush_denormal_f64(x), false)
    } else {
        (0.0, true)
    }
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (flush_denormal_f32(x), false)
    } else {
        (0.0, true)
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if x.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if x.abs() < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        x
    }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        lo
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn wrap_unit_phase(p: f64) -> f64 {
    if !p.is_finite() {
        return 0.0;
    }
    let frac = p - floor_f64(p);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 4_503_599_627_370_496.0 || x <= -4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = x as i64;
    let t_f64 = truncated as f64;
    if t_f64 > x { t_f64 - 1.0 } else { t_f64 }
}

fn round_nearest_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sin_cos_approx(radians: f64) -> (f64, f64) {
    if !radians.is_finite() {
        return (0.0, 1.0);
    }
    let k = round_nearest_i64(radians / HALF_PI);
    let r = radians - (k as f64) * HALF_PI;
    let r2 = r * r;
    let s_poly = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0 + r2 * (-1.0 / 39_916_800.0))))));
    let c_poly = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0)))));
    match k.rem_euclid(4) {
        0 => (s_poly, c_poly),
        1 => (c_poly, -s_poly),
        2 => (-s_poly, -c_poly),
        _ => (-c_poly, s_poly),
    }
}

fn cos_unit(turns: f64) -> f64 {
    let (_, c) = sin_cos_approx(wrap_unit_phase(turns) * TWO_PI);
    c
}

fn tan_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, -HALF_PI + 1.0e-6, HALF_PI - 1.0e-6);
    if clamped.abs() <= QUARTER_PI {
        let (s, c) = sin_cos_approx(clamped);
        s / c
    } else {
        let (s, c) = sin_cos_approx(clamped);
        if c.abs() < 1.0e-12 {
            if clamped > 0.0 { 1.0e12 } else { -1.0e12 }
        } else {
            s / c
        }
    }
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    if x > 700.0 {
        return f64::from_bits(0x7FE0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = round_nearest_i64(x * INV_LN2);
    let r = x - (k as f64) * LN2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0
                                    + r * (1.0 / 40_320.0 + r * (1.0 / 362_880.0)))))))));
    ldexp_f64(p, k as i32)
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    let mut rem = exp;
    let mut acc = x;
    while rem > 1000 {
        acc *= f64::from_bits(((1000 + 1023) as u64) << 52);
        rem -= 1000;
    }
    while rem < -1000 {
        acc *= f64::from_bits(((-1000 + 1023) as u64) << 52);
        rem += 1000;
    }
    let biased = (rem + 1023) as u64;
    acc * f64::from_bits(biased << 52)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7FF) as i32 - 1023;
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT2 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = 2.0
        * y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0 + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0)))))));
    (exp as f64) * LN2 + series
}

fn tanh_approx(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    let num = e2x - 1.0;
    let den = e2x + 1.0;
    if !den.is_finite() || den == 0.0 {
        if x > 0.0 { 1.0 } else { -1.0 }
    } else {
        clamp_f64(num / den, -1.0, 1.0)
    }
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1FF8_0000_0000_0000;
    let mut g = f64::from_bits(guess_bits);
    let mut iter = 0;
    while iter < 6 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

#[cfg(test)]
mod tests;
