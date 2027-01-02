#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = PI * 0.5;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_TUBE_LENGTH_M: f64 = 0.25;
const MAX_TUBE_LENGTH_M: f64 = 2.50;
const MIN_TUBE_DIAMETER_MM: f64 = 6.0;
const MAX_TUBE_DIAMETER_MM: f64 = 28.0;
const MIN_AIR_TEMP_C: f64 = -10.0;
const MAX_AIR_TEMP_C: f64 = 55.0;
const MAX_TUBE_DELAY_SAMPLES: usize = 1024;
const MAX_TRACT_SECTIONS: usize = 10;
const MIN_TRACT_SECTIONS: usize = 4;
const MAX_FORMANTS: usize = 5;
#[cfg(test)]
const VOWEL_PRESET_COUNT: usize = 8;
const MAX_MOD_SLOTS: usize = 4;
const MAX_BLOCK_SIZE: usize = 2048;
const DENORMAL_GUARD: f64 = 1.0e-24;
const MIN_DRIVER_DRIVE_DB: f64 = 0.0;
const MAX_DRIVER_DRIVE_DB: f64 = 30.0;
const MAX_FORMANT_SHIFT_ST: f64 = 12.0;
const MIN_BANDWIDTH_SCALE: f64 = 0.35;
const MAX_BANDWIDTH_SCALE: f64 = 3.0;
const MIN_OUTPUT_GAIN_DB: f64 = -48.0;
const MAX_OUTPUT_GAIN_DB: f64 = 18.0;
const MIN_BREATH_LEVEL_DB: f64 = -96.0;
const MAX_BREATH_LEVEL_DB: f64 = 0.0;
const MIN_DC_BLOCK_HZ: f64 = 5.0;
const MAX_DC_BLOCK_HZ: f64 = 80.0;
const EPS: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkboxError {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidTubeGeometry,
    InvalidDriverConfig,
    InvalidFormantConfig,
    InvalidVowelIndex,
    InvalidMorphPosition,
    InvalidCrossSectionCount,
    InvalidCrossSectionArea,
    InvalidModulationSlot,
    InvalidModulationConfig,
    InvalidBreathConfig,
    InvalidDryWetMix,
    InvalidOutputGain,
    InvalidDcBlockFrequency,
    InvalidLimiterThreshold,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl TalkboxError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidBlockSize => "处理块长度无效，必须大于 0 且不超过 2048 采样点。",
            Self::InvalidTubeGeometry => {
                "话筒管几何参数无效，请检查长度、内径、弯曲度、反射系数与气温范围。"
            }
            Self::InvalidDriverConfig => {
                "压缩驱动单元参数无效，请检查增益、截止频率、阻尼与不对称度。"
            }
            Self::InvalidFormantConfig => {
                "共振峰参数无效，请检查中心频率、带宽、增益与奈奎斯特限制。"
            }
            Self::InvalidVowelIndex => "元音预设索引越界，仅支持 0 至 7。",
            Self::InvalidMorphPosition => {
                "共振峰变形坐标无效，morph_x 与 morph_y 必须在 0.0 至 1.0 之间。"
            }
            Self::InvalidCrossSectionCount => "声道管分段数量无效，必须位于 4 至 10 段之间。",
            Self::InvalidCrossSectionArea => "声道管截面积无效，每段截面积必须为有限正数。",
            Self::InvalidModulationSlot => "调制槽索引越界，仅支持 0 至 3。",
            Self::InvalidModulationConfig => "调制参数无效，请检查深度、速率与平滑时间范围。",
            Self::InvalidBreathConfig => "气声噪声参数无效，请检查电平、中心频率与品质因数。",
            Self::InvalidDryWetMix => "干湿比参数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputGain => "输出增益参数无效，必须在 -48 dB 至 18 dB 之间。",
            Self::InvalidDcBlockFrequency => "直流消除截止频率无效，必须在 5 Hz 至 80 Hz 之间。",
            Self::InvalidLimiterThreshold => "限幅器阈值无效，必须在 -24 dB 至 0 dB 之间。",
            Self::NonFiniteInput => "输入音频包含非有限浮点值（NaN 或无穷大）。",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致，无法完成块处理。",
        }
    }
}

impl fmt::Display for TalkboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
pub fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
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
pub fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else if abs_f64(x) < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let truncated = x as i64;
    let tf = truncated as f64;
    if tf > x { tf - 1.0 } else { tf }
}

#[inline]
pub fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut bits = x.to_bits();
    bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let seed = f64::from_bits(bits);
    if seed > 0.0 && seed.is_finite() {
        g = seed;
    }
    let mut i = 0;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn wrap_phase_pi(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = floor_f64((x + PI) / TWO_PI);
    x - k * TWO_PI
}

fn sin_poly_reduced(r: f64) -> f64 {
    let r2 = r * r;
    let mut acc = -1.0 / 6_227_020_800.0;
    acc = acc * r2 + 1.0 / 39_916_800.0;
    acc = acc * r2 - 1.0 / 362_880.0;
    acc = acc * r2 + 1.0 / 5_040.0;
    acc = acc * r2 - 1.0 / 120.0;
    acc = acc * r2 + 1.0 / 6.0;
    acc = acc * r2 - 1.0;
    -r * acc
}

fn cos_poly_reduced(r: f64) -> f64 {
    let r2 = r * r;
    let mut acc = -1.0 / 479_001_600.0;
    acc = acc * r2 + 1.0 / 3_628_800.0;
    acc = acc * r2 - 1.0 / 40_320.0;
    acc = acc * r2 + 1.0 / 720.0;
    acc = acc * r2 - 1.0 / 24.0;
    acc = acc * r2 + 1.0 / 2.0;
    1.0 - r2 * acc
}

pub fn sin_f64(x: f64) -> f64 {
    let w = wrap_phase_pi(x);
    if w > HALF_PI {
        sin_poly_reduced(PI - w)
    } else if w < -HALF_PI {
        sin_poly_reduced(-PI - w)
    } else {
        sin_poly_reduced(w)
    }
}

pub fn cos_f64(x: f64) -> f64 {
    let w = wrap_phase_pi(x);
    if w > HALF_PI {
        -cos_poly_reduced(PI - w)
    } else if w < -HALF_PI {
        -cos_poly_reduced(-PI - w)
    } else {
        cos_poly_reduced(w)
    }
}

pub fn tan_f64(x: f64) -> f64 {
    let s = sin_f64(x);
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 700.0 {
        return 1.0e304;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut p = 1.0 / 5_040.0;
    p = p * r + 1.0 / 720.0;
    p = p * r + 1.0 / 120.0;
    p = p * r + 1.0 / 24.0;
    p = p * r + 1.0 / 6.0;
    p = p * r + 1.0 / 2.0;
    p = p * r + 1.0;
    p = p * r + 1.0;
    let exp_bits = ((k + 1023) as i64).clamp(1, 2046) as u64;
    let scale = f64::from_bits(exp_bits << 52);
    p * scale
}

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut e = raw_exp as f64;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1.0;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut acc = 1.0 / 15.0;
    acc = acc * y2 + 1.0 / 13.0;
    acc = acc * y2 + 1.0 / 11.0;
    acc = acc * y2 + 1.0 / 9.0;
    acc = acc * y2 + 1.0 / 7.0;
    acc = acc * y2 + 1.0 / 5.0;
    acc = acc * y2 + 1.0 / 3.0;
    acc = acc * y2 + 1.0;
    2.0 * y * acc + e * LN_2
}

