#![cfg_attr(not(test), no_std)]

use core::fmt;

const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const FRAC_2_PI: f64 = core::f64::consts::FRAC_2_PI;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const TAN_PI_12: f64 = 0.267_949_192_431_122_7;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_CEILING_DB: f64 = -36.0;
const MAX_CEILING_DB: f64 = 6.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_KNEE_WIDTH: f64 = 0.0;
const MAX_KNEE_WIDTH: f64 = 1.0;
const MIN_BIAS: f64 = -0.5;
const MAX_BIAS: f64 = 0.5;
const MIN_DC_CUTOFF_HZ: f64 = 2.0;
const MAX_DC_CUTOFF_HZ: f64 = 80.0;
const MIN_SMOOTH_MS: f64 = 0.0;
const MAX_SMOOTH_MS: f64 = 250.0;
const ADAA_EPS: f64 = 1.0e-5;
const SILENCE_FLOOR_LINEAR: f64 = 1.0e-12;
const SILENCE_FLOOR_DB: f64 = -240.0;
const MAX_METER_PEAK_LINEAR: f64 = 1.0e6;
const DENORMAL_GUARD: f64 = 1.0e-24;
const HALF_BAND_STAGES: usize = 4;

const HB_COEFF_A: [f64; HALF_BAND_STAGES] = [
    0.036_681_502_163_648_017,
    0.274_631_759_379_454_4,
    0.561_098_697_879_195_3,
    0.859_963_960_639_541_6,
];

const HB_COEFF_B: [f64; HALF_BAND_STAGES] = [
    0.136_547_624_631_957_94,
    0.423_138_617_436_567_1,
    0.708_972_075_319_487_7,
    0.946_207_553_930_040_2,
];

#[inline]
pub fn default_sample_rate_hz() -> f64 {
    DEFAULT_SAMPLE_RATE_HZ
}

#[inline]
pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

#[inline]
pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

#[inline]
pub fn silence_floor_db() -> f64 {
    SILENCE_FLOOR_DB
}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
pub fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

#[inline]
pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x.is_nan() || x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn sanitize_f64(x: f64, fallback: f64) -> f64 {
    if !x.is_finite() {
        fallback
    } else if abs_f64(x) < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn copysign_f64(mag: f64, sign: f64) -> f64 {
    let a = abs_f64(mag);
    if sign.to_bits() & (1_u64 << 63) != 0 {
        -a
    } else {
        a
    }
}

#[inline]
pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = (x as i64) as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
pub fn round_f64(x: f64) -> f64 {
    floor_f64(x + 0.5)
}

#[inline]
pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return if x < 0.0 { f64::NAN } else { 0.0 };
    }
    if !x.is_finite() {
        return x;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000_u64);
    let mut i = 0;
    while i < 5 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

#[inline]
pub fn ldexp_f64(x: f64, exp: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    if exp > 1023 {
        return if x > 0.0 {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        };
    }
    if exp < -1022 {
        let shift = exp + 1022;
        if shift < -52 {
            return 0.0;
        }
        let scale = f64::from_bits(1_u64 << 52);
        let sub = f64::from_bits((0x3ff_i64 + shift as i64) as u64) * scale;
        return x * f64::from_bits(0x0010_0000_0000_0000_u64) * (sub / scale);
    }
    x * f64::from_bits(((exp + 1023) as u64) << 52)
}

#[inline]
pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.78 {
        return f64::INFINITY;
    }
    if x < -745.13 {
        return 0.0;
    }
    let k = round_f64(x / LN_2);
    let r = x - k * LN_2;
    let mut p = 1.0_f64;
    let mut n = 12_u32;
    while n >= 1 {
        p = p * (r / (n as f64)) + 1.0;
        n -= 1;
    }
    ldexp_f64(p, k as i32)
}

#[inline]
pub fn ln_f64(x: f64) -> f64 {
    if x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return f64::INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < INV_SQRT_2 {
        m *= 2.0;
        exp -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut poly = 0.0_f64;
    let mut k = 17_i32;
    while k >= 1 {
        poly = poly * t2 + 1.0 / (k as f64);
        k -= 2;
    }
    (exp as f64) * LN_2 + 2.0 * t * poly
}

#[inline]
pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return if db > 0.0 { MAX_METER_PEAK_LINEAR } else { 0.0 };
    }
    if db <= SILENCE_FLOOR_DB {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if !mag.is_finite() || mag <= SILENCE_FLOOR_LINEAR {
        SILENCE_FLOOR_DB
    } else {
        20.0 * ln_f64(mag) * LOG10_E
    }
}

#[inline]
pub fn atan_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    let neg = x < 0.0;
    let mut ax = abs_f64(x);
    let invert = ax > 1.0;
    if invert {
        ax = 1.0 / ax;
    }
    let reduce = ax > TAN_PI_12;
    let u = if reduce {
        (SQRT_3 * ax - 1.0) / (SQRT_3 + ax)
    } else {
        ax
    };
    let u2 = u * u;
    let mut poly = 0.0_f64;
    let mut k = 21_i32;
    while k >= 1 {
        let sign = if ((k - 1) / 2) & 1 == 0 { 1.0 } else { -1.0 };
        poly = poly * u2 + sign / (k as f64);
        k -= 2;
    }
    let mut res = u * poly;
    if reduce {
        res += FRAC_PI_6;
    }
    if invert {
        res = FRAC_PI_2 - res;
    }
    if neg { -res } else { res }
}

