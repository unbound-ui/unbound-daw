#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, PI};
use core::fmt;

const STAGE_COUNT: usize = 6;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SWEEP_FREQ_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.48;
const MAX_LFO_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK_ABS: f64 = 0.95;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 12.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const SOFT_CLIP_LIMIT: f64 = 4.0;
const TAN_PI_OVER_12: f64 = 0.267_949_192_431_122_7;
const TAN_5PI_OVER_12: f64 = 3.732_050_807_568_877_6;
const INV_SQRT_3: f64 = 0.577_350_269_189_625_7;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    RampUp,
    RampDown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidMinFrequency,
    InvalidMaxFrequency,
    InvalidLfoRate,
    InvalidFeedback,
    InvalidWetMix,
    InvalidStereoOffset,
    InvalidOutputGain,
    BufferLengthMismatch,
}

impl PhaserError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidMinFrequency => "扫频下限频率必须为有限正数且不低于 10 Hz",
            Self::InvalidMaxFrequency => {
                "扫频上限频率必须高于扫频下限频率且低于奈奎斯特频率的 0.48 倍"
            }
            Self::InvalidLfoRate => "LFO 频率必须为有限数且位于 0.0 至 20.0 Hz 之间",
            Self::InvalidFeedback => "反馈深度必须为有限数且位于 -0.95 至 0.95 之间",
            Self::InvalidWetMix => "干湿混合比例必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidStereoOffset => "立体声相位偏移必须为有限数且位于 0.0 至 1.0 周期之间",
            Self::InvalidOutputGain => "输出增益必须为有限数且位于 -24.0 至 12.0 dB 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub lfo_rate_hz: f64,
    pub feedback: f64,
    pub wet_mix: f64,
    pub output_gain_db: f64,
    pub stereo_phase_offset_cycles: f64,
    pub waveform: LfoWaveform,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            min_freq_hz: 200.0,
            max_freq_hz: 4_000.0,
            lfo_rate_hz: 0.5,
            feedback: 0.35,
            wet_mix: 0.5,
            output_gain_db: 0.0,
            stereo_phase_offset_cycles: 0.25,
            waveform: LfoWaveform::Sine,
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
        if !self.min_freq_hz.is_finite() || self.min_freq_hz < MIN_SWEEP_FREQ_HZ {
            return Err(PhaserError::InvalidMinFrequency);
        }
        let max_allowed_hz = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.max_freq_hz.is_finite()
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz > max_allowed_hz
        {
            return Err(PhaserError::InvalidMaxFrequency);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.0
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(PhaserError::InvalidLfoRate);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(PhaserError::InvalidFeedback);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(PhaserError::InvalidWetMix);
        }
        if !self.stereo_phase_offset_cycles.is_finite()
            || self.stereo_phase_offset_cycles < 0.0
            || self.stereo_phase_offset_cycles >= 1.0
        {
            return Err(PhaserError::InvalidStereoOffset);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(PhaserError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserTelemetry {
    pub current_freq_l_hz: f64,
    pub current_freq_r_hz: f64,
    pub current_coeff_l: f64,
    pub current_coeff_r: f64,
    pub lfo_phase_l: f64,
    pub lfo_phase_r: f64,
    pub feedback_state_l: f64,
    pub feedback_state_r: f64,
    pub last_peak_abs: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct FirstOrderAllPass {
    z1: f64,
}

impl FirstOrderAllPass {
    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let output = sanitize_sample(coeff * input + self.z1);
        self.z1 = sanitize_sample(input - coeff * output);
        output
    }
}

#[derive(Clone, Copy, Debug)]
struct PhaserChannel {
    stages: [FirstOrderAllPass; STAGE_COUNT],
    feedback_state: f64,
    current_freq_hz: f64,
    current_coeff: f64,
}

impl PhaserChannel {
    fn new(initial_freq_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = allpass_coeff_from_hz(initial_freq_hz, sample_rate_hz);
        Self {
            stages: [FirstOrderAllPass::default(); STAGE_COUNT],
            feedback_state: 0.0,
            current_freq_hz: initial_freq_hz,
            current_coeff: coeff,
        }
    }

    fn reset(&mut self, initial_freq_hz: f64, sample_rate_hz: f64) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.feedback_state = 0.0;
        self.current_freq_hz = initial_freq_hz;
        self.current_coeff = allpass_coeff_from_hz(initial_freq_hz, sample_rate_hz);
    }

    fn process_sample(
        &mut self,
        input: f64,
        freq_hz: f64,
        sample_rate_hz: f64,
        feedback: f64,
        wet_mix: f64,
        output_gain_lin: f64,
    ) -> f64 {
        let coeff = allpass_coeff_from_hz(freq_hz, sample_rate_hz);
        self.current_freq_hz = freq_hz;
        self.current_coeff = coeff;

        let dry = sanitize_sample(input);
        let mut signal = sanitize_sample(dry + feedback * self.feedback_state);
        for stage in &mut self.stages {
            signal = stage.process(signal, coeff);
        }
        self.feedback_state = soft_limit_feedback(signal);

        let mixed = dry * (1.0 - wet_mix) + signal * wet_mix;
        sanitize_sample(mixed * output_gain_lin)
    }
}

#[derive(Clone, Debug)]
pub struct SixStagePhaserDsp {
    config: PhaserConfig,
    log_min_freq: f64,
    log_span: f64,
    phase_inc_cycles: f64,
    output_gain_lin: f64,
    lfo_phase: f64,
    left: PhaserChannel,
    right: PhaserChannel,
    last_peak_abs: f32,
}

impl SixStagePhaserDsp {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let log_min_freq = ln_approx(config.min_freq_hz);
        let log_max_freq = ln_approx(config.max_freq_hz);
        let log_span = log_max_freq - log_min_freq;
        let phase_inc_cycles = config.lfo_rate_hz / config.sample_rate_hz;
        let output_gain_lin = db_to_linear(config.output_gain_db);
        let freq_l = sweep_frequency_hz(0.0, config.waveform, log_min_freq, log_span);
        let freq_r = sweep_frequency_hz(
            config.stereo_phase_offset_cycles,
            config.waveform,
            log_min_freq,
            log_span,
        );
        Ok(Self {
            config,
            log_min_freq,
            log_span,
            phase_inc_cycles,
            output_gain_lin,
            lfo_phase: 0.0,
            left: PhaserChannel::new(freq_l, config.sample_rate_hz),
            right: PhaserChannel::new(freq_r, config.sample_rate_hz),
            last_peak_abs: 0.0,
        })
    }

    pub fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn stage_count(&self) -> usize {
        STAGE_COUNT
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        let sample_rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 0.0;
        self.config = config;
        self.log_min_freq = ln_approx(config.min_freq_hz);
        self.log_span = ln_approx(config.max_freq_hz) - self.log_min_freq;
        self.phase_inc_cycles = config.lfo_rate_hz / config.sample_rate_hz;
        self.output_gain_lin = db_to_linear(config.output_gain_db);
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        let freq_l =
            sweep_frequency_hz(0.0, self.config.waveform, self.log_min_freq, self.log_span);
        let freq_r = sweep_frequency_hz(
            self.config.stereo_phase_offset_cycles,
            self.config.waveform,
            self.log_min_freq,
            self.log_span,
        );
        self.left.reset(freq_l, self.config.sample_rate_hz);
        self.right.reset(freq_r, self.config.sample_rate_hz);
        self.last_peak_abs = 0.0;
    }

    pub fn set_lfo_phase(&mut self, phase_cycles: f64) {
        if phase_cycles.is_finite() {
            self.lfo_phase = wrap_unit(phase_cycles);
        }
    }

    pub fn current_lfo_phase(&self) -> f64 {
        self.lfo_phase
    }

    pub fn process_mono(&mut self, input: f32) -> f32 {
        let freq_l = sweep_frequency_hz(
            self.lfo_phase,
            self.config.waveform,
            self.log_min_freq,
            self.log_span,
        );
        let sample = self.left.process_sample(
            input as f64,
            freq_l,
            self.config.sample_rate_hz,
            self.config.feedback,
            self.config.wet_mix,
            self.output_gain_lin,
        ) as f32;
        self.advance_phase();
        self.last_peak_abs = sample.abs();
        sample
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        let mut peak = 0.0_f32;
        for sample in buffer.iter_mut() {
            let out = self.process_mono(*sample);
            let mag = out.abs();
            if mag > peak {
                peak = mag;
            }
            *sample = out;
        }
        self.last_peak_abs = peak;
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PhaserError> {
        if input.len() != output.len() {
            return Err(PhaserError::BufferLengthMismatch);
        }
        let mut peak = 0.0_f32;
        for (in_s, out_s) in input.iter().zip(output.iter_mut()) {
            let processed = self.process_mono(*in_s);
            let mag = processed.abs();
            if mag > peak {
                peak = mag;
            }
            *out_s = processed;
        }
        self.last_peak_abs = peak;
        Ok(())
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let phase_l = self.lfo_phase;
        let phase_r = wrap_unit(self.lfo_phase + self.config.stereo_phase_offset_cycles);
        let freq_l = sweep_frequency_hz(
            phase_l,
            self.config.waveform,
            self.log_min_freq,
            self.log_span,
        );
        let freq_r = sweep_frequency_hz(
            phase_r,
            self.config.waveform,
            self.log_min_freq,
            self.log_span,
        );
        let out_l = self.left.process_sample(
            left as f64,
            freq_l,
            self.config.sample_rate_hz,
            self.config.feedback,
            self.config.wet_mix,
            self.output_gain_lin,
        ) as f32;
        let out_r = self.right.process_sample(
            right as f64,
            freq_r,
            self.config.sample_rate_hz,
            self.config.feedback,
            self.config.wet_mix,
            self.output_gain_lin,
        ) as f32;
        self.advance_phase();
        let peak_l = out_l.abs();
        let peak_r = out_r.abs();
        self.last_peak_abs = if peak_l >= peak_r { peak_l } else { peak_r };
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::BufferLengthMismatch);
        }
        let mut peak = 0.0_f32;
        for (l_s, r_s) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo(*l_s, *r_s);
            let mag_l = out_l.abs();
            let mag_r = out_r.abs();
            if mag_l > peak {
                peak = mag_l;
            }
            if mag_r > peak {
                peak = mag_r;
            }
            *l_s = out_l;
            *r_s = out_r;
        }
        self.last_peak_abs = peak;
        Ok(())
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        PhaserTelemetry {
            current_freq_l_hz: self.left.current_freq_hz,
            current_freq_r_hz: self.right.current_freq_hz,
            current_coeff_l: self.left.current_coeff,
            current_coeff_r: self.right.current_coeff,
            lfo_phase_l: self.lfo_phase,
            lfo_phase_r: wrap_unit(self.lfo_phase + self.config.stereo_phase_offset_cycles),
            feedback_state_l: self.left.feedback_state,
            feedback_state_r: self.right.feedback_state,
            last_peak_abs: self.last_peak_abs,
        }
    }

    pub fn allpass_coefficient_for_hz(freq_hz: f64, sample_rate_hz: f64) -> f64 {
        allpass_coeff_from_hz(freq_hz, sample_rate_hz)
    }

    pub fn stage_phase_rad(freq_hz: f64, center_hz: f64, sample_rate_hz: f64) -> f64 {
        let t_f = tan_half_omega(freq_hz, sample_rate_hz);
        let t_c = tan_half_omega(center_hz, sample_rate_hz);
        if t_c <= 0.0 {
            return 0.0;
        }
        -2.0 * atan_approx(t_f / t_c)
    }

    pub fn total_phase_rad(freq_hz: f64, center_hz: f64, sample_rate_hz: f64) -> f64 {
        (STAGE_COUNT as f64) * Self::stage_phase_rad(freq_hz, center_hz, sample_rate_hz)
    }

    pub fn notch_frequencies_hz(center_hz: f64, sample_rate_hz: f64) -> [f64; 3] {
        let t_c = tan_half_omega(center_hz, sample_rate_hz);
        let scale = sample_rate_hz / PI;
        let f1 = scale * atan_approx(t_c * TAN_PI_OVER_12);
        let f2 = center_hz;
        let f3 = scale * atan_approx(t_c * TAN_5PI_OVER_12);
        [f1, f2, f3]
    }

    pub fn lfo_unipolar(phase_cycles: f64, waveform: LfoWaveform) -> f64 {
        let p = wrap_unit(phase_cycles);
        match waveform {
            LfoWaveform::Sine => 0.5 - 0.5 * cos_unit(p),
            LfoWaveform::Triangle => {
                if p < 0.5 {
                    p * 2.0
                } else {
                    2.0 - p * 2.0
                }
            }
            LfoWaveform::RampUp => p,
            LfoWaveform::RampDown => 1.0 - p,
        }
    }

    fn advance_phase(&mut self) {
        self.lfo_phase = wrap_unit(self.lfo_phase + self.phase_inc_cycles);
    }
}

