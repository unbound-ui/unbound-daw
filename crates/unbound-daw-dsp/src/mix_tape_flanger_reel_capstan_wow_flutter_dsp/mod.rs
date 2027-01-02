#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const INV_LN10_F64: f64 = core::f64::consts::LOG10_E;
const LN10_F64: f64 = core::f64::consts::LN_10;

const DELAY_BUFFER_LEN: usize = 4096;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const BASE_ALIGN_SAMPLES: f64 = 256.0;
const MAX_SAFE_LAG_MS: f32 = 25.0;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 384000.0;
const MIN_FEEDBACK: f32 = -0.98;
const MAX_FEEDBACK: f32 = 0.98;
const MIN_OUTPUT_GAIN_DB: f32 = -60.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const HISTORY_LEN: usize = 32;
const DENORMAL_GUARD: f32 = 1.0e-24;
const DENORMAL_GUARD_F64: f64 = 1.0e-30;
const SPEED_OF_LIGHT_PAD: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFlangerError {
    InvalidSampleRate,
    InvalidManualLagMs,
    InvalidMaxLagMs,
    InvalidFeedback,
    InvalidMix,
    InvalidWowDepth,
    InvalidFlutterDepth,
    InvalidWowRate,
    InvalidFlutterRate,
    InvalidDriftAmount,
    InvalidStereoOffset,
    InvalidSaturationDrive,
    InvalidBiasAmount,
    InvalidHeadBumpFreq,
    InvalidHeadBumpGain,
    InvalidZeroCrossingGain,
    InvalidDampingFreq,
    InvalidHighPassFreq,
    InvalidCapstanPressure,
    InvalidReelInertia,
    InvalidManualDrag,
    InvalidLfoDepth,
    InvalidLfoRate,
    InvalidOutputGain,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for TapeFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须在 8000 至 384000 Hz 之间"),
            Self::InvalidManualLagMs => write!(f, "手动时差必须在 -25.0 至 25.0 毫秒之间"),
            Self::InvalidMaxLagMs => write!(f, "最大扫描时差必须在 0.5 至 25.0 毫秒之间"),
            Self::InvalidFeedback => write!(f, "反馈系数必须在 -0.98 至 0.98 之间"),
            Self::InvalidMix => write!(f, "干湿混合比必须在 0.0 至 1.0 之间"),
            Self::InvalidWowDepth => write!(f, "导带轮慢抖深度必须在 0.0 至 1.0 之间"),
            Self::InvalidFlutterDepth => write!(f, "主导轮快抖深度必须在 0.0 至 1.0 之间"),
            Self::InvalidWowRate => write!(f, "慢抖频率必须在 0.05 至 3.0 Hz 之间"),
            Self::InvalidFlutterRate => write!(f, "快抖频率必须在 2.0 至 25.0 Hz 之间"),
            Self::InvalidDriftAmount => write!(f, "随机磁带漂移强度必须在 0.0 至 1.0 之间"),
            Self::InvalidStereoOffset => write!(f, "立体声相位偏移必须在 0.0 至 1.0 之间"),
            Self::InvalidSaturationDrive => write!(f, "磁带饱和激励必须在 0.0 至 24.0 dB 之间"),
            Self::InvalidBiasAmount => write!(f, "偶次谐波偏置量必须在 -1.0 至 1.0 之间"),
            Self::InvalidHeadBumpFreq => write!(f, "磁头隆起频率必须在 25.0 至 240.0 Hz 之间"),
            Self::InvalidHeadBumpGain => write!(f, "磁头隆起增益必须在 -6.0 至 12.0 dB 之间"),
            Self::InvalidZeroCrossingGain => write!(f, "过零点抵消微调增益必须在 0.5 至 1.5 之间"),
            Self::InvalidDampingFreq => {
                write!(f, "反馈高频阻尼频率必须在 500.0 至 22000.0 Hz 之间")
            }
            Self::InvalidHighPassFreq => write!(f, "反馈低切频率必须在 10.0 至 1200.0 Hz 之间"),
            Self::InvalidCapstanPressure => write!(f, "压带轮压阻压力系数必须在 0.0 至 1.0 之间"),
            Self::InvalidReelInertia => write!(f, "磁带盘转动惯量必须在 0.05 至 1.0 之间"),
            Self::InvalidManualDrag => write!(f, "手动按压带盘阻力必须在 0.0 至 1.0 之间"),
            Self::InvalidLfoDepth => write!(f, "低频振荡器扫频深度必须在 0.0 至 1.0 之间"),
            Self::InvalidLfoRate => write!(f, "低频振荡器速率必须在 0.01 至 8.0 Hz 之间"),
            Self::InvalidOutputGain => write!(f, "输出增益必须在 -60.0 至 24.0 dB 之间"),
            Self::BufferLengthMismatch => write!(f, "输入与输出音频缓冲区长度不一致"),
            Self::NonFiniteInput => write!(f, "音频输入包含非法非有限浮点值"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeedIps {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub fn ips_value(self) -> f32 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    pub fn head_bump_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 58.0,
            Self::Ips15 => 82.0,
            Self::Ips30 => 118.0,
        }
    }

    pub fn hf_rolloff_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 11800.0,
            Self::Ips15 => 16500.0,
            Self::Ips30 => 20500.0,
        }
    }

    pub fn flutter_scale(self) -> f32 {
        match self {
            Self::Ips7_5 => 1.35,
            Self::Ips15 => 1.0,
            Self::Ips30 => 0.72,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerPolarity {
    InPhase,
    InvertedZeroCancel,
    MidSideInverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerSweepMode {
    ManualThumb,
    LfoAuto,
    EnvelopeFollower,
    DualReelRandom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    Lagrange4,
    Hermite4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFormulation {
    CleanMaster,
    WarmFerric,
    ChromeOxide,
    VintageAcetate,
}

impl TapeFormulation {
    fn saturation_curve_scale(self) -> f64 {
        match self {
            Self::CleanMaster => 0.45,
            Self::WarmFerric => 1.05,
            Self::ChromeOxide => 0.85,
            Self::VintageAcetate => 1.4,
        }
    }

    fn hiss_mod_depth(self) -> f64 {
        match self {
            Self::CleanMaster => 0.08,
            Self::WarmFerric => 0.32,
            Self::ChromeOxide => 0.2,
            Self::VintageAcetate => 0.65,
        }
    }

    fn bump_q(self) -> f64 {
        match self {
            Self::CleanMaster => 0.85,
            Self::WarmFerric => 1.35,
            Self::ChromeOxide => 1.1,
            Self::VintageAcetate => 1.65,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFlangerPreset {
    AbbeyZeroCancel,
    ClassicJetSweep,
    ThickStereoDoubler,
    VintageReelDrift,
    MasteringSubtleWidth,
}

#[inline]
pub fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() {
        if abs_f32(x) < DENORMAL_GUARD { 0.0 } else { x }
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() {
        if abs_f64(x) < DENORMAL_GUARD_F64 {
            0.0
        } else {
            x
        }
    } else {
        0.0
    }
}

#[inline]
pub fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
pub fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let bits = (x.to_bits() >> 1) + 0x1ff8_0000_0000_0000;
    let guess = f64::from_bits(bits);
    if guess.is_finite() && guess > 0.0 {
        g = guess;
    }
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

#[inline]
pub fn sqrt_f32(x: f32) -> f32 {
    sqrt_f64(x as f64) as f32
}

#[inline]
pub fn wrap_pi_f64(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = floor_f64((x + PI_F64) / TAU_F64);
    x -= k * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    }
    if x < -PI_F64 {
        x += TAU_F64;
    }
    x
}

#[inline]
pub fn sin_f64(x: f64) -> f64 {
    let mut r = wrap_pi_f64(x);
    let mut sign = 1.0;
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    if r > PI_F64 * 0.5 {
        r = PI_F64 - r;
    }
    let r2 = r * r;
    let poly = 1.0
        + r2 * (-1.66666666666666657e-01
            + r2 * (8.33333333333333322e-03
                + r2 * (-1.98412698412698413e-04
                    + r2 * (2.75573192239858925e-06
                        + r2 * (-2.50521083854417202e-08
                            + r2 * (1.60590438368216133e-10 + r2 * -7.64716373181981641e-13))))));
    sign * r * poly
}

#[inline]
pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI_F64 * 0.5)
}

#[inline]
pub fn sincos_f64(x: f64) -> (f64, f64) {
    (sin_f64(x), cos_f64(x))
}

#[inline]
pub fn exp2_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -126.0, 126.0);
    let k = floor_f64(xc + 0.5);
    let f = (xc - k) * LN2_F64;
    let p = 1.0
        + f * (1.0
            + f * (0.5
                + f * (1.666_666_666_666_666_6e-1
                    + f * (4.166_666_666_666_666_4e-2
                        + f * (8.333_333_333_333_333e-3
                            + f * (1.388_888_888_888_889e-3 + f * 1.984_126_984_126_984e-4))))));
    let ki = k as i32;
    let exp_bits = ((ki + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    p * scale
}

#[inline]
pub fn exp_f64(x: f64) -> f64 {
    exp2_f64(x * INV_LN2_F64)
}

#[inline]
pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -87.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_raw as f64;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1.0;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = 2.0
        * t
        * (1.0
            + t2 * (0.333_333_333_333_333_3
                + t2 * (0.2
                    + t2 * (0.142_857_142_857_142_85
                        + t2 * (0.111_111_111_111_111_1 + t2 * 0.090_909_090_909_090_91)))));
    e * LN2_F64 + series
}

#[inline]
pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10_F64
}

#[inline]
pub fn pow10_f64(x: f64) -> f64 {
    exp2_f64(x * LN10_F64 * INV_LN2_F64)
}

#[inline]
pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 9.0 {
        return 1.0;
    }
    if x < -9.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
pub fn db_to_linear_f32(db: f32) -> f32 {
    pow10_f64(db as f64 * 0.05) as f32
}

#[inline]
pub fn linear_to_db_f32(lin: f32) -> f32 {
    let a = abs_f32(lin) as f64;
    if a <= 1.0e-7 {
        -140.0
    } else {
        (20.0 * log10_f64(a)) as f32
    }
}

#[inline]
pub fn lagrange4_interp_f32(ym1: f32, y0: f32, y1: f32, y2: f32, frac: f32) -> f32 {
    let t = frac as f64;
    let c0 = -(t * (t - 1.0) * (t - 2.0)) * (1.0 / 6.0);
    let c1 = ((t + 1.0) * (t - 1.0) * (t - 2.0)) * 0.5;
    let c2 = -((t + 1.0) * t * (t - 2.0)) * 0.5;
    let c3 = ((t + 1.0) * t * (t - 1.0)) * (1.0 / 6.0);
    (c0 * ym1 as f64 + c1 * y0 as f64 + c2 * y1 as f64 + c3 * y2 as f64) as f32
}

#[inline]
pub fn hermite4_interp_f32(ym1: f32, y0: f32, y1: f32, y2: f32, frac: f32) -> f32 {
    let t = frac as f64;
    let xm1 = ym1 as f64;
    let x0 = y0 as f64;
    let x1 = y1 as f64;
    let x2 = y2 as f64;
    let c0 = x0;
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    (((c3 * t + c2) * t + c1) * t + c0) as f32
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerParams {
    pub sample_rate: f32,
    pub speed: TapeSpeedIps,
    pub formulation: TapeFormulation,
    pub polarity: FlangerPolarity,
    pub sweep_mode: FlangerSweepMode,
    pub interpolation: InterpolationMode,
    pub manual_lag_ms: f32,
    pub max_lag_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_depth: f32,
    pub stereo_offset: f32,
    pub feedback: f32,
    pub cross_feedback: f32,
    pub mix: f32,
    pub zero_crossing_gain: f32,
    pub wow_depth: f32,
    pub wow_rate_hz: f32,
    pub flutter_depth: f32,
    pub flutter_rate_hz: f32,
    pub drift_amount: f32,
    pub capstan_pressure: f32,
    pub reel_inertia: f32,
    pub manual_drag: f32,
    pub saturation_drive_db: f32,
    pub bias_amount: f32,
    pub head_bump_freq_hz: f32,
    pub head_bump_gain_db: f32,
    pub damping_freq_hz: f32,
    pub high_pass_freq_hz: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
}

impl Default for TapeFlangerParams {
    fn default() -> Self {
        Self::from_preset(TapeFlangerPreset::AbbeyZeroCancel, 48000.0)
    }
}

impl TapeFlangerParams {
    pub fn from_preset(preset: TapeFlangerPreset, sample_rate: f32) -> Self {
        let sr = clamp_f32(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        match preset {
            TapeFlangerPreset::AbbeyZeroCancel => Self {
                sample_rate: sr,
                speed: TapeSpeedIps::Ips15,
                formulation: TapeFormulation::WarmFerric,
                polarity: FlangerPolarity::InvertedZeroCancel,
                sweep_mode: FlangerSweepMode::LfoAuto,
                interpolation: InterpolationMode::Lagrange4,
                manual_lag_ms: 0.0,
                max_lag_ms: 6.5,
                lfo_rate_hz: 0.18,
                lfo_depth: 0.65,
                stereo_offset: 0.25,
                feedback: 0.35,
                cross_feedback: 0.15,
                mix: 0.5,
                zero_crossing_gain: 1.0,
                wow_depth: 0.18,
                wow_rate_hz: 0.42,
                flutter_depth: 0.12,
                flutter_rate_hz: 7.4,
                drift_amount: 0.15,
                capstan_pressure: 0.55,
                reel_inertia: 0.48,
                manual_drag: 0.0,
                saturation_drive_db: 3.0,
                bias_amount: 0.08,
                head_bump_freq_hz: 82.0,
                head_bump_gain_db: 1.8,
                damping_freq_hz: 9500.0,
                high_pass_freq_hz: 65.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            TapeFlangerPreset::ClassicJetSweep => Self {
                sample_rate: sr,
                speed: TapeSpeedIps::Ips15,
                formulation: TapeFormulation::ChromeOxide,
                polarity: FlangerPolarity::InvertedZeroCancel,
                sweep_mode: FlangerSweepMode::LfoAuto,
                interpolation: InterpolationMode::Lagrange4,
                manual_lag_ms: 0.25,
                max_lag_ms: 10.0,
                lfo_rate_hz: 0.32,
                lfo_depth: 0.92,
                stereo_offset: 0.35,
                feedback: 0.78,
                cross_feedback: 0.3,
                mix: 0.5,
                zero_crossing_gain: 1.0,
                wow_depth: 0.08,
                wow_rate_hz: 0.5,
                flutter_depth: 0.06,
                flutter_rate_hz: 9.2,
                drift_amount: 0.1,
                capstan_pressure: 0.65,
                reel_inertia: 0.35,
                manual_drag: 0.0,
                saturation_drive_db: 4.5,
                bias_amount: 0.05,
                head_bump_freq_hz: 88.0,
                head_bump_gain_db: 1.5,
                damping_freq_hz: 11200.0,
                high_pass_freq_hz: 120.0,
                output_gain_db: -1.5,
                bypass: false,
            },
            TapeFlangerPreset::ThickStereoDoubler => Self {
                sample_rate: sr,
                speed: TapeSpeedIps::Ips30,
                formulation: TapeFormulation::CleanMaster,
                polarity: FlangerPolarity::InPhase,
                sweep_mode: FlangerSweepMode::DualReelRandom,
                interpolation: InterpolationMode::Hermite4,
                manual_lag_ms: 4.2,
                max_lag_ms: 14.0,
                lfo_rate_hz: 0.12,
                lfo_depth: 0.28,
                stereo_offset: 0.5,
                feedback: 0.12,
                cross_feedback: 0.08,
                mix: 0.45,
                zero_crossing_gain: 1.0,
                wow_depth: 0.24,
                wow_rate_hz: 0.36,
                flutter_depth: 0.09,
                flutter_rate_hz: 6.2,
                drift_amount: 0.45,
                capstan_pressure: 0.5,
                reel_inertia: 0.62,
                manual_drag: 0.0,
                saturation_drive_db: 1.5,
                bias_amount: 0.04,
                head_bump_freq_hz: 118.0,
                head_bump_gain_db: 0.8,
                damping_freq_hz: 14500.0,
                high_pass_freq_hz: 45.0,
                output_gain_db: 0.0,
                bypass: false,
            },
            TapeFlangerPreset::VintageReelDrift => Self {
                sample_rate: sr,
                speed: TapeSpeedIps::Ips7_5,
                formulation: TapeFormulation::VintageAcetate,
                polarity: FlangerPolarity::MidSideInverted,
                sweep_mode: FlangerSweepMode::DualReelRandom,
                interpolation: InterpolationMode::Lagrange4,
                manual_lag_ms: 1.8,
                max_lag_ms: 12.0,
                lfo_rate_hz: 0.09,
                lfo_depth: 0.4,
                stereo_offset: 0.42,
                feedback: 0.44,
                cross_feedback: 0.25,
                mix: 0.55,
                zero_crossing_gain: 0.98,
                wow_depth: 0.55,
                wow_rate_hz: 0.55,
                flutter_depth: 0.38,
                flutter_rate_hz: 8.6,
                drift_amount: 0.62,
                capstan_pressure: 0.38,
                reel_inertia: 0.72,
                manual_drag: 0.0,
                saturation_drive_db: 7.5,
                bias_amount: 0.22,
                head_bump_freq_hz: 58.0,
                head_bump_gain_db: 3.2,
                damping_freq_hz: 6800.0,
                high_pass_freq_hz: 85.0,
                output_gain_db: -0.5,
                bypass: false,
            },
            TapeFlangerPreset::MasteringSubtleWidth => Self {
                sample_rate: sr,
                speed: TapeSpeedIps::Ips30,
                formulation: TapeFormulation::CleanMaster,
                polarity: FlangerPolarity::MidSideInverted,
                sweep_mode: FlangerSweepMode::LfoAuto,
                interpolation: InterpolationMode::Lagrange4,
                manual_lag_ms: 0.65,
                max_lag_ms: 3.5,
                lfo_rate_hz: 0.08,
                lfo_depth: 0.22,
                stereo_offset: 0.5,
                feedback: 0.08,
                cross_feedback: 0.04,
                mix: 0.28,
                zero_crossing_gain: 1.0,
                wow_depth: 0.06,
                wow_rate_hz: 0.28,
                flutter_depth: 0.04,
                flutter_rate_hz: 6.8,
                drift_amount: 0.12,
                capstan_pressure: 0.75,
                reel_inertia: 0.45,
                manual_drag: 0.0,
                saturation_drive_db: 1.2,
                bias_amount: 0.02,
                head_bump_freq_hz: 112.0,
                head_bump_gain_db: 0.5,
                damping_freq_hz: 16500.0,
                high_pass_freq_hz: 55.0,
                output_gain_db: 0.0,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), TapeFlangerError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TapeFlangerError::InvalidSampleRate);
        }
        if !self.manual_lag_ms.is_finite()
            || self.manual_lag_ms < -MAX_SAFE_LAG_MS
            || self.manual_lag_ms > MAX_SAFE_LAG_MS
        {
            return Err(TapeFlangerError::InvalidManualLagMs);
        }
        if !self.max_lag_ms.is_finite()
            || self.max_lag_ms < 0.5
            || self.max_lag_ms > MAX_SAFE_LAG_MS
        {
            return Err(TapeFlangerError::InvalidMaxLagMs);
        }
        if !self.lfo_rate_hz.is_finite() || self.lfo_rate_hz < 0.01 || self.lfo_rate_hz > 8.0 {
            return Err(TapeFlangerError::InvalidLfoRate);
        }
        if !self.lfo_depth.is_finite() || self.lfo_depth < 0.0 || self.lfo_depth > 1.0 {
            return Err(TapeFlangerError::InvalidLfoDepth);
        }
        if !self.stereo_offset.is_finite() || self.stereo_offset < 0.0 || self.stereo_offset > 1.0 {
            return Err(TapeFlangerError::InvalidStereoOffset);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(TapeFlangerError::InvalidFeedback);
        }
        if !self.cross_feedback.is_finite()
            || self.cross_feedback < MIN_FEEDBACK
            || self.cross_feedback > MAX_FEEDBACK
        {
            return Err(TapeFlangerError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeFlangerError::InvalidMix);
        }
        if !self.zero_crossing_gain.is_finite()
            || self.zero_crossing_gain < 0.5
            || self.zero_crossing_gain > 1.5
        {
            return Err(TapeFlangerError::InvalidZeroCrossingGain);
        }
        if !self.wow_depth.is_finite() || self.wow_depth < 0.0 || self.wow_depth > 1.0 {
            return Err(TapeFlangerError::InvalidWowDepth);
        }
        if !self.wow_rate_hz.is_finite() || self.wow_rate_hz < 0.05 || self.wow_rate_hz > 3.0 {
            return Err(TapeFlangerError::InvalidWowRate);
        }
        if !self.flutter_depth.is_finite() || self.flutter_depth < 0.0 || self.flutter_depth > 1.0 {
            return Err(TapeFlangerError::InvalidFlutterDepth);
        }
        if !self.flutter_rate_hz.is_finite()
            || self.flutter_rate_hz < 2.0
            || self.flutter_rate_hz > 25.0
        {
            return Err(TapeFlangerError::InvalidFlutterRate);
        }
        if !self.drift_amount.is_finite() || self.drift_amount < 0.0 || self.drift_amount > 1.0 {
            return Err(TapeFlangerError::InvalidDriftAmount);
        }
        if !self.capstan_pressure.is_finite()
            || self.capstan_pressure < 0.0
            || self.capstan_pressure > 1.0
        {
            return Err(TapeFlangerError::InvalidCapstanPressure);
        }
        if !self.reel_inertia.is_finite() || self.reel_inertia < 0.05 || self.reel_inertia > 1.0 {
            return Err(TapeFlangerError::InvalidReelInertia);
        }
        if !self.manual_drag.is_finite() || self.manual_drag < 0.0 || self.manual_drag > 1.0 {
            return Err(TapeFlangerError::InvalidManualDrag);
        }
        if !self.saturation_drive_db.is_finite()
            || self.saturation_drive_db < 0.0
            || self.saturation_drive_db > 24.0
        {
            return Err(TapeFlangerError::InvalidSaturationDrive);
        }
        if !self.bias_amount.is_finite() || self.bias_amount < -1.0 || self.bias_amount > 1.0 {
            return Err(TapeFlangerError::InvalidBiasAmount);
        }
        if !self.head_bump_freq_hz.is_finite()
            || self.head_bump_freq_hz < 25.0
            || self.head_bump_freq_hz > 240.0
        {
            return Err(TapeFlangerError::InvalidHeadBumpFreq);
        }
        if !self.head_bump_gain_db.is_finite()
            || self.head_bump_gain_db < -6.0
            || self.head_bump_gain_db > 12.0
        {
            return Err(TapeFlangerError::InvalidHeadBumpGain);
        }
        if !self.damping_freq_hz.is_finite()
            || self.damping_freq_hz < 500.0
            || self.damping_freq_hz > 22000.0
        {
            return Err(TapeFlangerError::InvalidDampingFreq);
        }
        if !self.high_pass_freq_hz.is_finite()
            || self.high_pass_freq_hz < 10.0
            || self.high_pass_freq_hz > 1200.0
        {
            return Err(TapeFlangerError::InvalidHighPassFreq);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TapeFlangerError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: s }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    #[inline]
    fn next_bipolar_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let u = bits as f64 * (1.0 / 9_007_199_254_740_992.0);
        u * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate: f64) -> Self {
        let mut s = Self {
            current: initial,
            coeff: 1.0,
        };
        s.set_time_ms(time_ms, sample_rate);
        s
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate: f64) {
        if time_ms <= 0.01 || sample_rate <= 1.0 {
            self.coeff = 1.0;
        } else {
            let tau = (time_ms * 0.001) * sample_rate;
            self.coeff = 1.0 - exp_f64(-1.0 / tau);
        }
    }

    #[inline]
    fn tick(&mut self, target: f64) -> f64 {
        self.current += self.coeff * (target - self.current);
        self.current = sanitize_f64(self.current);
        self.current
    }

    fn snap(&mut self, value: f64) {
        self.current = sanitize_f64(value);
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    x1: f64,
    y1: f64,
    r: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let mut b = Self {
            x1: 0.0,
            y1: 0.0,
            r: 0.995,
        };
        b.set_cutoff(sample_rate, cutoff_hz);
        b
    }

    fn set_cutoff(&mut self, sample_rate: f64, cutoff_hz: f64) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE as f64, MAX_SAMPLE_RATE as f64);
        let fc = clamp_f64(cutoff_hz, 2.0, 200.0);
        self.r = clamp_f64(1.0 - (TAU_F64 * fc / sr), 0.9, 0.9999);
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = sanitize_f64(x);
        self.y1 = sanitize_f64(y);
        self.y1
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct TapeBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl TapeBiquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn configure_lowpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE as f64, MAX_SAMPLE_RATE as f64);
        let fc = clamp_f64(freq_hz, 20.0, sr * 0.46);
        let qc = clamp_f64(q, 0.25, 12.0);
        let w0 = TAU_F64 * fc / sr;
        let (sn, cs) = sincos_f64(w0);
        let alpha = sn / (2.0 * qc);
        let a0_inv = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - cs) * 0.5) * a0_inv;
        self.b1 = (1.0 - cs) * a0_inv;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * a0_inv;
        self.a2 = (1.0 - alpha) * a0_inv;
    }

    fn configure_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE as f64, MAX_SAMPLE_RATE as f64);
        let fc = clamp_f64(freq_hz, 10.0, sr * 0.46);
        let qc = clamp_f64(q, 0.25, 12.0);
        let w0 = TAU_F64 * fc / sr;
        let (sn, cs) = sincos_f64(w0);
        let alpha = sn / (2.0 * qc);
        let a0_inv = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cs) * 0.5) * a0_inv;
        self.b1 = (-(1.0 + cs)) * a0_inv;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * a0_inv;
        self.a2 = (1.0 - alpha) * a0_inv;
    }

    fn configure_peaking(&mut self, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE as f64, MAX_SAMPLE_RATE as f64);
        let fc = clamp_f64(freq_hz, 20.0, sr * 0.45);
        let qc = clamp_f64(q, 0.25, 12.0);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU_F64 * fc / sr;
        let (sn, cs) = sincos_f64(w0);
        let alpha = sn / (2.0 * qc);
        let a0_inv = 1.0 / (1.0 + alpha / a);
        self.b0 = (1.0 + alpha * a) * a0_inv;
        self.b1 = (-2.0 * cs) * a0_inv;
        self.b2 = (1.0 - alpha * a) * a0_inv;
        self.a1 = (-2.0 * cs) * a0_inv;
        self.a2 = (1.0 - alpha / a) * a0_inv;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        sanitize_f64(y)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct OversampledTapeSaturator {
    prev_in: f64,
    sag_env: f64,
    dc_blocker: DcBlocker,
    head_bump: TapeBiquad,
    hf_rolloff: TapeBiquad,
}