#[inline]
pub fn tanh_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    let ax = abs_f64(x);
    if ax > 20.0 {
        return copysign_f64(1.0, x);
    }
    if ax < 1.0e-4 {
        let x2 = x * x;
        return x * (1.0 - x2 * (1.0 / 3.0 - x2 * (2.0 / 15.0)));
    }
    let e2 = exp_f64(-2.0 * ax);
    copysign_f64((1.0 - e2) / (1.0 + e2), x)
}

#[inline]
pub fn ln_cosh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax > 20.0 {
        ax - LN_2
    } else if ax < 1.0e-4 {
        let x2 = x * x;
        0.5 * x2 - x2 * x2 * (1.0 / 12.0)
    } else {
        ax + ln_f64(0.5 * (1.0 + exp_f64(-2.0 * ax)))
    }
}

#[inline]
pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let k = round_f64(x / FRAC_PI_2);
    let r = x - k * FRAC_PI_2;
    let r2 = r * r;
    match ((k as i64) & 3) as u8 {
        0 => sin_poly(r, r2),
        1 => cos_poly(r2),
        2 => -sin_poly(r, r2),
        _ => -cos_poly(r2),
    }
}

#[inline]
pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + FRAC_PI_2)
}

#[inline]
fn sin_poly(r: f64, r2: f64) -> f64 {
    let mut p = -1.0 / 6_227_020_800.0;
    p = p * r2 + 1.0 / 39_916_800.0;
    p = p * r2 - 1.0 / 362_880.0;
    p = p * r2 + 1.0 / 5_040.0;
    p = p * r2 - 1.0 / 120.0;
    p = p * r2 + 1.0 / 6.0;
    p = p * r2 - 1.0;
    -r * p
}

#[inline]
fn cos_poly(r2: f64) -> f64 {
    let mut p = 1.0 / 479_001_600.0;
    p = p * r2 - 1.0 / 3_628_800.0;
    p = p * r2 + 1.0 / 40_320.0;
    p = p * r2 - 1.0 / 720.0;
    p = p * r2 + 1.0 / 24.0;
    p = p * r2 - 0.5;
    p * r2 + 1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidCeilingDb,
    InvalidOutputTrimDb,
    InvalidKneeWidth,
    InvalidMix,
    InvalidBias,
    InvalidDcCutoffHz,
    InvalidSmoothingMs,
    InvalidStereoLink,
    MismatchedBufferLengths,
}

impl SoftClipperError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidDriveDb => "输入驱动增益无效，必须在 -24 dB 至 +36 dB 之间且为有限数值",
            Self::InvalidCeilingDb => "输出天花板无效，必须在 -36 dB 至 +6 dB 之间且为有限数值",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效，必须在 -24 dB 至 +24 dB 之间且为有限数值"
            }
            Self::InvalidKneeWidth => "软拐点宽度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidMix => "干湿混合比例无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidBias => "非对称偏置无效，必须在 -0.5 至 +0.5 之间且为有限数值",
            Self::InvalidDcCutoffHz => {
                "直流阻断截止频率无效，必须在 2 Hz 至 80 Hz 之间且为有限数值"
            }
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0 ms 至 250 ms 之间且为有限数值",
            Self::InvalidStereoLink => "立体声链接系数无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::MismatchedBufferLengths => "左右声道缓冲区长度不一致，无法完成立体声处理",
        }
    }
}

impl fmt::Display for SoftClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipCurve {
    #[default]
    Cubic,
    Atan,
    Tanh,
}

impl ClipCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Cubic => "软拐点三次削波",
            Self::Atan => "反正切软削波",
            Self::Tanh => "双曲正切软削波",
        }
    }

    pub fn eval_unit(&self, u: f64, knee: f64) -> f64 {
        match self {
            Self::Cubic => cubic_soft_knee_eval(u, knee),
            Self::Atan => atan_soft_eval(u),
            Self::Tanh => tanh_f64(u),
        }
    }

    pub fn antiderivative_unit(&self, u: f64, knee: f64) -> f64 {
        match self {
            Self::Cubic => cubic_soft_knee_antiderivative(u, knee),
            Self::Atan => atan_soft_antiderivative(u),
            Self::Tanh => ln_cosh_f64(u),
        }
    }
}

#[inline]
pub fn cubic_soft_knee_eval(u: f64, knee: f64) -> f64 {
    let k = clamp_f64(knee, MIN_KNEE_WIDTH, MAX_KNEE_WIDTH);
    let au = abs_f64(u);
    if k <= 1.0e-6 {
        return copysign_f64(min_f64(au, 1.0), u);
    }
    let t = 1.0 - k;
    let s = 1.0 + 0.5 * k;
    let out = if au <= t {
        au
    } else if au >= s {
        1.0
    } else {
        let z = (au - t) / (1.5 * k);
        t + k * (1.5 * z - 0.5 * z * z * z)
    };
    copysign_f64(out, u)
}

#[inline]
pub fn cubic_soft_knee_antiderivative(u: f64, knee: f64) -> f64 {
    let k = clamp_f64(knee, MIN_KNEE_WIDTH, MAX_KNEE_WIDTH);
    let au = abs_f64(u);
    if k <= 1.0e-6 {
        return if au <= 1.0 { 0.5 * au * au } else { au - 0.5 };
    }
    let t = 1.0 - k;
    let s = 1.0 + 0.5 * k;
    let f_t = 0.5 * t * t;
    if au <= t {
        0.5 * au * au
    } else if au < s {
        let z = (au - t) / (1.5 * k);
        let z2 = z * z;
        f_t + t * (au - t) + 1.5 * k * k * (0.75 * z2 - 0.125 * z2 * z2)
    } else {
        f_t + t * (s - t) + 1.5 * k * k * 0.625 + (au - s)
    }
}

