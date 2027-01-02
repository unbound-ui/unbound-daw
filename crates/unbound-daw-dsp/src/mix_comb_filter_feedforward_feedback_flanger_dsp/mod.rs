#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 8;
const MAX_DELAY_SAMPLES: usize = 4096;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < 1.0e-30 {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || (if x < 0.0 { -x } else { x }) < 1.0e-24 {
        0.0
    } else {
        x
    }
}

#[inline]
fn soft_saturate(x: f64) -> f64 {
    let clamped = clamp_f64(x, -4.0, 4.0);
    let sq = clamped * clamped;
    clamped * (27.0 + sq) / (27.0 + 9.0 * sq)
}

fn wrap_phase_rad(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = floor_f64((x + PI) / TAU);
    x - k * TAU
}

fn wrap_phase_unit(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    x - floor_f64(x)
}

fn sin_cos_reduced(x: f64) -> (f64, f64) {
    let mut r = wrap_phase_rad(x);
    let mut sin_sign = 1.0;
    let mut cos_sign = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        cos_sign = -1.0;
    }
    if r < 0.0 {
        r = -r;
        sin_sign = -1.0;
    }
    let swap = r > FRAC_PI_4;
    if swap {
        r = FRAC_PI_2 - r;
    }
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1.0;
    while n <= 9.0 {
        let k = 2.0 * n;
        c_term *= -r2 / ((k - 1.0) * k);
        c_sum += c_term;
        s_term *= -r2 / (k * (k + 1.0));
        s_sum += s_term;
        n += 1.0;
    }
    if swap {
        (c_sum * sin_sign, s_sum * cos_sign)
    } else {
        (s_sum * sin_sign, c_sum * cos_sign)
    }
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_reduced(x).0
}

fn cos_f64(x: f64) -> f64 {
    sin_cos_reduced(x).1
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = floor_f64(clamped / LN_2 + 0.5);
    let r = clamped - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 20.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let mut exp_i = k as i32;
    let mut scale = 1.0;
    if exp_i > 0 {
        while exp_i > 0 {
            let step = if exp_i > 30 { 30 } else { exp_i };
            scale *= (1u32 << step) as f64;
            exp_i -= step;
        }
    } else if exp_i < 0 {
        let mut rem = -exp_i;
        while rem > 0 {
            let step = if rem > 30 { 30 } else { rem };
            scale /= (1u32 << step) as f64;
            rem -= step;
        }
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= t2;
        sum += term / (2.0 * n + 1.0);
        n += 1.0;
    }
    2.0 * sum + (exp_raw as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -180.0;
    }
    ln_f64(x) / LN_10
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = abs_f64(x);
    let inv = ax > 1.0;
    let v = if inv { 1.0 / ax } else { ax };
    let v_reduced = v > 0.414_213_562_373_095_05;
    let u = if v_reduced { (v - 1.0) / (v + 1.0) } else { v };
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 1.0;
    while n <= 14.0 {
        term *= -u2;
        sum += term / (2.0 * n + 1.0);
        n += 1.0;
    }
    let base = if v_reduced { sum + FRAC_PI_4 } else { sum };
    let res = if inv { FRAC_PI_2 - base } else { base };
    res * sign
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10 / 20.0)
}

fn linear_to_db(lin: f64) -> f64 {
    let clamped = max_f64(abs_f64(lin), 1.0e-9);
    20.0 * log10_f64(clamped)
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut h = hash;
    let mut i = 0;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    h
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(hash, canonical.to_bits())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    DelayOutOfBounds,
    InvalidLfoRateHz,
    InvalidStereoPhaseDeg,
    InvalidFeedforwardGain,
    InvalidFeedbackGain,
    InvalidDampingCutoffHz,
    InvalidHighpassCutoffHz,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidChannels,
    InvalidFrequencyHz,
    BufferLengthMismatch,
    ZeroBlockSize,
}

