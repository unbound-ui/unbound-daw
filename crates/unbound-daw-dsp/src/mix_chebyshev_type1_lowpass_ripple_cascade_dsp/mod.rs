#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MAX_ORDER: usize = 12;
const MAX_STAGES: usize = 6;
const MAX_CHANNELS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.45;
const MIN_RIPPLE_DB: f64 = 0.01;
const MAX_RIPPLE_DB: f64 = 6.0;
const MAX_OUTPUT_GAIN: f64 = 16.0;
const MIN_DB_FLOOR: f64 = -240.0;
const EPS_TINY: f64 = 1.0e-18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChebyshevType1Error {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidOrder,
    InvalidPassbandRippleDb,
    InvalidOutputGain,
    InvalidWetMix,
    InvalidChannelCount,
    NonFiniteSample,
    FrameBufferMismatch,
}

impl ChebyshevType1Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 1000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffHz => "截止频率必须为有限正数且处于 10 Hz 至采样率 0.45 倍之间",
            Self::InvalidOrder => "滤波器阶数必须处于 1 至 12 之间",
            Self::InvalidPassbandRippleDb => "通带纹波必须为有限正数且处于 0.01 dB 至 6.0 dB 之间",
            Self::InvalidOutputGain => "输出增益必须为有限正数且不超过 16.0",
            Self::InvalidWetMix => "干湿比必须为有限数且处于 0.0 至 1.0 之间",
            Self::InvalidChannelCount => "声道数必须处于 1 至 8 之间",
            Self::NonFiniteSample => "输入样本包含非有限数值",
            Self::FrameBufferMismatch => "缓冲区长度与声道数或配对声道长度不匹配",
        }
    }
}

impl fmt::Display for ChebyshevType1Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChebyshevType1GainMode {
    #[default]
    NaturalPassbandPeak,
    NormalizedDc,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChebyshevType1LowpassConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub order: usize,
    pub passband_ripple_db: f64,
    pub output_gain: f64,
    pub wet_mix: f64,
    pub gain_mode: ChebyshevType1GainMode,
}

impl Default for ChebyshevType1LowpassConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 4_000.0,
            order: 4,
            passband_ripple_db: 1.0,
            output_gain: 1.0,
            wet_mix: 1.0,
            gain_mode: ChebyshevType1GainMode::NaturalPassbandPeak,
        }
    }
}

impl ChebyshevType1LowpassConfig {
    pub fn validate(&self) -> Result<(), ChebyshevType1Error> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ChebyshevType1Error::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(ChebyshevType1Error::InvalidCutoffHz);
        }
        if self.order == 0 || self.order > MAX_ORDER {
            return Err(ChebyshevType1Error::InvalidOrder);
        }
        if !self.passband_ripple_db.is_finite()
            || self.passband_ripple_db < MIN_RIPPLE_DB
            || self.passband_ripple_db > MAX_RIPPLE_DB
        {
            return Err(ChebyshevType1Error::InvalidPassbandRippleDb);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(ChebyshevType1Error::InvalidOutputGain);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ChebyshevType1Error::InvalidWetMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub is_first_order: bool,
}

impl Default for BiquadCoefficients {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            is_first_order: false,
        }
    }
}