#[inline]
pub fn atan_soft_eval(u: f64) -> f64 {
    FRAC_2_PI * atan_f64(FRAC_PI_2 * u)
}

#[inline]
pub fn atan_soft_antiderivative(u: f64) -> f64 {
    let v = FRAC_PI_2 * u;
    (FRAC_2_PI * FRAC_2_PI) * (v * atan_f64(v) - 0.5 * ln_f64(1.0 + v * v))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    #[default]
    X4,
}

impl OversamplingFactor {
    pub fn ratio(&self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::X1 => "1 倍直通",
            Self::X2 => "2 倍半带多相过采样",
            Self::X4 => "4 倍半带多相过采样",
        }
    }

    pub fn estimated_latency_samples(&self) -> f64 {
        match self {
            Self::X1 => 0.0,
            Self::X2 => 1.75,
            Self::X4 => 2.625,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdaaMode {
    Bypass,
    #[default]
    FirstOrder,
}

impl AdaaMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bypass => "关闭抗混叠",
            Self::FirstOrder => "一阶反导数抗混叠",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StereoMode {
    #[default]
    StereoLinked,
    DualMono,
    MidSide,
}

impl StereoMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声链接",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧声道处理",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperParams {
    pub curve: ClipCurve,
    pub oversampling: OversamplingFactor,
    pub adaa: AdaaMode,
    pub stereo_mode: StereoMode,
    pub drive_db: f64,
    pub ceiling_db: f64,
    pub output_trim_db: f64,
    pub knee_width: f64,
    pub mix: f64,
    pub bias: f64,
    pub auto_bias_center: bool,
    pub dc_block_enabled: bool,
    pub dc_cutoff_hz: f64,
    pub smoothing_ms: f64,
    pub stereo_link: f64,
    pub bypassed: bool,
}

impl Default for SoftClipperParams {
    fn default() -> Self {
        Self {
            curve: ClipCurve::Cubic,
            oversampling: OversamplingFactor::X4,
            adaa: AdaaMode::FirstOrder,
            stereo_mode: StereoMode::StereoLinked,
            drive_db: 0.0,
            ceiling_db: -0.3,
            output_trim_db: 0.0,
            knee_width: 0.6,
            mix: 1.0,
            bias: 0.0,
            auto_bias_center: true,
            dc_block_enabled: true,
            dc_cutoff_hz: 12.0,
            smoothing_ms: 8.0,
            stereo_link: 0.5,
            bypassed: false,
        }
    }
}

#[inline]
fn check_range(val: f64, lo: f64, hi: f64, err: SoftClipperError) -> Result<(), SoftClipperError> {
    if !val.is_finite() || val < lo || val > hi {
        Err(err)
    } else {
        Ok(())
    }
}

impl SoftClipperParams {
    pub fn validate(&self) -> Result<(), SoftClipperError> {
        check_range(
            self.drive_db,
            MIN_DRIVE_DB,
            MAX_DRIVE_DB,
            SoftClipperError::InvalidDriveDb,
        )?;
        check_range(
            self.ceiling_db,
            MIN_CEILING_DB,
            MAX_CEILING_DB,
            SoftClipperError::InvalidCeilingDb,
        )?;
        check_range(
            self.output_trim_db,
            MIN_OUTPUT_TRIM_DB,
            MAX_OUTPUT_TRIM_DB,
            SoftClipperError::InvalidOutputTrimDb,
        )?;
        check_range(
            self.knee_width,
            MIN_KNEE_WIDTH,
            MAX_KNEE_WIDTH,
            SoftClipperError::InvalidKneeWidth,
        )?;
        check_range(self.mix, 0.0, 1.0, SoftClipperError::InvalidMix)?;
        check_range(self.bias, MIN_BIAS, MAX_BIAS, SoftClipperError::InvalidBias)?;
        check_range(
            self.dc_cutoff_hz,
            MIN_DC_CUTOFF_HZ,
            MAX_DC_CUTOFF_HZ,
            SoftClipperError::InvalidDcCutoffHz,
        )?;
        check_range(
            self.smoothing_ms,
            MIN_SMOOTH_MS,
            MAX_SMOOTH_MS,
            SoftClipperError::InvalidSmoothingMs,
        )?;
        check_range(
            self.stereo_link,
            0.0,
            1.0,
            SoftClipperError::InvalidStereoLink,
        )?;
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        Self {
            drive_db: clamp_f64(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB),
            ceiling_db: clamp_f64(self.ceiling_db, MIN_CEILING_DB, MAX_CEILING_DB),
            output_trim_db: clamp_f64(self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB),
            knee_width: clamp_f64(self.knee_width, MIN_KNEE_WIDTH, MAX_KNEE_WIDTH),
            mix: clamp_f64(self.mix, 0.0, 1.0),
            bias: clamp_f64(self.bias, MIN_BIAS, MAX_BIAS),
            dc_cutoff_hz: clamp_f64(self.dc_cutoff_hz, MIN_DC_CUTOFF_HZ, MAX_DC_CUTOFF_HZ),
            smoothing_ms: clamp_f64(self.smoothing_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS),
            stereo_link: clamp_f64(self.stereo_link, 0.0, 1.0),
            ..*self
        }
    }

    pub fn mastering_transparent() -> Self {
        Self {
            drive_db: 2.0,
            knee_width: 0.75,
            dc_cutoff_hz: 10.0,
            smoothing_ms: 10.0,
            stereo_link: 0.7,
            ..Self::default()
        }
    }

    pub fn warm_tape_bias() -> Self {
        Self {
            curve: ClipCurve::Tanh,
            drive_db: 4.5,
            ceiling_db: -0.5,
            output_trim_db: -1.0,
            knee_width: 0.65,
            mix: 0.85,
            bias: 0.14,
            dc_cutoff_hz: 15.0,
            smoothing_ms: 12.0,
            ..Self::default()
        }
    }

    pub fn aggressive_drum_bus() -> Self {
        Self {
            curve: ClipCurve::Atan,
            oversampling: OversamplingFactor::X2,
            stereo_mode: StereoMode::DualMono,
            drive_db: 8.0,
            ceiling_db: -0.2,
            output_trim_db: -2.0,
            knee_width: 0.35,
            mix: 0.7,
            bias: 0.05,
            dc_cutoff_hz: 18.0,
            smoothing_ms: 5.0,
            stereo_link: 0.0,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AllpassSection {
    x_prev: f64,
    y_prev: f64,
}

impl AllpassSection {
    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let output = coeff * (input - self.y_prev) + self.x_prev;
        self.x_prev = input;
        self.y_prev = if abs_f64(output) < DENORMAL_GUARD {
            0.0
        } else {
            output
        };
        self.y_prev
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct HalfBandPolyphase2x {
    up_a: [AllpassSection; HALF_BAND_STAGES],
    up_b: [AllpassSection; HALF_BAND_STAGES],
    down_a: [AllpassSection; HALF_BAND_STAGES],
    down_b: [AllpassSection; HALF_BAND_STAGES],
    down_delay: f64,
}

impl HalfBandPolyphase2x {
    fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn upsample(&mut self, input: f64) -> (f64, f64) {
        let (mut a, mut b) = (input, input);
        let mut i = 0;
        while i < HALF_BAND_STAGES {
            a = self.up_a[i].process(a, HB_COEFF_A[i]);
            b = self.up_b[i].process(b, HB_COEFF_B[i]);
            i += 1;
        }
        (b, a)
    }

    #[inline]
    fn downsample(&mut self, even: f64, odd: f64) -> f64 {
        let (mut a, mut b) = (even, self.down_delay);
        self.down_delay = odd;
        let mut i = 0;
        while i < HALF_BAND_STAGES {
            a = self.down_a[i].process(a, HB_COEFF_A[i]);
            b = self.down_b[i].process(b, HB_COEFF_B[i]);
            i += 1;
        }
        0.5 * (a + b)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PolyphaseOversampler {
    stage1: HalfBandPolyphase2x,
    stage2: HalfBandPolyphase2x,
}

impl PolyphaseOversampler {
    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    #[inline]
    fn upsample_4x(&mut self, input: f64) -> [f64; 4] {
        let (s0, s1) = self.stage1.upsample(input);
        let (y0, y1) = self.stage2.upsample(s0);
        let (y2, y3) = self.stage2.upsample(s1);
        [y0, y1, y2, y3]
    }

    #[inline]
    fn downsample_4x(&mut self, s: [f64; 4]) -> f64 {
        let s0 = self.stage2.downsample(s[0], s[1]);
        let s1 = self.stage2.downsample(s[2], s[3]);
        self.stage1.downsample(s0, s1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DcBlocker {
    coeff: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let fc = clamp_f64(cutoff_hz, MIN_DC_CUTOFF_HZ, MAX_DC_CUTOFF_HZ);
        self.coeff = clamp_f64(exp_f64(-TAU * fc / sr), 0.90, 0.999_95);
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let y = input - self.x_prev + self.coeff * self.y_prev;
        self.x_prev = input;
        self.y_prev = if abs_f64(y) < DENORMAL_GUARD { 0.0 } else { y };
        self.y_prev
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha: 1.0,
        }
    }

    fn set_time_ms(&mut self, sample_rate_hz: f64, smooth_ms: f64) {
        let ms = clamp_f64(smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS);
        let samples = sample_rate_hz * ms * 0.001;
        self.alpha = if ms <= 1.0e-4 || samples <= 1.0 {
            1.0
        } else {
            1.0 - exp_f64(-1.0 / samples)
        };
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current += self.alpha * (self.target - self.current);
        self.current
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AdaaShaperState {
    x_prev: f64,
    f1_prev: f64,
    initialized: bool,
}

impl AdaaShaperState {
    fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn shape_direct(curve: ClipCurve, u: f64, knee: f64, bias: f64, auto_center: bool) -> f64 {
        let offset = if auto_center {
            curve.eval_unit(bias, knee)
        } else {
            0.0
        };
        curve.eval_unit(u + bias, knee) - offset
    }

    #[inline]
    fn process(
        &mut self,
        curve: ClipCurve,
        adaa: AdaaMode,
        u: f64,
        knee: f64,
        bias: f64,
        auto_center: bool,
    ) -> f64 {
        if adaa == AdaaMode::Bypass {
            self.x_prev = u;
            self.initialized = false;
            return Self::shape_direct(curve, u, knee, bias, auto_center);
        }
        let offset = if auto_center {
            curve.eval_unit(bias, knee)
        } else {
            0.0
        };
        let shifted = u + bias;
        let f1 = curve.antiderivative_unit(shifted, knee) - u * offset;
        let out = if !self.initialized {
            self.initialized = true;
            curve.eval_unit(shifted, knee) - offset
        } else if abs_f64(u - self.x_prev) < ADAA_EPS {
            curve.eval_unit(0.5 * (u + self.x_prev) + bias, knee) - offset
        } else {
            (f1 - self.f1_prev) / (u - self.x_prev)
        };
        self.x_prev = u;
        self.f1_prev = f1;
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipperMeterSnapshot {
    pub input_peak_linear: f64,
    pub input_peak_db: f64,
    pub output_peak_linear: f64,
    pub output_peak_db: f64,
    pub peak_reduction_db: f64,
    pub max_peak_reduction_db: f64,
    pub oversampled_peak_linear: f64,
    pub oversampled_peak_db: f64,
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub crest_factor_db: f64,
    pub dc_offset_estimate: f64,
    pub clipped_samples: u64,
    pub processed_samples: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ChannelMeter {
    input_peak: f64,
    output_peak: f64,
    oversampled_peak: f64,
    max_reduction_db: f64,
    last_reduction_db: f64,
    input_energy_sum: f64,
    output_energy_sum: f64,
    output_dc_sum: f64,
    clipped_samples: u64,
    processed_samples: u64,
    peak_decay: f64,
}

impl ChannelMeter {
    fn configure(&mut self, sample_rate_hz: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        self.peak_decay = exp_f64(-1.0 / (sr * 0.25));
    }

    fn reset(&mut self) {
        let decay = self.peak_decay;
        *self = Self::default();
        self.peak_decay = decay;
    }

    #[inline]
    fn record(&mut self, pre_peak: f64, post_peak: f64, dry: f64, wet: f64, ceiling_lin: f64) {
        let in_mag = min_f64(abs_f64(dry), MAX_METER_PEAK_LINEAR);
        let out_mag = min_f64(abs_f64(wet), MAX_METER_PEAK_LINEAR);
        let pre_mag = min_f64(abs_f64(pre_peak), MAX_METER_PEAK_LINEAR);
        let post_mag = min_f64(abs_f64(post_peak), MAX_METER_PEAK_LINEAR);
        self.input_peak = max_f64(self.input_peak * self.peak_decay, in_mag);
        self.output_peak = max_f64(self.output_peak * self.peak_decay, out_mag);
        self.oversampled_peak = max_f64(self.oversampled_peak * self.peak_decay, pre_mag);
        let reduction_db = if pre_mag > post_mag + 1.0e-9 && pre_mag > SILENCE_FLOOR_LINEAR {
            max_f64(
                0.0,
                linear_to_db(pre_mag) - linear_to_db(max_f64(post_mag, SILENCE_FLOOR_LINEAR)),
            )
        } else {
            0.0
        };
        self.last_reduction_db = reduction_db;
        self.max_reduction_db = max_f64(self.max_reduction_db, reduction_db);
        if pre_mag > ceiling_lin * 0.999 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        self.input_energy_sum += dry * dry;
        self.output_energy_sum += wet * wet;
        self.output_dc_sum += wet;
        self.processed_samples = self.processed_samples.saturating_add(1);
    }

    fn snapshot(&self) -> ClipperMeterSnapshot {
        let count = self.processed_samples as f64;
        let in_rms = if count > 0.0 {
            sqrt_f64(self.input_energy_sum / count)
        } else {
            0.0
        };
        let out_rms = if count > 0.0 {
            sqrt_f64(self.output_energy_sum / count)
        } else {
            0.0
        };
        let out_rms_db = linear_to_db(out_rms);
        let out_peak_db = linear_to_db(self.output_peak);
        ClipperMeterSnapshot {
            input_peak_linear: self.input_peak,
            input_peak_db: linear_to_db(self.input_peak),
            output_peak_linear: self.output_peak,
            output_peak_db: out_peak_db,
            peak_reduction_db: self.last_reduction_db,
            max_peak_reduction_db: self.max_reduction_db,
            oversampled_peak_linear: self.oversampled_peak,
            oversampled_peak_db: linear_to_db(self.oversampled_peak),
            input_rms_db: linear_to_db(in_rms),
            output_rms_db: out_rms_db,
            crest_factor_db: if out_rms > SILENCE_FLOOR_LINEAR {
                max_f64(0.0, out_peak_db - out_rms_db)
            } else {
                0.0
            },
            dc_offset_estimate: if count > 0.0 {
                self.output_dc_sum / count
            } else {
                0.0
            },
            clipped_samples: self.clipped_samples,
            processed_samples: self.processed_samples,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperMono {
    sample_rate_hz: f64,
    params: SoftClipperParams,
    oversampler: PolyphaseOversampler,
    shaper: AdaaShaperState,
    dc_blocker: DcBlocker,
    drive_smooth: OnePoleSmoother,
    ceiling_smooth: OnePoleSmoother,
    trim_smooth: OnePoleSmoother,
    mix_smooth: OnePoleSmoother,
    knee_smooth: OnePoleSmoother,
    bias_smooth: OnePoleSmoother,
    meter: ChannelMeter,
}

impl SoftClipperMono {
    pub fn new(sample_rate_hz: f64, params: SoftClipperParams) -> Result<Self, SoftClipperError> {
        check_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            SoftClipperError::InvalidSampleRate,
        )?;
        params.validate()?;
        let mut s = Self {
            sample_rate_hz,
            params,
            oversampler: PolyphaseOversampler::default(),
            shaper: AdaaShaperState::default(),
            dc_blocker: DcBlocker::default(),
            drive_smooth: OnePoleSmoother::new(db_to_linear(params.drive_db)),
            ceiling_smooth: OnePoleSmoother::new(db_to_linear(params.ceiling_db)),
            trim_smooth: OnePoleSmoother::new(db_to_linear(params.output_trim_db)),
            mix_smooth: OnePoleSmoother::new(params.mix),
            knee_smooth: OnePoleSmoother::new(params.knee_width),
            bias_smooth: OnePoleSmoother::new(params.bias),
            meter: ChannelMeter::default(),
        };
        s.reconfigure_internal();
        Ok(s)
    }

    pub fn from_defaults() -> Self {
        let params = SoftClipperParams::default();
        let mut s = Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            params,
            oversampler: PolyphaseOversampler::default(),
            shaper: AdaaShaperState::default(),
            dc_blocker: DcBlocker::default(),
            drive_smooth: OnePoleSmoother::new(db_to_linear(params.drive_db)),
            ceiling_smooth: OnePoleSmoother::new(db_to_linear(params.ceiling_db)),
            trim_smooth: OnePoleSmoother::new(db_to_linear(params.output_trim_db)),
            mix_smooth: OnePoleSmoother::new(params.mix),
            knee_smooth: OnePoleSmoother::new(params.knee_width),
            bias_smooth: OnePoleSmoother::new(params.bias),
            meter: ChannelMeter::default(),
        };
        s.reconfigure_internal();
        s
    }

    fn reconfigure_internal(&mut self) {
        let (sr, ms) = (self.sample_rate_hz, self.params.smoothing_ms);
        self.dc_blocker.configure(sr, self.params.dc_cutoff_hz);
        self.meter.configure(sr);
        let pairs = [
            (&mut self.drive_smooth, db_to_linear(self.params.drive_db)),
            (
                &mut self.ceiling_smooth,
                db_to_linear(self.params.ceiling_db),
            ),
            (
                &mut self.trim_smooth,
                db_to_linear(self.params.output_trim_db),
            ),
            (&mut self.mix_smooth, self.params.mix),
            (&mut self.knee_smooth, self.params.knee_width),
            (&mut self.bias_smooth, self.params.bias),
        ];
        for (sm, target) in pairs {
            sm.set_time_ms(sr, ms);
            sm.target = target;
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), SoftClipperError> {
        check_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            SoftClipperError::InvalidSampleRate,
        )?;
        self.sample_rate_hz = sample_rate_hz;
        self.reconfigure_internal();
        Ok(())
    }

    pub fn set_params(&mut self, params: SoftClipperParams) -> Result<(), SoftClipperError> {
        params.validate()?;
        if params.oversampling != self.params.oversampling {
            self.oversampler.reset();
            self.shaper.reset();
        }
        self.params = params;
        self.reconfigure_internal();
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.drive_smooth.snap(db_to_linear(self.params.drive_db));
        self.ceiling_smooth
            .snap(db_to_linear(self.params.ceiling_db));
        self.trim_smooth
            .snap(db_to_linear(self.params.output_trim_db));
        self.mix_smooth.snap(self.params.mix);
        self.knee_smooth.snap(self.params.knee_width);
        self.bias_smooth.snap(self.params.bias);
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> &SoftClipperParams {
        &self.params
    }

    pub fn latency_samples(&self) -> f64 {
        self.params.oversampling.estimated_latency_samples()
    }

    pub fn reset(&mut self) {
        self.oversampler.reset();
        self.shaper.reset();
        self.dc_blocker.reset();
        self.meter.reset();
        self.snap_parameters();
    }

    pub fn reset_meters(&mut self) {
        self.meter.reset();
    }

    pub fn meter_snapshot(&self) -> ClipperMeterSnapshot {
        self.meter.snapshot()
    }

    #[inline]
    fn shape_one(&mut self, driven: f64, ceiling: f64, knee: f64, bias: f64) -> f64 {
        let norm_in = driven / ceiling;
        self.shaper.process(
            self.params.curve,
            self.params.adaa,
            norm_in,
            knee,
            bias,
            self.params.auto_bias_center,
        ) * ceiling
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize_f64(input, 0.0);
        let drive = self.drive_smooth.next();
        let ceiling = max_f64(self.ceiling_smooth.next(), SILENCE_FLOOR_LINEAR);
        let trim = self.trim_smooth.next();
        let mix = clamp_f64(self.mix_smooth.next(), 0.0, 1.0);
        let knee = clamp_f64(self.knee_smooth.next(), MIN_KNEE_WIDTH, MAX_KNEE_WIDTH);
        let bias = clamp_f64(self.bias_smooth.next(), MIN_BIAS, MAX_BIAS);

        if self.params.bypassed {
            self.meter
                .record(abs_f64(dry), abs_f64(dry), dry, dry, ceiling);
            return dry;
        }

        let mut pre_peak = 0.0;
        let mut post_peak = 0.0;
        let wet_raw = match self.params.oversampling {
            OversamplingFactor::X1 => {
                let driven = dry * drive;
                pre_peak = abs_f64(driven);
                let out = self.shape_one(driven, ceiling, knee, bias);
                post_peak = abs_f64(out);
                out
            }
            OversamplingFactor::X2 => {
                let (u0, u1) = self.oversampler.stage1.upsample(dry * drive);
                let y0 = self.shape_one(u0, ceiling, knee, bias);
                let y1 = self.shape_one(u1, ceiling, knee, bias);
                pre_peak = max_f64(abs_f64(u0), abs_f64(u1));
                post_peak = max_f64(abs_f64(y0), abs_f64(y1));
                self.oversampler.stage1.downsample(y0, y1)
            }
            OversamplingFactor::X4 => {
                let up = self.oversampler.upsample_4x(dry * drive);
                let mut proc_buf = [0.0_f64; 4];
                let mut i = 0;
                while i < 4 {
                    pre_peak = max_f64(pre_peak, abs_f64(up[i]));
                    let y = self.shape_one(up[i], ceiling, knee, bias);
                    post_peak = max_f64(post_peak, abs_f64(y));
                    proc_buf[i] = y;
                    i += 1;
                }
                self.oversampler.downsample_4x(proc_buf)
            }
        };

        let dc_cleaned = if self.params.dc_block_enabled {
            self.dc_blocker.process(wet_raw)
        } else {
            wet_raw
        };
        let out = sanitize_f64(dry + mix * (dc_cleaned * trim - dry), 0.0);
        self.meter.record(pre_peak, post_peak, dry, out, ceiling);
        out
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f32_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample as f64) as f32;
        }
    }

    pub fn process_block_copy(&mut self, input: &[f64], output: &mut [f64]) -> usize {
        let count = if input.len() < output.len() {
            input.len()
        } else {
            output.len()
        };
        let mut i = 0;
        while i < count {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        count
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperStereo {
    left: SoftClipperMono,
    right: SoftClipperMono,
    params: SoftClipperParams,
    sample_rate_hz: f64,
    link_env: f64,
    link_release: f64,
}

impl SoftClipperStereo {
    pub fn new(sample_rate_hz: f64, params: SoftClipperParams) -> Result<Self, SoftClipperError> {
        let left = SoftClipperMono::new(sample_rate_hz, params)?;
        let right = SoftClipperMono::new(sample_rate_hz, params)?;
        Ok(Self {
            left,
            right,
            params,
            sample_rate_hz,
            link_env: 0.0,
            link_release: exp_f64(-1.0 / (sample_rate_hz * 0.02)),
        })
    }

    pub fn from_defaults() -> Self {
        Self {
            left: SoftClipperMono::from_defaults(),
            right: SoftClipperMono::from_defaults(),
            params: SoftClipperParams::default(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            link_env: 0.0,
            link_release: exp_f64(-1.0 / (DEFAULT_SAMPLE_RATE_HZ * 0.02)),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), SoftClipperError> {
        self.left.set_sample_rate(sample_rate_hz)?;
        self.right.set_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.link_release = exp_f64(-1.0 / (sample_rate_hz * 0.02));
        Ok(())
    }

    pub fn set_params(&mut self, params: SoftClipperParams) -> Result<(), SoftClipperError> {
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        self.params = params;
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.left.snap_parameters();
        self.right.snap_parameters();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.link_env = 0.0;
    }

    pub fn reset_meters(&mut self) {
        self.left.reset_meters();
        self.right.reset_meters();
        self.link_env = 0.0;
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> &SoftClipperParams {
        &self.params
    }

    pub fn latency_samples(&self) -> f64 {
        self.left.latency_samples()
    }

    pub fn meter_left(&self) -> ClipperMeterSnapshot {
        self.left.meter_snapshot()
    }

    pub fn meter_right(&self) -> ClipperMeterSnapshot {
        self.right.meter_snapshot()
    }

    pub fn meter_combined(&self) -> ClipperMeterSnapshot {
        let (l, r) = (self.left.meter_snapshot(), self.right.meter_snapshot());
        let input_peak_linear = max_f64(l.input_peak_linear, r.input_peak_linear);
        let output_peak_linear = max_f64(l.output_peak_linear, r.output_peak_linear);
        let oversampled_peak_linear = max_f64(l.oversampled_peak_linear, r.oversampled_peak_linear);
        ClipperMeterSnapshot {
            input_peak_linear,
            input_peak_db: linear_to_db(input_peak_linear),
            output_peak_linear,
            output_peak_db: linear_to_db(output_peak_linear),
            peak_reduction_db: max_f64(l.peak_reduction_db, r.peak_reduction_db),
            max_peak_reduction_db: max_f64(l.max_peak_reduction_db, r.max_peak_reduction_db),
            oversampled_peak_linear,
            oversampled_peak_db: linear_to_db(oversampled_peak_linear),
            input_rms_db: max_f64(l.input_rms_db, r.input_rms_db),
            output_rms_db: max_f64(l.output_rms_db, r.output_rms_db),
            crest_factor_db: max_f64(l.crest_factor_db, r.crest_factor_db),
            dc_offset_estimate: 0.5 * (l.dc_offset_estimate + r.dc_offset_estimate),
            clipped_samples: l.clipped_samples.saturating_add(r.clipped_samples),
            processed_samples: l.processed_samples.saturating_add(r.processed_samples),
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let (l, r) = (sanitize_f64(left_in, 0.0), sanitize_f64(right_in, 0.0));
        if self.params.bypassed || self.params.stereo_mode == StereoMode::DualMono {
            return (self.left.process_sample(l), self.right.process_sample(r));
        }
        if self.params.stereo_mode == StereoMode::MidSide {
            let om = self.left.process_sample((l + r) * INV_SQRT_2);
            let os = self.right.process_sample((l - r) * INV_SQRT_2);
            return ((om + os) * INV_SQRT_2, (om - os) * INV_SQRT_2);
        }
        let drive = db_to_linear(self.params.drive_db);
        let ceiling = max_f64(db_to_linear(self.params.ceiling_db), SILENCE_FLOOR_LINEAR);
        let peak = max_f64(abs_f64(l * drive), abs_f64(r * drive));
        self.link_env = max_f64(peak, self.link_env * self.link_release);
        let w = clamp_f64(self.params.stereo_link, 0.0, 1.0);
        let g = if w > 0.0 && self.link_env > ceiling {
            1.0 - w * (1.0 - ceiling / self.link_env)
        } else {
            1.0
        };
        (
            self.left.process_sample(l * g),
            self.right.process_sample(r * g),
        )
    }

    pub fn process_stereo_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SoftClipperError> {
        if left.len() != right.len() {
            return Err(SoftClipperError::MismatchedBufferLengths);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SoftClipperError> {
        if left.len() != right.len() {
            return Err(SoftClipperError::MismatchedBufferLengths);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_frame(left[i] as f64, right[i] as f64);
            left[i] = ol as f32;
            right[i] = or as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn diagnostics(&self) -> ClipperDiagnostics {
        ClipperDiagnostics {
            curve_label: self.params.curve.label_zh(),
            oversampling_label: self.params.oversampling.label_zh(),
            adaa_label: self.params.adaa.label_zh(),
            stereo_mode_label: self.params.stereo_mode.label_zh(),
            latency_samples: self.latency_samples(),
            oversampling_ratio: self.params.oversampling.ratio(),
            active_drive_db: self.params.drive_db,
            active_ceiling_db: self.params.ceiling_db,
            meter: self.meter_combined(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransferCurvePoint {
    pub input_linear: f64,
    pub output_linear: f64,
    pub slope: f64,
    pub harmonic_distortion_proxy: f64,
}

pub fn sample_transfer_curve(params: &SoftClipperParams, input_linear: f64) -> TransferCurvePoint {
    let p = params.sanitized();
    let drive = db_to_linear(p.drive_db);
    let ceiling = max_f64(db_to_linear(p.ceiling_db), SILENCE_FLOOR_LINEAR);
    let scale = ceiling * db_to_linear(p.output_trim_db);
    let eval = |x: f64| {
        AdaaShaperState::shape_direct(
            p.curve,
            (x * drive) / ceiling,
            p.knee_width,
            p.bias,
            p.auto_bias_center,
        ) * scale
    };
    let h = 1.0e-4;
    let y0 = eval(input_linear);
    let slope = (eval(input_linear + h) - eval(input_linear - h)) / (2.0 * h);
    TransferCurvePoint {
        input_linear,
        output_linear: input_linear + p.mix * (y0 - input_linear),
        slope,
        harmonic_distortion_proxy: abs_f64(
            y0 - input_linear * drive * db_to_linear(p.output_trim_db),
        ),
    }
}

fn run_tone_probe(
    params: SoftClipperParams,
    sample_rate_hz: f64,
    tone_hz: f64,
    amp: f64,
) -> (f64, f64, f64, f64) {
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let f0 = clamp_f64(tone_hz, 20.0, sr * 0.45);
    let mut clipper = match SoftClipperMono::new(sr, params) {
        Ok(c) => c,
        Err(_) => return (0.0, 0.0, 0.0, 0.0),
    };
    clipper.snap_parameters();
    let (total, warmup) = (2048_usize, 512_usize);
    let omega = TAU * f0 / sr;
    let (mut h1_re, mut h1_im, mut h2_re, mut h2_im, mut h3_re, mut h3_im, mut energy) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut n = 0_usize;
    while n < total {
        let p = omega * (n as f64);
        let y = clipper.process_sample(amp * sin_f64(p));
        if n >= warmup {
            h1_re += y * cos_f64(p);
            h1_im -= y * sin_f64(p);
            h2_re += y * cos_f64(2.0 * p);
            h2_im -= y * sin_f64(2.0 * p);
            h3_re += y * cos_f64(3.0 * p);
            h3_im -= y * sin_f64(3.0 * p);
            energy += y * y;
        }
        n += 1;
    }
    let count = (total - warmup) as f64;
    let h1 = sqrt_f64(h1_re * h1_re + h1_im * h1_im);
    let h2 = sqrt_f64(h2_re * h2_re + h2_im * h2_im);
    let h3 = sqrt_f64(h3_re * h3_re + h3_im * h3_im);
    (h1, h2, h3, energy / count)
}

pub fn estimate_alias_suppression_db(
    curve: ClipCurve,
    adaa: AdaaMode,
    oversampling: OversamplingFactor,
    sample_rate_hz: f64,
    drive_db: f64,
    tone_hz: f64,
) -> f64 {
    let params = SoftClipperParams {
        curve,
        oversampling,
        adaa,
        drive_db,
        ceiling_db: 0.0,
        knee_width: 0.5,
        dc_block_enabled: false,
        ..SoftClipperParams::default()
    };
    let (h1, _h2, _h3, avg_power) = run_tone_probe(params, sample_rate_hz, tone_hz, 0.9);
    let count = 1536.0;
    let fund_power = (h1 * h1) * (2.0 / (count * count));
    let residue = max_f64(
        avg_power - fund_power,
        SILENCE_FLOOR_LINEAR * SILENCE_FLOOR_LINEAR,
    );
    max_f64(
        0.0,
        10.0 * ln_f64(max_f64(fund_power, SILENCE_FLOOR_LINEAR) / residue) * LOG10_E,
    )
}

pub fn measure_harmonic_energy_ratio_db(
    curve: ClipCurve,
    drive_db: f64,
    bias: f64,
    sample_rate_hz: f64,
    tone_hz: f64,
) -> (f64, f64) {
    let params = SoftClipperParams {
        curve,
        drive_db,
        ceiling_db: 0.0,
        bias,
        ..SoftClipperParams::default()
    };
    let (h1, h2, h3, _avg) = run_tone_probe(params, sample_rate_hz, tone_hz, 0.8);
    let denom = max_f64(h1, SILENCE_FLOOR_LINEAR);
    (
        linear_to_db(max_f64(h2, SILENCE_FLOOR_LINEAR) / denom),
        linear_to_db(max_f64(h3, SILENCE_FLOOR_LINEAR) / denom),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipperDiagnostics {
    pub curve_label: &'static str,
    pub oversampling_label: &'static str,
    pub adaa_label: &'static str,
    pub stereo_mode_label: &'static str,
    pub latency_samples: f64,
    pub oversampling_ratio: usize,
    pub active_drive_db: f64,
    pub active_ceiling_db: f64,
    pub meter: ClipperMeterSnapshot,
}

#[cfg(test)]
mod tests;