pub fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if db <= -120.0 {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
pub fn linear_to_db(lin: f64) -> f64 {
    let v = abs_f64(lin);
    if v <= 1.0e-12 {
        -240.0
    } else {
        20.0 * ln_f64(v) / LN_10
    }
}

#[inline]
pub fn semitones_to_ratio(st: f64) -> f64 {
    pow2_f64(st / 12.0)
}

#[inline]
pub fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
pub fn sinh_f64(x: f64) -> f64 {
    let ex = exp_f64(clamp_f64(x, -20.0, 20.0));
    0.5 * (ex - 1.0 / ex)
}

#[inline]
pub fn speed_of_sound_m_s(air_temp_c: f64) -> f64 {
    331.3 + 0.606 * clamp_f64(air_temp_c, MIN_AIR_TEMP_C, MAX_AIR_TEMP_C)
}

#[inline]
pub fn one_pole_alpha(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let tau_s = time_ms * 0.001;
    let a = 1.0 - exp_f64(-1.0 / (tau_s * sample_rate_hz));
    clamp_f64(a, 0.0, 1.0)
}

#[inline]
pub fn lagrange3_interp(y0: f64, y1: f64, y2: f64, y3: f64, frac: f64) -> f64 {
    let f = clamp_f64(frac, 0.0, 1.0);
    let t = f + 1.0;
    let t_m1 = f;
    let t_m2 = f - 1.0;
    let t_m3 = f - 2.0;
    let c0 = -t_m1 * t_m2 * t_m3 * (1.0 / 6.0);
    let c1 = t * t_m2 * t_m3 * 0.5;
    let c2 = -t * t_m1 * t_m3 * 0.5;
    let c3 = t * t_m1 * t_m2 * (1.0 / 6.0);
    y0 * c0 + y1 * c1 + y2 * c2 + y3 * c3
}

#[inline]
pub fn soft_clip_driver(x: f64, drive_lin: f64, asymmetry: f64) -> f64 {
    let d = max_f64(drive_lin, 0.1);
    let bias = clamp_f64(asymmetry, -0.5, 0.5) * 0.28;
    let shaped = tanh_f64(x * d + bias) - tanh_f64(bias);
    let norm = max_f64(tanh_f64(d), 0.15);
    shaped / norm
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VowelPreset {
    Ah = 0,
    Eh = 1,
    Ee = 2,
    Oh = 3,
    Oo = 4,
    Ih = 5,
    Uh = 6,
    Ae = 7,
}

impl VowelPreset {
    pub fn from_index(index: usize) -> Result<Self, TalkboxError> {
        match index {
            0 => Ok(Self::Ah),
            1 => Ok(Self::Eh),
            2 => Ok(Self::Ee),
            3 => Ok(Self::Oh),
            4 => Ok(Self::Oo),
            5 => Ok(Self::Ih),
            6 => Ok(Self::Uh),
            7 => Ok(Self::Ae),
            _ => Err(TalkboxError::InvalidVowelIndex),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Ah => "开口元音 A（阿）",
            Self::Eh => "前中元音 E（诶）",
            Self::Ee => "高前元音 I（衣）",
            Self::Oh => "后中圆唇 O（喔）",
            Self::Oo => "高后圆唇 U（乌）",
            Self::Ih => "次高前元音 IH",
            Self::Uh => "央元音 UH",
            Self::Ae => "低前元音 AE",
        }
    }

    pub fn morph_coords(self) -> (f64, f64) {
        match self {
            Self::Ah => (0.0, 0.0),
            Self::Eh => (0.55, 0.25),
            Self::Ee => (1.0, 0.0),
            Self::Oh => (0.0, 0.72),
            Self::Oo => (0.0, 1.0),
            Self::Ih => (0.82, 0.35),
            Self::Uh => (0.35, 0.55),
            Self::Ae => (0.45, 0.08),
        }
    }

    pub fn default_formants(self) -> [FormantPeak; MAX_FORMANTS] {
        match self {
            Self::Ah => [
                FormantPeak::new(730.0, 90.0, 0.0),
                FormantPeak::new(1090.0, 110.0, -5.0),
                FormantPeak::new(2440.0, 150.0, -14.0),
                FormantPeak::new(3400.0, 220.0, -20.0),
                FormantPeak::new(4500.0, 320.0, -26.0),
            ],
            Self::Eh => [
                FormantPeak::new(530.0, 75.0, 0.0),
                FormantPeak::new(1840.0, 120.0, -7.0),
                FormantPeak::new(2480.0, 160.0, -13.0),
                FormantPeak::new(3520.0, 230.0, -21.0),
                FormantPeak::new(4650.0, 340.0, -27.0),
            ],
            Self::Ee => [
                FormantPeak::new(270.0, 60.0, 0.0),
                FormantPeak::new(2290.0, 110.0, -9.0),
                FormantPeak::new(3010.0, 150.0, -15.0),
                FormantPeak::new(3680.0, 210.0, -20.0),
                FormantPeak::new(4800.0, 350.0, -28.0),
            ],
            Self::Oh => [
                FormantPeak::new(570.0, 80.0, 0.0),
                FormantPeak::new(840.0, 95.0, -6.0),
                FormantPeak::new(2410.0, 160.0, -16.0),
                FormantPeak::new(3300.0, 230.0, -22.0),
                FormantPeak::new(4450.0, 330.0, -28.0),
            ],
            Self::Oo => [
                FormantPeak::new(300.0, 65.0, 0.0),
                FormantPeak::new(870.0, 90.0, -11.0),
                FormantPeak::new(2240.0, 150.0, -19.0),
                FormantPeak::new(3250.0, 240.0, -24.0),
                FormantPeak::new(4300.0, 360.0, -30.0),
            ],
            Self::Ih => [
                FormantPeak::new(390.0, 65.0, 0.0),
                FormantPeak::new(1990.0, 115.0, -8.0),
                FormantPeak::new(2550.0, 155.0, -14.0),
                FormantPeak::new(3600.0, 220.0, -21.0),
                FormantPeak::new(4700.0, 340.0, -27.0),
            ],
            Self::Uh => [
                FormantPeak::new(640.0, 85.0, 0.0),
                FormantPeak::new(1190.0, 110.0, -6.0),
                FormantPeak::new(2390.0, 160.0, -15.0),
                FormantPeak::new(3380.0, 230.0, -21.0),
                FormantPeak::new(4480.0, 330.0, -28.0),
            ],
            Self::Ae => [
                FormantPeak::new(660.0, 85.0, 0.0),
                FormantPeak::new(1720.0, 120.0, -6.0),
                FormantPeak::new(2410.0, 150.0, -14.0),
                FormantPeak::new(3480.0, 225.0, -20.0),
                FormantPeak::new(4600.0, 335.0, -27.0),
            ],
        }
    }

    pub fn default_area_profile(self) -> [f64; MAX_TRACT_SECTIONS] {
        match self {
            Self::Ah => [1.1, 0.9, 0.75, 0.95, 1.4, 2.2, 3.1, 3.8, 3.4, 2.6],
            Self::Eh => [1.4, 1.8, 2.2, 2.5, 1.9, 1.2, 0.95, 1.4, 2.1, 2.4],
            Self::Ee => [2.2, 2.9, 3.1, 2.4, 1.2, 0.55, 0.45, 0.85, 1.6, 2.2],
            Self::Oh => [1.3, 1.1, 0.8, 0.65, 1.1, 1.9, 2.6, 2.9, 1.8, 0.85],
            Self::Oo => [1.9, 1.6, 1.0, 0.65, 0.55, 1.2, 2.1, 2.4, 1.2, 0.45],
            Self::Ih => [1.8, 2.4, 2.6, 2.1, 1.4, 0.8, 0.7, 1.1, 1.8, 2.2],
            Self::Uh => [1.4, 1.3, 1.2, 1.3, 1.45, 1.55, 1.5, 1.4, 1.35, 1.3],
            Self::Ae => [1.2, 1.25, 1.4, 1.8, 2.1, 2.0, 1.6, 1.9, 2.5, 2.8],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeMaterial {
    Silicone,
    Vinyl,
    Pvc,
    Braided,
    BrassHorn,
}

impl TubeMaterial {
    pub fn damping_factor(self) -> f64 {
        match self {
            Self::Silicone => 0.91,
            Self::Vinyl => 0.93,
            Self::Pvc => 0.955,
            Self::Braided => 0.925,
            Self::BrassHorn => 0.978,
        }
    }

    pub fn wall_cutoff_hz(self) -> f64 {
        match self {
            Self::Silicone => 3_600.0,
            Self::Vinyl => 4_200.0,
            Self::Pvc => 5_400.0,
            Self::Braided => 4_000.0,
            Self::BrassHorn => 7_200.0,
        }
    }

    pub fn dispersion_amount(self) -> f64 {
        match self {
            Self::Silicone => 0.24,
            Self::Vinyl => 0.18,
            Self::Pvc => 0.10,
            Self::Braided => 0.21,
            Self::BrassHorn => 0.05,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverModel {
    CompressionHorn,
    DynamicCone,
    PiezoTube,
    WarmMagnetic,
}

impl DriverModel {
    pub fn highpass_hz(self) -> f64 {
        match self {
            Self::CompressionHorn => 220.0,
            Self::DynamicCone => 120.0,
            Self::PiezoTube => 420.0,
            Self::WarmMagnetic => 160.0,
        }
    }

    pub fn presence_boost_db(self) -> f64 {
        match self {
            Self::CompressionHorn => 5.5,
            Self::DynamicCone => 2.0,
            Self::PiezoTube => 7.0,
            Self::WarmMagnetic => 3.0,
        }
    }

    pub fn saturation_bias(self) -> f64 {
        match self {
            Self::CompressionHorn => 0.14,
            Self::DynamicCone => 0.06,
            Self::PiezoTube => 0.20,
            Self::WarmMagnetic => 0.10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocalTractTopology {
    KellyLochbaum,
    ParallelFormantBank,
    HybridTubeFormant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSource {
    EnvelopeFollower,
    LfoSine,
    LfoTriangle,
    ManualExpression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModTarget {
    MorphX,
    MorphY,
    FormantShift,
    TubeLength,
    BreathNoise,
    NasalCoupling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantPeak {
    pub freq_hz: f64,
    pub bandwidth_hz: f64,
    pub gain_db: f64,
}

impl FormantPeak {
    pub fn new(freq_hz: f64, bandwidth_hz: f64, gain_db: f64) -> Self {
        Self {
            freq_hz,
            bandwidth_hz,
            gain_db,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TalkboxError> {
        let nyquist = sample_rate_hz * 0.48;
        if !self.freq_hz.is_finite()
            || !self.bandwidth_hz.is_finite()
            || !self.gain_db.is_finite()
            || self.freq_hz < 60.0
            || self.freq_hz >= nyquist
            || self.bandwidth_hz < 15.0
            || self.bandwidth_hz > 2_000.0
            || self.gain_db < -48.0
            || self.gain_db > 24.0
        {
            return Err(TalkboxError::InvalidFormantConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeGeometryConfig {
    pub length_m: f64,
    pub diameter_mm: f64,
    pub bend_factor: f64,
    pub material: TubeMaterial,
    pub reflection_coeff: f64,
    pub air_temp_c: f64,
}

impl Default for TubeGeometryConfig {
    fn default() -> Self {
        Self {
            length_m: 1.15,
            diameter_mm: 14.0,
            bend_factor: 0.25,
            material: TubeMaterial::Vinyl,
            reflection_coeff: 0.48,
            air_temp_c: 23.0,
        }
    }
}

impl TubeGeometryConfig {
    pub fn validate(&self) -> Result<(), TalkboxError> {
        if !self.length_m.is_finite()
            || !self.diameter_mm.is_finite()
            || !self.bend_factor.is_finite()
            || !self.reflection_coeff.is_finite()
            || !self.air_temp_c.is_finite()
            || self.length_m < MIN_TUBE_LENGTH_M
            || self.length_m > MAX_TUBE_LENGTH_M
            || self.diameter_mm < MIN_TUBE_DIAMETER_MM
            || self.diameter_mm > MAX_TUBE_DIAMETER_MM
            || self.bend_factor < 0.0
            || self.bend_factor > 1.0
            || self.reflection_coeff < -0.92
            || self.reflection_coeff > 0.92
            || self.air_temp_c < MIN_AIR_TEMP_C
            || self.air_temp_c > MAX_AIR_TEMP_C
        {
            return Err(TalkboxError::InvalidTubeGeometry);
        }
        Ok(())
    }

    pub fn delay_ms(&self) -> f64 {
        let c = speed_of_sound_m_s(self.air_temp_c);
        (self.length_m / c) * 1_000.0
    }

    pub fn fundamental_hz(&self) -> f64 {
        let c = speed_of_sound_m_s(self.air_temp_c);
        c / (2.0 * self.length_m)
    }

    pub fn diameter_damping_scale(&self) -> f64 {
        let norm = (self.diameter_mm - MIN_TUBE_DIAMETER_MM)
            / (MAX_TUBE_DIAMETER_MM - MIN_TUBE_DIAMETER_MM);
        lerp_f64(0.92, 1.02, clamp_f64(norm, 0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriverConfig {
    pub model: DriverModel,
    pub drive_db: f64,
    pub horn_cutoff_hz: f64,
    pub cone_damping: f64,
    pub asymmetry: f64,
    pub thermal_compression: f64,
}

impl Default for DriverConfig {
    fn default() -> Self {
        Self {
            model: DriverModel::CompressionHorn,
            drive_db: 9.0,
            horn_cutoff_hz: 4_800.0,
            cone_damping: 0.35,
            asymmetry: 0.12,
            thermal_compression: 0.25,
        }
    }
}

impl DriverConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TalkboxError> {
        let nyquist = sample_rate_hz * 0.46;
        if !self.drive_db.is_finite()
            || !self.horn_cutoff_hz.is_finite()
            || !self.cone_damping.is_finite()
            || !self.asymmetry.is_finite()
            || !self.thermal_compression.is_finite()
            || self.drive_db < MIN_DRIVER_DRIVE_DB
            || self.drive_db > MAX_DRIVER_DRIVE_DB
            || self.horn_cutoff_hz < 800.0
            || self.horn_cutoff_hz > nyquist
            || self.cone_damping < 0.0
            || self.cone_damping > 1.0
            || self.asymmetry < -0.5
            || self.asymmetry > 0.5
            || self.thermal_compression < 0.0
            || self.thermal_compression > 1.0
        {
            return Err(TalkboxError::InvalidDriverConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalTractConfig {
    pub topology: VocalTractTopology,
    pub section_count: usize,
    pub lip_reflection: f64,
    pub glottis_reflection: f64,
    pub nasal_coupling: f64,
    pub tract_mix: f64,
    pub area_profile: [f64; MAX_TRACT_SECTIONS],
}

impl Default for VocalTractConfig {
    fn default() -> Self {
        Self {
            topology: VocalTractTopology::HybridTubeFormant,
            section_count: 8,
            lip_reflection: -0.78,
            glottis_reflection: 0.65,
            nasal_coupling: 0.15,
            tract_mix: 0.42,
            area_profile: VowelPreset::Ah.default_area_profile(),
        }
    }
}

impl VocalTractConfig {
    pub fn validate(&self) -> Result<(), TalkboxError> {
        if self.section_count < MIN_TRACT_SECTIONS || self.section_count > MAX_TRACT_SECTIONS {
            return Err(TalkboxError::InvalidCrossSectionCount);
        }
        if !self.lip_reflection.is_finite()
            || !self.glottis_reflection.is_finite()
            || !self.nasal_coupling.is_finite()
            || !self.tract_mix.is_finite()
            || self.lip_reflection < -0.96
            || self.lip_reflection > 0.96
            || self.glottis_reflection < -0.96
            || self.glottis_reflection > 0.96
            || self.nasal_coupling < 0.0
            || self.nasal_coupling > 1.0
            || self.tract_mix < 0.0
            || self.tract_mix > 1.0
        {
            return Err(TalkboxError::InvalidFormantConfig);
        }
        let mut i = 0;
        while i < self.section_count {
            let area = self.area_profile[i];
            if !area.is_finite() || area <= 0.01 || area > 50.0 {
                return Err(TalkboxError::InvalidCrossSectionArea);
            }
            i += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MorphConfig {
    pub morph_x: f64,
    pub morph_y: f64,
    pub formant_shift_st: f64,
    pub bandwidth_scale: f64,
    pub glide_ms: f64,
    pub vowel_corners: [VowelPreset; 4],
}

impl Default for MorphConfig {
    fn default() -> Self {
        Self {
            morph_x: 0.25,
            morph_y: 0.15,
            formant_shift_st: 0.0,
            bandwidth_scale: 1.0,
            glide_ms: 18.0,
            vowel_corners: [
                VowelPreset::Ah,
                VowelPreset::Ee,
                VowelPreset::Oh,
                VowelPreset::Oo,
            ],
        }
    }
}

impl MorphConfig {
    pub fn validate(&self) -> Result<(), TalkboxError> {
        if !self.morph_x.is_finite()
            || !self.morph_y.is_finite()
            || self.morph_x < 0.0
            || self.morph_x > 1.0
            || self.morph_y < 0.0
            || self.morph_y > 1.0
        {
            return Err(TalkboxError::InvalidMorphPosition);
        }
        if !self.formant_shift_st.is_finite()
            || !self.bandwidth_scale.is_finite()
            || !self.glide_ms.is_finite()
            || abs_f64(self.formant_shift_st) > MAX_FORMANT_SHIFT_ST
            || self.bandwidth_scale < MIN_BANDWIDTH_SCALE
            || self.bandwidth_scale > MAX_BANDWIDTH_SCALE
            || self.glide_ms < 0.0
            || self.glide_ms > 500.0
        {
            return Err(TalkboxError::InvalidFormantConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreathNoiseConfig {
    pub level_db: f64,
    pub center_hz: f64,
    pub q_factor: f64,
    pub envelope_follow: f64,
}

impl Default for BreathNoiseConfig {
    fn default() -> Self {
        Self {
            level_db: -34.0,
            center_hz: 2_600.0,
            q_factor: 1.8,
            envelope_follow: 0.85,
        }
    }
}

impl BreathNoiseConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TalkboxError> {
        let nyquist = sample_rate_hz * 0.45;
        if !self.level_db.is_finite()
            || !self.center_hz.is_finite()
            || !self.q_factor.is_finite()
            || !self.envelope_follow.is_finite()
            || self.level_db < MIN_BREATH_LEVEL_DB
            || self.level_db > MAX_BREATH_LEVEL_DB
            || self.center_hz < 300.0
            || self.center_hz > nyquist
            || self.q_factor < 0.3
            || self.q_factor > 12.0
            || self.envelope_follow < 0.0
            || self.envelope_follow > 1.0
        {
            return Err(TalkboxError::InvalidBreathConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModSlot {
    pub enabled: bool,
    pub source: ModSource,
    pub target: ModTarget,
    pub depth: f64,
    pub rate_hz: f64,
    pub manual_value: f64,
}

impl Default for ModSlot {
    fn default() -> Self {
        Self {
            enabled: false,
            source: ModSource::LfoSine,
            target: ModTarget::MorphX,
            depth: 0.0,
            rate_hz: 1.2,
            manual_value: 0.0,
        }
    }
}

impl ModSlot {
    pub fn validate(&self) -> Result<(), TalkboxError> {
        if !self.depth.is_finite()
            || !self.rate_hz.is_finite()
            || !self.manual_value.is_finite()
            || abs_f64(self.depth) > 1.0
            || self.rate_hz < 0.02
            || self.rate_hz > 25.0
            || abs_f64(self.manual_value) > 1.0
        {
            return Err(TalkboxError::InvalidModulationConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TalkboxMixConfig {
    pub dry_wet: f64,
    pub output_gain_db: f64,
    pub limiter_threshold_db: f64,
    pub stereo_width: f64,
    pub dc_block_hz: f64,
}

impl Default for TalkboxMixConfig {
    fn default() -> Self {
        Self {
            dry_wet: 0.85,
            output_gain_db: 0.0,
            limiter_threshold_db: -1.0,
            stereo_width: 0.65,
            dc_block_hz: 24.0,
        }
    }
}

impl TalkboxMixConfig {
    pub fn validate(&self) -> Result<(), TalkboxError> {
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(TalkboxError::InvalidDryWetMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TalkboxError::InvalidOutputGain);
        }
        if !self.limiter_threshold_db.is_finite()
            || self.limiter_threshold_db < -24.0
            || self.limiter_threshold_db > 0.0
        {
            return Err(TalkboxError::InvalidLimiterThreshold);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TalkboxError::InvalidDcBlockFrequency);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(TalkboxError::InvalidDryWetMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TalkboxConfig {
    pub tube: TubeGeometryConfig,
    pub driver: DriverConfig,
    pub tract: VocalTractConfig,
    pub morph: MorphConfig,
    pub breath: BreathNoiseConfig,
    pub mod_slots: [ModSlot; MAX_MOD_SLOTS],
    pub mix: TalkboxMixConfig,
}

impl Default for TalkboxConfig {
    fn default() -> Self {
        Self {
            tube: TubeGeometryConfig::default(),
            driver: DriverConfig::default(),
            tract: VocalTractConfig::default(),
            morph: MorphConfig::default(),
            breath: BreathNoiseConfig::default(),
            mod_slots: [ModSlot::default(); MAX_MOD_SLOTS],
            mix: TalkboxMixConfig::default(),
        }
    }
}

impl TalkboxConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TalkboxError> {
        validate_sample_rate(sample_rate_hz)?;
        self.tube.validate()?;
        self.driver.validate(sample_rate_hz)?;
        self.tract.validate()?;
        self.morph.validate()?;
        self.breath.validate(sample_rate_hz)?;
        let mut i = 0;
        while i < MAX_MOD_SLOTS {
            self.mod_slots[i].validate()?;
            i += 1;
        }
        self.mix.validate()?;
        Ok(())
    }

    pub fn classic_funk() -> Self {
        let mut cfg = Self::default();
        cfg.tube.material = TubeMaterial::Vinyl;
        cfg.tube.length_m = 1.25;
        cfg.tube.reflection_coeff = 0.52;
        cfg.driver.model = DriverModel::CompressionHorn;
        cfg.driver.drive_db = 12.0;
        cfg.morph.morph_x = 0.15;
        cfg.morph.morph_y = 0.10;
        cfg.morph.bandwidth_scale = 0.90;
        cfg.tract.topology = VocalTractTopology::HybridTubeFormant;
        cfg.breath.level_db = -30.0;
        cfg.mod_slots[0] = ModSlot {
            enabled: true,
            source: ModSource::EnvelopeFollower,
            target: ModTarget::MorphX,
            depth: 0.65,
            rate_hz: 1.0,
            manual_value: 0.0,
        };
        cfg
    }

    pub fn silky_synth_choir() -> Self {
        let mut cfg = Self::default();
        cfg.tube.material = TubeMaterial::Silicone;
        cfg.tube.length_m = 0.85;
        cfg.tube.reflection_coeff = 0.34;
        cfg.driver.model = DriverModel::WarmMagnetic;
        cfg.driver.drive_db = 4.5;
        cfg.morph.morph_x = 0.60;
        cfg.morph.morph_y = 0.40;
        cfg.morph.bandwidth_scale = 1.25;
        cfg.morph.glide_ms = 42.0;
        cfg.tract.topology = VocalTractTopology::ParallelFormantBank;
        cfg.tract.nasal_coupling = 0.25;
        cfg.breath.level_db = -26.0;
        cfg.mix.stereo_width = 1.1;
        cfg.mod_slots[0] = ModSlot {
            enabled: true,
            source: ModSource::LfoSine,
            target: ModTarget::MorphY,
            depth: 0.35,
            rate_hz: 0.45,
            manual_value: 0.0,
        };
        cfg
    }

    pub fn robotic_tube_lead() -> Self {
        let mut cfg = Self::default();
        cfg.tube.material = TubeMaterial::BrassHorn;
        cfg.tube.length_m = 1.55;
        cfg.tube.reflection_coeff = 0.72;
        cfg.driver.model = DriverModel::PiezoTube;
        cfg.driver.drive_db = 16.0;
        cfg.morph.formant_shift_st = -2.5;
        cfg.morph.bandwidth_scale = 0.58;
        cfg.tract.topology = VocalTractTopology::KellyLochbaum;
        cfg.tract.section_count = 10;
        cfg.breath.level_db = -42.0;
        cfg
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TalkboxError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TalkboxError::InvalidSampleRate);
    }
    Ok(())
}

pub fn compute_morphed_formants(
    x: f64,
    y: f64,
    shift_st: f64,
    bandwidth_scale: f64,
    corners: [VowelPreset; 4],
    sample_rate_hz: f64,
) -> [FormantPeak; MAX_FORMANTS] {
    let cx = clamp_f64(x, 0.0, 1.0);
    let cy = clamp_f64(y, 0.0, 1.0);
    let shift_ratio = semitones_to_ratio(clamp_f64(
        shift_st,
        -MAX_FORMANT_SHIFT_ST,
        MAX_FORMANT_SHIFT_ST,
    ));
    let bw_scale = clamp_f64(bandwidth_scale, MIN_BANDWIDTH_SCALE, MAX_BANDWIDTH_SCALE);
    let nyquist = max_f64(sample_rate_hz * 0.46, 1_000.0);

    let f00 = corners[0].default_formants();
    let f10 = corners[1].default_formants();
    let f01 = corners[2].default_formants();
    let f11 = corners[3].default_formants();

    let mut out = [FormantPeak::new(500.0, 90.0, 0.0); MAX_FORMANTS];
    let mut i = 0;
    while i < MAX_FORMANTS {
        let log_f00 = ln_f64(f00[i].freq_hz);
        let log_f10 = ln_f64(f10[i].freq_hz);
        let log_f01 = ln_f64(f01[i].freq_hz);
        let log_f11 = ln_f64(f11[i].freq_hz);
        let log_fx0 = lerp_f64(log_f00, log_f10, cx);
        let log_fx1 = lerp_f64(log_f01, log_f11, cx);
        let freq_raw = exp_f64(lerp_f64(log_fx0, log_fx1, cy)) * shift_ratio;

        let bw_x0 = lerp_f64(f00[i].bandwidth_hz, f10[i].bandwidth_hz, cx);
        let bw_x1 = lerp_f64(f01[i].bandwidth_hz, f11[i].bandwidth_hz, cx);
        let bw_raw = lerp_f64(bw_x0, bw_x1, cy) * bw_scale;

        let g_x0 = lerp_f64(f00[i].gain_db, f10[i].gain_db, cx);
        let g_x1 = lerp_f64(f01[i].gain_db, f11[i].gain_db, cx);
        let gain_raw = lerp_f64(g_x0, g_x1, cy);

        out[i] = FormantPeak {
            freq_hz: clamp_f64(freq_raw, 80.0, nyquist),
            bandwidth_hz: clamp_f64(bw_raw, 20.0, 1_500.0),
            gain_db: clamp_f64(gain_raw, -40.0, 18.0),
        };
        i += 1;
    }
    out
}

pub fn compute_morphed_area_profile(
    x: f64,
    y: f64,
    corners: [VowelPreset; 4],
) -> [f64; MAX_TRACT_SECTIONS] {
    let cx = clamp_f64(x, 0.0, 1.0);
    let cy = clamp_f64(y, 0.0, 1.0);
    let a00 = corners[0].default_area_profile();
    let a10 = corners[1].default_area_profile();
    let a01 = corners[2].default_area_profile();
    let a11 = corners[3].default_area_profile();

    let mut out = [1.0; MAX_TRACT_SECTIONS];
    let mut i = 0;
    while i < MAX_TRACT_SECTIONS {
        let ax0 = lerp_f64(a00[i], a10[i], cx);
        let ax1 = lerp_f64(a01[i], a11[i], cx);
        out[i] = max_f64(lerp_f64(ax0, ax1, cy), 0.15);
        i += 1;
    }
    out
}

pub fn compute_reflection_coefficients(
    areas: &[f64; MAX_TRACT_SECTIONS],
    section_count: usize,
) -> [f64; MAX_TRACT_SECTIONS] {
    let n = section_count.clamp(MIN_TRACT_SECTIONS, MAX_TRACT_SECTIONS);
    let mut k = [0.0; MAX_TRACT_SECTIONS];
    let mut i = 0;
    while i + 1 < n {
        let a_curr = max_f64(areas[i], 0.05);
        let a_next = max_f64(areas[i + 1], 0.05);
        let denom = a_curr + a_next;
        k[i] = clamp_f64((a_curr - a_next) / max_f64(denom, EPS), -0.94, 0.94);
        i += 1;
    }
    k
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    alpha: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            alpha: one_pole_alpha(time_ms, sample_rate_hz),
        }
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate_hz: f64) {
        self.alpha = one_pole_alpha(time_ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
    }

    #[inline]
    fn step(&mut self, target: f64) -> f64 {
        self.current += (target - self.current) * self.alpha;
        self.current = sanitize_sample(self.current);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    x1: f64,
    y1: f64,
    r: f64,
}

impl DcBlocker {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            x1: 0.0,
            y1: 0.0,
            r: 0.995,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let fc = clamp_f64(cutoff_hz, MIN_DC_BLOCK_HZ, MAX_DC_BLOCK_HZ);
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        self.r = clamp_f64(1.0 - (TWO_PI * fc) / sr, 0.90, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = sanitize_sample(y);
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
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

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let fc = clamp_f64(freq_hz, 20.0, sr * 0.47);
        let qv = clamp_f64(q, 0.25, 20.0);
        let w0 = TWO_PI * fc / sr;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - cos_w) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let fc = clamp_f64(freq_hz, 20.0, sr * 0.47);
        let qv = clamp_f64(q, 0.25, 20.0);
        let w0 = TWO_PI * fc / sr;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w)) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_bandpass_peak(&mut self, freq_hz: f64, bandwidth_hz: f64, sample_rate_hz: f64) {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let fc = clamp_f64(freq_hz, 40.0, sr * 0.47);
        let bw = clamp_f64(bandwidth_hz, 15.0, sr * 0.35);
        let qv = clamp_f64(fc / bw, 0.4, 32.0);
        let w0 = TWO_PI * fc / sr;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_peaking(&mut self, freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let fc = clamp_f64(freq_hz, 30.0, sr * 0.47);
        let qv = clamp_f64(q, 0.25, 24.0);
        let a_lin = pow10_f64(clamp_f64(gain_db, -36.0, 24.0) * 0.025);
        let w0 = TWO_PI * fc / sr;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * qv);
        let inv_a0 = 1.0 / (1.0 + alpha / a_lin);
        self.b0 = (1.0 + alpha * a_lin) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * a_lin) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / a_lin) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        sanitize_sample(y)
    }

    fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let w = TWO_PI * clamp_f64(freq_hz, 1.0, sr * 0.49) / sr;
        let cos1 = cos_f64(w);
        let sin1 = sin_f64(w);
        let cos2 = cos_f64(2.0 * w);
        let sin2 = sin_f64(2.0 * w);

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f64(den_re * den_re + den_im * den_im, EPS);
        linear_to_db(sqrt_f64(num_sq / den_sq))
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    attack_alpha: f64,
    release_alpha: f64,
    level: f64,
}

impl EnvelopeFollower {
    fn new(attack_ms: f64, release_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            attack_alpha: one_pole_alpha(attack_ms, sample_rate_hz),
            release_alpha: one_pole_alpha(release_ms, sample_rate_hz),
            level: 0.0,
        }
    }

    fn set_times(&mut self, attack_ms: f64, release_ms: f64, sample_rate_hz: f64) {
        self.attack_alpha = one_pole_alpha(attack_ms, sample_rate_hz);
        self.release_alpha = one_pole_alpha(release_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.level = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mag = abs_f64(x);
        let a = if mag > self.level {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        self.level += (mag - self.level) * a;
        self.level = sanitize_sample(self.level);
        self.level
    }
}

#[derive(Debug, Clone, Copy)]
struct LfoOscillator {
    phase: f64,
}

impl LfoOscillator {
    fn new(initial_phase: f64) -> Self {
        Self {
            phase: initial_phase - floor_f64(initial_phase),
        }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    #[inline]
    fn next_sine(&mut self, rate_hz: f64, sample_rate_hz: f64) -> f64 {
        let out = sin_f64(self.phase * TWO_PI);
        self.advance(rate_hz, sample_rate_hz);
        out
    }

    #[inline]
    fn next_triangle(&mut self, rate_hz: f64, sample_rate_hz: f64) -> f64 {
        let p = self.phase;
        let out = if p < 0.25 {
            4.0 * p
        } else if p < 0.75 {
            2.0 - 4.0 * p
        } else {
            4.0 * p - 4.0
        };
        self.advance(rate_hz, sample_rate_hz);
        out
    }

    #[inline]
    fn advance(&mut self, rate_hz: f64, sample_rate_hz: f64) {
        let inc = clamp_f64(rate_hz, 0.0, 40.0) / max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= floor_f64(self.phase);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BreathNoiseSource {
    state: u64,
    bandpass: BiquadFilter,
}

impl BreathNoiseSource {
    fn new(cfg: BreathNoiseConfig, sample_rate_hz: f64) -> Self {
        let mut bp = BiquadFilter::identity();
        let bw = max_f64(cfg.center_hz / max_f64(cfg.q_factor, 0.3), 80.0);
        bp.set_bandpass_peak(cfg.center_hz, bw, sample_rate_hz);
        Self {
            state: 0x9e37_79b9_7f4a_7c15,
            bandpass: bp,
        }
    }

    fn update(&mut self, cfg: BreathNoiseConfig, sample_rate_hz: f64) {
        let bw = max_f64(cfg.center_hz / max_f64(cfg.q_factor, 0.3), 80.0);
        self.bandpass
            .set_bandpass_peak(cfg.center_hz, bw, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0x9e37_79b9_7f4a_7c15;
        self.bandpass.reset();
    }

    #[inline]
    fn next_white(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        let norm = (x >> 11) as f64 / ((1u64 << 53) as f64);
        norm * 2.0 - 1.0
    }

    #[inline]
    fn process(&mut self, env: f64, cfg: BreathNoiseConfig) -> f64 {
        let white = self.next_white();
        let shaped = self.bandpass.process(white);
        let level_lin = db_to_linear(cfg.level_db);
        let follow = lerp_f64(1.0, clamp_f64(env * 2.5, 0.0, 1.5), cfg.envelope_follow);
        shaped * level_lin * follow
    }
}

#[derive(Debug, Clone, Copy)]
struct CompressionDriverStage {
    hp: BiquadFilter,
    lp: BiquadFilter,
    presence: BiquadFilter,
    thermal_env: EnvelopeFollower,
    last_gr_db: f64,
}

impl CompressionDriverStage {
    fn new(cfg: DriverConfig, sample_rate_hz: f64) -> Self {
        let mut stage = Self {
            hp: BiquadFilter::identity(),
            lp: BiquadFilter::identity(),
            presence: BiquadFilter::identity(),
            thermal_env: EnvelopeFollower::new(15.0, 180.0, sample_rate_hz),
            last_gr_db: 0.0,
        };
        stage.update(cfg, sample_rate_hz);
        stage
    }

    fn update(&mut self, cfg: DriverConfig, sample_rate_hz: f64) {
        self.hp
            .set_highpass(cfg.model.highpass_hz(), 0.72, sample_rate_hz);
        let lp_q = lerp_f64(0.95, 0.55, cfg.cone_damping);
        self.lp
            .set_lowpass(cfg.horn_cutoff_hz, lp_q, sample_rate_hz);
        self.presence
            .set_peaking(1_850.0, 1.2, cfg.model.presence_boost_db(), sample_rate_hz);
        self.thermal_env.set_times(15.0, 180.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        self.presence.reset();
        self.thermal_env.reset();
        self.last_gr_db = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, cfg: DriverConfig) -> f64 {
        let pre = self.presence.process(self.hp.process(x));
        let env = self.thermal_env.process(pre);
        let comp_gain = 1.0 / (1.0 + env * cfg.thermal_compression * 2.2);
        self.last_gr_db = linear_to_db(comp_gain);
        let drive_lin = db_to_linear(cfg.drive_db);
        let asym = cfg.asymmetry + cfg.model.saturation_bias();
        let driven = soft_clip_driver(pre * comp_gain, drive_lin, asym);
        self.lp.process(driven)
    }
}

#[derive(Debug, Clone)]
struct AcousticTubeWaveguide {
    buffer: [f64; MAX_TUBE_DELAY_SAMPLES],
    write_pos: usize,
    wall_lp: f64,
    dispersion_z: f64,
    wall_alpha: f64,
    last_delay_samples: f64,
}

impl AcousticTubeWaveguide {
    fn new(cfg: TubeGeometryConfig, sample_rate_hz: f64) -> Self {
        let mut tube = Self {
            buffer: [0.0; MAX_TUBE_DELAY_SAMPLES],
            write_pos: 0,
            wall_lp: 0.0,
            dispersion_z: 0.0,
            wall_alpha: 0.3,
            last_delay_samples: 32.0,
        };
        tube.update(cfg, sample_rate_hz);
        tube
    }

    fn update(&mut self, cfg: TubeGeometryConfig, sample_rate_hz: f64) {
        let sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        let cutoff = cfg.material.wall_cutoff_hz() * lerp_f64(1.0, 0.58, cfg.bend_factor);
        self.wall_alpha = clamp_f64(1.0 - exp_f64(-TWO_PI * cutoff / sr), 0.02, 0.98);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_TUBE_DELAY_SAMPLES];
        self.write_pos = 0;
        self.wall_lp = 0.0;
        self.dispersion_z = 0.0;
    }

    #[inline]
    fn read_fractional(&self, delay_samples: f64) -> f64 {
        let max_d = (MAX_TUBE_DELAY_SAMPLES - 4) as f64;
        let d = clamp_f64(delay_samples, 2.0, max_d);
        let int_part = floor_f64(d);
        let frac = d - int_part;
        let base = int_part as usize;

        let idx1 = (self.write_pos + MAX_TUBE_DELAY_SAMPLES - base) % MAX_TUBE_DELAY_SAMPLES;
        let idx0 = (idx1 + 1) % MAX_TUBE_DELAY_SAMPLES;
        let idx2 = (idx1 + MAX_TUBE_DELAY_SAMPLES - 1) % MAX_TUBE_DELAY_SAMPLES;
        let idx3 = (idx1 + MAX_TUBE_DELAY_SAMPLES - 2) % MAX_TUBE_DELAY_SAMPLES;

        lagrange3_interp(
            self.buffer[idx0],
            self.buffer[idx1],
            self.buffer[idx2],
            self.buffer[idx3],
            frac,
        )
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        length_m: f64,
        cfg: TubeGeometryConfig,
        sample_rate_hz: f64,
    ) -> f64 {
        let c = speed_of_sound_m_s(cfg.air_temp_c);
        let eff_len = clamp_f64(length_m, MIN_TUBE_LENGTH_M, MAX_TUBE_LENGTH_M);
        let delay_samples = (eff_len / c) * max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
        self.last_delay_samples =
            clamp_f64(delay_samples, 2.0, (MAX_TUBE_DELAY_SAMPLES - 4) as f64);

        let delayed = self.read_fractional(self.last_delay_samples);
        self.wall_lp += (delayed - self.wall_lp) * self.wall_alpha;
        let disp_a = clamp_f64(
            cfg.material.dispersion_amount() + cfg.bend_factor * 0.2,
            0.0,
            0.65,
        );
        let dispersed = disp_a * (self.wall_lp - self.dispersion_z) + self.dispersion_z;
        self.dispersion_z = sanitize_sample(self.wall_lp - disp_a * dispersed);

        let damping = clamp_f64(
            cfg.material.damping_factor() * cfg.diameter_damping_scale(),
            0.55,
            0.992,
        );
        let fb = clamp_f64(cfg.reflection_coeff, -0.92, 0.92) * damping;
        let into_tube = sanitize_sample(tanh_f64(input + dispersed * fb));

        self.buffer[self.write_pos] = into_tube;
        self.write_pos = (self.write_pos + 1) % MAX_TUBE_DELAY_SAMPLES;

        sanitize_sample(dispersed * damping + input * 0.18)
    }
}

#[derive(Debug, Clone, Copy)]
struct KellyLochbaumTract {
    forward: [f64; MAX_TRACT_SECTIONS],
    backward: [f64; MAX_TRACT_SECTIONS],
    nasal_state: f64,
    lip_lp: f64,
    reflections: [f64; MAX_TRACT_SECTIONS],
    section_count: usize,
}

impl KellyLochbaumTract {
    fn new(cfg: VocalTractConfig) -> Self {
        let mut tract = Self {
            forward: [0.0; MAX_TRACT_SECTIONS],
            backward: [0.0; MAX_TRACT_SECTIONS],
            nasal_state: 0.0,
            lip_lp: 0.0,
            reflections: [0.0; MAX_TRACT_SECTIONS],
            section_count: cfg
                .section_count
                .clamp(MIN_TRACT_SECTIONS, MAX_TRACT_SECTIONS),
        };
        tract.set_areas(&cfg.area_profile, cfg.section_count);
        tract
    }

    fn set_areas(&mut self, areas: &[f64; MAX_TRACT_SECTIONS], section_count: usize) {
        self.section_count = section_count.clamp(MIN_TRACT_SECTIONS, MAX_TRACT_SECTIONS);
        self.reflections = compute_reflection_coefficients(areas, self.section_count);
    }

    fn reset(&mut self) {
        self.forward = [0.0; MAX_TRACT_SECTIONS];
        self.backward = [0.0; MAX_TRACT_SECTIONS];
        self.nasal_state = 0.0;
        self.lip_lp = 0.0;
    }

    #[inline]
    fn process(&mut self, glottal_in: f64, cfg: VocalTractConfig, nasal_mod: f64) -> f64 {
        let n = self.section_count;
        let glottis_r = clamp_f64(cfg.glottis_reflection, -0.96, 0.96);
        let lip_r = clamp_f64(cfg.lip_reflection, -0.96, 0.96);
        let nasal_c = clamp_f64(cfg.nasal_coupling + nasal_mod, 0.0, 1.0);

        let mut new_fwd = self.forward;
        let mut new_bwd = self.backward;

        new_fwd[0] = sanitize_sample(glottal_in + glottis_r * self.backward[0]);

        let mid = n / 2;
        let mut i = 0;
        while i + 1 < n {
            let k = self.reflections[i];
            let f_in = self.forward[i];
            let b_in = self.backward[i + 1];
            let w = k * (f_in - b_in);
            let f_out = f_in - w;
            let b_out = b_in + w;
            if i == mid && nasal_c > 0.001 {
                let bleed = (f_out + b_out) * 0.18 * nasal_c;
                self.nasal_state = sanitize_sample(self.nasal_state * 0.82 + bleed * 0.35);
                new_fwd[i + 1] = sanitize_sample((f_out - bleed) * 0.985);
                new_bwd[i] = sanitize_sample((b_out - bleed) * 0.985);
            } else {
                new_fwd[i + 1] = sanitize_sample(f_out * 0.985);
                new_bwd[i] = sanitize_sample(b_out * 0.985);
            }
            i += 1;
        }

        let mouth_out = self.forward[n - 1];
        new_bwd[n - 1] = sanitize_sample(lip_r * mouth_out);

        self.forward = new_fwd;
        self.backward = new_bwd;

        let lip_diff = mouth_out - self.lip_lp;
        self.lip_lp = sanitize_sample(mouth_out * 0.72 + self.lip_lp * 0.28);
        sanitize_sample(lip_diff * 0.65 + mouth_out * 0.55 + self.nasal_state * nasal_c)
    }
}

#[derive(Debug, Clone, Copy)]
struct ParallelFormantBank {
    filters: [BiquadFilter; MAX_FORMANTS],
    active_formants: [FormantPeak; MAX_FORMANTS],
}

impl ParallelFormantBank {
    fn new(formants: [FormantPeak; MAX_FORMANTS], sample_rate_hz: f64) -> Self {
        let mut bank = Self {
            filters: [BiquadFilter::identity(); MAX_FORMANTS],
            active_formants: formants,
        };
        bank.update(formants, sample_rate_hz);
        bank
    }

    fn update(&mut self, formants: [FormantPeak; MAX_FORMANTS], sample_rate_hz: f64) {
        self.active_formants = formants;
        let mut i = 0;
        while i < MAX_FORMANTS {
            self.filters[i].set_bandpass_peak(
                formants[i].freq_hz,
                formants[i].bandwidth_hz,
                sample_rate_hz,
            );
            i += 1;
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_FORMANTS {
            self.filters[i].reset();
            i += 1;
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut sum = 0.0;
        let mut i = 0;
        while i < MAX_FORMANTS {
            let g = db_to_linear(self.active_formants[i].gain_db);
            sum += self.filters[i].process(x) * g;
            i += 1;
        }
        sanitize_sample(sum * 0.92)
    }

    fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mut power = 0.0;
        let mut i = 0;
        while i < MAX_FORMANTS {
            let g = db_to_linear(self.active_formants[i].gain_db);
            let f_db = self.filters[i].magnitude_db(freq_hz, sample_rate_hz);
            let f_lin = db_to_linear(f_db) * g;
            power += f_lin * f_lin;
            i += 1;
        }
        linear_to_db(sqrt_f64(max_f64(power, EPS)))
    }
}

#[derive(Debug, Clone, Copy)]
struct OutputSafetyLimiter {
    env: f64,
    attack_alpha: f64,
    release_alpha: f64,
    last_gr_db: f64,
}

impl OutputSafetyLimiter {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            env: 0.0,
            attack_alpha: one_pole_alpha(0.4, sample_rate_hz),
            release_alpha: one_pole_alpha(65.0, sample_rate_hz),
            last_gr_db: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.attack_alpha = one_pole_alpha(0.4, sample_rate_hz);
        self.release_alpha = one_pole_alpha(65.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.last_gr_db = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, threshold_db: f64) -> (f64, bool) {
        let thr = db_to_linear(clamp_f64(threshold_db, -24.0, 0.0));
        let mag = abs_f64(x);
        let a = if mag > self.env {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        self.env += (mag - self.env) * a;
        let gain = if self.env > thr && self.env > EPS {
            thr / self.env
        } else {
            1.0
        };
        self.last_gr_db = linear_to_db(gain);
        let scaled = x * gain;
        let clipped = abs_f64(scaled) > 0.999;
        let out = clamp_f64(scaled, -0.999, 0.999);
        (sanitize_sample(out), clipped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TalkboxTelemetry {
    pub peak_in_db: f64,
    pub peak_out_db: f64,
    pub rms_out_db: f64,
    pub driver_gr_db: f64,
    pub limiter_gr_db: f64,
    pub active_morph_x: f64,
    pub active_morph_y: f64,
    pub effective_tube_delay_ms: f64,
    pub active_formants_hz: [f64; MAX_FORMANTS],
    pub envelope_level: f64,
    pub clipped_count: usize,
    pub processed_frames: usize,
}

impl Default for TalkboxTelemetry {
    fn default() -> Self {
        Self {
            peak_in_db: -240.0,
            peak_out_db: -240.0,
            rms_out_db: -240.0,
            driver_gr_db: 0.0,
            limiter_gr_db: 0.0,
            active_morph_x: 0.0,
            active_morph_y: 0.0,
            effective_tube_delay_ms: 0.0,
            active_formants_hz: [0.0; MAX_FORMANTS],
            envelope_level: 0.0,
            clipped_count: 0,
            processed_frames: 0,
        }
    }
}

pub struct TalkboxFormantTubeMorphDsp {
    sample_rate_hz: f64,
    config: TalkboxConfig,
    driver: CompressionDriverStage,
    tube_l: AcousticTubeWaveguide,
    tube_r: AcousticTubeWaveguide,
    tract_l: KellyLochbaumTract,
    tract_r: KellyLochbaumTract,
    formants_l: ParallelFormantBank,
    formants_r: ParallelFormantBank,
    breath: BreathNoiseSource,
    env_follower: EnvelopeFollower,
    lfos: [LfoOscillator; MAX_MOD_SLOTS],
    morph_x_smoother: OnePoleSmoother,
    morph_y_smoother: OnePoleSmoother,
    shift_smoother: OnePoleSmoother,
    tube_len_smoother: OnePoleSmoother,
    dry_wet_smoother: OnePoleSmoother,
    gain_smoother: OnePoleSmoother,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    limiter_l: OutputSafetyLimiter,
    limiter_r: OutputSafetyLimiter,
    last_telemetry: TalkboxTelemetry,
    control_counter: usize,
}

impl TalkboxFormantTubeMorphDsp {
    pub fn new(sample_rate_hz: f64, config: TalkboxConfig) -> Result<Self, TalkboxError> {
        config.validate(sample_rate_hz)?;
        let init_formants = compute_morphed_formants(
            config.morph.morph_x,
            config.morph.morph_y,
            config.morph.formant_shift_st,
            config.morph.bandwidth_scale,
            config.morph.vowel_corners,
            sample_rate_hz,
        );
        let mut init_tract_cfg = config.tract;
        init_tract_cfg.area_profile = compute_morphed_area_profile(
            config.morph.morph_x,
            config.morph.morph_y,
            config.morph.vowel_corners,
        );

        let mut dsp = Self {
            sample_rate_hz,
            config,
            driver: CompressionDriverStage::new(config.driver, sample_rate_hz),
            tube_l: AcousticTubeWaveguide::new(config.tube, sample_rate_hz),
            tube_r: AcousticTubeWaveguide::new(config.tube, sample_rate_hz),
            tract_l: KellyLochbaumTract::new(init_tract_cfg),
            tract_r: KellyLochbaumTract::new(init_tract_cfg),
            formants_l: ParallelFormantBank::new(init_formants, sample_rate_hz),
            formants_r: ParallelFormantBank::new(init_formants, sample_rate_hz),
            breath: BreathNoiseSource::new(config.breath, sample_rate_hz),
            env_follower: EnvelopeFollower::new(4.0, 95.0, sample_rate_hz),
            lfos: [
                LfoOscillator::new(0.0),
                LfoOscillator::new(0.25),
                LfoOscillator::new(0.5),
                LfoOscillator::new(0.75),
            ],
            morph_x_smoother: OnePoleSmoother::new(
                config.morph.morph_x,
                config.morph.glide_ms,
                sample_rate_hz,
            ),
            morph_y_smoother: OnePoleSmoother::new(
                config.morph.morph_y,
                config.morph.glide_ms,
                sample_rate_hz,
            ),
            shift_smoother: OnePoleSmoother::new(
                config.morph.formant_shift_st,
                config.morph.glide_ms,
                sample_rate_hz,
            ),
            tube_len_smoother: OnePoleSmoother::new(config.tube.length_m, 25.0, sample_rate_hz),
            dry_wet_smoother: OnePoleSmoother::new(config.mix.dry_wet, 8.0, sample_rate_hz),
            gain_smoother: OnePoleSmoother::new(
                db_to_linear(config.mix.output_gain_db),
                8.0,
                sample_rate_hz,
            ),
            dc_l: DcBlocker::new(config.mix.dc_block_hz, sample_rate_hz),
            dc_r: DcBlocker::new(config.mix.dc_block_hz, sample_rate_hz),
            limiter_l: OutputSafetyLimiter::new(sample_rate_hz),
            limiter_r: OutputSafetyLimiter::new(sample_rate_hz),
            last_telemetry: TalkboxTelemetry::default(),
            control_counter: 0,
        };
        dsp.refresh_telemetry(0.0, 0.0, 0.0, 0, 0);
        Ok(dsp)
    }

    pub fn config(&self) -> &TalkboxConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn telemetry(&self) -> TalkboxTelemetry {
        self.last_telemetry
    }

    pub fn reset(&mut self) {
        self.driver.reset();
        self.tube_l.reset();
        self.tube_r.reset();
        self.tract_l.reset();
        self.tract_r.reset();
        self.formants_l.reset();
        self.formants_r.reset();
        self.breath.reset();
        self.env_follower.reset();
        let mut i = 0;
        while i < MAX_MOD_SLOTS {
            self.lfos[i].reset();
            i += 1;
        }
        self.morph_x_smoother.snap(self.config.morph.morph_x);
        self.morph_y_smoother.snap(self.config.morph.morph_y);
        self.shift_smoother.snap(self.config.morph.formant_shift_st);
        self.tube_len_smoother.snap(self.config.tube.length_m);
        self.dry_wet_smoother.snap(self.config.mix.dry_wet);
        self.gain_smoother
            .snap(db_to_linear(self.config.mix.output_gain_db));
        self.dc_l.reset();
        self.dc_r.reset();
        self.limiter_l.reset();
        self.limiter_r.reset();
        self.control_counter = 0;
        self.last_telemetry = TalkboxTelemetry::default();
    }

    pub fn set_config(&mut self, config: TalkboxConfig) -> Result<(), TalkboxError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.driver.update(config.driver, self.sample_rate_hz);
        self.tube_l.update(config.tube, self.sample_rate_hz);
        self.tube_r.update(config.tube, self.sample_rate_hz);
        self.breath.update(config.breath, self.sample_rate_hz);
        self.morph_x_smoother
            .set_time_ms(config.morph.glide_ms, self.sample_rate_hz);
        self.morph_y_smoother
            .set_time_ms(config.morph.glide_ms, self.sample_rate_hz);
        self.shift_smoother
            .set_time_ms(config.morph.glide_ms, self.sample_rate_hz);
        self.dc_l
            .set_cutoff(config.mix.dc_block_hz, self.sample_rate_hz);
        self.dc_r
            .set_cutoff(config.mix.dc_block_hz, self.sample_rate_hz);
        self.update_resonators(
            self.morph_x_smoother.current,
            self.morph_y_smoother.current,
            self.shift_smoother.current,
        );
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), TalkboxError> {
        self.config.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.driver.update(self.config.driver, sample_rate_hz);
        self.tube_l.update(self.config.tube, sample_rate_hz);
        self.tube_r.update(self.config.tube, sample_rate_hz);
        self.breath.update(self.config.breath, sample_rate_hz);
        self.env_follower.set_times(4.0, 95.0, sample_rate_hz);
        self.morph_x_smoother
            .set_time_ms(self.config.morph.glide_ms, sample_rate_hz);
        self.morph_y_smoother
            .set_time_ms(self.config.morph.glide_ms, sample_rate_hz);
        self.shift_smoother
            .set_time_ms(self.config.morph.glide_ms, sample_rate_hz);
        self.tube_len_smoother.set_time_ms(25.0, sample_rate_hz);
        self.dry_wet_smoother.set_time_ms(8.0, sample_rate_hz);
        self.gain_smoother.set_time_ms(8.0, sample_rate_hz);
        self.dc_l
            .set_cutoff(self.config.mix.dc_block_hz, sample_rate_hz);
        self.dc_r
            .set_cutoff(self.config.mix.dc_block_hz, sample_rate_hz);
        self.limiter_l.set_sample_rate(sample_rate_hz);
        self.limiter_r.set_sample_rate(sample_rate_hz);
        self.update_resonators(
            self.morph_x_smoother.current,
            self.morph_y_smoother.current,
            self.shift_smoother.current,
        );
        Ok(())
    }

    pub fn set_morph_xy(&mut self, x: f64, y: f64) -> Result<(), TalkboxError> {
        if !x.is_finite() || !y.is_finite() || x < 0.0 || x > 1.0 || y < 0.0 || y > 1.0 {
            return Err(TalkboxError::InvalidMorphPosition);
        }
        self.config.morph.morph_x = x;
        self.config.morph.morph_y = y;
        Ok(())
    }

    pub fn set_formant_shift_st(&mut self, shift_st: f64) -> Result<(), TalkboxError> {
        if !shift_st.is_finite() || abs_f64(shift_st) > MAX_FORMANT_SHIFT_ST {
            return Err(TalkboxError::InvalidFormantConfig);
        }
        self.config.morph.formant_shift_st = shift_st;
        Ok(())
    }

    pub fn set_tube_length_m(&mut self, length_m: f64) -> Result<(), TalkboxError> {
        if !length_m.is_finite() || length_m < MIN_TUBE_LENGTH_M || length_m > MAX_TUBE_LENGTH_M {
            return Err(TalkboxError::InvalidTubeGeometry);
        }
        self.config.tube.length_m = length_m;
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), TalkboxError> {
        if !dry_wet.is_finite() || dry_wet < 0.0 || dry_wet > 1.0 {
            return Err(TalkboxError::InvalidDryWetMix);
        }
        self.config.mix.dry_wet = dry_wet;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), TalkboxError> {
        if !gain_db.is_finite() || gain_db < MIN_OUTPUT_GAIN_DB || gain_db > MAX_OUTPUT_GAIN_DB {
            return Err(TalkboxError::InvalidOutputGain);
        }
        self.config.mix.output_gain_db = gain_db;
        Ok(())
    }

    pub fn set_vowel_preset(&mut self, preset: VowelPreset) {
        let (x, y) = preset.morph_coords();
        self.config.morph.morph_x = x;
        self.config.morph.morph_y = y;
    }

    pub fn set_mod_slot(&mut self, index: usize, slot: ModSlot) -> Result<(), TalkboxError> {
        if index >= MAX_MOD_SLOTS {
            return Err(TalkboxError::InvalidModulationSlot);
        }
        slot.validate()?;
        self.config.mod_slots[index] = slot;
        Ok(())
    }

    pub fn estimate_latency_samples(&self) -> usize {
        let c = speed_of_sound_m_s(self.config.tube.air_temp_c);
        let d = (self.config.tube.length_m / c) * self.sample_rate_hz;
        clamp_f64(d, 0.0, MAX_TUBE_DELAY_SAMPLES as f64) as usize
    }

    pub fn estimate_frequency_response_db(&self, freq_hz: f64) -> f64 {
        let f = clamp_f64(freq_hz, 20.0, self.sample_rate_hz * 0.48);
        let formant_db = self.formants_l.magnitude_db(f, self.sample_rate_hz);
        let tube_f0 = self.config.tube.fundamental_hz();
        let phase = TWO_PI * f / max_f64(tube_f0, 20.0);
        let cavity_ripple = 2.0 * abs_f64(self.config.tube.reflection_coeff) * cos_f64(phase);
        formant_db + cavity_ripple
    }

    fn evaluate_modulation(&mut self, env: f64) -> (f64, f64, f64, f64, f64, f64) {
        let mut mx = 0.0;
        let mut my = 0.0;
        let mut fs = 0.0;
        let mut tl = 0.0;
        let mut bn = 0.0;
        let mut nc = 0.0;
        let mut i = 0;
        while i < MAX_MOD_SLOTS {
            let slot = self.config.mod_slots[i];
            if slot.enabled {
                let raw = match slot.source {
                    ModSource::EnvelopeFollower => clamp_f64(env * 2.4, 0.0, 1.0),
                    ModSource::LfoSine => self.lfos[i].next_sine(slot.rate_hz, self.sample_rate_hz),
                    ModSource::LfoTriangle => {
                        self.lfos[i].next_triangle(slot.rate_hz, self.sample_rate_hz)
                    }
                    ModSource::ManualExpression => slot.manual_value,
                };
                let delta = raw * slot.depth;
                match slot.target {
                    ModTarget::MorphX => mx += delta,
                    ModTarget::MorphY => my += delta,
                    ModTarget::FormantShift => fs += delta * 6.0,
                    ModTarget::TubeLength => tl += delta * 0.45,
                    ModTarget::BreathNoise => bn += delta,
                    ModTarget::NasalCoupling => nc += delta * 0.5,
                }
            }
            i += 1;
        }
        (mx, my, fs, tl, bn, nc)
    }

    fn update_resonators(&mut self, morph_x: f64, morph_y: f64, shift_st: f64) {
        let formants = compute_morphed_formants(
            morph_x,
            morph_y,
            shift_st,
            self.config.morph.bandwidth_scale,
            self.config.morph.vowel_corners,
            self.sample_rate_hz,
        );
        self.formants_l.update(formants, self.sample_rate_hz);
        self.formants_r.update(formants, self.sample_rate_hz);

        let areas = compute_morphed_area_profile(morph_x, morph_y, self.config.morph.vowel_corners);
        self.tract_l
            .set_areas(&areas, self.config.tract.section_count);
        self.tract_r
            .set_areas(&areas, self.config.tract.section_count);
    }

    fn route_tract(
        topology: VocalTractTopology,
        tract: &mut KellyLochbaumTract,
        formants: &mut ParallelFormantBank,
        input: f64,
        tract_cfg: VocalTractConfig,
        nasal_mod: f64,
    ) -> f64 {
        match topology {
            VocalTractTopology::KellyLochbaum => tract.process(input, tract_cfg, nasal_mod),
            VocalTractTopology::ParallelFormantBank => formants.process(input),
            VocalTractTopology::HybridTubeFormant => {
                let k_out = tract.process(input, tract_cfg, nasal_mod);
                let f_out = formants.process(input);
                lerp_f64(f_out, k_out, tract_cfg.tract_mix)
            }
        }
    }

    fn refresh_telemetry(
        &mut self,
        peak_in: f64,
        peak_out: f64,
        rms_out: f64,
        clipped_count: usize,
        frames: usize,
    ) {
        let mut hz = [0.0; MAX_FORMANTS];
        let mut i = 0;
        while i < MAX_FORMANTS {
            hz[i] = self.formants_l.active_formants[i].freq_hz;
            i += 1;
        }
        let delay_ms =
            (self.tube_l.last_delay_samples / max_f64(self.sample_rate_hz, 1.0)) * 1_000.0;
        self.last_telemetry = TalkboxTelemetry {
            peak_in_db: linear_to_db(peak_in),
            peak_out_db: linear_to_db(peak_out),
            rms_out_db: linear_to_db(rms_out),
            driver_gr_db: self.driver.last_gr_db,
            limiter_gr_db: min_f64(self.limiter_l.last_gr_db, self.limiter_r.last_gr_db),
            active_morph_x: self.morph_x_smoother.current,
            active_morph_y: self.morph_y_smoother.current,
            effective_tube_delay_ms: delay_ms,
            active_formants_hz: hz,
            envelope_level: self.env_follower.level,
            clipped_count,
            processed_frames: frames,
        };
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (l, _r) = self.process_stereo_sample(input, input);
        l
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let mono = 0.5 * (in_l + in_r);
        let env = self.env_follower.process(mono);

        let (mx_m, my_m, fs_m, tl_m, bn_m, nc_m) = self.evaluate_modulation(env);
        let mx = clamp_f64(
            self.morph_x_smoother.step(self.config.morph.morph_x) + mx_m,
            0.0,
            1.0,
        );
        let my = clamp_f64(
            self.morph_y_smoother.step(self.config.morph.morph_y) + my_m,
            0.0,
            1.0,
        );
        let fs = clamp_f64(
            self.shift_smoother.step(self.config.morph.formant_shift_st) + fs_m,
            -MAX_FORMANT_SHIFT_ST,
            MAX_FORMANT_SHIFT_ST,
        );
        let tube_len_l = clamp_f64(
            self.tube_len_smoother.step(self.config.tube.length_m) + tl_m,
            MIN_TUBE_LENGTH_M,
            MAX_TUBE_LENGTH_M,
        );
        let spread_m = 0.03 * clamp_f64(self.config.mix.stereo_width, 0.0, 2.0);
        let tube_len_r = clamp_f64(tube_len_l + spread_m, MIN_TUBE_LENGTH_M, MAX_TUBE_LENGTH_M);

        if self.control_counter % 8 == 0 {
            self.update_resonators(mx, my, fs);
        }
        self.control_counter = self.control_counter.wrapping_add(1);

        let driven = self.driver.process(mono, self.config.driver);
        let mut breath_cfg = self.config.breath;
        breath_cfg.level_db = clamp_f64(
            breath_cfg.level_db + bn_m * 18.0,
            MIN_BREATH_LEVEL_DB,
            MAX_BREATH_LEVEL_DB,
        );
        let breath_sig = self.breath.process(env, breath_cfg);
        let exciter = driven + breath_sig;

        let tube_out_l =
            self.tube_l
                .process(exciter, tube_len_l, self.config.tube, self.sample_rate_hz);
        let tube_out_r =
            self.tube_r
                .process(exciter, tube_len_r, self.config.tube, self.sample_rate_hz);

        let wet_l = Self::route_tract(
            self.config.tract.topology,
            &mut self.tract_l,
            &mut self.formants_l,
            tube_out_l,
            self.config.tract,
            nc_m,
        );
        let wet_r = Self::route_tract(
            self.config.tract.topology,
            &mut self.tract_r,
            &mut self.formants_r,
            tube_out_r,
            self.config.tract,
            nc_m,
        );

        let mid = 0.5 * (wet_l + wet_r);
        let side = 0.5 * (wet_l - wet_r) * self.config.mix.stereo_width;
        let width_l = mid + side;
        let width_r = mid - side;

        let mix = self.dry_wet_smoother.step(self.config.mix.dry_wet);
        let gain = self
            .gain_smoother
            .step(db_to_linear(self.config.mix.output_gain_db));

        let mixed_l = self.dc_l.process(lerp_f64(in_l, width_l, mix) * gain);
        let mixed_r = self.dc_r.process(lerp_f64(in_r, width_r, mix) * gain);

        let (out_l, _) = self
            .limiter_l
            .process(mixed_l, self.config.mix.limiter_threshold_db);
        let (out_r, _) = self
            .limiter_r
            .process(mixed_r, self.config.mix.limiter_threshold_db);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<TalkboxTelemetry, TalkboxError> {
        if input.len() != output.len() {
            return Err(TalkboxError::BufferLengthMismatch);
        }
        if input.is_empty() || input.len() > MAX_BLOCK_SIZE {
            return Err(TalkboxError::InvalidBlockSize);
        }
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut sq_sum = 0.0;
        let mut clipped = 0usize;
        let mut i = 0;
        while i < input.len() {
            let x = input[i];
            if !x.is_finite() {
                return Err(TalkboxError::NonFiniteInput);
            }
            peak_in = max_f64(peak_in, abs_f64(x));
            let y = self.process_sample(x);
            output[i] = y;
            let ay = abs_f64(y);
            peak_out = max_f64(peak_out, ay);
            sq_sum += y * y;
            if ay >= 0.998 {
                clipped += 1;
            }
            i += 1;
        }
        let rms = sqrt_f64(sq_sum / input.len() as f64);
        self.refresh_telemetry(peak_in, peak_out, rms, clipped, input.len());
        Ok(self.last_telemetry)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<TalkboxTelemetry, TalkboxError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(TalkboxError::BufferLengthMismatch);
        }
        if len == 0 || len > MAX_BLOCK_SIZE {
            return Err(TalkboxError::InvalidBlockSize);
        }
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut sq_sum = 0.0;
        let mut clipped = 0usize;
        let mut i = 0;
        while i < len {
            let xl = in_l[i];
            let xr = in_r[i];
            if !xl.is_finite() || !xr.is_finite() {
                return Err(TalkboxError::NonFiniteInput);
            }
            peak_in = max_f64(peak_in, max_f64(abs_f64(xl), abs_f64(xr)));
            let (yl, yr) = self.process_stereo_sample(xl, xr);
            out_l[i] = yl;
            out_r[i] = yr;
            let ayl = abs_f64(yl);
            let ayr = abs_f64(yr);
            peak_out = max_f64(peak_out, max_f64(ayl, ayr));
            sq_sum += 0.5 * (yl * yl + yr * yr);
            if ayl >= 0.998 || ayr >= 0.998 {
                clipped += 1;
            }
            i += 1;
        }
        let rms = sqrt_f64(sq_sum / len as f64);
        self.refresh_telemetry(peak_in, peak_out, rms, clipped, len);
        Ok(self.last_telemetry)
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<TalkboxTelemetry, TalkboxError> {
        if input.len() != output.len() {
            return Err(TalkboxError::BufferLengthMismatch);
        }
        if input.is_empty() || input.len() > MAX_BLOCK_SIZE {
            return Err(TalkboxError::InvalidBlockSize);
        }
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut sq_sum = 0.0;
        let mut clipped = 0usize;
        let mut i = 0;
        while i < input.len() {
            let x = input[i] as f64;
            if !x.is_finite() {
                return Err(TalkboxError::NonFiniteInput);
            }
            peak_in = max_f64(peak_in, abs_f64(x));
            let y = self.process_sample(x);
            output[i] = y as f32;
            let ay = abs_f64(y);
            peak_out = max_f64(peak_out, ay);
            sq_sum += y * y;
            if ay >= 0.998 {
                clipped += 1;
            }
            i += 1;
        }
        let rms = sqrt_f64(sq_sum / input.len() as f64);
        self.refresh_telemetry(peak_in, peak_out, rms, clipped, input.len());
        Ok(self.last_telemetry)
    }
}
