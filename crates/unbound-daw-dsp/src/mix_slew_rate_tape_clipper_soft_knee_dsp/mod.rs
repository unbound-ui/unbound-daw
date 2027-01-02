#![cfg_attr(not(test), no_std)]

use SlewClipperError as E;
use core::fmt;

const PI: f64 = 3.14159265358979323846264338327950288;
const TWO_PI: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const LN_2: f64 = 0.693147180559945309417232121458176568;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const INV_LN_2: f64 = 1.44269504088896340735992468100189214;
const INV_LN_10: f64 = 0.434294481903251827651128918916605082;
const SQRT_HALF: f64 = 0.707106781186547524400844362104849039;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CEILING_LINEAR: f64 = 0.01;
const MAX_CEILING_LINEAR: f64 = 4.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_TRIM_DB: f64 = -36.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_SLEW_RATE_PER_SEC: f64 = 500.0;
const MAX_SLEW_RATE_PER_SEC: f64 = 500_000.0;
const MIN_DC_BLOCKER_HZ: f64 = 1.0;
const MAX_DC_BLOCKER_HZ: f64 = 80.0;
const MIN_ADAA_EPSILON: f64 = 1.0e-9;
const MAX_ADAA_EPSILON: f64 = 1.0e-2;
const MIN_HEADROOM_SCALE: f64 = 0.25;
const MAX_HEADROOM_SCALE: f64 = 2.0;
const MAX_ASYMMETRY_BIAS: f64 = 0.85;
const MAX_CURVATURE: f64 = 8.0;
const MIN_CURVATURE: f64 = 0.25;
const FLOOR_DB: f64 = -144.0;
const FLOOR_LINEAR: f64 = 1.0e-12;

pub fn default_adaa_epsilon() -> f64 {
    1.0e-5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewClipperError {
    InvalidSampleRate,
    InvalidCeiling,
    InvalidKneeWidth,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidAsymmetryBias,
    InvalidHeadroomScale,
    InvalidSlewRate,
    InvalidSlewKneeRatio,
    InvalidDcBlockerCutoff,
    InvalidAdaaEpsilon,
    InvalidWetMix,
    InvalidStereoLink,
    InvalidCurvature,
    InvalidPreEmphasis,
    NonFiniteSample,
    BufferLengthMismatch,
    EmptyProbeBuffer,
    InvalidProbeRange,
    OddInterleavedLength,
}

impl SlewClipperError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 768000 赫兹范围内",
            Self::InvalidCeiling => "削波上限阈值无效，必须位于 0.01 至 4.0 线性幅度范围内",
            Self::InvalidKneeWidth => "软拐点宽度无效，必须位于 0.0 至 1.0 闭区间内",
            Self::InvalidDriveDb => "输入驱动增益无效，必须位于负 24 至正 36 分贝范围内",
            Self::InvalidOutputTrimDb => "输出电平微调无效，必须位于负 36 至正 24 分贝范围内",
            Self::InvalidAsymmetryBias => "非对称偶次谐波偏置无效，绝对值不能超过 0.85",
            Self::InvalidHeadroomScale => "正负半周动态余量缩放无效，必须位于 0.25 至 2.0 区间内",
            Self::InvalidSlewRate => "压摆率上限无效，必须位于每秒 500 至 500000 单位幅度内",
            Self::InvalidSlewKneeRatio => "压摆率软拐点比例无效，必须位于 0.0 至 0.95 区间内",
            Self::InvalidDcBlockerCutoff => {
                "隔直截止频率无效，须在 1 至 80 赫兹且低于采样率十分之一"
            }
            Self::InvalidAdaaEpsilon => "反导数抗混叠容差无效，必须位于 1e-9 至 1e-2 范围内",
            Self::InvalidWetMix => "干湿混合比例无效，必须位于 0.0 至 1.0 闭区间内",
            Self::InvalidStereoLink => "立体声耦合链接比例无效，必须位于 0.0 至 1.0 闭区间内",
            Self::InvalidCurvature => "饱和曲率系数无效，必须位于 0.25 至 8.0 闭区间内",
            Self::InvalidPreEmphasis => "高频预加重系数无效，必须位于 0.0 至 0.95 闭区间内",
            Self::NonFiniteSample => "检测到非有限音频样本，禁止输入无穷大或非数字值",
            Self::BufferLengthMismatch => "左右声道或输入输出缓冲区长度不一致，无法完成块处理",
            Self::EmptyProbeBuffer => "传输特性探测输出缓冲区不能为空",
            Self::InvalidProbeRange => "传输特性探测范围无效，必须为有限数值且上限大于下限",
            Self::OddInterleavedLength => "立体声交错缓冲区样本总数必须为偶数",
        }
    }
}

impl fmt::Display for SlewClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[inline]
fn check_range(v: f64, lo: f64, hi: f64, err: SlewClipperError) -> Result<(), SlewClipperError> {
    if !v.is_finite() || v < lo || v > hi {
        return Err(err);
    }
    Ok(())
}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
pub fn copysign_f64(mag: f64, sign_src: f64) -> f64 {
    f64::from_bits(
        (mag.to_bits() & 0x7fff_ffff_ffff_ffff) | (sign_src.to_bits() & 0x8000_0000_0000_0000),
    )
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
pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = (x as i64) as f64;
    if x < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return if x == 0.0 { 0.0 } else { f64::NAN };
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) as i64) - 1023;
    let m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let base = 0.59016 + 0.41731 * m;
    let mut guess = if (exp & 1) != 0 {
        base * 1.4142135623730951
    } else {
        base
    };
    guess *= f64::from_bits((((exp >> 1) + 1023) as u64) << 52);
    for _ in 0..6 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_f = floor_f64(x * INV_LN_2 + 0.5);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=16 {
        term *= r / (n as f64);
        sum += term;
    }
    let biased = (k_f as i64) + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::INFINITY;
    }
    sum * f64::from_bits((biased as u64) << 52)
}

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return if x == 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::NAN
        };
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) as i64) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > 1.4142135623730951 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut acc = 0.0;
    for k in 0..14 {
        acc += pow_t / ((2 * k + 1) as f64);
        pow_t *= t2;
    }
    (exp as f64) * LN_2 + 2.0 * acc
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let safe = max_f64(abs_f64(linear), FLOOR_LINEAR);
    max_f64(20.0 * ln_f64(safe) * INV_LN_10, FLOOR_DB)
}