impl OversampledTapeSaturator {
    fn new(sample_rate: f64) -> Self {
        Self {
            prev_in: 0.0,
            sag_env: 0.0,
            dc_blocker: DcBlocker::new(sample_rate, 12.0),
            head_bump: TapeBiquad::identity(),
            hf_rolloff: TapeBiquad::identity(),
        }
    }

    fn configure(
        &mut self,
        sample_rate: f64,
        speed: TapeSpeedIps,
        formulation: TapeFormulation,
        bump_freq_hz: f32,
        bump_gain_db: f32,
    ) {
        self.dc_blocker.set_cutoff(sample_rate, 12.0);
        self.head_bump.configure_peaking(
            sample_rate,
            bump_freq_hz as f64,
            formulation.bump_q(),
            bump_gain_db as f64,
        );
        self.hf_rolloff
            .configure_lowpass(sample_rate, speed.hf_rolloff_hz() as f64, 0.707);
    }

    #[inline]
    fn shape_sample(x: f64, drive_lin: f64, bias: f64, sag_gain: f64, curve_scale: f64) -> f64 {
        let g = drive_lin * curve_scale * sag_gain;
        if g <= 1.0e-5 {
            return x;
        }
        let biased = x * g + bias;
        let y = tanh_f64(biased) - tanh_f64(bias);
        let norm = 1.0 / (g + SPEED_OF_LIGHT_PAD);
        let wet = clamp_f64(curve_scale * 0.65, 0.0, 1.0);
        x * (1.0 - wet) + (y * norm * 1.15) * wet
    }

