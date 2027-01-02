#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::fmt;

const MAX_STAGES: usize = 8;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FREQ_LIMIT_HZ: f32 = 20.0;
const NYQUIST_SAFETY_RATIO: f32 = 0.45;
const MIN_LFO_RATE_HZ: f32 = 0.01;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MIN_Q_FACTOR: f32 = 0.1;
const MAX_Q_FACTOR: f32 = 10.0;
const MAX_FEEDBACK_ABS: f32 = 0.95;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const INV_LN_2: f64 = 1.4426950408889634;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserStageCount {
    Four,
    Six,
    Eight,
}

impl PhaserStageCount {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    RampUp,
    RampDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidQFactor,
    InvalidLfoRate,
    InvalidDepth,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoPhaseOffset,
    BufferLengthMismatch,
}

impl PhaserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidFrequencyRange => {
                "扫频频率范围无效，必须满足 20 Hz <= 下限 < 上限 <= 0.45 * 采样率"
            }
            Self::InvalidQFactor => "品质因数 Q 无效，必须在 0.1 到 10.0 之间",
            Self::InvalidLfoRate => "低频振荡器速率无效，必须在 0.01 Hz 到 20.0 Hz 之间",
            Self::InvalidDepth => "调制深度无效，必须在 0.0 到 1.0 之间",
            Self::InvalidFeedback => "反馈系数无效，必须在 -0.95 到 0.95 之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 到 1.0 之间",
            Self::InvalidStereoPhaseOffset => "立体声相位偏移无效，必须在 0.0 到 1.0 周期之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f32,
    pub stages: PhaserStageCount,
    pub lfo_waveform: LfoWaveform,
    pub lfo_rate_hz: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub q_factor: f32,
    pub depth: f32,
    pub feedback: f32,
    pub wet_mix: f32,
    pub stereo_phase_offset: f32,
    pub feedback_soft_clip: bool,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: PhaserStageCount::Six,
            lfo_waveform: LfoWaveform::Sine,
            lfo_rate_hz: 0.5,
            min_freq_hz: 200.0,
            max_freq_hz: 3_200.0,
            q_factor: 0.707_106_77,
            depth: 1.0,
            feedback: 0.45,
            wet_mix: 0.5,
            stereo_phase_offset: 0.25,
            feedback_soft_clip: true,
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

        let max_allowed_freq = self.sample_rate_hz * NYQUIST_SAFETY_RATIO;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_FREQ_LIMIT_HZ
            || self.max_freq_hz > max_allowed_freq
            || self.min_freq_hz >= self.max_freq_hz
        {
            return Err(PhaserError::InvalidFrequencyRange);
        }

        if !self.q_factor.is_finite()
            || self.q_factor < MIN_Q_FACTOR
            || self.q_factor > MAX_Q_FACTOR
        {
            return Err(PhaserError::InvalidQFactor);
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

        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK_ABS
            || self.feedback > MAX_FEEDBACK_ABS
        {
            return Err(PhaserError::InvalidFeedback);
        }

        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(PhaserError::InvalidMix);
        }

        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > 1.0
        {
            return Err(PhaserError::InvalidStereoPhaseOffset);
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadAllpassCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadAllpassCoeffs {
    pub fn from_freq_q(freq_hz: f32, q_factor: f32, sample_rate_hz: f32) -> Self {
        let sr = (sample_rate_hz as f64).max(MIN_SAMPLE_RATE_HZ as f64);
        let max_f = sr * NYQUIST_SAFETY_RATIO as f64;
        let f = clamp_f64(freq_hz as f64, MIN_FREQ_LIMIT_HZ as f64, max_f);
        let q = clamp_f64(q_factor as f64, MIN_Q_FACTOR as f64, MAX_Q_FACTOR as f64);

        let omega = TAU * f / sr;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);
        let alpha = sn / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cs) * inv_a0;
        let b2 = 1.0;

        Self {
            b0,
            b1,
            b2,
            a1: b1,
            a2: b0,
        }
    }

    pub fn magnitude_response_squared(&self, freq_hz: f32, sample_rate_hz: f32) -> f64 {
        let omega = TAU * (freq_hz as f64) / (sample_rate_hz as f64);
        let (num_re, num_im, den_re, den_im) = self.eval_transfer(omega);
        let num_mag2 = num_re * num_re + num_im * num_im;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 <= DENORMAL_FLOOR {
            1.0
        } else {
            num_mag2 / den_mag2
        }
    }

    pub fn phase_response_rad(&self, freq_hz: f32, sample_rate_hz: f32) -> f64 {
        let omega = TAU * (freq_hz as f64) / (sample_rate_hz as f64);
        let (num_re, num_im, den_re, den_im) = self.eval_transfer(omega);
        let out_re = num_re * den_re + num_im * den_im;
        let out_im = num_im * den_re - num_re * den_im;
        atan2_f64(out_im, out_re)
    }

    fn eval_transfer(&self, omega: f64) -> (f64, f64, f64, f64) {
        let c1 = cos_f64(omega);
        let s1 = sin_f64(omega);
        let c2 = cos_f64(2.0 * omega);
        let s2 = sin_f64(2.0 * omega);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        (num_re, num_im, den_re, den_im)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadAllpassStage {
    z1: f64,
    z2: f64,
}

impl BiquadAllpassStage {
    fn process_sample(&mut self, input: f64, coeffs: &BiquadAllpassCoeffs) -> f64 {
        let x = sanitize_f64(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = sanitize_f64(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = sanitize_f64(coeffs.b2 * x - coeffs.a2 * y);
        sanitize_f64(y)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhaserLfo {
    phase: f64,
}

impl PhaserLfo {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn reset(&mut self, initial_phase: f32) {
        self.phase = wrap_unit_f64(initial_phase as f64);
    }

    pub fn value_at_offset(&self, waveform: LfoWaveform, phase_offset: f32) -> f64 {
        let p = wrap_unit_f64(self.phase + phase_offset as f64);
        let val = match waveform {
            LfoWaveform::Sine => 0.5 + 0.5 * sin_f64(TAU * p),
            LfoWaveform::Triangle => {
                if p < 0.5 {
                    p * 2.0
                } else {
                    (1.0 - p) * 2.0
                }
            }
            LfoWaveform::RampUp => p,
            LfoWaveform::RampDown => 1.0 - p,
        };
        clamp_f64(val, 0.0, 1.0)
    }

    pub fn advance(&mut self, rate_hz: f32, sample_rate_hz: f32) {
        let inc = (rate_hz as f64) / (sample_rate_hz as f64);
        self.phase = wrap_unit_f64(self.phase + inc);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserTelemetry {
    pub active_stages: usize,
    pub current_left_freq_hz: f32,
    pub current_right_freq_hz: f32,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
}

#[derive(Clone, Debug)]
pub struct BiquadAllpassPhaser {
    config: PhaserConfig,
    lfo: PhaserLfo,
    stages_left: [BiquadAllpassStage; MAX_STAGES],
    stages_right: [BiquadAllpassStage; MAX_STAGES],
    feedback_left: f64,
    feedback_right: f64,
    last_left_freq_hz: f32,
    last_right_freq_hz: f32,
    peak_output_abs: f32,
    processed_frames: u64,
}

impl BiquadAllpassPhaser {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        Ok(Self {
            last_left_freq_hz: config.min_freq_hz,
            last_right_freq_hz: config.min_freq_hz,
            config,
            lfo: PhaserLfo::new(),
            stages_left: [BiquadAllpassStage::default(); MAX_STAGES],
            stages_right: [BiquadAllpassStage::default(); MAX_STAGES],
            feedback_left: 0.0,
            feedback_right: 0.0,
            peak_output_abs: 0.0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> &PhaserConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo.reset(0.0);
        for stage in &mut self.stages_left {
            stage.reset();
        }
        for stage in &mut self.stages_right {
            stage.reset();
        }
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.last_left_freq_hz = self.config.min_freq_hz;
        self.last_right_freq_hz = self.config.min_freq_hz;
        self.peak_output_abs = 0.0;
        self.processed_frames = 0;
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        PhaserTelemetry {
            active_stages: self.config.stages.as_usize(),
            current_left_freq_hz: self.last_left_freq_hz,
            current_right_freq_hz: self.last_right_freq_hz,
            peak_output_abs: self.peak_output_abs,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let freq_l = self.sweep_freq_hz(0.0);
        let out_l = self.process_left_channel(input, freq_l);
        self.last_left_freq_hz = freq_l;
        self.last_right_freq_hz = freq_l;
        self.track_peak(out_l);
        self.processed_frames = self.processed_frames.saturating_add(1);
        self.lfo
            .advance(self.config.lfo_rate_hz, self.config.sample_rate_hz);
        out_l
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let freq_l = self.sweep_freq_hz(0.0);
        let freq_r = self.sweep_freq_hz(self.config.stereo_phase_offset);
        let out_l = self.process_left_channel(left, freq_l);
        let out_r = self.process_right_channel(right, freq_r);
        self.last_left_freq_hz = freq_l;
        self.last_right_freq_hz = freq_r;
        self.track_peak(out_l);
        self.track_peak(out_r);
        self.processed_frames = self.processed_frames.saturating_add(1);
        self.lfo
            .advance(self.config.lfo_rate_hz, self.config.sample_rate_hz);
        (out_l, out_r)
    }

    pub fn process_mono_buffer(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PhaserError> {
        if input.len() != output.len() {
            return Err(PhaserError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_mono_sample(*src);
        }
        Ok(())
    }

    pub fn process_stereo_buffers(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), PhaserError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(PhaserError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (out_l, out_r) = self.process_stereo_frame(left_in[i], right_in[i]);
            left_out[i] = out_l;
            right_out[i] = out_r;
        }
        Ok(())
    }

    fn sweep_freq_hz(&self, phase_offset: f32) -> f32 {
        let mod_raw = self
            .lfo
            .value_at_offset(self.config.lfo_waveform, phase_offset);
        let depth = self.config.depth as f64;
        let mod_norm = clamp_f64(0.5 + (mod_raw - 0.5) * depth, 0.0, 1.0);
        let min_f = self.config.min_freq_hz as f64;
        let max_f = self.config.max_freq_hz as f64;
        let octaves = log2_f64(max_f / min_f);
        let freq = min_f * exp2_f64(mod_norm * octaves);
        let max_allowed = (self.config.sample_rate_hz * NYQUIST_SAFETY_RATIO) as f64;
        clamp_f64(freq, MIN_FREQ_LIMIT_HZ as f64, max_allowed) as f32
    }

    fn process_left_channel(&mut self, input: f32, freq_hz: f32) -> f32 {
        let dry = sanitize_f64(input as f64);
        let coeffs = BiquadAllpassCoeffs::from_freq_q(
            freq_hz,
            self.config.q_factor,
            self.config.sample_rate_hz,
        );
        let stage_count = self.config.stages.as_usize();
        let fb = self.config.feedback as f64;
        let mut signal = sanitize_f64(dry + fb * self.feedback_left);
        if self.config.feedback_soft_clip {
            signal = soft_clip_f64(signal);
        }
        for stage in self.stages_left.iter_mut().take(stage_count) {
            signal = stage.process_sample(signal, &coeffs);
        }
        self.feedback_left = if self.config.feedback_soft_clip {
            soft_clip_f64(signal)
        } else {
            sanitize_f64(signal)
        };
        let wet = self.config.wet_mix as f64;
        let out = dry * (1.0 - wet) + signal * wet;
        sanitize_f64(out) as f32
    }

    fn process_right_channel(&mut self, input: f32, freq_hz: f32) -> f32 {
        let dry = sanitize_f64(input as f64);
        let coeffs = BiquadAllpassCoeffs::from_freq_q(
            freq_hz,
            self.config.q_factor,
            self.config.sample_rate_hz,
        );
        let stage_count = self.config.stages.as_usize();
        let fb = self.config.feedback as f64;
        let mut signal = sanitize_f64(dry + fb * self.feedback_right);
        if self.config.feedback_soft_clip {
            signal = soft_clip_f64(signal);
        }
        for stage in self.stages_right.iter_mut().take(stage_count) {
            signal = stage.process_sample(signal, &coeffs);
        }
        self.feedback_right = if self.config.feedback_soft_clip {
            soft_clip_f64(signal)
        } else {
            sanitize_f64(signal)
        };
        let wet = self.config.wet_mix as f64;
        let out = dry * (1.0 - wet) + signal * wet;
        sanitize_f64(out) as f32
    }

    fn track_peak(&mut self, sample: f32) {
        let abs = sample.abs();
        if abs.is_finite() && abs > self.peak_output_abs {
            self.peak_output_abs = abs;
        }
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn wrap_unit_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value - floor_f64(value);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn floor_f64(value: f64) -> f64 {
    let i = value as i64;
    if value < i as f64 {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn sin_f64(radians: f64) -> f64 {
    let mut x = radians - TAU * floor_f64((radians + PI) / TAU);
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    let term1 = x;
    let term2 = term1 * x2 / -6.0;
    let term3 = term2 * x2 / -20.0;
    let term4 = term3 * x2 / -42.0;
    let term5 = term4 * x2 / -72.0;
    let term6 = term5 * x2 / -110.0;
    let term7 = term6 * x2 / -156.0;
    clamp_f64(
        term1 + term2 + term3 + term4 + term5 + term6 + term7,
        -1.0,
        1.0,
    )
}

fn cos_f64(radians: f64) -> f64 {
    sin_f64(radians + FRAC_PI_2)
}

fn exp2_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -126.0, 126.0);
    let k_f = floor_f64(clamped + 0.5);
    let k = k_f as i64;
    let f = clamped - k_f;
    let r = f * LN_2;
    let mut p = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 12 {
        term = term * r / (n as f64);
        p += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    p * f64::from_bits(exp_bits)
}

fn log2_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let exp = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut sum = y;
    let mut num = y;
    let mut k = 3;
    while k <= 17 {
        num *= y2;
        sum += num / (k as f64);
        k += 2;
    }
    (exp as f64) + (2.0 * sum * INV_LN_2)
}

fn atan_approx_f64(z: f64) -> f64 {
    let abs_z = z.abs();
    if abs_z > 1.0 {
        let inv = 1.0 / abs_z;
        let a = atan_unit_f64(inv);
        let res = FRAC_PI_2 - a;
        if z < 0.0 { -res } else { res }
    } else {
        let res = atan_unit_f64(abs_z);
        if z < 0.0 { -res } else { res }
    }
}

fn atan_unit_f64(x: f64) -> f64 {
    if x > 0.414_213_562_373_095_03 {
        let t = (x - 1.0) / (x + 1.0);
        core::f64::consts::FRAC_PI_4 + atan_poly_f64(t)
    } else {
        atan_poly_f64(x)
    }
}

fn atan_poly_f64(t: f64) -> f64 {
    let t2 = t * t;
    let mut sum = t;
    let mut num = t;
    let mut sign = -1.0;
    let mut k = 3;
    while k <= 19 {
        num *= t2;
        sum += sign * num / (k as f64);
        sign = -sign;
        k += 2;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_approx_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_approx_f64(y / x) + PI
        } else {
            atan_approx_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn soft_clip_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -3.0, 3.0);
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[cfg(test)]
mod tests;
