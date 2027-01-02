#![cfg_attr(not(test), no_std)]

use core::fmt;

const MATH_PI: f64 = 3.14159265358979323846;
const MATH_TAU: f64 = 6.28318530717958647692;
const MATH_HALF_PI: f64 = 1.57079632679489661923;
const MATH_LN2: f64 = 0.69314718055994530942;
const MATH_INV_LN2: f64 = 1.44269504088896340736;
const MATH_LN10: f64 = 2.30258509299404568402;
const MATH_EPS: f64 = 1.0e-12;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 384000.0;
const MAX_CHANNELS: usize = 2;
const AZIMUTH_BUFFER_LEN: usize = 64;
const MAX_OVERSAMPLE: usize = 4;
const IPS_TO_MPS: f64 = 0.0254;
const DB_FLOOR: f64 = -144.0;
const FLUX_CLAMP_LIMIT: f64 = 4.0;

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
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        clamp_f64(x, -16.0, 16.0)
    } else {
        0.0
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn wrap_angle_pi(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = floor_f64((x + MATH_PI) / MATH_TAU);
    x - k * MATH_TAU
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let r = wrap_angle_pi(x);
    let (s_sign, c_sign, a) = if r > MATH_HALF_PI {
        (1.0, -1.0, MATH_PI - r)
    } else if r < -MATH_HALF_PI {
        (-1.0, -1.0, MATH_PI + r)
    } else if r < 0.0 {
        (-1.0, 1.0, -r)
    } else {
        (1.0, 1.0, r)
    };
    let a2 = a * a;
    let s = a
        * (1.0
            + a2 * (-1.66666666666666324348e-1
                + a2 * (8.33333333332248946124e-3
                    + a2 * (-1.98412698298579493134e-4
                        + a2 * (2.75573137070700676789e-6
                            + a2 * (-2.50507602534068634195e-8
                                + a2 * 1.58969099521155010221e-10))))));
    let c = 1.0
        + a2 * (-0.5
            + a2 * (4.16666666666666019037e-2
                + a2 * (-1.38888888888741095749e-3
                    + a2 * (2.48015872894767294178e-5
                        + a2 * (-2.75573143513906633035e-7
                            + a2 * (2.08757232129817482790e-9
                                + a2 * (-1.13596475577881948265e-11)))))));
    (s * s_sign, c * c_sign)
}

#[inline]
fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

#[cfg(test)]
#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_cos_f64(x).1
}

#[inline]
fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp2_int(n: i32) -> f64 {
    if n < -1022 {
        return 0.0;
    }
    if n > 1023 {
        return f64::INFINITY;
    }
    let bits = ((n + 1023) as u64) << 52;
    f64::from_bits(bits)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -708.0 {
        return 0.0;
    }
    let kf = floor_f64(x * MATH_INV_LN2 + 0.5);
    let k = kf as i32;
    let r = x - kf * MATH_LN2;
    let r2 = r * r;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.66666666666666657415e-1
                    + r * (4.16666666666666643537e-2
                        + r * (8.33333333333333321769e-3
                            + r * (1.38888888888888894189e-3
                                + r * (1.98412698412698412529e-4
                                    + r * 2.48015873015873015661e-5)))))));
    let _ = r2;
    p * exp2_int(k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return DB_FLOOR;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    if m > 1.4142135623730951 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = 2.0
        * y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0
                            + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0 + y2 * (1.0 / 15.0))))))));
    series + (e as f64) * MATH_LN2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return f64::INFINITY;
    }
    let half_bits = (x.to_bits() >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(half_bits);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    if abs_f64(x) < 1.0e-5 {
        return x * (1.0 - x * x * (1.0 / 3.0));
    }
    let e2 = exp_f64(2.0 * abs_f64(x));
    let t = (e2 - 1.0) / (e2 + 1.0);
    if x < 0.0 { -t } else { t }
}

fn sinh_f64(x: f64) -> f64 {
    if abs_f64(x) < 1.0e-5 {
        return x * (1.0 + x * x * (1.0 / 6.0));
    }
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    0.5 * (e_pos - e_neg)
}

fn cosh_f64(x: f64) -> f64 {
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    0.5 * (e_pos + e_neg)
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * MATH_LN10)
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    if db <= DB_FLOOR {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
fn lin_to_db(lin: f64) -> f64 {
    let mag = abs_f64(lin);
    if mag <= 1.0e-9 {
        DB_FLOOR
    } else {
        20.0 * ln_f64(mag) / MATH_LN10
    }
}

#[inline]
fn sinc_normalized(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 1.0e-6 {
        let x2 = x * x;
        1.0 - x2 * (MATH_PI * MATH_PI / 6.0)
    } else {
        let px = MATH_PI * x;
        sin_f64(px) / px
    }
}

#[inline]
fn langevin(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 1.0e-4 {
        let x2 = x * x;
        x * (1.0 / 3.0 - x2 * (1.0 / 45.0) + x2 * x2 * (2.0 / 945.0))
    } else if ax > 40.0 {
        let sign = if x >= 0.0 { 1.0 } else { -1.0 };
        sign - 1.0 / x
    } else {
        let c = cosh_f64(x);
        let s = sinh_f64(x);
        if abs_f64(s) < 1.0e-12 {
            x * (1.0 / 3.0)
        } else {
            (c / s) - 1.0 / x
        }
    }
}

#[inline]
fn langevin_deriv(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 1.0e-4 {
        let x2 = x * x;
        1.0 / 3.0 - x2 * (1.0 / 15.0) + x2 * x2 * (2.0 / 189.0)
    } else if ax > 40.0 {
        1.0 / (x * x)
    } else {
        let s = sinh_f64(x);
        let inv_x2 = 1.0 / (x * x);
        let inv_s2 = 1.0 / (s * s);
        max_f64(0.0, inv_x2 - inv_s2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeHeadError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidHeadBumpDb,
    InvalidHeadGapMicrons,
    InvalidSpacingMicrons,
    InvalidBiasRatio,
    InvalidAzimuthSamples,
    InvalidWetDry,
    InvalidOutputTrimDb,
    InvalidOversampleFactor,
    InvalidHysteresisParam,
    InvalidBufferLength,
    InvalidNoiseFloorDb,
    InvalidChannelCount,
    NonFiniteParameter,
}

impl TapeHeadError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 至 384000 Hz 之间",
            Self::InvalidDriveDb => "输入激励增益必须在 -24 至 36 dB 之间",
            Self::InvalidHeadBumpDb => "磁头低频隆起增益必须在 -12 至 12 dB 之间",
            Self::InvalidHeadGapMicrons => "磁头缝隙宽度必须在 0.5 至 25 微米之间",
            Self::InvalidSpacingMicrons => "磁带与磁头间距必须在 0.0 至 5.0 微米之间",
            Self::InvalidBiasRatio => "偏磁电流比必须在 0.2 至 2.5 之间",
            Self::InvalidAzimuthSamples => "方位角偏移延迟必须在 -12 至 12 采样点之间",
            Self::InvalidWetDry => "干湿比必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益必须在 -24 至 24 dB 之间",
            Self::InvalidOversampleFactor => "过采样倍率仅支持 1、2 或 4",
            Self::InvalidHysteresisParam => "磁滞物理参数超出安全收敛范围",
            Self::InvalidBufferLength => "音频缓冲长度不匹配或超出处理限制",
            Self::InvalidNoiseFloorDb => "磁带底噪电平必须在 -120 至 -36 dB 之间",
            Self::InvalidChannelCount => "通道数仅支持单声道或立体声",
            Self::NonFiniteParameter => "检测到非有限浮点参数",
        }
    }
}

impl fmt::Display for TapeHeadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeed {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeed {
    #[inline]
    pub fn inches_per_second(&self) -> f64 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    #[inline]
    pub fn meters_per_second(&self) -> f64 {
        self.inches_per_second() * IPS_TO_MPS
    }