fn sweep_frequency_hz(
    phase_cycles: f64,
    waveform: LfoWaveform,
    log_min: f64,
    log_span: f64,
) -> f64 {
    let mod_u = SixStagePhaserDsp::lfo_unipolar(phase_cycles, waveform);
    exp_approx(log_min + mod_u * log_span)
}

fn allpass_coeff_from_hz(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let nyquist_cap = sample_rate_hz * MAX_NYQUIST_RATIO;
    let clamped = freq_hz.clamp(MIN_SWEEP_FREQ_HZ, nyquist_cap);
    let t = tan_half_omega(clamped, sample_rate_hz);
    ((t - 1.0) / (t + 1.0)).clamp(-0.999_999, 0.999_999)
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() < DENORMAL_FLOOR {
        return 0.0;
    }
    x
}

fn soft_limit_feedback(x: f64) -> f64 {
    let s = sanitize_sample(x);
    if s > SOFT_CLIP_LIMIT {
        SOFT_CLIP_LIMIT
    } else if s < -SOFT_CLIP_LIMIT {
        -SOFT_CLIP_LIMIT
    } else {
        s
    }
}

fn wrap_unit(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let frac = x - floor_f64(x);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let t = x as i64;
    let tf = t as f64;
    if tf > x { tf - 1.0 } else { tf }
}