impl BiquadCoefficients {
    pub fn evaluate_complex(&self, omega_rad: f64) -> (f64, f64) {
        let c1 = cos_f64(omega_rad);
        let s1 = -sin_f64(omega_rad);
        let c2 = cos_f64(2.0 * omega_rad);
        let s2 = -sin_f64(2.0 * omega_rad);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= EPS_TINY {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }

    pub fn magnitude_response(&self, omega_rad: f64) -> f64 {
        let (re, im) = self.evaluate_complex(omega_rad);
        sqrt_f64(re * re + im * im)
    }

    pub fn phase_response_rad(&self, omega_rad: f64) -> f64 {
        let (re, im) = self.evaluate_complex(omega_rad);
        atan2_f64(im, re)
    }

    pub fn max_pole_radius(&self) -> f64 {
        if self.is_first_order {
            return abs_f64(self.a1);
        }
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            sqrt_f64(abs_f64(self.a2))
        } else {
            let root_disc = sqrt_f64(disc);
            let r1 = abs_f64(0.5 * (-self.a1 + root_disc));
            let r2 = abs_f64(0.5 * (-self.a1 - root_disc));
            if r1 > r2 { r1 } else { r2 }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    pub s1: f64,
    pub s2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, coeff: &BiquadCoefficients) -> f64 {
        let out = coeff.b0 * input + self.s1;
        let next_s1 = coeff.b1 * input - coeff.a1 * out + self.s2;
        let next_s2 = coeff.b2 * input - coeff.a2 * out;
        self.s1 = flush_denormal(next_s1);
        self.s2 = flush_denormal(next_s2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChebyshevType1CascadeSnapshot {
    pub order: usize,
    pub stage_count: usize,
    pub epsilon: f64,
    pub dc_gain_linear: f64,
    pub dc_gain_db: f64,
    pub cutoff_hz: f64,
    pub passband_ripple_db: f64,
    pub max_pole_radius: f64,
    pub is_stable: bool,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChebyshevType1LowpassCascadeDsp {
    config: ChebyshevType1LowpassConfig,
    stages: [BiquadCoefficients; MAX_STAGES],
    stage_count: usize,
    states: [[BiquadState; MAX_STAGES]; MAX_CHANNELS],
    epsilon: f64,
    dc_gain_linear: f64,
    max_pole_radius: f64,
    processed_frames: u64,
}

impl ChebyshevType1LowpassCascadeDsp {
    pub fn new(config: ChebyshevType1LowpassConfig) -> Result<Self, ChebyshevType1Error> {
        config.validate()?;
        let (stages, stage_count, epsilon, dc_gain_linear, max_pole_radius) =
            design_chebyshev_type1_lowpass(&config);
        Ok(Self {
            config,
            stages,
            stage_count,
            states: [[BiquadState::default(); MAX_STAGES]; MAX_CHANNELS],
            epsilon,
            dc_gain_linear,
            max_pole_radius,
            processed_frames: 0,
        })
    }

    pub fn update_config(
        &mut self,
        config: ChebyshevType1LowpassConfig,
    ) -> Result<(), ChebyshevType1Error> {
        config.validate()?;
        let (stages, stage_count, epsilon, dc_gain_linear, max_pole_radius) =
            design_chebyshev_type1_lowpass(&config);
        if self.config.order != config.order {
            self.reset();
        }
        self.config = config;
        self.stages = stages;
        self.stage_count = stage_count;
        self.epsilon = epsilon;
        self.dc_gain_linear = dc_gain_linear;
        self.max_pole_radius = max_pole_radius;
        Ok(())
    }

    pub fn config(&self) -> ChebyshevType1LowpassConfig {
        self.config
    }

    pub fn stage_count(&self) -> usize {
        self.stage_count
    }

    pub fn stage_coefficients(&self, index: usize) -> Option<BiquadCoefficients> {
        if index < self.stage_count {
            Some(self.stages[index])
        } else {
            None
        }
    }

    pub fn epsilon(&self) -> f64 {
        self.epsilon
    }

    pub fn dc_gain_linear(&self) -> f64 {
        self.dc_gain_linear
    }

    pub fn max_pole_radius(&self) -> f64 {
        self.max_pole_radius
    }

    pub fn is_stable(&self) -> bool {
        self.max_pole_radius.is_finite() && self.max_pole_radius < 1.0
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn reset(&mut self) {
        for ch_states in &mut self.states {
            for state in ch_states {
                state.reset();
            }
        }
        self.processed_frames = 0;
    }

    fn process_channel_core(&mut self, channel: usize, input: f64) -> f64 {
        let mut x = input;
        for stage_idx in 0..self.stage_count {
            x = self.states[channel][stage_idx].process_sample(x, &self.stages[stage_idx]);
        }
        let wet = x * self.dc_gain_linear * self.config.output_gain;
        let dry = input * self.config.output_gain;
        let mix = self.config.wet_mix;
        flush_denormal(dry * (1.0 - mix) + wet * mix)
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = if input.is_finite() { input } else { 0.0 };
        let out = self.process_channel_core(0, clean);
        self.processed_frames = self.processed_frames.saturating_add(1);
        out
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(f64::from(input)) as f32
    }

    pub fn process_sample_checked(&mut self, input: f64) -> Result<f64, ChebyshevType1Error> {
        if !input.is_finite() {
            return Err(ChebyshevType1Error::NonFiniteSample);
        }
        let out = self.process_channel_core(0, input);
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(out)
    }

    pub fn process_frame_in_place(&mut self, frame: &mut [f64]) -> Result<(), ChebyshevType1Error> {
        if frame.is_empty() || frame.len() > MAX_CHANNELS {
            return Err(ChebyshevType1Error::InvalidChannelCount);
        }
        for sample in frame.iter() {
            if !sample.is_finite() {
                return Err(ChebyshevType1Error::NonFiniteSample);
            }
        }
        for (ch, sample) in frame.iter_mut().enumerate() {
            *sample = self.process_channel_core(ch, *sample);
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(())
    }

    pub fn process_frame_f32_in_place(
        &mut self,
        frame: &mut [f32],
    ) -> Result<(), ChebyshevType1Error> {
        if frame.is_empty() || frame.len() > MAX_CHANNELS {
            return Err(ChebyshevType1Error::InvalidChannelCount);
        }
        for sample in frame.iter() {
            if !sample.is_finite() {
                return Err(ChebyshevType1Error::NonFiniteSample);
            }
        }
        for (ch, sample) in frame.iter_mut().enumerate() {
            *sample = self.process_channel_core(ch, f64::from(*sample)) as f32;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_mono_f32_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f32(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ChebyshevType1Error> {
        if left.len() != right.len() {
            return Err(ChebyshevType1Error::FrameBufferMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(ChebyshevType1Error::NonFiniteSample);
            }
            *l = self.process_channel_core(0, *l);
            *r = self.process_channel_core(1, *r);
            self.processed_frames = self.processed_frames.saturating_add(1);
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f64],
        channels: usize,
    ) -> Result<(), ChebyshevType1Error> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(ChebyshevType1Error::InvalidChannelCount);
        }
        if !buffer.len().is_multiple_of(channels) {
            return Err(ChebyshevType1Error::FrameBufferMismatch);
        }
        for frame in buffer.chunks_exact_mut(channels) {
            self.process_frame_in_place(frame)?;
        }
        Ok(())
    }

    pub fn evaluate_complex_hz(&self, freq_hz: f64) -> (f64, f64) {
        let clamped = clamp_f64(freq_hz, 0.0, 0.5 * self.config.sample_rate_hz);
        let omega = 2.0 * PI * clamped / self.config.sample_rate_hz;
        let mut re = self.dc_gain_linear;
        let mut im = 0.0;
        for idx in 0..self.stage_count {
            let (s_re, s_im) = self.stages[idx].evaluate_complex(omega);
            let next_re = re * s_re - im * s_im;
            let next_im = re * s_im + im * s_re;
            re = next_re;
            im = next_im;
        }
        (re, im)
    }

    pub fn magnitude_response_hz(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.evaluate_complex_hz(freq_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_db_hz(&self, freq_hz: f64) -> f64 {
        linear_to_db(self.magnitude_response_hz(freq_hz))
    }

    pub fn phase_response_rad_hz(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.evaluate_complex_hz(freq_hz);
        atan2_f64(im, re)
    }

    pub fn group_delay_samples_hz(&self, freq_hz: f64) -> f64 {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        let df = clamp_f64(self.config.sample_rate_hz * 1.0e-5, 0.05, 5.0);
        let f_lo = clamp_f64(freq_hz - df, 0.0, nyquist);
        let f_hi = clamp_f64(freq_hz + df, 0.0, nyquist);
        let span_hz = f_hi - f_lo;
        if span_hz <= EPS_TINY {
            return 0.0;
        }
        let d_omega = 2.0 * PI * span_hz / self.config.sample_rate_hz;
        let p_lo = self.phase_response_rad_hz(f_lo);
        let p_hi = self.phase_response_rad_hz(f_hi);
        let mut d_phase = p_hi - p_lo;
        while d_phase > PI {
            d_phase -= 2.0 * PI;
        }
        while d_phase < -PI {
            d_phase += 2.0 * PI;
        }
        -d_phase / d_omega
    }

    pub fn snapshot(&self) -> ChebyshevType1CascadeSnapshot {
        ChebyshevType1CascadeSnapshot {
            order: self.config.order,
            stage_count: self.stage_count,
            epsilon: self.epsilon,
            dc_gain_linear: self.dc_gain_linear,
            dc_gain_db: linear_to_db(self.dc_gain_linear),
            cutoff_hz: self.config.cutoff_hz,
            passband_ripple_db: self.config.passband_ripple_db,
            max_pole_radius: self.max_pole_radius,
            is_stable: self.is_stable(),
            processed_frames: self.processed_frames,
        }
    }
}

fn design_chebyshev_type1_lowpass(
    config: &ChebyshevType1LowpassConfig,
) -> ([BiquadCoefficients; MAX_STAGES], usize, f64, f64, f64) {
    let n = config.order;
    let n_f64 = n as f64;
    let epsilon = sqrt_f64(pow10_f64(config.passband_ripple_db * 0.1) - 1.0);
    let mu = asinh_f64(1.0 / epsilon) / n_f64;
    let sinh_mu = sinh_f64(mu);
    let cosh_mu = cosh_f64(mu);
    let warped = tan_f64(PI * config.cutoff_hz / config.sample_rate_hz);
    let k_sq = warped * warped;

    let mut stages = [BiquadCoefficients::default(); MAX_STAGES];
    let mut stage_count = 0usize;
    let mut max_radius = 0.0f64;

    let pair_count = n / 2;
    for k in 0..pair_count {
        let theta = PI * (2.0 * (k as f64) + 1.0) / (2.0 * n_f64);
        let sigma = -sinh_mu * sin_f64(theta);
        let omega = cosh_mu * cos_f64(theta);
        let c1 = -2.0 * sigma;
        let c0 = sigma * sigma + omega * omega;
        let c0_k_sq = c0 * k_sq;
        let c1_k = c1 * warped;
        let norm = 1.0 + c1_k + c0_k_sq;
        let b0 = c0_k_sq / norm;
        let coeff = BiquadCoefficients {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (c0_k_sq - 1.0) / norm,
            a2: (1.0 - c1_k + c0_k_sq) / norm,
            is_first_order: false,
        };
        let radius = coeff.max_pole_radius();
        if radius > max_radius {
            max_radius = radius;
        }
        stages[stage_count] = coeff;
        stage_count += 1;
    }

    if !n.is_multiple_of(2) {
        let alpha = sinh_mu;
        let alpha_k = alpha * warped;
        let norm = 1.0 + alpha_k;
        let b0 = alpha_k / norm;
        let coeff = BiquadCoefficients {
            b0,
            b1: b0,
            b2: 0.0,
            a1: (alpha_k - 1.0) / norm,
            a2: 0.0,
            is_first_order: true,
        };
        let radius = coeff.max_pole_radius();
        if radius > max_radius {
            max_radius = radius;
        }
        stages[stage_count] = coeff;
        stage_count += 1;
    }

    let dc_gain_linear = match config.gain_mode {
        ChebyshevType1GainMode::NaturalPassbandPeak if n.is_multiple_of(2) => {
            1.0 / sqrt_f64(1.0 + epsilon * epsilon)
        }
        _ => 1.0,
    };

    (stages, stage_count, epsilon, dc_gain_linear, max_radius)
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < 1.0e-300 {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-12 {
        MIN_DB_FLOOR
    } else {
        20.0 * log10_f64(linear)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_f64 = floor_f64(x / LN_2 + 0.5);
    let k = k_f64 as i32;
    let r = x - k_f64 * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for idx in 1..=16 {
        term *= r / (idx as f64);
        sum += term;
    }
    ldexp_f64(sum, k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_bits;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    for idx in 1..=14 {
        term *= t2;
        sum += term / ((2 * idx + 1) as f64);
    }
    2.0 * sum + (e as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64 as f64;
    if x < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let mut e = exp;
    let mut val = x;
    while e > 1000 {
        val *= f64::from_bits(0x7e70_0000_0000_0000);
        e -= 1000;
    }
    while e < -1000 {
        val *= f64::from_bits(0x0170_0000_0000_0000);
        e += 1000;
    }
    let biased = (e + 1023) as u64;
    let scale = f64::from_bits(biased << 52);
    val * scale
}

fn reduce_angle(x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let k = floor_f64(x / two_pi + 0.5);
    x - k * two_pi
}

fn sin_f64(x: f64) -> f64 {
    let mut a = reduce_angle(x);
    let half_pi = 0.5 * PI;
    if a > half_pi {
        a = PI - a;
    } else if a < -half_pi {
        a = -PI - a;
    }
    let a2 = a * a;
    let mut term = a;
    let mut sum = a;
    for idx in 1..=9 {
        let denom = ((2 * idx) * (2 * idx + 1)) as f64;
        term *= -a2 / denom;
        sum += term;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    let mut a = reduce_angle(x);
    let half_pi = 0.5 * PI;
    let mut sign = 1.0;
    if a > half_pi {
        a = PI - a;
        sign = -1.0;
    } else if a < -half_pi {
        a = -PI - a;
        sign = -1.0;
    }
    let a2 = a * a;
    let mut term = 1.0;
    let mut sum = 1.0;
    for idx in 1..=9 {
        let denom = ((2 * idx - 1) * (2 * idx)) as f64;
        term *= -a2 / denom;
        sum += term;
    }
    sign * sum
}

fn tan_f64(x: f64) -> f64 {
    sin_f64(x) / cos_f64(x)
}

fn atan_unit(z: f64) -> f64 {
    let z2 = z * z;
    let mut term = z;
    let mut sum = z;
    for idx in 1..=18 {
        term *= -z2;
        sum += term / ((2 * idx + 1) as f64);
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if x < 0.0 {
        return -atan_f64(-x);
    }
    let half_pi = 0.5 * PI;
    if x > 1.0 {
        return half_pi - atan_f64(1.0 / x);
    }
    let threshold = 0.414_213_562_373_095_05;
    if x > threshold {
        let reduced = (x - 1.0) / (x + 1.0);
        0.25 * PI + atan_unit(reduced)
    } else {
        atan_unit(x)
    }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    let half_pi = 0.5 * PI;
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if x == 0.0 && y > 0.0 {
        half_pi
    } else if x == 0.0 && y < 0.0 {
        -half_pi
    } else {
        0.0
    }
}

fn sinh_f64(x: f64) -> f64 {
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    0.5 * (e_pos - e_neg)
}

fn cosh_f64(x: f64) -> f64 {
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    0.5 * (e_pos + e_neg)
}

fn asinh_f64(x: f64) -> f64 {
    if x < 0.0 {
        return -asinh_f64(-x);
    }
    ln_f64(x + sqrt_f64(x * x + 1.0))
}

#[cfg(test)]
mod tests;