pub fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e_neg = exp_f64(-2.0 * abs_f64(x));
    copysign_f64((1.0 - e_neg) / (1.0 + e_neg), x)
}

pub fn ln_cosh_f64(x: f64) -> f64 {
    let abs_x = abs_f64(x);
    if abs_x > 20.0 {
        return abs_x - LN_2;
    }
    abs_x + ln_f64(0.5 * (1.0 + exp_f64(-2.0 * abs_x)))
}

pub fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return copysign_f64(HALF_PI, x);
    }
    let ax = abs_f64(x);
    let (v, base) = if ax > 1.0 {
        (1.0 / ax, HALF_PI)
    } else {
        (ax, 0.0)
    };
    let (u, off) = if v > 0.4142135623730950488 {
        ((v - 1.0) / (v + 1.0), 0.78539816339744830962)
    } else {
        (v, 0.0)
    };
    let u2 = u * u;
    let (mut term, mut sum) = (u, u);
    for k in 1..=16 {
        term *= -u2;
        sum += term / ((2 * k + 1) as f64);
    }
    let res = off + sum;
    copysign_f64(if base > 0.0 { base - res } else { res }, x)
}

pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let mut r = x - floor_f64((x + PI) / TWO_PI) * TWO_PI;
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    for k in 1..=10 {
        term *= -r2 / (((2 * k) * (2 * k + 1)) as f64);
        sum += term;
    }
    sum
}

pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipperKneeCurve {
    HardClip,
    QuadraticSoftKnee,
    CubicSoftKnee,
    HyperbolicTape,
    AlgebraicTube,
    ArctanTape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaaMode {
    Bypass,
    FirstOrder,
    FirstOrderPreEmphasized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingOrder {
    SlewBeforeClip,
    ClipBeforeSlew,
    SplitSlewAroundClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoMatrixMode {
    LeftRight,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasteringPreset {
    TransparentDigitalClip,
    WarmAnalogTape,
    AggressiveDrumBus,
    AsymmetricTubeMastering,
    GentleVinylSlew,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicSymmetryConfig {
    pub dc_bias_drive: f64,
    pub positive_headroom_scale: f64,
    pub negative_headroom_scale: f64,
    pub dc_blocker_enabled: bool,
    pub dc_blocker_cutoff_hz: f64,
}

impl HarmonicSymmetryConfig {
    pub fn symmetric() -> Self {
        Self {
            dc_bias_drive: 0.0,
            positive_headroom_scale: 1.0,
            negative_headroom_scale: 1.0,
            dc_blocker_enabled: true,
            dc_blocker_cutoff_hz: 12.0,
        }
    }

    pub fn warm_even_bias(bias: f64) -> Self {
        Self {
            dc_bias_drive: bias,
            positive_headroom_scale: 1.0,
            negative_headroom_scale: 0.92,
            dc_blocker_enabled: true,
            dc_blocker_cutoff_hz: 14.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), SlewClipperError> {
        for &(v, lo, hi, err) in &[
            (
                self.dc_bias_drive,
                -MAX_ASYMMETRY_BIAS,
                MAX_ASYMMETRY_BIAS,
                E::InvalidAsymmetryBias,
            ),
            (
                self.positive_headroom_scale,
                MIN_HEADROOM_SCALE,
                MAX_HEADROOM_SCALE,
                E::InvalidHeadroomScale,
            ),
            (
                self.negative_headroom_scale,
                MIN_HEADROOM_SCALE,
                MAX_HEADROOM_SCALE,
                E::InvalidHeadroomScale,
            ),
            (
                self.dc_blocker_cutoff_hz,
                MIN_DC_BLOCKER_HZ,
                MAX_DC_BLOCKER_HZ,
                E::InvalidDcBlockerCutoff,
            ),
        ] {
            check_range(v, lo, hi, err)?;
        }
        if self.dc_blocker_cutoff_hz >= sample_rate_hz * 0.1 {
            return Err(E::InvalidDcBlockerCutoff);
        }
        Ok(())
    }

    pub fn symmetry_index(&self) -> f64 {
        let denom = max_f64(
            self.positive_headroom_scale + self.negative_headroom_scale,
            1.0e-6,
        );
        let scale_diff =
            abs_f64(self.positive_headroom_scale - self.negative_headroom_scale) / denom;
        let bias_norm = abs_f64(self.dc_bias_drive) / MAX_ASYMMETRY_BIAS;
        clamp_f64(0.65 * bias_norm + 0.7 * scale_diff, 0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewRateConfig {
    pub enabled: bool,
    pub max_rise_rate_per_sec: f64,
    pub max_fall_rate_per_sec: f64,
    pub soft_knee_ratio: f64,
}

impl SlewRateConfig {
    pub fn tape_mastering() -> Self {
        Self {
            enabled: true,
            max_rise_rate_per_sec: 42_000.0,
            max_fall_rate_per_sec: 42_000.0,
            soft_knee_ratio: 0.35,
        }
    }

    pub fn bypassed() -> Self {
        Self {
            enabled: false,
            max_rise_rate_per_sec: 200_000.0,
            max_fall_rate_per_sec: 200_000.0,
            soft_knee_ratio: 0.25,
        }
    }

    pub fn validate(&self) -> Result<(), SlewClipperError> {
        for &(v, lo, hi, err) in &[
            (
                self.max_rise_rate_per_sec,
                MIN_SLEW_RATE_PER_SEC,
                MAX_SLEW_RATE_PER_SEC,
                E::InvalidSlewRate,
            ),
            (
                self.max_fall_rate_per_sec,
                MIN_SLEW_RATE_PER_SEC,
                MAX_SLEW_RATE_PER_SEC,
                E::InvalidSlewRate,
            ),
            (self.soft_knee_ratio, 0.0, 0.95, E::InvalidSlewKneeRatio),
        ] {
            check_range(v, lo, hi, err)?;
        }
        Ok(())
    }

    pub fn asymmetry_ratio(&self) -> f64 {
        let hi = max_f64(self.max_rise_rate_per_sec, self.max_fall_rate_per_sec);
        let lo = min_f64(self.max_rise_rate_per_sec, self.max_fall_rate_per_sec);
        if hi <= 0.0 { 0.0 } else { 1.0 - lo / hi }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewTapeClipperConfig {
    pub sample_rate_hz: f64,
    pub curve: ClipperKneeCurve,
    pub adaa_mode: AdaaMode,
    pub order: ProcessingOrder,
    pub ceiling_linear: f64,
    pub knee_width: f64,
    pub curvature: f64,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub wet_mix: f64,
    pub adaa_epsilon: f64,
    pub pre_emphasis_amount: f64,
    pub auto_makeup_gain: bool,
    pub symmetry: HarmonicSymmetryConfig,
    pub slew: SlewRateConfig,
}

impl SlewTapeClipperConfig {
    pub fn default_mastering(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            curve: ClipperKneeCurve::QuadraticSoftKnee,
            adaa_mode: AdaaMode::FirstOrder,
            order: ProcessingOrder::SlewBeforeClip,
            ceiling_linear: 0.988553,
            knee_width: 0.3,
            curvature: 1.0,
            drive_db: 0.0,
            output_trim_db: 0.0,
            wet_mix: 1.0,
            adaa_epsilon: 1.0e-5,
            pre_emphasis_amount: 0.2,
            auto_makeup_gain: false,
            symmetry: HarmonicSymmetryConfig::symmetric(),
            slew: SlewRateConfig::tape_mastering(),
        }
    }

    pub fn from_preset(preset: MasteringPreset, sample_rate_hz: f64) -> Self {
        let mut c = Self::default_mastering(sample_rate_hz);
        let mk_slew = |r: f64, f: f64, k: f64| SlewRateConfig {
            enabled: true,
            max_rise_rate_per_sec: r,
            max_fall_rate_per_sec: f,
            soft_knee_ratio: k,
        };
        let mk_sym = |b: f64, p: f64, n: f64, hz: f64| HarmonicSymmetryConfig {
            dc_bias_drive: b,
            positive_headroom_scale: p,
            negative_headroom_scale: n,
            dc_blocker_enabled: true,
            dc_blocker_cutoff_hz: hz,
        };
        match preset {
            MasteringPreset::TransparentDigitalClip => {
                c.order = ProcessingOrder::ClipBeforeSlew;
                c.knee_width = 0.12;
                c.drive_db = 1.5;
                c.pre_emphasis_amount = 0.0;
                c.slew = SlewRateConfig::bypassed();
            }
            MasteringPreset::WarmAnalogTape => {
                c.curve = ClipperKneeCurve::HyperbolicTape;
                c.adaa_mode = AdaaMode::FirstOrderPreEmphasized;
                c.ceiling_linear = 0.96;
                c.knee_width = 0.45;
                c.curvature = 1.25;
                c.drive_db = 3.5;
                c.pre_emphasis_amount = 0.35;
                c.auto_makeup_gain = true;
                c.symmetry = HarmonicSymmetryConfig::warm_even_bias(0.18);
                c.slew = mk_slew(36_000.0, 34_000.0, 0.45);
            }
            MasteringPreset::AggressiveDrumBus => {
                c.curve = ClipperKneeCurve::CubicSoftKnee;
                c.order = ProcessingOrder::SplitSlewAroundClip;
                c.ceiling_linear = 0.94;
                c.knee_width = 0.22;
                c.curvature = 1.5;
                c.drive_db = 6.0;
                c.output_trim_db = -0.5;
                c.wet_mix = 0.85;
                c.pre_emphasis_amount = 0.15;
                c.symmetry = mk_sym(0.12, 1.05, 0.9, 18.0);
                c.slew = mk_slew(55_000.0, 48_000.0, 0.28);
            }
            MasteringPreset::AsymmetricTubeMastering => {
                c.curve = ClipperKneeCurve::AlgebraicTube;
                c.ceiling_linear = 0.97;
                c.knee_width = 0.5;
                c.curvature = 1.15;
                c.drive_db = 2.8;
                c.pre_emphasis_amount = 0.25;
                c.auto_makeup_gain = true;
                c.symmetry = mk_sym(0.32, 1.12, 0.86, 15.0);
                c.slew = mk_slew(44_000.0, 39_000.0, 0.5);
            }
            MasteringPreset::GentleVinylSlew => {
                c.curve = ClipperKneeCurve::ArctanTape;
                c.adaa_mode = AdaaMode::FirstOrderPreEmphasized;
                c.ceiling_linear = 0.95;
                c.knee_width = 0.6;
                c.drive_db = 1.8;
                c.pre_emphasis_amount = 0.4;
                c.auto_makeup_gain = true;
                c.symmetry = HarmonicSymmetryConfig::warm_even_bias(0.08);
                c.slew = mk_slew(22_000.0, 22_000.0, 0.55);
            }
        }
        c
    }

    pub fn validate(&self) -> Result<(), SlewClipperError> {
        let checks = [
            (
                self.sample_rate_hz,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
                E::InvalidSampleRate,
            ),
            (
                self.ceiling_linear,
                MIN_CEILING_LINEAR,
                MAX_CEILING_LINEAR,
                E::InvalidCeiling,
            ),
            (self.knee_width, 0.0, 1.0, E::InvalidKneeWidth),
            (
                self.curvature,
                MIN_CURVATURE,
                MAX_CURVATURE,
                E::InvalidCurvature,
            ),
            (self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB, E::InvalidDriveDb),
            (
                self.output_trim_db,
                MIN_TRIM_DB,
                MAX_TRIM_DB,
                E::InvalidOutputTrimDb,
            ),
            (self.wet_mix, 0.0, 1.0, E::InvalidWetMix),
            (
                self.adaa_epsilon,
                MIN_ADAA_EPSILON,
                MAX_ADAA_EPSILON,
                E::InvalidAdaaEpsilon,
            ),
            (self.pre_emphasis_amount, 0.0, 0.95, E::InvalidPreEmphasis),
        ];
        for (v, lo, hi, err) in checks {
            check_range(v, lo, hi, err)?;
        }
        self.symmetry.validate(self.sample_rate_hz)?;
        self.slew.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSlewTapeClipperConfig {
    pub base: SlewTapeClipperConfig,
    pub matrix_mode: StereoMatrixMode,
    pub stereo_link_ratio: f64,
    pub side_drive_offset_db: f64,
    pub side_asymmetry_scale: f64,
}

impl StereoSlewTapeClipperConfig {
    pub fn from_base(base: SlewTapeClipperConfig) -> Self {
        Self {
            base,
            matrix_mode: StereoMatrixMode::LeftRight,
            stereo_link_ratio: 0.75,
            side_drive_offset_db: 0.0,
            side_asymmetry_scale: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), SlewClipperError> {
        self.base.validate()?;
        check_range(self.stereo_link_ratio, 0.0, 1.0, E::InvalidStereoLink)?;
        check_range(self.side_drive_offset_db, -18.0, 18.0, E::InvalidDriveDb)?;
        check_range(self.side_asymmetry_scale, 0.0, 2.0, E::InvalidAsymmetryBias)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipperMeterSnapshot {
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub max_clip_reduction_db: f64,
    pub max_slew_reduction_linear: f64,
    pub slew_active_ratio: f64,
    pub clip_active_ratio: f64,
    pub harmonic_asymmetry_index: f64,
    pub processed_samples: u64,
    pub clipped_samples: u64,
    pub slew_limited_samples: u64,
}

impl ClipperMeterSnapshot {
    pub fn zeroed() -> Self {
        Self {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            input_peak_db: FLOOR_DB,
            output_peak_db: FLOOR_DB,
            max_clip_reduction_db: 0.0,
            max_slew_reduction_linear: 0.0,
            slew_active_ratio: 0.0,
            clip_active_ratio: 0.0,
            harmonic_asymmetry_index: 0.0,
            processed_samples: 0,
            clipped_samples: 0,
            slew_limited_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferCurvePoint {
    pub input_linear: f64,
    pub output_linear: f64,
    pub instantaneous_slope: f64,
    pub gain_reduction_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicSymmetryReport {
    pub zero_input_offset: f64,
    pub positive_peak_at_unity: f64,
    pub negative_peak_at_unity: f64,
    pub even_harmonic_proxy: f64,
    pub odd_harmonic_proxy: f64,
    pub symmetry_index: f64,
}

pub fn eval_unit_waveshaper(
    x: f64,
    curve: ClipperKneeCurve,
    knee_width: f64,
    curvature: f64,
) -> f64 {
    let k = clamp_f64(curvature, MIN_CURVATURE, MAX_CURVATURE);
    match curve {
        ClipperKneeCurve::HardClip => clamp_f64(x, -1.0, 1.0),
        ClipperKneeCurve::QuadraticSoftKnee => eval_quadratic_soft_knee(x, knee_width),
        ClipperKneeCurve::CubicSoftKnee => eval_cubic_soft_knee(x, knee_width),
        ClipperKneeCurve::HyperbolicTape => tanh_f64(k * x),
        ClipperKneeCurve::AlgebraicTube => {
            let u = k * x;
            u / sqrt_f64(1.0 + u * u)
        }
        ClipperKneeCurve::ArctanTape => (2.0 / PI) * atan_f64(HALF_PI * k * x),
    }
}

pub fn eval_unit_antiderivative_f1(
    x: f64,
    curve: ClipperKneeCurve,
    knee_width: f64,
    curvature: f64,
) -> f64 {
    let k = clamp_f64(curvature, MIN_CURVATURE, MAX_CURVATURE);
    match curve {
        ClipperKneeCurve::HardClip => {
            let ax = abs_f64(x);
            if ax <= 1.0 { 0.5 * ax * ax } else { ax - 0.5 }
        }
        ClipperKneeCurve::QuadraticSoftKnee => eval_quadratic_soft_knee_f1(x, knee_width),
        ClipperKneeCurve::CubicSoftKnee => eval_cubic_soft_knee_f1(x, knee_width),
        ClipperKneeCurve::HyperbolicTape => ln_cosh_f64(k * x) / k,
        ClipperKneeCurve::AlgebraicTube => {
            let u = k * x;
            (sqrt_f64(1.0 + u * u) - 1.0) / k
        }
        ClipperKneeCurve::ArctanTape => {
            let a = HALF_PI * k;
            let u = a * x;
            (2.0 / PI) * (x * atan_f64(u) - (0.5 / a) * ln_f64(1.0 + u * u))
        }
    }
}

fn eval_quadratic_soft_knee(x: f64, knee_width: f64) -> f64 {
    let w = clamp_f64(knee_width, 0.0, 1.0);
    if w <= 1.0e-9 {
        return clamp_f64(x, -1.0, 1.0);
    }
    let ax = abs_f64(x);
    let t0 = 1.0 - w;
    let mag = if ax <= t0 {
        ax
    } else if ax < 1.0 + w {
        let d = ax - t0;
        ax - (d * d) / (4.0 * w)
    } else {
        1.0
    };
    copysign_f64(mag, x)
}

fn eval_quadratic_soft_knee_f1(x: f64, knee_width: f64) -> f64 {
    let w = clamp_f64(knee_width, 0.0, 1.0);
    let ax = abs_f64(x);
    if w <= 1.0e-9 {
        return if ax <= 1.0 { 0.5 * ax * ax } else { ax - 0.5 };
    }
    let t0 = 1.0 - w;
    let t1 = 1.0 + w;
    if ax <= t0 {
        0.5 * ax * ax
    } else if ax < t1 {
        let d = ax - t0;
        0.5 * ax * ax - (d * d * d) / (12.0 * w)
    } else {
        (0.5 * t1 * t1 - (2.0 * w * w) / 3.0) + (ax - t1)
    }
}

fn eval_cubic_soft_knee(x: f64, knee_width: f64) -> f64 {
    let w = clamp_f64(knee_width, 0.0, 1.0);
    if w <= 1.0e-9 {
        return clamp_f64(x, -1.0, 1.0);
    }
    let ax = abs_f64(x);
    let t0 = 1.0 - w;
    let t1 = 1.0 + 0.5 * w;
    let mag = if ax <= t0 {
        ax
    } else if ax < t1 {
        let span = t1 - t0;
        let u = (ax - t0) / span;
        t0 + span * (u - (u * u * u) / 3.0)
    } else {
        1.0
    };
    copysign_f64(mag, x)
}

fn eval_cubic_soft_knee_f1(x: f64, knee_width: f64) -> f64 {
    let w = clamp_f64(knee_width, 0.0, 1.0);
    let ax = abs_f64(x);
    if w <= 1.0e-9 {
        return if ax <= 1.0 { 0.5 * ax * ax } else { ax - 0.5 };
    }
    let t0 = 1.0 - w;
    let t1 = 1.0 + 0.5 * w;
    let span = t1 - t0;
    let base = 0.5 * t0 * t0;
    if ax <= t0 {
        0.5 * ax * ax
    } else if ax < t1 {
        let u = (ax - t0) / span;
        let u2 = u * u;
        base + span * (t0 * u + span * (0.5 * u2 - (u2 * u2) / 12.0))
    } else {
        base + span * (t0 + span * (5.0 / 12.0)) + (ax - t1)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerState {
    alpha: f64,
    prev_x: f64,
    prev_y: f64,
    enabled: bool,
}

impl DcBlockerState {
    fn new(sample_rate_hz: f64, cutoff_hz: f64, enabled: bool) -> Self {
        let rc = 1.0 / (TWO_PI * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        Self {
            alpha: clamp_f64(rc / (rc + dt), 0.5, 0.99999),
            prev_x: 0.0,
            prev_y: 0.0,
            enabled,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let y = self.alpha * (self.prev_y + x - self.prev_x);
        self.prev_x = x;
        self.prev_y = y;
        y
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct PreEmphasisShelf {
    coeff: f64,
    pre_prev_x: f64,
    de_prev_y: f64,
}

impl PreEmphasisShelf {
    fn new(amount: f64) -> Self {
        Self {
            coeff: clamp_f64(amount * 0.55, 0.0, 0.52),
            pre_prev_x: 0.0,
            de_prev_y: 0.0,
        }
    }

    #[inline]
    fn apply_pre(&mut self, x: f64) -> f64 {
        if self.coeff <= 1.0e-9 {
            return x;
        }
        let y = (x - self.coeff * self.pre_prev_x) / (1.0 + self.coeff);
        self.pre_prev_x = x;
        y
    }

    #[inline]
    fn apply_de(&mut self, x: f64) -> f64 {
        if self.coeff <= 1.0e-9 {
            return x;
        }
        let y = x * (1.0 + self.coeff) + self.coeff * self.de_prev_y;
        self.de_prev_y = y;
        y
    }

    fn reset(&mut self) {
        self.pre_prev_x = 0.0;
        self.de_prev_y = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct SlewRateLimiterState {
    enabled: bool,
    max_rise_delta: f64,
    max_fall_delta: f64,
    soft_knee_ratio: f64,
    prev_out: f64,
    initialized: bool,
}

impl SlewRateLimiterState {
    fn new(config: SlewRateConfig, sample_rate_hz: f64, scale_factor: f64) -> Self {
        Self {
            enabled: config.enabled,
            max_rise_delta: (config.max_rise_rate_per_sec * scale_factor) / sample_rate_hz,
            max_fall_delta: (config.max_fall_rate_per_sec * scale_factor) / sample_rate_hz,
            soft_knee_ratio: config.soft_knee_ratio,
            prev_out: 0.0,
            initialized: false,
        }
    }

    fn sync_params(&mut self, src: &Self) {
        self.enabled = src.enabled;
        self.max_rise_delta = src.max_rise_delta;
        self.max_fall_delta = src.max_fall_delta;
        self.soft_knee_ratio = src.soft_knee_ratio;
    }

    #[inline]
    fn evaluate_limited_delta(&self, raw_delta: f64) -> (f64, f64) {
        if !self.enabled {
            return (raw_delta, 0.0);
        }
        let limit = if raw_delta >= 0.0 {
            self.max_rise_delta
        } else {
            self.max_fall_delta
        };
        let mag = abs_f64(raw_delta);
        if limit <= 1.0e-12 {
            return (0.0, mag);
        }
        let knee_start = limit * (1.0 - self.soft_knee_ratio);
        if mag <= knee_start {
            return (raw_delta, 0.0);
        }
        let limited_mag = if self.soft_knee_ratio <= 1.0e-6 {
            min_f64(mag, limit)
        } else {
            let knee_span = limit - knee_start;
            knee_start + knee_span * tanh_f64((mag - knee_start) / knee_span)
        };
        (
            copysign_f64(limited_mag, raw_delta),
            max_f64(mag - limited_mag, 0.0),
        )
    }

    #[inline]
    fn process_with_external_scale(&mut self, x: f64, link_scale: f64) -> (f64, f64) {
        if !self.enabled || !self.initialized {
            self.prev_out = x;
            self.initialized = true;
            return (x, 0.0);
        }
        let raw_delta = x - self.prev_out;
        let (limited_delta, reduction) = self.evaluate_limited_delta(raw_delta);
        let scaled_delta = raw_delta * clamp_f64(link_scale, 0.0, 1.0);
        let final_delta = if abs_f64(scaled_delta) < abs_f64(limited_delta) {
            scaled_delta
        } else {
            limited_delta
        };
        let out = self.prev_out + final_delta;
        self.prev_out = out;
        (
            out,
            max_f64(abs_f64(raw_delta) - abs_f64(final_delta), reduction),
        )
    }

    #[inline]
    fn preview_gain_ratio(&self, x: f64) -> f64 {
        if !self.enabled || !self.initialized {
            return 1.0;
        }
        let raw_delta = x - self.prev_out;
        let mag = abs_f64(raw_delta);
        if mag <= 1.0e-12 {
            return 1.0;
        }
        let (limited, _) = self.evaluate_limited_delta(raw_delta);
        clamp_f64(abs_f64(limited) / mag, 0.0, 1.0)
    }

    fn reset(&mut self) {
        self.prev_out = 0.0;
        self.initialized = false;
    }
}

#[derive(Debug, Clone, Copy)]
struct AsymmetricAdaaCore {
    curve: ClipperKneeCurve,
    adaa_mode: AdaaMode,
    knee_width: f64,
    curvature: f64,
    adaa_epsilon: f64,
    dc_bias: f64,
    pos_scale: f64,
    neg_scale: f64,
    zero_bias_offset: f64,
    prev_x: f64,
    prev_f1: f64,
    initialized: bool,
}

impl AsymmetricAdaaCore {
    fn new(config: &SlewTapeClipperConfig) -> Self {
        let mut core = Self {
            curve: config.curve,
            adaa_mode: config.adaa_mode,
            knee_width: config.knee_width,
            curvature: config.curvature,
            adaa_epsilon: config.adaa_epsilon,
            dc_bias: config.symmetry.dc_bias_drive,
            pos_scale: config.symmetry.positive_headroom_scale,
            neg_scale: config.symmetry.negative_headroom_scale,
            zero_bias_offset: 0.0,
            prev_x: 0.0,
            prev_f1: 0.0,
            initialized: false,
        };
        core.zero_bias_offset = core.eval_raw(0.0);
        core
    }

    fn sync_params(&mut self, src: &Self) {
        *self = Self {
            prev_x: self.prev_x,
            prev_f1: self.prev_f1,
            initialized: self.initialized,
            ..*src
        };
    }

    #[inline]
    fn eval_raw(&self, x: f64) -> f64 {
        let shifted = x + self.dc_bias;
        let sc = if shifted >= 0.0 {
            self.pos_scale
        } else {
            self.neg_scale
        };
        sc * eval_unit_waveshaper(shifted / sc, self.curve, self.knee_width, self.curvature)
    }

    #[inline]
    fn eval_direct(&self, x: f64) -> f64 {
        self.eval_raw(x) - self.zero_bias_offset
    }

    #[inline]
    fn eval_f1(&self, x: f64) -> f64 {
        let shifted = x + self.dc_bias;
        let sc = if shifted >= 0.0 {
            self.pos_scale
        } else {
            self.neg_scale
        };
        let bsc = if self.dc_bias >= 0.0 {
            self.pos_scale
        } else {
            self.neg_scale
        };
        let f1_s = sc
            * sc
            * eval_unit_antiderivative_f1(
                shifted / sc,
                self.curve,
                self.knee_width,
                self.curvature,
            );
        let f1_0 = bsc
            * bsc
            * eval_unit_antiderivative_f1(
                self.dc_bias / bsc,
                self.curve,
                self.knee_width,
                self.curvature,
            );
        (f1_s - f1_0) - self.zero_bias_offset * x
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if self.adaa_mode == AdaaMode::Bypass {
            self.prev_x = x;
            self.initialized = true;
            return self.eval_direct(x);
        }
        let f1_now = self.eval_f1(x);
        if !self.initialized {
            self.prev_x = x;
            self.prev_f1 = f1_now;
            self.initialized = true;
            return self.eval_direct(x);
        }
        let dx = x - self.prev_x;
        let out = if abs_f64(dx) <= self.adaa_epsilon {
            self.eval_direct(0.5 * (x + self.prev_x))
        } else {
            (f1_now - self.prev_f1) / dx
        };
        self.prev_x = x;
        self.prev_f1 = f1_now;
        out
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_f1 = 0.0;
        self.initialized = false;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SlewTapeClipperChannel {
    config: SlewTapeClipperConfig,
    drive_linear: f64,
    output_gain_linear: f64,
    pre_slew: SlewRateLimiterState,
    post_slew: SlewRateLimiterState,
    adaa_core: AsymmetricAdaaCore,
    emphasis: PreEmphasisShelf,
    dc_blocker: DcBlockerState,
    input_peak: f64,
    output_peak: f64,
    max_clip_reduction_db: f64,
    max_slew_reduction: f64,
    processed_samples: u64,
    clipped_samples: u64,
    slew_limited_samples: u64,
}

impl SlewTapeClipperChannel {
    pub fn new(config: SlewTapeClipperConfig) -> Result<Self, SlewClipperError> {
        config.validate()?;
        Ok(Self::build_validated(config))
    }

    pub fn from_preset(
        preset: MasteringPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, SlewClipperError> {
        Self::new(SlewTapeClipperConfig::from_preset(preset, sample_rate_hz))
    }

    fn build_validated(config: SlewTapeClipperConfig) -> Self {
        let drive_linear = db_to_linear(config.drive_db);
        let makeup = if config.auto_makeup_gain {
            compute_auto_makeup_linear(&config, drive_linear)
        } else {
            1.0
        };
        let split_scale = if config.order == ProcessingOrder::SplitSlewAroundClip {
            1.4142135623730951
        } else {
            1.0
        };
        let mut pre_cfg = config.slew;
        pre_cfg.enabled = config.slew.enabled
            && matches!(
                config.order,
                ProcessingOrder::SlewBeforeClip | ProcessingOrder::SplitSlewAroundClip
            );
        let mut post_cfg = config.slew;
        post_cfg.enabled = config.slew.enabled
            && matches!(
                config.order,
                ProcessingOrder::ClipBeforeSlew | ProcessingOrder::SplitSlewAroundClip
            );
        let em_amount = if config.adaa_mode == AdaaMode::FirstOrderPreEmphasized {
            config.pre_emphasis_amount
        } else {
            0.0
        };
        Self {
            config,
            drive_linear,
            output_gain_linear: db_to_linear(config.output_trim_db) * makeup,
            pre_slew: SlewRateLimiterState::new(pre_cfg, config.sample_rate_hz, split_scale),
            post_slew: SlewRateLimiterState::new(post_cfg, config.sample_rate_hz, split_scale),
            adaa_core: AsymmetricAdaaCore::new(&config),
            emphasis: PreEmphasisShelf::new(em_amount),
            dc_blocker: DcBlockerState::new(
                config.sample_rate_hz,
                config.symmetry.dc_blocker_cutoff_hz,
                config.symmetry.dc_blocker_enabled,
            ),
            input_peak: 0.0,
            output_peak: 0.0,
            max_clip_reduction_db: 0.0,
            max_slew_reduction: 0.0,
            processed_samples: 0,
            clipped_samples: 0,
            slew_limited_samples: 0,
        }
    }

    pub fn update_config(&mut self, config: SlewTapeClipperConfig) -> Result<(), SlewClipperError> {
        config.validate()?;
        let rebuilt = Self::build_validated(config);
        self.config = rebuilt.config;
        self.drive_linear = rebuilt.drive_linear;
        self.output_gain_linear = rebuilt.output_gain_linear;
        self.pre_slew.sync_params(&rebuilt.pre_slew);
        self.post_slew.sync_params(&rebuilt.post_slew);
        self.adaa_core.sync_params(&rebuilt.adaa_core);
        self.emphasis.coeff = rebuilt.emphasis.coeff;
        self.dc_blocker.alpha = rebuilt.dc_blocker.alpha;
        self.dc_blocker.enabled = rebuilt.dc_blocker.enabled;
        Ok(())
    }

    pub fn config(&self) -> &SlewTapeClipperConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.pre_slew.reset();
        self.post_slew.reset();
        self.adaa_core.reset();
        self.emphasis.reset();
        self.dc_blocker.reset();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.max_clip_reduction_db = 0.0;
        self.max_slew_reduction = 0.0;
        self.processed_samples = 0;
        self.clipped_samples = 0;
        self.slew_limited_samples = 0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> Result<f64, SlewClipperError> {
        self.process_sample_with_link(input, 1.0)
    }

    #[inline]
    fn process_sample_with_link(
        &mut self,
        input: f64,
        external_slew_scale: f64,
    ) -> Result<f64, SlewClipperError> {
        if !input.is_finite() {
            return Err(E::NonFiniteSample);
        }
        self.input_peak = max_f64(self.input_peak, abs_f64(input));
        let (pre_out, pre_slew_red) = self
            .pre_slew
            .process_with_external_scale(input * self.drive_linear, external_slew_scale);
        let emphasized = self.emphasis.apply_pre(pre_out);
        let shaped = self
            .adaa_core
            .process(emphasized / self.config.ceiling_linear)
            * self.config.ceiling_linear;
        let de_emphasized = self.emphasis.apply_de(shaped);

        let clip_in_mag = abs_f64(emphasized);
        let clip_out_mag = abs_f64(shaped);
        if clip_in_mag > 1.0e-6 && clip_out_mag < clip_in_mag * 0.999 {
            let gr_db = linear_to_db(clip_in_mag) - linear_to_db(clip_out_mag);
            self.max_clip_reduction_db = max_f64(self.max_clip_reduction_db, gr_db);
            if gr_db > 0.05 {
                self.clipped_samples += 1;
            }
        }

        let (post_out, post_slew_red) = self
            .post_slew
            .process_with_external_scale(de_emphasized, external_slew_scale);
        let slew_red = pre_slew_red + post_slew_red;
        self.max_slew_reduction = max_f64(self.max_slew_reduction, slew_red);
        if slew_red > 1.0e-6 {
            self.slew_limited_samples += 1;
        }

        let wet = self.dc_blocker.process(post_out) * self.output_gain_linear;
        let mixed = input * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        self.output_peak = max_f64(self.output_peak, abs_f64(mixed));
        self.processed_samples += 1;
        Ok(mixed)
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f64]) -> Result<(), SlewClipperError> {
        for slot in samples.iter_mut() {
            *slot = self.process_sample(*slot)?;
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), SlewClipperError> {
        if input.len() != output.len() {
            return Err(E::BufferLengthMismatch);
        }
        for idx in 0..input.len() {
            output[idx] = self.process_sample(input[idx])?;
        }
        Ok(())
    }

    pub fn meter_snapshot(&self) -> ClipperMeterSnapshot {
        let denom = max_f64(self.processed_samples as f64, 1.0);
        ClipperMeterSnapshot {
            input_peak_linear: self.input_peak,
            output_peak_linear: self.output_peak,
            input_peak_db: linear_to_db(self.input_peak),
            output_peak_db: linear_to_db(self.output_peak),
            max_clip_reduction_db: self.max_clip_reduction_db,
            max_slew_reduction_linear: self.max_slew_reduction,
            slew_active_ratio: (self.slew_limited_samples as f64) / denom,
            clip_active_ratio: (self.clipped_samples as f64) / denom,
            harmonic_asymmetry_index: self.config.symmetry.symmetry_index(),
            processed_samples: self.processed_samples,
            clipped_samples: self.clipped_samples,
            slew_limited_samples: self.slew_limited_samples,
        }
    }

    #[inline]
    fn preview_slew_ratio(&self, input: f64) -> f64 {
        self.pre_slew.preview_gain_ratio(input * self.drive_linear)
    }
}

fn compute_auto_makeup_linear(config: &SlewTapeClipperConfig, drive_linear: f64) -> f64 {
    let ref_level = 0.5;
    let driven = (ref_level * drive_linear) / config.ceiling_linear;
    let core = AsymmetricAdaaCore::new(config);
    let avg_out = 0.5
        * (abs_f64(core.eval_direct(driven)) + abs_f64(core.eval_direct(-driven)))
        * config.ceiling_linear;
    if avg_out <= 1.0e-6 {
        return 1.0;
    }
    clamp_f64(ref_level / avg_out, 0.25, 4.0)
}

#[derive(Debug, Clone, Copy)]
pub struct StereoSlewTapeClipper {
    config: StereoSlewTapeClipperConfig,
    ch_a: SlewTapeClipperChannel,
    ch_b: SlewTapeClipperChannel,
}

impl StereoSlewTapeClipper {
    pub fn new(config: StereoSlewTapeClipperConfig) -> Result<Self, SlewClipperError> {
        config.validate()?;
        let ch_a = SlewTapeClipperChannel::new(config.base)?;
        let mut ch_b_cfg = config.base;
        if config.matrix_mode == StereoMatrixMode::MidSide {
            ch_b_cfg.drive_db = clamp_f64(
                config.base.drive_db + config.side_drive_offset_db,
                MIN_DRIVE_DB,
                MAX_DRIVE_DB,
            );
            ch_b_cfg.symmetry.dc_bias_drive = clamp_f64(
                config.base.symmetry.dc_bias_drive * config.side_asymmetry_scale,
                -MAX_ASYMMETRY_BIAS,
                MAX_ASYMMETRY_BIAS,
            );
        }
        Ok(Self {
            config,
            ch_a,
            ch_b: SlewTapeClipperChannel::new(ch_b_cfg)?,
        })
    }

    pub fn from_preset(
        preset: MasteringPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, SlewClipperError> {
        Self::new(StereoSlewTapeClipperConfig::from_base(
            SlewTapeClipperConfig::from_preset(preset, sample_rate_hz),
        ))
    }

    pub fn config(&self) -> &StereoSlewTapeClipperConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.ch_a.reset();
        self.ch_b.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), SlewClipperError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(E::NonFiniteSample);
        }
        let (in_a, in_b) = match self.config.matrix_mode {
            StereoMatrixMode::LeftRight => (left, right),
            StereoMatrixMode::MidSide => ((left + right) * SQRT_HALF, (left - right) * SQRT_HALF),
        };
        let link = self.config.stereo_link_ratio;
        let (scale_a, scale_b) = if link > 1.0e-6 {
            let ratio_a = self.ch_a.preview_slew_ratio(in_a);
            let ratio_b = self.ch_b.preview_slew_ratio(in_b);
            let shared = min_f64(ratio_a, ratio_b);
            (
                ratio_a * (1.0 - link) + shared * link,
                ratio_b * (1.0 - link) + shared * link,
            )
        } else {
            (1.0, 1.0)
        };
        let out_a = self.ch_a.process_sample_with_link(in_a, scale_a)?;
        let out_b = self.ch_b.process_sample_with_link(in_b, scale_b)?;
        match self.config.matrix_mode {
            StereoMatrixMode::LeftRight => Ok((out_a, out_b)),
            StereoMatrixMode::MidSide => {
                Ok(((out_a + out_b) * SQRT_HALF, (out_a - out_b) * SQRT_HALF))
            }
        }
    }

    pub fn process_planar_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SlewClipperError> {
        if left.len() != right.len() {
            return Err(E::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f64],
    ) -> Result<(), SlewClipperError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(E::OddInterleavedLength);
        }
        for chunk in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_frame(chunk[0], chunk[1])?;
            chunk[0] = out_l;
            chunk[1] = out_r;
        }
        Ok(())
    }

    pub fn channel_meters(&self) -> (ClipperMeterSnapshot, ClipperMeterSnapshot) {
        (self.ch_a.meter_snapshot(), self.ch_b.meter_snapshot())
    }
}

pub fn probe_static_transfer_curve(
    config: &SlewTapeClipperConfig,
    min_input: f64,
    max_input: f64,
    out_points: &mut [TransferCurvePoint],
) -> Result<(), SlewClipperError> {
    config.validate()?;
    if out_points.is_empty() {
        return Err(E::EmptyProbeBuffer);
    }
    if !min_input.is_finite() || !max_input.is_finite() || max_input <= min_input {
        return Err(E::InvalidProbeRange);
    }
    let drive_linear = db_to_linear(config.drive_db);
    let makeup = if config.auto_makeup_gain {
        compute_auto_makeup_linear(config, drive_linear)
    } else {
        1.0
    };
    let out_gain = db_to_linear(config.output_trim_db) * makeup;
    let core = AsymmetricAdaaCore::new(config);
    let denom = max_f64((out_points.len().saturating_sub(1)) as f64, 1.0);
    let h = 1.0e-5;
    for (idx, slot) in out_points.iter_mut().enumerate() {
        let x = min_input + (max_input - min_input) * ((idx as f64) / denom);
        let eval_at = |v: f64| -> f64 {
            let wet = core.eval_direct((v * drive_linear) / config.ceiling_linear)
                * config.ceiling_linear
                * out_gain;
            v * (1.0 - config.wet_mix) + wet * config.wet_mix
        };
        let y = eval_at(x);
        let slope = (eval_at(x + h) - eval_at(x - h)) / (2.0 * h);
        let abs_in = abs_f64(x * drive_linear);
        let abs_out = abs_f64(y);
        let gr_db = if abs_in > 1.0e-6 && abs_out < abs_in {
            linear_to_db(abs_in) - linear_to_db(abs_out)
        } else {
            0.0
        };
        *slot = TransferCurvePoint {
            input_linear: x,
            output_linear: y,
            instantaneous_slope: slope,
            gain_reduction_db: gr_db,
        };
    }
    Ok(())
}

pub fn analyze_harmonic_symmetry(
    config: &SlewTapeClipperConfig,
) -> Result<HarmonicSymmetryReport, SlewClipperError> {
    config.validate()?;
    let core = AsymmetricAdaaCore::new(config);
    let drive_linear = db_to_linear(config.drive_db);
    let eval_scaled = |x: f64| -> f64 {
        core.eval_direct((x * drive_linear) / config.ceiling_linear) * config.ceiling_linear
    };
    let sample_count = 64usize;
    let mut sum_sin1 = 0.0;
    let mut sum_cos2 = 0.0;
    let mut sum_sin3 = 0.0;
    for idx in 0..sample_count {
        let phase = TWO_PI * (idx as f64) / (sample_count as f64);
        let y = eval_scaled(sin_f64(phase));
        sum_sin1 += y * sin_f64(phase);
        sum_cos2 += y * cos_f64(2.0 * phase);
        sum_sin3 += y * sin_f64(3.0 * phase);
    }
    let scale = 2.0 / (sample_count as f64);
    let fund = max_f64(abs_f64(sum_sin1 * scale), 1.0e-9);
    Ok(HarmonicSymmetryReport {
        zero_input_offset: eval_scaled(0.0),
        positive_peak_at_unity: eval_scaled(1.0),
        negative_peak_at_unity: eval_scaled(-1.0),
        even_harmonic_proxy: abs_f64(sum_cos2 * scale) / fund,
        odd_harmonic_proxy: abs_f64(sum_sin3 * scale) / fund,
        symmetry_index: config.symmetry.symmetry_index(),
    })
}

pub fn estimate_slew_corner_frequency_hz(
    slew_rate_per_sec: f64,
    peak_amplitude: f64,
) -> Result<f64, SlewClipperError> {
    check_range(
        slew_rate_per_sec,
        MIN_SLEW_RATE_PER_SEC,
        MAX_SLEW_RATE_PER_SEC,
        E::InvalidSlewRate,
    )?;
    if !peak_amplitude.is_finite() || peak_amplitude <= 1.0e-6 {
        return Err(E::InvalidCeiling);
    }
    Ok(slew_rate_per_sec / (TWO_PI * peak_amplitude))
}

pub fn compute_dft_harmonic_magnitudes(
    samples: &[f64],
    sample_rate_hz: f64,
    fundamental_hz: f64,
    out_harmonics: &mut [f64],
) -> Result<(), SlewClipperError> {
    check_range(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
        E::InvalidSampleRate,
    )?;
    if samples.is_empty() || out_harmonics.is_empty() {
        return Err(E::EmptyProbeBuffer);
    }
    if !fundamental_hz.is_finite()
        || fundamental_hz <= 0.0
        || fundamental_hz >= sample_rate_hz * 0.5
    {
        return Err(E::InvalidProbeRange);
    }
    let n = samples.len() as f64;
    for (h_idx, slot) in out_harmonics.iter_mut().enumerate() {
        let freq = fundamental_hz * ((h_idx + 1) as f64);
        if freq >= sample_rate_hz * 0.5 {
            *slot = 0.0;
            continue;
        }
        let omega = TWO_PI * freq / sample_rate_hz;
        let mut re = 0.0;
        let mut im = 0.0;
        for (i, &s) in samples.iter().enumerate() {
            if !s.is_finite() {
                return Err(E::NonFiniteSample);
            }
            let angle = omega * (i as f64);
            re += s * cos_f64(angle);
            im -= s * sin_f64(angle);
        }
        *slot = (2.0 / n) * sqrt_f64(re * re + im * im);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