    #[inline]
    fn process(
        &mut self,
        input: f32,
        drive_db: f32,
        bias: f32,
        formulation: TapeFormulation,
    ) -> f32 {
        let x = sanitize_f64(input as f64);
        if drive_db <= 0.001 && abs_f32(bias) <= 0.0001 {
            self.prev_in = x;
            let bumped = self.head_bump.process(x);
            return self.hf_rolloff.process(bumped) as f32;
        }
        let drive_lin = pow10_f64(drive_db as f64 * 0.05);
        let curve = formulation.saturation_curve_scale();
        let bias_f64 = clamp_f64(bias as f64, -0.45, 0.45);
        let env_target = abs_f64(x);
        let env_coeff = if env_target > self.sag_env {
            0.035
        } else {
            0.0015
        };
        self.sag_env += env_coeff * (env_target - self.sag_env);
        let sag_gain = 1.0 / (1.0 + 0.14 * self.sag_env * (drive_lin - 1.0));
        let mid = 0.5 * (self.prev_in + x);
        self.prev_in = x;
        let y0 = Self::shape_sample(mid, drive_lin, bias_f64, sag_gain, curve);
        let y1 = Self::shape_sample(x, drive_lin, bias_f64, sag_gain, curve);
        let avg = 0.5 * (y0 + y1);
        let dc_clean = self.dc_blocker.process(avg);
        let bumped = self.head_bump.process(dc_clean);
        self.hf_rolloff.process(bumped) as f32
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.sag_env = 0.0;
        self.dc_blocker.reset();
        self.head_bump.reset();
        self.hf_rolloff.reset();
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine {
    buffer: [f32; DELAY_BUFFER_LEN],
    write_pos: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_pos: 0,
        }
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sanitize_f32(sample);
        self.write_pos = (self.write_pos + 1) & DELAY_BUFFER_MASK;
    }

