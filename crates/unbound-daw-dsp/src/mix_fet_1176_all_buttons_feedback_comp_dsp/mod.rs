#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN2: f64 = core::f64::consts::LN_2;
const INV_LN2: f64 = core::f64::consts::LOG2_E;
const LN10: f64 = core::f64::consts::LN_10;
const DB_TO_LN: f64 = LN10 / 20.0;
const LN_TO_DB: f64 = 20.0 / LN10;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_INPUT_GAIN_DB: f64 = -48.0;
const MAX_INPUT_GAIN_DB: f64 = 48.0;
const MIN_OUTPUT_GAIN_DB: f64 = -48.0;
const MAX_OUTPUT_GAIN_DB: f64 = 48.0;
const MIN_ATTACK_US: f64 = 20.0;
const MAX_ATTACK_US: f64 = 800.0;
const MIN_RELEASE_MS: f64 = 50.0;
const MAX_RELEASE_MS: f64 = 1_100.0;
const MIN_SIDECHAIN_HPF_HZ: f64 = 0.0;
const MAX_SIDECHAIN_HPF_HZ: f64 = 500.0;
const MIN_BIAS_TRIM: f64 = -1.0;
const MAX_BIAS_TRIM: f64 = 1.0;
const MIN_TRANSFORMER_DRIVE: f64 = 0.0;
const MAX_TRANSFORMER_DRIVE: f64 = 2.0;
const MIN_CALIBRATION_DB: f64 = -36.0;
const MAX_CALIBRATION_DB: f64 = 0.0;
const MAX_STEREO_LINK: f64 = 1.0;
const MIN_STEREO_LINK: f64 = 0.0;
const FLOOR_LIN: f64 = 1.0e-12;
const FLOOR_DB: f64 = -240.0;
const DC_BLOCK_HZ: f64 = 10.0;
const VU_RISE_MS: f64 = 300.0;
const VU_FALL_MS: f64 = 350.0;
const MAX_FEEDBACK_ITERATIONS: usize = 6;
const FEEDBACK_CONVERGENCE_EPS: f64 = 1.0e-5;
const PRESET_COUNT: usize = 8;
const MAX_SIGNAL_MAG: f64 = 64.0;
const HALF_BAND_TAPS: usize = 15;
const HALF_BAND_CENTER: usize = 7;

const HALF_BAND_COEFFS: [f64; HALF_BAND_TAPS] = [
    -0.002_685_546_875,
    0.0,
    0.015_869_140_625,
    0.0,
    -0.060_791_015_625,
    0.0,
    0.297_607_421_875,
    0.5,
    0.297_607_421_875,
    0.0,
    -0.060_791_015_625,
    0.0,
    0.015_869_140_625,
    0.0,
    -0.002_685_546_875,
];

#[inline]
fn f64_abs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn f64_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn f64_clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[cfg(test)]
#[inline]
fn f64_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[inline]
fn f64_copysign(mag: f64, sign: f64) -> f64 {
    let m = mag.to_bits() & 0x7fff_ffff_ffff_ffff;
    let s = sign.to_bits() & 0x8000_0000_0000_0000;
    f64::from_bits(m | s)
}

#[inline]
fn f64_is_finite(x: f64) -> bool {
    (x.to_bits() & 0x7ff0_0000_0000_0000) != 0x7ff0_0000_0000_0000
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if f64_is_finite(x) { x } else { 0.0 }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if (x.to_bits() & 0x7f80_0000) != 0x7f80_0000 {
        x
    } else {
        0.0
    }
}

#[inline]
fn f64_floor(x: f64) -> f64 {
    if !f64_is_finite(x) || f64_abs(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = x as i64 as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
fn f64_round(x: f64) -> f64 {
    if x >= 0.0 {
        f64_floor(x + 0.5)
    } else {
        -f64_floor(-x + 0.5)
    }
}

#[inline]
fn f64_sqrt(x: f64) -> f64 {
    if x <= 0.0 || !f64_is_finite(x) {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut y = approx;
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[inline]
fn f64_exp(x: f64) -> f64 {
    if !f64_is_finite(x) {
        return if x < 0.0 { 0.0 } else { f64::MAX };
    }
    if x > 700.0 {
        return f64::from_bits(0x7fc0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = f64_round(x * INV_LN2);
    let k = k_f as i64;
    let r = x - k_f * LN2;
    let r2 = r * r;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5040.0)))))));
    let _ = r2;
    let scale_bits = ((k + 1023) as u64) << 52;
    if k < -1022 {
        let mut val = p;
        let mut rem = k;
        while rem < -1000 {
            val *= f64::from_bits(((1023 - 1000) as u64) << 52);
            rem += 1000;
        }
        val * f64::from_bits(((rem + 1023) as u64) << 52)
    } else if k > 1023 {
        f64::MAX
    } else {
        p * f64::from_bits(scale_bits)
    }
}

#[inline]
fn f64_ln(x: f64) -> f64 {
    if x <= 0.0 || !f64_is_finite(x) {
        return FLOOR_DB * DB_TO_LN;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut frac = bits & 0x000f_ffff_ffff_ffff;
    let mut exp = raw_exp - 1023;
    if raw_exp == 0 {
        if frac == 0 {
            return FLOOR_DB * DB_TO_LN;
        }
        let mut shift = 0_i64;
        while (frac & 0x0010_0000_0000_0000) == 0 {
            frac <<= 1;
            shift += 1;
        }
        frac &= 0x000f_ffff_ffff_ffff;
        exp = -1022 - shift;
    }
    let mut m = f64::from_bits(frac | 0x3ff0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut acc = t;
    let mut term = t;
    let mut n = 3.0;
    let mut i = 0;
    while i < 12 {
        term *= t2;
        acc += term / n;
        n += 2.0;
        i += 1;
    }
    2.0 * acc + (exp as f64) * LN2
}

#[inline]
fn f64_powf(base: f64, exp: f64) -> f64 {
    if base <= 0.0 {
        if exp == 0.0 {
            return 1.0;
        }
        return 0.0;
    }
    f64_exp(exp * f64_ln(base))
}

#[cfg(test)]
#[inline]
fn f64_pow10(x: f64) -> f64 {
    f64_exp(x * LN10)
}

#[cfg(test)]
#[inline]
fn f64_log10(x: f64) -> f64 {
    f64_ln(x) / LN10
}

#[inline]
fn wrap_pi(mut x: f64) -> f64 {
    if !f64_is_finite(x) {
        return 0.0;
    }
    let k = f64_round(x / TAU);
    x -= k * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    x
}

#[inline]
fn f64_sin(x: f64) -> f64 {
    let mut r = wrap_pi(x);
    let mut sign = 1.0;
    if r > 0.5 * PI {
        r = PI - r;
    } else if r < -0.5 * PI {
        r = -PI - r;
    }
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    let r2 = r * r;
    let poly = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0
                                + r2 * (1.0 / 6_227_020_800.0 - r2 / 1_307_674_368_000.0)))))));
    sign * poly
}

#[inline]
fn f64_cos(x: f64) -> f64 {
    f64_sin(x + 0.5 * PI)
}

#[inline]
fn f64_tanh(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2 = f64_exp(-2.0 * f64_abs(x));
    let val = (1.0 - e2) / (1.0 + e2);
    f64_copysign(val, x)
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    f64_exp(db * DB_TO_LN)
}

#[inline]
fn lin_to_db(lin: f64) -> f64 {
    let mag = f64_max(f64_abs(lin), FLOOR_LIN);
    f64_ln(mag) * LN_TO_DB
}

#[inline]
fn lin_to_db_floor(lin: f64, floor_db: f64) -> f64 {
    let mag = f64_abs(lin);
    if mag <= FLOOR_LIN {
        floor_db
    } else {
        f64_max(f64_ln(mag) * LN_TO_DB, floor_db)
    }
}

#[inline]
fn time_const_coeff(time_sec: f64, sample_rate: f64) -> f64 {
    if time_sec <= 0.0 || sample_rate <= 0.0 {
        return 0.0;
    }
    f64_clamp(f64_exp(-1.0 / (time_sec * sample_rate)), 0.0, 0.999_999)
}

#[inline]
fn us_to_coeff(time_us: f64, sample_rate: f64) -> f64 {
    time_const_coeff(time_us * 1.0e-6, sample_rate)
}

#[inline]
fn ms_to_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    time_const_coeff(time_ms * 1.0e-3, sample_rate)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fet1176Error {
    InvalidSampleRate,
    InvalidInputGain,
    InvalidOutputGain,
    InvalidAttackUs,
    InvalidReleaseMs,
    InvalidMix,
    InvalidSidechainHpfHz,
    InvalidBiasTrim,
    InvalidTransformerDrive,
    InvalidStereoLink,
    InvalidCalibrationDb,
    InvalidInputBuffer,
    InvalidParameterValue,
    SolverDidNotConverge,
    InvalidPresetIndex,
}