fn round_f64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (0.1 * core::f64::consts::LN_10))
}

fn ldexp_pow2(exp: i64) -> f64 {
    let clamped = exp.clamp(-1022, 1023);
    let bits = ((clamped + 1023) as u64) << 52;
    f64::from_bits(bits)
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k = round_f64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut acc = 1.0;
    acc = 1.0 + r * acc / 10.0;
    acc = 1.0 + r * acc / 9.0;
    acc = 1.0 + r * acc / 8.0;
    acc = 1.0 + r * acc / 7.0;
    acc = 1.0 + r * acc / 6.0;
    acc = 1.0 + r * acc / 5.0;
    acc = 1.0 + r * acc / 4.0;
    acc = 1.0 + r * acc / 3.0;
    acc = 1.0 + r * acc / 2.0;
    acc = 1.0 + r * acc;
    acc * ldexp_pow2(k)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let exp = exp_biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut acc = 1.0 / 15.0;
    acc = acc * t2 + 1.0 / 13.0;
    acc = acc * t2 + 1.0 / 11.0;
    acc = acc * t2 + 1.0 / 9.0;
    acc = acc * t2 + 1.0 / 7.0;
    acc = acc * t2 + 1.0 / 5.0;
    acc = acc * t2 + 1.0 / 3.0;
    acc = acc * t2 + 1.0;
    2.0 * t * acc + (exp as f64) * LN_2
}