    #[inline]
    fn read(&self, delay_samples: f64, mode: InterpolationMode) -> f32 {
        let max_d = (DELAY_BUFFER_LEN - 4) as f64;
        let d = clamp_f64(delay_samples, 2.0, max_d);
        let int_part = floor_f64(d);
        let frac = (d - int_part) as f32;
        let base_back = int_part as usize;
        let idx0 = self.write_pos.wrapping_sub(base_back) & DELAY_BUFFER_MASK;
        let idx_m1 = (idx0 + 1) & DELAY_BUFFER_MASK;
        let idx_1 = idx0.wrapping_sub(1) & DELAY_BUFFER_MASK;
        let idx_2 = idx0.wrapping_sub(2) & DELAY_BUFFER_MASK;
        let ym1 = self.buffer[idx_m1];
        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx_1];
        let y2 = self.buffer[idx_2];
        match mode {
            InterpolationMode::Linear => y0 + (y1 - y0) * frac,
            InterpolationMode::Lagrange4 => lagrange4_interp_f32(ym1, y0, y1, y2, frac),
            InterpolationMode::Hermite4 => hermite4_interp_f32(ym1, y0, y1, y2, frac),
        }
    }

    fn reset(&mut self) {
        for slot in self.buffer.iter_mut() {
            *slot = 0.0;
        }
        self.write_pos = 0;
    }
}