impl Fet1176Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须在 8000 Hz 到 384000 Hz 之间且为有限数值",
            Self::InvalidInputGain => "输入增益无效：必须在 -48.0 dB 到 +48.0 dB 之间且为有限数值",
            Self::InvalidOutputGain => "输出增益无效：必须在 -48.0 dB 到 +48.0 dB 之间且为有限数值",
            Self::InvalidAttackUs => "启动时间无效：必须在 20.0 us 到 800.0 us 之间且为有限数值",
            Self::InvalidReleaseMs => "释放时间无效：必须在 50.0 ms 到 1100.0 ms 之间且为有限数值",
            Self::InvalidMix => "干湿比无效：必须在 0.0 到 1.0 之间且为有限数值",
            Self::InvalidSidechainHpfHz => {
                "侧链高通频率无效：必须在 0.0 Hz 到 500.0 Hz 之间且为有限数值"
            }
            Self::InvalidBiasTrim => "偏置微调无效：必须在 -1.0 到 +1.0 之间且为有限数值",
            Self::InvalidTransformerDrive => "变压器驱动无效：必须在 0.0 到 2.0 之间且为有限数值",
            Self::InvalidStereoLink => "立体声耦合度无效：必须在 0.0 到 1.0 之间且为有限数值",
            Self::InvalidCalibrationDb => {
                "校准参考电平无效：必须在 -36.0 dB 到 0.0 dB 之间且为有限数值"
            }
            Self::InvalidInputBuffer => "输入缓冲区无效：通道长度不匹配或缓冲区为空",
            Self::InvalidParameterValue => "参数数值无效：检测到 NaN 或无穷大",
            Self::SolverDidNotConverge => "反馈求解器未收敛：检测到异常信号幅度",
            Self::InvalidPresetIndex => "预设索引无效：超出内置预设范围",
        }
    }
}

impl fmt::Display for Fet1176Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioMode {
    Ratio4To1,
    Ratio8To1,
    Ratio12To1,
    Ratio20To1,
    AllButtons,
}

impl RatioMode {
    pub fn ratio_value(self) -> f64 {
        match self {
            Self::Ratio4To1 => 4.0,
            Self::Ratio8To1 => 8.0,
            Self::Ratio12To1 => 12.0,
            Self::Ratio20To1 => 20.0,
            Self::AllButtons => 28.0,
        }
    }

    pub fn threshold_db(self) -> f64 {
        match self {
            Self::Ratio4To1 => -18.0,
            Self::Ratio8To1 => -21.0,
            Self::Ratio12To1 => -23.5,
            Self::Ratio20To1 => -26.0,
            Self::AllButtons => -29.5,
        }
    }

    pub fn knee_width_db(self) -> f64 {
        match self {
            Self::Ratio4To1 => 6.0,
            Self::Ratio8To1 => 5.0,
            Self::Ratio12To1 => 4.0,
            Self::Ratio20To1 => 3.0,
            Self::AllButtons => 9.5,
        }
    }

    pub fn bias_voltage_offset(self) -> f64 {
        match self {
            Self::Ratio4To1 => 0.0,
            Self::Ratio8To1 => -0.11,
            Self::Ratio12To1 => -0.20,
            Self::Ratio20To1 => -0.31,
            Self::AllButtons => -0.49,
        }
    }

    pub fn attack_multiplier(self) -> f64 {
        match self {
            Self::Ratio4To1 => 1.0,
            Self::Ratio8To1 => 0.96,
            Self::Ratio12To1 => 0.93,
            Self::Ratio20To1 => 0.90,
            Self::AllButtons => 1.38,
        }
    }

    pub fn release_multiplier(self) -> f64 {
        match self {
            Self::Ratio4To1 => 1.0,
            Self::Ratio8To1 => 0.95,
            Self::Ratio12To1 => 0.90,
            Self::Ratio20To1 => 0.85,
            Self::AllButtons => 0.72,
        }
    }

    pub fn harmonic_boost(self) -> f64 {
        match self {
            Self::Ratio4To1 => 1.0,
            Self::Ratio8To1 => 1.15,
            Self::Ratio12To1 => 1.30,
            Self::Ratio20To1 => 1.48,
            Self::AllButtons => 2.15,
        }
    }

    pub fn all_buttons_active(self) -> bool {
        matches!(self, Self::AllButtons)
    }

    pub fn button_mask(self) -> u8 {
        match self {
            Self::Ratio4To1 => 0b0001,
            Self::Ratio8To1 => 0b0010,
            Self::Ratio12To1 => 0b0100,
            Self::Ratio20To1 => 0b1000,
            Self::AllButtons => 0b1111,
        }
    }