impl FlangerError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间。",
            Self::InvalidBaseDelayMs => "基础延迟时间无效，必须在 0.05 ms 到 25.0 ms 之间。",
            Self::InvalidDepthMs => "调制深度无效，必须在 0.0 ms 到 20.0 ms 之间。",
            Self::DelayOutOfBounds => "基础延迟与调制深度总和超出固定延迟线容量上限。",
            Self::InvalidLfoRateHz => "低频振荡器频率无效，必须在 0.01 Hz 到 20.0 Hz 之间。",
            Self::InvalidStereoPhaseDeg => "立体声相位差无效，必须在 0.0 度到 180.0 度之间。",
            Self::InvalidFeedforwardGain => "前馈增益无效，必须在 -1.0 到 1.0 之间。",
            Self::InvalidFeedbackGain => "反馈增益无效，必须在 -0.98 到 0.98 之间。",
            Self::InvalidDampingCutoffHz => {
                "反馈阻尼低通截止频率无效，必须在 100 Hz 到奈奎斯特频率以下。"
            }
            Self::InvalidHighpassCutoffHz => {
                "反馈高通直流阻塞频率无效，必须为 0 或在 10 Hz 到 2000 Hz 之间。"
            }
            Self::InvalidMix => "干湿混合比例无效，必须在 0.0 到 1.0 之间。",
            Self::InvalidOutputGainDb => "输出增益无效，必须在 -24.0 dB 到 12.0 dB 之间。",
            Self::InvalidChannels => "声道数量无效，必须在 1 到 8 之间。",
            Self::InvalidFrequencyHz => "查询频率无效，必须为正数且小于奈奎斯特频率。",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致。",
            Self::ZeroBlockSize => "音频处理块长度不能为零。",
        }
    }
}

impl fmt::Display for FlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerTopology {
    Feedforward,
    Feedback,
    Hybrid,
    ThroughZero,
    Allpass,
}