#[derive(Debug, Clone, Copy)]
struct ReelCapstanTransport {
    wow_phase: f64,
    flutter_phase: f64,
    scrape_state: f64,
    drift_state: f64,
    drag_lag_ms: f64,
    velocity_ratio: f64,
    prng: XorShift64,
}

impl ReelCapstanTransport {
    fn new(seed: u64) -> Self {
        Self {
            wow_phase: 0.0,
            flutter_phase: 0.0,
            scrape_state: 0.0,
            drift_state: 0.0,
            drag_lag_ms: 0.0,
            velocity_ratio: 1.0,
            prng: XorShift64::new(seed),
        }
    }

    #[inline]
    fn tick_ms(&mut self, params: &TapeFlangerParams, dt: f64) -> (f64, f64) {
        let speed_scale = params.speed.flutter_scale() as f64;
        let pressure_damp = 1.0 - 0.52 * params.capstan_pressure as f64;
        let inertia = clamp_f64(params.reel_inertia as f64, 0.05, 1.0);

        self.wow_phase += dt * params.wow_rate_hz as f64 * TAU_F64;
        if self.wow_phase >= TAU_F64 {
            self.wow_phase -= TAU_F64;
        }
        self.flutter_phase += dt * params.flutter_rate_hz as f64 * TAU_F64;
        if self.flutter_phase >= TAU_F64 {
            self.flutter_phase -= TAU_F64;
        }

        let wow_sig = sin_f64(self.wow_phase) + 0.24 * sin_f64(2.0 * self.wow_phase + 0.7);
        let wow_ms = wow_sig * params.wow_depth as f64 * 1.45 * speed_scale * pressure_damp;

        let flutter_sig =
            sin_f64(self.flutter_phase) + 0.18 * sin_f64(2.7 * self.flutter_phase + 1.1);
        let flutter_ms =
            flutter_sig * params.flutter_depth as f64 * 0.22 * speed_scale * pressure_damp;

        let n_scrape = self.prng.next_bipolar_f64();
        let scrape_coeff = clamp_f64(dt * 380.0, 0.001, 0.25);
        self.scrape_state += scrape_coeff * (n_scrape - self.scrape_state);
        let scrape_ms = self.scrape_state
            * params.formulation.hiss_mod_depth()
            * params.flutter_depth as f64
            * 0.09
            * pressure_damp;

        let n_drift = self.prng.next_bipolar_f64();
        let drift_rate = clamp_f64(dt / (0.8 + inertia * 2.5), 1.0e-5, 0.02);
        self.drift_state += drift_rate * (n_drift * 2.2 - self.drift_state);
        let drift_ms = self.drift_state * params.drift_amount as f64 * 2.4;

        let drag_target = params.manual_drag as f64 * params.max_lag_ms as f64 * 0.85;
        let drag_tau = 0.045 + inertia * 0.26;
        let drag_coeff = 1.0 - exp_f64(-dt / drag_tau);
        let prev_drag = self.drag_lag_ms;
        self.drag_lag_ms += drag_coeff * (drag_target - self.drag_lag_ms);

        let d_drag_dt = (self.drag_lag_ms - prev_drag) / (dt + SPEED_OF_LIGHT_PAD);
        self.velocity_ratio = clamp_f64(1.0 - d_drag_dt * 0.001, 0.75, 1.25);

        let total_wow_flutter = wow_ms + flutter_ms + scrape_ms + drift_ms;
        (total_wow_flutter, self.drag_lag_ms)
    }

