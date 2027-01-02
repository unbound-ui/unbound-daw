#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_BANDS: usize = 5;
const MAX_CHANNELS: usize = 2;
const MAX_VOWEL_SLOTS: usize = 8;
const MAX_MORPH_POINTS: usize = 16;
const MAX_AUTOMATION_EVENTS: usize = 64;
const MAX_PRESETS: usize = 12;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;

const MIN_FORMANT_HZ: f64 = 80.0;
const MAX_FORMANT_HZ: f64 = 16_000.0;
const MIN_BANDWIDTH_HZ: f64 = 20.0;
const MAX_BANDWIDTH_HZ: f64 = 4_000.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SHIFT_SEMITONES: f64 = -24.0;
const MAX_SHIFT_SEMITONES: f64 = 24.0;
const MIN_Q_SCALE: f64 = 0.25;
const MAX_Q_SCALE: f64 = 8.0;
const MIN_TILT_DB: f64 = -18.0;
const MAX_TILT_DB: f64 = 18.0;
const MIN_LFO_RATE_HZ: f64 = 0.01;
const MAX_LFO_RATE_HZ: f64 = 30.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const MAX_BLOCK_SIZE: usize = 65_536;

const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_LINEAR_DB_FLOOR: f64 = 1.0e-9;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI_F64: f64 = core::f64::consts::FRAC_PI_4;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const INV_LN10_F64: f64 = core::f64::consts::LOG10_E;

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
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
fn is_finite_f32(x: f32) -> bool {
    x.is_finite()
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR || !is_finite_f64(x) {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f64 {
    if is_finite_f32(x) { x as f64 } else { 0.0 }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    let truncated = x as i64;
    let t = truncated as f64;
    if x < t { t - 1.0 } else { t }
}

#[inline]
fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !is_finite_f64(x) || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5040.0
                    + x2 * (1.0 / 362_880.0
                        + x2 * (-1.0 / 39_916_800.0 + x2 * (1.0 / 6_227_020_800.0)))))))
}

fn cos_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    1.0 + x2
        * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0))))))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !is_finite_f64(angle) {
        return (0.0, 1.0);
    }
    let k = round_f64(angle / HALF_PI_F64);
    let r = angle - k * HALF_PI_F64;
    let sr = sin_poly_reduced(r);
    let cr = cos_poly_reduced(r);
    let quadrant = ((k as i64) & 3) as u8;
    match quadrant {
        0 => (sr, cr),
        1 => (cr, -sr),
        2 => (-sr, -cr),
        _ => (-cr, sr),
    }
}

#[inline]
fn sin_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).0
}

#[inline]
fn cos_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).1
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return if x > 0.0 { 1.0e300 } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = round_f64(clamped * INV_LN2_F64);
    let k = k_f as i32;
    let r = clamped - k_f * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !is_finite_f64(x) || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let exp_unbiased = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let (m_adj, e_adj) = if m > 1.414_213_562_373_095_1 {
        (m * 0.5, exp_unbiased + 1)
    } else {
        (m, exp_unbiased)
    };
    let y = (m_adj - 1.0) / (m_adj + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 1;
    while k <= 12 {
        term *= y2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e_adj as f64) * LN2_F64
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10_F64
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    if x > 18.0 {
        1.0
    } else if x < -18.0 {
        -1.0
    } else {
        let e2x = exp_f64(2.0 * x);
        (e2x - 1.0) / (e2x + 1.0)
    }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(clamp_f64(db, -120.0, 48.0) * 0.05)
}

#[inline]
fn linear_to_db(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(lin), MIN_LINEAR_DB_FLOOR);
    20.0 * log10_f64(safe)
}

#[inline]
fn semitones_to_ratio(semitones: f64) -> f64 {
    exp_f64(semitones * (LN2_F64 / 12.0))
}

#[inline]
fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
fn log_lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    let safe_a = max_f64(a, 1.0);
    let safe_b = max_f64(b, 1.0);
    exp_f64(lerp_f64(ln_f64(safe_a), ln_f64(safe_b), t))
}

#[inline]
fn smoothstep_f64(t: f64) -> f64 {
    let c = clamp_f64(t, 0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

#[inline]
fn s_curve_f64(t: f64) -> f64 {
    let c = clamp_f64(t, 0.0, 1.0);
    c * c * c * (c * (c * 6.0 - 15.0) + 10.0)
}

#[inline]
fn cubic_hermite_f64(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let c = clamp_f64(t, 0.0, 1.0);
    let m1 = 0.5 * (p2 - p0);
    let m2 = 0.5 * (p3 - p1);
    let t2 = c * c;
    let t3 = t2 * c;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p1
        + (t3 - 2.0 * t2 + c) * m1
        + (-2.0 * t3 + 3.0 * t2) * p2
        + (t3 - t2) * m2
}

#[inline]
fn equal_power_gains(mix: f64) -> (f64, f64) {
    let c = clamp_f64(mix, 0.0, 1.0);
    let angle = c * HALF_PI_F64;
    let (wet, dry) = sin_cos_f64(angle);
    (dry, wet)
}

#[inline]
fn hz_to_bark(hz: f64) -> f64 {
    let safe = max_f64(hz, 1.0);
    let khz = safe * 0.001;
    let x = safe / 7500.0;
    13.0 * atan_approx_f64(0.76 * khz) + 3.5 * atan_approx_f64(x * x)
}

#[inline]
fn hz_to_mel(hz: f64) -> f64 {
    let safe = max_f64(hz, 0.0);
    2595.0 * log10_f64(1.0 + safe / 700.0)
}

fn atan_approx_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    if x < 0.0 {
        return -atan_approx_f64(-x);
    }
    if x > 1.0 {
        return HALF_PI_F64 - atan_approx_f64(1.0 / x);
    }
    let reduced = x > 0.414_213_562_373_095_05;
    let z = if reduced { (x - 1.0) / (x + 1.0) } else { x };
    let z2 = z * z;
    let poly = z
        * (1.0
            + z2 * (-1.0 / 3.0
                + z2 * (1.0 / 5.0
                    + z2 * (-1.0 / 7.0
                        + z2 * (1.0 / 9.0 + z2 * (-1.0 / 11.0 + z2 * (1.0 / 13.0)))))));
    if reduced { QUARTER_PI_F64 + poly } else { poly }
}

#[inline]
fn soft_clip_sample(x: f64, drive: f64, mode: SoftClipMode) -> f64 {
    if drive <= 0.0 || matches!(mode, SoftClipMode::None) {
        return x;
    }
    let g = 1.0 + drive * 3.0;
    let driven = x * g;
    let out = match mode {
        SoftClipMode::None => x,
        SoftClipMode::Tanh => tanh_f64(driven) / tanh_f64(g),
        SoftClipMode::CubicSoft => {
            let c = clamp_f64(driven, -1.5, 1.5);
            let s = c - (c * c * c) * (4.0 / 27.0);
            clamp_f64(s, -1.0, 1.0)
        }
        SoftClipMode::AsymmetricWarm => {
            let bias = 0.08 * drive;
            let shifted = tanh_f64(driven + bias) - tanh_f64(bias);
            shifted / max_f64(tanh_f64(g), 0.25)
        }
    };
    clamp_f64(
        lerp_f64(tanh_f64(x), out, clamp_f64(drive, 0.0, 1.0)),
        -1.0,
        1.0,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FormantVowelError {
    InvalidSampleRate { value: f64 },
    InvalidChannelCount { value: usize },
    InvalidBlockSize { value: usize },
    InvalidBandCount { value: usize },
    InvalidBandIndex { index: usize, count: usize },
    InvalidFormantFrequency { band: usize, value: f64 },
    InvalidBandwidth { band: usize, value: f64 },
    InvalidGainDb { value: f64 },
    InvalidMorphCoordinate { axis: u8, value: f64 },
    InvalidVowelId { index: usize },
    InvalidSmoothingTime { value: f64 },
    InvalidBufferLength { expected: usize, actual: usize },
    NonFiniteParameter { name_code: u8 },
    InvalidPresetIndex { index: usize },
    InvalidTrajectoryLength { value: usize },
    InvalidDriveAmount { value: f64 },
    InvalidStereoSpread { value: f64 },
    InvalidFormantShift { value: f64 },
    InvalidTiltDb { value: f64 },
    InvalidLfoRate { value: f64 },
    InvalidQScale { value: f64 },
    InvalidAutomationTimestamp { frame: usize, max_frame: usize },
    AutomationQueueFull { capacity: usize },
    InvalidOutputTrim { value: f64 },
    InvalidDryWetMix { value: f64 },
}

impl FormantVowelError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "采样率超出有效范围",
            Self::InvalidChannelCount { .. } => "声道数必须为单声道或立体声",
            Self::InvalidBlockSize { .. } => "处理块大小超出允许范围",
            Self::InvalidBandCount { .. } => "共振峰频段数量必须介于一至五",
            Self::InvalidBandIndex { .. } => "共振峰频段索引越界",
            Self::InvalidFormantFrequency { .. } => "共振峰中心频率超出有效范围",
            Self::InvalidBandwidth { .. } => "共振峰带宽超出有效范围",
            Self::InvalidGainDb { .. } => "增益分贝值超出允许范围",
            Self::InvalidMorphCoordinate { .. } => "元音变形坐标无效或非有限值",
            Self::InvalidVowelId { .. } => "元音槽位索引越界",
            Self::InvalidSmoothingTime { .. } => "参数平滑时间常数超出范围",
            Self::InvalidBufferLength { .. } => "音频缓冲区长度不匹配",
            Self::NonFiniteParameter { .. } => "检测到非有限浮点参数",
            Self::InvalidPresetIndex { .. } => "预设索引越界",
            Self::InvalidTrajectoryLength { .. } => "变形轨迹关键帧数量无效",
            Self::InvalidDriveAmount { .. } => "激励饱和度参数超出有效范围",
            Self::InvalidStereoSpread { .. } => "立体声共振峰扩散参数超出范围",
            Self::InvalidFormantShift { .. } => "共振峰偏移半音数超出允许范围",
            Self::InvalidTiltDb { .. } => "频谱倾斜分贝值超出允许范围",
            Self::InvalidLfoRate { .. } => "调制振荡器频率超出允许范围",
            Self::InvalidQScale { .. } => "品质因数缩放倍率超出有效范围",
            Self::InvalidAutomationTimestamp { .. } => "自动化事件时间戳超出块范围",
            Self::AutomationQueueFull { .. } => "自动化事件队列已满",
            Self::InvalidOutputTrim { .. } => "输出微调增益超出允许范围",
            Self::InvalidDryWetMix { .. } => "干湿混合比必须介于零至一",
        }
    }
}

impl fmt::Display for FormantVowelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VowelClass {
    Ah,
    Eh,
    Ee,
    Oh,
    Oo,
    Ae,
    Uh,
    Er,
}