impl FlangerTopology {
    fn code(self) -> u64 {
        match self {
            Self::Feedforward => 1,
            Self::Feedback => 2,
            Self::Hybrid => 3,
            Self::ThroughZero => 4,
            Self::Allpass => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    RaisedCosine,
    SineCubed,
}

impl LfoWaveform {
    fn code(self) -> u64 {
        match self {
            Self::Sine => 1,
            Self::Triangle => 2,
            Self::RaisedCosine => 3,
            Self::SineCubed => 4,
        }
    }

    pub fn evaluate_bipolar(self, phase_unit: f64) -> f64 {
        let p = wrap_phase_unit(phase_unit);
        match self {
            Self::Sine => sin_f64(p * TAU),
            Self::Triangle => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            Self::RaisedCosine => -cos_f64(p * TAU),
            Self::SineCubed => {
                let s = sin_f64(p * TAU);
                s * s * s
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
    Lagrange4,
    ThiranAllpass,
}

impl InterpolationMode {
    fn code(self) -> u64 {
        match self {
            Self::Linear => 1,
            Self::CubicHermite => 2,
            Self::Lagrange4 => 3,
            Self::ThiranAllpass => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityMode {
    Positive,
    Negative,
}

impl PolarityMode {
    pub fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }

    fn code(self) -> u64 {
        match self {
            Self::Positive => 1,
            Self::Negative => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerConfig {
    pub sample_rate_hz: f64,
    pub topology: FlangerTopology,
    pub polarity: PolarityMode,
    pub lfo_waveform: LfoWaveform,
    pub interpolation: InterpolationMode,
    pub base_delay_ms: f64,
    pub depth_ms: f64,
    pub lfo_rate_hz: f64,
    pub stereo_phase_deg: f64,
    pub feedforward_gain: f64,
    pub feedback_gain: f64,
    pub damping_cutoff_hz: f64,
    pub highpass_cutoff_hz: f64,
    pub wet_dry_mix: f64,
    pub output_gain_db: f64,
    pub channels: usize,
    pub soft_clip_feedback: bool,
}

impl FlangerConfig {
    pub fn preset_classic_jet(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FlangerTopology::Hybrid,
            polarity: PolarityMode::Positive,
            lfo_waveform: LfoWaveform::Triangle,
            interpolation: InterpolationMode::CubicHermite,
            base_delay_ms: 1.8,
            depth_ms: 1.4,
            lfo_rate_hz: 0.25,
            stereo_phase_deg: 90.0,
            feedforward_gain: 0.72,
            feedback_gain: 0.78,
            damping_cutoff_hz: min_f64(9000.0, sample_rate_hz * 0.4),
            highpass_cutoff_hz: 60.0,
            wet_dry_mix: 0.5,
            output_gain_db: -2.0,
            channels: 2,
            soft_clip_feedback: true,
        }
    }

    pub fn preset_subtle_tape(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FlangerTopology::Feedforward,
            polarity: PolarityMode::Negative,
            lfo_waveform: LfoWaveform::Sine,
            interpolation: InterpolationMode::Lagrange4,
            base_delay_ms: 2.5,
            depth_ms: 1.2,
            lfo_rate_hz: 0.18,
            stereo_phase_deg: 120.0,
            feedforward_gain: 0.65,
            feedback_gain: 0.0,
            damping_cutoff_hz: min_f64(12000.0, sample_rate_hz * 0.42),
            highpass_cutoff_hz: 40.0,
            wet_dry_mix: 0.45,
            output_gain_db: 0.0,
            channels: 2,
            soft_clip_feedback: false,
        }
    }

    pub fn preset_through_zero(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FlangerTopology::ThroughZero,
            polarity: PolarityMode::Negative,
            lfo_waveform: LfoWaveform::RaisedCosine,
            interpolation: InterpolationMode::CubicHermite,
            base_delay_ms: 3.0,
            depth_ms: 2.5,
            lfo_rate_hz: 0.22,
            stereo_phase_deg: 90.0,
            feedforward_gain: 0.95,
            feedback_gain: 0.35,
            damping_cutoff_hz: min_f64(10000.0, sample_rate_hz * 0.42),
            highpass_cutoff_hz: 80.0,
            wet_dry_mix: 0.5,
            output_gain_db: -1.5,
            channels: 2,
            soft_clip_feedback: true,
        }
    }

    pub fn preset_metallic_resonator(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FlangerTopology::Feedback,
            polarity: PolarityMode::Positive,
            lfo_waveform: LfoWaveform::SineCubed,
            interpolation: InterpolationMode::ThiranAllpass,
            base_delay_ms: 4.5,
            depth_ms: 0.4,
            lfo_rate_hz: 0.08,
            stereo_phase_deg: 45.0,
            feedforward_gain: 0.0,
            feedback_gain: 0.92,
            damping_cutoff_hz: min_f64(6500.0, sample_rate_hz * 0.35),
            highpass_cutoff_hz: 120.0,
            wet_dry_mix: 0.7,
            output_gain_db: -4.0,
            channels: 2,
            soft_clip_feedback: true,
        }
    }

    pub fn preset_allpass_phaser_comb(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: FlangerTopology::Allpass,
            polarity: PolarityMode::Positive,
            lfo_waveform: LfoWaveform::Sine,
            interpolation: InterpolationMode::CubicHermite,
            base_delay_ms: 1.5,
            depth_ms: 1.0,
            lfo_rate_hz: 0.35,
            stereo_phase_deg: 180.0,
            feedforward_gain: -0.7,
            feedback_gain: 0.7,
            damping_cutoff_hz: min_f64(14000.0, sample_rate_hz * 0.45),
            highpass_cutoff_hz: 30.0,
            wet_dry_mix: 0.5,
            output_gain_db: 0.0,
            channels: 2,
            soft_clip_feedback: true,
        }
    }

    pub fn effective_max_delay_ms(&self) -> f64 {
        let base_plus_depth = self.base_delay_ms + self.depth_ms;
        if self.topology == FlangerTopology::ThroughZero {
            base_plus_depth + self.base_delay_ms
        } else {
            base_plus_depth
        }
    }

    pub fn checksum_u64(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        h = fnv1a_update_f64(h, self.sample_rate_hz);
        h = fnv1a_update_u64(h, self.topology.code());
        h = fnv1a_update_u64(h, self.polarity.code());
        h = fnv1a_update_u64(h, self.lfo_waveform.code());
        h = fnv1a_update_u64(h, self.interpolation.code());
        h = fnv1a_update_f64(h, self.base_delay_ms);
        h = fnv1a_update_f64(h, self.depth_ms);
        h = fnv1a_update_f64(h, self.lfo_rate_hz);
        h = fnv1a_update_f64(h, self.stereo_phase_deg);
        h = fnv1a_update_f64(h, self.feedforward_gain);
        h = fnv1a_update_f64(h, self.feedback_gain);
        h = fnv1a_update_f64(h, self.damping_cutoff_hz);
        h = fnv1a_update_f64(h, self.highpass_cutoff_hz);
        h = fnv1a_update_f64(h, self.wet_dry_mix);
        h = fnv1a_update_f64(h, self.output_gain_db);
        h = fnv1a_update_u64(h, self.channels as u64);
        h = fnv1a_update_u64(h, if self.soft_clip_feedback { 1 } else { 0 });
        h
    }

    pub fn validate(&self) -> Result<(), FlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(FlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite() || self.base_delay_ms < 0.05 || self.base_delay_ms > 25.0
        {
            return Err(FlangerError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > 20.0 {
            return Err(FlangerError::InvalidDepthMs);
        }
        let max_samples_needed = self.effective_max_delay_ms() * self.sample_rate_hz / 1000.0;
        if max_samples_needed > (MAX_DELAY_SAMPLES - 6) as f64 {
            return Err(FlangerError::DelayOutOfBounds);
        }
        if !self.lfo_rate_hz.is_finite() || self.lfo_rate_hz < 0.01 || self.lfo_rate_hz > 20.0 {
            return Err(FlangerError::InvalidLfoRateHz);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 180.0
        {
            return Err(FlangerError::InvalidStereoPhaseDeg);
        }
        if !self.feedforward_gain.is_finite() || abs_f64(self.feedforward_gain) > 1.0 {
            return Err(FlangerError::InvalidFeedforwardGain);
        }
        if !self.feedback_gain.is_finite() || abs_f64(self.feedback_gain) > 0.98 {
            return Err(FlangerError::InvalidFeedbackGain);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < 100.0
            || self.damping_cutoff_hz > nyquist
        {
            return Err(FlangerError::InvalidDampingCutoffHz);
        }
        if !self.highpass_cutoff_hz.is_finite()
            || (self.highpass_cutoff_hz != 0.0
                && (self.highpass_cutoff_hz < 10.0 || self.highpass_cutoff_hz > 2000.0))
        {
            return Err(FlangerError::InvalidHighpassCutoffHz);
        }
        if !self.wet_dry_mix.is_finite() || self.wet_dry_mix < 0.0 || self.wet_dry_mix > 1.0 {
            return Err(FlangerError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 12.0
        {
            return Err(FlangerError::InvalidOutputGainDb);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(FlangerError::InvalidChannels);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub frequency_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombAuditReport {
    pub min_delay_samples: f64,
    pub max_delay_samples: f64,
    pub fundamental_notch_hz_at_base: f64,
    pub peak_gain_linear: f64,
    pub notch_depth_db: f64,
    pub stability_margin: f64,
    pub is_bibo_stable: bool,
    pub config_checksum: u64,
}

pub fn evaluate_comb_response(
    config: &FlangerConfig,
    delay_samples: f64,
    frequency_hz: f64,
) -> Result<FrequencyResponsePoint, FlangerError> {
    config.validate()?;
    if !frequency_hz.is_finite()
        || frequency_hz <= 0.0
        || frequency_hz >= config.sample_rate_hz * 0.5
    {
        return Err(FlangerError::InvalidFrequencyHz);
    }
    let d = max_f64(1.0, delay_samples);
    let omega = TAU * frequency_hz / config.sample_rate_hz;
    let cos_wd = cos_f64(omega * d);
    let sin_wd = sin_f64(omega * d);
    let p = config.polarity.sign();
    let g_ff = config.feedforward_gain * p;
    let g_fb = config.feedback_gain * p;
    let (num_r, num_i, den_r, den_i) = match config.topology {
        FlangerTopology::Feedforward => (1.0 + g_ff * cos_wd, -g_ff * sin_wd, 1.0, 0.0),
        FlangerTopology::Feedback => (1.0, 0.0, 1.0 - g_fb * cos_wd, g_fb * sin_wd),
        FlangerTopology::Hybrid => (
            1.0 + g_ff * cos_wd,
            -g_ff * sin_wd,
            1.0 - g_fb * cos_wd,
            g_fb * sin_wd,
        ),
        FlangerTopology::ThroughZero => {
            let d_ref = max_f64(1.0, config.base_delay_ms * config.sample_rate_hz / 1000.0);
            let cos_wr = cos_f64(omega * d_ref);
            let sin_wr = sin_f64(omega * d_ref);
            (
                cos_wr + g_ff * cos_wd,
                -sin_wr - g_ff * sin_wd,
                1.0 - g_fb * cos_wd,
                g_fb * sin_wd,
            )
        }
        FlangerTopology::Allpass => (g_fb + cos_wd, -sin_wd, 1.0 + g_fb * cos_wd, -g_fb * sin_wd),
    };
    let den_mag2 = max_f64(den_r * den_r + den_i * den_i, 1.0e-18);
    let h_r = (num_r * den_r + num_i * den_i) / den_mag2;
    let h_i = (num_i * den_r - num_r * den_i) / den_mag2;
    let magnitude_linear = sqrt_f64(h_r * h_r + h_i * h_i);
    let magnitude_db = linear_to_db(magnitude_linear);
    let phase_rad = atan2_f64(h_i, h_r);
    Ok(FrequencyResponsePoint {
        frequency_hz,
        magnitude_linear,
        magnitude_db,
        phase_rad,
    })
}

pub fn comb_notch_frequencies(
    sample_rate_hz: f64,
    delay_samples: f64,
    polarity: PolarityMode,
    out: &mut [f64],
) -> usize {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || !delay_samples.is_finite()
        || delay_samples < 1.0
        || out.is_empty()
    {
        return 0;
    }
    let nyquist = sample_rate_hz * 0.5;
    let base_step = sample_rate_hz / delay_samples;
    let mut written = 0usize;
    let mut k = 0usize;
    while written < out.len() {
        let freq = match polarity {
            PolarityMode::Positive => (k as f64 + 0.5) * base_step,
            PolarityMode::Negative => (k as f64 + 1.0) * base_step,
        };
        if freq >= nyquist {
            break;
        }
        out[written] = freq;
        written += 1;
        k += 1;
    }
    written
}

pub fn audit_flanger_config(config: &FlangerConfig) -> Result<CombAuditReport, FlangerError> {
    config.validate()?;
    let base_samples = config.base_delay_ms * config.sample_rate_hz / 1000.0;
    let depth_samples = config.depth_ms * config.sample_rate_hz / 1000.0;
    let min_delay_samples = max_f64(1.0, base_samples - depth_samples);
    let max_delay_samples = base_samples + depth_samples;
    let fundamental_notch_hz_at_base = match config.polarity {
        PolarityMode::Positive => config.sample_rate_hz / (2.0 * max_f64(1.0, base_samples)),
        PolarityMode::Negative => config.sample_rate_hz / max_f64(1.0, base_samples),
    };
    let grid_points = 128usize;
    let nyquist = config.sample_rate_hz * 0.495;
    let min_freq = 20.0;
    let mut max_mag = 0.0f64;
    let mut min_mag = 1.0e9_f64;
    let mut i = 0usize;
    while i < grid_points {
        let t = (i as f64) / ((grid_points - 1) as f64);
        let freq = min_freq + t * (nyquist - min_freq);
        if let Ok(pt) = evaluate_comb_response(config, base_samples, freq) {
            if pt.magnitude_linear > max_mag {
                max_mag = pt.magnitude_linear;
            }
            if pt.magnitude_linear < min_mag {
                min_mag = pt.magnitude_linear;
            }
        }
        i += 1;
    }
    let notch_depth_db = max_f64(0.0, linear_to_db(max_mag) - linear_to_db(min_mag));
    let fb_abs = abs_f64(config.feedback_gain);
    Ok(CombAuditReport {
        min_delay_samples,
        max_delay_samples,
        fundamental_notch_hz_at_base,
        peak_gain_linear: max_mag,
        notch_depth_db,
        stability_margin: max_f64(0.0, 1.0 - fb_abs),
        is_bibo_stable: fb_abs < 1.0,
        config_checksum: config.checksum_u64(),
    })
}

struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    allpass_state: f64,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            allpass_state: 0.0,
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
        self.allpass_state = 0.0;
    }

    #[inline]
    fn push(&mut self, sample: f64) {
        self.buffer[self.write_pos] = sanitize_f32(sample as f32);
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_at(&self, offset: usize) -> f64 {
        let idx = (self.write_pos + MAX_DELAY_SAMPLES - (offset & DELAY_MASK)) & DELAY_MASK;
        self.buffer[idx] as f64
    }

    fn read_fractional(&mut self, delay_samples: f64, mode: InterpolationMode) -> f64 {
        let clamped = clamp_f64(delay_samples, 1.0, (MAX_DELAY_SAMPLES - 4) as f64);
        let int_part = floor_f64(clamped);
        let frac = clamped - int_part;
        let base = int_part as usize;
        match mode {
            InterpolationMode::Linear => {
                let y0 = self.read_at(base);
                let y1 = self.read_at(base + 1);
                y0 + frac * (y1 - y0)
            }
            InterpolationMode::CubicHermite => {
                let ym1 = self.read_at(base.saturating_sub(1));
                let y0 = self.read_at(base);
                let y1 = self.read_at(base + 1);
                let y2 = self.read_at(base + 2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
            InterpolationMode::Lagrange4 => {
                let xm1 = self.read_at(base.saturating_sub(1));
                let x0 = self.read_at(base);
                let x1 = self.read_at(base + 1);
                let x2 = self.read_at(base + 2);
                let f = frac;
                let fm1 = f - 1.0;
                let fm2 = f - 2.0;
                let fp1 = f + 1.0;
                let c_m1 = -f * fm1 * fm2 * (1.0 / 6.0);
                let c_0 = fp1 * fm1 * fm2 * 0.5;
                let c_1 = -fp1 * f * fm2 * 0.5;
                let c_2 = fp1 * f * fm1 * (1.0 / 6.0);
                c_m1 * xm1 + c_0 * x0 + c_1 * x1 + c_2 * x2
            }
            InterpolationMode::ThiranAllpass => {
                let x0 = self.read_at(base);
                let x1 = self.read_at(base + 1);
                let eta = clamp_f64((1.0 - frac) / (1.0 + frac), -0.95, 0.95);
                let y = sanitize_f64(eta * x0 + x1 - eta * self.allpass_state);
                self.allpass_state = y;
                y
            }
        }
    }
}

struct ChannelState {
    delay: DelayLine,
    dry_ref_delay: DelayLine,
    lfo_phase: f64,
    last_delay_samples: f64,
    lp_state: f64,
    hp_prev_in: f64,
    hp_state: f64,
}

impl ChannelState {
    fn new(initial_phase: f64, initial_delay: f64) -> Self {
        Self {
            delay: DelayLine::new(),
            dry_ref_delay: DelayLine::new(),
            lfo_phase: wrap_phase_unit(initial_phase),
            last_delay_samples: initial_delay,
            lp_state: 0.0,
            hp_prev_in: 0.0,
            hp_state: 0.0,
        }
    }

    fn reset(&mut self, initial_phase: f64, initial_delay: f64) {
        self.delay.reset();
        self.dry_ref_delay.reset();
        self.lfo_phase = wrap_phase_unit(initial_phase);
        self.last_delay_samples = initial_delay;
        self.lp_state = 0.0;
        self.hp_prev_in = 0.0;
        self.hp_state = 0.0;
    }
}

pub struct CombFlangerProcessor {
    config: FlangerConfig,
    channels: [ChannelState; MAX_CHANNELS],
    lp_coeff: f64,
    hp_coeff: f64,
    output_gain_lin: f64,
    lfo_inc: f64,
}

impl CombFlangerProcessor {
    pub fn new(config: FlangerConfig) -> Result<Self, FlangerError> {
        config.validate()?;
        let base_delay = config.base_delay_ms * config.sample_rate_hz / 1000.0;
        let phase_step = config.stereo_phase_deg / 360.0;
        let channels = [
            ChannelState::new(0.0, base_delay),
            ChannelState::new(phase_step, base_delay),
            ChannelState::new(phase_step * 2.0, base_delay),
            ChannelState::new(phase_step * 3.0, base_delay),
            ChannelState::new(phase_step * 4.0, base_delay),
            ChannelState::new(phase_step * 5.0, base_delay),
            ChannelState::new(phase_step * 6.0, base_delay),
            ChannelState::new(phase_step * 7.0, base_delay),
        ];
        let mut proc = Self {
            config,
            channels,
            lp_coeff: 0.0,
            hp_coeff: 0.0,
            output_gain_lin: 1.0,
            lfo_inc: 0.0,
        };
        proc.recompute_coefficients();
        Ok(proc)
    }

    pub fn config(&self) -> FlangerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: FlangerConfig) -> Result<(), FlangerError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        let base_delay = self.config.base_delay_ms * self.config.sample_rate_hz / 1000.0;
        let phase_step = self.config.stereo_phase_deg / 360.0;
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.channels[ch].reset(phase_step * (ch as f64), base_delay);
            ch += 1;
        }
    }

    pub fn current_lfo_phase(&self, channel: usize) -> f64 {
        if channel < MAX_CHANNELS {
            self.channels[channel].lfo_phase
        } else {
            0.0
        }
    }

    pub fn current_delay_samples(&self, channel: usize) -> f64 {
        if channel < MAX_CHANNELS {
            self.channels[channel].last_delay_samples
        } else {
            0.0
        }
    }

    pub fn flush_tail_energy(&self) -> f64 {
        let mut peak = 0.0f64;
        let mut ch = 0;
        while ch < self.config.channels {
            let s = &self.channels[ch];
            peak = max_f64(peak, abs_f64(s.lp_state));
            peak = max_f64(peak, abs_f64(s.hp_state));
            peak = max_f64(peak, abs_f64(s.delay.allpass_state));
            ch += 1;
        }
        peak
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        let lp_w = TAU * self.config.damping_cutoff_hz / sr;
        self.lp_coeff = exp_f64(-lp_w);
        if self.config.highpass_cutoff_hz > 0.0 {
            let hp_w = TAU * self.config.highpass_cutoff_hz / sr;
            self.hp_coeff = exp_f64(-hp_w);
        } else {
            self.hp_coeff = 0.0;
        }
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
        self.lfo_inc = self.config.lfo_rate_hz / sr;
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> f64 {
        if channel >= MAX_CHANNELS {
            return 0.0;
        }
        let x = sanitize_f64(input);
        let sr = self.config.sample_rate_hz;
        let base_ms = self.config.base_delay_ms;
        let depth_ms = self.config.depth_ms;
        let polarity = self.config.polarity.sign();
        let g_ff = self.config.feedforward_gain * polarity;
        let g_fb = self.config.feedback_gain * polarity;
        let mix = self.config.wet_dry_mix;
        let interp = self.config.interpolation;
        let topology = self.config.topology;
        let soft_clip = self.config.soft_clip_feedback;
        let lp_c = self.lp_coeff;
        let hp_c = self.hp_coeff;
        let out_gain = self.output_gain_lin;
        let lfo_wave = self.config.lfo_waveform;
        let lfo_inc = self.lfo_inc;

        let st = &mut self.channels[channel];
        let lfo_val = lfo_wave.evaluate_bipolar(st.lfo_phase);
        st.lfo_phase = wrap_phase_unit(st.lfo_phase + lfo_inc);

        let mod_delay_ms = max_f64(0.05, base_ms + depth_ms * lfo_val);
        let delay_samples = clamp_f64(
            mod_delay_ms * sr / 1000.0,
            1.0,
            (MAX_DELAY_SAMPLES - 6) as f64,
        );
        st.last_delay_samples = delay_samples;

        let delayed = st.delay.read_fractional(delay_samples, interp);
        let lp_out = sanitize_f64((1.0 - lp_c) * delayed + lp_c * st.lp_state);
        st.lp_state = lp_out;

        let conditioned = if hp_c > 0.0 {
            let y_hp = sanitize_f64(hp_c * (st.hp_state + lp_out - st.hp_prev_in));
            st.hp_prev_in = lp_out;
            st.hp_state = y_hp;
            y_hp
        } else {
            lp_out
        };

        let fb_raw = if soft_clip {
            soft_saturate(conditioned)
        } else {
            conditioned
        };

        let (dry_sig, wet_sig) = match topology {
            FlangerTopology::Feedforward => {
                st.delay.push(x);
                (x, x + g_ff * delayed)
            }
            FlangerTopology::Feedback => {
                let v = sanitize_f64(x + g_fb * fb_raw);
                st.delay.push(v);
                (x, v)
            }
            FlangerTopology::Hybrid => {
                let v = sanitize_f64(x + g_fb * fb_raw);
                st.delay.push(v);
                (x, v + g_ff * delayed)
            }
            FlangerTopology::ThroughZero => {
                let ref_delay =
                    clamp_f64(base_ms * sr / 1000.0, 1.0, (MAX_DELAY_SAMPLES - 6) as f64);
                let ref_sample = st.dry_ref_delay.read_fractional(ref_delay, interp);
                st.dry_ref_delay.push(x);
                let v = sanitize_f64(x + g_fb * fb_raw);
                st.delay.push(v);
                (ref_sample, ref_sample + g_ff * delayed)
            }
            FlangerTopology::Allpass => {
                let v = sanitize_f64(x - g_fb * fb_raw);
                st.delay.push(v);
                (x, g_fb * v + delayed)
            }
        };

        let blended = dry_sig * (1.0 - mix) + wet_sig * mix;
        sanitize_f64(blended * out_gain)
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let out_l = self.process_sample(0, left);
        let out_r = self.process_sample(1, right);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), FlangerError> {
        if input.is_empty() {
            return Err(FlangerError::ZeroBlockSize);
        }
        if input.len() != output.len() {
            return Err(FlangerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(0, input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), FlangerError> {
        if in_l.is_empty() {
            return Err(FlangerError::ZeroBlockSize);
        }
        let n = in_l.len();
        if in_r.len() != n || out_l.len() != n || out_r.len() != n {
            return Err(FlangerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let (l, r) = self.process_stereo_frame(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        channel: usize,
        buffer: &mut [f32],
    ) -> Result<(), FlangerError> {
        if channel >= self.config.channels {
            return Err(FlangerError::InvalidChannels);
        }
        if buffer.is_empty() {
            return Err(FlangerError::ZeroBlockSize);
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = sanitize_f32(self.process_sample(channel, buffer[i] as f64) as f32);
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