    fn reset(&mut self) {
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.scrape_state = 0.0;
        self.drift_state = 0.0;
        self.drag_lag_ms = 0.0;
        self.velocity_ratio = 1.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerTelemetry {
    pub lag_left_ms: f32,
    pub lag_right_ms: f32,
    pub wow_flutter_ms: f32,
    pub zero_crossing_proximity: f32,
    pub null_depth_db: f32,
    pub velocity_ratio: f32,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub feedback_energy_db: f32,
    pub bypassed: bool,
}

impl Default for TapeFlangerTelemetry {
    fn default() -> Self {
        Self {
            lag_left_ms: 0.0,
            lag_right_ms: 0.0,
            wow_flutter_ms: 0.0,
            zero_crossing_proximity: 1.0,
            null_depth_db: -120.0,
            velocity_ratio: 1.0,
            input_peak_db: -140.0,
            output_peak_db: -140.0,
            feedback_energy_db: -140.0,
            bypassed: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TapeFlangerEngine {
    params: TapeFlangerParams,
    deck_a_left: FixedDelayLine,
    deck_a_right: FixedDelayLine,
    deck_b_left: FixedDelayLine,
    deck_b_right: FixedDelayLine,
    sat_a_left: OversampledTapeSaturator,
    sat_a_right: OversampledTapeSaturator,
    sat_b_left: OversampledTapeSaturator,
    sat_b_right: OversampledTapeSaturator,
    fb_lp_left: TapeBiquad,
    fb_lp_right: TapeBiquad,
    fb_hp_left: TapeBiquad,
    fb_hp_right: TapeBiquad,
    fb_dc_left: DcBlocker,
    fb_dc_right: DcBlocker,
    transport_left: ReelCapstanTransport,
    transport_right: ReelCapstanTransport,
    manual_lag_smoother: OnePoleSmoother,
    feedback_smoother: OnePoleSmoother,
    cross_fb_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    zero_gain_smoother: OnePoleSmoother,
    out_gain_smoother: OnePoleSmoother,
    lfo_phase: f64,
    env_follower: f64,
    fb_state_left: f32,
    fb_state_right: f32,
    peak_in: f32,
    peak_out: f32,
    fb_energy: f32,
    telemetry: TapeFlangerTelemetry,
    history_lag_ms: [f32; HISTORY_LEN],
    history_index: usize,
}

impl TapeFlangerEngine {
    pub fn new(params: TapeFlangerParams) -> Result<Self, TapeFlangerError> {
        params.validate()?;
        let sr = params.sample_rate as f64;
        let mut engine = Self {
            params,
            deck_a_left: FixedDelayLine::new(),
            deck_a_right: FixedDelayLine::new(),
            deck_b_left: FixedDelayLine::new(),
            deck_b_right: FixedDelayLine::new(),
            sat_a_left: OversampledTapeSaturator::new(sr),
            sat_a_right: OversampledTapeSaturator::new(sr),
            sat_b_left: OversampledTapeSaturator::new(sr),
            sat_b_right: OversampledTapeSaturator::new(sr),
            fb_lp_left: TapeBiquad::identity(),
            fb_lp_right: TapeBiquad::identity(),
            fb_hp_left: TapeBiquad::identity(),
            fb_hp_right: TapeBiquad::identity(),
            fb_dc_left: DcBlocker::new(sr, 16.0),
            fb_dc_right: DcBlocker::new(sr, 16.0),
            transport_left: ReelCapstanTransport::new(0x517c_c1b7_2722_0a95),
            transport_right: ReelCapstanTransport::new(0x9e37_79b9_7f4a_7c15),
            manual_lag_smoother: OnePoleSmoother::new(params.manual_lag_ms as f64, 18.0, sr),
            feedback_smoother: OnePoleSmoother::new(params.feedback as f64, 12.0, sr),
            cross_fb_smoother: OnePoleSmoother::new(params.cross_feedback as f64, 12.0, sr),
            mix_smoother: OnePoleSmoother::new(params.mix as f64, 8.0, sr),
            zero_gain_smoother: OnePoleSmoother::new(params.zero_crossing_gain as f64, 8.0, sr),
            out_gain_smoother: OnePoleSmoother::new(
                db_to_linear_f32(params.output_gain_db) as f64,
                8.0,
                sr,
            ),
            lfo_phase: 0.0,
            env_follower: 0.0,
            fb_state_left: 0.0,
            fb_state_right: 0.0,
            peak_in: 0.0,
            peak_out: 0.0,
            fb_energy: 0.0,
            telemetry: TapeFlangerTelemetry::default(),
            history_lag_ms: [0.0; HISTORY_LEN],
            history_index: 0,
        };
        engine.reconfigure_filters();
        Ok(engine)
    }

    pub fn from_preset(
        preset: TapeFlangerPreset,
        sample_rate: f32,
    ) -> Result<Self, TapeFlangerError> {
        let params = TapeFlangerParams::from_preset(preset, sample_rate);
        Self::new(params)
    }

    pub fn params(&self) -> &TapeFlangerParams {
        &self.params
    }

    pub fn set_params(&mut self, params: TapeFlangerParams) -> Result<(), TapeFlangerError> {
        params.validate()?;
        let sr_changed = abs_f32(params.sample_rate - self.params.sample_rate) > 0.5;
        self.params = params;
        if sr_changed {
            let sr = params.sample_rate as f64;
            self.manual_lag_smoother.set_time_ms(18.0, sr);
            self.feedback_smoother.set_time_ms(12.0, sr);
            self.cross_fb_smoother.set_time_ms(12.0, sr);
            self.mix_smoother.set_time_ms(8.0, sr);
            self.zero_gain_smoother.set_time_ms(8.0, sr);
            self.out_gain_smoother.set_time_ms(8.0, sr);
            self.fb_dc_left.set_cutoff(sr, 16.0);
            self.fb_dc_right.set_cutoff(sr, 16.0);
        }
        self.reconfigure_filters();
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: TapeFlangerPreset) {
        let sr = self.params.sample_rate;
        self.params = TapeFlangerParams::from_preset(preset, sr);
        self.reconfigure_filters();
    }

    pub fn snap_smoothers(&mut self) {
        self.manual_lag_smoother
            .snap(self.params.manual_lag_ms as f64);
        self.feedback_smoother.snap(self.params.feedback as f64);
        self.cross_fb_smoother
            .snap(self.params.cross_feedback as f64);
        self.mix_smoother.snap(self.params.mix as f64);
        self.zero_gain_smoother
            .snap(self.params.zero_crossing_gain as f64);
        self.out_gain_smoother
            .snap(db_to_linear_f32(self.params.output_gain_db) as f64);
    }

    fn reconfigure_filters(&mut self) {
        let sr = self.params.sample_rate as f64;
        self.sat_a_left.configure(
            sr,
            self.params.speed,
            self.params.formulation,
            self.params.head_bump_freq_hz,
            self.params.head_bump_gain_db,
        );
        self.sat_a_right.configure(
            sr,
            self.params.speed,
            self.params.formulation,
            self.params.head_bump_freq_hz,
            self.params.head_bump_gain_db,
        );
        self.sat_b_left.configure(
            sr,
            self.params.speed,
            self.params.formulation,
            self.params.head_bump_freq_hz,
            self.params.head_bump_gain_db,
        );
        self.sat_b_right.configure(
            sr,
            self.params.speed,
            self.params.formulation,
            self.params.head_bump_freq_hz,
            self.params.head_bump_gain_db,
        );
        self.fb_lp_left
            .configure_lowpass(sr, self.params.damping_freq_hz as f64, 0.707);
        self.fb_lp_right
            .configure_lowpass(sr, self.params.damping_freq_hz as f64, 0.707);
        self.fb_hp_left
            .configure_highpass(sr, self.params.high_pass_freq_hz as f64, 0.707);
        self.fb_hp_right
            .configure_highpass(sr, self.params.high_pass_freq_hz as f64, 0.707);
    }

    pub fn reset(&mut self) {
        self.deck_a_left.reset();
        self.deck_a_right.reset();
        self.deck_b_left.reset();
        self.deck_b_right.reset();
        self.sat_a_left.reset();
        self.sat_a_right.reset();
        self.sat_b_left.reset();
        self.sat_b_right.reset();
        self.fb_lp_left.reset();
        self.fb_lp_right.reset();
        self.fb_hp_left.reset();
        self.fb_hp_right.reset();
        self.fb_dc_left.reset();
        self.fb_dc_right.reset();
        self.transport_left.reset();
        self.transport_right.reset();
        self.lfo_phase = 0.0;
        self.env_follower = 0.0;
        self.fb_state_left = 0.0;
        self.fb_state_right = 0.0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.fb_energy = 0.0;
        self.telemetry = TapeFlangerTelemetry::default();
        self.history_lag_ms = [0.0; HISTORY_LEN];
        self.history_index = 0;
        self.snap_smoothers();
    }

    pub fn telemetry(&self) -> TapeFlangerTelemetry {
        self.telemetry
    }

    pub fn lag_history(&self) -> [f32; HISTORY_LEN] {
        self.history_lag_ms
    }

    pub fn estimate_comb_notch_hz(lag_ms: f32) -> f32 {
        let a = abs_f32(lag_ms);
        if a < 0.005 {
            24000.0
        } else {
            clamp_f32(500.0 / a, 20.0, 24000.0)
        }
    }

    #[inline]
    pub fn process_frame(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        if self.params.bypass {
            let l = sanitize_f32(in_left);
            let r = sanitize_f32(in_right);
            let pk = abs_f32(l).max(abs_f32(r));
            self.telemetry = TapeFlangerTelemetry {
                input_peak_db: linear_to_db_f32(pk),
                output_peak_db: linear_to_db_f32(pk),
                bypassed: true,
                ..TapeFlangerTelemetry::default()
            };
            return (l, r);
        }

        let sr = self.params.sample_rate as f64;
        let dt = 1.0 / sr;
        let ms_to_samples = sr * 0.001;

        let x_l = sanitize_f32(in_left);
        let x_r = sanitize_f32(in_right);
        let in_pk = abs_f32(x_l).max(abs_f32(x_r));
        self.peak_in = if in_pk > self.peak_in {
            in_pk
        } else {
            self.peak_in * 0.9992
        };

        let env_coeff = if in_pk as f64 > self.env_follower {
            0.008
        } else {
            0.0004
        };
        self.env_follower += env_coeff * (in_pk as f64 - self.env_follower);

        self.lfo_phase += dt * self.params.lfo_rate_hz as f64 * TAU_F64;
        if self.lfo_phase >= TAU_F64 {
            self.lfo_phase -= TAU_F64;
        }
        let lfo_l = sin_f64(self.lfo_phase);
        let lfo_r = sin_f64(self.lfo_phase + self.params.stereo_offset as f64 * TAU_F64);

        let manual_ms = self
            .manual_lag_smoother
            .tick(self.params.manual_lag_ms as f64);
        let fb = self.feedback_smoother.tick(self.params.feedback as f64) as f32;
        let xfb = self
            .cross_fb_smoother
            .tick(self.params.cross_feedback as f64) as f32;
        let mix = self.mix_smoother.tick(self.params.mix as f64) as f32;
        let zero_gain = self
            .zero_gain_smoother
            .tick(self.params.zero_crossing_gain as f64) as f32;
        let out_gain =
            self.out_gain_smoother
                .tick(db_to_linear_f32(self.params.output_gain_db) as f64) as f32;

        let max_lag = self.params.max_lag_ms as f64;
        let sweep_depth = self.params.lfo_depth as f64 * max_lag;
        let (wf_l, drag_l) = self.transport_left.tick_ms(&self.params, dt);
        let (wf_r, drag_r) = self.transport_right.tick_ms(&self.params, dt);

        let (sweep_l, sweep_r) = match self.params.sweep_mode {
            FlangerSweepMode::ManualThumb => (manual_ms, manual_ms),
            FlangerSweepMode::LfoAuto => (
                manual_ms + lfo_l * sweep_depth,
                manual_ms + lfo_r * sweep_depth,
            ),
            FlangerSweepMode::EnvelopeFollower => {
                let env_ms = (self.env_follower * 2.0 - 0.5) * sweep_depth;
                (manual_ms + env_ms, manual_ms + env_ms)
            }
            FlangerSweepMode::DualReelRandom => (manual_ms + wf_l, manual_ms + wf_r),
        };

        let total_lag_l = clamp_f64(sweep_l + wf_l + drag_l, -max_lag, max_lag);
        let total_lag_r = clamp_f64(sweep_r + wf_r + drag_r, -max_lag, max_lag);

        let min_safe_ms = -((BASE_ALIGN_SAMPLES - 6.0) / ms_to_samples);
        let safe_lag_l = clamp_f64(total_lag_l, min_safe_ms, MAX_SAFE_LAG_MS as f64);
        let safe_lag_r = clamp_f64(total_lag_r, min_safe_ms, MAX_SAFE_LAG_MS as f64);

        let feed_l = clamp_f32(
            x_l + self.fb_state_left * fb + self.fb_state_right * xfb,
            -4.0,
            4.0,
        );
        let feed_r = clamp_f32(
            x_r + self.fb_state_right * fb + self.fb_state_left * xfb,
            -4.0,
            4.0,
        );

        let drive = self.params.saturation_drive_db;
        let bias = self.params.bias_amount;
        let form = self.params.formulation;

        let deck_a_in_l = self.sat_a_left.process(x_l, drive, bias, form);
        let deck_a_in_r = self.sat_a_right.process(x_r, drive, bias, form);
        let deck_b_in_l = self.sat_b_left.process(feed_l, drive, bias, form);
        let deck_b_in_r = self.sat_b_right.process(feed_r, drive, bias, form);

        self.deck_a_left.write(deck_a_in_l);
        self.deck_a_right.write(deck_a_in_r);
        self.deck_b_left.write(deck_b_in_l);
        self.deck_b_right.write(deck_b_in_r);

        let interp = self.params.interpolation;
        let ref_l = self.deck_a_left.read(BASE_ALIGN_SAMPLES, interp);
        let ref_r = self.deck_a_right.read(BASE_ALIGN_SAMPLES, interp);
        let var_l = self
            .deck_b_left
            .read(BASE_ALIGN_SAMPLES + safe_lag_l * ms_to_samples, interp)
            * zero_gain;
        let var_r = self
            .deck_b_right
            .read(BASE_ALIGN_SAMPLES + safe_lag_r * ms_to_samples, interp)
            * zero_gain;

        let fb_filt_l = self.fb_dc_left.process(
            self.fb_hp_left
                .process(self.fb_lp_left.process(var_l as f64)),
        );
        let fb_filt_r = self.fb_dc_right.process(
            self.fb_hp_right
                .process(self.fb_lp_right.process(var_r as f64)),
        );
        self.fb_state_left = tanh_f64(fb_filt_l * 0.9) as f32;
        self.fb_state_right = tanh_f64(fb_filt_r * 0.9) as f32;

        let fb_pk = abs_f32(self.fb_state_left).max(abs_f32(self.fb_state_right));
        self.fb_energy = if fb_pk > self.fb_energy {
            fb_pk
        } else {
            self.fb_energy * 0.999
        };

        let (out_l, out_r) = match self.params.polarity {
            FlangerPolarity::InPhase => {
                let wet_l = ref_l * (1.0 - mix) + var_l * mix;
                let wet_r = ref_r * (1.0 - mix) + var_r * mix;
                (wet_l, wet_r)
            }
            FlangerPolarity::InvertedZeroCancel => {
                let wet_l = ref_l * (1.0 - mix) - var_l * mix;
                let wet_r = ref_r * (1.0 - mix) - var_r * mix;
                (wet_l, wet_r)
            }
            FlangerPolarity::MidSideInverted => {
                let ref_m = (ref_l + ref_r) * 0.5;
                let ref_s = (ref_l - ref_r) * 0.5;
                let var_m = (var_l + var_r) * 0.5;
                let var_s = (var_l - var_r) * 0.5;
                let m = ref_m * (1.0 - mix) - var_m * mix;
                let s = ref_s * (1.0 - mix) + var_s * mix;
                (m + s, m - s)
            }
        };

        let final_l = sanitize_f32(out_l * out_gain);
        let final_r = sanitize_f32(out_r * out_gain);
        let out_pk = abs_f32(final_l).max(abs_f32(final_r));
        self.peak_out = if out_pk > self.peak_out {
            out_pk
        } else {
            self.peak_out * 0.9992
        };

        let avg_abs_lag = 0.5 * (abs_f64(safe_lag_l) + abs_f64(safe_lag_r));
        let prox = clamp_f64(1.0 - avg_abs_lag / 0.5, 0.0, 1.0) as f32;
        let null_est_db = if matches!(self.params.polarity, FlangerPolarity::InvertedZeroCancel) {
            let cancel_err = abs_f32(1.0 - zero_gain) + (avg_abs_lag as f32) * 0.5;
            clamp_f32(linear_to_db_f32(cancel_err.max(1.0e-5)), -100.0, 0.0)
        } else {
            0.0
        };

        self.telemetry = TapeFlangerTelemetry {
            lag_left_ms: safe_lag_l as f32,
            lag_right_ms: safe_lag_r as f32,
            wow_flutter_ms: (0.5 * (wf_l + wf_r)) as f32,
            zero_crossing_proximity: prox,
            null_depth_db: null_est_db,
            velocity_ratio: (0.5
                * (self.transport_left.velocity_ratio + self.transport_right.velocity_ratio))
                as f32,
            input_peak_db: linear_to_db_f32(self.peak_in),
            output_peak_db: linear_to_db_f32(self.peak_out),
            feedback_energy_db: linear_to_db_f32(self.fb_energy),
            bypassed: false,
        };

        self.history_lag_ms[self.history_index] = safe_lag_l as f32;
        self.history_index = (self.history_index + 1) % HISTORY_LEN;

        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(TapeFlangerError::BufferLengthMismatch);
        }
        for i in 0..len {
            if !in_left[i].is_finite() || !in_right[i].is_finite() {
                return Err(TapeFlangerError::NonFiniteInput);
            }
        }
        for i in 0..len {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(TapeFlangerError::BufferLengthMismatch);
        }
        for sample in input.iter() {
            if !sample.is_finite() {
                return Err(TapeFlangerError::NonFiniteInput);
            }
        }
        let frames = input.len() / 2;
        for f in 0..frames {
            let idx = f * 2;
            let (l, r) = self.process_frame(input[idx], input[idx + 1]);
            output[idx] = l;
            output[idx + 1] = r;
        }
        Ok(())
    }

    pub fn static_response_snapshot(&self, lag_ms: f32, freq_hz: f32) -> f32 {
        let omega = TAU_F64 * clamp_f64(freq_hz as f64, 20.0, 22000.0);
        let delay_s = lag_ms as f64 * 0.001;
        let phase = omega * delay_s;
        let cs = cos_f64(phase);
        let mix = self.params.mix as f64;
        let sign = match self.params.polarity {
            FlangerPolarity::InPhase => 1.0,
            FlangerPolarity::InvertedZeroCancel | FlangerPolarity::MidSideInverted => -1.0,
        };
        let dry = 1.0 - mix;
        let wet = mix * self.params.zero_crossing_gain as f64;
        let mag_sq = dry * dry + wet * wet + 2.0 * sign * dry * wet * cs;
        sqrt_f64(clamp_f64(mag_sq, 0.0, 16.0)) as f32
    }
}