fn sin_reduced(theta: f64) -> f64 {
    let x2 = theta * theta;
    let mut acc = 1.0 / 6_227_020_800.0;
    acc = acc * x2 - 1.0 / 39_916_800.0;
    acc = acc * x2 + 1.0 / 362_880.0;
    acc = acc * x2 - 1.0 / 5_040.0;
    acc = acc * x2 + 1.0 / 120.0;
    acc = acc * x2 - 1.0 / 6.0;
    theta * (1.0 + x2 * acc)
}

fn cos_reduced(theta: f64) -> f64 {
    let x2 = theta * theta;
    let mut acc = 1.0 / 479_001_600.0;
    acc = acc * x2 - 1.0 / 3_628_800.0;
    acc = acc * x2 + 1.0 / 40_320.0;
    acc = acc * x2 - 1.0 / 720.0;
    acc = acc * x2 + 1.0 / 24.0;
    acc = acc * x2 - 0.5;
    1.0 + x2 * acc
}

fn sin_unit(phase_cycles: f64) -> f64 {
    let p = wrap_unit(phase_cycles);
    let q = p * 4.0;
    if q < 1.0 {
        sin_reduced(q * (PI * 0.5))
    } else if q < 2.0 {
        cos_reduced((q - 1.0) * (PI * 0.5))
    } else if q < 3.0 {
        -sin_reduced((q - 2.0) * (PI * 0.5))
    } else {
        -cos_reduced((q - 3.0) * (PI * 0.5))
    }
}

fn cos_unit(phase_cycles: f64) -> f64 {
    sin_unit(phase_cycles + 0.25)
}

fn tan_half_omega(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped = freq_hz.clamp(0.0, sample_rate_hz * MAX_NYQUIST_RATIO);
    let phase_cycles = (clamped / sample_rate_hz) * 0.5;
    let s = sin_unit(phase_cycles);
    let c = cos_unit(phase_cycles);
    if c.abs() < 1.0e-12 { 1.0e12 } else { s / c }
}

fn atan_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            PI * 0.5
        } else {
            -PI * 0.5
        };
    }
    if x < 0.0 {
        return -atan_approx(-x);
    }
    if x > 1.0 {
        return PI * 0.5 - atan_approx(1.0 / x);
    }
    let (offset, u) = if x > TAN_PI_OVER_12 {
        (PI / 6.0, (x - INV_SQRT_3) / (1.0 + INV_SQRT_3 * x))
    } else {
        (0.0, x)
    };
    let u2 = u * u;
    let mut acc = 1.0 / 17.0;
    acc = acc * u2 - 1.0 / 15.0;
    acc = acc * u2 + 1.0 / 13.0;
    acc = acc * u2 - 1.0 / 11.0;
    acc = acc * u2 + 1.0 / 9.0;
    acc = acc * u2 - 1.0 / 7.0;
    acc = acc * u2 + 1.0 / 5.0;
    acc = acc * u2 - 1.0 / 3.0;
    offset + u * (1.0 + u2 * acc)
}

#[cfg(test)]
mod tests;