    pub fn from_button_mask(mask: u8) -> Self {
        let low = mask & 0b1111;
        if low.count_ones() >= 2 {
            Self::AllButtons
        } else if low & 0b1000 != 0 {
            Self::Ratio20To1
        } else if low & 0b0100 != 0 {
            Self::Ratio12To1
        } else if low & 0b0010 != 0 {
            Self::Ratio8To1
        } else {
            Self::Ratio4To1
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ratio4To1 => "4:1 柔和压缩",
            Self::Ratio8To1 => "8:1 经典压缩",
            Self::Ratio12To1 => "12:1 强力压限",
            Self::Ratio20To1 => "20:1 极限限制",
            Self::AllButtons => "All-Buttons 全按键英式模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionModel {
    RevABlueStripe,
    RevDBlackface,
    RevELn,
    RevGLn,
}

impl RevisionModel {
    pub fn input_drive_scale(self) -> f64 {
        match self {
            Self::RevABlueStripe => 1.38,
            Self::RevDBlackface => 1.05,
            Self::RevELn => 0.96,
            Self::RevGLn => 0.80,
        }
    }

    pub fn asymmetry(self) -> f64 {
        match self {
            Self::RevABlueStripe => 0.14,
            Self::RevDBlackface => 0.08,
            Self::RevELn => 0.06,
            Self::RevGLn => 0.025,
        }
    }

    pub fn fet_pinchoff_sharpness(self) -> f64 {
        match self {
            Self::RevABlueStripe => 1.75,
            Self::RevDBlackface => 2.05,
            Self::RevELn => 2.12,
            Self::RevGLn => 2.30,
        }
    }

    pub fn transformer_saturation(self) -> f64 {
        match self {
            Self::RevABlueStripe => 1.35,
            Self::RevDBlackface => 1.08,
            Self::RevELn => 0.95,
            Self::RevGLn => 0.72,
        }
    }

    pub fn hf_presence_tilt_db(self) -> f64 {
        match self {
            Self::RevABlueStripe => 1.1,
            Self::RevDBlackface => 0.35,
            Self::RevELn => 0.15,
            Self::RevGLn => -0.1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RevABlueStripe => "Rev A 蓝条纹",
            Self::RevDBlackface => "Rev D 黑面经典",
            Self::RevELn => "Rev E 低噪声",
            Self::RevGLn => "Rev G 现代洁净",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorTopology {
    Feedback,
    Feedforward,
    Hybrid,
}

impl DetectorTopology {
    pub fn feedback_weight(self) -> f64 {
        match self {
            Self::Feedback => 1.0,
            Self::Feedforward => 0.0,
            Self::Hybrid => 0.65,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterMode {
    GainReduction,
    Plus4Vu,
    Plus8Vu,
}

impl MeterMode {
    pub fn reference_db(self) -> f64 {
        match self {
            Self::GainReduction => 0.0,
            Self::Plus4Vu => -14.0,
            Self::Plus8Vu => -10.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn multiplier(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn latency_samples(self) -> usize {
        match self {
            Self::X1 => 0,
            Self::X2 => HALF_BAND_CENTER,
            Self::X4 => HALF_BAND_CENTER * 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fet1176Preset {
    VocalClassic,
    DrumRoomAllIn,
    BassPunch,
    MixBusGlue,
    ParallelCrush,
    SnareSnap,
    MasterLimiter,
    BlueStripeGrit,
}

impl Fet1176Preset {
    pub fn from_index(index: usize) -> Result<Self, Fet1176Error> {
        match index {
            0 => Ok(Self::VocalClassic),
            1 => Ok(Self::DrumRoomAllIn),
            2 => Ok(Self::BassPunch),
            3 => Ok(Self::MixBusGlue),
            4 => Ok(Self::ParallelCrush),
            5 => Ok(Self::SnareSnap),
            6 => Ok(Self::MasterLimiter),
            7 => Ok(Self::BlueStripeGrit),
            _ => Err(Fet1176Error::InvalidPresetIndex),
        }
    }

    pub fn count() -> usize {
        PRESET_COUNT
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalClassic => "经典人声压缩",
            Self::DrumRoomAllIn => "鼓房全按键爆炸",
            Self::BassPunch => "贝斯弹性推进",
            Self::MixBusGlue => "总线黏合轻压",
            Self::ParallelCrush => "并行重压染色",
            Self::SnareSnap => "军鼓瞬态冲击",
            Self::MasterLimiter => "母带快速限制",
            Self::BlueStripeGrit => "蓝条纹粗粝质感",
        }
    }

    pub fn to_config(self, sample_rate_hz: f64) -> Fet1176Config {
        let mut cfg = Fet1176Config::default_for_sample_rate(sample_rate_hz);
        match self {
            Self::VocalClassic => {
                cfg.input_gain_db = 12.0;
                cfg.output_gain_db = 4.0;
                cfg.attack_us = 250.0;
                cfg.release_ms = 240.0;
                cfg.ratio = RatioMode::Ratio4To1;
                cfg.revision = RevisionModel::RevDBlackface;
                cfg.sidechain_hpf_hz = 80.0;
                cfg.transformer_drive = 0.65;
                cfg.mix = 1.0;
            }
            Self::DrumRoomAllIn => {
                cfg.input_gain_db = 22.0;
                cfg.output_gain_db = 2.0;
                cfg.attack_us = 50.0;
                cfg.release_ms = 90.0;
                cfg.ratio = RatioMode::AllButtons;
                cfg.revision = RevisionModel::RevABlueStripe;
                cfg.sidechain_hpf_hz = 120.0;
                cfg.transformer_drive = 1.35;
                cfg.bias_trim = -0.15;
                cfg.mix = 0.65;
            }
            Self::BassPunch => {
                cfg.input_gain_db = 10.0;
                cfg.output_gain_db = 3.5;
                cfg.attack_us = 450.0;
                cfg.release_ms = 320.0;
                cfg.ratio = RatioMode::Ratio8To1;
                cfg.revision = RevisionModel::RevELn;
                cfg.sidechain_hpf_hz = 100.0;
                cfg.transformer_drive = 0.90;
                cfg.mix = 1.0;
            }
            Self::MixBusGlue => {
                cfg.input_gain_db = 6.0;
                cfg.output_gain_db = 1.5;
                cfg.attack_us = 650.0;
                cfg.release_ms = 420.0;
                cfg.ratio = RatioMode::Ratio4To1;
                cfg.revision = RevisionModel::RevGLn;
                cfg.sidechain_hpf_hz = 140.0;
                cfg.transformer_drive = 0.45;
                cfg.stereo_link = 0.9;
                cfg.mix = 0.85;
            }
            Self::ParallelCrush => {
                cfg.input_gain_db = 26.0;
                cfg.output_gain_db = -1.0;
                cfg.attack_us = 35.0;
                cfg.release_ms = 75.0;
                cfg.ratio = RatioMode::AllButtons;
                cfg.revision = RevisionModel::RevABlueStripe;
                cfg.sidechain_hpf_hz = 160.0;
                cfg.transformer_drive = 1.5;
                cfg.mix = 0.35;
            }
            Self::SnareSnap => {
                cfg.input_gain_db = 14.0;
                cfg.output_gain_db = 3.0;
                cfg.attack_us = 580.0;
                cfg.release_ms = 140.0;
                cfg.ratio = RatioMode::Ratio12To1;
                cfg.revision = RevisionModel::RevDBlackface;
                cfg.sidechain_hpf_hz = 90.0;
                cfg.transformer_drive = 0.85;
                cfg.mix = 1.0;
            }
            Self::MasterLimiter => {
                cfg.input_gain_db = 8.0;
                cfg.output_gain_db = 1.0;
                cfg.attack_us = 25.0;
                cfg.release_ms = 180.0;
                cfg.ratio = RatioMode::Ratio20To1;
                cfg.revision = RevisionModel::RevGLn;
                cfg.sidechain_hpf_hz = 60.0;
                cfg.transformer_drive = 0.35;
                cfg.stereo_link = 1.0;
                cfg.mix = 1.0;
            }
            Self::BlueStripeGrit => {
                cfg.input_gain_db = 18.0;
                cfg.output_gain_db = 0.5;
                cfg.attack_us = 120.0;
                cfg.release_ms = 210.0;
                cfg.ratio = RatioMode::Ratio8To1;
                cfg.revision = RevisionModel::RevABlueStripe;
                cfg.sidechain_hpf_hz = 70.0;
                cfg.transformer_drive = 1.40;
                cfg.bias_trim = 0.1;
                cfg.mix = 1.0;
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fet1176Config {
    pub sample_rate_hz: f64,
    pub input_gain_db: f64,
    pub output_gain_db: f64,
    pub attack_us: f64,
    pub release_ms: f64,
    pub ratio: RatioMode,
    pub revision: RevisionModel,
    pub topology: DetectorTopology,
    pub meter_mode: MeterMode,
    pub oversampling: OversampleFactor,
    pub sidechain_hpf_hz: f64,
    pub bias_trim: f64,
    pub transformer_drive: f64,
    pub calibration_db: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub bypass: bool,
    pub auto_makeup: bool,
    pub harmonic_stage_enabled: bool,
}

impl Default for Fet1176Config {
    fn default() -> Self {
        Self::default_for_sample_rate(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl Fet1176Config {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            input_gain_db: 0.0,
            output_gain_db: 0.0,
            attack_us: 200.0,
            release_ms: 250.0,
            ratio: RatioMode::Ratio4To1,
            revision: RevisionModel::RevDBlackface,
            topology: DetectorTopology::Feedback,
            meter_mode: MeterMode::GainReduction,
            oversampling: OversampleFactor::X2,
            sidechain_hpf_hz: 0.0,
            bias_trim: 0.0,
            transformer_drive: 0.75,
            calibration_db: -18.0,
            stereo_link: 1.0,
            mix: 1.0,
            bypass: false,
            auto_makeup: false,
            harmonic_stage_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), Fet1176Error> {
        if !f64_is_finite(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(Fet1176Error::InvalidSampleRate);
        }
        if !f64_is_finite(self.input_gain_db)
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(Fet1176Error::InvalidInputGain);
        }
        if !f64_is_finite(self.output_gain_db)
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(Fet1176Error::InvalidOutputGain);
        }
        if !f64_is_finite(self.attack_us)
            || self.attack_us < MIN_ATTACK_US
            || self.attack_us > MAX_ATTACK_US
        {
            return Err(Fet1176Error::InvalidAttackUs);
        }
        if !f64_is_finite(self.release_ms)
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(Fet1176Error::InvalidReleaseMs);
        }
        if !f64_is_finite(self.sidechain_hpf_hz)
            || self.sidechain_hpf_hz < MIN_SIDECHAIN_HPF_HZ
            || self.sidechain_hpf_hz > MAX_SIDECHAIN_HPF_HZ
        {
            return Err(Fet1176Error::InvalidSidechainHpfHz);
        }
        if !f64_is_finite(self.bias_trim)
            || self.bias_trim < MIN_BIAS_TRIM
            || self.bias_trim > MAX_BIAS_TRIM
        {
            return Err(Fet1176Error::InvalidBiasTrim);
        }
        if !f64_is_finite(self.transformer_drive)
            || self.transformer_drive < MIN_TRANSFORMER_DRIVE
            || self.transformer_drive > MAX_TRANSFORMER_DRIVE
        {
            return Err(Fet1176Error::InvalidTransformerDrive);
        }
        if !f64_is_finite(self.calibration_db)
            || self.calibration_db < MIN_CALIBRATION_DB
            || self.calibration_db > MAX_CALIBRATION_DB
        {
            return Err(Fet1176Error::InvalidCalibrationDb);
        }
        if !f64_is_finite(self.stereo_link)
            || self.stereo_link < MIN_STEREO_LINK
            || self.stereo_link > MAX_STEREO_LINK
        {
            return Err(Fet1176Error::InvalidStereoLink);
        }
        if !f64_is_finite(self.mix) || self.mix < 0.0 || self.mix > 1.0 {
            return Err(Fet1176Error::InvalidMix);
        }
        Ok(())
    }

    pub fn estimated_makeup_db(&self) -> f64 {
        let ratio = self.ratio.ratio_value();
        let excess = f64_max(0.0, self.input_gain_db * 0.65);
        let gr_est = excess * (1.0 - 1.0 / ratio);
        let mode_shift = if self.ratio.all_buttons_active() {
            3.5
        } else {
            0.0
        };
        f64_clamp(gr_est + mode_shift, 0.0, 24.0)
    }

    pub fn with_ratio(mut self, ratio: RatioMode) -> Self {
        self.ratio = ratio;
        self
    }

    pub fn with_revision(mut self, revision: RevisionModel) -> Self {
        self.revision = revision;
        self
    }

    pub fn with_attack_us(mut self, attack_us: f64) -> Self {
        self.attack_us = attack_us;
        self
    }

    pub fn with_release_ms(mut self, release_ms: f64) -> Self {
        self.release_ms = release_ms;
        self
    }

    pub fn with_input_gain_db(mut self, input_gain_db: f64) -> Self {
        self.input_gain_db = input_gain_db;
        self
    }

    pub fn with_output_gain_db(mut self, output_gain_db: f64) -> Self {
        self.output_gain_db = output_gain_db;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiasCurvePoint {
    pub input_db: f64,
    pub output_db: f64,
    pub gain_reduction_db: f64,
    pub fet_control_v: f64,
    pub normalized_conductance: f64,
    pub harmonic_drive: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fet1176Telemetry {
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub gain_reduction_db: f64,
    pub max_gain_reduction_db: f64,
    pub vu_reading_db: f64,
    pub fet_control_voltage: f64,
    pub all_buttons_sag: f64,
    pub dc_offset_estimate: f64,
    pub solver_iterations_avg: f64,
    pub clipped_samples: u64,
    pub processed_samples: u64,
}

impl Default for Fet1176Telemetry {
    fn default() -> Self {
        Self {
            input_peak_db: FLOOR_DB,
            output_peak_db: FLOOR_DB,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            vu_reading_db: 0.0,
            fet_control_voltage: 0.0,
            all_buttons_sag: 0.0,
            dc_offset_estimate: 0.0,
            solver_iterations_avg: 1.0,
            clipped_samples: 0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicProfile {
    pub fundamental_mag: f64,
    pub h2_db: f64,
    pub h3_db: f64,
    pub h4_db: f64,
    pub h5_db: f64,
    pub thd_pct: f64,
    pub even_to_odd_ratio: f64,
}

impl Default for HarmonicProfile {
    fn default() -> Self {
        Self {
            fundamental_mag: 0.0,
            h2_db: FLOOR_DB,
            h3_db: FLOOR_DB,
            h4_db: FLOOR_DB,
            h5_db: FLOOR_DB,
            thd_pct: 0.0,
            even_to_odd_ratio: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleDcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl OnePoleDcBlocker {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        let r = f64_clamp(f64_exp(-TAU * cutoff_hz / sample_rate), 0.9, 0.999_9);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x_prev + self.r * self.y_prev;
        self.x_prev = x;
        self.y_prev = sanitize_f64(y);
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    r: f64,
    enabled: bool,
    x_prev: f64,
    y_prev: f64,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        if cutoff_hz <= 0.5 {
            return Self {
                r: 0.0,
                enabled: false,
                x_prev: 0.0,
                y_prev: 0.0,
            };
        }
        let r = f64_clamp(f64_exp(-TAU * cutoff_hz / sample_rate), 0.0, 0.999_5);
        Self {
            r,
            enabled: true,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate: f64) {
        if cutoff_hz <= 0.5 {
            self.enabled = false;
            self.r = 0.0;
        } else {
            self.enabled = true;
            self.r = f64_clamp(f64_exp(-TAU * cutoff_hz / sample_rate), 0.0, 0.999_5);
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let y = 0.5 * (1.0 + self.r) * (x - self.x_prev) + self.r * self.y_prev;
        self.x_prev = x;
        self.y_prev = sanitize_f64(y);
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowShelfTilt {
    coeff: f64,
    lp_state: f64,
    hf_gain: f64,
}

impl OnePoleLowShelfTilt {
    fn new(pivot_hz: f64, tilt_db: f64, sample_rate: f64) -> Self {
        let coeff = f64_clamp(1.0 - f64_exp(-TAU * pivot_hz / sample_rate), 0.001, 0.99);
        Self {
            coeff,
            lp_state: 0.0,
            hf_gain: db_to_lin(tilt_db),
        }
    }

    fn update(&mut self, pivot_hz: f64, tilt_db: f64, sample_rate: f64) {
        self.coeff = f64_clamp(1.0 - f64_exp(-TAU * pivot_hz / sample_rate), 0.001, 0.99);
        self.hf_gain = db_to_lin(tilt_db);
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.lp_state += self.coeff * (x - self.lp_state);
        let hp = x - self.lp_state;
        self.lp_state + hp * self.hf_gain
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandOversampler {
    up_hist: [f64; HALF_BAND_TAPS],
    down_hist: [f64; HALF_BAND_TAPS],
    up_idx: usize,
    down_idx: usize,
}

impl HalfBandOversampler {
    fn new() -> Self {
        Self {
            up_hist: [0.0; HALF_BAND_TAPS],
            down_hist: [0.0; HALF_BAND_TAPS],
            up_idx: 0,
            down_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.up_hist = [0.0; HALF_BAND_TAPS];
        self.down_hist = [0.0; HALF_BAND_TAPS];
        self.up_idx = 0;
        self.down_idx = 0;
    }

    #[inline]
    fn fir_step(buf: &mut [f64; HALF_BAND_TAPS], idx: &mut usize, sample: f64) -> f64 {
        buf[*idx] = sample;
        let mut acc = 0.0;
        let mut pos = *idx;
        let mut k = 0;
        while k < HALF_BAND_TAPS {
            acc += buf[pos] * HALF_BAND_COEFFS[k];
            pos = if pos == 0 {
                HALF_BAND_TAPS - 1
            } else {
                pos - 1
            };
            k += 1;
        }
        *idx += 1;
        if *idx >= HALF_BAND_TAPS {
            *idx = 0;
        }
        acc
    }

    #[inline]
    fn upsample_2x(&mut self, x: f64) -> [f64; 2] {
        let s0 = Self::fir_step(&mut self.up_hist, &mut self.up_idx, x * 2.0);
        let s1 = Self::fir_step(&mut self.up_hist, &mut self.up_idx, 0.0);
        [s0, s1]
    }

    #[inline]
    fn downsample_2x(&mut self, s0: f64, s1: f64) -> f64 {
        let _ = Self::fir_step(&mut self.down_hist, &mut self.down_idx, s0);
        Self::fir_step(&mut self.down_hist, &mut self.down_idx, s1)
    }
}

#[derive(Debug, Clone, Copy)]
struct InputStageModel {
    gain_lin: f64,
    tilt: OnePoleLowShelfTilt,
    drive_scale: f64,
    asymmetry: f64,
}

impl InputStageModel {
    fn new(cfg: &Fet1176Config, internal_sr: f64) -> Self {
        Self {
            gain_lin: db_to_lin(cfg.input_gain_db),
            tilt: OnePoleLowShelfTilt::new(
                2_400.0,
                cfg.revision.hf_presence_tilt_db(),
                internal_sr,
            ),
            drive_scale: cfg.revision.input_drive_scale(),
            asymmetry: cfg.revision.asymmetry(),
        }
    }

    fn update(&mut self, cfg: &Fet1176Config, internal_sr: f64) {
        self.gain_lin = db_to_lin(cfg.input_gain_db);
        self.tilt
            .update(2_400.0, cfg.revision.hf_presence_tilt_db(), internal_sr);
        self.drive_scale = cfg.revision.input_drive_scale();
        self.asymmetry = cfg.revision.asymmetry();
    }

    fn reset(&mut self) {
        self.tilt.reset();
    }

    #[inline]
    fn process(&mut self, x: f64, enabled: bool) -> f64 {
        let driven = f64_clamp(
            sanitize_f64(x) * self.gain_lin,
            -MAX_SIGNAL_MAG,
            MAX_SIGNAL_MAG,
        );
        let tilted = self.tilt.process(driven);
        if !enabled {
            return tilted;
        }
        let d = 0.085 * self.drive_scale;
        let biased = tilted + self.asymmetry * 0.04 * (tilted * tilted).min(1.0);
        let sat = f64_tanh(biased * (1.0 + d)) / (1.0 + d);
        let dc_corr = f64_tanh(0.0);
        sat - dc_corr
    }
}

#[derive(Debug, Clone, Copy)]
struct FetAttenuatorCell {
    pinchoff_sharpness: f64,
    bias_offset: f64,
    ratio_mode: RatioMode,
    bias_trim: f64,
    calibration_db: f64,
}

impl FetAttenuatorCell {
    fn new(cfg: &Fet1176Config) -> Self {
        Self {
            pinchoff_sharpness: cfg.revision.fet_pinchoff_sharpness(),
            bias_offset: cfg.ratio.bias_voltage_offset(),
            ratio_mode: cfg.ratio,
            bias_trim: cfg.bias_trim,
            calibration_db: cfg.calibration_db,
        }
    }

    fn update(&mut self, cfg: &Fet1176Config) {
        self.pinchoff_sharpness = cfg.revision.fet_pinchoff_sharpness();
        self.bias_offset = cfg.ratio.bias_voltage_offset();
        self.ratio_mode = cfg.ratio;
        self.bias_trim = cfg.bias_trim;
        self.calibration_db = cfg.calibration_db;
    }

    #[inline]
    fn effective_threshold_db(&self) -> f64 {
        let cal_shift = self.calibration_db + 18.0;
        let trim_shift = self.bias_trim * 3.5;
        self.ratio_mode.threshold_db() + cal_shift + trim_shift
    }

    #[inline]
    fn gain_reduction_db_from_level(&self, level_db: f64) -> f64 {
        let thresh = self.effective_threshold_db();
        let knee = self.ratio_mode.knee_width_db();
        let half_knee = 0.5 * knee;
        let diff = level_db - thresh;
        let slope = 1.0 - 1.0 / self.ratio_mode.ratio_value();

        let base_excess = if diff <= -half_knee {
            0.0
        } else if diff >= half_knee {
            diff
        } else {
            let u = diff + half_knee;
            (u * u) / (2.0 * knee)
        };

        let mut gr_db = base_excess * slope;

        if self.ratio_mode.all_buttons_active() {
            let norm = f64_clamp(base_excess / 18.0, 0.0, 1.5);
            let brit_bend = 1.0 + 0.22 * f64_tanh(norm * 2.2) - 0.08 * (norm - 0.6) * (norm - 0.6);
            let over_clamp = if base_excess > 24.0 {
                (base_excess - 24.0) * 0.12
            } else {
                0.0
            };
            gr_db = gr_db * f64_max(0.82, brit_bend) + over_clamp;
        }

        f64_clamp(gr_db, 0.0, 48.0)
    }

    #[inline]
    fn control_voltage_from_gr_db(&self, gr_db: f64) -> f64 {
        let norm = f64_clamp(gr_db / 42.0, 0.0, 1.0);
        let curved = f64_powf(norm, 1.0 / f64_max(self.pinchoff_sharpness * 0.65, 0.6));
        f64_clamp(curved + f64_abs(self.bias_offset) * 0.25, 0.0, 1.35)
    }

    #[inline]
    fn normalized_conductance(&self, gr_db: f64) -> f64 {
        let g_lin = db_to_lin(-gr_db);
        f64_clamp(1.0 - g_lin, 0.0, 0.999)
    }

    #[inline]
    fn modulate_sample(&self, x: f64, gr_db: f64, harmonic_enabled: bool) -> f64 {
        let g_lin = db_to_lin(-f64_max(gr_db, 0.0));
        let attenuated = x * g_lin;
        if !harmonic_enabled || gr_db <= 0.05 {
            return attenuated;
        }
        let cond = self.normalized_conductance(gr_db);
        let vds_leak = attenuated * (0.04 + 0.08 * self.ratio_mode.harmonic_boost()) * cond;
        let even_nl = vds_leak
            * attenuated
            * (if self.ratio_mode.all_buttons_active() {
                0.34
            } else {
                0.14
            });
        let odd_nl = attenuated
            * attenuated
            * attenuated
            * (if self.ratio_mode.all_buttons_active() {
                0.18
            } else {
                0.06
            })
            * cond;
        let out = attenuated + even_nl - odd_nl;
        f64_clamp(out, -MAX_SIGNAL_MAG, MAX_SIGNAL_MAG)
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainDetector {
    hpf: OnePoleHpf,
    attack_coeff: f64,
    release_fast_coeff: f64,
    release_slow_coeff: f64,
    fast_env: f64,
    slow_env: f64,
    sag_state: f64,
    sample_rate: f64,
    all_buttons: bool,
}

impl SidechainDetector {
    fn new(cfg: &Fet1176Config, internal_sr: f64) -> Self {
        let mut det = Self {
            hpf: OnePoleHpf::new(cfg.sidechain_hpf_hz, internal_sr),
            attack_coeff: 0.0,
            release_fast_coeff: 0.0,
            release_slow_coeff: 0.0,
            fast_env: 0.0,
            slow_env: 0.0,
            sag_state: 0.0,
            sample_rate: internal_sr,
            all_buttons: cfg.ratio.all_buttons_active(),
        };
        det.update(cfg, internal_sr);
        det
    }

    fn update(&mut self, cfg: &Fet1176Config, internal_sr: f64) {
        self.sample_rate = internal_sr;
        self.hpf.update(cfg.sidechain_hpf_hz, internal_sr);
        self.all_buttons = cfg.ratio.all_buttons_active();
        let eff_attack_us = cfg.attack_us * cfg.ratio.attack_multiplier();
        let eff_release_ms = cfg.release_ms * cfg.ratio.release_multiplier();
        self.attack_coeff = us_to_coeff(eff_attack_us, internal_sr);
        self.release_fast_coeff = ms_to_coeff(f64_max(18.0, eff_release_ms * 0.35), internal_sr);
        self.release_slow_coeff = ms_to_coeff(f64_max(45.0, eff_release_ms * 1.45), internal_sr);
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.sag_state = 0.0;
    }

    #[inline]
    fn filter_sidechain(&mut self, x: f64) -> f64 {
        self.hpf.process(x)
    }

    #[inline]
    fn rectify_soft(x: f64) -> f64 {
        let ax = f64_abs(x);
        if ax < 0.015 {
            (ax * ax) / 0.03 + 0.5 * ax
        } else {
            ax
        }
    }

    #[inline]
    fn preview_envelope(&self, rect: f64) -> (f64, f64, f64) {
        let mut fast = self.fast_env;
        let mut slow = self.slow_env;
        let mut sag = self.sag_state;

        let atk_c = if self.all_buttons {
            let sag_delay = 1.0 + 0.55 * (1.0 - sag);
            f64_clamp(f64_powf(self.attack_coeff, 1.0 / sag_delay), 0.0, 0.999_9)
        } else {
            self.attack_coeff
        };

        if rect > fast {
            fast = atk_c * fast + (1.0 - atk_c) * rect;
        } else {
            fast = self.release_fast_coeff * fast + (1.0 - self.release_fast_coeff) * rect;
        }

        if rect > slow {
            slow = atk_c * slow + (1.0 - atk_c) * rect;
        } else {
            let program_blend = f64_clamp(fast / (slow + 0.02), 0.0, 1.0);
            let adaptive_rel = self.release_fast_coeff * program_blend
                + self.release_slow_coeff * (1.0 - program_blend);
            slow = adaptive_rel * slow + (1.0 - adaptive_rel) * rect;
        }

        if self.all_buttons {
            let target_sag = f64_clamp(rect * 0.9, 0.0, 1.0);
            let sag_c = if target_sag > sag {
                ms_to_coeff(3.5, self.sample_rate)
            } else {
                ms_to_coeff(85.0, self.sample_rate)
            };
            sag = sag_c * sag + (1.0 - sag_c) * target_sag;
        } else {
            sag *= 0.995;
        }

        (fast, slow, sag)
    }

    #[inline]
    fn commit_envelope(&mut self, fast: f64, slow: f64, sag: f64) {
        self.fast_env = sanitize_f64(fast);
        self.slow_env = sanitize_f64(slow);
        self.sag_state = f64_clamp(sanitize_f64(sag), 0.0, 1.0);
    }

    #[inline]
    fn blended_envelope(fast: f64, slow: f64, all_buttons: bool) -> f64 {
        if all_buttons {
            0.72 * fast + 0.28 * slow
        } else {
            0.60 * fast + 0.40 * slow
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OutputStageModel {
    output_gain_lin: f64,
    transformer_drive: f64,
    revision_sat: f64,
    asymmetry: f64,
    flux_state: f64,
    flux_leak: f64,
    dc_blocker: OnePoleDcBlocker,
}

impl OutputStageModel {
    fn new(cfg: &Fet1176Config, internal_sr: f64) -> Self {
        let makeup = if cfg.auto_makeup {
            cfg.estimated_makeup_db()
        } else {
            0.0
        };
        Self {
            output_gain_lin: db_to_lin(cfg.output_gain_db + makeup),
            transformer_drive: cfg.transformer_drive,
            revision_sat: cfg.revision.transformer_saturation(),
            asymmetry: cfg.revision.asymmetry(),
            flux_state: 0.0,
            flux_leak: f64_clamp(f64_exp(-TAU * 42.0 / internal_sr), 0.85, 0.999_5),
            dc_blocker: OnePoleDcBlocker::new(DC_BLOCK_HZ, internal_sr),
        }
    }

    fn update(&mut self, cfg: &Fet1176Config, internal_sr: f64) {
        let makeup = if cfg.auto_makeup {
            cfg.estimated_makeup_db()
        } else {
            0.0
        };
        self.output_gain_lin = db_to_lin(cfg.output_gain_db + makeup);
        self.transformer_drive = cfg.transformer_drive;
        self.revision_sat = cfg.revision.transformer_saturation();
        self.asymmetry = cfg.revision.asymmetry();
        self.flux_leak = f64_clamp(f64_exp(-TAU * 42.0 / internal_sr), 0.85, 0.999_5);
    }

    fn reset(&mut self) {
        self.flux_state = 0.0;
        self.dc_blocker.reset();
    }

    #[inline]
    fn process(&mut self, x: f64, ratio: RatioMode, enabled: bool) -> (f64, bool) {
        let gained = x * self.output_gain_lin;
        if !enabled {
            let clean = f64_clamp(gained, -MAX_SIGNAL_MAG, MAX_SIGNAL_MAG);
            let clipped = f64_abs(clean) >= MAX_SIGNAL_MAG - 1.0e-6;
            return (clean, clipped);
        }

        let drive = 0.12
            + 0.42 * self.transformer_drive * self.revision_sat * ratio.harmonic_boost() * 0.55;
        let scaled = gained * (1.0 + drive);

        self.flux_state = self.flux_leak * self.flux_state + (1.0 - self.flux_leak) * scaled;
        let flux_nl = f64_tanh(self.flux_state * 0.65) - self.flux_state * 0.65;
        let core_sig = scaled + 0.12 * self.transformer_drive * flux_nl;

        let bias = self.asymmetry
            * (if ratio.all_buttons_active() {
                1.45
            } else {
                1.0
            });
        let pos_k = 1.0 + bias;
        let neg_k = 1.0 - 0.55 * bias;
        let shaped = if core_sig >= 0.0 {
            f64_tanh(core_sig * pos_k) / pos_k
        } else {
            f64_tanh(core_sig * neg_k) / neg_k
        };

        let even_harm = 0.045 * self.transformer_drive * bias * shaped * shaped;
        let unscaled = (shaped + even_harm) / (1.0 + drive * 0.88);
        let debiased = self.dc_blocker.process(unscaled);
        let clipped = f64_abs(debiased) > 1.95;
        let safe_out = f64_clamp(debiased, -MAX_SIGNAL_MAG, MAX_SIGNAL_MAG);
        (safe_out, clipped)
    }
}

#[derive(Debug, Clone, Copy)]
struct VuMeterBallistics {
    rise_coeff: f64,
    fall_coeff: f64,
    value_db: f64,
}

impl VuMeterBallistics {
    fn new(sample_rate: f64) -> Self {
        Self {
            rise_coeff: ms_to_coeff(VU_RISE_MS, sample_rate),
            fall_coeff: ms_to_coeff(VU_FALL_MS, sample_rate),
            value_db: 0.0,
        }
    }

    fn update(&mut self, sample_rate: f64) {
        self.rise_coeff = ms_to_coeff(VU_RISE_MS, sample_rate);
        self.fall_coeff = ms_to_coeff(VU_FALL_MS, sample_rate);
    }

    fn reset(&mut self) {
        self.value_db = 0.0;
    }

    #[inline]
    fn process(&mut self, target_db: f64) -> f64 {
        let c = if target_db > self.value_db {
            self.rise_coeff
        } else {
            self.fall_coeff
        };
        self.value_db = c * self.value_db + (1.0 - c) * target_db;
        self.value_db
    }
}

#[derive(Debug, Clone, Copy)]
struct FeedbackSolveOutcome {
    attenuated: f64,
    gr_db: f64,
    fast_env: f64,
    slow_env: f64,
    sag: f64,
    iterations: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Fet1176Channel {
    config: Fet1176Config,
    internal_sr: f64,
    input_stage: InputStageModel,
    fet: FetAttenuatorCell,
    detector: SidechainDetector,
    output_stage: OutputStageModel,
    meter: VuMeterBallistics,
    os_outer: HalfBandOversampler,
    os_inner: HalfBandOversampler,
    last_gr_db: f64,
    last_control_v: f64,
    last_sag: f64,
    dc_est: f64,
    max_gr_db: f64,
    iter_sum: f64,
    clipped_samples: u64,
    processed_samples: u64,
    in_peak_lin: f64,
    out_peak_lin: f64,
}

impl Fet1176Channel {
    pub fn new(config: Fet1176Config) -> Result<Self, Fet1176Error> {
        config.validate()?;
        let internal_sr = config.sample_rate_hz * config.oversampling.multiplier() as f64;
        Ok(Self {
            config,
            internal_sr,
            input_stage: InputStageModel::new(&config, internal_sr),
            fet: FetAttenuatorCell::new(&config),
            detector: SidechainDetector::new(&config, internal_sr),
            output_stage: OutputStageModel::new(&config, internal_sr),
            meter: VuMeterBallistics::new(config.sample_rate_hz),
            os_outer: HalfBandOversampler::new(),
            os_inner: HalfBandOversampler::new(),
            last_gr_db: 0.0,
            last_control_v: 0.0,
            last_sag: 0.0,
            dc_est: 0.0,
            max_gr_db: 0.0,
            iter_sum: 0.0,
            clipped_samples: 0,
            processed_samples: 0,
            in_peak_lin: 0.0,
            out_peak_lin: 0.0,
        })
    }

    pub fn from_preset(preset: Fet1176Preset, sample_rate_hz: f64) -> Result<Self, Fet1176Error> {
        Self::new(preset.to_config(sample_rate_hz))
    }

    pub fn config(&self) -> Fet1176Config {
        self.config
    }

    pub fn set_config(&mut self, config: Fet1176Config) -> Result<(), Fet1176Error> {
        config.validate()?;
        let os_changed = config.oversampling != self.config.oversampling
            || f64_abs(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.internal_sr = config.sample_rate_hz * config.oversampling.multiplier() as f64;
        self.input_stage.update(&config, self.internal_sr);
        self.fet.update(&config);
        self.detector.update(&config, self.internal_sr);
        self.output_stage.update(&config, self.internal_sr);
        self.meter.update(config.sample_rate_hz);
        if os_changed {
            self.os_outer.reset();
            self.os_inner.reset();
        }
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: Fet1176Preset) -> Result<(), Fet1176Error> {
        let sr = self.config.sample_rate_hz;
        self.set_config(preset.to_config(sr))
    }

    pub fn latency_samples(&self) -> usize {
        self.config.oversampling.latency_samples()
    }

    pub fn reset(&mut self) {
        self.input_stage.reset();
        self.detector.reset();
        self.output_stage.reset();
        self.meter.reset();
        self.os_outer.reset();
        self.os_inner.reset();
        self.last_gr_db = 0.0;
        self.last_control_v = 0.0;
        self.last_sag = 0.0;
        self.dc_est = 0.0;
        self.max_gr_db = 0.0;
        self.iter_sum = 0.0;
        self.clipped_samples = 0;
        self.processed_samples = 0;
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
    }

    pub fn reset_meters(&mut self) {
        self.max_gr_db = 0.0;
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
        self.clipped_samples = 0;
        self.iter_sum = 0.0;
        self.processed_samples = 0;
    }

    pub fn telemetry(&self) -> Fet1176Telemetry {
        let avg_iters = if self.processed_samples > 0 {
            self.iter_sum / self.processed_samples as f64
        } else {
            1.0
        };
        Fet1176Telemetry {
            input_peak_db: lin_to_db_floor(self.in_peak_lin, FLOOR_DB),
            output_peak_db: lin_to_db_floor(self.out_peak_lin, FLOOR_DB),
            gain_reduction_db: self.last_gr_db,
            max_gain_reduction_db: self.max_gr_db,
            vu_reading_db: self.meter.value_db,
            fet_control_voltage: self.last_control_v,
            all_buttons_sag: self.last_sag,
            dc_offset_estimate: self.dc_est,
            solver_iterations_avg: avg_iters,
            clipped_samples: self.clipped_samples,
            processed_samples: self.processed_samples,
        }
    }

    #[inline]
    fn solve_core(
        &mut self,
        input_stage_sig: f64,
        external_gr_override: Option<f64>,
    ) -> FeedbackSolveOutcome {
        let fb_w = self.config.topology.feedback_weight();
        let ff_w = 1.0 - fb_w;

        if let Some(ext_gr_db) = external_gr_override {
            let att = self.fet.modulate_sample(
                input_stage_sig,
                ext_gr_db,
                self.config.harmonic_stage_enabled,
            );
            let sc_raw = ff_w * input_stage_sig + fb_w * att;
            let sc_filt = self.detector.filter_sidechain(sc_raw);
            let rect = SidechainDetector::rectify_soft(sc_filt);
            let (fast, slow, sag) = self.detector.preview_envelope(rect);
            return FeedbackSolveOutcome {
                attenuated: att,
                gr_db: ext_gr_db,
                fast_env: fast,
                slow_env: slow,
                sag,
                iterations: 1,
            };
        }

        if fb_w <= 1.0e-6 {
            let sc_filt = self.detector.filter_sidechain(input_stage_sig);
            let rect = SidechainDetector::rectify_soft(sc_filt);
            let (fast, slow, sag) = self.detector.preview_envelope(rect);
            let env = SidechainDetector::blended_envelope(
                fast,
                slow,
                self.config.ratio.all_buttons_active(),
            );
            let gr_db = self.fet.gain_reduction_db_from_level(lin_to_db(env));
            let att = self.fet.modulate_sample(
                input_stage_sig,
                gr_db,
                self.config.harmonic_stage_enabled,
            );
            return FeedbackSolveOutcome {
                attenuated: att,
                gr_db,
                fast_env: fast,
                slow_env: slow,
                sag,
                iterations: 1,
            };
        }

        let mut gr_est = self.last_gr_db;
        let mut att =
            self.fet
                .modulate_sample(input_stage_sig, gr_est, self.config.harmonic_stage_enabled);
        let mut fast = self.detector.fast_env;
        let mut slow = self.detector.slow_env;
        let mut sag = self.detector.sag_state;
        let mut iters = 0;
        let hpf_snapshot = self.detector.hpf;

        while iters < MAX_FEEDBACK_ITERATIONS {
            iters += 1;
            let sc_raw = ff_w * input_stage_sig + fb_w * att;
            self.detector.hpf = hpf_snapshot;
            let sc_filt = self.detector.filter_sidechain(sc_raw);
            let rect = SidechainDetector::rectify_soft(sc_filt);
            let next_env = self.detector.preview_envelope(rect);
            fast = next_env.0;
            slow = next_env.1;
            sag = next_env.2;
            let env = SidechainDetector::blended_envelope(
                fast,
                slow,
                self.config.ratio.all_buttons_active(),
            );
            let next_gr = self.fet.gain_reduction_db_from_level(lin_to_db(env));
            let damped_gr = 0.65 * next_gr + 0.35 * gr_est;
            let delta = f64_abs(damped_gr - gr_est);
            gr_est = damped_gr;
            att = self.fet.modulate_sample(
                input_stage_sig,
                gr_est,
                self.config.harmonic_stage_enabled,
            );
            if delta < FEEDBACK_CONVERGENCE_EPS {
                break;
            }
        }

        FeedbackSolveOutcome {
            attenuated: att,
            gr_db: gr_est,
            fast_env: fast,
            slow_env: slow,
            sag,
            iterations: iters,
        }
    }

    #[inline]
    fn process_internal_rate(
        &mut self,
        sample: f64,
        external_gr_override: Option<f64>,
    ) -> (f64, bool, usize) {
        let in_sig = self
            .input_stage
            .process(sample, self.config.harmonic_stage_enabled);
        let solved = self.solve_core(in_sig, external_gr_override);
        self.detector
            .commit_envelope(solved.fast_env, solved.slow_env, solved.sag);
        self.last_gr_db = solved.gr_db;
        self.last_control_v = self.fet.control_voltage_from_gr_db(solved.gr_db);
        self.last_sag = solved.sag;
        if solved.gr_db > self.max_gr_db {
            self.max_gr_db = solved.gr_db;
        }
        let (out, clipped) = self.output_stage.process(
            solved.attenuated,
            self.config.ratio,
            self.config.harmonic_stage_enabled,
        );
        (out, clipped, solved.iterations)
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, Fet1176Error> {
        self.process_sample_with_gr(input, None)
    }

    pub fn process_sample_with_gr(
        &mut self,
        input: f64,
        external_gr_override: Option<f64>,
    ) -> Result<f64, Fet1176Error> {
        if !f64_is_finite(input) {
            return Err(Fet1176Error::InvalidParameterValue);
        }
        if self.config.bypass {
            return Ok(input);
        }

        let abs_in = f64_abs(input);
        if abs_in > self.in_peak_lin {
            self.in_peak_lin = abs_in;
        }

        let (wet, clipped, iters) = match self.config.oversampling {
            OversampleFactor::X1 => self.process_internal_rate(input, external_gr_override),
            OversampleFactor::X2 => {
                let up = self.os_outer.upsample_2x(input);
                let (y0, c0, i0) = self.process_internal_rate(up[0], external_gr_override);
                let (y1, c1, i1) = self.process_internal_rate(up[1], external_gr_override);
                let out = self.os_outer.downsample_2x(y0, y1);
                (out, c0 || c1, (i0 + i1) / 2)
            }
            OversampleFactor::X4 => {
                let up1 = self.os_outer.upsample_2x(input);
                let up2a = self.os_inner.upsample_2x(up1[0]);
                let (a0, ca0, ia0) = self.process_internal_rate(up2a[0], external_gr_override);
                let (a1, ca1, ia1) = self.process_internal_rate(up2a[1], external_gr_override);
                let d0 = self.os_inner.downsample_2x(a0, a1);

                let up2b = self.os_inner.upsample_2x(up1[1]);
                let (b0, cb0, ib0) = self.process_internal_rate(up2b[0], external_gr_override);
                let (b1, cb1, ib1) = self.process_internal_rate(up2b[1], external_gr_override);
                let d1 = self.os_inner.downsample_2x(b0, b1);

                let out = self.os_outer.downsample_2x(d0, d1);
                let any_clip = ca0 || ca1 || cb0 || cb1;
                (out, any_clip, (ia0 + ia1 + ib0 + ib1) / 4)
            }
        };

        if !f64_is_finite(wet) {
            return Err(Fet1176Error::SolverDidNotConverge);
        }

        let mixed = input * (1.0 - self.config.mix) + wet * self.config.mix;
        let abs_out = f64_abs(mixed);
        if abs_out > self.out_peak_lin {
            self.out_peak_lin = abs_out;
        }
        self.dc_est = 0.999 * self.dc_est + 0.001 * mixed;
        if clipped {
            self.clipped_samples += 1;
        }
        self.iter_sum += iters as f64;
        self.processed_samples += 1;

        let meter_target = match self.config.meter_mode {
            MeterMode::GainReduction => -self.last_gr_db,
            MeterMode::Plus4Vu => lin_to_db(abs_out) - MeterMode::Plus4Vu.reference_db(),
            MeterMode::Plus8Vu => lin_to_db(abs_out) - MeterMode::Plus8Vu.reference_db(),
        };
        let _ = self.meter.process(meter_target);

        Ok(mixed)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> Result<f32, Fet1176Error> {
        let out = self.process_sample(sanitize_f32(input) as f64)?;
        Ok(out as f32)
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) -> Result<(), Fet1176Error> {
        if buffer.is_empty() {
            return Err(Fet1176Error::InvalidInputBuffer);
        }
        for s in buffer.iter_mut() {
            *s = self.process_sample(*s)?;
        }
        Ok(())
    }

    pub fn process_block_f32(&mut self, buffer: &mut [f32]) -> Result<(), Fet1176Error> {
        if buffer.is_empty() {
            return Err(Fet1176Error::InvalidInputBuffer);
        }
        for s in buffer.iter_mut() {
            *s = self.process_sample_f32(*s)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Fet1176StereoProcessor {
    left: Fet1176Channel,
    right: Fet1176Channel,
    config: Fet1176Config,
}

impl Fet1176StereoProcessor {
    pub fn new(config: Fet1176Config) -> Result<Self, Fet1176Error> {
        let left = Fet1176Channel::new(config)?;
        let right = Fet1176Channel::new(config)?;
        Ok(Self {
            left,
            right,
            config,
        })
    }

    pub fn from_preset(preset: Fet1176Preset, sample_rate_hz: f64) -> Result<Self, Fet1176Error> {
        Self::new(preset.to_config(sample_rate_hz))
    }

    pub fn config(&self) -> Fet1176Config {
        self.config
    }

    pub fn set_config(&mut self, config: Fet1176Config) -> Result<(), Fet1176Error> {
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        self.config = config;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: Fet1176Preset) -> Result<(), Fet1176Error> {
        let sr = self.config.sample_rate_hz;
        self.set_config(preset.to_config(sr))
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn latency_samples(&self) -> usize {
        self.left.latency_samples()
    }

    pub fn telemetry_left(&self) -> Fet1176Telemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> Fet1176Telemetry {
        self.right.telemetry()
    }

    pub fn process_stereo_sample(&mut self, l: f64, r: f64) -> Result<(f64, f64), Fet1176Error> {
        if !f64_is_finite(l) || !f64_is_finite(r) {
            return Err(Fet1176Error::InvalidParameterValue);
        }
        if self.config.bypass {
            return Ok((l, r));
        }
        let link = self.config.stereo_link;
        if link <= 1.0e-6 {
            let out_l = self.left.process_sample(l)?;
            let out_r = self.right.process_sample(r)?;
            return Ok((out_l, out_r));
        }

        let gr_l = self.left.last_gr_db;
        let gr_r = self.right.last_gr_db;
        let max_gr = f64_max(gr_l, gr_r);
        let eff_l = gr_l * (1.0 - link) + max_gr * link;
        let eff_r = gr_r * (1.0 - link) + max_gr * link;

        let out_l = self.left.process_sample_with_gr(l, Some(eff_l))?;
        let out_r = self.right.process_sample_with_gr(r, Some(eff_r))?;

        let probe_l = l * db_to_lin(self.config.input_gain_db);
        let probe_r = r * db_to_lin(self.config.input_gain_db);
        let peak_in = f64_max(f64_abs(probe_l), f64_abs(probe_r));
        let sc_in = self.left.detector.filter_sidechain(
            peak_in * db_to_lin(-max_gr * self.config.topology.feedback_weight()),
        );
        let rect = SidechainDetector::rectify_soft(sc_in);
        let (fl, sl, sagl) = self.left.detector.preview_envelope(rect);
        let env =
            SidechainDetector::blended_envelope(fl, sl, self.config.ratio.all_buttons_active());
        let next_gr = self.left.fet.gain_reduction_db_from_level(lin_to_db(env));

        self.left.detector.commit_envelope(fl, sl, sagl);
        self.right.detector.commit_envelope(fl, sl, sagl);
        self.left.last_gr_db = 0.65 * next_gr + 0.35 * gr_l;
        self.right.last_gr_db = 0.65 * next_gr + 0.35 * gr_r;
        self.left.last_control_v = self
            .left
            .fet
            .control_voltage_from_gr_db(self.left.last_gr_db);
        self.right.last_control_v = self
            .right
            .fet
            .control_voltage_from_gr_db(self.right.last_gr_db);
        self.left.last_sag = sagl;
        self.right.last_sag = sagl;
        if self.left.last_gr_db > self.left.max_gr_db {
            self.left.max_gr_db = self.left.last_gr_db;
        }
        if self.right.last_gr_db > self.right.max_gr_db {
            self.right.max_gr_db = self.right.last_gr_db;
        }

        Ok((out_l, out_r))
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), Fet1176Error> {
        if left.is_empty() || left.len() != right.len() {
            return Err(Fet1176Error::InvalidInputBuffer);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_stereo_sample(left[i], right[i])?;
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_mid_side(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), Fet1176Error> {
        if left.is_empty() || left.len() != right.len() {
            return Err(Fet1176Error::InvalidInputBuffer);
        }
        let inv_sqrt2 = core::f64::consts::FRAC_1_SQRT_2;
        let mut i = 0;
        while i < left.len() {
            let mid = (left[i] + right[i]) * inv_sqrt2;
            let side = (left[i] - right[i]) * inv_sqrt2;
            let out_m = self.left.process_sample(mid)?;
            let out_s = self.right.process_sample(side)?;
            left[i] = (out_m + out_s) * inv_sqrt2;
            right[i] = (out_m - out_s) * inv_sqrt2;
            i += 1;
        }
        Ok(())
    }
}

pub fn evaluate_bias_curve_point(
    config: &Fet1176Config,
    input_db: f64,
) -> Result<BiasCurvePoint, Fet1176Error> {
    config.validate()?;
    if !f64_is_finite(input_db) {
        return Err(Fet1176Error::InvalidParameterValue);
    }
    let fet = FetAttenuatorCell::new(config);
    let driven_db = input_db + config.input_gain_db;
    let gr_db = fet.gain_reduction_db_from_level(driven_db);
    let makeup = if config.auto_makeup {
        config.estimated_makeup_db()
    } else {
        0.0
    };
    let output_db = driven_db - gr_db + config.output_gain_db + makeup;
    let fet_control_v = fet.control_voltage_from_gr_db(gr_db);
    let normalized_conductance = fet.normalized_conductance(gr_db);
    let harmonic_drive = config.transformer_drive
        * config.revision.transformer_saturation()
        * config.ratio.harmonic_boost();
    Ok(BiasCurvePoint {
        input_db,
        output_db,
        gain_reduction_db: gr_db,
        fet_control_v,
        normalized_conductance,
        harmonic_drive,
    })
}

pub fn evaluate_static_transfer_curve(
    config: &Fet1176Config,
    input_db_min: f64,
    input_db_max: f64,
    out: &mut [BiasCurvePoint],
) -> Result<(), Fet1176Error> {
    config.validate()?;
    if out.is_empty()
        || !f64_is_finite(input_db_min)
        || !f64_is_finite(input_db_max)
        || input_db_max < input_db_min
    {
        return Err(Fet1176Error::InvalidInputBuffer);
    }
    let n = out.len();
    let step = if n > 1 {
        (input_db_max - input_db_min) / (n - 1) as f64
    } else {
        0.0
    };
    let mut i = 0;
    while i < n {
        let db = input_db_min + step * i as f64;
        out[i] = evaluate_bias_curve_point(config, db)?;
        i += 1;
    }
    Ok(())
}

pub fn estimate_harmonic_profile_sine(
    config: &Fet1176Config,
    freq_hz: f64,
    amplitude_lin: f64,
    warmup_samples: usize,
    measure_samples: usize,
) -> Result<HarmonicProfile, Fet1176Error> {
    config.validate()?;
    if !f64_is_finite(freq_hz)
        || freq_hz <= 10.0
        || freq_hz >= config.sample_rate_hz * 0.1
        || !f64_is_finite(amplitude_lin)
        || amplitude_lin <= 0.0
        || measure_samples < 64
    {
        return Err(Fet1176Error::InvalidParameterValue);
    }

    let mut ch = Fet1176Channel::new(*config)?;
    let w = TAU * freq_hz / config.sample_rate_hz;
    let mut i = 0;
    while i < warmup_samples {
        let s = amplitude_lin * f64_sin(w * i as f64);
        let _ = ch.process_sample(s)?;
        i += 1;
    }

    let mut re = [0.0_f64; 5];
    let mut im = [0.0_f64; 5];
    let mut k = 0;
    while k < measure_samples {
        let phase = w * (warmup_samples + k) as f64;
        let s = amplitude_lin * f64_sin(phase);
        let y = ch.process_sample(s)?;
        let mut h = 0;
        while h < 5 {
            let hp = phase * (h + 1) as f64;
            re[h] += y * f64_cos(hp);
            im[h] -= y * f64_sin(hp);
            h += 1;
        }
        k += 1;
    }

    let scale = 2.0 / measure_samples as f64;
    let mut mags = [0.0_f64; 5];
    let mut h = 0;
    while h < 5 {
        mags[h] = f64_sqrt(re[h] * re[h] + im[h] * im[h]) * scale;
        h += 1;
    }

    let f1 = f64_max(mags[0], FLOOR_LIN);
    let h_sum_sq = mags[1] * mags[1] + mags[2] * mags[2] + mags[3] * mags[3] + mags[4] * mags[4];
    let thd_pct = f64_sqrt(h_sum_sq) / f1 * 100.0;
    let even_mag = f64_sqrt(mags[1] * mags[1] + mags[3] * mags[3]);
    let odd_mag = f64_max(f64_sqrt(mags[2] * mags[2] + mags[4] * mags[4]), FLOOR_LIN);

    Ok(HarmonicProfile {
        fundamental_mag: mags[0],
        h2_db: lin_to_db_floor(mags[1] / f1, FLOOR_DB),
        h3_db: lin_to_db_floor(mags[2] / f1, FLOOR_DB),
        h4_db: lin_to_db_floor(mags[3] / f1, FLOOR_DB),
        h5_db: lin_to_db_floor(mags[4] / f1, FLOOR_DB),
        thd_pct,
        even_to_odd_ratio: even_mag / odd_mag,
    })
}

pub fn measure_attack_time_us(
    config: &Fet1176Config,
    step_amplitude_lin: f64,
    max_probe_samples: usize,
) -> Result<f64, Fet1176Error> {
    config.validate()?;
    if !f64_is_finite(step_amplitude_lin) || step_amplitude_lin <= 0.0 || max_probe_samples < 32 {
        return Err(Fet1176Error::InvalidParameterValue);
    }

    let mut ch = Fet1176Channel::new(*config)?;
    let mut steady_gr = 0.0;
    let mut i = 0;
    while i < max_probe_samples {
        let sign = if (i / 2) % 2 == 0 { 1.0 } else { -1.0 };
        let _ = ch.process_sample(step_amplitude_lin * sign)?;
        steady_gr = ch.last_gr_db;
        i += 1;
    }
    if steady_gr < 0.5 {
        return Ok(0.0);
    }

    ch.reset();
    let target_10 = steady_gr * 0.1;
    let target_90 = steady_gr * 0.9;
    let mut idx_10: Option<usize> = None;
    let mut idx_90: Option<usize> = None;
    let mut k = 0;
    while k < max_probe_samples {
        let sign = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
        let _ = ch.process_sample(step_amplitude_lin * sign)?;
        if idx_10.is_none() && ch.last_gr_db >= target_10 {
            idx_10 = Some(k);
        }
        if idx_90.is_none() && ch.last_gr_db >= target_90 {
            idx_90 = Some(k);
            break;
        }
        k += 1;
    }

    match (idx_10, idx_90) {
        (Some(a), Some(b)) if b >= a => Ok((b - a) as f64 / config.sample_rate_hz * 1.0e6),
        _ => Ok(max_probe_samples as f64 / config.sample_rate_hz * 1.0e6),
    }
}

pub fn measure_release_time_ms(
    config: &Fet1176Config,
    burst_amplitude_lin: f64,
    burst_samples: usize,
    probe_samples: usize,
) -> Result<f64, Fet1176Error> {
    config.validate()?;
    if !f64_is_finite(burst_amplitude_lin)
        || burst_amplitude_lin <= 0.0
        || burst_samples < 16
        || probe_samples < 32
    {
        return Err(Fet1176Error::InvalidParameterValue);
    }

    let mut ch = Fet1176Channel::new(*config)?;
    let mut i = 0;
    while i < burst_samples {
        let s = burst_amplitude_lin * f64_sin(TAU * 1_000.0 * i as f64 / config.sample_rate_hz);
        let _ = ch.process_sample(s)?;
        i += 1;
    }
    let peak_gr = ch.last_gr_db;
    if peak_gr < 0.5 {
        return Ok(0.0);
    }
    let target_10 = peak_gr * 0.1;
    let mut k = 0;
    while k < probe_samples {
        let _ = ch.process_sample(0.0)?;
        if ch.last_gr_db <= target_10 {
            return Ok(k as f64 / config.sample_rate_hz * 1.0e3);
        }
        k += 1;
    }
    Ok(probe_samples as f64 / config.sample_rate_hz * 1.0e3)
}

pub fn compute_crest_factor_db(samples: &[f64]) -> Result<f64, Fet1176Error> {
    if samples.is_empty() {
        return Err(Fet1176Error::InvalidInputBuffer);
    }
    let mut peak = 0.0;
    let mut sum_sq = 0.0;
    for &s in samples.iter() {
        if !f64_is_finite(s) {
            return Err(Fet1176Error::InvalidParameterValue);
        }
        let a = f64_abs(s);
        if a > peak {
            peak = a;
        }
        sum_sq += s * s;
    }
    let rms = f64_sqrt(sum_sq / samples.len() as f64);
    if rms <= FLOOR_LIN {
        return Ok(0.0);
    }
    Ok(lin_to_db(peak / rms))
}

pub fn effective_ratio_between(
    config: &Fet1176Config,
    in_db_low: f64,
    in_db_high: f64,
) -> Result<f64, Fet1176Error> {
    if !f64_is_finite(in_db_low) || !f64_is_finite(in_db_high) || in_db_high <= in_db_low {
        return Err(Fet1176Error::InvalidParameterValue);
    }
    let p_lo = evaluate_bias_curve_point(config, in_db_low)?;
    let p_hi = evaluate_bias_curve_point(config, in_db_high)?;
    let delta_out = p_hi.output_db - p_lo.output_db;
    if delta_out <= 1.0e-6 {
        return Ok(100.0);
    }
    Ok((in_db_high - in_db_low) / delta_out)
}

#[cfg(test)]
mod tests;