    #[inline]
    pub fn primary_bump_hz(&self) -> f64 {
        match self {
            Self::Ips7_5 => 52.0,
            Self::Ips15 => 94.0,
            Self::Ips30 => 148.0,
        }
    }

    #[inline]
    pub fn primary_bump_q(&self) -> f64 {
        match self {
            Self::Ips7_5 => 1.55,
            Self::Ips15 => 1.85,
            Self::Ips30 => 1.65,
        }
    }

    #[inline]
    pub fn default_bump_db(&self) -> f64 {
        match self {
            Self::Ips7_5 => 3.4,
            Self::Ips15 => 2.6,
            Self::Ips30 => 1.7,
        }
    }

    #[inline]
    pub fn secondary_bump_hz(&self) -> f64 {
        match self {
            Self::Ips7_5 => 118.0,
            Self::Ips15 => 205.0,
            Self::Ips30 => 320.0,
        }
    }

    #[inline]
    pub fn secondary_bump_ratio(&self) -> f64 {
        match self {
            Self::Ips7_5 => 0.34,
            Self::Ips15 => 0.28,
            Self::Ips30 => 0.22,
        }
    }

    #[inline]
    pub fn sub_dip_hz(&self) -> f64 {
        match self {
            Self::Ips7_5 => 24.0,
            Self::Ips15 => 32.0,
            Self::Ips30 => 46.0,
        }
    }

    #[inline]
    pub fn default_hf_cutoff_hz(&self) -> f64 {
        match self {
            Self::Ips7_5 => 13200.0,
            Self::Ips15 => 18500.0,
            Self::Ips30 => 24500.0,
        }
    }

    #[inline]
    pub fn default_head_gap_microns(&self) -> f64 {
        match self {
            Self::Ips7_5 => 4.2,
            Self::Ips15 => 3.2,
            Self::Ips30 => 2.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmphasisStandard {
    Nab,
    Ccir,
    AesIec2,
    Flat,
}

impl EmphasisStandard {
    #[inline]
    pub fn bass_time_constant_us(&self) -> f64 {
        match self {
            Self::Nab => 3180.0,
            Self::Ccir => 0.0,
            Self::AesIec2 => 0.0,
            Self::Flat => 0.0,
        }
    }

    #[inline]
    pub fn treble_time_constant_us(&self, speed: TapeSpeed) -> f64 {
        match self {
            Self::Nab => match speed {
                TapeSpeed::Ips7_5 => 50.0,
                TapeSpeed::Ips15 => 50.0,
                TapeSpeed::Ips30 => 50.0,
            },
            Self::Ccir => match speed {
                TapeSpeed::Ips7_5 => 70.0,
                TapeSpeed::Ips15 => 35.0,
                TapeSpeed::Ips30 => 17.5,
            },
            Self::AesIec2 => 17.5,
            Self::Flat => 0.0,
        }
    }

    #[inline]
    pub fn has_bass_shelf(&self) -> bool {
        matches!(self, Self::Nab)
    }

    #[inline]
    pub fn has_treble_shelf(&self) -> bool {
        !matches!(self, Self::Flat)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFormulation {
    Type900HighOutput,
    Type456StudioMaster,
    Type250VintageOxide,
    CustomMetalParticle,
}

impl TapeFormulation {
    #[inline]
    pub fn saturation_flux(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 1.55,
            Self::Type456StudioMaster => 1.25,
            Self::Type250VintageOxide => 0.96,
            Self::CustomMetalParticle => 1.85,
        }
    }

    #[inline]
    pub fn coercivity(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 0.72,
            Self::Type456StudioMaster => 0.58,
            Self::Type250VintageOxide => 0.44,
            Self::CustomMetalParticle => 0.92,
        }
    }

    #[inline]
    pub fn domain_density(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 0.78,
            Self::Type456StudioMaster => 0.68,
            Self::Type250VintageOxide => 0.58,
            Self::CustomMetalParticle => 0.94,
        }
    }

    #[inline]
    pub fn coupling_alpha(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 0.025,
            Self::Type456StudioMaster => 0.018,
            Self::Type250VintageOxide => 0.014,
            Self::CustomMetalParticle => 0.032,
        }
    }

    #[inline]
    pub fn reversibility_c(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 0.22,
            Self::Type456StudioMaster => 0.26,
            Self::Type250VintageOxide => 0.30,
            Self::CustomMetalParticle => 0.18,
        }
    }

    #[inline]
    pub fn bias_sensitivity(&self) -> f64 {
        match self {
            Self::Type900HighOutput => 0.90,
            Self::Type456StudioMaster => 1.00,
            Self::Type250VintageOxide => 1.22,
            Self::CustomMetalParticle => 0.78,
        }
    }