impl VowelClass {
    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Ah),
            1 => Some(Self::Eh),
            2 => Some(Self::Ee),
            3 => Some(Self::Oh),
            4 => Some(Self::Oo),
            5 => Some(Self::Ae),
            6 => Some(Self::Uh),
            7 => Some(Self::Er),
            _ => None,
        }
    }

    pub fn as_index(self) -> usize {
        match self {
            Self::Ah => 0,
            Self::Eh => 1,
            Self::Ee => 2,
            Self::Oh => 3,
            Self::Oo => 4,
            Self::Ae => 5,
            Self::Uh => 6,
            Self::Er => 7,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ah => "开口元音",
            Self::Eh => "前中元音",
            Self::Ee => "前高元音",
            Self::Oh => "后圆唇元音",
            Self::Oo => "后高元音",
            Self::Ae => "前低元音",
            Self::Uh => "央元音",
            Self::Er => "卷舌元音",
        }
    }

    pub fn ipa_label(self) -> &'static str {
        match self {
            Self::Ah => "a",
            Self::Eh => "e",
            Self::Ee => "i",
            Self::Oh => "o",
            Self::Oo => "u",
            Self::Ae => "ae",
            Self::Uh => "uh",
            Self::Er => "er",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceRegister {
    Bass,
    Baritone,
    Tenor,
    Alto,
    Soprano,
    Child,
    Synthetic,
}

impl VoiceRegister {
    pub fn frequency_scale(self) -> f64 {
        match self {
            Self::Bass => 0.86,
            Self::Baritone => 0.94,
            Self::Tenor => 1.0,
            Self::Alto => 1.14,
            Self::Soprano => 1.24,
            Self::Child => 1.36,
            Self::Synthetic => 1.08,
        }
    }

    pub fn bandwidth_scale(self) -> f64 {
        match self {
            Self::Bass => 0.92,
            Self::Baritone => 0.96,
            Self::Tenor => 1.0,
            Self::Alto => 1.06,
            Self::Soprano => 1.12,
            Self::Child => 1.22,
            Self::Synthetic => 0.72,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bass => "男低音",
            Self::Baritone => "男中音",
            Self::Tenor => "男高音",
            Self::Alto => "女低音",
            Self::Soprano => "女高音",
            Self::Child => "童声",
            Self::Synthetic => "合成声",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    ConstantGainBiquad,
    ConstantPeakBiquad,
    StateVariableBandpass,
    ParallelResonator,
}

impl FilterTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantGainBiquad => "恒定增益双二阶",
            Self::ConstantPeakBiquad => "恒定峰值双二阶",
            Self::StateVariableBandpass => "状态变量零延迟带通",
            Self::ParallelResonator => "并联双极点谐振器",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphMode {
    Linear1D,
    Bilinear2D,
    RadialWeight,
    CubicSpline1D,
    TrajectoryLoop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphCurve {
    Linear,
    LogFrequency,
    SmoothStep,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftClipMode {
    None,
    Tanh,
    CubicSoft,
    AsymmetricWarm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SmoothRandom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantBandSpec {
    pub freq_hz: f64,
    pub bandwidth_hz: f64,
    pub gain_db: f64,
    pub enabled: bool,
    pub phase_invert: bool,
}

impl FormantBandSpec {
    pub fn new(freq_hz: f64, bandwidth_hz: f64, gain_db: f64) -> Self {
        Self {
            freq_hz,
            bandwidth_hz,
            gain_db,
            enabled: true,
            phase_invert: false,
        }
    }

    pub fn validate(&self, band: usize, sample_rate: f64) -> Result<(), FormantVowelError> {
        let nyquist_guard = min_f64(MAX_FORMANT_HZ, sample_rate * 0.45);
        if !is_finite_f64(self.freq_hz)
            || self.freq_hz < MIN_FORMANT_HZ
            || self.freq_hz > nyquist_guard
        {
            return Err(FormantVowelError::InvalidFormantFrequency {
                band,
                value: self.freq_hz,
            });
        }
        if !is_finite_f64(self.bandwidth_hz)
            || self.bandwidth_hz < MIN_BANDWIDTH_HZ
            || self.bandwidth_hz > MAX_BANDWIDTH_HZ
        {
            return Err(FormantVowelError::InvalidBandwidth {
                band,
                value: self.bandwidth_hz,
            });
        }
        if !is_finite_f64(self.gain_db) || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB
        {
            return Err(FormantVowelError::InvalidGainDb {
                value: self.gain_db,
            });
        }
        Ok(())
    }

    pub fn q_factor(&self) -> f64 {
        let bw = max_f64(self.bandwidth_hz, MIN_BANDWIDTH_HZ);
        clamp_f64(self.freq_hz / bw, 0.25, 80.0)
    }
}

impl Default for FormantBandSpec {
    fn default() -> Self {
        Self::new(500.0, 80.0, 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VowelDefinition {
    pub class: VowelClass,
    pub bands: [FormantBandSpec; MAX_BANDS],
    pub active_bands: usize,
    pub spectral_tilt_db: f64,
}

impl VowelDefinition {
    pub fn from_acoustic_preset(class: VowelClass) -> Self {
        let (freqs, bws, gains, tilt) = match class {
            VowelClass::Ah => (
                [730.0, 1090.0, 2440.0, 3400.0, 4400.0],
                [90.0, 110.0, 170.0, 240.0, 310.0],
                [0.0, -3.5, -10.0, -14.0, -18.0],
                0.0,
            ),
            VowelClass::Eh => (
                [530.0, 1840.0, 2480.0, 3500.0, 4450.0],
                [70.0, 100.0, 160.0, 230.0, 300.0],
                [0.0, -5.0, -9.5, -13.5, -18.5],
                1.0,
            ),
            VowelClass::Ee => (
                [270.0, 2290.0, 3010.0, 3800.0, 4650.0],
                [60.0, 90.0, 150.0, 220.0, 290.0],
                [0.0, -8.0, -11.5, -15.0, -20.0],
                1.5,
            ),
            VowelClass::Oh => (
                [570.0, 840.0, 2410.0, 3300.0, 4200.0],
                [80.0, 100.0, 170.0, 250.0, 320.0],
                [0.0, -4.5, -12.5, -16.0, -21.0],
                -1.5,
            ),
            VowelClass::Oo => (
                [300.0, 870.0, 2240.0, 3250.0, 4150.0],
                [65.0, 110.0, 165.0, 250.0, 320.0],
                [0.0, -7.5, -15.0, -19.0, -23.0],
                -2.5,
            ),
            VowelClass::Ae => (
                [660.0, 1720.0, 2410.0, 3450.0, 4400.0],
                [85.0, 110.0, 165.0, 240.0, 310.0],
                [0.0, -4.0, -9.0, -13.0, -17.5],
                0.5,
            ),
            VowelClass::Uh => (
                [640.0, 1190.0, 2390.0, 3350.0, 4300.0],
                [80.0, 105.0, 170.0, 245.0, 315.0],
                [0.0, -4.5, -11.0, -15.0, -19.5],
                -0.5,
            ),
            VowelClass::Er => (
                [490.0, 1350.0, 1690.0, 3300.0, 4250.0],
                [75.0, 100.0, 140.0, 230.0, 300.0],
                [0.0, -5.0, -7.5, -14.5, -19.0],
                0.0,
            ),
        };
        let mut bands = [FormantBandSpec::default(); MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            bands[i] = FormantBandSpec::new(freqs[i], bws[i], gains[i]);
            i += 1;
        }
        Self {
            class,
            bands,
            active_bands: MAX_BANDS,
            spectral_tilt_db: tilt,
        }
    }

    pub fn validate(&self, sample_rate: f64) -> Result<(), FormantVowelError> {
        if self.active_bands == 0 || self.active_bands > MAX_BANDS {
            return Err(FormantVowelError::InvalidBandCount {
                value: self.active_bands,
            });
        }
        if !is_finite_f64(self.spectral_tilt_db)
            || self.spectral_tilt_db < MIN_TILT_DB
            || self.spectral_tilt_db > MAX_TILT_DB
        {
            return Err(FormantVowelError::InvalidTiltDb {
                value: self.spectral_tilt_db,
            });
        }
        let mut i = 0;
        while i < self.active_bands {
            self.bands[i].validate(i, sample_rate)?;
            i += 1;
        }
        Ok(())
    }

    pub fn scaled_for_register(&self, register: VoiceRegister, sample_rate: f64) -> Self {
        let f_scale = register.frequency_scale();
        let b_scale = register.bandwidth_scale();
        let nyquist_guard = min_f64(MAX_FORMANT_HZ, sample_rate * 0.45);
        let mut out = *self;
        let mut i = 0;
        while i < MAX_BANDS {
            out.bands[i].freq_hz = clamp_f64(
                self.bands[i].freq_hz * f_scale,
                MIN_FORMANT_HZ,
                nyquist_guard,
            );
            out.bands[i].bandwidth_hz = clamp_f64(
                self.bands[i].bandwidth_hz * b_scale,
                MIN_BANDWIDTH_HZ,
                MAX_BANDWIDTH_HZ,
            );
            i += 1;
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VowelTable {
    slots: [VowelDefinition; MAX_VOWEL_SLOTS],
}

impl VowelTable {
    pub fn default_table() -> Self {
        Self {
            slots: [
                VowelDefinition::from_acoustic_preset(VowelClass::Ah),
                VowelDefinition::from_acoustic_preset(VowelClass::Eh),
                VowelDefinition::from_acoustic_preset(VowelClass::Ee),
                VowelDefinition::from_acoustic_preset(VowelClass::Oh),
                VowelDefinition::from_acoustic_preset(VowelClass::Oo),
                VowelDefinition::from_acoustic_preset(VowelClass::Ae),
                VowelDefinition::from_acoustic_preset(VowelClass::Uh),
                VowelDefinition::from_acoustic_preset(VowelClass::Er),
            ],
        }
    }

    pub fn for_register(register: VoiceRegister, sample_rate: f64) -> Self {
        let base = Self::default_table();
        let mut slots = base.slots;
        let mut i = 0;
        while i < MAX_VOWEL_SLOTS {
            slots[i] = base.slots[i].scaled_for_register(register, sample_rate);
            i += 1;
        }
        Self { slots }
    }

    pub fn get(&self, index: usize) -> Result<&VowelDefinition, FormantVowelError> {
        self.slots
            .get(index)
            .ok_or(FormantVowelError::InvalidVowelId { index })
    }

    pub fn set(
        &mut self,
        index: usize,
        definition: VowelDefinition,
        sample_rate: f64,
    ) -> Result<(), FormantVowelError> {
        if index >= MAX_VOWEL_SLOTS {
            return Err(FormantVowelError::InvalidVowelId { index });
        }
        definition.validate(sample_rate)?;
        self.slots[index] = definition;
        Ok(())
    }

    pub fn slot_count(&self) -> usize {
        MAX_VOWEL_SLOTS
    }
}

impl Default for VowelTable {
    fn default() -> Self {
        Self::default_table()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn bandpass_constant_gain(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_freq = clamp_f64(freq_hz, MIN_FORMANT_HZ, safe_sr * 0.45);
        let safe_q = clamp_f64(q, 0.25, 80.0);
        let w0 = TAU_F64 * safe_freq / safe_sr;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (safe_q * alpha) * inv_a0,
            b1: 0.0,
            b2: (-safe_q * alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn bandpass_constant_peak(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_freq = clamp_f64(freq_hz, MIN_FORMANT_HZ, safe_sr * 0.45);
        let safe_q = clamp_f64(q, 0.25, 80.0);
        let w0 = TAU_F64 * safe_freq / safe_sr;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_freq = clamp_f64(freq_hz, 15.0, safe_sr * 0.4);
        let safe_q = clamp_f64(q, 0.5, 4.0);
        let w0 = TAU_F64 * safe_freq / safe_sr;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half_cos = (1.0 + cos_w) * 0.5;
        Self {
            b0: half_cos * inv_a0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: half_cos * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn complex_response(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let w = TAU_F64 * clamp_f64(freq_hz, 0.0, sample_rate * 0.5) / sample_rate;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let den_mag2 = max_f64(den_re * den_re + den_im * den_im, 1.0e-18);
        let re = (num_re * den_re + num_im * den_im) / den_mag2;
        let im = (num_im * den_re - num_re * den_im) / den_mag2;
        (re, im)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    pub fn process(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * input + self.z1;
        self.z1 = flush_denormal(c.b1 * input - c.a1 * y + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * y);
        flush_denormal(y)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfCoeffs {
    pub g: f64,
    pub k: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
}

impl SvfCoeffs {
    pub fn bandpass(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_freq = clamp_f64(freq_hz, MIN_FORMANT_HZ, safe_sr * 0.45);
        let safe_q = clamp_f64(q, 0.25, 80.0);
        let g = tan_f64(PI_F64 * safe_freq / safe_sr);
        let k = 1.0 / safe_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { g, k, a1, a2, a3 }
    }

    pub fn complex_response_bp(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let w = PI_F64 * clamp_f64(freq_hz, 0.0, sample_rate * 0.5) / sample_rate;
        let s = tan_f64(w);
        let num_im = self.g * s;
        let den_re = self.g * self.g - s * s;
        let den_im = self.k * self.g * s;
        let den_mag2 = max_f64(den_re * den_re + den_im * den_im, 1.0e-18);
        let re = (num_im * den_im) / den_mag2;
        let im = (num_im * den_re) / den_mag2;
        (re, im)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfState {
    #[inline]
    pub fn process_bp(&mut self, input: f64, c: &SvfCoeffs) -> f64 {
        let v3 = input - self.ic2eq;
        let v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        flush_denormal(v1 * c.k)
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResonatorCoeffs {
    pub a1: f64,
    pub a2: f64,
    pub gain: f64,
}

impl ResonatorCoeffs {
    pub fn new(freq_hz: f64, bandwidth_hz: f64, sample_rate: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_freq = clamp_f64(freq_hz, MIN_FORMANT_HZ, safe_sr * 0.45);
        let safe_bw = clamp_f64(bandwidth_hz, MIN_BANDWIDTH_HZ, MAX_BANDWIDTH_HZ);
        let r = exp_f64(-PI_F64 * safe_bw / safe_sr);
        let theta = TAU_F64 * safe_freq / safe_sr;
        let c = cos_f64(theta);
        let a1 = 2.0 * r * c;
        let a2 = -(r * r);
        let gain = 1.0 - a1 - a2;
        Self { a1, a2, gain }
    }

    pub fn complex_response(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let w = TAU_F64 * clamp_f64(freq_hz, 0.0, sample_rate * 0.5) / sample_rate;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let den_re = 1.0 - self.a1 * c1 - self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag2 = max_f64(den_re * den_re + den_im * den_im, 1.0e-18);
        let re = (self.gain * den_re) / den_mag2;
        let im = (-self.gain * den_im) / den_mag2;
        (re, im)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResonatorState {
    y1: f64,
    y2: f64,
}

impl ResonatorState {
    #[inline]
    pub fn process(&mut self, input: f64, c: &ResonatorCoeffs) -> f64 {
        let y = c.gain * input + c.a1 * self.y1 + c.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = flush_denormal(y);
        self.y1
    }

    pub fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    pub fn new(initial: f64, smooth_ms: f64, sample_rate: f64) -> Self {
        let coeff = Self::compute_coeff(smooth_ms, sample_rate);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn compute_coeff(smooth_ms: f64, sample_rate: f64) -> f64 {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_ms = clamp_f64(smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS);
        if safe_ms <= 0.001 {
            0.0
        } else {
            let tau_samples = safe_ms * 0.001 * safe_sr;
            exp_f64(-1.0 / max_f64(tau_samples, 1.0))
        }
    }

    pub fn reconfigure(&mut self, smooth_ms: f64, sample_rate: f64) {
        self.coeff = Self::compute_coeff(smooth_ms, sample_rate);
    }

    #[inline]
    pub fn set_target(&mut self, target: f64) {
        if is_finite_f64(target) {
            self.target = target;
        }
    }

    pub fn snap(&mut self, value: f64) {
        if is_finite_f64(value) {
            self.current = value;
            self.target = value;
        }
    }

    #[inline]
    pub fn next(&mut self) -> f64 {
        if self.coeff <= 0.0 {
            self.current = self.target;
        } else {
            self.current = self.target + self.coeff * (self.current - self.target);
            if abs_f64(self.current - self.target) < 1.0e-9 {
                self.current = self.target;
            }
        }
        self.current
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn is_settled(&self) -> bool {
        abs_f64(self.current - self.target) < 1.0e-7
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelBandUnit {
    biquad: BiquadCoeffs,
    biquad_state: BiquadState,
    svf: SvfCoeffs,
    svf_state: SvfState,
    resonator: ResonatorCoeffs,
    resonator_state: ResonatorState,
    freq_hz: f64,
    bandwidth_hz: f64,
    gain_linear: f64,
    phase_sign: f64,
    enabled: bool,
    solo: bool,
    muted: bool,
    energy_env: f64,
    peak_env: f64,
}

impl ParallelBandUnit {
    pub fn new(spec: FormantBandSpec, sample_rate: f64, topology: FilterTopology) -> Self {
        let mut unit = Self {
            biquad: BiquadCoeffs::bypass(),
            biquad_state: BiquadState::default(),
            svf: SvfCoeffs::bandpass(spec.freq_hz, spec.q_factor(), sample_rate),
            svf_state: SvfState::default(),
            resonator: ResonatorCoeffs::new(spec.freq_hz, spec.bandwidth_hz, sample_rate),
            resonator_state: ResonatorState::default(),
            freq_hz: spec.freq_hz,
            bandwidth_hz: spec.bandwidth_hz,
            gain_linear: db_to_linear(spec.gain_db),
            phase_sign: if spec.phase_invert { -1.0 } else { 1.0 },
            enabled: spec.enabled,
            solo: false,
            muted: false,
            energy_env: 0.0,
            peak_env: 0.0,
        };
        unit.update_coeffs(spec, sample_rate, topology);
        unit
    }

    pub fn update_coeffs(
        &mut self,
        spec: FormantBandSpec,
        sample_rate: f64,
        topology: FilterTopology,
    ) {
        self.freq_hz = clamp_f64(
            spec.freq_hz,
            MIN_FORMANT_HZ,
            min_f64(MAX_FORMANT_HZ, sample_rate * 0.45),
        );
        self.bandwidth_hz = clamp_f64(spec.bandwidth_hz, MIN_BANDWIDTH_HZ, MAX_BANDWIDTH_HZ);
        let q = clamp_f64(self.freq_hz / self.bandwidth_hz, 0.25, 80.0);
        self.gain_linear = db_to_linear(spec.gain_db);
        self.phase_sign = if spec.phase_invert { -1.0 } else { 1.0 };
        self.enabled = spec.enabled;
        match topology {
            FilterTopology::ConstantGainBiquad => {
                self.biquad = BiquadCoeffs::bandpass_constant_gain(self.freq_hz, q, sample_rate);
            }
            FilterTopology::ConstantPeakBiquad => {
                self.biquad = BiquadCoeffs::bandpass_constant_peak(self.freq_hz, q, sample_rate);
            }
            FilterTopology::StateVariableBandpass => {
                self.svf = SvfCoeffs::bandpass(self.freq_hz, q, sample_rate);
            }
            FilterTopology::ParallelResonator => {
                self.resonator = ResonatorCoeffs::new(self.freq_hz, self.bandwidth_hz, sample_rate);
            }
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64, topology: FilterTopology, any_solo: bool) -> f64 {
        if !self.enabled || self.muted || (any_solo && !self.solo) {
            return 0.0;
        }
        let raw = match topology {
            FilterTopology::ConstantGainBiquad | FilterTopology::ConstantPeakBiquad => {
                self.biquad_state.process(input, &self.biquad)
            }
            FilterTopology::StateVariableBandpass => self.svf_state.process_bp(input, &self.svf),
            FilterTopology::ParallelResonator => {
                self.resonator_state.process(input, &self.resonator)
            }
        };
        let out = raw * self.gain_linear * self.phase_sign;
        let sq = out * out;
        self.energy_env = flush_denormal(self.energy_env * 0.995 + sq * 0.005);
        let mag = abs_f64(out);
        if mag > self.peak_env {
            self.peak_env = mag;
        } else {
            self.peak_env = flush_denormal(self.peak_env * 0.9992);
        }
        out
    }

    pub fn complex_response(
        &self,
        freq_hz: f64,
        sample_rate: f64,
        topology: FilterTopology,
    ) -> (f64, f64) {
        if !self.enabled || self.muted {
            return (0.0, 0.0);
        }
        let (re, im) = match topology {
            FilterTopology::ConstantGainBiquad | FilterTopology::ConstantPeakBiquad => {
                self.biquad.complex_response(freq_hz, sample_rate)
            }
            FilterTopology::StateVariableBandpass => {
                self.svf.complex_response_bp(freq_hz, sample_rate)
            }
            FilterTopology::ParallelResonator => {
                self.resonator.complex_response(freq_hz, sample_rate)
            }
        };
        let scale = self.gain_linear * self.phase_sign;
        (re * scale, im * scale)
    }

    pub fn reset(&mut self) {
        self.biquad_state.reset();
        self.svf_state.reset();
        self.resonator_state.reset();
        self.energy_env = 0.0;
        self.peak_env = 0.0;
    }

    pub fn rms_db(&self) -> f64 {
        linear_to_db(sqrt_f64(self.energy_env))
    }

    pub fn peak_db(&self) -> f64 {
        linear_to_db(self.peak_env)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParallelBandBank {
    units: [ParallelBandUnit; MAX_BANDS],
    active_bands: usize,
    topology: FilterTopology,
    sample_rate: f64,
    norm_factor: f64,
}

impl ParallelBandBank {
    pub fn new(sample_rate: f64, topology: FilterTopology) -> Self {
        let vowel = VowelDefinition::from_acoustic_preset(VowelClass::Ah);
        let units = [
            ParallelBandUnit::new(vowel.bands[0], sample_rate, topology),
            ParallelBandUnit::new(vowel.bands[1], sample_rate, topology),
            ParallelBandUnit::new(vowel.bands[2], sample_rate, topology),
            ParallelBandUnit::new(vowel.bands[3], sample_rate, topology),
            ParallelBandUnit::new(vowel.bands[4], sample_rate, topology),
        ];
        Self {
            units,
            active_bands: MAX_BANDS,
            topology,
            sample_rate,
            norm_factor: 1.0 / sqrt_f64(MAX_BANDS as f64),
        }
    }

    pub fn set_active_bands(&mut self, count: usize) -> Result<(), FormantVowelError> {
        if count == 0 || count > MAX_BANDS {
            return Err(FormantVowelError::InvalidBandCount { value: count });
        }
        self.active_bands = count;
        self.norm_factor = 1.0 / sqrt_f64(count as f64);
        Ok(())
    }

    pub fn set_topology(&mut self, topology: FilterTopology) {
        self.topology = topology;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
    }

    pub fn set_band_mute(&mut self, index: usize, muted: bool) -> Result<(), FormantVowelError> {
        if index >= MAX_BANDS {
            return Err(FormantVowelError::InvalidBandIndex {
                index,
                count: MAX_BANDS,
            });
        }
        self.units[index].muted = muted;
        Ok(())
    }

    pub fn set_band_solo(&mut self, index: usize, solo: bool) -> Result<(), FormantVowelError> {
        if index >= MAX_BANDS {
            return Err(FormantVowelError::InvalidBandIndex {
                index,
                count: MAX_BANDS,
            });
        }
        self.units[index].solo = solo;
        Ok(())
    }

    pub fn update_from_specs(&mut self, specs: &[FormantBandSpec; MAX_BANDS]) {
        let mut i = 0;
        while i < self.active_bands {
            self.units[i].update_coeffs(specs[i], self.sample_rate, self.topology);
            i += 1;
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let mut any_solo = false;
        let mut i = 0;
        while i < self.active_bands {
            if self.units[i].solo {
                any_solo = true;
                break;
            }
            i += 1;
        }
        let mut sum = 0.0;
        let mut j = 0;
        while j < self.active_bands {
            sum += self.units[j].process(input, self.topology, any_solo);
            j += 1;
        }
        sum * self.norm_factor
    }

    pub fn composite_response_db(&self, freq_hz: f64) -> f64 {
        let mut re_sum = 0.0;
        let mut im_sum = 0.0;
        let mut i = 0;
        while i < self.active_bands {
            let (re, im) = self.units[i].complex_response(freq_hz, self.sample_rate, self.topology);
            re_sum += re;
            im_sum += im;
            i += 1;
        }
        let mag = sqrt_f64(re_sum * re_sum + im_sum * im_sum) * self.norm_factor;
        linear_to_db(mag)
    }

    pub fn composite_phase_rad(&self, freq_hz: f64) -> f64 {
        let mut re_sum = 0.0;
        let mut im_sum = 0.0;
        let mut i = 0;
        while i < self.active_bands {
            let (re, im) = self.units[i].complex_response(freq_hz, self.sample_rate, self.topology);
            re_sum += re;
            im_sum += im;
            i += 1;
        }
        if abs_f64(re_sum) < 1.0e-12 && abs_f64(im_sum) < 1.0e-12 {
            0.0
        } else {
            atan2_approx_f64(im_sum, re_sum)
        }
    }

    pub fn band_meter(&self, index: usize) -> Option<BandMeterSnapshot> {
        if index >= self.active_bands {
            return None;
        }
        let u = &self.units[index];
        Some(BandMeterSnapshot {
            freq_hz: u.freq_hz,
            bandwidth_hz: u.bandwidth_hz,
            rms_db: u.rms_db(),
            peak_db: u.peak_db(),
            muted: u.muted,
            solo: u.solo,
        })
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_BANDS {
            self.units[i].reset();
            i += 1;
        }
    }
}

fn atan2_approx_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_approx_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_approx_f64(y / x) + PI_F64
    } else if x < 0.0 && y < 0.0 {
        atan_approx_f64(y / x) - PI_F64
    } else if y > 0.0 {
        HALF_PI_F64
    } else if y < 0.0 {
        -HALF_PI_F64
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltFilter {
    state: f64,
    coeff: f64,
    tilt_db: f64,
}

impl TiltFilter {
    pub fn new(sample_rate: f64, pivot_hz: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_pivot = clamp_f64(pivot_hz, 200.0, safe_sr * 0.25);
        let coeff = exp_f64(-TAU_F64 * safe_pivot / safe_sr);
        Self {
            state: 0.0,
            coeff,
            tilt_db: 0.0,
        }
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) {
        self.tilt_db = clamp_f64(tilt_db, MIN_TILT_DB, MAX_TILT_DB);
    }

    pub fn reconfigure(&mut self, sample_rate: f64, pivot_hz: f64) {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_pivot = clamp_f64(pivot_hz, 200.0, safe_sr * 0.25);
        self.coeff = exp_f64(-TAU_F64 * safe_pivot / safe_sr);
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let lp = flush_denormal(input * (1.0 - self.coeff) + self.state * self.coeff);
        self.state = lp;
        if abs_f64(self.tilt_db) < 0.01 {
            return input;
        }
        let hp = input - lp;
        let low_gain = db_to_linear(-self.tilt_db * 0.5);
        let high_gain = db_to_linear(self.tilt_db * 0.5);
        flush_denormal(lp * low_gain + hp * high_gain)
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphPoint2D {
    pub x: f64,
    pub y: f64,
    pub vowel_index: usize,
    pub weight: f64,
}

impl MorphPoint2D {
    pub fn new(x: f64, y: f64, vowel_index: usize, weight: f64) -> Self {
        Self {
            x: clamp_f64(x, 0.0, 1.0),
            y: clamp_f64(y, 0.0, 1.0),
            vowel_index: if vowel_index < MAX_VOWEL_SLOTS {
                vowel_index
            } else {
                0
            },
            weight: max_f64(weight, 0.01),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphKeyframe {
    pub position: f64,
    pub vowel_a: usize,
    pub vowel_b: usize,
    pub blend: f64,
    pub shift_semitones: f64,
    pub q_scale: f64,
}

impl MorphKeyframe {
    pub fn new(
        position: f64,
        vowel_a: usize,
        vowel_b: usize,
        blend: f64,
        shift_semitones: f64,
        q_scale: f64,
    ) -> Self {
        Self {
            position: clamp_f64(position, 0.0, 1.0),
            vowel_a: if vowel_a < MAX_VOWEL_SLOTS {
                vowel_a
            } else {
                0
            },
            vowel_b: if vowel_b < MAX_VOWEL_SLOTS {
                vowel_b
            } else {
                0
            },
            blend: clamp_f64(blend, 0.0, 1.0),
            shift_semitones: clamp_f64(shift_semitones, MIN_SHIFT_SEMITONES, MAX_SHIFT_SEMITONES),
            q_scale: clamp_f64(q_scale, MIN_Q_SCALE, MAX_Q_SCALE),
        }
    }
}

impl Default for MorphKeyframe {
    fn default() -> Self {
        Self::new(0.0, 0, 1, 0.0, 0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphTrajectory {
    frames: [MorphKeyframe; MAX_MORPH_POINTS],
    len: usize,
}

impl MorphTrajectory {
    pub fn default_loop() -> Self {
        let mut frames = [MorphKeyframe::default(); MAX_MORPH_POINTS];
        frames[0] = MorphKeyframe::new(0.0, 0, 1, 0.0, 0.0, 1.0);
        frames[1] = MorphKeyframe::new(0.25, 1, 2, 0.5, 0.0, 1.15);
        frames[2] = MorphKeyframe::new(0.5, 2, 3, 0.5, 0.0, 1.0);
        frames[3] = MorphKeyframe::new(0.75, 3, 4, 0.5, 0.0, 0.9);
        frames[4] = MorphKeyframe::new(1.0, 4, 0, 0.0, 0.0, 1.0);
        Self { frames, len: 5 }
    }

    pub fn from_slice(input: &[MorphKeyframe]) -> Result<Self, FormantVowelError> {
        if input.len() < 2 || input.len() > MAX_MORPH_POINTS {
            return Err(FormantVowelError::InvalidTrajectoryLength { value: input.len() });
        }
        let mut frames = [MorphKeyframe::default(); MAX_MORPH_POINTS];
        let mut i = 0;
        while i < input.len() {
            frames[i] = input[i];
            i += 1;
        }
        Ok(Self {
            frames,
            len: input.len(),
        })
    }

    pub fn evaluate(&self, phase: f64) -> MorphKeyframe {
        let p = clamp_f64(phase, 0.0, 1.0);
        if self.len == 0 {
            return MorphKeyframe::default();
        }
        if self.len == 1 {
            return self.frames[0];
        }
        let mut idx = 0;
        while idx + 1 < self.len && self.frames[idx + 1].position < p {
            idx += 1;
        }
        if idx + 1 >= self.len {
            return self.frames[self.len - 1];
        }
        let a = self.frames[idx];
        let b = self.frames[idx + 1];
        let span = max_f64(b.position - a.position, 1.0e-6);
        let t = smoothstep_f64((p - a.position) / span);
        MorphKeyframe {
            position: p,
            vowel_a: a.vowel_a,
            vowel_b: b.vowel_a,
            blend: t,
            shift_semitones: lerp_f64(a.shift_semitones, b.shift_semitones, t),
            q_scale: lerp_f64(a.q_scale, b.q_scale, t),
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorphLfo {
    phase: f64,
    rate_hz: f64,
    depth: f64,
    shape: LfoShape,
    sample_rate: f64,
    rng_state: u64,
    prev_rand: f64,
    next_rand: f64,
}

impl MorphLfo {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            phase: 0.0,
            rate_hz: 0.5,
            depth: 0.0,
            shape: LfoShape::Sine,
            sample_rate: clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE),
            rng_state: 0x517c_c1b7_2722_0a95,
            prev_rand: 0.0,
            next_rand: 0.25,
        }
    }

    pub fn set_rate_hz(&mut self, rate_hz: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(rate_hz) || rate_hz < MIN_LFO_RATE_HZ || rate_hz > MAX_LFO_RATE_HZ {
            return Err(FormantVowelError::InvalidLfoRate { value: rate_hz });
        }
        self.rate_hz = rate_hz;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) {
        self.depth = clamp_f64(depth, 0.0, 1.0);
    }

    pub fn set_shape(&mut self, shape: LfoShape) {
        self.shape = shape;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.rng_state = 0x517c_c1b7_2722_0a95;
        self.prev_rand = 0.0;
        self.next_rand = 0.25;
    }

    fn step_rng(&mut self) -> f64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let shifted = (self.rng_state >> 33) as u32;
        (shifted as f64 / 2_147_483_648.0) - 1.0
    }

    #[inline]
    pub fn next(&mut self) -> f64 {
        let p = self.phase;
        let raw = match self.shape {
            LfoShape::Sine => sin_f64(p * TAU_F64),
            LfoShape::Triangle => {
                if p < 0.25 {
                    p * 4.0
                } else if p < 0.75 {
                    2.0 - p * 4.0
                } else {
                    p * 4.0 - 4.0
                }
            }
            LfoShape::SawUp => p * 2.0 - 1.0,
            LfoShape::SawDown => 1.0 - p * 2.0,
            LfoShape::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::SmoothRandom => lerp_f64(self.prev_rand, self.next_rand, smoothstep_f64(p)),
        };
        let inc = self.rate_hz / self.sample_rate;
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= floor_f64(self.phase);
            self.prev_rand = self.next_rand;
            self.next_rand = self.step_rng();
        }
        raw * self.depth
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VowelMorpher {
    mode: MorphMode,
    curve: MorphCurve,
    pad_points: [MorphPoint2D; 4],
    trajectory: MorphTrajectory,
}

impl VowelMorpher {
    pub fn new() -> Self {
        Self {
            mode: MorphMode::Linear1D,
            curve: MorphCurve::LogFrequency,
            pad_points: [
                MorphPoint2D::new(0.0, 0.0, 0, 1.0),
                MorphPoint2D::new(1.0, 0.0, 1, 1.0),
                MorphPoint2D::new(0.0, 1.0, 3, 1.0),
                MorphPoint2D::new(1.0, 1.0, 2, 1.0),
            ],
            trajectory: MorphTrajectory::default_loop(),
        }
    }

    pub fn set_mode(&mut self, mode: MorphMode) {
        self.mode = mode;
    }

    pub fn set_curve(&mut self, curve: MorphCurve) {
        self.curve = curve;
    }

    pub fn set_pad_point(
        &mut self,
        corner: usize,
        point: MorphPoint2D,
    ) -> Result<(), FormantVowelError> {
        if corner >= 4 {
            return Err(FormantVowelError::InvalidVowelId { index: corner });
        }
        self.pad_points[corner] = point;
        Ok(())
    }

    pub fn set_trajectory(&mut self, trajectory: MorphTrajectory) {
        self.trajectory = trajectory;
    }

    fn apply_curve(&self, t: f64) -> f64 {
        let c = clamp_f64(t, 0.0, 1.0);
        match self.curve {
            MorphCurve::Linear => c,
            MorphCurve::LogFrequency => c,
            MorphCurve::SmoothStep => smoothstep_f64(c),
            MorphCurve::SCurve => s_curve_f64(c),
        }
    }

    fn interp_freq(&self, a: f64, b: f64, t: f64) -> f64 {
        let curved = self.apply_curve(t);
        if matches!(self.curve, MorphCurve::LogFrequency) {
            log_lerp_f64(a, b, curved)
        } else {
            lerp_f64(a, b, curved)
        }
    }

    pub fn interpolate_pair(
        &self,
        a: &VowelDefinition,
        b: &VowelDefinition,
        t: f64,
    ) -> [FormantBandSpec; MAX_BANDS] {
        let u = clamp_f64(t, 0.0, 1.0);
        let mut out = [FormantBandSpec::default(); MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = FormantBandSpec {
                freq_hz: self.interp_freq(a.bands[i].freq_hz, b.bands[i].freq_hz, u),
                bandwidth_hz: self.interp_freq(a.bands[i].bandwidth_hz, b.bands[i].bandwidth_hz, u),
                gain_db: lerp_f64(a.bands[i].gain_db, b.bands[i].gain_db, u),
                enabled: a.bands[i].enabled || b.bands[i].enabled,
                phase_invert: if u < 0.5 {
                    a.bands[i].phase_invert
                } else {
                    b.bands[i].phase_invert
                },
            };
            i += 1;
        }
        out
    }

    pub fn evaluate_1d(&self, table: &VowelTable, pos: f64) -> [FormantBandSpec; MAX_BANDS] {
        let max_idx = (MAX_VOWEL_SLOTS - 1) as f64;
        let clamped = clamp_f64(pos, 0.0, max_idx);
        let idx0 = floor_f64(clamped) as usize;
        let idx1 = if idx0 + 1 < MAX_VOWEL_SLOTS {
            idx0 + 1
        } else {
            idx0
        };
        let frac = clamped - (idx0 as f64);
        let a = match table.get(idx0) {
            Ok(v) => v,
            Err(_) => return VowelDefinition::from_acoustic_preset(VowelClass::Ah).bands,
        };
        let b = match table.get(idx1) {
            Ok(v) => v,
            Err(_) => a,
        };
        if !matches!(self.mode, MorphMode::CubicSpline1D) {
            return self.interpolate_pair(a, b, frac);
        }
        let idx_prev = if idx0 > 0 { idx0 - 1 } else { 0 };
        let idx_next = if idx1 + 1 < MAX_VOWEL_SLOTS {
            idx1 + 1
        } else {
            idx1
        };
        let p0 = match table.get(idx_prev) {
            Ok(v) => v,
            Err(_) => a,
        };
        let p3 = match table.get(idx_next) {
            Ok(v) => v,
            Err(_) => b,
        };
        let mut out = [FormantBandSpec::default(); MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            let freq_hz = clamp_f64(
                cubic_hermite_f64(
                    p0.bands[i].freq_hz,
                    a.bands[i].freq_hz,
                    b.bands[i].freq_hz,
                    p3.bands[i].freq_hz,
                    frac,
                ),
                MIN_FORMANT_HZ,
                MAX_FORMANT_HZ,
            );
            let bw_hz = clamp_f64(
                cubic_hermite_f64(
                    p0.bands[i].bandwidth_hz,
                    a.bands[i].bandwidth_hz,
                    b.bands[i].bandwidth_hz,
                    p3.bands[i].bandwidth_hz,
                    frac,
                ),
                MIN_BANDWIDTH_HZ,
                MAX_BANDWIDTH_HZ,
            );
            let gain_db = clamp_f64(
                cubic_hermite_f64(
                    p0.bands[i].gain_db,
                    a.bands[i].gain_db,
                    b.bands[i].gain_db,
                    p3.bands[i].gain_db,
                    frac,
                ),
                MIN_GAIN_DB,
                MAX_GAIN_DB,
            );
            out[i] = FormantBandSpec::new(freq_hz, bw_hz, gain_db);
            i += 1;
        }
        out
    }

    pub fn evaluate_2d(&self, table: &VowelTable, x: f64, y: f64) -> [FormantBandSpec; MAX_BANDS] {
        let cx = clamp_f64(x, 0.0, 1.0);
        let cy = clamp_f64(y, 0.0, 1.0);
        if matches!(self.mode, MorphMode::RadialWeight) {
            return self.evaluate_radial(table, cx, cy);
        }
        let v00 = match table.get(self.pad_points[0].vowel_index) {
            Ok(v) => v,
            Err(_) => return VowelDefinition::from_acoustic_preset(VowelClass::Ah).bands,
        };
        let v10 = match table.get(self.pad_points[1].vowel_index) {
            Ok(v) => v,
            Err(_) => v00,
        };
        let v01 = match table.get(self.pad_points[2].vowel_index) {
            Ok(v) => v,
            Err(_) => v00,
        };
        let v11 = match table.get(self.pad_points[3].vowel_index) {
            Ok(v) => v,
            Err(_) => v10,
        };
        let bottom = self.interpolate_pair(v00, v10, cx);
        let top = self.interpolate_pair(v01, v11, cx);
        let mut out = [FormantBandSpec::default(); MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = FormantBandSpec {
                freq_hz: self.interp_freq(bottom[i].freq_hz, top[i].freq_hz, cy),
                bandwidth_hz: self.interp_freq(bottom[i].bandwidth_hz, top[i].bandwidth_hz, cy),
                gain_db: lerp_f64(bottom[i].gain_db, top[i].gain_db, cy),
                enabled: bottom[i].enabled || top[i].enabled,
                phase_invert: if cy < 0.5 {
                    bottom[i].phase_invert
                } else {
                    top[i].phase_invert
                },
            };
            i += 1;
        }
        out
    }

    fn evaluate_radial(&self, table: &VowelTable, x: f64, y: f64) -> [FormantBandSpec; MAX_BANDS] {
        let mut weights = [0.0_f64; 4];
        let mut w_sum = 0.0_f64;
        let mut k = 0;
        while k < 4 {
            let dx = x - self.pad_points[k].x;
            let dy = y - self.pad_points[k].y;
            let dist2 = dx * dx + dy * dy + 0.0025;
            let w = self.pad_points[k].weight / dist2;
            weights[k] = w;
            w_sum += w;
            k += 1;
        }
        let inv_sum = if w_sum > 1.0e-12 { 1.0 / w_sum } else { 0.25 };
        let mut out = [FormantBandSpec::default(); MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            let mut log_f = 0.0;
            let mut log_bw = 0.0;
            let mut g_db = 0.0;
            let mut p = 0;
            while p < 4 {
                let vn = match table.get(self.pad_points[p].vowel_index) {
                    Ok(v) => v,
                    Err(_) => {
                        p += 1;
                        continue;
                    }
                };
                let wn = weights[p] * inv_sum;
                log_f += ln_f64(max_f64(vn.bands[i].freq_hz, MIN_FORMANT_HZ)) * wn;
                log_bw += ln_f64(max_f64(vn.bands[i].bandwidth_hz, MIN_BANDWIDTH_HZ)) * wn;
                g_db += vn.bands[i].gain_db * wn;
                p += 1;
            }
            out[i] = FormantBandSpec::new(
                clamp_f64(exp_f64(log_f), MIN_FORMANT_HZ, MAX_FORMANT_HZ),
                clamp_f64(exp_f64(log_bw), MIN_BANDWIDTH_HZ, MAX_BANDWIDTH_HZ),
                clamp_f64(g_db, MIN_GAIN_DB, MAX_GAIN_DB),
            );
            i += 1;
        }
        out
    }

    pub fn evaluate_trajectory(
        &self,
        table: &VowelTable,
        phase: f64,
    ) -> ([FormantBandSpec; MAX_BANDS], f64, f64) {
        let kf = self.trajectory.evaluate(phase);
        let a = match table.get(kf.vowel_a) {
            Ok(v) => v,
            Err(_) => {
                return (
                    VowelDefinition::from_acoustic_preset(VowelClass::Ah).bands,
                    kf.shift_semitones,
                    kf.q_scale,
                );
            }
        };
        let b = match table.get(kf.vowel_b) {
            Ok(v) => v,
            Err(_) => a,
        };
        (
            self.interpolate_pair(a, b, kf.blend),
            kf.shift_semitones,
            kf.q_scale,
        )
    }

    pub fn mode(&self) -> MorphMode {
        self.mode
    }

    pub fn curve(&self) -> MorphCurve {
        self.curve
    }
}

impl Default for VowelMorpher {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationParam {
    Morph1D,
    MorphX,
    MorphY,
    FormantShift,
    QScale,
    DryWet,
    Drive,
    StereoSpread,
    TiltDb,
    OutputGainDb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationEvent {
    pub frame_offset: usize,
    pub param: AutomationParam,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomationQueue {
    events: [AutomationEvent; MAX_AUTOMATION_EVENTS],
    len: usize,
}

impl AutomationQueue {
    pub fn new() -> Self {
        let empty = AutomationEvent {
            frame_offset: 0,
            param: AutomationParam::Morph1D,
            value: 0.0,
        };
        Self {
            events: [empty; MAX_AUTOMATION_EVENTS],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(
        &mut self,
        event: AutomationEvent,
        block_len: usize,
    ) -> Result<(), FormantVowelError> {
        if self.len >= MAX_AUTOMATION_EVENTS {
            return Err(FormantVowelError::AutomationQueueFull {
                capacity: MAX_AUTOMATION_EVENTS,
            });
        }
        if event.frame_offset >= block_len {
            return Err(FormantVowelError::InvalidAutomationTimestamp {
                frame: event.frame_offset,
                max_frame: block_len,
            });
        }
        if !is_finite_f64(event.value) {
            return Err(FormantVowelError::NonFiniteParameter { name_code: 1 });
        }
        let mut insert_at = self.len;
        let mut i = 0;
        while i < self.len {
            if self.events[i].frame_offset > event.frame_offset {
                insert_at = i;
                break;
            }
            i += 1;
        }
        let mut j = self.len;
        while j > insert_at {
            self.events[j] = self.events[j - 1];
            j -= 1;
        }
        self.events[insert_at] = event;
        self.len += 1;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn event_at(&self, index: usize) -> Option<AutomationEvent> {
        if index < self.len {
            Some(self.events[index])
        } else {
            None
        }
    }
}

impl Default for AutomationQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandMeterSnapshot {
    pub freq_hz: f64,
    pub bandwidth_hz: f64,
    pub rms_db: f64,
    pub peak_db: f64,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineMeterSnapshot {
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub crest_factor_db: f64,
    pub dc_offset_est: f64,
    pub overload: bool,
    pub active_morph_x: f64,
    pub active_morph_y: f64,
    pub active_freqs_hz: [f64; MAX_BANDS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantPreset {
    pub name_zh: &'static str,
    pub register: VoiceRegister,
    pub topology: FilterTopology,
    pub morph_mode: MorphMode,
    pub morph_1d: f64,
    pub morph_x: f64,
    pub morph_y: f64,
    pub formant_shift_semitones: f64,
    pub q_scale: f64,
    pub tilt_db: f64,
    pub drive: f64,
    pub clip_mode: SoftClipMode,
    pub stereo_spread_semitones: f64,
    pub dry_wet: f64,
    pub output_gain_db: f64,
    pub lfo_rate_hz: f64,
    pub lfo_depth: f64,
}

impl FormantPreset {
    pub fn factory(index: usize) -> Result<Self, FormantVowelError> {
        let preset = match index {
            0 => Self {
                name_zh: "经典元音扫频",
                register: VoiceRegister::Tenor,
                topology: FilterTopology::ConstantGainBiquad,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 0.0,
                morph_x: 0.0,
                morph_y: 0.0,
                formant_shift_semitones: 0.0,
                q_scale: 1.0,
                tilt_db: 0.0,
                drive: 0.0,
                clip_mode: SoftClipMode::None,
                stereo_spread_semitones: 0.0,
                dry_wet: 1.0,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.4,
                lfo_depth: 0.0,
            },
            1 => Self {
                name_zh: "谈话盒共振峰",
                register: VoiceRegister::Tenor,
                topology: FilterTopology::StateVariableBandpass,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 1.5,
                morph_x: 0.5,
                morph_y: 0.2,
                formant_shift_semitones: 2.0,
                q_scale: 2.2,
                tilt_db: 3.0,
                drive: 0.35,
                clip_mode: SoftClipMode::Tanh,
                stereo_spread_semitones: 0.4,
                dry_wet: 0.85,
                output_gain_db: 1.5,
                lfo_rate_hz: 1.2,
                lfo_depth: 0.18,
            },
            2 => Self {
                name_zh: "合唱垫音",
                register: VoiceRegister::Alto,
                topology: FilterTopology::ParallelResonator,
                morph_mode: MorphMode::Bilinear2D,
                morph_1d: 2.0,
                morph_x: 0.35,
                morph_y: 0.7,
                formant_shift_semitones: -1.0,
                q_scale: 1.35,
                tilt_db: -1.5,
                drive: 0.1,
                clip_mode: SoftClipMode::AsymmetricWarm,
                stereo_spread_semitones: 1.5,
                dry_wet: 0.75,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.25,
                lfo_depth: 0.15,
            },
            3 => Self {
                name_zh: "鼻音主奏",
                register: VoiceRegister::Synthetic,
                topology: FilterTopology::ConstantPeakBiquad,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 2.0,
                morph_x: 0.8,
                morph_y: 0.9,
                formant_shift_semitones: 3.5,
                q_scale: 2.6,
                tilt_db: 4.5,
                drive: 0.25,
                clip_mode: SoftClipMode::CubicSoft,
                stereo_spread_semitones: 0.2,
                dry_wet: 0.9,
                output_gain_db: 0.5,
                lfo_rate_hz: 0.8,
                lfo_depth: 0.08,
            },
            4 => Self {
                name_zh: "机器人声码感",
                register: VoiceRegister::Synthetic,
                topology: FilterTopology::StateVariableBandpass,
                morph_mode: MorphMode::CubicSpline1D,
                morph_1d: 1.0,
                morph_x: 0.5,
                morph_y: 0.5,
                formant_shift_semitones: -3.0,
                q_scale: 4.0,
                tilt_db: 1.0,
                drive: 0.4,
                clip_mode: SoftClipMode::Tanh,
                stereo_spread_semitones: 0.8,
                dry_wet: 1.0,
                output_gain_db: 2.0,
                lfo_rate_hz: 2.0,
                lfo_depth: 0.25,
            },
            5 => Self {
                name_zh: "低音咆哮",
                register: VoiceRegister::Bass,
                topology: FilterTopology::ParallelResonator,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 4.0,
                morph_x: 0.1,
                morph_y: 0.8,
                formant_shift_semitones: -6.0,
                q_scale: 1.8,
                tilt_db: -4.0,
                drive: 0.55,
                clip_mode: SoftClipMode::AsymmetricWarm,
                stereo_spread_semitones: 0.6,
                dry_wet: 0.95,
                output_gain_db: 1.0,
                lfo_rate_hz: 0.6,
                lfo_depth: 0.12,
            },
            6 => Self {
                name_zh: "空灵女高音",
                register: VoiceRegister::Soprano,
                topology: FilterTopology::ConstantGainBiquad,
                morph_mode: MorphMode::Bilinear2D,
                morph_1d: 2.0,
                morph_x: 0.75,
                morph_y: 0.85,
                formant_shift_semitones: 1.5,
                q_scale: 1.2,
                tilt_db: 2.5,
                drive: 0.0,
                clip_mode: SoftClipMode::None,
                stereo_spread_semitones: 1.2,
                dry_wet: 0.7,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.3,
                lfo_depth: 0.1,
            },
            7 => Self {
                name_zh: "复古电台",
                register: VoiceRegister::Baritone,
                topology: FilterTopology::ConstantPeakBiquad,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 3.0,
                morph_x: 0.4,
                morph_y: 0.3,
                formant_shift_semitones: 0.0,
                q_scale: 1.5,
                tilt_db: 3.5,
                drive: 0.45,
                clip_mode: SoftClipMode::CubicSoft,
                stereo_spread_semitones: 0.0,
                dry_wet: 1.0,
                output_gain_db: 2.0,
                lfo_rate_hz: 0.1,
                lfo_depth: 0.0,
            },
            8 => Self {
                name_zh: "二维径向变形",
                register: VoiceRegister::Tenor,
                topology: FilterTopology::StateVariableBandpass,
                morph_mode: MorphMode::RadialWeight,
                morph_1d: 0.5,
                morph_x: 0.5,
                morph_y: 0.5,
                formant_shift_semitones: 0.0,
                q_scale: 1.4,
                tilt_db: 0.0,
                drive: 0.12,
                clip_mode: SoftClipMode::Tanh,
                stereo_spread_semitones: 1.0,
                dry_wet: 0.8,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.5,
                lfo_depth: 0.3,
            },
            9 => Self {
                name_zh: "温暖女低音",
                register: VoiceRegister::Alto,
                topology: FilterTopology::ConstantGainBiquad,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 0.0,
                morph_x: 0.2,
                morph_y: 0.4,
                formant_shift_semitones: -0.5,
                q_scale: 0.9,
                tilt_db: -2.0,
                drive: 0.15,
                clip_mode: SoftClipMode::AsymmetricWarm,
                stereo_spread_semitones: 0.5,
                dry_wet: 0.65,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.2,
                lfo_depth: 0.05,
            },
            10 => Self {
                name_zh: "童声清亮",
                register: VoiceRegister::Child,
                topology: FilterTopology::ParallelResonator,
                morph_mode: MorphMode::Linear1D,
                morph_1d: 1.0,
                morph_x: 0.6,
                morph_y: 0.2,
                formant_shift_semitones: 1.0,
                q_scale: 1.1,
                tilt_db: 2.0,
                drive: 0.05,
                clip_mode: SoftClipMode::None,
                stereo_spread_semitones: 0.7,
                dry_wet: 0.8,
                output_gain_db: 0.0,
                lfo_rate_hz: 0.7,
                lfo_depth: 0.1,
            },
            11 => Self {
                name_zh: "宽立体声分裂",
                register: VoiceRegister::Tenor,
                topology: FilterTopology::StateVariableBandpass,
                morph_mode: MorphMode::TrajectoryLoop,
                morph_1d: 0.0,
                morph_x: 0.5,
                morph_y: 0.5,
                formant_shift_semitones: 0.0,
                q_scale: 1.6,
                tilt_db: 0.5,
                drive: 0.18,
                clip_mode: SoftClipMode::Tanh,
                stereo_spread_semitones: 3.0,
                dry_wet: 0.9,
                output_gain_db: 0.5,
                lfo_rate_hz: 0.35,
                lfo_depth: 0.4,
            },
            _ => return Err(FormantVowelError::InvalidPresetIndex { index }),
        };
        Ok(preset)
    }

    pub fn preset_count() -> usize {
        MAX_PRESETS
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantVowelConfig {
    pub sample_rate: f64,
    pub channels: usize,
    pub register: VoiceRegister,
    pub topology: FilterTopology,
    pub smooth_ms: f64,
    pub active_bands: usize,
    pub pre_highpass_hz: f64,
    pub pre_highpass_enabled: bool,
}

impl FormantVowelConfig {
    pub fn new(sample_rate: f64, channels: usize) -> Result<Self, FormantVowelError> {
        let cfg = Self {
            sample_rate,
            channels,
            register: VoiceRegister::Tenor,
            topology: FilterTopology::StateVariableBandpass,
            smooth_ms: 8.0,
            active_bands: MAX_BANDS,
            pre_highpass_hz: 60.0,
            pre_highpass_enabled: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), FormantVowelError> {
        if !is_finite_f64(self.sample_rate)
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(FormantVowelError::InvalidSampleRate {
                value: self.sample_rate,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(FormantVowelError::InvalidChannelCount {
                value: self.channels,
            });
        }
        if !is_finite_f64(self.smooth_ms)
            || self.smooth_ms < MIN_SMOOTH_MS
            || self.smooth_ms > MAX_SMOOTH_MS
        {
            return Err(FormantVowelError::InvalidSmoothingTime {
                value: self.smooth_ms,
            });
        }
        if self.active_bands == 0 || self.active_bands > MAX_BANDS {
            return Err(FormantVowelError::InvalidBandCount {
                value: self.active_bands,
            });
        }
        Ok(())
    }
}

impl Default for FormantVowelConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            channels: 2,
            register: VoiceRegister::Tenor,
            topology: FilterTopology::StateVariableBandpass,
            smooth_ms: 8.0,
            active_bands: MAX_BANDS,
            pre_highpass_hz: 60.0,
            pre_highpass_enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FormantVowelEngine {
    config: FormantVowelConfig,
    table: VowelTable,
    morpher: VowelMorpher,
    banks: [ParallelBandBank; MAX_CHANNELS],
    pre_hpf_coeffs: BiquadCoeffs,
    pre_hpf_states: [BiquadState; MAX_CHANNELS],
    tilt_filters: [TiltFilter; MAX_CHANNELS],
    morph_1d_smoother: ParamSmoother,
    morph_x_smoother: ParamSmoother,
    morph_y_smoother: ParamSmoother,
    shift_smoother: ParamSmoother,
    q_scale_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    spread_smoother: ParamSmoother,
    tilt_smoother: ParamSmoother,
    output_gain_smoother: ParamSmoother,
    clip_mode: SoftClipMode,
    bypass: bool,
    lfo: MorphLfo,
    automation: AutomationQueue,
    in_rms_env: f64,
    out_rms_env: f64,
    in_peak_env: f64,
    out_peak_env: f64,
    dc_est: f64,
    overload: bool,
    active_freqs: [f64; MAX_BANDS],
    active_morph_x: f64,
    active_morph_y: f64,
    coeff_update_counter: u32,
    coeff_update_interval: u32,
    cached_specs_l: [FormantBandSpec; MAX_BANDS],
    cached_specs_r: [FormantBandSpec; MAX_BANDS],
}

impl FormantVowelEngine {
    pub fn new(config: FormantVowelConfig) -> Result<Self, FormantVowelError> {
        config.validate()?;
        let table = VowelTable::for_register(config.register, config.sample_rate);
        let morpher = VowelMorpher::new();
        let mut bank_l = ParallelBandBank::new(config.sample_rate, config.topology);
        let mut bank_r = ParallelBandBank::new(config.sample_rate, config.topology);
        bank_l.set_active_bands(config.active_bands)?;
        bank_r.set_active_bands(config.active_bands)?;
        let initial_specs = morpher.evaluate_1d(&table, 0.0);
        bank_l.update_from_specs(&initial_specs);
        bank_r.update_from_specs(&initial_specs);
        let mut active_freqs = [0.0_f64; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            active_freqs[i] = initial_specs[i].freq_hz;
            i += 1;
        }
        let pre_hpf_coeffs =
            BiquadCoeffs::highpass(config.pre_highpass_hz, 0.707_106_78, config.sample_rate);
        Ok(Self {
            config,
            table,
            morpher,
            banks: [bank_l, bank_r],
            pre_hpf_coeffs,
            pre_hpf_states: [BiquadState::default(); MAX_CHANNELS],
            tilt_filters: [
                TiltFilter::new(config.sample_rate, 1_100.0),
                TiltFilter::new(config.sample_rate, 1_100.0),
            ],
            morph_1d_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            morph_x_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            morph_y_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            shift_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            q_scale_smoother: ParamSmoother::new(1.0, config.smooth_ms, config.sample_rate),
            dry_wet_smoother: ParamSmoother::new(1.0, config.smooth_ms, config.sample_rate),
            drive_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            spread_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            tilt_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            output_gain_smoother: ParamSmoother::new(0.0, config.smooth_ms, config.sample_rate),
            clip_mode: SoftClipMode::None,
            bypass: false,
            lfo: MorphLfo::new(config.sample_rate),
            automation: AutomationQueue::new(),
            in_rms_env: 0.0,
            out_rms_env: 0.0,
            in_peak_env: 0.0,
            out_peak_env: 0.0,
            dc_est: 0.0,
            overload: false,
            active_freqs,
            active_morph_x: 0.0,
            active_morph_y: 0.0,
            coeff_update_counter: 0,
            coeff_update_interval: 16,
            cached_specs_l: initial_specs,
            cached_specs_r: initial_specs,
        })
    }

    pub fn config(&self) -> FormantVowelConfig {
        self.config
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(sample_rate)
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(FormantVowelError::InvalidSampleRate { value: sample_rate });
        }
        self.config.sample_rate = sample_rate;
        self.table = VowelTable::for_register(self.config.register, sample_rate);
        self.banks[0].set_sample_rate(sample_rate);
        self.banks[1].set_sample_rate(sample_rate);
        self.pre_hpf_coeffs =
            BiquadCoeffs::highpass(self.config.pre_highpass_hz, 0.707_106_78, sample_rate);
        self.tilt_filters[0].reconfigure(sample_rate, 1_100.0);
        self.tilt_filters[1].reconfigure(sample_rate, 1_100.0);
        let ms = self.config.smooth_ms;
        self.morph_1d_smoother.reconfigure(ms, sample_rate);
        self.morph_x_smoother.reconfigure(ms, sample_rate);
        self.morph_y_smoother.reconfigure(ms, sample_rate);
        self.shift_smoother.reconfigure(ms, sample_rate);
        self.q_scale_smoother.reconfigure(ms, sample_rate);
        self.dry_wet_smoother.reconfigure(ms, sample_rate);
        self.drive_smoother.reconfigure(ms, sample_rate);
        self.spread_smoother.reconfigure(ms, sample_rate);
        self.tilt_smoother.reconfigure(ms, sample_rate);
        self.output_gain_smoother.reconfigure(ms, sample_rate);
        self.lfo.set_sample_rate(sample_rate);
        self.update_filter_banks_immediate();
        Ok(())
    }

    pub fn set_register(&mut self, register: VoiceRegister) {
        self.config.register = register;
        self.table = VowelTable::for_register(register, self.config.sample_rate);
        self.update_filter_banks_immediate();
    }

    pub fn set_topology(&mut self, topology: FilterTopology) {
        self.config.topology = topology;
        self.banks[0].set_topology(topology);
        self.banks[1].set_topology(topology);
        self.update_filter_banks_immediate();
    }

    pub fn set_morph_mode(&mut self, mode: MorphMode) {
        self.morpher.set_mode(mode);
        self.update_filter_banks_immediate();
    }

    pub fn set_morph_curve(&mut self, curve: MorphCurve) {
        self.morpher.set_curve(curve);
        self.update_filter_banks_immediate();
    }

    pub fn set_morph_1d(&mut self, position: f64) -> Result<(), FormantVowelError> {
        let max_pos = (MAX_VOWEL_SLOTS - 1) as f64;
        if !is_finite_f64(position) || position < 0.0 || position > max_pos {
            return Err(FormantVowelError::InvalidMorphCoordinate {
                axis: 0,
                value: position,
            });
        }
        self.morph_1d_smoother.set_target(position);
        Ok(())
    }

    pub fn set_morph_xy(&mut self, x: f64, y: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(x) || x < 0.0 || x > 1.0 {
            return Err(FormantVowelError::InvalidMorphCoordinate { axis: 0, value: x });
        }
        if !is_finite_f64(y) || y < 0.0 || y > 1.0 {
            return Err(FormantVowelError::InvalidMorphCoordinate { axis: 1, value: y });
        }
        self.morph_x_smoother.set_target(x);
        self.morph_y_smoother.set_target(y);
        Ok(())
    }

    pub fn set_formant_shift_semitones(&mut self, semitones: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(semitones)
            || semitones < MIN_SHIFT_SEMITONES
            || semitones > MAX_SHIFT_SEMITONES
        {
            return Err(FormantVowelError::InvalidFormantShift { value: semitones });
        }
        self.shift_smoother.set_target(semitones);
        Ok(())
    }

    pub fn set_q_scale(&mut self, q_scale: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(q_scale) || q_scale < MIN_Q_SCALE || q_scale > MAX_Q_SCALE {
            return Err(FormantVowelError::InvalidQScale { value: q_scale });
        }
        self.q_scale_smoother.set_target(q_scale);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, mix: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(mix) || mix < 0.0 || mix > 1.0 {
            return Err(FormantVowelError::InvalidDryWetMix { value: mix });
        }
        self.dry_wet_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(drive) || drive < 0.0 || drive > 1.0 {
            return Err(FormantVowelError::InvalidDriveAmount { value: drive });
        }
        self.drive_smoother.set_target(drive);
        Ok(())
    }

    pub fn set_clip_mode(&mut self, mode: SoftClipMode) {
        self.clip_mode = mode;
    }

    pub fn set_stereo_spread_semitones(&mut self, spread: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(spread) || spread < -12.0 || spread > 12.0 {
            return Err(FormantVowelError::InvalidStereoSpread { value: spread });
        }
        self.spread_smoother.set_target(spread);
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(tilt_db) || tilt_db < MIN_TILT_DB || tilt_db > MAX_TILT_DB {
            return Err(FormantVowelError::InvalidTiltDb { value: tilt_db });
        }
        self.tilt_smoother.set_target(tilt_db);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), FormantVowelError> {
        if !is_finite_f64(gain_db) || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(FormantVowelError::InvalidOutputTrim { value: gain_db });
        }
        self.output_gain_smoother.set_target(gain_db);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn set_lfo(
        &mut self,
        rate_hz: f64,
        depth: f64,
        shape: LfoShape,
    ) -> Result<(), FormantVowelError> {
        self.lfo.set_rate_hz(rate_hz)?;
        self.lfo.set_depth(depth);
        self.lfo.set_shape(shape);
        Ok(())
    }

    pub fn set_vowel_slot(
        &mut self,
        index: usize,
        definition: VowelDefinition,
    ) -> Result<(), FormantVowelError> {
        self.table.set(index, definition, self.config.sample_rate)?;
        self.update_filter_banks_immediate();
        Ok(())
    }

    pub fn set_band_mute(&mut self, index: usize, muted: bool) -> Result<(), FormantVowelError> {
        self.banks[0].set_band_mute(index, muted)?;
        self.banks[1].set_band_mute(index, muted)?;
        Ok(())
    }

    pub fn set_band_solo(&mut self, index: usize, solo: bool) -> Result<(), FormantVowelError> {
        self.banks[0].set_band_solo(index, solo)?;
        self.banks[1].set_band_solo(index, solo)?;
        Ok(())
    }

    pub fn set_trajectory(&mut self, trajectory: MorphTrajectory) {
        self.morpher.set_trajectory(trajectory);
    }

    pub fn queue_automation(
        &mut self,
        event: AutomationEvent,
        block_len: usize,
    ) -> Result<(), FormantVowelError> {
        self.automation.push(event, block_len)
    }

    pub fn clear_automation(&mut self) {
        self.automation.clear();
    }

    pub fn load_preset(&mut self, index: usize) -> Result<FormantPreset, FormantVowelError> {
        let p = FormantPreset::factory(index)?;
        self.set_register(p.register);
        self.set_topology(p.topology);
        self.set_morph_mode(p.morph_mode);
        self.morph_1d_smoother.snap(p.morph_1d);
        self.morph_x_smoother.snap(p.morph_x);
        self.morph_y_smoother.snap(p.morph_y);
        self.shift_smoother.snap(p.formant_shift_semitones);
        self.q_scale_smoother.snap(p.q_scale);
        self.tilt_smoother.snap(p.tilt_db);
        self.drive_smoother.snap(p.drive);
        self.clip_mode = p.clip_mode;
        self.spread_smoother.snap(p.stereo_spread_semitones);
        self.dry_wet_smoother.snap(p.dry_wet);
        self.output_gain_smoother.snap(p.output_gain_db);
        self.lfo.set_rate_hz(p.lfo_rate_hz)?;
        self.lfo.set_depth(p.lfo_depth);
        self.update_filter_banks_immediate();
        Ok(p)
    }

    pub fn snap_smoothers(&mut self) {
        self.morph_1d_smoother.snap(self.morph_1d_smoother.target());
        self.morph_x_smoother.snap(self.morph_x_smoother.target());
        self.morph_y_smoother.snap(self.morph_y_smoother.target());
        self.shift_smoother.snap(self.shift_smoother.target());
        self.q_scale_smoother.snap(self.q_scale_smoother.target());
        self.dry_wet_smoother.snap(self.dry_wet_smoother.target());
        self.drive_smoother.snap(self.drive_smoother.target());
        self.spread_smoother.snap(self.spread_smoother.target());
        self.tilt_smoother.snap(self.tilt_smoother.target());
        self.output_gain_smoother
            .snap(self.output_gain_smoother.target());
        self.update_filter_banks_immediate();
    }

    pub fn reset(&mut self) {
        self.banks[0].reset();
        self.banks[1].reset();
        self.pre_hpf_states[0].reset();
        self.pre_hpf_states[1].reset();
        self.tilt_filters[0].reset();
        self.tilt_filters[1].reset();
        self.lfo.reset();
        self.in_rms_env = 0.0;
        self.out_rms_env = 0.0;
        self.in_peak_env = 0.0;
        self.out_peak_env = 0.0;
        self.dc_est = 0.0;
        self.overload = false;
        self.coeff_update_counter = 0;
    }

    fn apply_shift_and_q(
        &self,
        base: &[FormantBandSpec; MAX_BANDS],
        shift_semitones: f64,
        q_scale: f64,
    ) -> [FormantBandSpec; MAX_BANDS] {
        let ratio = semitones_to_ratio(shift_semitones);
        let nyquist_guard = min_f64(MAX_FORMANT_HZ, self.config.sample_rate * 0.45);
        let safe_q_scale = clamp_f64(q_scale, MIN_Q_SCALE, MAX_Q_SCALE);
        let mut out = *base;
        let mut i = 0;
        while i < MAX_BANDS {
            let f = clamp_f64(base[i].freq_hz * ratio, MIN_FORMANT_HZ, nyquist_guard);
            let bw = clamp_f64(
                base[i].bandwidth_hz / safe_q_scale,
                MIN_BANDWIDTH_HZ,
                MAX_BANDWIDTH_HZ,
            );
            out[i].freq_hz = f;
            out[i].bandwidth_hz = bw;
            i += 1;
        }
        out
    }

    fn update_filter_banks_with_values(
        &mut self,
        m1d: f64,
        mx: f64,
        my: f64,
        shift: f64,
        q_scale: f64,
        spread: f64,
        lfo_val: f64,
    ) {
        let (base_specs, traj_shift, traj_q) = match self.morpher.mode() {
            MorphMode::Linear1D | MorphMode::CubicSpline1D => {
                let modulated = clamp_f64(
                    m1d + lfo_val * ((MAX_VOWEL_SLOTS - 1) as f64) * 0.5,
                    0.0,
                    (MAX_VOWEL_SLOTS - 1) as f64,
                );
                self.active_morph_x = modulated / ((MAX_VOWEL_SLOTS - 1) as f64);
                self.active_morph_y = 0.0;
                (self.morpher.evaluate_1d(&self.table, modulated), 0.0, 1.0)
            }
            MorphMode::Bilinear2D | MorphMode::RadialWeight => {
                let lx = clamp_f64(mx + lfo_val * 0.5, 0.0, 1.0);
                let ly = clamp_f64(my, 0.0, 1.0);
                self.active_morph_x = lx;
                self.active_morph_y = ly;
                (self.morpher.evaluate_2d(&self.table, lx, ly), 0.0, 1.0)
            }
            MorphMode::TrajectoryLoop => {
                let phase = clamp_f64(0.5 + lfo_val * 0.5 + mx * 0.5, 0.0, 1.0);
                self.active_morph_x = phase;
                self.active_morph_y = my;
                self.morpher.evaluate_trajectory(&self.table, phase)
            }
        };
        let total_shift = shift + traj_shift;
        let total_q = clamp_f64(q_scale * traj_q, MIN_Q_SCALE, MAX_Q_SCALE);
        let half_spread = spread * 0.5;
        self.cached_specs_l =
            self.apply_shift_and_q(&base_specs, total_shift - half_spread, total_q);
        self.cached_specs_r =
            self.apply_shift_and_q(&base_specs, total_shift + half_spread, total_q);
        self.banks[0].update_from_specs(&self.cached_specs_l);
        self.banks[1].update_from_specs(&self.cached_specs_r);
        let mut i = 0;
        while i < MAX_BANDS {
            self.active_freqs[i] =
                0.5 * (self.cached_specs_l[i].freq_hz + self.cached_specs_r[i].freq_hz);
            i += 1;
        }
    }

    fn update_filter_banks_immediate(&mut self) {
        self.update_filter_banks_with_values(
            self.morph_1d_smoother.current(),
            self.morph_x_smoother.current(),
            self.morph_y_smoother.current(),
            self.shift_smoother.current(),
            self.q_scale_smoother.current(),
            self.spread_smoother.current(),
            0.0,
        );
    }

    fn apply_automation_event(&mut self, event: AutomationEvent) {
        match event.param {
            AutomationParam::Morph1D => {
                let _ = self.set_morph_1d(event.value);
            }
            AutomationParam::MorphX => {
                let y = self.morph_y_smoother.target();
                let _ = self.set_morph_xy(event.value, y);
            }
            AutomationParam::MorphY => {
                let x = self.morph_x_smoother.target();
                let _ = self.set_morph_xy(x, event.value);
            }
            AutomationParam::FormantShift => {
                let _ = self.set_formant_shift_semitones(event.value);
            }
            AutomationParam::QScale => {
                let _ = self.set_q_scale(event.value);
            }
            AutomationParam::DryWet => {
                let _ = self.set_dry_wet(event.value);
            }
            AutomationParam::Drive => {
                let _ = self.set_drive(event.value);
            }
            AutomationParam::StereoSpread => {
                let _ = self.set_stereo_spread_semitones(event.value);
            }
            AutomationParam::TiltDb => {
                let _ = self.set_tilt_db(event.value);
            }
            AutomationParam::OutputGainDb => {
                let _ = self.set_output_gain_db(event.value);
            }
        }
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let in_energy = 0.5 * (dry_l * dry_l + dry_r * dry_r);
        self.in_rms_env = flush_denormal(self.in_rms_env * 0.995 + in_energy * 0.005);
        let in_peak = max_f64(abs_f64(dry_l), abs_f64(dry_r));
        if in_peak > self.in_peak_env {
            self.in_peak_env = in_peak;
        } else {
            self.in_peak_env = flush_denormal(self.in_peak_env * 0.9992);
        }
        if self.bypass {
            self.out_rms_env = self.in_rms_env;
            self.out_peak_env = self.in_peak_env;
            return (dry_l as f32, dry_r as f32);
        }
        let m1d = self.morph_1d_smoother.next();
        let mx = self.morph_x_smoother.next();
        let my = self.morph_y_smoother.next();
        let shift = self.shift_smoother.next();
        let q_scale = self.q_scale_smoother.next();
        let mix = self.dry_wet_smoother.next();
        let drive = self.drive_smoother.next();
        let spread = self.spread_smoother.next();
        let tilt = self.tilt_smoother.next();
        let out_gain = db_to_linear(self.output_gain_smoother.next());
        let lfo_val = self.lfo.next();
        if self.coeff_update_counter == 0 {
            self.update_filter_banks_with_values(m1d, mx, my, shift, q_scale, spread, lfo_val);
        }
        self.coeff_update_counter += 1;
        if self.coeff_update_counter >= self.coeff_update_interval {
            self.coeff_update_counter = 0;
        }
        let pre_l = if self.config.pre_highpass_enabled {
            self.pre_hpf_states[0].process(dry_l, &self.pre_hpf_coeffs)
        } else {
            dry_l
        };
        let pre_r = if self.config.pre_highpass_enabled {
            self.pre_hpf_states[1].process(dry_r, &self.pre_hpf_coeffs)
        } else {
            dry_r
        };
        let sat_l = soft_clip_sample(pre_l, drive, self.clip_mode);
        let sat_r = soft_clip_sample(pre_r, drive, self.clip_mode);
        let wet_raw_l = self.banks[0].process(sat_l);
        let wet_raw_r = self.banks[1].process(sat_r);
        self.tilt_filters[0].set_tilt_db(tilt);
        self.tilt_filters[1].set_tilt_db(tilt);
        let wet_l = self.tilt_filters[0].process(wet_raw_l);
        let wet_r = self.tilt_filters[1].process(wet_raw_r);
        let (dry_gain, wet_gain) = equal_power_gains(mix);
        let out_l = (dry_l * dry_gain + wet_l * wet_gain) * out_gain;
        let out_r = (dry_r * dry_gain + wet_r * wet_gain) * out_gain;
        let safe_l = flush_denormal(out_l);
        let safe_r = flush_denormal(out_r);
        let out_energy = 0.5 * (safe_l * safe_l + safe_r * safe_r);
        self.out_rms_env = flush_denormal(self.out_rms_env * 0.995 + out_energy * 0.005);
        let out_peak = max_f64(abs_f64(safe_l), abs_f64(safe_r));
        if out_peak > self.out_peak_env {
            self.out_peak_env = out_peak;
        } else {
            self.out_peak_env = flush_denormal(self.out_peak_env * 0.9992);
        }
        self.dc_est = flush_denormal(self.dc_est * 0.9995 + 0.5 * (safe_l + safe_r) * 0.0005);
        if out_peak > 1.0 {
            self.overload = true;
        }
        (
            clamp_f32(safe_l as f32, -8.0, 8.0),
            clamp_f32(safe_r as f32, -8.0, 8.0),
        )
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (l, _) = self.process_sample_stereo(input, input);
        l
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, FormantVowelError> {
        if input.len() != output.len() {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: input.len(),
                actual: output.len(),
            });
        }
        if input.len() > MAX_BLOCK_SIZE {
            return Err(FormantVowelError::InvalidBlockSize { value: input.len() });
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample_mono(input[i]);
            i += 1;
        }
        Ok(input.len())
    }

    pub fn process_block_mono_inplace(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<usize, FormantVowelError> {
        if buffer.len() > MAX_BLOCK_SIZE {
            return Err(FormantVowelError::InvalidBlockSize {
                value: buffer.len(),
            });
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_mono(buffer[i]);
            i += 1;
        }
        Ok(buffer.len())
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<usize, FormantVowelError> {
        let n = in_l.len();
        if in_r.len() != n {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: n,
                actual: in_r.len(),
            });
        }
        if out_l.len() != n {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: n,
                actual: out_l.len(),
            });
        }
        if out_r.len() != n {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: n,
                actual: out_r.len(),
            });
        }
        if n > MAX_BLOCK_SIZE {
            return Err(FormantVowelError::InvalidBlockSize { value: n });
        }
        let mut i = 0;
        while i < n {
            let (yl, yr) = self.process_sample_stereo(in_l[i], in_r[i]);
            out_l[i] = yl;
            out_r[i] = yr;
            i += 1;
        }
        Ok(n)
    }

    pub fn process_block_stereo_inplace(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, FormantVowelError> {
        let n = left.len();
        if right.len() != n {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: n,
                actual: right.len(),
            });
        }
        if n > MAX_BLOCK_SIZE {
            return Err(FormantVowelError::InvalidBlockSize { value: n });
        }
        let mut i = 0;
        while i < n {
            let (yl, yr) = self.process_sample_stereo(left[i], right[i]);
            left[i] = yl;
            right[i] = yr;
            i += 1;
        }
        Ok(n)
    }

    pub fn process_block_stereo_automated(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<usize, FormantVowelError> {
        let n = in_l.len();
        if in_r.len() != n || out_l.len() != n || out_r.len() != n {
            return Err(FormantVowelError::InvalidBufferLength {
                expected: n,
                actual: min_usize(in_r.len(), min_usize(out_l.len(), out_r.len())),
            });
        }
        if n > MAX_BLOCK_SIZE {
            return Err(FormantVowelError::InvalidBlockSize { value: n });
        }
        let mut evt_idx = 0;
        let evt_len = self.automation.len();
        let mut i = 0;
        while i < n {
            while evt_idx < evt_len {
                if let Some(ev) = self.automation.event_at(evt_idx) {
                    if ev.frame_offset == i {
                        self.apply_automation_event(ev);
                        evt_idx += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let (yl, yr) = self.process_sample_stereo(in_l[i], in_r[i]);
            out_l[i] = yl;
            out_r[i] = yr;
            i += 1;
        }
        self.automation.clear();
        Ok(n)
    }

    pub fn meter_snapshot(&self) -> EngineMeterSnapshot {
        let input_rms_db = linear_to_db(sqrt_f64(self.in_rms_env));
        let output_rms_db = linear_to_db(sqrt_f64(self.out_rms_env));
        let input_peak_db = linear_to_db(self.in_peak_env);
        let output_peak_db = linear_to_db(self.out_peak_env);
        EngineMeterSnapshot {
            input_rms_db,
            output_rms_db,
            input_peak_db,
            output_peak_db,
            crest_factor_db: max_f64(output_peak_db - output_rms_db, 0.0),
            dc_offset_est: self.dc_est,
            overload: self.overload,
            active_morph_x: self.active_morph_x,
            active_morph_y: self.active_morph_y,
            active_freqs_hz: self.active_freqs,
        }
    }

    pub fn band_meter(&self, channel: usize, band: usize) -> Option<BandMeterSnapshot> {
        if channel >= MAX_CHANNELS {
            return None;
        }
        self.banks[channel].band_meter(band)
    }

    pub fn composite_response_db(&self, channel: usize, freq_hz: f64) -> f64 {
        if channel >= MAX_CHANNELS {
            return -120.0;
        }
        self.banks[channel].composite_response_db(freq_hz)
    }

    pub fn composite_phase_rad(&self, channel: usize, freq_hz: f64) -> f64 {
        if channel >= MAX_CHANNELS {
            return 0.0;
        }
        self.banks[channel].composite_phase_rad(freq_hz)
    }

    pub fn active_formant_hz(&self, band: usize) -> Option<f64> {
        if band < self.config.active_bands {
            Some(self.active_freqs[band])
        } else {
            None
        }
    }

    pub fn perceptual_bark_freqs(&self) -> [f64; MAX_BANDS] {
        let mut out = [0.0_f64; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = hz_to_bark(self.active_freqs[i]);
            i += 1;
        }
        out
    }

    pub fn perceptual_mel_freqs(&self) -> [f64; MAX_BANDS] {
        let mut out = [0.0_f64; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = hz_to_mel(self.active_freqs[i]);
            i += 1;
        }
        out
    }

    pub fn clear_overload(&mut self) {
        self.overload = false;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }
}

#[inline]
fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

#[cfg(test)]
mod tests;