    #[inline]
    pub fn intrinsic_noise_floor_db(&self) -> f64 {
        match self {
            Self::Type900HighOutput => -74.0,
            Self::Type456StudioMaster => -70.0,
            Self::Type250VintageOxide => -63.0,
            Self::CustomMetalParticle => -78.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HysteresisSolver {
    Euler,
    Rk2,
    Rk4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BumpContourMode {
    Standard,
    VintageWarm,
    ExtendedBass,
    Minimal,
}

impl BumpContourMode {
    #[inline]
    pub fn q_scale(&self) -> f64 {
        match self {
            Self::Standard => 1.0,
            Self::VintageWarm => 0.85,
            Self::ExtendedBass => 1.25,
            Self::Minimal => 0.65,
        }
    }

    #[inline]
    pub fn gain_scale(&self) -> f64 {
        match self {
            Self::Standard => 1.0,
            Self::VintageWarm => 1.18,
            Self::ExtendedBass => 1.32,
            Self::Minimal => 0.50,
        }
    }

    #[inline]
    pub fn sub_dip_db(&self) -> f64 {
        match self {
            Self::Standard => -1.4,
            Self::VintageWarm => -0.8,
            Self::ExtendedBass => -0.5,
            Self::Minimal => -0.4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHeadConfig {
    pub sample_rate: f64,
    pub speed: TapeSpeed,
    pub emphasis: EmphasisStandard,
    pub formulation: TapeFormulation,
    pub contour: BumpContourMode,
    pub solver: HysteresisSolver,
    pub drive_db: f64,
    pub head_bump_db: f64,
    pub head_gap_microns: f64,
    pub spacing_microns: f64,
    pub bias_ratio: f64,
    pub azimuth_samples: f64,
    pub wet_dry: f64,
    pub output_trim_db: f64,
    pub oversample_factor: usize,
    pub hysteresis_amount: f64,
    pub enable_noise: bool,
    pub noise_floor_db: f64,
    pub auto_makeup: bool,
    pub bypass: bool,
}

impl TapeHeadConfig {
    pub fn studio_master_15ips(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            speed: TapeSpeed::Ips15,
            emphasis: EmphasisStandard::Nab,
            formulation: TapeFormulation::Type456StudioMaster,
            contour: BumpContourMode::Standard,
            solver: HysteresisSolver::Rk2,
            drive_db: 2.0,
            head_bump_db: 2.6,
            head_gap_microns: 3.2,
            spacing_microns: 0.35,
            bias_ratio: 1.0,
            azimuth_samples: 0.0,
            wet_dry: 1.0,
            output_trim_db: 0.0,
            oversample_factor: 2,
            hysteresis_amount: 0.65,
            enable_noise: false,
            noise_floor_db: -74.0,
            auto_makeup: true,
            bypass: false,
        }
    }

    pub fn mastering_30ips(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            speed: TapeSpeed::Ips30,
            emphasis: EmphasisStandard::AesIec2,
            formulation: TapeFormulation::Type900HighOutput,
            contour: BumpContourMode::Minimal,
            solver: HysteresisSolver::Rk4,
            drive_db: 1.0,
            head_bump_db: 1.4,
            head_gap_microns: 2.4,
            spacing_microns: 0.22,
            bias_ratio: 1.05,
            azimuth_samples: 0.0,
            wet_dry: 1.0,
            output_trim_db: 0.0,
            oversample_factor: 4,
            hysteresis_amount: 0.45,
            enable_noise: false,
            noise_floor_db: -78.0,
            auto_makeup: true,
            bypass: false,
        }
    }

    pub fn vintage_warm_7_5ips(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            speed: TapeSpeed::Ips7_5,
            emphasis: EmphasisStandard::Ccir,
            formulation: TapeFormulation::Type250VintageOxide,
            contour: BumpContourMode::VintageWarm,
            solver: HysteresisSolver::Rk2,
            drive_db: 4.5,
            head_bump_db: 3.8,
            head_gap_microns: 4.2,
            spacing_microns: 0.65,
            bias_ratio: 1.18,
            azimuth_samples: 0.25,
            wet_dry: 1.0,
            output_trim_db: 0.0,
            oversample_factor: 2,
            hysteresis_amount: 0.85,
            enable_noise: false,
            noise_floor_db: -64.0,
            auto_makeup: true,
            bypass: false,
        }
    }

    pub fn bypass_flat(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            speed: TapeSpeed::Ips15,
            emphasis: EmphasisStandard::Flat,
            formulation: TapeFormulation::Type456StudioMaster,
            contour: BumpContourMode::Minimal,
            solver: HysteresisSolver::Euler,
            drive_db: 0.0,
            head_bump_db: 0.0,
            head_gap_microns: 0.5,
            spacing_microns: 0.0,
            bias_ratio: 1.0,
            azimuth_samples: 0.0,
            wet_dry: 0.0,
            output_trim_db: 0.0,
            oversample_factor: 1,
            hysteresis_amount: 0.0,
            enable_noise: false,
            noise_floor_db: -96.0,
            auto_makeup: false,
            bypass: true,
        }
    }

    pub fn validate(&self) -> Result<(), TapeHeadError> {
        let params = [
            self.sample_rate,
            self.drive_db,
            self.head_bump_db,
            self.head_gap_microns,
            self.spacing_microns,
            self.bias_ratio,
            self.azimuth_samples,
            self.wet_dry,
            self.output_trim_db,
            self.hysteresis_amount,
            self.noise_floor_db,
        ];
        for p in params {
            if !is_finite_f64(p) {
                return Err(TapeHeadError::NonFiniteParameter);
            }
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(TapeHeadError::InvalidSampleRate);
        }
        if self.drive_db < -24.0 || self.drive_db > 36.0 {
            return Err(TapeHeadError::InvalidDriveDb);
        }
        if self.head_bump_db < -12.0 || self.head_bump_db > 12.0 {
            return Err(TapeHeadError::InvalidHeadBumpDb);
        }
        if self.head_gap_microns < 0.5 || self.head_gap_microns > 25.0 {
            return Err(TapeHeadError::InvalidHeadGapMicrons);
        }
        if self.spacing_microns < 0.0 || self.spacing_microns > 5.0 {
            return Err(TapeHeadError::InvalidSpacingMicrons);
        }
        if self.bias_ratio < 0.2 || self.bias_ratio > 2.5 {
            return Err(TapeHeadError::InvalidBiasRatio);
        }
        if abs_f64(self.azimuth_samples) > 12.0 {
            return Err(TapeHeadError::InvalidAzimuthSamples);
        }
        if self.wet_dry < 0.0 || self.wet_dry > 1.0 {
            return Err(TapeHeadError::InvalidWetDry);
        }
        if self.output_trim_db < -24.0 || self.output_trim_db > 24.0 {
            return Err(TapeHeadError::InvalidOutputTrimDb);
        }
        if self.oversample_factor != 1 && self.oversample_factor != 2 && self.oversample_factor != 4
        {
            return Err(TapeHeadError::InvalidOversampleFactor);
        }
        if self.hysteresis_amount < 0.0 || self.hysteresis_amount > 1.0 {
            return Err(TapeHeadError::InvalidHysteresisParam);
        }
        if self.noise_floor_db < -120.0 || self.noise_floor_db > -36.0 {
            return Err(TapeHeadError::InvalidNoiseFloorDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if abs_f64(a0) < MATH_EPS || !a0.is_finite() {
            return Self::identity();
        }
        let inv = 1.0 / a0;
        let nb0 = b0 * inv;
        let nb1 = b1 * inv;
        let nb2 = b2 * inv;
        let na1 = a1 * inv;
        let na2 = a2 * inv;
        if !nb0.is_finite()
            || !nb1.is_finite()
            || !nb2.is_finite()
            || !na1.is_finite()
            || !na2.is_finite()
        {
            Self::identity()
        } else {
            Self {
                b0: nb0,
                b1: nb1,
                b2: nb2,
                a1: na1,
                a2: na2,
            }
        }
    }

    fn peaking(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let fc = clamp_f64(freq_hz, 10.0, sample_rate * 0.45);
        let safe_q = clamp_f64(q, 0.15, 16.0);
        let a = pow10_f64(gain_db / 40.0);
        let w0 = MATH_TAU * fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a;
        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn low_shelf(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let fc = clamp_f64(freq_hz, 10.0, sample_rate * 0.45);
        let safe_q = clamp_f64(q, 0.25, 4.0);
        let a = pow10_f64(gain_db / 40.0);
        let w0 = MATH_TAU * fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha;
        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn high_shelf(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let fc = clamp_f64(freq_hz, 20.0, sample_rate * 0.45);
        let safe_q = clamp_f64(q, 0.25, 4.0);
        let a = pow10_f64(gain_db / 40.0);
        let w0 = MATH_TAU * fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha;
        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn lowpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let fc = clamp_f64(freq_hz, 40.0, sample_rate * 0.46);
        let safe_q = clamp_f64(q, 0.3, 4.0);
        let w0 = MATH_TAU * fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * safe_q);
        let b0 = (1.0 - cos_w) * 0.5;
        let b1 = 1.0 - cos_w;
        let b2 = (1.0 - cos_w) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn magnitude_at(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        let w = MATH_TAU * clamp_f64(freq_hz, 1.0, sample_rate * 0.49) / sample_rate;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_mag2 = num_re * num_re + num_im * num_im;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 < MATH_EPS {
            1.0
        } else {
            sqrt_f64(num_mag2 / den_mag2)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, coeffs: &BiquadCoeffs, x: f64) -> f64 {
        let y = coeffs.b0 * x + self.z1;
        self.z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        self.z2 = coeffs.b2 * x - coeffs.a2 * y;
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.reset();
            return 0.0;
        }
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FirstOrderCoeffs {
    b0: f64,
    b1: f64,
    a1: f64,
}

impl FirstOrderCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
        }
    }

    fn one_pole_lowpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        let fc = clamp_f64(cutoff_hz, 20.0, sample_rate * 0.48);
        let k = tan_f64(MATH_PI * fc / sample_rate);
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: k * norm,
            b1: k * norm,
            a1: (k - 1.0) * norm,
        }
    }

    fn emphasis_pair(sample_rate: f64, tau_us: f64) -> (Self, Self) {
        if tau_us <= 1.0 {
            return (Self::identity(), Self::identity());
        }
        let tau_s = tau_us * 1.0e-6;
        let f_corner = clamp_f64(1.0 / (MATH_TAU * tau_s), 10.0, sample_rate * 0.42);
        let f_high = clamp_f64(f_corner * 7.5, f_corner * 1.2, sample_rate * 0.45);
        let k1 = tan_f64(MATH_PI * f_corner / sample_rate);
        let k2 = tan_f64(MATH_PI * f_high / sample_rate);
        let b0 = (1.0 + k1) / (1.0 + k2);
        let b1 = (k1 - 1.0) / (1.0 + k2);
        let a1 = (k2 - 1.0) / (1.0 + k2);
        let _ = (b0, b1, a1);
        let norm_pre = Self {
            b0: (1.0 + k2) / (1.0 + k1),
            b1: (k2 - 1.0) / (1.0 + k1),
            a1: (k1 - 1.0) / (1.0 + k1),
        };
        let de = Self {
            b0: (1.0 + k1) / (1.0 + k2),
            b1: (k1 - 1.0) / (1.0 + k2),
            a1: (k2 - 1.0) / (1.0 + k2),
        };
        (norm_pre, de)
    }

    fn magnitude_at(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        let w = MATH_TAU * clamp_f64(freq_hz, 1.0, sample_rate * 0.49) / sample_rate;
        let (s, c) = sin_cos_f64(w);
        let num_re = self.b0 + self.b1 * c;
        let num_im = -self.b1 * s;
        let den_re = 1.0 + self.a1 * c;
        let den_im = -self.a1 * s;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 < MATH_EPS {
            1.0
        } else {
            sqrt_f64((num_re * num_re + num_im * num_im) / den_mag2)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct FirstOrderState {
    x1: f64,
    y1: f64,
}

impl FirstOrderState {
    fn new() -> Self {
        Self { x1: 0.0, y1: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, coeffs: &FirstOrderCoeffs, x: f64) -> f64 {
        let y = coeffs.b0 * x + coeffs.b1 * self.x1 - coeffs.a1 * self.y1;
        self.x1 = x;
        self.y1 = if y.is_finite() { y } else { 0.0 };
        self.y1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EmphasisNetwork {
    pre_treble_coeffs: FirstOrderCoeffs,
    de_treble_coeffs: FirstOrderCoeffs,
    pre_bass_coeffs: BiquadCoeffs,
    de_bass_coeffs: BiquadCoeffs,
    pre_treble_state: FirstOrderState,
    de_treble_state: FirstOrderState,
    pre_bass_state: BiquadState,
    de_bass_state: BiquadState,
    enabled: bool,
}

impl EmphasisNetwork {
    fn new() -> Self {
        Self {
            pre_treble_coeffs: FirstOrderCoeffs::identity(),
            de_treble_coeffs: FirstOrderCoeffs::identity(),
            pre_bass_coeffs: BiquadCoeffs::identity(),
            de_bass_coeffs: BiquadCoeffs::identity(),
            pre_treble_state: FirstOrderState::new(),
            de_treble_state: FirstOrderState::new(),
            pre_bass_state: BiquadState::new(),
            de_bass_state: BiquadState::new(),
            enabled: false,
        }
    }

    fn reset(&mut self) {
        self.pre_treble_state.reset();
        self.de_treble_state.reset();
        self.pre_bass_state.reset();
        self.de_bass_state.reset();
    }

    fn configure(&mut self, sample_rate: f64, speed: TapeSpeed, standard: EmphasisStandard) {
        if matches!(standard, EmphasisStandard::Flat) {
            self.pre_treble_coeffs = FirstOrderCoeffs::identity();
            self.de_treble_coeffs = FirstOrderCoeffs::identity();
            self.pre_bass_coeffs = BiquadCoeffs::identity();
            self.de_bass_coeffs = BiquadCoeffs::identity();
            self.enabled = false;
            return;
        }
        self.enabled = true;
        let tau_treble = standard.treble_time_constant_us(speed);
        let (pre_t, de_t) = FirstOrderCoeffs::emphasis_pair(sample_rate, tau_treble);
        self.pre_treble_coeffs = pre_t;
        self.de_treble_coeffs = de_t;

        if standard.has_bass_shelf() {
            let bass_tau = standard.bass_time_constant_us();
            let f_bass = clamp_f64(1.0 / (MATH_TAU * bass_tau * 1.0e-6), 25.0, 200.0);
            let boost_db = 4.5;
            self.pre_bass_coeffs = BiquadCoeffs::low_shelf(sample_rate, f_bass, 0.707, boost_db);
            self.de_bass_coeffs = BiquadCoeffs::low_shelf(sample_rate, f_bass, 0.707, -boost_db);
        } else {
            self.pre_bass_coeffs = BiquadCoeffs::identity();
            self.de_bass_coeffs = BiquadCoeffs::identity();
        }
    }

    #[inline]
    fn process_pre(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let s = self.pre_bass_state.process(&self.pre_bass_coeffs, x);
        self.pre_treble_state.process(&self.pre_treble_coeffs, s)
    }

    #[inline]
    fn process_de(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let s = self.de_treble_state.process(&self.de_treble_coeffs, x);
        self.de_bass_state.process(&self.de_bass_coeffs, s)
    }

    fn net_magnitude_at(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        if !self.enabled {
            return 1.0;
        }
        let pt = self.pre_treble_coeffs.magnitude_at(sample_rate, freq_hz);
        let dt = self.de_treble_coeffs.magnitude_at(sample_rate, freq_hz);
        let pb = self.pre_bass_coeffs.magnitude_at(sample_rate, freq_hz);
        let db = self.de_bass_coeffs.magnitude_at(sample_rate, freq_hz);
        pt * dt * pb * db
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct HeadBumpSection {
    primary_coeffs: BiquadCoeffs,
    secondary_coeffs: BiquadCoeffs,
    sub_dip_coeffs: BiquadCoeffs,
    primary_state: BiquadState,
    secondary_state: BiquadState,
    sub_dip_state: BiquadState,
    active_gain_db: f64,
    active_center_hz: f64,
}

impl HeadBumpSection {
    fn new() -> Self {
        Self {
            primary_coeffs: BiquadCoeffs::identity(),
            secondary_coeffs: BiquadCoeffs::identity(),
            sub_dip_coeffs: BiquadCoeffs::identity(),
            primary_state: BiquadState::new(),
            secondary_state: BiquadState::new(),
            sub_dip_state: BiquadState::new(),
            active_gain_db: 0.0,
            active_center_hz: 94.0,
        }
    }

    fn reset(&mut self) {
        self.primary_state.reset();
        self.secondary_state.reset();
        self.sub_dip_state.reset();
    }

    fn configure(
        &mut self,
        sample_rate: f64,
        speed: TapeSpeed,
        contour: BumpContourMode,
        bump_db: f64,
        head_gap_microns: f64,
    ) {
        let gap_ratio = clamp_f64(
            head_gap_microns / speed.default_head_gap_microns(),
            0.5,
            2.2,
        );
        let center_hz = clamp_f64(speed.primary_bump_hz() / sqrt_f64(gap_ratio), 28.0, 260.0);
        let secondary_hz = clamp_f64(speed.secondary_bump_hz() / sqrt_f64(gap_ratio), 60.0, 520.0);
        let sub_hz = clamp_f64(speed.sub_dip_hz(), 16.0, 90.0);
        let effective_gain = clamp_f64(bump_db * contour.gain_scale(), -12.0, 12.0);
        let q_primary = clamp_f64(speed.primary_bump_q() * contour.q_scale(), 0.6, 4.0);
        let q_secondary = clamp_f64(q_primary * 1.15, 0.7, 4.5);
        let dip_db = if abs_f64(effective_gain) > 0.05 {
            contour.sub_dip_db() * clamp_f64(effective_gain / 3.0, -1.0, 1.5)
        } else {
            0.0
        };

        self.primary_coeffs =
            BiquadCoeffs::peaking(sample_rate, center_hz, q_primary, effective_gain);
        self.secondary_coeffs = BiquadCoeffs::peaking(
            sample_rate,
            secondary_hz,
            q_secondary,
            effective_gain * speed.secondary_bump_ratio(),
        );
        self.sub_dip_coeffs = BiquadCoeffs::low_shelf(sample_rate, sub_hz, 0.85, dip_db);
        self.active_gain_db = effective_gain;
        self.active_center_hz = center_hz;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s1 = self.sub_dip_state.process(&self.sub_dip_coeffs, x);
        let s2 = self.primary_state.process(&self.primary_coeffs, s1);
        self.secondary_state.process(&self.secondary_coeffs, s2)
    }

    fn magnitude_at(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        self.sub_dip_coeffs.magnitude_at(sample_rate, freq_hz)
            * self.primary_coeffs.magnitude_at(sample_rate, freq_hz)
            * self.secondary_coeffs.magnitude_at(sample_rate, freq_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiasSelfErasureModel {
    lp_stage1_coeffs: BiquadCoeffs,
    lp_stage2_coeffs: FirstOrderCoeffs,
    shelf_coeffs: BiquadCoeffs,
    lp_stage1_state: BiquadState,
    lp_stage2_state: FirstOrderState,
    shelf_state: BiquadState,
    cutoff_hz: f64,
    bias_loss_db_at_10k: f64,
    harmonic_tilt: f64,
}

impl BiasSelfErasureModel {
    fn new() -> Self {
        Self {
            lp_stage1_coeffs: BiquadCoeffs::identity(),
            lp_stage2_coeffs: FirstOrderCoeffs::identity(),
            shelf_coeffs: BiquadCoeffs::identity(),
            lp_stage1_state: BiquadState::new(),
            lp_stage2_state: FirstOrderState::new(),
            shelf_state: BiquadState::new(),
            cutoff_hz: 18500.0,
            bias_loss_db_at_10k: 0.0,
            harmonic_tilt: 1.0,
        }
    }

    fn reset(&mut self) {
        self.lp_stage1_state.reset();
        self.lp_stage2_state.reset();
        self.shelf_state.reset();
    }

    fn physical_loss_db(
        freq_hz: f64,
        speed: TapeSpeed,
        head_gap_microns: f64,
        spacing_microns: f64,
        bias_ratio: f64,
        formulation: TapeFormulation,
    ) -> f64 {
        let velocity_mps = speed.meters_per_second();
        let gap_m = head_gap_microns * 1.0e-6;
        let spacing_m = spacing_microns * 1.0e-6;
        let f = max_f64(freq_hz, 20.0);

        let gap_arg = gap_m * f / velocity_mps;
        let gap_mag = max_f64(abs_f64(sinc_normalized(gap_arg)), 0.02);
        let gap_loss_db = lin_to_db(gap_mag);

        let spacing_loss_db = -54.6 * (spacing_m * f / velocity_mps);

        let bias_excess = max_f64(bias_ratio - 0.85, 0.0);
        let self_erase_factor = bias_excess * bias_excess * formulation.bias_sensitivity();
        let self_erase_loss_db =
            -1.85 * self_erase_factor * (f / (10000.0 * (speed.inches_per_second() / 15.0)));

        clamp_f64(
            gap_loss_db + spacing_loss_db + self_erase_loss_db,
            -48.0,
            0.0,
        )
    }

    fn configure(
        &mut self,
        sample_rate: f64,
        speed: TapeSpeed,
        formulation: TapeFormulation,
        head_gap_microns: f64,
        spacing_microns: f64,
        bias_ratio: f64,
    ) {
        let base_fc = speed.default_hf_cutoff_hz();
        let sens = formulation.bias_sensitivity();
        let bias_scale = if bias_ratio >= 1.0 {
            1.0 / (1.0 + 0.55 * sens * (bias_ratio - 1.0))
        } else {
            1.0 + 0.22 * (1.0 - bias_ratio)
        };
        let gap_scale = 1.0 / (1.0 + 0.06 * max_f64(head_gap_microns - 2.0, 0.0));
        let spacing_scale = 1.0 / (1.0 + 0.35 * spacing_microns);
        let fc = clamp_f64(
            base_fc * bias_scale * gap_scale * spacing_scale,
            2400.0,
            sample_rate * 0.45,
        );
        self.cutoff_hz = fc;

        let loss_10k = Self::physical_loss_db(
            10000.0,
            speed,
            head_gap_microns,
            spacing_microns,
            bias_ratio,
            formulation,
        );
        self.bias_loss_db_at_10k = loss_10k;

        let shelf_atten = clamp_f64(loss_10k * 0.48, -14.0, 0.0);
        let shelf_fc = clamp_f64(fc * 0.42, 1800.0, sample_rate * 0.35);
        self.shelf_coeffs = BiquadCoeffs::high_shelf(sample_rate, shelf_fc, 0.65, shelf_atten);
        self.lp_stage1_coeffs = BiquadCoeffs::lowpass(sample_rate, fc, 0.68);
        self.lp_stage2_coeffs = FirstOrderCoeffs::one_pole_lowpass(
            sample_rate,
            clamp_f64(fc * 1.18, 2800.0, sample_rate * 0.46),
        );

        self.harmonic_tilt = if bias_ratio < 1.0 {
            1.0 + 0.85 * (1.0 - bias_ratio)
        } else {
            1.0 / (1.0 + 0.25 * (bias_ratio - 1.0))
        };
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s1 = self.shelf_state.process(&self.shelf_coeffs, x);
        let s2 = self.lp_stage1_state.process(&self.lp_stage1_coeffs, s1);
        self.lp_stage2_state.process(&self.lp_stage2_coeffs, s2)
    }

    fn magnitude_at(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        self.shelf_coeffs.magnitude_at(sample_rate, freq_hz)
            * self.lp_stage1_coeffs.magnitude_at(sample_rate, freq_hz)
            * self.lp_stage2_coeffs.magnitude_at(sample_rate, freq_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct JilesAthertonCore {
    m_s: f64,
    a: f64,
    alpha: f64,
    k: f64,
    c: f64,
    h_prev: f64,
    m_prev: f64,
    peak_m_ratio: f64,
    solver: HysteresisSolver,
}

impl JilesAthertonCore {
    fn new() -> Self {
        Self {
            m_s: 1.25,
            a: 0.68,
            alpha: 0.018,
            k: 0.58,
            c: 0.26,
            h_prev: 0.0,
            m_prev: 0.0,
            peak_m_ratio: 0.0,
            solver: HysteresisSolver::Rk2,
        }
    }

    fn reset(&mut self) {
        self.h_prev = 0.0;
        self.m_prev = 0.0;
        self.peak_m_ratio = 0.0;
    }

    fn configure(
        &mut self,
        formulation: TapeFormulation,
        hysteresis_amount: f64,
        bias_ratio: f64,
        solver: HysteresisSolver,
    ) {
        let amt = clamp_f64(hysteresis_amount, 0.0, 1.0);
        let bias_soften = clamp_f64(1.0 / (0.65 + 0.35 * bias_ratio), 0.45, 1.45);
        self.m_s = formulation.saturation_flux();
        self.a = max_f64(formulation.domain_density() * bias_soften, 0.15);
        self.alpha = formulation.coupling_alpha() * amt;
        self.k = max_f64(formulation.coercivity() * amt * 0.85, 0.05);
        self.c = clamp_f64(
            formulation.reversibility_c() + (1.0 - amt) * 0.65,
            0.05,
            0.99,
        );
        self.solver = solver;
    }

    #[inline]
    fn dm_dh(&self, h: f64, m: f64, delta_sign: f64) -> f64 {
        let q = (h + self.alpha * m) / self.a;
        let m_an = self.m_s * langevin(q);
        let dm_an_dq = self.m_s * langevin_deriv(q);
        let diff = m_an - m;
        let pinning = delta_sign * self.k - self.alpha * diff;
        let denom = if abs_f64(pinning) < 1.0e-4 {
            if pinning >= 0.0 { 1.0e-4 } else { -1.0e-4 }
        } else {
            pinning
        };
        let num =
            (1.0 - self.c) * diff * (dm_an_dq / self.a) + self.c * (dm_an_dq / self.a) * denom;
        let deriv = num / (denom * (1.0 - self.c) + self.c * denom);
        let irrev = if (delta_sign > 0.0 && diff > 0.0) || (delta_sign < 0.0 && diff < 0.0) {
            diff / denom
        } else {
            0.0
        };
        let raw = (1.0 - self.c) * irrev + self.c * (dm_an_dq / self.a);
        let blended = 0.5 * (raw + deriv);
        if blended.is_finite() {
            clamp_f64(blended, 0.0, 8.0)
        } else {
            0.0
        }
    }

    #[inline]
    fn process_sample(&mut self, h_in: f64, amount: f64) -> f64 {
        if amount <= 1.0e-5 {
            self.h_prev = h_in;
            self.m_prev = h_in;
            return h_in;
        }
        let h = clamp_f64(h_in, -FLUX_CLAMP_LIMIT, FLUX_CLAMP_LIMIT);
        let dh = h - self.h_prev;
        let delta_sign = if dh >= 0.0 { 1.0 } else { -1.0 };

        let m_next = match self.solver {
            HysteresisSolver::Euler => {
                let k1 = self.dm_dh(self.h_prev, self.m_prev, delta_sign);
                self.m_prev + dh * k1
            }
            HysteresisSolver::Rk2 => {
                let k1 = self.dm_dh(self.h_prev, self.m_prev, delta_sign);
                let h_mid = self.h_prev + 0.5 * dh;
                let m_mid = self.m_prev + 0.5 * dh * k1;
                let k2 = self.dm_dh(h_mid, m_mid, delta_sign);
                self.m_prev + dh * k2
            }
            HysteresisSolver::Rk4 => {
                let k1 = self.dm_dh(self.h_prev, self.m_prev, delta_sign);
                let h_mid = self.h_prev + 0.5 * dh;
                let k2 = self.dm_dh(h_mid, self.m_prev + 0.5 * dh * k1, delta_sign);
                let k3 = self.dm_dh(h_mid, self.m_prev + 0.5 * dh * k2, delta_sign);
                let k4 = self.dm_dh(h, self.m_prev + dh * k3, delta_sign);
                self.m_prev + (dh / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
            }
        };

        let clamped_m = if m_next.is_finite() {
            let norm = m_next / max_f64(self.m_s, 0.25);
            tanh_f64(norm) * self.m_s
        } else {
            0.0
        };

        self.h_prev = h;
        self.m_prev = clamped_m;

        let ratio = abs_f64(clamped_m) / max_f64(self.m_s, 0.25);
        if ratio > self.peak_m_ratio {
            self.peak_m_ratio = ratio;
        }

        let soft_sat = tanh_f64(h / max_f64(self.m_s, 0.25)) * self.m_s;
        let out = clamped_m * amount + soft_sat * (1.0 - amount);
        sanitize_sample(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct AzimuthDelayLine {
    buffer: [f64; AZIMUTH_BUFFER_LEN],
    write_pos: usize,
    delay_samples: f64,
}

impl AzimuthDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; AZIMUTH_BUFFER_LEN],
            write_pos: 0,
            delay_samples: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; AZIMUTH_BUFFER_LEN];
        self.write_pos = 0;
    }

    fn set_delay(&mut self, samples: f64) {
        self.delay_samples = clamp_f64(samples, 0.0, (AZIMUTH_BUFFER_LEN - 4) as f64);
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.buffer[self.write_pos] = x;
        let result = if self.delay_samples < 1.0e-5 {
            x
        } else {
            let base_delay = floor_f64(self.delay_samples) as usize;
            let frac = self.delay_samples - (base_delay as f64);
            let idx0 = (self.write_pos + AZIMUTH_BUFFER_LEN - base_delay) % AZIMUTH_BUFFER_LEN;
            let idx1 = (idx0 + AZIMUTH_BUFFER_LEN - 1) % AZIMUTH_BUFFER_LEN;
            self.buffer[idx0] * (1.0 - frac) + self.buffer[idx1] * frac
        };
        self.write_pos = (self.write_pos + 1) % AZIMUTH_BUFFER_LEN;
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DcBlocker {
    x1: f64,
    y1: f64,
    r: f64,
}

impl DcBlocker {
    fn new() -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            r: 0.995,
        }
    }

    fn configure(&mut self, sample_rate: f64) {
        let fc = 6.0;
        self.r = clamp_f64(exp_f64(-MATH_TAU * fc / sample_rate), 0.98, 0.9997);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = if y.is_finite() { y } else { 0.0 };
        self.y1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ParameterSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParameterSmoother {
    fn new(initial: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 0.02,
        }
    }

    fn configure(&mut self, sample_rate: f64, time_ms: f64) {
        let tc = max_f64(time_ms, 0.5) * 0.001;
        self.coeff = clamp_f64(1.0 - exp_f64(-1.0 / (sample_rate * tc)), 0.0005, 1.0);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, val: f64) {
        self.current = val;
        self.target = val;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NoiseGenerator {
    state: u64,
}

impl NoiseGenerator {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    #[inline]
    fn next_bipolar(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        let norm = ((x >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
        norm * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DownsamplerFilter {
    stage1_coeffs: BiquadCoeffs,
    stage2_coeffs: BiquadCoeffs,
    stage1_state: BiquadState,
    stage2_state: BiquadState,
}

impl DownsamplerFilter {
    fn new() -> Self {
        Self {
            stage1_coeffs: BiquadCoeffs::identity(),
            stage2_coeffs: BiquadCoeffs::identity(),
            stage1_state: BiquadState::new(),
            stage2_state: BiquadState::new(),
        }
    }

    fn reset(&mut self) {
        self.stage1_state.reset();
        self.stage2_state.reset();
    }

    fn configure(&mut self, oversampled_rate: f64, base_rate: f64, factor: usize) {
        if factor <= 1 {
            self.stage1_coeffs = BiquadCoeffs::identity();
            self.stage2_coeffs = BiquadCoeffs::identity();
            return;
        }
        let cutoff = clamp_f64(base_rate * 0.43, 3000.0, oversampled_rate * 0.42);
        self.stage1_coeffs = BiquadCoeffs::lowpass(oversampled_rate, cutoff, 0.5411961);
        self.stage2_coeffs = BiquadCoeffs::lowpass(oversampled_rate, cutoff, 1.3065630);
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s1 = self.stage1_state.process(&self.stage1_coeffs, x);
        self.stage2_state.process(&self.stage2_coeffs, s1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelPipeline {
    emphasis: EmphasisNetwork,
    head_bump: HeadBumpSection,
    bias_model: BiasSelfErasureModel,
    hysteresis: JilesAthertonCore,
    azimuth: AzimuthDelayLine,
    dc_blocker: DcBlocker,
    downsampler: DownsamplerFilter,
    noise: NoiseGenerator,
    prev_input: f64,
}

impl ChannelPipeline {
    fn new(seed: u64) -> Self {
        Self {
            emphasis: EmphasisNetwork::new(),
            head_bump: HeadBumpSection::new(),
            bias_model: BiasSelfErasureModel::new(),
            hysteresis: JilesAthertonCore::new(),
            azimuth: AzimuthDelayLine::new(),
            dc_blocker: DcBlocker::new(),
            downsampler: DownsamplerFilter::new(),
            noise: NoiseGenerator::new(seed),
            prev_input: 0.0,
        }
    }

    fn reset(&mut self) {
        self.emphasis.reset();
        self.head_bump.reset();
        self.bias_model.reset();
        self.hysteresis.reset();
        self.azimuth.reset();
        self.dc_blocker.reset();
        self.downsampler.reset();
        self.prev_input = 0.0;
    }

    fn configure(&mut self, cfg: &TapeHeadConfig, channel_index: usize) {
        let os_rate = cfg.sample_rate * (cfg.oversample_factor as f64);
        self.emphasis
            .configure(cfg.sample_rate, cfg.speed, cfg.emphasis);
        self.head_bump.configure(
            cfg.sample_rate,
            cfg.speed,
            cfg.contour,
            cfg.head_bump_db,
            cfg.head_gap_microns,
        );
        self.bias_model.configure(
            cfg.sample_rate,
            cfg.speed,
            cfg.formulation,
            cfg.head_gap_microns,
            cfg.spacing_microns,
            cfg.bias_ratio,
        );
        self.hysteresis.configure(
            cfg.formulation,
            cfg.hysteresis_amount,
            cfg.bias_ratio,
            cfg.solver,
        );
        self.dc_blocker.configure(cfg.sample_rate);
        self.downsampler
            .configure(os_rate, cfg.sample_rate, cfg.oversample_factor);

        if channel_index == 0 {
            self.azimuth.set_delay(max_f64(-cfg.azimuth_samples, 0.0));
        } else {
            self.azimuth.set_delay(max_f64(cfg.azimuth_samples, 0.0));
        }
    }

    #[inline]
    fn process_nonlinear_oversampled(
        &mut self,
        x: f64,
        drive_lin: f64,
        hyst_amt: f64,
        factor: usize,
        noise_lin: f64,
        enable_noise: bool,
    ) -> f64 {
        let f = factor.clamp(1, MAX_OVERSAMPLE);
        let tilt = self.bias_model.harmonic_tilt;
        let inv_f = 1.0 / (f as f64);
        let mut last = 0.0;
        for step in 0..f {
            let t = ((step + 1) as f64) * inv_f;
            let interp = self.prev_input + (x - self.prev_input) * t;
            let mut driven = interp * drive_lin * tilt;
            if enable_noise {
                driven += self.noise.next_bipolar() * noise_lin;
            }
            let mag = self.hysteresis.process_sample(driven, hyst_amt);
            let out_s = if f > 1 {
                self.downsampler.process(mag)
            } else {
                mag
            };
            last = out_s;
        }
        self.prev_input = x;
        last
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeMeterSnapshot {
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub peak_flux_ratio: f64,
    pub estimated_compression_db: f64,
    pub bias_loss_10k_db: f64,
    pub bump_center_hz: f64,
    pub bump_gain_db: f64,
    pub protected_sample_count: u64,
}

impl TapeMeterSnapshot {
    pub fn empty() -> Self {
        Self {
            input_peak_db: DB_FLOOR,
            output_peak_db: DB_FLOOR,
            input_rms_db: DB_FLOOR,
            output_rms_db: DB_FLOOR,
            peak_flux_ratio: 0.0,
            estimated_compression_db: 0.0,
            bias_loss_10k_db: 0.0,
            bump_center_hz: 94.0,
            bump_gain_db: 0.0,
            protected_sample_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TapeHeadBumpHysteresisBiasDsp {
    config: TapeHeadConfig,
    channels: [ChannelPipeline; MAX_CHANNELS],
    drive_smoother: ParameterSmoother,
    trim_smoother: ParameterSmoother,
    wet_smoother: ParameterSmoother,
    input_peak: f64,
    output_peak: f64,
    input_rms_acc: f64,
    output_rms_acc: f64,
    meter_frames: u64,
    protected_sample_count: u64,
}

impl TapeHeadBumpHysteresisBiasDsp {
    pub fn new(config: TapeHeadConfig) -> Result<Self, TapeHeadError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            channels: [
                ChannelPipeline::new(0x1f83_d9ab_fb41_bd6b),
                ChannelPipeline::new(0x5be0_cd19_137e_2179),
            ],
            drive_smoother: ParameterSmoother::new(db_to_lin(config.drive_db)),
            trim_smoother: ParameterSmoother::new(db_to_lin(config.output_trim_db)),
            wet_smoother: ParameterSmoother::new(config.wet_dry),
            input_peak: 0.0,
            output_peak: 0.0,
            input_rms_acc: 0.0,
            output_rms_acc: 0.0,
            meter_frames: 0,
            protected_sample_count: 0,
        };
        dsp.reconfigure_internal(true);
        Ok(dsp)
    }

    pub fn studio_master_15ips(sample_rate: f64) -> Result<Self, TapeHeadError> {
        Self::new(TapeHeadConfig::studio_master_15ips(sample_rate))
    }

    pub fn mastering_30ips(sample_rate: f64) -> Result<Self, TapeHeadError> {
        Self::new(TapeHeadConfig::mastering_30ips(sample_rate))
    }

    pub fn vintage_warm_7_5ips(sample_rate: f64) -> Result<Self, TapeHeadError> {
        Self::new(TapeHeadConfig::vintage_warm_7_5ips(sample_rate))
    }

    fn reconfigure_internal(&mut self, snap_smoothers: bool) {
        self.channels[0].configure(&self.config, 0);
        self.channels[1].configure(&self.config, 1);
        self.drive_smoother.configure(self.config.sample_rate, 6.0);
        self.trim_smoother.configure(self.config.sample_rate, 6.0);
        self.wet_smoother.configure(self.config.sample_rate, 8.0);
        let drive_lin = db_to_lin(self.config.drive_db);
        let trim_lin = db_to_lin(self.config.output_trim_db);
        if snap_smoothers {
            self.drive_smoother.snap(drive_lin);
            self.trim_smoother.snap(trim_lin);
            self.wet_smoother.snap(self.config.wet_dry);
        } else {
            self.drive_smoother.set_target(drive_lin);
            self.trim_smoother.set_target(trim_lin);
            self.wet_smoother.set_target(self.config.wet_dry);
        }
    }

    pub fn config(&self) -> &TapeHeadConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TapeHeadConfig) -> Result<(), TapeHeadError> {
        config.validate()?;
        self.config = config;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.drive_smoother.snap(db_to_lin(self.config.drive_db));
        self.trim_smoother
            .snap(db_to_lin(self.config.output_trim_db));
        self.wet_smoother.snap(self.config.wet_dry);
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.input_rms_acc = 0.0;
        self.output_rms_acc = 0.0;
        self.meter_frames = 0;
        self.protected_sample_count = 0;
        self.channels[0].hysteresis.peak_m_ratio = 0.0;
        self.channels[1].hysteresis.peak_m_ratio = 0.0;
    }

    pub fn set_speed(&mut self, speed: TapeSpeed) {
        self.config.speed = speed;
        self.reconfigure_internal(false);
    }

    pub fn set_emphasis(&mut self, emphasis: EmphasisStandard) {
        self.config.emphasis = emphasis;
        self.reconfigure_internal(false);
    }

    pub fn set_formulation(&mut self, formulation: TapeFormulation) {
        self.config.formulation = formulation;
        self.reconfigure_internal(false);
    }

    pub fn set_contour(&mut self, contour: BumpContourMode) {
        self.config.contour = contour;
        self.reconfigure_internal(false);
    }

    pub fn set_solver(&mut self, solver: HysteresisSolver) {
        self.config.solver = solver;
        self.reconfigure_internal(false);
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(drive_db) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if drive_db < -24.0 || drive_db > 36.0 {
            return Err(TapeHeadError::InvalidDriveDb);
        }
        self.config.drive_db = drive_db;
        self.drive_smoother.set_target(db_to_lin(drive_db));
        Ok(())
    }

    pub fn set_head_bump_db(&mut self, bump_db: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(bump_db) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if bump_db < -12.0 || bump_db > 12.0 {
            return Err(TapeHeadError::InvalidHeadBumpDb);
        }
        self.config.head_bump_db = bump_db;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_head_gap_microns(&mut self, gap_microns: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(gap_microns) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if gap_microns < 0.5 || gap_microns > 25.0 {
            return Err(TapeHeadError::InvalidHeadGapMicrons);
        }
        self.config.head_gap_microns = gap_microns;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_spacing_microns(&mut self, spacing_microns: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(spacing_microns) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if spacing_microns < 0.0 || spacing_microns > 5.0 {
            return Err(TapeHeadError::InvalidSpacingMicrons);
        }
        self.config.spacing_microns = spacing_microns;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_bias_ratio(&mut self, bias_ratio: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(bias_ratio) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if bias_ratio < 0.2 || bias_ratio > 2.5 {
            return Err(TapeHeadError::InvalidBiasRatio);
        }
        self.config.bias_ratio = bias_ratio;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_azimuth_samples(&mut self, azimuth_samples: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(azimuth_samples) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if abs_f64(azimuth_samples) > 12.0 {
            return Err(TapeHeadError::InvalidAzimuthSamples);
        }
        self.config.azimuth_samples = azimuth_samples;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_wet_dry(&mut self, wet_dry: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(wet_dry) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if wet_dry < 0.0 || wet_dry > 1.0 {
            return Err(TapeHeadError::InvalidWetDry);
        }
        self.config.wet_dry = wet_dry;
        self.wet_smoother.set_target(wet_dry);
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, trim_db: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(trim_db) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if trim_db < -24.0 || trim_db > 24.0 {
            return Err(TapeHeadError::InvalidOutputTrimDb);
        }
        self.config.output_trim_db = trim_db;
        self.trim_smoother.set_target(db_to_lin(trim_db));
        Ok(())
    }

    pub fn set_hysteresis_amount(&mut self, amount: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(amount) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if amount < 0.0 || amount > 1.0 {
            return Err(TapeHeadError::InvalidHysteresisParam);
        }
        self.config.hysteresis_amount = amount;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_oversample_factor(&mut self, factor: usize) -> Result<(), TapeHeadError> {
        if factor != 1 && factor != 2 && factor != 4 {
            return Err(TapeHeadError::InvalidOversampleFactor);
        }
        self.config.oversample_factor = factor;
        self.reconfigure_internal(false);
        Ok(())
    }

    pub fn set_noise_enabled(&mut self, enabled: bool, floor_db: f64) -> Result<(), TapeHeadError> {
        if !is_finite_f64(floor_db) {
            return Err(TapeHeadError::NonFiniteParameter);
        }
        if floor_db < -120.0 || floor_db > -36.0 {
            return Err(TapeHeadError::InvalidNoiseFloorDb);
        }
        self.config.enable_noise = enabled;
        self.config.noise_floor_db = floor_db;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    #[inline]
    fn compute_makeup_gain(&self, drive_lin: f64) -> f64 {
        if !self.config.auto_makeup || drive_lin <= MATH_EPS {
            return 1.0;
        }
        let sat = max_f64(self.config.formulation.saturation_flux(), 0.25);
        let ref_in = drive_lin;
        let expected_out = tanh_f64(ref_in / sat) * sat;
        if expected_out > MATH_EPS {
            clamp_f64(1.0 / expected_out, 0.25, 4.0) * min_f64(drive_lin, 1.0)
        } else {
            1.0
        }
    }

    #[inline]
    fn process_channel_core(
        &mut self,
        ch_idx: usize,
        input: f64,
        drive_lin: f64,
        trim_lin: f64,
        wet: f64,
        makeup_lin: f64,
        noise_lin: f64,
    ) -> f64 {
        if !input.is_finite() {
            self.protected_sample_count = self.protected_sample_count.saturating_add(1);
            return 0.0;
        }
        if self.config.bypass {
            return input;
        }
        let ch = &mut self.channels[ch_idx];
        let pre = ch.emphasis.process_pre(input);
        let hyst_out = ch.process_nonlinear_oversampled(
            pre,
            drive_lin,
            self.config.hysteresis_amount,
            self.config.oversample_factor,
            noise_lin,
            self.config.enable_noise,
        );
        let de = ch.emphasis.process_de(hyst_out);
        let bumped = ch.head_bump.process(de);
        let biased = ch.bias_model.process(bumped);
        let delayed = ch.azimuth.process(biased);
        let cleaned = ch.dc_blocker.process(delayed);
        let wet_sample = cleaned * makeup_lin * trim_lin;
        let blended = input * (1.0 - wet) + wet_sample * wet;
        if !blended.is_finite() {
            self.protected_sample_count = self.protected_sample_count.saturating_add(1);
            0.0
        } else {
            clamp_f64(blended, -16.0, 16.0)
        }
    }

    #[inline]
    fn record_meters(&mut self, in_mag: f64, out_mag: f64) {
        if in_mag > self.input_peak {
            self.input_peak = in_mag;
        }
        if out_mag > self.output_peak {
            self.output_peak = out_mag;
        }
        self.input_rms_acc += in_mag * in_mag;
        self.output_rms_acc += out_mag * out_mag;
        self.meter_frames = self.meter_frames.saturating_add(1);
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let drive_lin = self.drive_smoother.next();
        let trim_lin = self.trim_smoother.next();
        let wet = self.wet_smoother.next();
        let makeup = self.compute_makeup_gain(drive_lin);
        let noise_lin = db_to_lin(self.config.noise_floor_db);
        let out = self.process_channel_core(0, input, drive_lin, trim_lin, wet, makeup, noise_lin);
        self.record_meters(abs_f64(sanitize_sample(input)), abs_f64(out));
        out
    }

    pub fn process_frame_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let drive_lin = self.drive_smoother.next();
        let trim_lin = self.trim_smoother.next();
        let wet = self.wet_smoother.next();
        let makeup = self.compute_makeup_gain(drive_lin);
        let noise_lin = db_to_lin(self.config.noise_floor_db);
        let out_l = self.process_channel_core(0, left, drive_lin, trim_lin, wet, makeup, noise_lin);
        let out_r =
            self.process_channel_core(1, right, drive_lin, trim_lin, wet, makeup, noise_lin);
        let in_mag = max_f64(
            abs_f64(sanitize_sample(left)),
            abs_f64(sanitize_sample(right)),
        );
        let out_mag = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.record_meters(in_mag, out_mag);
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TapeHeadError> {
        if left.len() != right.len() {
            return Err(TapeHeadError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            let (l, r) = self.process_frame_stereo(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }

    pub fn process_block_interleaved(
        &mut self,
        buffer: &mut [f64],
        channels: usize,
    ) -> Result<(), TapeHeadError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(TapeHeadError::InvalidChannelCount);
        }
        if !buffer.len().is_multiple_of(channels) {
            return Err(TapeHeadError::InvalidBufferLength);
        }
        if channels == 1 {
            self.process_block_mono(buffer);
            return Ok(());
        }
        let frames = buffer.len() / 2;
        for f in 0..frames {
            let idx = f * 2;
            let (l, r) = self.process_frame_stereo(buffer[idx], buffer[idx + 1]);
            buffer[idx] = l;
            buffer[idx + 1] = r;
        }
        Ok(())
    }

    pub fn estimate_magnitude_db_at_hz(&self, freq_hz: f64) -> f64 {
        let sr = self.config.sample_rate;
        let f = clamp_f64(freq_hz, 10.0, sr * 0.48);
        let ch = &self.channels[0];
        let emph = ch.emphasis.net_magnitude_at(sr, f);
        let bump = ch.head_bump.magnitude_at(sr, f);
        let bias = ch.bias_model.magnitude_at(sr, f);
        let total = emph * bump * bias;
        lin_to_db(total)
    }

    pub fn bias_self_erasure_loss_db_at_hz(&self, freq_hz: f64) -> f64 {
        BiasSelfErasureModel::physical_loss_db(
            freq_hz,
            self.config.speed,
            self.config.head_gap_microns,
            self.config.spacing_microns,
            self.config.bias_ratio,
            self.config.formulation,
        )
    }

    pub fn telemetry(&self) -> TapeMeterSnapshot {
        let frames = max_f64(self.meter_frames as f64, 1.0);
        let in_rms = sqrt_f64(self.input_rms_acc / frames);
        let out_rms = sqrt_f64(self.output_rms_acc / frames);
        let peak_flux = max_f64(
            self.channels[0].hysteresis.peak_m_ratio,
            self.channels[1].hysteresis.peak_m_ratio,
        );
        let in_peak_db = lin_to_db(self.input_peak);
        let out_peak_db = lin_to_db(self.output_peak);
        let comp_db = if self.input_peak > 1.0e-5 {
            max_f64(in_peak_db - out_peak_db, 0.0)
        } else {
            0.0
        };
        TapeMeterSnapshot {
            input_peak_db: in_peak_db,
            output_peak_db: out_peak_db,
            input_rms_db: lin_to_db(in_rms),
            output_rms_db: lin_to_db(out_rms),
            peak_flux_ratio: peak_flux,
            estimated_compression_db: comp_db,
            bias_loss_10k_db: self.channels[0].bias_model.bias_loss_db_at_10k,
            bump_center_hz: self.channels[0].head_bump.active_center_hz,
            bump_gain_db: self.channels[0].head_bump.active_gain_db,
            protected_sample_count: self.protected_sample_count,
        }
    }
}

#[cfg(test)]
mod tests;
